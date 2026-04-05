use super::*;
use fxhash;
use rand::distributions::WeightedIndex;
use rand::prelude::*;
use rand::rngs::StdRng;
use rand::SeedableRng;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::Cell;
use std::cmp::Ordering;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
pub mod vectorservice {
    tonic::include_proto!("vectorservice");
}
use crate::extract::cost_conversion::{
    evaluate_LAC_candidates_parallel, evaluate_candidates_parallel,
    noEvaluate_LAC_candidates_parallel,
};
use rayon::{ThreadPool, ThreadPoolBuilder};
use serde_json::to_string_pretty;

// ==========================================
// 1. 全局状态与配置 (Globals & Configurations)
// ==========================================
pub static VERILOG_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// 全局共享的自定义 Rayon 线程池（避免在退火循环中反复创建/销毁线程）
static CUSTOM_RAYON_POOL: OnceLock<ThreadPool> = OnceLock::new();

fn get_or_init_pool() -> &'static ThreadPool {
    CUSTOM_RAYON_POOL.get_or_init(|| {
        ThreadPoolBuilder::new()
            .num_threads(64)
            .stack_size(10 * 1024 * 1024) // 增加到 10MB 栈以防爆栈
            .build()
            .expect("Failed to build global custom thread pool")
    })
}

/// SASIMI 近似综合核心参数配置
#[derive(Clone, Debug)]
pub struct SasimiConfig {
    pub poconfig: String,
    pub error_mode: String,
    pub max_ham_dist: usize,
    pub max_error_dist: String,
    pub lac_mode: usize,
    pub n_patterns: usize,
    pub n_works: usize,
    pub golden_eqn_path: String, // 用于 -g 参数
    pub counter_example_path: String,
    pub n_topk: usize,
    pub min_acc: usize,
}

// ==========================================
// 2. 提取器定义 (Extractor Definitions)
// ==========================================

/// 基于纯随机游走的自底向上提取器 (用于生成初始基准解)
pub struct FasterBottomUpExtractorRandom;

/// 基于黄金种子的安全提取器 (具有防死环的软约束能力, 用于生成初始基准解)
pub struct FasterBottomUpGoldenExtractor;

/// 基于增量随机游走的提取器 (用于在现有解的基础上寻找邻居解)
pub struct FasterBottomUpExtractorRandomIncremental;

/// 基于快速模拟退火(Fast-SA)与多线程并行评估的高级提取器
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

// ==========================================
// 3. 模拟退火主流程 (SA Main Entrance)
// ==========================================
impl Extractor for FasterBottomUpFastSimulatedAnnealingExtractorParallel {
    fn extract_par(
        &self,
        egraph: &EGraph,
        _roots: &[ClassId],
        cost_function: &str,
        mutation_prob: f64,
        num_samples: u32,
        total_iters: usize,
        eqn_path: &str,
    ) -> ExtractionResult {
        // =========================================================================
        // 【新增分支】如果迭代次数为 0，直接使用 Golden Seed 进行还原，跳过评估和退火
        // =========================================================================
        if total_iters == 0 {
            println!(
                "  >> [\x1b[33mGolden Seed\x1b[0m] 迭代次数为 0，跳过模拟退火。探测原始拓扑基因 (共 {} 个)，正在进行安全还原...",
                egraph.golden_choices.len()
            );

            let golden_extractor = FasterBottomUpGoldenExtractor {};
            let golden_res = golden_extractor.extract(egraph, _roots, cost_function, 0.0);

            if !golden_res.choices.is_empty() {
                let (_, mut pruned_golden_res) =
                    golden_res.calculate_dag_cost_with_extraction_result(egraph, _roots);

                if let Ok(json) = serde_json::to_string_pretty(&pruned_golden_res) {
                    pruned_golden_res.dag_cost_json = Some(json);
                }

                println!(
                    "  >> [\x1b[32mGolden Seed\x1b[0m] 还原成功！重构 DAG 真实可达节点数: \x1b[1;36m{}\x1b[0m",
                    pruned_golden_res.choices.len(),
                );

                // 尝试通过轻量级管道生成方程字符串 (只是为了持久化)
                let pipeline_results = noEvaluate_LAC_candidates_parallel(
                    vec![pruned_golden_res.clone()],
                    egraph,
                    cost_function,
                    eqn_path,
                    self.work_dir.clone(),
                    self.sasimi_config.as_ref().unwrap(), // 【修复1】：将 Option 转换为引用 &SasimiConfig
                    derive_seed(self.random_seed, 2),
                );

                let mut final_eqn = String::new();

                // 【修复2】：先解开 Result，再从 Vec 中取出元组 (ExtractionResult, String, f64, String, String)
                if let Ok(mut vec_res) = pipeline_results {
                    if let Some((_, _, _, _, mut eqn)) = vec_res.pop() {
                        final_eqn = eqn;
                    }
                }

                // 保存文件
                let eqn_save_path = self.work_dir.join("rewrite_result.eqn");
                if let Err(e) = std::fs::write(&eqn_save_path, &final_eqn) {
                    eprintln!("❌ Error saving final EQN: {}", e);
                } else {
                    println!("  >> Result EQN saved to: {}", eqn_save_path.display());
                }

                // 由于跳过了 ABC 评估，构造虚假的代价值以保持接口一致性
                pruned_golden_res.abc_cost = Some(0.0);
                pruned_golden_res.best_eqn = Some(final_eqn);

                return pruned_golden_res;
            } else {
                println!("  >> [\x1b[31mGolden Seed\x1b[0m] 提取失败，无法进行降级还原。");
                return golden_res;
            }
        }
        // =========================================================================

        assert!(num_samples > 0, "num_samples must be > 0");
        let cost_fn_arc: Arc<str> = Arc::from(cost_function);
        let mut rng = StdRng::seed_from_u64(derive_seed(self.random_seed, 0));
        let verbose_iter_log = true;
        let mut init_vec = Vec::new(); // Vec<ExtractionResult>

        // 【新增开关】：是否启用黄金种子注入
        let use_golden_seed = true;

        // ==========================================
        // 如果开关打开且存在黄金选择，覆盖初始候选
        // ==========================================
        if use_golden_seed && !egraph.golden_choices.is_empty() {
            println!(
                "  >> [\x1b[33mGolden Seed\x1b[0m] 探测到原始拓扑基因 (共 {} 个)，正在进行安全还原...",
                egraph.golden_choices.len()
            );
            let golden_extractor = FasterBottomUpGoldenExtractor {};
            let golden_res = golden_extractor.extract(egraph, _roots, cost_function, 0.0);

            if !golden_res.choices.is_empty() {
                let (_, mut pruned_golden_res) =
                    golden_res.calculate_dag_cost_with_extraction_result(egraph, _roots);

                if let Ok(json) = serde_json::to_string_pretty(&pruned_golden_res) {
                    pruned_golden_res.dag_cost_json = Some(json);
                }

                println!(
                    "  >> [\x1b[32mGolden Seed\x1b[0m] 还原成功！重构 DAG 真实可达节点数: \x1b[1;36m{}\x1b[0m",
                    pruned_golden_res.choices.len(),
                );
                init_vec.push(pruned_golden_res);
            } else {
                println!("  >> [\x1b[31mGolden Seed\x1b[0m] 提取失败，回退到普通随机解。");
            }
        } else {
            // ==========================================
            // 使用纯随机提取器生成初始解 (不注入黄金种子)
            // ==========================================
            let init_extractor: Arc<dyn Extractor + Send + Sync> =
                Arc::new(FasterBottomUpExtractorRandom {});
            init_vec = generate_base_solution_parallel(
                init_extractor,
                Arc::new(egraph.clone()),
                Arc::from(egraph.root_eclasses.clone()),
                cost_fn_arc.clone(),
                mutation_prob,
                num_samples,
                None,
                derive_seed(self.random_seed, 1),
            );
        }

        let mut cand = if let Some(ref cfg) = self.sasimi_config {
            evaluate_LAC_candidates_parallel(
                init_vec,
                egraph,
                cost_function,
                eqn_path,
                self.work_dir.clone(),
                cfg,
                derive_seed(self.random_seed, 2),
            )
            .expect("❌ ABC SASIMI failed on init")
        } else {
            evaluate_candidates_parallel(
                init_vec,
                egraph,
                cost_function,
                eqn_path,
                self.work_dir.clone(),
            )
            .expect("❌ ABC failed on init")
        };

        assert!(
            !cand.is_empty(),
            "initial candidate list is empty; please check candidate generation/evaluation"
        );

        // 稳定排序：先 cost，再 eqn，再 v，避免并行收集顺序影响 tie-break
        cand.sort_by(|a, b| {
            a.2.partial_cmp(&b.2)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.4.cmp(&b.4))
                .then_with(|| a.3.cmp(&b.3))
        });

