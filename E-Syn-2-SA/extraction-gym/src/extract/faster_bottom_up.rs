
use super::*;
use fxhash;
use rand::distributions::WeightedIndex;
use rand::prelude::*;
use rand::rngs::StdRng;
use rand::SeedableRng;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::Cell;
use std::cmp::Ordering;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering as AtomicOrdering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

#[derive(Default, Debug, Clone)]
struct AcyclicBuildProfile {
    // Top-level stats
    retry_budget: usize,
    retries_started: usize,
    retries_succeeded_at: Option<usize>,

    // DFS / Backtrack stats
    recursive_calls: usize,
    memo_hits: usize,
    cycle_hits: usize,
    candidate_order_calls: usize,
    candidate_count_sum: usize,
    candidate_count_max: usize,
    child_failures: usize,
    branch_failures: usize,
    successful_commits: usize,

    // Clone stats
    result_clone_count: usize,
    visiting_clone_count: usize,
    result_clone_time: Duration,
    visiting_clone_time: Duration,

    // Candidate order stats
    candidate_order_time: Duration,

    // Validity check
    verify_time: Duration,
    verify_calls: usize,
}

impl AcyclicBuildProfile {
    fn print_summary(&self, roots_len: usize, result_choice_len: Option<usize>) {
        if !gen_profile_enabled() {
            return;
        }

        let avg_cands = if self.candidate_order_calls > 0 {
            self.candidate_count_sum as f64 / self.candidate_order_calls as f64
        } else {
            0.0
        };

        let success_retry = match self.retries_succeeded_at {
            Some(x) => format!("{}", x),
            None => "-".to_string(),
        };

        println!(
            "[acyclic] retries={}/{} success_at={} | rec_calls={} memo_hits={} cycle_hits={} | order_calls={} avg_cands={:.2} max_cands={} order_time={} | result_clone={} ({}) visiting_clone={} ({}) | child_failures={} branch_failures={} commits={} | verify_calls={} verify_time={} | roots={} final_choices={}",
            self.retries_started,
            self.retry_budget,
            success_retry,
            self.recursive_calls,
            self.memo_hits,
            self.cycle_hits,
            self.candidate_order_calls,
            avg_cands,
            self.candidate_count_max,
            fmt_dur_ms(self.candidate_order_time),
            self.result_clone_count,
            fmt_dur_ms(self.result_clone_time),
            self.visiting_clone_count,
            fmt_dur_ms(self.visiting_clone_time),
            self.child_failures,
            self.branch_failures,
            self.successful_commits,
            self.verify_calls,
            fmt_dur_ms(self.verify_time),
            roots_len,
            result_choice_len.unwrap_or(0),
        );
    }
}

pub mod vectorservice {
    tonic::include_proto!("vectorservice");
}

use crate::extract::cost_conversion::{
    evaluate_LAC_candidates_parallel, evaluate_candidates_parallel,
    noEvaluate_LAC_candidates_parallel,
};
use rayon::{ThreadPool, ThreadPoolBuilder};
use serde_json::to_string_pretty;

// ============================================================
// 1. Global state and user-facing extractor types
// ============================================================

pub static VERILOG_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Globally shared Rayon thread pool.
/// Purpose: Avoid repeated creation/destruction of thread pools in the SA main loop.
static CUSTOM_RAYON_POOL: OnceLock<ThreadPool> = OnceLock::new();

/// SASIMI approximate synthesis parameters.
#[derive(Clone, Debug)]
pub struct SasimiConfig {
    pub poconfig: String,
    pub error_mode: String,
    pub max_ham_dist: usize,
    pub max_error_dist: String,
    pub lac_mode: usize,
    pub n_patterns: usize,
    pub n_works: usize,
    pub golden_eqn_path: String,
    pub counter_example_path: String,
    pub n_topk: usize,
    pub min_acc: usize,
}

/// Pure random extractor: used to generate initial or unbiased candidates.
pub struct FasterBottomUpExtractorRandom;

/// Golden extractor: uses golden choices as preference, not a hard constraint.
pub struct FasterBottomUpGoldenExtractor;

/// Incremental random extractor: defines a local neighborhood around prev to generate neighbor solutions.
pub struct FasterBottomUpExtractorRandomIncremental;

/// SA master extractor: responsible for candidate generation, evaluation, sampling, acceptance criteria, and logging.
pub struct FasterBottomUpFastSimulatedAnnealingExtractorParallel {
    base: Arc<dyn Extractor + Send + Sync>,
    work_dir: PathBuf,
    sasimi_config: Option<SasimiConfig>,
    random_seed: u64,
}

impl FasterBottomUpFastSimulatedAnnealingExtractorParallel {
    pub fn new<E>(
        base: E,
        work_dir: PathBuf,
        sasimi_config: Option<SasimiConfig>,
        random_seed: u64,
    ) -> Self
    where
        E: Extractor + Send + Sync + 'static,
    {
        Self {
            base: Arc::new(base),
            work_dir,
            sasimi_config,
            random_seed,
        }
    }
}

// ============================================================
// 2. Small shared type aliases
// ============================================================

/// Evaluated candidate:
/// (Extraction result, json/trace, cost, temp verilog path, eqn string)
type EvaluatedCandidate = (ExtractionResult, String, f64, String, String);

// ============================================================
// 3. SA orchestration helpers
// ============================================================

fn sort_evaluated_candidates(cands: &mut Vec<EvaluatedCandidate>) {
    // Fixed sorting rule to avoid parallel collection order affecting tie-break.
    cands.sort_by(|a, b| {
        a.2.partial_cmp(&b.2)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.4.cmp(&b.4))
            .then_with(|| a.3.cmp(&b.3))
    });
}

fn evaluate_candidate_batch(
    init_vec: Vec<ExtractionResult>,
    egraph: &EGraph,
    cost_function: &str,
    eqn_path: &str,
    work_dir: PathBuf,
    sasimi_config: Option<&SasimiConfig>,
    seed: u64,
) -> Vec<EvaluatedCandidate> {
    if let Some(cfg) = sasimi_config {
        evaluate_LAC_candidates_parallel(
            init_vec,
            egraph,
            cost_function,
            eqn_path,
            work_dir,
            cfg,
            seed,
        )
        .unwrap_or_else(|_| vec![])
    } else {
        evaluate_candidates_parallel(init_vec, egraph, cost_function, eqn_path, work_dir)
            .unwrap_or_else(|_| vec![])
    }
}

fn persist_result_eqn(work_dir: &PathBuf, eqn: &str) {
    let eqn_save_path = work_dir.join("rewrite_result.eqn");
    if let Err(e) = std::fs::write(&eqn_save_path, eqn) {
        eprintln!("❌ Error saving final EQN: {}", e);
    } else {
        println!("  >> Result EQN saved to: {}", eqn_save_path.display());
    }
}

