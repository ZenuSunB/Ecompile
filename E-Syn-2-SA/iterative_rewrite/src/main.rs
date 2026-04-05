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
#[command(author, version, about = "迭代式 E-Graph 重写-提取工具", long_about = None)]
struct Args {
    /// 输入 EQN 文件路径  
    #[arg(short, long)]
    input: PathBuf,

    /// 工作目录  
    #[arg(short, long)]
    work_dir: PathBuf,

    /// 外层迭代次数（重写-提取循环次数）  
    #[arg(long, default_value = "10")]
    outer_iterations: usize,

    /// 每轮内部饱和迭代次数  
    #[arg(long, default_value = "10")]
    saturate_times: usize,

    /// 节点数量限制  
    #[arg(long, default_value = "5000000")]
    node_limit: usize,

    /// 节点数量限制  
    #[arg(long, default_value = "10")]
    node_limit_ratio: usize,

    /// 时间限制（秒）  
    #[arg(long, default_value = "600000")]
    time_limit: u64,

    /// 优化模式：node_depth_cost 或 node_sum_cost  
    #[arg(long, default_value = "node_depth_cost")]
    rewrite_mode: String,

    /// 提取算法名称  
    #[arg(long, default_value = "random-sim-ann-based-faster-bottom-up-fast-par")]
    extract_mode: String,

    /// 模拟退火并行数量  
    #[arg(long, default_value = "24")]
    parallel_ann_num: usize,

    /// 模拟退火迭代次数  
    #[arg(long, default_value = "6")]
    ann_iterations: usize,

    /// 模拟退火初始温度比例  
    #[arg(long, default_value = "0.9")]
    temperature_ratio: f64,

    /// 变异系数
    #[arg(long, default_value = "0.5")]
    mutation_prob: f64,

    /// 模拟退火estimate delay全权重
    #[arg(long, default_value = "1")]
    delay_weight: f64,

    /// 是否使用子图模式  
    #[arg(long, action = clap::ArgAction::Set)]
    use_subgraph: bool,

    /// 子图数量（弃用）  
    #[arg(long, default_value = "2")]
    num_subgraphs: usize,

    /// 子图合并优化努力  0:  仅进行合并
    ///                  1: 进行buffer/upsize/dnsize优化
    #[arg(long, default_value = "1")]
    merge_opt_efforts: usize,

    /// 子图切分参数W   
    #[arg(long, default_value = "5")]
    subgraph_w: usize,

    /// 子图切分参数D
    #[arg(long, default_value = "4")]
    subgraph_d: usize,

    /// 子图切分参数M
    #[arg(long, default_value = "0")]
    subgraph_m: usize,

    /// 子图切分参数F
    #[arg(long, default_value = "3")]
    subgraph_f: usize,

    /// 子图切分参数is_use_departure
    #[arg(long, action = clap::ArgAction::Set)]
    subgraph_is_use_departure: bool,

    /// 子图模式，0：global_critical_path, 1：local_slow_window
    /// 默认使用 global_critical_path
    #[arg(long, default_value = "0")]
    subgraph_mode: usize,

    #[arg(long, default_value = "0.5")]
    subgraph_mode_shift_ratio: f64,

    /// 最后一次是否启用全局优化
    #[arg(long, action = clap::ArgAction::Set)]
    last_global_opt: bool,

    /// 模式字符串
    #[arg(long, default_value = "1f;10sc;9sw")]
    mode_str: String,

    /// 是否开启语义等价检查
    #[arg(long, action = clap::ArgAction::Set)]
    is_semantic_eq_check: bool,

    /// 启用性能分析和指标收集  
    #[arg(long)]
    profile: bool,

    #[arg(long, default_value = "structural_hash")]
    topo_method: String,

    // 输入的参考 EQN 文件路径
    #[arg(long, default_value = "")]
    ref_eqn: PathBuf,

    #[arg(long)]
    temp_flag: bool,

    // 是否使用baseline iterative rewrite
    #[arg(long)]
    baseline: bool,