        let (mut cur_res, _cur_json, mut cur_cost, mut cur_v, mut cur_eqn) = cand.remove(0);
        let mut best_res = cur_res.clone();
        let mut best_cost = cur_cost;
        let mut best_v = cur_v.clone();
        let mut best_eqn = cur_eqn.clone();
        let base_cost = cur_cost;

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

        for iter in 0..total_iters {
            let iter_start = Instant::now();
            // -------------------------------------------------
            // 1) 生成邻居
            // -------------------------------------------------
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

            // -------------------------------------------------
            // 2) 评估邻居
            // -------------------------------------------------
            let eval_start = Instant::now();
            let mut cand_list = if let Some(ref cfg) = self.sasimi_config {
                evaluate_LAC_candidates_parallel(
                    neigh_vec,
                    egraph,
                    cost_function,
                    eqn_path,
                    self.work_dir.clone(),
                    cfg,
                    derive_seed(self.random_seed, 20_000 + iter as u64),
                )
                .unwrap_or_else(|_| vec![])
            } else {
                evaluate_candidates_parallel(
                    neigh_vec,
                    egraph,
                    cost_function,
                    eqn_path,
                    self.work_dir.clone(),
                )
                .unwrap_or_else(|_| vec![])
            };
            let eval_time = eval_start.elapsed();

            if cand_list.is_empty() {
                let total_time = iter_start.elapsed();
                let gen_s = fmt_dur_ms(gen_time);
                let eval_s = fmt_dur_ms(eval_time);
                let total_s = fmt_dur_ms(total_time);

                println!(
                    "iter {:>2}/{} | gen={} | eval={} | total={} | \x1b[31mError: All candidates failed\x1b[0m",
                    iter + 1,
                    total_iters,
                    gen_s,
                    eval_s,
                    total_s,
                );

                temperature = (temperature * cooling_rate).max(final_temp);
                continue;
            }

            // 稳定排序，固定 batch 内顺序
            cand_list.sort_by(|a, b| {
                a.2.partial_cmp(&b.2)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| a.4.cmp(&b.4))
                    .then_with(|| a.3.cmp(&b.3))
            });

            for (res, _, cost, v, eqn) in &cand_list {
                if *cost < best_cost {
                    best_cost = *cost;
                    best_res = res.clone();
                    best_v = v.clone();
                    best_eqn = eqn.clone();
                }
            }

            // -------------------------------------------------
            // 3) 采样 + 接受判定
            // -------------------------------------------------
            let decide_start = Instant::now();
            let (sel_res, _sel_json, sel_cost, sel_v, sel_eqn) = {
                let min_cost_batch = cand_list.first().unwrap().2;
                let weights: Vec<f64> = cand_list
                    .iter()
                    .map(|(_, _, c, _, _)| {
                        let x = (-(c - min_cost_batch) / temperature).exp();
                        if x.is_finite() && x > 0.0 {
                            x
                        } else {
                            0.0
                        }
                    })
                    .collect();

                let idx = match WeightedIndex::new(&weights) {
                    Ok(d) => d.sample(&mut rng),
                    Err(_) => 0,
                };
                cand_list[idx].clone()
            };