/// Annealing iteration log.
/// Only does statistics and printing here, does not change any algorithm behavior.
fn log_sa_iteration(
    iter: usize,
    total_iters: usize,
    iter_start: Instant,
    gen_time: Duration,
    eval_time: Duration,
    temperature: f64,
    cur_cost: f64,
    best_cost: f64,
    sel_cost: f64,
    cand_list: &[EvaluatedCandidate],
    cur_res: &ExtractionResult,
    sel_res: &ExtractionResult,
    egraph: &EGraph,
    accept_prob: f64,
    accept: bool,
) {
    let mut unique_structures = FxHashSet::default();

    for (res, _, _, _, _) in cand_list {
        let reachable = collect_reachable_choice_map(egraph, &egraph.root_eclasses, res);

        let mut pairs: Vec<(String, String)> = reachable
            .iter()
            .map(|(cid, nid)| (format!("{:?}", cid), format!("{:?}", nid)))
            .collect();

        pairs.sort();

        let sig = serde_json::to_string(&pairs).unwrap_or_default();
        unique_structures.insert(fxhash::hash64(sig.as_bytes()));
    }

    let diversity_count = unique_structures.len();

    let cur_reachable = collect_reachable_choice_map(egraph, &egraph.root_eclasses, cur_res);
    let sel_reachable = collect_reachable_choice_map(egraph, &egraph.root_eclasses, sel_res);

    let mut union_cids = FxHashSet::<ClassId>::default();
    union_cids.extend(cur_reachable.keys().cloned());
    union_cids.extend(sel_reachable.keys().cloned());

    let changed_nodes = union_cids
        .iter()
        .filter(|cid| cur_reachable.get(*cid) != sel_reachable.get(*cid))
        .count();

    let total_nodes = union_cids.len();
    let change_ratio = if total_nodes > 0 {
        (changed_nodes as f64 / total_nodes as f64) * 100.0
    } else {
        0.0
    };

    let mut batch_scores: Vec<f64> = cand_list.iter().map(|(_, _, c, _, _)| *c).collect();
    batch_scores.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));

    let batch_n = batch_scores.len();
    let batch_min = batch_scores.first().copied().unwrap_or(f64::NAN);
    let batch_max = batch_scores.last().copied().unwrap_or(f64::NAN);
    let batch_avg = if batch_n > 0 {
        batch_scores.iter().sum::<f64>() / batch_n as f64
    } else {
        f64::NAN
    };
    let batch_med = if batch_n == 0 {
        f64::NAN
    } else if batch_n % 2 == 1 {
        batch_scores[batch_n / 2]
    } else {
        (batch_scores[batch_n / 2 - 1] + batch_scores[batch_n / 2]) / 2.0
    };

    let total_time = iter_start.elapsed();
    let gen_s = fmt_dur_ms(gen_time);
    let eval_s = fmt_dur_ms(eval_time);
    let total_s = fmt_dur_ms(total_time);

    println!(
        "iter {:>2}/{} | gen={} | eval={} | total={} | T={:>8.4} | cur={:>8.2} | best={:>8.2} | sel={:>8.2} | batch[min/med/avg/max]={:>7.2}/{:>7.2}/{:>7.2}/{:>7.2} | \x1b[32mdiv={:>2}/{}\x1b[0m | \x1b[34mchg={:>4}/{}\x1b[0m ({:>5.2}%) | prob={:>6.2}% | {}",
        iter + 1,
        total_iters,
        gen_s,
        eval_s,
        total_s,
        temperature,
        cur_cost,
        best_cost,
        sel_cost,
        batch_min,
        batch_med,
        batch_avg,
        batch_max,
        diversity_count,
        cand_list.len(),
        changed_nodes,
        total_nodes,
        change_ratio,
        accept_prob * 100.0,
        if accept {
            "\x1b[42m ACCEPT \x1b[0m"
        } else {
            "\x1b[41m REJECT \x1b[0m"
        },
    );
}

/// Fallback path when total_iters == 0:
/// Attempting to use golden extractor for a 'safe restoration'.
fn restore_golden_when_no_sa(
    sa: &FasterBottomUpFastSimulatedAnnealingExtractorParallel,
    egraph: &EGraph,
    roots: &[ClassId],
    cost_function: &str,
    eqn_path: &str,
) -> ExtractionResult {
    println!(
        "  >> [\x1b[33mGolden Seed\x1b[0m] Iteration count is 0, skipping simulated annealing. Probing original topology genes ({} total), performing safe restoration...",
        egraph.golden_choices.len()
    );

    let golden_extractor = FasterBottomUpGoldenExtractor {};
    let golden_res = golden_extractor.extract(egraph, roots, cost_function, 0.0);

    if golden_res.choices.is_empty() {
        println!("  >> [\x1b[31mGolden Seed\x1b[0m] Extraction failed, cannot perform fallback restoration.");
        return golden_res;
    }

    let (_, mut pruned_golden_res) =
        golden_res.calculate_dag_cost_with_extraction_result(egraph, roots);

    if let Ok(json) = serde_json::to_string_pretty(&pruned_golden_res) {
        pruned_golden_res.dag_cost_json = Some(json);
    }

    println!(
        "  >> [\x1b[32mGolden Seed\x1b[0m] Restoration successful! Reconstructed DAG actual reachable nodes: \x1b[1;36m{}\x1b[0m",
        pruned_golden_res.choices.len(),
    );

    let pipeline_results = noEvaluate_LAC_candidates_parallel(
        vec![pruned_golden_res.clone()],
        egraph,
        cost_function,
        eqn_path,
        sa.work_dir.clone(),
        sa.sasimi_config.as_ref().unwrap(),
        derive_seed(sa.random_seed, 2),
    );

    let mut final_eqn = String::new();
    if let Ok(mut vec_res) = pipeline_results {
        if let Some((_, _, _, _, eqn)) = vec_res.pop() {
            final_eqn = eqn;
        }
    }

    persist_result_eqn(&sa.work_dir, &final_eqn);

    pruned_golden_res.abc_cost = Some(0.0);
    pruned_golden_res.best_eqn = Some(final_eqn);
    pruned_golden_res
}

/// Generate initial candidate set for SA.
/// If golden seed is enabled and golden structure exists, prioritize it as an initial candidate;
/// Otherwise fall back to pure random extractor.
fn build_initial_population(
    sa: &FasterBottomUpFastSimulatedAnnealingExtractorParallel,
    egraph: &EGraph,
    roots: &[ClassId],
    cost_function: Arc<str>,
    mutation_prob: f64,
    num_samples: u32,
) -> Vec<ExtractionResult> {
    let use_golden_seed = true;
    let mut init_vec = Vec::new();

    if use_golden_seed && !egraph.golden_choices.is_empty() {
        println!(
            "  >> [\x1b[33mGolden Seed\x1b[0m] Original topology genes detected ({} total), performing safe restoration...",
            egraph.golden_choices.len()
        );

        let golden_extractor = FasterBottomUpGoldenExtractor {};
        let golden_res = golden_extractor.extract(egraph, roots, cost_function.as_ref(), 0.0);

        if !golden_res.choices.is_empty() {
            let (_, mut pruned_golden_res) =
                golden_res.calculate_dag_cost_with_extraction_result(egraph, roots);

            if let Ok(json) = serde_json::to_string_pretty(&pruned_golden_res) {
                pruned_golden_res.dag_cost_json = Some(json);
            }

            println!(
                "  >> [\x1b[32mGolden Seed\x1b[0m] Restoration successful! Reconstructed DAG actual reachable nodes: \x1b[1;36m{}\x1b[0m",
                pruned_golden_res.choices.len(),
            );

            init_vec.push(pruned_golden_res);
        } else {
            println!("  >> [\x1b[31mGolden Seed\x1b[0m] Extraction failed, falling back to random solution.");
        }
    }

    if init_vec.is_empty() {
        let init_extractor: Arc<dyn Extractor + Send + Sync> =
            Arc::new(FasterBottomUpExtractorRandom {});

        init_vec = generate_base_solution_parallel(
            init_extractor,
            Arc::new(egraph.clone()),
            Arc::from(egraph.root_eclasses.clone()),
            cost_function,
            mutation_prob,
            num_samples,
            None,
            derive_seed(sa.random_seed, 1),
        );
    }

    init_vec
}

