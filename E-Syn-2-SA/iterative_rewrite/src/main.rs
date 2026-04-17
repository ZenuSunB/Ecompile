// src/main.rs
use anyhow::Result;
use clap::Parser;
use log::warn;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

pub mod utils;

mod iterative_rewrite;
mod iterative_rewrite_baseline;
mod profile;

use iterative_rewrite::run_iterative_rewrite;
use iterative_rewrite::run_iterative_rewrite_modestr;
use iterative_rewrite::run_iterative_rewrite_modestrV2;
use iterative_rewrite::run_iterative_rewrite_modestrV3;
use iterative_rewrite::run_iterative_rewrite_new;
use iterative_rewrite_baseline::run_iterative_rewrite_baseline;
use utils::cost_model::CostAgent;
use utils::utils::*;

use profile::run_iterative_rewrite_profile;
use std::thread;

#[cfg(not(target_env = "msvc"))]
use jemallocator::Jemalloc;

#[cfg(not(target_env = "msvc"))]
#[global_allocator]

static GLOBAL: Jemalloc = Jemalloc;
#[derive(Parser, Debug)]
#[command(author, version, about = "Iterative E-Graph Rewrite-Extraction Tool", long_about = None)]
struct Args {
    /// Input EQN file path
    #[arg(short, long)]
    input: PathBuf,

    /// Working directory
    #[arg(short, long)]
    work_dir: PathBuf,

    /// Number of outer iterations (rewrite-extraction cycles)
    #[arg(long, default_value = "10")]
    outer_iterations: usize,

    /// Number of internal saturation iterations per round
    #[arg(long, default_value = "10")]
    saturate_times: usize,

    /// Node count limit
    #[arg(long, default_value = "5000000")]
    node_limit: usize,

    /// Node count limit ratio
    #[arg(long, default_value = "10")]
    node_limit_ratio: usize,

    /// Time limit (seconds)
    #[arg(long, default_value = "600000")]
    time_limit: u64,

    /// Optimization mode: node_depth_cost or node_sum_cost
    #[arg(long, default_value = "node_depth_cost")]
    rewrite_mode: String,

    /// Extraction algorithm name
    #[arg(long, default_value = "random-sim-ann-based-faster-bottom-up-fast-par")]
    extract_mode: String,

    /// Simulated annealing parallelism number
    #[arg(long, default_value = "24")]
    parallel_ann_num: usize,

    /// Simulated annealing iterations
    #[arg(long, default_value = "6")]
    ann_iterations: usize,

    /// Simulated annealing initial temperature ratio
    #[arg(long, default_value = "0.9")]
    temperature_ratio: f64,

    /// Mutation coefficient
    #[arg(long, default_value = "0.5")]
    mutation_prob: f64,

    /// Simulated annealing estimate delay full weight
    #[arg(long, default_value = "1")]
    delay_weight: f64,

    /// Whether to use subgraph mode
    #[arg(long, action = clap::ArgAction::Set)]
    use_subgraph: bool,

    /// Number of subgraphs (deprecated)
    #[arg(long, default_value = "2")]
    num_subgraphs: usize,

    /// Subgraph merge optimization efforts  0:  Only merge
    ///                  1: Perform buffer/upsize/dnsize optimization
    #[arg(long, default_value = "1")]
    merge_opt_efforts: usize,

    /// Subgraph partitioning parameter W   
    #[arg(long, default_value = "5")]
    subgraph_w: usize,

    /// Subgraph partitioning parameter D
    #[arg(long, default_value = "4")]
    subgraph_d: usize,

    /// Subgraph partitioning parameter M
    #[arg(long, default_value = "0")]
    subgraph_m: usize,

    /// Subgraph partitioning parameter F
    #[arg(long, default_value = "3")]
    subgraph_f: usize,

    /// Subgraph partitioning parameter is_use_departure
    #[arg(long, action = clap::ArgAction::Set)]
    subgraph_is_use_departure: bool,