            let cost_diff = sel_cost - cur_cost;
            let accept_prob = if cost_diff <= 0.0 {
                1.0
            } else {
                (-cost_diff / temperature).exp()
            };

            let accept = cost_diff <= 0.0 || rng.gen::<f64>() < accept_prob;
            let decide_time = decide_start.elapsed();
            // -------------------------------------------------
            // 4) 统计日志
            // -------------------------------------------------
            if verbose_iter_log {
                let stat_start = Instant::now();
                let mut diversity_count = 0usize;
                let mut changed_nodes = 0usize;
                let mut total_nodes = 0usize;
                let mut change_ratio = 0.0f64;

                let mut unique_structures = FxHashSet::default();
                for (_, _, _, _, n_eqn) in &cand_list {
                    unique_structures.insert(fxhash::hash64(n_eqn.as_bytes()));
                }
                diversity_count = unique_structures.len();

                let cur_reachable =
                    collect_reachable_choice_map(egraph, &egraph.root_eclasses, &cur_res);
                let sel_reachable =
                    collect_reachable_choice_map(egraph, &egraph.root_eclasses, &sel_res);

                let mut union_cids = FxHashSet::<ClassId>::default();
                union_cids.extend(cur_reachable.keys().cloned());
                union_cids.extend(sel_reachable.keys().cloned());

                changed_nodes = union_cids
                    .iter()
                    .filter(|cid| cur_reachable.get(*cid) != sel_reachable.get(*cid))
                    .count();

                total_nodes = union_cids.len();

                change_ratio = if total_nodes > 0 {
                    (changed_nodes as f64 / total_nodes as f64) * 100.0
                } else {
                    0.0
                };

                let mut batch_scores: Vec<f64> =
                    cand_list.iter().map(|(_, _, c, _, _)| *c).collect();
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
                    if accept { "\x1b[42m ACCEPT \x1b[0m" } else { "\x1b[41m REJECT \x1b[0m" },
                );
            }

            if accept {
                cur_res = sel_res;
                cur_cost = sel_cost;
                cur_v = sel_v;
                cur_eqn = sel_eqn;
            }
            let total_time = iter_start.elapsed();
            temperature = (temperature * cooling_rate).max(final_temp);
        }

        println!(
            "\x1b[1;32m[Extraction Finished]\x1b[0m >> Base: {:.3} | Best: {:.3} | Improvement: \x1b[1;31m{:.2}%\x1b[0m",
            base_cost,
            best_cost,
            100.0 * (base_cost - best_cost) / base_cost.max(1.0)
        );

        let eqn_save_path = self.work_dir.join("rewrite_result.eqn");
        if let Err(e) = std::fs::write(&eqn_save_path, &best_eqn) {
            eprintln!("❌ Error saving final EQN: {}", e);
        } else {
            println!("  >> Result EQN saved to: {}", eqn_save_path.display());
        }
        if self.sasimi_config.is_none() && !best_v.is_empty() {
            let _ = clean_tmp_verilog(&best_v);
        }
        best_res.abc_cost = Some(best_cost);
        best_res.best_eqn = Some(best_eqn);
        best_res
    }
}

// ==========================================
// 4. 并行生成底层方案 (Parallel Generation Core)
// ==========================================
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
    let (result_sender, result_receiver) = channel::<(usize, ExtractionResult)>();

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
    );

    let mut results: Vec<(usize, ExtractionResult)> = result_receiver.into_iter().collect();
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

        pool.spawn(move || {
            let mut result = with_sample_seed(sample_seed, || {
                if let Some(init_arc) = init_clone {
                    extractor.extract_incremental(
                        &egraph,
                        &roots,
                        &cost_function,
                        mutation_prob,
                        init_arc.as_ref(),
                    )
                } else {
                    extractor.extract(&egraph, &roots, &cost_function, mutation_prob)
                }
            });

            let (_dag_cost, dag_cost_extraction_result) =
                result.calculate_dag_cost_with_extraction_result(&egraph, &egraph.root_eclasses);

            match to_string_pretty(&dag_cost_extraction_result) {
                Ok(json) => result.dag_cost_json = Some(json),
                Err(e) => {
                    eprintln!("failed to serialize DAG cost extraction result: {e}");
                    result.dag_cost_json = None;
                }
            }

            let _ = result_channel.send((sample_idx, result));
        });
    }
}

// ==========================================
// 5. 底层提取器实现 (Low-level Extractor Impls)
// ==========================================
// impl Extractor for FasterBottomUpGoldenExtractor {
//     fn extract(
//         &self,
//         egraph: &EGraph,
//         _roots: &[ClassId],
//         cost_function: &str,
//         _mutation_prob: f64,
//     ) -> ExtractionResult {
//         let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());
//         let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);

//         // 1. 替换为最小堆 (BinaryHeap)
//         let mut analysis_pending = BinaryHeap::new();

//         for class in egraph.classes().values() {
//             parents.insert(class.id.clone(), Vec::new());
//         }

//         for class in egraph.classes().values() {
//             for node in &class.nodes {
//                 for c in &egraph[node].children {
//                     parents[n2c(c)].push(node.clone());
//                 }
//                 if egraph[node].is_leaf() {
//                     // 叶子节点赋予初始优先级 0.0 进入队列
//                     analysis_pending.push(Reverse((Cost::new(0.0).unwrap(), node.clone())));
//                 }
//             }
//         }

//         let mut result = ExtractionResult::default();
//         let mut costs = FxHashMap::<ClassId, Cost>::with_capacity_and_hasher(
//             egraph.classes().len(),
//             Default::default(),
//         );