// ============================================================
// 4. Simulated Annealing main entrance
// ============================================================

impl Extractor for FasterBottomUpFastSimulatedAnnealingExtractorParallel {
    fn extract_par(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        cost_function: &str,
        mutation_prob: f64,
        num_samples: u32,
        total_iters: usize,
        eqn_path: &str,
    ) -> ExtractionResult {
        if total_iters == 0 {
            return restore_golden_when_no_sa(self, egraph, roots, cost_function, eqn_path);
        }

        assert!(num_samples > 0, "num_samples must be > 0");

        let cost_fn_arc: Arc<str> = Arc::from(cost_function);
        let mut rng = StdRng::seed_from_u64(derive_seed(self.random_seed, 0));
        let verbose_iter_log = true;

        // ------------------------------------------------------------
        // Step 1. Build and evaluate initial population
        // ------------------------------------------------------------
        let init_vec = build_initial_population(
            self,
            egraph,
            roots,
            cost_fn_arc.clone(),
            mutation_prob,
            num_samples,
        );

        let mut cand = evaluate_candidate_batch(
            init_vec,
            egraph,
            cost_function,
            eqn_path,
            self.work_dir.clone(),
            self.sasimi_config.as_ref(),
            derive_seed(self.random_seed, 2),
        );

        assert!(
            !cand.is_empty(),
            "initial candidate list is empty; please check candidate generation/evaluation"
        );

        sort_evaluated_candidates(&mut cand);

        let (mut cur_res, _cur_json, mut cur_cost, mut cur_v, mut cur_eqn) = cand.remove(0);
        let mut best_res = cur_res.clone();
        let mut best_cost = cur_cost;
        let mut best_v = cur_v.clone();
        let mut best_eqn = cur_eqn.clone();
        let base_cost = cur_cost;

        // ------------------------------------------------------------
        // Step 2. Initialize SA temperature schedule
        // ------------------------------------------------------------
        let p0: f64 = 0.80;
        let expected_delta: f64 = (base_cost * 0.01).clamp(5.0, 50.0);

        let initial_temp: f64 = expected_delta / (-p0.ln());
        let final_temp: f64 = 0.1;
        let cooling_rate = (final_temp / initial_temp).powf(1.0 / (total_iters as f64).max(1.0));
        let mut temperature = initial_temp.max(1e-9);

        println!(
            "\x1b[1;35m[Fast-SA Start]\x1b[0m BaseCost: {:.3} | T0: {:.3} | Samples: {} | MutProb: {:.2} | Cooling: {:.6}",
            base_cost, temperature, num_samples, mutation_prob, cooling_rate
        );

        // ------------------------------------------------------------
        // Step 3. SA main loop
        // ------------------------------------------------------------
        for iter in 0..total_iters {
            let iter_start = Instant::now();

            // 3.1 Generate neighbours around current solution.
            let gen_start = Instant::now();
            let neighbour_extractor = self.base.clone();
            let neigh_vec = generate_base_solution_parallel(
                neighbour_extractor,
                Arc::new(egraph.clone()),
                Arc::from(egraph.root_eclasses.clone()),
                cost_fn_arc.clone(),
                mutation_prob,
                num_samples,
                Some(Arc::new(cur_res.clone())),
                derive_seed(self.random_seed, 10_000 + iter as u64),
            );
            let gen_time = gen_start.elapsed();

            // 3.2 Evaluate neighbours.
            let eval_start = Instant::now();
            let mut cand_list = evaluate_candidate_batch(
                neigh_vec,
                egraph,
                cost_function,
                eqn_path,
                self.work_dir.clone(),
                self.sasimi_config.as_ref(),
                derive_seed(self.random_seed, 20_000 + iter as u64),
            );
            let eval_time = eval_start.elapsed();

            if cand_list.is_empty() {
                let total_time = iter_start.elapsed();
                println!(
                    "iter {:>2}/{} | gen={} | eval={} | total={} | \x1b[31mError: All candidates failed\x1b[0m",
                    iter + 1,
                    total_iters,
                    fmt_dur_ms(gen_time),
                    fmt_dur_ms(eval_time),
                    fmt_dur_ms(total_time),
                );

                temperature = (temperature * cooling_rate).max(final_temp);
                continue;
            }

            sort_evaluated_candidates(&mut cand_list);

            for (res, _, cost, v, eqn) in &cand_list {
                if *cost < best_cost {
                    best_cost = *cost;
                    best_res = res.clone();
                    best_v = v.clone();
                    best_eqn = eqn.clone();
                }
            }

            // 3.3 Select one neighbour according to temperature-weighted sampling.
            let (sel_res, _sel_json, sel_cost, sel_v, sel_eqn) = {
                let min_cost_batch = cand_list.first().unwrap().2;
                let weights: Vec<f64> = cand_list
                    .iter()
                    .map(|(_, _, c, _, _)| {
                        let x = (-(c - min_cost_batch) / temperature).exp();
                        if x.is_finite() && x > 0.0 { x } else { 0.0 }
                    })
                    .collect();

                let idx = match WeightedIndex::new(&weights) {
                    Ok(d) => d.sample(&mut rng),
                    Err(_) => 0,
                };
                cand_list[idx].clone()
            };

            // 3.4 Accept / reject.
            let cost_diff = sel_cost - cur_cost;
            let accept_prob = if cost_diff <= 0.0 {
                1.0
            } else {
                (-cost_diff / temperature).exp()
            };
            let accept = cost_diff <= 0.0 || rng.gen::<f64>() < accept_prob;

            if verbose_iter_log {
                log_sa_iteration(
                    iter,
                    total_iters,
                    iter_start,
                    gen_time,
                    eval_time,
                    temperature,
                    cur_cost,
                    best_cost,
                    sel_cost,
                    &cand_list,
                    &cur_res,
                    &sel_res,
                    egraph,
                    accept_prob,
                    accept,
                );
            }

            if accept {
                cur_res = sel_res;
                cur_cost = sel_cost;
                cur_v = sel_v;
                cur_eqn = sel_eqn;
            }

            temperature = (temperature * cooling_rate).max(final_temp);
        }

        // ------------------------------------------------------------
        // Step 4. Finalize best result
        // ------------------------------------------------------------
        println!(
            "\x1b[1;32m[Extraction Finished]\x1b[0m >> Base: {:.3} | Best: {:.3} | Improvement: \x1b[1;31m{:.2}%\x1b[0m",
            base_cost,
            best_cost,
            100.0 * (base_cost - best_cost) / base_cost.max(1.0)
        );

        persist_result_eqn(&self.work_dir, &best_eqn);

        if self.sasimi_config.is_none() && !best_v.is_empty() {
            let _ = clean_tmp_verilog(&best_v);
        }

        best_res.abc_cost = Some(best_cost);
        best_res.best_eqn = Some(best_eqn);
        best_res
    }
}

