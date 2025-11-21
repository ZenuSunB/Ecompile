// src/main.rs  
use anyhow::Result;  
use clap::Parser;  
use log::info;  
use std::path::PathBuf;  
use std::time::Duration;  
mod iterative_rewrite;  
use iterative_rewrite::{IterativeRewriteConfig, run_iterative_rewrite};  
  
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
    #[arg(long, default_value = "200000000")]  
    node_limit: usize,  
  
    /// 时间限制（秒）  
    #[arg(long, default_value = "60")]  
    time_limit: u64,  
  
    /// 优化模式：node_depth_cost 或 node_sum_cost  
    #[arg(long, default_value = "node_depth_cost")]  
    rewrite_mode: String,  
  
    /// 提取算法名称  
    #[arg(long, default_value = "random-sim-ann-based-faster-bottom-up-fast-par")]  
    extract_mode: String,  
  
    /// 模拟退火并行数量  
    #[arg(long, default_value = "16")]  
    parallel_ann_num: usize,  
  
    /// 模拟退火迭代次数  
    #[arg(long, default_value = "2")]  
    ann_iterations: usize,  
  
    /// 模拟退火初始温度比例  
    #[arg(long, default_value = "0.8")]  
    temperature_ratio: f64,  
  
    /// 是否使用子图模式  
    #[arg(long)]  
    use_subgraph: bool,  
  
    /// 子图数量（仅在 use_subgraph=true 时有效）  
    #[arg(long, default_value = "2")]  
    num_subgraphs: usize,  
      
    // 移除了 abc_exe、lib_file、synthesis_script、eval_script 参数  
}  
  
fn main() -> Result<()> {  
    env_logger::Builder::from_default_env()  
        .filter_level(log::LevelFilter::Off)  
        .init();  
  
    let args = Args::parse();  
  
    // 验证输入文件存在  
    if !args.input.exists() {  
        anyhow::bail!("输入文件不存在: {:?}", args.input);  
    }  
  
    info!("========================================");  
    info!("启动迭代式重写-提取流程");  
    info!("========================================");  
    info!("输入文件: {:?}", args.input);  
    info!("工作目录: {:?}", args.work_dir);  
    info!("外层迭代次数: {}", args.outer_iterations);  
    info!("优化模式: {}", args.rewrite_mode);  
    info!("提取算法: {}", args.extract_mode);  
    info!("========================================");  
  
    // 创建工作目录  
    std::fs::create_dir_all(&args.work_dir)?;  
  
    // 构建配置（移除了 abc_config 和 synthesis_script）  
    let config = IterativeRewriteConfig {  
        input_eqn: args.input,  
        work_dir: args.work_dir,  
        outer_iterations: args.outer_iterations,  
        saturate_times: args.saturate_times,  
        node_limit: args.node_limit,  
        time_limit: Duration::from_secs(args.time_limit),  
        rewrite_mode: args.rewrite_mode,  
        extract_mode: args.extract_mode,  
        parallel_ann_num: args.parallel_ann_num,  
        ann_iterations: args.ann_iterations,  
        temperature_ratio: args.temperature_ratio,  
        use_subgraph: args.use_subgraph,  
        num_subgraphs: args.num_subgraphs,  
    };  
  
    // 运行迭代重写  
    info!("开始执行迭代重写流程...");  
    run_iterative_rewrite(config)?;  
  
    info!("========================================");  
    info!("✅ 迭代式重写-提取流程完成");  
    info!("========================================");  
    Ok(())  
}