//         // 2. 将代价函数的判断移出循环
//         #[derive(Clone, Copy)]
//         enum CostType {
//             Sum,
//             Depth,
//         }
//         let cost_type = match cost_function {
//             "node_sum_cost" | "aigArea" => CostType::Sum,
//             "node_depth_cost" | "aigDepth" => CostType::Depth,
//             _ => panic!("Unknown cost function: {}", cost_function),
//         };

//         // 3. Dijkstra 松弛过程
//         while let Some(Reverse((_priority_cost, node_id))) = analysis_pending.pop() {
//             let class_id = n2c(&node_id);
//             let node = &egraph[&node_id];
//             let prev_cost = costs.get(class_id).copied().unwrap_or(INFINITY);

//             let base_cost = match cost_type {
//                 CostType::Sum => result.node_sum_cost(egraph, node, &costs),
//                 CostType::Depth => result.node_depth_cost(egraph, node, &costs),
//             };

//             let is_golden = egraph.golden_choices.get(class_id) == Some(&node_id);
//             let penalty = if is_golden { 0.0 } else { 1_000_000.0 };

//             let final_cost = if base_cost == INFINITY {
//                 INFINITY
//             } else {
//                 let mut cost_val = base_cost.into_inner() + penalty;
//                 if cost_val > 1e15 {
//                     cost_val = 1e15;
//                 }
//                 Cost::new(cost_val).unwrap()
//             };

//             // 如果当前节点计算出的代价更优，则更新并传播给父节点
//             let should_update = prev_cost == INFINITY || final_cost < prev_cost;

//             if should_update {
//                 result.choose(class_id.clone(), node_id.clone());
//                 costs.insert(class_id.clone(), final_cost);

//                 // 将受影响的父节点推入优先队列，以当前子节点的 final_cost 作为启发优先级
//                 for parent_node in &parents[class_id] {
//                     analysis_pending.push(Reverse((final_cost, parent_node.clone())));
//                 }
//             }
//         }

//         result
//     }
// }

// impl Extractor for FasterBottomUpExtractorRandom {
//     fn extract(
//         &self,
//         egraph: &EGraph,
//         _roots: &[ClassId],
//         cost_function: &str,
//         mutation_prob: f64,
//     ) -> ExtractionResult {
//         let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());
//         let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);
//         let mut analysis_pending = UniqueQueue::default();

//         for class in egraph.classes().values() {
//             parents.insert(class.id.clone(), Vec::new());
//         }

//         for class in egraph.classes().values() {
//             for node in &class.nodes {
//                 for c in &egraph[node].children {
//                     parents[n2c(c)].push(node.clone());
//                 }
//                 if egraph[node].is_leaf() {
//                     analysis_pending.insert(node.clone());
//                 }
//             }
//         }

//         let mut result = ExtractionResult::default();
//         let mut costs = FxHashMap::<ClassId, Cost>::with_capacity_and_hasher(
//             egraph.classes().len(),
//             Default::default(),
//         );

//         // 用 sample seed 派生出来的确定性 RNG，替代 thread_rng()
//         let mut rng = make_rng(0xA11CE_0001);

//         while let Some(node_id) = analysis_pending.pop() {
//             let class_id = n2c(&node_id);
//             let node = &egraph[&node_id];
//             let prev_cost = costs.get(class_id).unwrap_or(&INFINITY);

//             let cost = match cost_function {
//                 "node_sum_cost" | "aigArea" => result.node_sum_cost(egraph, node, &costs),
//                 "node_depth_cost" | "aigDepth" => result.node_depth_cost(egraph, node, &costs),
//                 _ => panic!("Unknown cost function: {}", cost_function),
//             };

//             let should_update = *prev_cost == INFINITY
//                 || cost < *prev_cost
//                 || (cost == *prev_cost && rng.gen::<f64>() < mutation_prob);

//             if should_update {
//                 result.choose(class_id.clone(), node_id.clone());
//                 costs.insert(class_id.clone(), cost);
//                 analysis_pending.extend(parents[class_id].iter().cloned());
//             }
//         }

//         result
//     }
// }

// impl Extractor for FasterBottomUpExtractorRandomIncremental {
//     fn extract_incremental(
//         &self,
//         egraph: &EGraph,
//         roots: &[ClassId],
//         cost_function: &str,
//         mutation_prob: f64,
//         prev: &ExtractionResult,
//     ) -> ExtractionResult {
//         fn collect_reachable_classes_and_selected_parents(
//             egraph: &EGraph,
//             roots: &[ClassId],
//             prev: &ExtractionResult,
//         ) -> (Vec<ClassId>, FxHashMap<ClassId, FxHashSet<ClassId>>) {
//             let mut reachable = Vec::<ClassId>::new();
//             let mut visited = FxHashSet::<ClassId>::default();
//             let mut parent_classes = FxHashMap::<ClassId, FxHashSet<ClassId>>::default();
//             let mut stack: Vec<ClassId> = roots.to_vec();

//             while let Some(cid) = stack.pop() {
//                 if !visited.insert(cid.clone()) {
//                     continue;
//                 }
//                 reachable.push(cid.clone());

//                 if let Some(nid) = prev.choices.get(&cid) {
//                     let node = &egraph[nid];
//                     for child_nid in &node.children {
//                         let child_cid = egraph.nid_to_cid(child_nid).clone();
//                         parent_classes
//                             .entry(child_cid.clone())
//                             .or_default()
//                             .insert(cid.clone());
//                         stack.push(child_cid);
//                     }
//                 }
//             }

//             (reachable, parent_classes)
//         }

//         let debug_timing = false;
//         let total_start = Instant::now();

//         // 用 sample seed 派生出来的确定性 RNG，替代 thread_rng()
//         let mut rng = make_rng(0xA11CE_0002);

//         let destruction_ratio = 0.01_f64;
//         // let preferred_penalty = 10_000_000.0_f64;
//         // let preferred_penalty = 1_00_000.0_f64;
//         let preferred_penalty = 50.0_f64;
//         let max_cost_val = 1e15_f64;

//         let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);