// ============================================================
// 5. Parallel candidate generation
// ============================================================
pub fn generate_base_solution_parallel(
    extractor: Arc<dyn Extractor + Send + Sync>,
    egraph: Arc<EGraph>,
    root_eclasses: Arc<[ClassId]>,
    cost_function: Arc<str>,
    mutation_prob: f64,
    num_samples: u32,
    initial_result: Option<Arc<ExtractionResult>>,
    base_seed: u64,
) -> Vec<ExtractionResult> {
    let total_workers = num_samples as usize;
    let (result_sender, result_receiver) = channel::<(usize, ExtractionResult)>();

    // 0 = not started
    // 1 = running
    // 2 = finished_empty_raw
    // 3 = finished_empty_pruned
    // 4 = finished_sent
    // 9 = panicked
    let worker_states: Arc<Vec<AtomicU8>> = Arc::new(
        (0..total_workers)
            .map(|_| AtomicU8::new(0))
            .collect::<Vec<_>>(),
    );

    run_extract_result_parallel(
        extractor,
        egraph,
        root_eclasses,
        cost_function,
        mutation_prob,
        num_samples,
        result_sender,
        initial_result,
        base_seed,
        Arc::clone(&worker_states),
    );

    let mut results: Vec<(usize, ExtractionResult)> = Vec::new();
    let watchdog_interval = Duration::from_secs(30);

    loop {
        match result_receiver.recv_timeout(watchdog_interval) {
            Ok((sample_idx, result)) => {
                results.push((sample_idx, result));
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if extract_watchdog_enabled() {
                    let mut not_started = Vec::new();
                    let mut running = Vec::new();
                    let mut empty_raw = Vec::new();
                    let mut empty_pruned = Vec::new();
                    let mut sent = Vec::new();
                    let mut panicked = Vec::new();

                    for (idx, st) in worker_states.iter().enumerate() {
                        match st.load(AtomicOrdering::Relaxed) {
                            0 => not_started.push(idx),
                            1 => running.push(idx),
                            2 => empty_raw.push(idx),
                            3 => empty_pruned.push(idx),
                            4 => sent.push(idx),
                            9 => panicked.push(idx),
                            _ => {}
                        }
                    }

                    eprintln!(
                        "[extract-watchdog] waited {:?} | sent={}/{} | running={:?} | not_started={:?} | empty_raw={:?} | empty_pruned={:?} | panicked={:?}",
                        watchdog_interval,
                        sent.len(),
                        total_workers,
                        running,
                        not_started,
                        empty_raw,
                        empty_pruned,
                        panicked,
                    );
                }

                // If all workers finished (including empty return and panic), drain remaining messages and exit
                let finished_cnt = worker_states
                    .iter()
                    .filter(|s| {
                        matches!(
                            s.load(AtomicOrdering::Relaxed),
                            2 | 3 | 4 | 9
                        )
                    })
                    .count();

                if finished_cnt == total_workers {
                    for msg in result_receiver.try_iter() {
                        results.push(msg);
                    }
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                break;
            }
        }
    }

    results.sort_by_key(|(sample_idx, _)| *sample_idx);
    results.into_iter().map(|(_, result)| result).collect()
}

pub fn run_extract_result_parallel(
    extractor: Arc<dyn Extractor + Send + Sync>,
    egraph: Arc<EGraph>,
    roots: Arc<[ClassId]>,
    cost_function: Arc<str>,
    mutation_prob: f64,
    num_samples: u32,
    result_channel: Sender<(usize, ExtractionResult)>,
    initial_result: Option<Arc<ExtractionResult>>,
    base_seed: u64,
    worker_states: Arc<Vec<AtomicU8>>,
) {
    let pool = get_or_init_pool();

    for sample_idx in 0..(num_samples as usize) {
        let extractor = Arc::clone(&extractor);
        let egraph = Arc::clone(&egraph);
        let roots = Arc::clone(&roots);
        let cost_function = Arc::clone(&cost_function);
        let result_channel = result_channel.clone();
        let init_clone = initial_result.clone();
        let sample_seed = derive_seed(base_seed, sample_idx as u64);
        let worker_states = Arc::clone(&worker_states);

        pool.spawn(move || {
            worker_states[sample_idx].store(1, AtomicOrdering::Relaxed);

            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if extract_watchdog_enabled() {
                    eprintln!("[sample {:02}] start", sample_idx);
                }

                let raw_result = with_sample_seed(sample_seed, || {
                    if let Some(init_arc) = init_clone {
                        extractor.extract_incremental(
                            &egraph,
                            roots.as_ref(),
                            &cost_function,
                            mutation_prob,
                            init_arc.as_ref(),
                        )
                    } else {
                        extractor.extract(
                            &egraph,
                            roots.as_ref(),
                            &cost_function,
                            mutation_prob,
                        )
                    }
                });

                // Discard empty results directly
                if raw_result.choices.is_empty() {
                    return None::<(u8, ExtractionResult)>;
                }

                let (_dag_cost, mut pruned_result) =
                    raw_result.calculate_dag_cost_with_extraction_result(
                        &egraph,
                        roots.as_ref(),
                    );

                if pruned_result.choices.is_empty() {
                    return Some((3u8, ExtractionResult::default()));
                }

                match to_string_pretty(&pruned_result) {
                    Ok(json) => pruned_result.dag_cost_json = Some(json),
                    Err(e) => {
                        eprintln!(
                            "failed to serialize DAG cost extraction result: {}",
                            e
                        );
                        pruned_result.dag_cost_json = None;
                    }
                }

                Some((4u8, pruned_result))
            }));

            match outcome {
                Ok(None) => {
                    worker_states[sample_idx].store(2, AtomicOrdering::Relaxed);
                    if extract_watchdog_enabled() {
                        eprintln!("[sample {:02}] finish(empty_raw)", sample_idx);
                    }
                }
                Ok(Some((3, _))) => {
                    worker_states[sample_idx].store(3, AtomicOrdering::Relaxed);
                    if extract_watchdog_enabled() {
                        eprintln!("[sample {:02}] finish(empty_pruned)", sample_idx);
                    }
                }
                Ok(Some((4, pruned_result))) => {
                    worker_states[sample_idx].store(4, AtomicOrdering::Relaxed);
                    let _ = result_channel.send((sample_idx, pruned_result));
                    if extract_watchdog_enabled() {
                        eprintln!("[sample {:02}] finish(sent)", sample_idx);
                    }
                }
                Ok(Some((_other, _))) => {
                    worker_states[sample_idx].store(9, AtomicOrdering::Relaxed);
                    eprintln!("[sample {:02}] finish(unexpected_state)", sample_idx);
                }
                Err(_) => {
                    worker_states[sample_idx].store(9, AtomicOrdering::Relaxed);
                    eprintln!("[sample {:02}] PANIC during extraction", sample_idx);
                }
            }
        });
    }
}

// ============================================================
// 6. Extraction core
// ============================================================

/// Relaxed cost type used during Bellman-Ford-like propagation.
#[derive(Clone, Copy)]
enum RelaxCostType {
    Sum,
    Depth,
}

fn parse_cost_type(cost_function: &str) -> RelaxCostType {
    match cost_function {
        "node_sum_cost" | "aigArea" => RelaxCostType::Sum,
        "node_depth_cost" | "aigDepth" => RelaxCostType::Depth,
        _ => panic!("Unknown cost function: {}", cost_function),
    }
}

type ParentIndex = IndexMap<ClassId, Vec<NodeId>>;

fn build_parent_index_uncached(egraph: &EGraph) -> ParentIndex {
    let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());
    let n2c = |nid: &NodeId| egraph.nid_to_cid(nid).clone();

    for class in egraph.classes().values() {
        parents.insert(class.id.clone(), Vec::new());
    }

    for class in egraph.classes().values() {
        for node in &class.nodes {
            for child in &egraph[node].children {
                parents.entry(n2c(child)).or_default().push(node.clone());
            }
        }
    }

    parents
}

thread_local! {
    static TLS_PARENT_INDEX: Cell<*const ParentIndex> = const { Cell::new(std::ptr::null()) };
}