    /// Subgraph mode, 0: global_critical_path, 1: local_slow_window
    /// Default uses global_critical_path
    #[arg(long, default_value = "0")]
    subgraph_mode: usize,

    #[arg(long, default_value = "0.5")]
    subgraph_mode_shift_ratio: f64,

    /// Whether to enable global optimization for the last time
    #[arg(long, action = clap::ArgAction::Set)]
    last_global_opt: bool,

    /// Mode string
    #[arg(long, default_value = "100f")]
    mode_str: String,

    /// Whether to enable semantic equivalence check
    #[arg(long, action = clap::ArgAction::Set)]
    is_semantic_eq_check: bool,

    /// Enable performance analysis and metrics collection  
    #[arg(long)]
    profile: bool,

    #[arg(long, default_value = "structural_hash")]
    topo_method: String,

    // Input reference EQN file path
    #[arg(long, default_value = "")]
    ref_eqn: PathBuf,

    #[arg(long)]
    temp_flag: bool,

    // Whether to use baseline iterative rewrite
    #[arg(long)]
    baseline: bool,

    // Approximate synthesis parameter, poconfig file path
    #[arg(long, default_value = "")]
    poconfig: String,

    // Random seed
    #[arg(long, default_value = "3407")]
    random_seed: u64,

    // Approximate synthesis parameter, error mode: ham or error
    #[arg(long, default_value = "40")]
    error_mode: String,

    // Approximate synthesis parameter, maximum Hamming distance
    #[arg(long, default_value = "40")]
    max_ham_dist: usize,

    // Approximate synthesis parameter, maximum error distance
    #[arg(long, default_value = "40")]
    max_error_dist: String,

    // Approximate synthesis parameter, minimum LAC count for applyAndVerify per round
    #[arg(long, default_value = "100")]
    n_topk: usize,

    // Approximate synthesis parameter, minimum LAC count for accept per round
    #[arg(long, default_value = "1")]
    min_acc: usize,

    // Simulation vector count for computing Raw LAC
    #[arg(long, default_value = "0")]
    n_patterns: usize,

    // LAC mode: 0: const-lac; 1: sasimi-lac; 2: const-lac first then sasimi-lac
    #[arg(long, default_value = "0")]
    lac_mode: usize,

    // Whether to use function reduce
    #[arg(long, action = clap::ArgAction::Set)]
    is_function_reduce: bool,

    // Number of worker threads for computing Raw LAC, 0 means no parallelism
    #[arg(long, default_value = "0")]
    n_works: usize,

    // Number of SAT solver threads = 0 uses abc default solver >=1 uses cryptominisat
    #[arg(long, default_value = "0")]
    n_satsolver_works: usize,

    // Number of ALS calculations after each rewrite round
    #[arg(long, default_value = "1")]
    n_alsround_perrewrite: usize,

    // Error bound list 
    #[arg(long, default_value = "1")]
    error_bound_length: usize,

}