//         // ---------------------------------------------------------------------
//         // 1) 只在 prev 当前“roots 可达 DAG”上定义邻域
//         // ---------------------------------------------------------------------
//         let stage1_start = Instant::now();
//         let (reachable_classes, selected_parent_classes) =
//             collect_reachable_classes_and_selected_parents(egraph, roots, prev);
//         let stage1_time = stage1_start.elapsed();

//         if reachable_classes.is_empty() {
//             if debug_timing {
//                 println!(
//                     "  >> [extract_incremental timing] total={:?} | reachable=0 => early return",
//                     total_start.elapsed()
//                 );
//             }
//             return prev.clone();
//         }

//         let root_set: FxHashSet<ClassId> = roots.iter().cloned().collect();

//         let mutable_classes: Vec<ClassId> = reachable_classes
//             .iter()
//             .filter(|cid| !root_set.contains(*cid))
//             .cloned()
//             .collect();

//         if mutable_classes.is_empty() {
//             if debug_timing {
//                 println!(
//                     "  >> [extract_incremental timing] total={:?} | mutable=0 => early return",
//                     total_start.elapsed()
//                 );
//             }
//             return prev.clone();
//         }

//         let destroy_count = ((mutable_classes.len() as f64) * destruction_ratio)
//             .ceil()
//             .max(1.0) as usize;

//         let destroy_seeds: FxHashSet<ClassId> = mutable_classes
//             .choose_multiple(&mut rng, destroy_count.min(mutable_classes.len()))
//             .into_iter()
//             .cloned()
//             .collect();

//         // ---------------------------------------------------------------------
//         // 2) 受影响区域 = destroy seeds 在当前已选 DAG 上的祖先闭包
//         // ---------------------------------------------------------------------
//         let stage2_start = Instant::now();
//         let mut affected_classes = destroy_seeds.clone();
//         let mut worklist: Vec<ClassId> = destroy_seeds.iter().cloned().collect();

//         while let Some(cid) = worklist.pop() {
//             if let Some(parents) = selected_parent_classes.get(&cid) {
//                 for p in parents {
//                     if affected_classes.insert(p.clone()) {
//                         worklist.push(p.clone());
//                     }
//                 }
//             }
//         }
//         let stage2_time = stage2_start.elapsed();

//         // ---------------------------------------------------------------------
//         // 3) 构造动态 preferred_choices
//         // ---------------------------------------------------------------------
//         let stage3_start = Instant::now();
//         let mut preferred_choices = FxHashMap::<ClassId, NodeId>::default();
//         for cid in &reachable_classes {
//             if affected_classes.contains(cid) {
//                 continue;
//             }
//             if let Some(nid) = prev.choices.get(cid) {
//                 preferred_choices.insert(cid.clone(), nid.clone());
//             }
//         }
//         let stage3_time = stage3_start.elapsed();

//         // ---------------------------------------------------------------------
//         // 4) 建全图 parent 索引 + 初始优先队列 (Dijkstra 初始化)
//         // ---------------------------------------------------------------------
//         let stage4_start = Instant::now();
//         let mut parents: IndexMap<ClassId, Vec<NodeId>> =
//             IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());

//         let mut analysis_pending = BinaryHeap::new();

//         for class in egraph.classes().values() {
//             parents.insert(class.id.clone(), Vec::new());
//         }

//         for class in egraph.classes().values() {
//             for node in &class.nodes {
//                 for c in &egraph[node].children {
//                     parents[n2c(c)].push(node.clone());
//                 }
//                 if egraph[node].is_leaf() {
//                     analysis_pending.push(Reverse((Cost::new(0.0).unwrap(), node.clone())));
//                 }
//             }
//         }
//         let stage4_time = stage4_start.elapsed();

//         // ---------------------------------------------------------------------
//         // 5) preferred penalty 优先队列单调提取 (Dijkstra Relaxation)
//         // ---------------------------------------------------------------------
//         let stage5_start = Instant::now();

//         let mut result = ExtractionResult::default();
//         let mut costs = FxHashMap::<ClassId, Cost>::with_capacity_and_hasher(
//             egraph.classes().len(),
//             Default::default(),
//         );

//         let mut cost_eval_time = Duration::default();
//         let mut extend_time = Duration::default();
//         let mut pop_count: usize = 0;
//         let mut update_count: usize = 0;
//         let mut requeue_count: usize = 0;

//         #[derive(Clone, Copy)]
//         enum CostType {
//             Sum,
//             Depth,
//         }
//         let cost_type = match cost_function {
//             "node_sum_cost" | "aigArea" => CostType::Sum,
//             "node_depth_cost" | "aigDepth" => CostType::Depth,
//             _ => panic!("Unknown cost function: {}", cost_function),
//         };

//         while let Some(Reverse((_priority_cost, node_id))) = analysis_pending.pop() {
//             pop_count += 1;

//             let class_id = n2c(&node_id);
//             let node = &egraph[&node_id];
//             let prev_cost = costs.get(class_id).copied().unwrap_or(INFINITY);

//             let cost_eval_start = Instant::now();

//             let base_cost = match cost_type {
//                 CostType::Sum => result.node_sum_cost(egraph, node, &costs),
//                 CostType::Depth => result.node_depth_cost(egraph, node, &costs),
//             };

//             let final_cost = if base_cost == INFINITY {
//                 INFINITY
//             } else {
//                 let penalty = match preferred_choices.get(class_id) {
//                     Some(pref_nid) if pref_nid != &node_id => preferred_penalty,
//                     _ => 0.0,
//                 };

//                 let mut cost_val = base_cost.into_inner() + penalty;
//                 if cost_val > max_cost_val {
//                     cost_val = max_cost_val;
//                 }
//                 Cost::new(cost_val).unwrap()
//             };
//             cost_eval_time += cost_eval_start.elapsed();