#[inline]
fn with_parent_index<T>(parent_index: &Arc<ParentIndex>, f: impl FnOnce() -> T) -> T {
    TLS_PARENT_INDEX.with(|cell| {
        let old = cell.replace(Arc::as_ptr(parent_index));
        let out = f();
        cell.set(old);
        out
    })
}

#[inline]
fn current_parent_index() -> Option<&'static ParentIndex> {
    TLS_PARENT_INDEX.with(|cell| {
        let ptr = cell.get();
        if ptr.is_null() {
            None
        } else {
            // Safety note:
            // This pointer comes from Arc<ParentIndex> held by the current batch,
            // run_extract_result_parallel ensures during the entire execution of the worker closure,
            // the Arc stays alive, so reading here is safe.
            Some(unsafe { &*ptr })
        }
    })
}


/// Estimate the local cost of a node based on relaxed children costs.
/// If the class is marked as preferred choice, add soft penalty to other choices.
fn eval_node_cost_biased(
    egraph: &EGraph,
    node_id: &NodeId,
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    preferred_choices: &FxHashMap<ClassId, NodeId>,
    non_preferred_penalty: f64,
) -> Cost {
    let dummy = ExtractionResult::default();
    let node = &egraph[node_id];

    let base_cost = match cost_type {
        RelaxCostType::Sum => dummy.node_sum_cost(egraph, node, costs),
        RelaxCostType::Depth => dummy.node_depth_cost(egraph, node, costs),
    };

    if base_cost == INFINITY {
        return INFINITY;
    }

    let class_id = egraph.nid_to_cid(node_id);
    let penalty = match preferred_choices.get(class_id) {
        Some(preferred_nid) if preferred_nid == node_id => 0.0,
        Some(_) => non_preferred_penalty,
        None => 0.0,
    };

    let mut cost_val = base_cost.into_inner() + penalty;
    if cost_val > 1e15 {
        cost_val = 1e15;
    }

    Cost::new(cost_val).unwrap()
}

/// Phase 1:
/// Perform Bellman-Ford / chaotic-relaxation style cost relaxation on e-graph.
/// This phase only propagates cost, without committing choices.
fn relax_costs_only_biased(
    egraph: &EGraph,
    cost_type: RelaxCostType,
    preferred_choices: &FxHashMap<ClassId, NodeId>,
    non_preferred_penalty: f64,
    max_relax_updates: usize,
) -> FxHashMap<ClassId, Cost> {
    let total_start = Instant::now();

    let n2c = |nid: &NodeId| egraph.nid_to_cid(nid).clone();

    let t_parent = Instant::now();
    let parents_local;
    let parents: &ParentIndex = match current_parent_index() {
        Some(p) => p,
        None => {
            // Fallback: if not called inside generate_base_solution_parallel worker,
            // fallback to local build to ensure semantic correctness.
            parents_local = build_parent_index_uncached(egraph);
            &parents_local
        }
    };
    let parent_time = t_parent.elapsed();

    let t_leaf_init = Instant::now();
    let mut analysis_pending = UniqueQueue::default();
    let mut costs = FxHashMap::<ClassId, Cost>::with_capacity_and_hasher(
        egraph.classes().len(),
        Default::default(),
    );

    let mut initial_leaf_count = 0usize;
    for class in egraph.classes().values() {
        for node in &class.nodes {
            if egraph[node].is_leaf() {
                analysis_pending.insert(node.clone());
                initial_leaf_count += 1;
            }
        }
    }
    let leaf_init_time = t_leaf_init.elapsed();

    let t_relax = Instant::now();
    let mut relax_updates = 0usize;
    let mut pop_count = 0usize;
    let mut parent_requeues = 0usize;

    while let Some(node_id) = analysis_pending.pop() {
        pop_count += 1;

        let class_id = n2c(&node_id);
        let prev_cost = costs.get(&class_id).copied().unwrap_or(INFINITY);

        let cost = eval_node_cost_biased(
            egraph,
            &node_id,
            cost_type,
            &costs,
            preferred_choices,
            non_preferred_penalty,
        );

        if cost < prev_cost {
            costs.insert(class_id.clone(), cost);
            relax_updates += 1;

            if relax_updates >= max_relax_updates {
                break;
            }

            if let Some(ps) = parents.get(&class_id) {
                parent_requeues += ps.len();
                analysis_pending.extend(ps.iter().cloned());
            }
        }
    }
    let relax_time = t_relax.elapsed();

    if gen_profile_enabled() {
        let cost_name = match cost_type {
            RelaxCostType::Sum => "sum",
            RelaxCostType::Depth => "depth",
        };

        println!(
            "[relax][{}] parent={} leaf_init={} relax={} total={} | classes={} parents={} pref={} penalty={:.3} | leaves={} pops={} updates={} requeues={} costs={} max_updates={}",
            cost_name,
            fmt_dur_ms(parent_time),
            fmt_dur_ms(leaf_init_time),
            fmt_dur_ms(relax_time),
            fmt_dur_ms(total_start.elapsed()),
            egraph.classes().len(),
            parents.len(),
            preferred_choices.len(),
            non_preferred_penalty,
            initial_leaf_count,
            pop_count,
            relax_updates,
            parent_requeues,
            costs.len(),
            max_relax_updates,
        );
    }

    costs
}

/// Sort candidate nodes in an e-class:
/// First by relaxed cost, ascending;
/// Then with minimal jitter for random tie-break on similar costs;
/// preferred choice takes priority on same cost.
fn build_candidate_order_biased<R: Rng + ?Sized>(
    egraph: &EGraph,
    cid: &ClassId,
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    preferred_choices: &FxHashMap<ClassId, NodeId>,
    non_preferred_penalty: f64,
    mutation_prob: f64,
    rng: &mut R,
) -> Vec<NodeId> {
    let class = match egraph.classes().get(cid) {
        Some(c) => c,
        None => return Vec::new(),
    };

    // ------------------------------------------------------------
    // Small e-class: keep original 'full sort' behavior to avoid excessive truncation
    // ------------------------------------------------------------
    if class.nodes.len() <= 16 {
        let mut scored: Vec<(NodeId, f64, bool)> = Vec::new();

        for nid in &class.nodes {
            let c = eval_node_cost_biased(
                egraph,
                nid,
                cost_type,
                costs,
                preferred_choices,
                non_preferred_penalty,
            );
            if c == INFINITY {
                continue;
            }

            let is_preferred = preferred_choices.get(cid) == Some(nid);
            let jitter = if mutation_prob > 0.0 {
                rng.gen::<f64>() * 1e-6 * mutation_prob
            } else {
                0.0
            };

            scored.push((nid.clone(), c.into_inner() + jitter, is_preferred));
        }

        scored.sort_by(|a, b| {
            a.1.partial_cmp(&b.1)
                .unwrap_or(Ordering::Equal)
                .then_with(|| b.2.cmp(&a.2))
        });

        return scored.into_iter().map(|(nid, _, _)| nid).collect();
    }

    // ------------------------------------------------------------
    // Large e-class: only keep a very small top-K
    // ------------------------------------------------------------
    let top_k = if class.nodes.len() > 2048 {
        8
    } else if class.nodes.len() > 512 {
        12
    } else {
        16
    };

    // best: always keep 'current optimal top_k candidates', ascending by score
    let mut best: Vec<(NodeId, f64, bool)> = Vec::with_capacity(top_k + 1);

    // keep an extra preferred fallback to prevent preferred node from dropping out of shortlist
    let mut preferred_fallback: Option<(NodeId, f64, bool)> = None;

    for nid in &class.nodes {
        let c = eval_node_cost_biased(
            egraph,
            nid,
            cost_type,
            costs,
            preferred_choices,
            non_preferred_penalty,
        );
        if c == INFINITY {
            continue;
        }

        let is_preferred = preferred_choices.get(cid) == Some(nid);
        let jitter = if mutation_prob > 0.0 {
            rng.gen::<f64>() * 1e-6 * mutation_prob
        } else {
            0.0
        };
        let score = c.into_inner() + jitter;

        let item = (nid.clone(), score, is_preferred);

        // Update preferred fallback
        if is_preferred {
            match &preferred_fallback {
                Some((_, old_score, _)) if score >= *old_score => {}
                _ => preferred_fallback = Some(item.clone()),
            }
        }

        // Insert into best (keep ascending); since top_k is small, O(K) insert is acceptable
        let pos = best.partition_point(|x| {
            x.1 < score || (x.1 == score && (x.2 && !is_preferred))
        });

        if pos < top_k {
            best.insert(pos, item);
            if best.len() > top_k {
                best.pop();
            }
        } else if best.len() < top_k {
            best.push(item);
        }
    }

    if best.is_empty() {
        return Vec::new();
    }

    let mut ordered: Vec<NodeId> = best.iter().map(|(nid, _, _)| nid.clone()).collect();

    // If preferred fallback is not in top-k, append it
    if let Some((pref_nid, _, _)) = preferred_fallback {
        if !ordered.iter().any(|nid| nid == &pref_nid) {
            ordered.push(pref_nid);
        }
    }

    ordered
}