    // 近似综合参数, poconfig文件路径
    #[arg(long, default_value = "")]
    poconfig: String,

    // 近似综合参数, 错误模式：ham 或 error
    #[arg(long, default_value = "40")]
    error_mode: String,

    // 近似综合参数, 最大汉明距离
    #[arg(long, default_value = "40")]
    max_ham_dist: usize,

    // 近似综合参数, 最大误差距离
    #[arg(long, default_value = "40")]
    max_error_dist: String,

    // 近似综合参数, 每轮至少applyAndverifly的LAC数量
    #[arg(long, default_value = "100")]
    n_topk: usize,

    // 近似综合参数, 每轮至少accept的LAC数量
    #[arg(long, default_value = "1")]
    min_acc: usize,

    // 计算Raw LAC时的仿真向量数量
    #[arg(long, default_value = "0")]
    n_patterns: usize,

    // LAC模式：0: const-lac; 1: sasimi-lac; 2: const-lac first then sasimi-lac
    #[arg(long, default_value = "0")]
    lac_mode: usize,

    // 是否采用functionn reduce
    #[arg(long, action = clap::ArgAction::Set)]
    is_function_reduce: bool,

    // 计算Raw LAC时的工作线程数量，0表示不采用并行
    #[arg(long, default_value = "0")]
    n_works: usize,

    // 计算SAT求解器线程数量 = 0 使用abc默认求解器 >=1 使用cryptominisat
    #[arg(long, default_value = "0")]
    n_satsolver_works: usize,
}

// 将原有逻辑提取到单独函数
fn run_iterative_rewrite_logic(args: Args) -> Result<()> {
    println!("========================================");
    println!("启动迭代式重写-提取流程");
    println!("========================================");
    println!("输入文件: {:?}", args.input);
    println!("工作目录: {:?}", args.work_dir);
    println!("外层迭代次数: {}", args.outer_iterations);
    println!("优化模式: {}", args.rewrite_mode);
    println!("提取算法: {}", args.extract_mode);
    println!("========================================");

    // 创建工作目录
    std::fs::create_dir_all(&args.work_dir)?;
    // 打印完整的配置信息
    println!("完整配置: {:#?}", args);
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
                    "未知的拓扑距离方法: {}，使用默认的 simple_node_count",
                    args.topo_method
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
    };

    // 运行迭代重写
    println!("开始执行迭代重写流程...");

    if args.profile {
        run_iterative_rewrite_profile(
            config,
            match args.topo_method.as_str() {
                "simple_node_count" => TopologyDistanceMethod::SimpleNodeCount,
                "structural_hash" => TopologyDistanceMethod::StructuralHash,
                "depth_width" => TopologyDistanceMethod::DepthWidth,
                _ => {
                    warn!(
                        "未知的拓扑距离方法: {}，使用默认的 simple_node_count",
                        args.topo_method
                    );
                    TopologyDistanceMethod::SimpleNodeCount
                }
            },
        );
    } else if args.baseline {
        run_iterative_rewrite_baseline(config);
    } else {
        // run_iterative_rewrite(config);
        run_iterative_rewrite_modestrV3(config);
    }

    println!("========================================");
    println!("✅ 迭代式重写-提取流程完成");
    println!("========================================");
    Ok(())
}

fn main() -> Result<()> {
    // 1. 初始化日志
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Off)
        .init();

    let args = Args::parse();

    // 2. 验证输入
    if !args.input.exists() {
        anyhow::bail!("输入文件不存在: {:?}", args.input);
    }

    // 3. 防止 Stack Overflow
    let builder = thread::Builder::new()
        .name("worker-thread".into())
        .stack_size(128 * 1024 * 1024); // 128MB

    let handle = builder.spawn(move || -> Result<()> { run_iterative_rewrite_logic(args) })?;

    // 4. 处理线程 Panic
    match handle.join() {
        Ok(result) => result,
        Err(e) => {
            // 捕获panic信息并打印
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