//             // let should_update = prev_cost == INFINITY || final_cost < prev_cost;
//             let is_same_choice = result
//                 .choices
//                 .get(class_id)
//                 .map_or(false, |old_nid| old_nid == &node_id);
//             let should_update = prev_cost == INFINITY
//                 || final_cost < prev_cost
//                 || (final_cost == prev_cost && !is_same_choice && rng.gen::<f64>() < mutation_prob);

//             if should_update {
//                 update_count += 1;
//                 result.choose(class_id.clone(), node_id.clone());
//                 costs.insert(class_id.clone(), final_cost);

//                 let extend_start = Instant::now();
//                 for parent_node in &parents[class_id] {
//                     requeue_count += 1;
//                     analysis_pending.push(Reverse((final_cost, parent_node.clone())));
//                 }
//                 extend_time += extend_start.elapsed();
//             }
//         }

//         let stage5_time = stage5_start.elapsed();
//         result
//     }
// }

impl Extractor for FasterBottomUpGoldenExtractor {
    fn extract(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        cost_function: &str,
        _mutation_prob: f64,
    ) -> ExtractionResult {
        #[derive(Clone, Copy)]
        enum CostType {
            Sum,
            Depth,
        }

        fn build_parent_index(egraph: &EGraph) -> IndexMap<ClassId, Vec<NodeId>> {
            let mut parents =
                IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());
            let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);

            for class in egraph.classes().values() {
                parents.insert(class.id.clone(), Vec::new());
            }

            for class in egraph.classes().values() {
                for node in &class.nodes {
                    for child in &egraph[node].children {
                        parents[n2c(child)].push(node.clone());
                    }
                }
            }