/// Phase 2:
/// recursively build a specific, minimal-cycle choice graph from roots based on known relaxed costs.
/// Use visiting set to reject back-edges on current DFS path.
fn try_build_acyclic_choice_biased<R: Rng + ?Sized>(
    egraph: &EGraph,
    cid: &ClassId,
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    preferred_choices: &FxHashMap<ClassId, NodeId>,
    non_preferred_penalty: f64,
    result: &mut ExtractionResult,
    visiting: &mut FxHashSet<ClassId>,
    mutation_prob: f64,
    rng: &mut R,
    prof: &mut AcyclicBuildProfile,
    trail: &mut Vec<ClassId>,
) -> bool {
    prof.recursive_calls += 1;

    // Revisit on current DFS path => cycle
    if visiting.contains(cid) {
        prof.cycle_hits += 1;
        return false;
    }

    // Already selected choice for this class, reuse directly
    if result.choices.contains_key(cid) {
        prof.memo_hits += 1;
        return true;
    }

    visiting.insert(cid.clone());

    let t_order = Instant::now();
    let candidate_order = build_candidate_order_biased(
        egraph,
        cid,
        cost_type,
        costs,
        preferred_choices,
        non_preferred_penalty,
        mutation_prob,
        rng,
    );
    prof.candidate_order_time += t_order.elapsed();
    prof.candidate_order_calls += 1;
    prof.candidate_count_sum += candidate_order.len();
    prof.candidate_count_max = prof.candidate_count_max.max(candidate_order.len());

    if candidate_order.is_empty() {
        visiting.remove(cid);
        prof.branch_failures += 1;
        return false;
    }

    for node_id in candidate_order {
        let node = &egraph[&node_id];

        // Use current trail position as rollback point
        let checkpoint = trail.len();
        let mut ok = true;

        for child_nid in &node.children {
            let child_cid = egraph.nid_to_cid(child_nid).clone();

            if !try_build_acyclic_choice_biased(
                egraph,
                &child_cid,
                cost_type,
                costs,
                preferred_choices,
                non_preferred_penalty,
                result,
                visiting,
                mutation_prob,
                rng,
                prof,
                trail,
            ) {
                prof.child_failures += 1;
                ok = false;

                // Rollback all choices newly added during this node trial
                rollback_choices_from_trail(result, trail, checkpoint);
                break;
            }
        }

        if ok {
            result.choose(cid.clone(), node_id.clone());
            trail.push(cid.clone());
            prof.successful_commits += 1;

            visiting.remove(cid);
            return true;
        }
    }

    visiting.remove(cid);
    prof.branch_failures += 1;
    false
}

fn get_root_list(egraph: &EGraph, roots: &[ClassId]) -> Vec<ClassId> {
    if roots.is_empty() {
        egraph.classes().values().map(|c| c.id.clone()).collect()
    } else {
        roots.to_vec()
    }
}

/// Final fallback check: verify if reachable choice graph from roots has cycles.
fn verify_legal_result(
    egraph: &EGraph,
    roots: &[ClassId],
    result: &ExtractionResult,
) -> bool {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mark {
        Gray,
        Black,
    }

    fn dfs(
        egraph: &EGraph,
        cid: &ClassId,
        result: &ExtractionResult,
        marks: &mut FxHashMap<ClassId, Mark>,
    ) -> bool {
        match marks.get(cid).copied() {
            Some(Mark::Gray) => return false, // cycle
            Some(Mark::Black) => return true, // already checked
            None => {}
        }

        let nid = match result.choices.get(cid) {
            Some(n) => n,
            None => return false, // incomplete
        };

        marks.insert(cid.clone(), Mark::Gray);

        for child_nid in &egraph[nid].children {
            let child_cid = egraph.nid_to_cid(child_nid).clone();
            if !dfs(egraph, &child_cid, result, marks) {
                return false;
            }
        }

        marks.insert(cid.clone(), Mark::Black);
        true
    }

    let root_list = get_root_list(egraph, roots);

    if root_list.is_empty() {
        return true;
    }

    let mut marks = FxHashMap::<ClassId, Mark>::default();
    for root in &root_list {
        if !dfs(egraph, root, result, &mut marks) {
            return false;
        }
    }

    true
}

/// Repeatedly try to extract an acyclic result from roots;
/// If completely failed, return the result 'covering most classes' as degraded output.
fn extract_acyclic_from_roots_with_retries<R: Rng + ?Sized>(
    egraph: &EGraph,
    roots: &[ClassId],
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    preferred_choices: &FxHashMap<ClassId, NodeId>,
    non_preferred_penalty: f64,
    mutation_prob: f64,
    rng: &mut R,
) -> Option<ExtractionResult> {
    let total_start = Instant::now();
    let root_list = get_root_list(egraph, roots);
    let retry_budget = if mutation_prob > 0.0 { 8 } else { 2 };

    let mut prof = AcyclicBuildProfile {
        retry_budget,
        ..Default::default()
    };

    for retry_idx in 0..retry_budget {
        prof.retries_started += 1;

        let retry_start = Instant::now();
        let mut result = ExtractionResult::default();
        let mut visiting = FxHashSet::<ClassId>::default();
        let mut trail = Vec::<ClassId>::new();
        let mut ok = true;

        for root in &root_list {
            let checkpoint = trail.len();

            if !try_build_acyclic_choice_biased(
                egraph,
                root,
                cost_type,
                costs,
                preferred_choices,
                non_preferred_penalty,
                &mut result,
                &mut visiting,
                mutation_prob,
                rng,
                &mut prof,
                &mut trail,
            ) {
                rollback_choices_from_trail(&mut result, &mut trail, checkpoint);
                ok = false;
                break;
            }
        }

        let t_verify = Instant::now();
        let legal = ok && verify_legal_result(egraph, roots, &result);
        prof.verify_calls += 1;
        prof.verify_time += t_verify.elapsed();

        if gen_profile_enabled() {
            println!(
                "[acyclic/retry {:>2}/{}] build={} ok={} legal={} partial_choices={}",
                retry_idx + 1,
                retry_budget,
                fmt_dur_ms(retry_start.elapsed()),
                ok,
                legal,
                result.choices.len(),
            );
        }

        if legal {
            prof.retries_succeeded_at = Some(retry_idx + 1);

            if gen_profile_enabled() {
                println!(
                    "[acyclic] total={} mutation_prob={:.3} non_pref_penalty={:.3}",
                    fmt_dur_ms(total_start.elapsed()),
                    mutation_prob,
                    non_preferred_penalty,
                );
            }

            prof.print_summary(root_list.len(), Some(result.choices.len()));
            return Some(result);
        }
    }

    if gen_profile_enabled() {
        println!(
            "[acyclic] total={} mutation_prob={:.3} non_pref_penalty={:.3} -> FAILED",
            fmt_dur_ms(total_start.elapsed()),
            mutation_prob,
            non_preferred_penalty,
        );
    }

    prof.print_summary(root_list.len(), None);
    None
}