// Extract logic to separate function
fn run_iterative_rewrite_logic(args: Args) -> Result<()> {
    println!("========================================");
    println!("Starting Iterative Rewrite-Extraction Process");
    println!("========================================");
    println!("Input file: {:?}", args.input);
    println!("Working directory: {:?}", args.work_dir);
    println!("Outer iterations: {}", args.outer_iterations);
    println!("Optimization mode: {}", args.rewrite_mode);
    println!("Extraction algorithm: {}", args.extract_mode);
    println!("========================================");

    // 创建工作目录
    std::fs::create_dir_all(&args.work_dir)?;
    // Print complete configuration
    println!("Complete configuration: {:#?}", args);
    // 构建配置
    let mut config = IterativeRewriteConfig {
        input_eqn: args.input,
        work_dir: args.work_dir,
        outer_iterations: args.outer_iterations,
        saturate_times: args.saturate_times,
        node_limit: args.node_limit,
        node_limit_ratio: args.node_limit_ratio,
        time_limit: Duration::from_secs(args.time_limit),
        rewrite_mode: args.rewrite_mode,
        extract_mode: args.extract_mode,
        parallel_ann_num: args.parallel_ann_num,
        ann_iterations: args.ann_iterations,
        temperature_ratio: args.temperature_ratio,
        mutation_prob: args.mutation_prob,
        delay_weight: args.delay_weight,
        use_subgraph: args.use_subgraph,
        num_subgraphs: args.num_subgraphs,
        subgraph_w: args.subgraph_w,
        subgraph_d: args.subgraph_d,
        subgraph_m: args.subgraph_m,
        subgraph_is_use_departure: args.subgraph_is_use_departure,
        subgraph_mode: args.subgraph_mode,
        subgraph_mode_shift_ratio: args.subgraph_mode_shift_ratio,
        subgraph_f: args.subgraph_f,
        profile: args.profile,
        topo_method: match args.topo_method.as_str() {
            "simple_node_count" => TopologyDistanceMethod::SimpleNodeCount,
            "structural_hash" => TopologyDistanceMethod::StructuralHash,
            "depth_width" => TopologyDistanceMethod::DepthWidth,
            _ => {
                warn!(
                    "Unknown topology distance method."
                );
                TopologyDistanceMethod::SimpleNodeCount
            }
        },
        ref_eqn: args.ref_eqn,
        merge_opt_efforts: args.merge_opt_efforts,
        last_global_opt: args.last_global_opt,
        temp_flag: args.temp_flag,
        cost_agent: CostAgent::default(),
        mode_str: args.mode_str,
        is_semantic_eq_check: args.is_semantic_eq_check,
        current_mode: 0,
        poconfig: args.poconfig,
        error_mode: args.error_mode,
        random_seed: args.random_seed,
        max_ham_dist: args.max_ham_dist,
        max_error_dist: args.max_error_dist,
        prefix_apx_serial: Vec::new(),
        prefix_apx_egg: Vec::new(),
        original_choice: OriginalChoice::default(),
        golden_choices: HashMap::new(),
        lac_mode: args.lac_mode,
        is_function_reduce: args.is_function_reduce,
        n_patterns: args.n_patterns,
        n_works: args.n_works,
        n_satsolver_works: args.n_satsolver_works,
        nTopk: args.n_topk,
        minAcc: args.min_acc,
        n_alsround_perrewrite: args.n_alsround_perrewrite,
        error_bound_length: args.error_bound_length,
    };

    // Run iterative rewrite
    println!("Starting iterative rewrite process...");


    run_iterative_rewrite_modestrV3(config);

    println!("========================================");
    println!("✅ Iterative Rewrite-Extraction Process Completed");
    println!("========================================");
    Ok(())
}

fn main() -> Result<()> {
    // 1. 初始化日志
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Off)
        .init();

    let args = Args::parse();

    // 2. Validate input
    if !args.input.exists() {
        anyhow::bail!("Input file does not exist: {:?}", args.input);
    }

    // 3. Prevent Stack Overflow
    let builder = thread::Builder::new()
        .name("worker-thread".into())
        .stack_size(128 * 1024 * 1024); // 128MB

    let handle = builder.spawn(move || -> Result<()> { run_iterative_rewrite_logic(args) })?;

    // 4. Handle thread panic
    match handle.join() {
        Ok(result) => result,
        Err(e) => {
            // Capture panic information and print
            if let Some(panic_msg) = e.downcast_ref::<&str>() {
                println!("Thread panicked: {}", panic_msg);
            } else if let Some(panic_msg) = e.downcast_ref::<String>() {
                println!("Thread panicked: {}", panic_msg);
            } else {
                println!("Thread panicked with unknown error");
            }
            std::panic::resume_unwind(e);
        }
    }
}