            parents
        }

        fn eval_node_cost_with_golden_penalty(
            egraph: &EGraph,
            node_id: &NodeId,
            cost_type: CostType,
            costs: &FxHashMap<ClassId, Cost>,
        ) -> Cost {
            let dummy = ExtractionResult::default();
            let node = &egraph[node_id];

            let base_cost = match cost_type {
                CostType::Sum => dummy.node_sum_cost(egraph, node, costs),
                CostType::Depth => dummy.node_depth_cost(egraph, node, costs),
            };

            if base_cost == INFINITY {
                return INFINITY;
            }

            let class_id = egraph.nid_to_cid(node_id);
            let is_golden = egraph.golden_choices.get(class_id) == Some(node_id);
            let penalty = if is_golden { 0.0 } else { 1_000_000.0 };

            let mut cost_val = base_cost.into_inner() + penalty;
            if cost_val > 1e15 {
                cost_val = 1e15;
            }
            Cost::new(cost_val).unwrap()
        }

        fn relax_costs_only_with_golden_penalty(
            egraph: &EGraph,
            cost_type: CostType,
            max_relax_updates: usize,
        ) -> FxHashMap<ClassId, Cost> {
            let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);
            let parents = build_parent_index(egraph);

            let mut analysis_pending = UniqueQueue::default();
            let mut costs = FxHashMap::<ClassId, Cost>::with_capacity_and_hasher(
                egraph.classes().len(),
                Default::default(),
            );

            for class in egraph.classes().values() {
                for node in &class.nodes {
                    if egraph[node].is_leaf() {
                        analysis_pending.insert(node.clone());
                    }
                }
            }

            let mut relax_updates = 0usize;

            while let Some(node_id) = analysis_pending.pop() {
                let class_id = n2c(&node_id);
                let prev_cost = costs.get(class_id).copied().unwrap_or(INFINITY);

                let cost = eval_node_cost_with_golden_penalty(egraph, &node_id, cost_type, &costs);

                if cost < prev_cost {
                    costs.insert(class_id.clone(), cost);
                    relax_updates += 1;

                    if relax_updates >= max_relax_updates {
                        break;
                    }

                    analysis_pending.extend(parents[class_id].iter().cloned());
                }
            }

            costs
        }

        fn build_candidate_order_with_golden_penalty(
            egraph: &EGraph,
            cid: &ClassId,
            cost_type: CostType,
            costs: &FxHashMap<ClassId, Cost>,
        ) -> Vec<NodeId> {
            let class = match egraph.classes().get(cid) {
                Some(c) => c,
                None => return Vec::new(),
            };

            let mut scored: Vec<(NodeId, f64, bool)> = Vec::new();

            for nid in &class.nodes {
                let c = eval_node_cost_with_golden_penalty(egraph, nid, cost_type, costs);
                if c == INFINITY {
                    continue;
                }

                let is_golden = egraph.golden_choices.get(cid) == Some(nid);
                scored.push((nid.clone(), c.into_inner(), is_golden));
            }

            scored.sort_by(|a, b| {
                a.1.partial_cmp(&b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.2.cmp(&a.2)) // 同 cost 时优先 golden
            });

            scored.into_iter().map(|(nid, _, _)| nid).collect()
        }

        fn try_build_acyclic_choice(
            egraph: &EGraph,
            cid: &ClassId,
            cost_type: CostType,
            costs: &FxHashMap<ClassId, Cost>,
            result: &ExtractionResult,
            visiting: &FxHashSet<ClassId>,
        ) -> Option<ExtractionResult> {
            if result.choices.contains_key(cid) {
                return Some(result.clone());
            }

            if visiting.contains(cid) {
                return None;
            }

            let mut visiting2 = visiting.clone();
            visiting2.insert(cid.clone());

            let candidate_order =
                build_candidate_order_with_golden_penalty(egraph, cid, cost_type, costs);

            if candidate_order.is_empty() {
                return None;
            }

            for node_id in candidate_order {
                let node = &egraph[&node_id];
                let mut cur_result = result.clone();
                let mut ok = true;

                for child_nid in &node.children {
                    let child_cid = egraph.nid_to_cid(child_nid).clone();

                    match try_build_acyclic_choice(
                        egraph,
                        &child_cid,
                        cost_type,
                        costs,
                        &cur_result,
                        &visiting2,
                    ) {
                        Some(next_result) => cur_result = next_result,
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }

                if ok {
                    cur_result.choose(cid.clone(), node_id.clone());
                    return Some(cur_result);
                }
            }

            None
        }

        fn extract_acyclic_from_roots(
            egraph: &EGraph,
            roots: &[ClassId],
            cost_type: CostType,
            costs: &FxHashMap<ClassId, Cost>,
        ) -> ExtractionResult {
            let mut result = ExtractionResult::default();

            let root_list: Vec<ClassId> = if roots.is_empty() {
                egraph.classes().values().map(|c| c.id.clone()).collect()
            } else {
                roots.to_vec()
            };

            for root in root_list {
                if let Some(next_result) = try_build_acyclic_choice(
                    egraph,
                    &root,
                    cost_type,
                    costs,
                    &result,
                    &FxHashSet::default(),
                ) {
                    result = next_result;
                }
            }

            result
        }

        let cost_type = match cost_function {
            "node_sum_cost" | "aigArea" => CostType::Sum,
            "node_depth_cost" | "aigDepth" => CostType::Depth,
            _ => panic!("Unknown cost function: {}", cost_function),
        };

        // 第一阶段：只做 cost 松弛，不更新 choice
        let max_relax_updates = egraph.classes().len().max(1) * 128;
        let costs = relax_costs_only_with_golden_penalty(egraph, cost_type, max_relax_updates);

        // 第二阶段：一次性构造无环 choice
        extract_acyclic_from_roots(egraph, roots, cost_type, &costs)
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
        let cost_type = parse_relax_cost_type(cost_function);

        // Bellman-Ford / chaotic relaxation：只求 cost，不更新 choice
        let max_relax_updates = egraph.classes().len().max(1) * 128;
        let costs = relax_costs_only(egraph, cost_type, max_relax_updates);

        // 第二阶段：从 roots 做一次无环 choice 提取
        let mut rng = make_rng(0xA11CE_0001);
        let frozen_choices = FxHashMap::<ClassId, NodeId>::default();

        extract_acyclic_from_roots(
            egraph,
            roots,
            cost_type,
            &costs,
            &frozen_choices,
            mutation_prob,
            &mut rng,
        )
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
            let mut stack: Vec<ClassId> = roots.to_vec();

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

        let cost_type = parse_relax_cost_type(cost_function);

        // 用 sample seed 派生出来的确定性 RNG，替代 thread_rng()
        let mut rng = make_rng(0xA11CE_0002);

        let destruction_ratio = 0.01_f64;

        // ---------------------------------------------------------------------
        // 1) 只在 prev 当前“roots 可达 DAG”上定义邻域
        // ---------------------------------------------------------------------
        let (reachable_classes, selected_parent_classes) =
            collect_reachable_classes_and_selected_parents(egraph, roots, prev);

        if reachable_classes.is_empty() {
            return prev.clone();
        }

        let root_set: FxHashSet<ClassId> = roots.iter().cloned().collect();

        let mutable_classes: Vec<ClassId> = reachable_classes
            .iter()
            .filter(|cid| !root_set.contains(*cid))
            .cloned()
            .collect();

        if mutable_classes.is_empty() {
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

        // ---------------------------------------------------------------------
        // 2) 受影响区域 = destroy seeds 在当前已选 DAG 上的祖先闭包
        // ---------------------------------------------------------------------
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

        // ---------------------------------------------------------------------
        // 3) unaffected 区域直接冻结为 prev.choices；affected 区域重新提取
        // ---------------------------------------------------------------------
        let mut frozen_choices = FxHashMap::<ClassId, NodeId>::default();
        for cid in &reachable_classes {
            if affected_classes.contains(cid) {
                continue;
            }
            if let Some(nid) = prev.choices.get(cid) {
                frozen_choices.insert(cid.clone(), nid.clone());
            }
        }

        // ---------------------------------------------------------------------
        // 4) 第一阶段：只求 cost
        // ---------------------------------------------------------------------
        let max_relax_updates = egraph.classes().len().max(1) * 128;
        let costs = relax_costs_only(egraph, cost_type, max_relax_updates);

        // ---------------------------------------------------------------------
        // 5) 第二阶段：从 roots 做一次无环提取
        //    - unaffected 用 frozen_choices 固定
        //    - affected 按最小 cost + mutation_prob 做 tie-break
        // ---------------------------------------------------------------------
        extract_acyclic_from_roots(
            egraph,
            roots,
            cost_type,
            &costs,
            &frozen_choices,
            mutation_prob,
            &mut rng,
        )
    }
}

// ==========================================
// 6. 辅助工具与数据结构 (Helpers & Utilities)
// ==========================================
#[derive(Clone, Copy)]
enum RelaxCostType {
    Sum,
    Depth,
}

fn parse_relax_cost_type(cost_function: &str) -> RelaxCostType {
    match cost_function {
        "node_sum_cost" | "aigArea" => RelaxCostType::Sum,
        "node_depth_cost" | "aigDepth" => RelaxCostType::Depth,
        _ => panic!("Unknown cost function: {}", cost_function),
    }
}

fn build_parent_index(egraph: &EGraph) -> IndexMap<ClassId, Vec<NodeId>> {
    let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());
    let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);

    for class in egraph.classes().values() {
        parents.insert(class.id.clone(), Vec::new());
    }

    for class in egraph.classes().values() {
        for node in &class.nodes {
            for child in &egraph[node].children {
                parents[n2c(child)].push(node.clone());
            }
        }
    }

    parents
}

fn eval_node_cost_from_costs(
    egraph: &EGraph,
    node_id: &NodeId,
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
) -> Cost {
    let dummy = ExtractionResult::default();
    let node = &egraph[node_id];
    match cost_type {
        RelaxCostType::Sum => dummy.node_sum_cost(egraph, node, costs),
        RelaxCostType::Depth => dummy.node_depth_cost(egraph, node, costs),
    }
}