fn collect_reachable_choice_map(
    egraph: &EGraph,
    roots: &[ClassId],
    result: &ExtractionResult,
) -> FxHashMap<ClassId, NodeId> {
    let mut reachable_choices = FxHashMap::<ClassId, NodeId>::default();
    let mut visited = FxHashSet::<ClassId>::default();
    let mut stack: Vec<ClassId> = if roots.is_empty() {
        egraph.root_eclasses.to_vec()
    } else {
        roots.to_vec()
    };

    while let Some(cid) = stack.pop() {
        if !visited.insert(cid.clone()) {
            continue;
        }

        if let Some(nid) = result.choices.get(&cid) {
            reachable_choices.insert(cid.clone(), nid.clone());

            let node = &egraph[nid];
            for child_nid in &node.children {
                stack.push(egraph.nid_to_cid(child_nid).clone());
            }
        }
    }

    reachable_choices
}

// ============================================================
// 7. Concrete extractor implementations
// ============================================================
impl Extractor for FasterBottomUpGoldenExtractor {
    fn extract(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        cost_function: &str,
        mutation_prob: f64,
    ) -> ExtractionResult {
        let cost_type = parse_cost_type(cost_function);

        // Golden is just a preference, not a hard constraint.
        let mut preferred_choices = FxHashMap::<ClassId, NodeId>::default();
        for (cid, nid) in egraph.golden_choices.iter() {
            preferred_choices.insert(cid.clone(), nid.clone());
        }

        let non_preferred_penalty = 50.0;
        let max_relax_updates = egraph.classes().len().max(1) * 10;

        let costs = relax_costs_only_biased(
            egraph,
            cost_type,
            &preferred_choices,
            non_preferred_penalty,
            max_relax_updates,
        );

        let mut rng = make_rng(0xA11CE_1001);

        extract_acyclic_from_roots_with_retries(
            egraph,
            roots,
            cost_type,
            &costs,
            &preferred_choices,
            non_preferred_penalty,
            mutation_prob,
            &mut rng,
        )
        .unwrap_or_default()
    }
}

impl Extractor for FasterBottomUpExtractorRandom {
    fn extract(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        cost_function: &str,
        mutation_prob: f64,
    ) -> ExtractionResult {
        let cost_type = parse_cost_type(cost_function);

        let preferred_choices = FxHashMap::<ClassId, NodeId>::default();
        let non_preferred_penalty = 0.0;
        let max_relax_updates = egraph.classes().len().max(1) * 128;

        let costs = relax_costs_only_biased(
            egraph,
            cost_type,
            &preferred_choices,
            non_preferred_penalty,
            max_relax_updates,
        );

        let mut rng = rand::thread_rng();

        extract_acyclic_from_roots_with_retries(
            egraph,
            roots,
            cost_type,
            &costs,
            &preferred_choices,
            non_preferred_penalty,
            mutation_prob,
            &mut rng,
        )
        .unwrap_or_default()
    }
}

impl Extractor for FasterBottomUpExtractorRandomIncremental {
    fn extract_incremental(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        cost_function: &str,
        mutation_prob: f64,
        prev: &ExtractionResult,
    ) -> ExtractionResult {
        fn collect_reachable_classes_and_selected_parents(
            egraph: &EGraph,
            roots: &[ClassId],
            prev: &ExtractionResult,
        ) -> (Vec<ClassId>, FxHashMap<ClassId, FxHashSet<ClassId>>) {
            let mut reachable = Vec::<ClassId>::new();
            let mut visited = FxHashSet::<ClassId>::default();
            let mut parent_classes = FxHashMap::<ClassId, FxHashSet<ClassId>>::default();

            let mut stack: Vec<ClassId> = if roots.is_empty() {
                prev.choices.keys().cloned().collect()
            } else {
                roots.to_vec()
            };

            while let Some(cid) = stack.pop() {
                if !visited.insert(cid.clone()) {
                    continue;
                }
                reachable.push(cid.clone());

                if let Some(nid) = prev.choices.get(&cid) {
                    let node = &egraph[nid];
                    for child_nid in &node.children {
                        let child_cid = egraph.nid_to_cid(child_nid).clone();
                        parent_classes
                            .entry(child_cid.clone())
                            .or_default()
                            .insert(cid.clone());
                        stack.push(child_cid);
                    }
                }
            }

            (reachable, parent_classes)
        }

        let total_start = Instant::now();
        let cost_type = parse_cost_type(cost_function);
        let mut rng = rand::thread_rng();

        // Define local neighborhood on prev's currently reachable DAG.
        let destruction_ratio = 0.05_f64;

        // 1) collect reachable / parent relation
        let t_collect = Instant::now();
        let (reachable_classes, selected_parent_classes) =
            collect_reachable_classes_and_selected_parents(egraph, roots, prev);
        let collect_time = t_collect.elapsed();

        if reachable_classes.is_empty() {
            if gen_profile_enabled() {
                println!(
                    "[inc] collect={} total={} reachable=0 -> return prev",
                    fmt_dur_ms(collect_time),
                    fmt_dur_ms(total_start.elapsed()),
                );
            }
            return prev.clone();
        }

        // 2) construct destroy / affected / preferred
        let t_prepare = Instant::now();

        let root_set: FxHashSet<ClassId> = roots.iter().cloned().collect();

        let mutable_classes: Vec<ClassId> = reachable_classes
            .iter()
            .filter(|cid| !root_set.contains(*cid))
            .cloned()
            .collect();

        if mutable_classes.is_empty() {
            if gen_profile_enabled() {
                println!(
                    "[inc] collect={} prepare={} total={} reachable={} mutable=0 -> return prev",
                    fmt_dur_ms(collect_time),
                    fmt_dur_ms(t_prepare.elapsed()),
                    fmt_dur_ms(total_start.elapsed()),
                    reachable_classes.len(),
                );
            }
            return prev.clone();
        }

        let destroy_count = ((mutable_classes.len() as f64) * destruction_ratio)
            .ceil()
            .max(1.0) as usize;

        let destroy_seeds: FxHashSet<ClassId> = mutable_classes
            .choose_multiple(&mut rng, destroy_count.min(mutable_classes.len()))
            .into_iter()
            .cloned()
            .collect();

        // (Translated) comment omitted
        let mut affected_classes = destroy_seeds.clone();
        let mut worklist: Vec<ClassId> = destroy_seeds.iter().cloned().collect();

        while let Some(cid) = worklist.pop() {
            if let Some(parents) = selected_parent_classes.get(&cid) {
                for p in parents {
                    if affected_classes.insert(p.clone()) {
                        worklist.push(p.clone());
                    }
                }
            }
        }

        // (Translated) comment omitted
        let mut preferred_choices = FxHashMap::<ClassId, NodeId>::default();
        for cid in &reachable_classes {
            if affected_classes.contains(cid) {
                continue;
            }
            if let Some(nid) = prev.choices.get(cid) {
                preferred_choices.insert(cid.clone(), nid.clone());
            }
        }

        let non_preferred_penalty = 0.25_f64;
        let max_relax_updates = egraph.classes().len().max(1) * 128;
        let prepare_time = t_prepare.elapsed();

        // (Translated) comment omitted
        let t_relax = Instant::now();
        let costs = relax_costs_only_biased(
            egraph,
            cost_type,
            &preferred_choices,
            non_preferred_penalty,
            max_relax_updates,
        );
        let relax_time = t_relax.elapsed();

        // (Translated) comment omitted
        let t_rebuild = Instant::now();
        let rebuilt = extract_acyclic_from_roots_with_retries(
            egraph,
            roots,
            cost_type,
            &costs,
            &preferred_choices,
            non_preferred_penalty,
            mutation_prob,
            &mut rng,
        );
        let rebuild_time = t_rebuild.elapsed();

        let total_time = total_start.elapsed();

        if gen_profile_enabled() {
            let cost_name = match cost_type {
                RelaxCostType::Sum => "sum",
                RelaxCostType::Depth => "depth",
            };

            println!(
                "[inc][{}] collect={} prepare={} relax={} rebuild={} total={} | reachable={} mutable={} destroy={} affected={} preferred={} parent_sets={} costs={} mut_prob={:.3}",
                cost_name,
                fmt_dur_ms(collect_time),
                fmt_dur_ms(prepare_time),
                fmt_dur_ms(relax_time),
                fmt_dur_ms(rebuild_time),
                fmt_dur_ms(total_time),
                reachable_classes.len(),
                mutable_classes.len(),
                destroy_seeds.len(),
                affected_classes.len(),
                preferred_choices.len(),
                selected_parent_classes.len(),
                costs.len(),
                mutation_prob,
            );
        }

        match rebuilt {
            Some(res) => res,
            None => prev.clone(),
        }
    }
}

// ============================================================
// 8. Misc helpers
// ============================================================

pub fn run_random_based_extraction(
    extractor: Arc<dyn Extractor + Send + Sync>,
    egraph: Arc<EGraph>,
    root_eclasses: Arc<[ClassId]>,
    cost_function: Arc<str>,
    mutation_prob: f64,
    num_samples: u32,
    modified_name_for_dag_cost: &str,
    base_seed: u64,
) {
    let extraction_results = generate_base_solution_parallel(
        extractor,
        egraph.clone(),
        root_eclasses.clone(),
        cost_function,
        mutation_prob,
        num_samples,
        None,
        base_seed,
    );

    let modified_name_for_dag_cost = modify_filename(
        modified_name_for_dag_cost,
        "out_dag_json/",
        "random_out_dag_json/",
    );

    for (i, extraction_result) in extraction_results.iter().enumerate() {
        let (_dag_cost, dag_cost_extraction_result_depth) =
            extraction_result.calculate_dag_cost_with_extraction_result(&egraph, &root_eclasses);
        let dag_cost_file_name = modify_filename(
            &modified_name_for_dag_cost,
            ".json",
            &format!("_{}.json", i),
        );
        write_json_result(&dag_cost_file_name, &dag_cost_extraction_result_depth);
    }
}

fn modify_filename(filename: &str, old_prefix: &str, new_prefix: &str) -> String {
    filename.replacen(old_prefix, new_prefix, 1)
}

fn write_json_result<T: serde::Serialize>(filename: &str, data: &T) {
    if let Ok(json_result) = to_string_pretty(data) {
        let _ = fs::write(filename, json_result);
    }
}

#[allow(dead_code)]
fn update_json_buffers_in_result(result: &mut ExtractionResult, egraph: &EGraph) {
    if let Ok(tree_cost_json) = to_string_pretty(&result) {
        result.tree_cost_json = Some(tree_cost_json);
    }
    let (_dag_cost, dag_cost_extraction_result) =
        result.calculate_dag_cost_with_extraction_result(egraph, &egraph.root_eclasses);
    if let Ok(dag_cost_json) = to_string_pretty(&dag_cost_extraction_result) {
        result.dag_cost_json = Some(dag_cost_json);
    }
}

// (Translated) comment omitted
fn clean_tmp_verilog(keep: &str) -> std::io::Result<()> {
    for entry in std::fs::read_dir(".")? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();

        if name.starts_with("tmp_") && name.ends_with(".v") && name != keep {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}

fn fmt_dur_ms(d: Duration) -> String {
    format!("{:>8.3}ms", d.as_secs_f64() * 1000.0)
}

const GEN_PROFILE: bool = false;

#[inline]
fn gen_profile_enabled() -> bool {
    GEN_PROFILE
}

#[inline]
fn extract_watchdog_enabled() -> bool {
    GEN_PROFILE
}

fn rollback_choices_from_trail(
    result: &mut ExtractionResult,
    trail: &mut Vec<ClassId>,
    checkpoint: usize,
) {
    while trail.len() > checkpoint {
        if let Some(cid) = trail.pop() {
            result.choices.remove(&cid);
        }
    }
}

// (Translated) comment omitted
#[derive(Clone)]
#[cfg_attr(feature = "serde-1", derive(Serialize, Deserialize))]
pub(crate) struct UniqueQueue<T>
where
    T: Eq + std::hash::Hash + Clone,
{
    set: FxHashSet<T>,
    queue: std::collections::VecDeque<T>,
}

impl<T> Default for UniqueQueue<T>
where
    T: Eq + std::hash::Hash + Clone,
{
    fn default() -> Self {
        UniqueQueue {
            set: Default::default(),
            queue: std::collections::VecDeque::new(),
        }
    }
}

impl<T> UniqueQueue<T>
where
    T: Eq + std::hash::Hash + Clone,
{
    pub fn insert(&mut self, t: T) {
        if self.set.insert(t.clone()) {
            self.queue.push_back(t);
        }
    }

    pub fn extend<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = T>,
    {
        for t in iter.into_iter() {
            self.insert(t);
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        let res = self.queue.pop_front();
        if let Some(ref t) = res {
            self.set.remove(t);
        }
        res
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

// ============================================================
// 9. Seed / RNG utilities
// ============================================================

fn get_or_init_pool() -> &'static ThreadPool {
    CUSTOM_RAYON_POOL.get_or_init(|| {
        ThreadPoolBuilder::new()
            .num_threads(64)
            .stack_size(10 * 1024 * 1024)
            .build()
            .expect("Failed to build global custom thread pool")
    })
}

thread_local! {
    static TLS_SAMPLE_SEED: Cell<u64> = const { Cell::new(0) };
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

#[inline]
fn derive_seed(base: u64, stream: u64) -> u64 {
    splitmix64(base ^ stream.wrapping_mul(0x9E3779B97F4A7C15))
}

#[inline]
fn with_sample_seed<T>(seed: u64, f: impl FnOnce() -> T) -> T {
    TLS_SAMPLE_SEED.with(|cell| {
        let old = cell.replace(seed);
        let out = f();
        cell.set(old);
        out
    })
}

#[inline]
fn current_sample_seed() -> u64 {
    TLS_SAMPLE_SEED.with(|cell| cell.get())
}

#[inline]
fn make_rng(tag: u64) -> StdRng {
    StdRng::seed_from_u64(derive_seed(current_sample_seed(), tag))
}