fn relax_costs_only(
    egraph: &EGraph,
    cost_type: RelaxCostType,
    max_relax_updates: usize,
) -> FxHashMap<ClassId, Cost> {
    let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);
    let parents = build_parent_index(egraph);

    let mut analysis_pending = UniqueQueue::default();
    let mut costs = FxHashMap::<ClassId, Cost>::with_capacity_and_hasher(
        egraph.classes().len(),
        Default::default(),
    );

    for class in egraph.classes().values() {
        for node in &class.nodes {
            if egraph[node].is_leaf() {
                analysis_pending.insert(node.clone());
            }
        }
    }

    let mut relax_updates = 0usize;

    while let Some(node_id) = analysis_pending.pop() {
        let class_id = n2c(&node_id);
        let prev_cost = costs.get(class_id).copied().unwrap_or(INFINITY);

        let cost = eval_node_cost_from_costs(egraph, &node_id, cost_type, &costs);

        if cost < prev_cost {
            costs.insert(class_id.clone(), cost);
            relax_updates += 1;

            if relax_updates >= max_relax_updates {
                break;
            }

            analysis_pending.extend(parents[class_id].iter().cloned());
        }
    }

    costs
}

fn build_candidate_order<R: Rng + ?Sized>(
    egraph: &EGraph,
    cid: &ClassId,
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    mutation_prob: f64,
    rng: &mut R,
    forced_choice: Option<&NodeId>,
) -> Vec<NodeId> {
    const EPS: f64 = 1e-12;

    let class = match egraph.classes().get(cid) {
        Some(c) => c,
        None => return Vec::new(),
    };

    let mut scored: Vec<(NodeId, f64)> = Vec::new();

    if let Some(nid) = forced_choice {
        let c = eval_node_cost_from_costs(egraph, nid, cost_type, costs);
        if c != INFINITY {
            scored.push((nid.clone(), c.into_inner()));
        }
    } else {
        for nid in &class.nodes {
            let c = eval_node_cost_from_costs(egraph, nid, cost_type, costs);
            if c != INFINITY {
                scored.push((nid.clone(), c.into_inner()));
            }
        }
    }

    if scored.is_empty() {
        return Vec::new();
    }

    scored.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut ordered = Vec::<NodeId>::new();
    let mut i = 0usize;

    while i < scored.len() {
        let mut j = i + 1;
        while j < scored.len() && (scored[j].1 - scored[i].1).abs() <= EPS {
            j += 1;
        }

        let mut group: Vec<NodeId> = scored[i..j].iter().map(|(nid, _)| nid.clone()).collect();

        if group.len() > 1 && rng.gen::<f64>() < mutation_prob {
            group.shuffle(rng);
        }

        ordered.extend(group);
        i = j;
    }

    ordered
}

fn try_build_acyclic_choice<R: Rng + ?Sized>(
    egraph: &EGraph,
    cid: &ClassId,
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    frozen_choices: &FxHashMap<ClassId, NodeId>,
    mutation_prob: f64,
    rng: &mut R,
    result: &ExtractionResult,
    visiting: &FxHashSet<ClassId>,
) -> Option<ExtractionResult> {
    if result.choices.contains_key(cid) {
        return Some(result.clone());
    }

    if visiting.contains(cid) {
        return None;
    }

    let mut visiting2 = visiting.clone();
    visiting2.insert(cid.clone());

    let forced_choice = frozen_choices.get(cid);
    let candidate_order = build_candidate_order(
        egraph,
        cid,
        cost_type,
        costs,
        mutation_prob,
        rng,
        forced_choice,
    );

    if candidate_order.is_empty() {
        return None;
    }

    for node_id in candidate_order {
        let node = &egraph[&node_id];
        let mut cur_result = result.clone();
        let mut ok = true;

        for child_nid in &node.children {
            let child_cid = egraph.nid_to_cid(child_nid).clone();
            match try_build_acyclic_choice(
                egraph,
                &child_cid,
                cost_type,
                costs,
                frozen_choices,
                mutation_prob,
                rng,
                &cur_result,
                &visiting2,
            ) {
                Some(next_result) => cur_result = next_result,
                None => {
                    ok = false;
                    break;
                }
            }
        }

        if ok {
            cur_result.choose(cid.clone(), node_id.clone());
            return Some(cur_result);
        }
    }

    None
}

fn extract_acyclic_from_roots<R: Rng + ?Sized>(
    egraph: &EGraph,
    roots: &[ClassId],
    cost_type: RelaxCostType,
    costs: &FxHashMap<ClassId, Cost>,
    frozen_choices: &FxHashMap<ClassId, NodeId>,
    mutation_prob: f64,
    rng: &mut R,
) -> ExtractionResult {
    let mut result = ExtractionResult::default();

    let root_list: Vec<ClassId> = if roots.is_empty() {
        egraph.classes().values().map(|c| c.id.clone()).collect()
    } else {
        roots.to_vec()
    };

    for root in root_list {
        if let Some(next_result) = try_build_acyclic_choice(
            egraph,
            &root,
            cost_type,
            costs,
            frozen_choices,
            mutation_prob,
            rng,
            &result,
            &FxHashSet::default(),
        ) {
            result = next_result;
        }
    }

    result
}

fn collect_reachable_choice_map(
    egraph: &EGraph,
    roots: &[ClassId],
    result: &ExtractionResult,
) -> FxHashMap<ClassId, NodeId> {
    let mut reachable_choices = FxHashMap::<ClassId, NodeId>::default();
    let mut visited = FxHashSet::<ClassId>::default();
    let mut stack: Vec<ClassId> = roots.to_vec();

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

/// 清理当前目录下的无用 tmp_{...}.v 临时文件
/// 注意：该操作会扫描当前进程工作目录。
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

fn fmt_dur_ms(d: std::time::Duration) -> String {
    format!("{:>8.3}ms", d.as_secs_f64() * 1000.0)
}

/// 支持 O(1) 预期的去重队列结构 (Unique Queue)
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
