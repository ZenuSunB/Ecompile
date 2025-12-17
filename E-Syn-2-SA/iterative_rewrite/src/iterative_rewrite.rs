// src/iterative_rewrite.rs
use egg::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant}; 
use log::{info, warn};
use serde::{Serialize};  
use anyhow::{Context, Result};
use colored::*;
use indexmap::IndexMap; 
use std::collections::HashMap;  
use rayon::prelude::*;
// 从 e-rewriter 导入
use e_rewriter::utils::language::make_rules;
use e_rewriter::utils::language::make_old_rules;
use e_rewriter::utils::language::Prop;
use e_rewriter::utils::preprocess::{
    preprocess_file_concat, preprocess_file_order, process_file,
    process_json_prop,
};
use e_rewriter::utils::runner_modified::Runner as ModifiedRunner;
use e_rewriter::utils::runner_modified::Report as Report;
use e_rewriter::utils::runner_modified::BackoffScheduler as BackoffScheduler;

// 从 extraction-gym 导入
use extraction_gym::extract::faster_bottom_up::{
    FasterBottomUpExtractorRandomIncremental, FasterBottomUpFastSimulatedAnnealingExtractorParallel,
};
use extraction_gym::extract::ExtractionResult;
use extraction_gym::extract::Extractor;
use extraction_gym::extract::faster_greedy_dag::FasterGreedyDagExtractor;  
use extraction_gym::extract::fastest_slewdelay_greedy::FastestSlewDelayParallelSA;  
use extraction_gym::extract::fastest_delay_greedy::FastestDelayGreedyExtractor;  
use extraction_gym::extract::cost_conversion::call_abc_external_area;
use extraction_gym::extract::cost_conversion::call_abc_external_delay;
use extraction_gym::extract::cost_conversion::call_abc_external_with_mode_with_command;
use extraction_gym::extract::circuit_conversion::build_eqns_pipeline_light;  

// 从 egraph_serialize 导入
use egraph_serialize::*;

// -----------------------------------------------------------------
// -                          统计结构体                           -
// -----------------------------------------------------------------

/// 饱和结果    
pub struct SaturatedResult {
    pub egraph: egg::EGraph<Prop, ()>,
    pub roots: Vec<Id>,
}

/// 用于返回提取阶段的细分时间
pub struct ExtractionTiming {
    pub serialize: Duration,
    pub extract: Duration,
    pub synthesis: Duration,
    pub rebuild: Duration,
}
impl Default for ExtractionTiming {
    fn default() -> Self {
        ExtractionTiming {
            serialize: Duration::new(0, 0),
            extract: Duration::new(0, 0),
            synthesis: Duration::new(0, 0),
            rebuild: Duration::new(0, 0),
        }
    }
}

/// 用于全局统计的总时间
#[derive(Default, Debug, Serialize)]
pub struct RewriteStats {
    pub io_time: Duration,
    pub rewrite_time: Duration,
    pub serialize_time: Duration,
    pub extract_time: Duration,
    pub synthesis_time: Duration,
    pub rebuild_time: Duration,
}

/// 用于profile存储csv的结构体
#[derive(Debug, Serialize)]
pub struct RewriteProfileRecord {
    pub sat_egraph_nodes: usize,
    pub sat_egraph_classes: usize,
    pub saturation_iteration: usize,
    pub saturation_search_time_ms: u128,
    pub saturation_apply_time_ms: u128,
    pub saturation_rebuild_time_ms: u128,
    pub saturation_time_ms: u128,
    // saturation_rules记录了一个饱和过程中的各个规则的应用时间，是一个字典
    pub saturation_rules: IndexMap<Symbol, f64>,
    // rule_ban_counts记录了各个规则被禁止应用的次数，是一个字典
    pub rule_ban_counts: IndexMap<Symbol, usize>,  
    pub total_rule_bans: usize,  


    pub eqn_depth: f64,
    pub extracted_cost: f64,
    pub ori_egraph_nodes: usize,
    pub ori_egraph_classes: usize,
    pub ext_egraph_nodes: usize,
    pub ext_egraph_classes: usize,
    
    pub extraction_time_ms: u128,
    pub synthesis_time_ms: u128,
    pub rebuild_time_ms: u128,
}
impl Default for RewriteProfileRecord {
    fn default() -> Self {
        RewriteProfileRecord {
            sat_egraph_nodes: 0,
            sat_egraph_classes: 0,
            saturation_iteration: 0,
            saturation_search_time_ms: 0,
            saturation_apply_time_ms: 0,
            saturation_rebuild_time_ms: 0,
            saturation_time_ms: 0,
            saturation_rules: IndexMap::new(),
            rule_ban_counts: IndexMap::new(),
            total_rule_bans: 0,
            eqn_depth: 0.0,
            extracted_cost: 0.0,
            ori_egraph_nodes: 0,
            ori_egraph_classes: 0,
            ext_egraph_nodes: 0,
            ext_egraph_classes: 0,
            extraction_time_ms: 0,
            synthesis_time_ms: 0,
            rebuild_time_ms: 0,
        }
    }
}

impl RewriteProfileRecord {
    // 定义一个方法，从report中提取数据更新RewriteProfileRecord
    pub fn update_from_report(
        &mut self,
        report: &Report,
    ) {
        self.saturation_iteration = report.iterations;
        self.saturation_search_time_ms = report.search_time as u128;
        self.saturation_apply_time_ms = report.apply_time as u128;
        self.saturation_rebuild_time_ms = report.rebuild_time as u128;
        self.saturation_time_ms = report.total_time as u128;
        self.saturation_rules = report.rule_search_times.clone();
        self.sat_egraph_nodes = report.egraph_nodes;
        self.sat_egraph_classes = report.egraph_classes;
        self.rule_ban_counts = report.ban_statistics.clone();
        self.total_rule_bans = report.ban_statistics.values().sum();
    }
}

/// 辅助函数：调用提取器  
fn extract_result_par(
    extractor: &Arc<dyn Extractor + Send + Sync>,
    egraph: &egraph_serialize::EGraph,
    root_eclasses: &[ClassId],
    cost_function: &str,
    random_prob: f64,
    num_samples: u32,
    total_iters: usize, 
    eqn_path: &str,  
) -> ExtractionResult {
    extractor.extract_par(
        egraph,
        root_eclasses,
        cost_function,
        random_prob,
        num_samples,
        total_iters,  
        eqn_path, 
    ) 
}
/// 辅助函数: 同步提取 (用于 FasterGreedyDagExtractor)  
fn extract_result(  
    extractor: &Box<dyn Extractor>,  
    egraph: &egraph_serialize::EGraph,
    root_eclasses: &[ClassId],  
    cost_function: &str,  
) -> ExtractionResult {  
    extractor.extract(egraph, root_eclasses, cost_function, 0.0)  
}

// -----------------------------------------------------------------
// -                          迭代重写配置                         -
// -----------------------------------------------------------------
#[derive(Debug, Clone, Copy)]  
pub enum TopologyDistanceMethod {  
    SimpleNodeCount,      // 简单节点数量差异  
    StructuralHash,       // 结构哈希距离 (Jaccard)  
    DepthWidth,           // 深度-宽度加权距离  
}  
  
pub struct IterativeRewriteConfig {
    pub input_eqn: PathBuf,
    pub work_dir: PathBuf,
    pub outer_iterations: usize,
    pub saturate_times: usize,
    pub node_limit: usize,
    pub node_limit_ratio: usize,
    pub time_limit: Duration,
    pub rewrite_mode: String,
    pub extract_mode: String,
    pub parallel_ann_num: usize,
    pub ann_iterations: usize,
    pub temperature_ratio: f64,
    pub delay_weight: f64,
    pub use_subgraph: bool,
    pub num_subgraphs: usize,
    pub subgraph_w: usize,
    pub subgraph_d: usize,
    pub subgraph_m: usize,
    pub subgraph_f: usize,
    pub profile: bool,
    pub topo_method: TopologyDistanceMethod,
    pub ref_eqn: PathBuf,
    pub merge_opt_efforts: usize,
    pub last_global_opt: bool,
    pub temp_flag: bool,
}

// -----------------------------------------------------------------
// -                          主迭代重写函数                          -
// -----------------------------------------------------------------
pub fn run_iterative_rewrite(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录  ----------------------------
    // 不要清理干净工作区，留下工作目录中的 best.v 和 ori.eqn 供后续使用
    println!("{} {:?}", "准备工作目录:".cyan(), config.work_dir);
    // 先在内存中保留要保留的文件内容（如果存在）
    let mut preserved_best: Option<Vec<u8>> = None;
    let mut preserved_ori: Option<Vec<u8>> = None;
    if config.work_dir.exists() {
        let best_path = config.work_dir.join("best.v");
        let ori_path = config.work_dir.join("ori.eqn");
        if best_path.exists() {
            preserved_best = Some(
                std::fs::read(&best_path)
                    .context(format!("读取要保留的文件 {:?} 失败", best_path))?,
            );
            println!("  保留文件: {:?}", best_path);
        }
        if ori_path.exists() {
            preserved_ori = Some(
                std::fs::read(&ori_path)
                    .context(format!("读取要保留的文件 {:?} 失败", ori_path))?,
            );
            println!("  保留文件: {:?}", ori_path);
        }
        std::fs::remove_dir_all(&config.work_dir)
            .context("清理旧工作目录失败")?;
    }
    // 重新创建工作目录
    std::fs::create_dir_all(&config.work_dir)
        .context("创建工作目录失败")?;
    // 将先前保留的文件写回到工作目录（如果有的话）
    if let Some(bytes) = preserved_best {
        let best_path = config.work_dir.join("best.v");
        std::fs::write(&best_path, &bytes)
            .context(format!("恢复保留文件 {:?} 失败", best_path))?;
        println!("  恢复保留文件: {:?}", best_path);
    }
    if let Some(bytes) = preserved_ori {
        let ori_path = config.work_dir.join("ori.eqn");
        std::fs::write(&ori_path, &bytes)
            .context(format!("恢复保留文件 {:?} 失败", ori_path))?;
        println!("  恢复保留文件: {:?}", ori_path);
    }
    println!("{} {:?}", "工作目录已准备:".cyan(), config.work_dir);
    println!("{} {:?}", "读取初始 EQN 文件:".cyan(), config.input_eqn);
    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path)
        .context("复制初始 EQN 文件失败")?;
    let (mut current_egraph, root_ids) = read_eqn_to_egraph(&circuit0_opt_path)    
        .context("读取 EQN 文件失败")?;    
    let mut current_roots: Vec<Id> = root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. 加载重写规则 ----------------------------
    let rules = make_rules();    
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. 初始化最佳成本 ----------------------------
    let mut best_cost = f64::MAX;    
    let mut profile_records = Vec::<RewriteProfileRecord>::new();

    // ---------------------------- 4. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        profile_records.push(RewriteProfileRecord::default()); // 为每轮迭代初始化一个记录

        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        // ---------------------------- 4.0 判断是否进行子图改写 ----------------------------
        if config.use_subgraph {  
            // ------------------------- 拆分子图 -------------------------  
            if (outer_iter < config.outer_iterations-1 || config.last_global_opt != true) {
                let split_start = Instant::now();  
                println!("{}", "进行关键路径子图拆分...".cyan());   
                let abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                match call_abc_external_with_mode_with_command(&abc_command, Some("critic_po")) { 
                    Ok((_, critic_po_mesg)) => {  
                        for line in critic_po_mesg.lines() {
                            println!("  >> [关键路径] {}", line);
                        }
                    }  
                    Err(e) => {  
                        return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e));  
                    }  
                }  
                let split_elapsed = split_start.elapsed();  
                println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                
                // ------------------------- 转换子图 -------------------------  
                let convert_start = Instant::now();  
                let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; strash; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                call_abc_external_with_mode_with_command(&abc_command, None);  
                let convert_elapsed = convert_start.elapsed();  
                println!("  >> [统计] 转换子图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                
                // ------------------------- 读取子图 -------------------------  
                let read_start = Instant::now();  
                let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                let (subgraph_egraph, subgraph_root_ids) = read_eqn_to_egraph(&subgraph_eqn_path)      
                    .context("读取子图 EQN 文件失败")?;  
                current_egraph = subgraph_egraph;  
                current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                let read_elapsed = read_start.elapsed();  
                
                // 累计总IO时间  
                stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                println!("  >> [统计] 读取子图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
            }
            else {
                println!("{}", "进行最后的全局优化...".cyan());   
                config.use_subgraph = false; // 关闭子图模式，进行全图优化
                // ------------------------- 转换全图 -------------------------  
                let convert_start = Instant::now();  
                let abc_command = format!("read -m {}/best.v; strash; write_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                call_abc_external_with_mode_with_command(&abc_command, None);  
                let convert_elapsed = convert_start.elapsed();  
                println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                
                // ------------------------- 读取全图 -------------------------  
                let read_start = Instant::now();  
                let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                let (egraph, root_ids) = read_eqn_to_egraph(&eqn_path)      
                    .context("读取全图 EQN 文件失败")?;  
                current_egraph = egraph;  
                current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                let read_elapsed = read_start.elapsed();  
                // 累计总IO时间  
                stats.io_time += convert_elapsed + read_elapsed;  
                println!("  >> [统计] 读取全图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
            }
        }


        // ---------------------------- 4.1 饱和阶段 ----------------------------
        println!("{}", "开始饱和阶段...".cyan());    
        let (saturated, rewrite_dur, rewrite_report) =  saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;

        stats.rewrite_time += rewrite_dur; // 累加重写时间
        println!("  >> [信息] 饱和完成:\n     饱和前: {} 个节点, {} 个等价类\n     饱和后: {} 个节点, {} 个等价类",      
            current_egraph.total_size().to_string().purple(),      
            current_egraph.number_of_classes().to_string().purple(),    
            saturated.egraph.total_size().to_string().purple(),      
            saturated.egraph.number_of_classes().to_string().purple()    
        );    
        
        // ---------------------------- 4.2 提取阶段 ----------------------------
        println!("{}", "开始提取阶段...".cyan());    
        let (extracted_egraph, extracted_roots, mut current_cost, extract_timing) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &config,    
        )?;    

        // ---------------------------- 4.3 提取合并阶段 ----------------------------  
        if (config.use_subgraph) {  
            if(outer_iter < config.outer_iterations-1 || config.last_global_opt != true) {
                let io_start = Instant::now();  
                println!("{}", "进行关键路径子图合并...".cyan());   
                // ------------------------- 调用abc将改写后的.v网表和非关键路径子图合并为完整网表，并覆盖rewrite_result.v
                let abc_command;
                if (config.merge_opt_efforts == 2) {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; &get -n; &dch; &nf; &put; topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                }
                else if (config.merge_opt_efforts == 1) {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if (config.merge_opt_efforts == 0) {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else {
                    return Err(anyhow::anyhow!("不支持的子图合并优化努力参数: {}", config.merge_opt_efforts));

                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => {  
                        current_cost = abc_metric as f64;  
                    }  
                    Err(e) => {  
                        return Err(anyhow::anyhow!("ABC 合并失败: {}", e));  
                    }  
                }  
                stats.io_time += io_start.elapsed(); // 记录 IO 时间  
                println!("  >> [统计] 合并netlist IO时间: {}", format!("{:?}", io_start.elapsed()).yellow());  
            }
        } 

        // -----------------------------收集深度信息
        {
            println!("{}", "计算改写后AIG深度...".cyan());   
            let abc_command = format!("read -m {}/rewrite_result.v; strash; ps;", config.work_dir.display());  
            match call_abc_external_with_mode_with_command(&abc_command, Some("get_aig_depth")) { 
                Ok((_, depth_mesg)) => {  
                    for line in depth_mesg.lines() {
                        println!("  >> [网表深度] {}", line);
                    }
                }  
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC 获取AIG深度失败: {}", e));  
                }  
            }  

            println!("{}", "计算改写后表达式深度...".cyan());  
            // 读取 rewrite_result.v 转换为 temp.eqn，并转换为 e-graph 计算深度
            let temp_eqn_path = config.work_dir.join("temp_depth.eqn");  
            let abc_command = format!("read -m {}/rewrite_result.v; strash; write_eqn {};", config.work_dir.display(), temp_eqn_path.display());  
            match call_abc_external_with_mode_with_command(&abc_command, None) { 
                Ok((_, _)) => {  
                    let (temp_egraph, temp_root_ids) = read_eqn_to_egraph(&temp_eqn_path)      
                        .context("读取 temp_depth.eqn 文件失败")?;  
                    let temp_roots: Vec<Id> = temp_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let expr_unit_depth = calculate_egraph_unit_depth(&temp_egraph, &temp_roots);  
                    let expr_cost_depth = calculate_egraph_depth(&temp_egraph, &temp_roots);  
                    println!("  >> [表达式深度] {}", expr_unit_depth.to_string().purple()); 
                    println!("  >> [表达式加权深度] {}", expr_cost_depth.to_string().purple());    
                }
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC 获取表达式深度失败: {}", e));  
                }  
            }
        }



        // -----------------------------debug cec检验
        // {
        //     println!("{}", "进行cec等价性检验...".cyan());   
        //     let abc_command = format!("read -m {}/rewrite_result.v; strash; write_eqn {}/temp4cec.eqn; cec {}/temp4cec.eqn {}/ori.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
        //         Ok((_, cec_result)) => {  
        //             if cec_result == "Yes" {
        //                 println!("{}", "  >> [信息] ABC 等价检验通过".green());
        //             } else {
        //                 println!("{}", "  >> [信息] ABC 等价检验失败".red());
        //             }
        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC 等价检验失败: {}", e));  
        //         }  
        //     }  
        // }


        // -----------------------------TODO：在E-graph上找到关键路径的End Point（PO）所对应的根节点，以及关键路径的Start Point（PI）所对应的叶节点，统计从sp到ep的表达式深度
        {
            
        }



        // ---------------------------- 4.4 更新时间记录器 ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // 更新profile记录
        profile_records[outer_iter].update_from_report(&rewrite_report); // 更新当前轮次的
        profile_records[outer_iter].eqn_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots) as f64;
        profile_records[outer_iter].extracted_cost = current_cost;
        profile_records[outer_iter].ori_egraph_nodes = current_egraph.total_size();
        profile_records[outer_iter].ori_egraph_classes = current_egraph.number_of_classes();
        profile_records[outer_iter].ext_egraph_nodes = extracted_egraph.total_size();
        profile_records[outer_iter].ext_egraph_classes = extracted_egraph.number_of_classes();
        profile_records[outer_iter].extraction_time_ms = extract_timing.extract.as_millis();
        profile_records[outer_iter].synthesis_time_ms = extract_timing.synthesis.as_millis();
        profile_records[outer_iter].rebuild_time_ms = extract_timing.rebuild.as_millis();
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.5 检查是否改进 ----------------------------    
        if current_cost < best_cost { 
            let improv_msg;
            if best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ 首次提取，成本: {:.2}",      
                    current_cost    
                );
            } else {        
                improv_msg = format!(
                    "✓ 改进: {:.2}% ({:.2} -> {:.2})",      
                    (best_cost - current_cost) / best_cost * 100.0,    
                    best_cost,    
                    current_cost    
                );
            }
            println!("{}", improv_msg.green().bold());    

            // 保存当前最佳结果到工作目录
            let rewrite_v_path = config.work_dir.join("rewrite_result.v");
            let rewrite_eqn_path = config.work_dir.join("rewrite_result.eqn");
            let best_v_path = config.work_dir.join("best.v");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("复制 rewrite_result.v 到 best.v 失败")?;
            }
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("复制 rewrite_result.eqn 到 best.eqn 失败")?;
            }
            // 更新最佳结果
            best_cost = current_cost;  
            // 这里仅仅当全图改写的时候复用current_egraph和current_roots，子图改写会在下一轮重新读取拆分的子图
            current_egraph = extracted_egraph;  
            current_roots = extracted_roots;  
            
            println!("使用提取后的 e-graph: {} 个节点, {} 个等价类",    
                current_egraph.total_size().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            let degen_msg = format!(
                "✗ 退化: {:.2}% ({:.2} -> {:.2})",      
                (current_cost - best_cost) / best_cost * 100.0,    
                best_cost,    
                current_cost    
            );
            println!("{}", degen_msg.red());    
        }    

        println!("本轮迭代总耗时: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. 保存最终结果 ----------------------------    
    println!("{}", "\n========== 保存最终结果 ==========".blue().bold());    
    println!("最佳成本: {}", format!("{:.2}", best_cost).green().bold());
    let total_duration = total_start_time.elapsed();

    // ---------------------------- 6. 打印时间统计汇总表 ----------------------------    
    println!("{}", "\n========== 性能统计汇总 ==========".yellow().bold());    
    println!("{:<20} | {:<20}", "阶段 (Stage)", "耗时 (Duration)");    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & 初始化", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "逻辑重写 (Rewrite)", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "序列化 (Serialize)", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "提取求解 (Extract)", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "综合 (Synthesis)", format!("{:?}", stats.synthesis_time).cyan());  // 新增这行  
    println!("{:<20} | {}", "图重建 (Rebuild)", format!("{:?}", stats.rebuild_time).cyan());    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 将stats保存为csv文件，使用时间戳命名 ----------------------------    
    save_profile_records(&profile_records, &config.work_dir).context("保存 Profile 记录失败")?;

    println!("{}", "\n迭代式重写-提取流程完成".green());    
    // 打印，所有规则的总禁用次数
    let mut total_ban_counts: HashMap<Symbol, usize> = HashMap::new();  
    for record in &profile_records {  
        for (rule, &count) in &record.rule_ban_counts {  
            *total_ban_counts.entry(*rule).or_insert(0) += count;  
        }  
    }
    println!("\n所有规则总禁用次数:");
    for (rule, &count) in &total_ban_counts {
        println!("规则 {:?}: {}", rule, count);
    }
    // 打印，总禁用次数
    let grand_total_bans: usize = total_ban_counts.values().sum();
    println!("总禁用次数: {}", grand_total_bans);   
    Ok(())    
}

pub fn save_profile_records(  
    records: &Vec<RewriteProfileRecord>,  
    work_dir: &PathBuf,  
) -> Result<()> {  
    let profile_csv_path = work_dir.join(format!("../runtime_csv/rewrite_profile_{}.csv", chrono::Local::now().format("%Y%m%d_%H%M%S")));  
    let mut wtr = csv::WriterBuilder::new()  
        .delimiter(b',')  
        .from_path(&profile_csv_path)  
        .context("创建 Profile CSV 文件失败")?;  
    
    // 收集规则名称以构建表头
    let mut rule_names: Vec<Symbol> = Vec::new();  
    for record in records {  
        for rule in record.saturation_rules.keys() {  
            if !rule_names.contains(rule) {  
                rule_names.push(*rule);  
            }  
        }  
    }
    // 写入表头  
    let mut header: Vec<String> = vec![
        "eqn_depth".to_string(),
        "extracted_cost".to_string(),
        "saturation_iteration".to_string(),
        "ori_egraph_nodes".to_string(),
        "ori_egraph_classes".to_string(),
        "sat_egraph_nodes".to_string(),
        "sat_egraph_classes".to_string(),
        "ext_egraph_nodes".to_string(),
        "ext_egraph_classes".to_string(),
        "saturation_time_ms".to_string(),
        "extraction_time_ms".to_string(),
        "synthesis_time_ms".to_string(),
        "rebuild_time_ms".to_string(),
        "saturation_search_time_ms".to_string(),
        "saturation_apply_time_ms".to_string(),
        "saturation_rebuild_time_ms".to_string(),
    ];
    for rule in &rule_names {
        header.push(format!("rule_{}_time_ms", rule)); 
    }
    for rule in &rule_names {
        header.push(format!("rule_{}_ban_count", rule)); 
    }
    header.push("total_rule_bans".to_string());

    wtr.write_record(&header).context("写入 Profile CSV 表头失败")?;
    
    // 写入数据记录  
    for record in records {  
        let mut row: Vec<String> = vec![  
            format!("{:.2}", record.eqn_depth),  
            format!("{:.2}", record.extracted_cost), 
            record.saturation_iteration.to_string(),  
            record.ori_egraph_nodes.to_string(),  
            record.ori_egraph_classes.to_string(),  
            record.sat_egraph_nodes.to_string(),  
            record.sat_egraph_classes.to_string(),  
            record.ext_egraph_nodes.to_string(),  
            record.ext_egraph_classes.to_string(), 
            record.saturation_time_ms.to_string(),  
            record.extraction_time_ms.to_string(),  
            record.synthesis_time_ms.to_string(),  
            record.rebuild_time_ms.to_string(),  
            record.saturation_search_time_ms.to_string(),  
            record.saturation_apply_time_ms.to_string(),  
            record.saturation_rebuild_time_ms.to_string(),  
        ];  
        for rule in &rule_names {  
            let time = record.saturation_rules.get(rule).unwrap_or(&0.0);  
            row.push(format!("{:.4}", time));  
        }  
        for rule in &rule_names {  
            let count = record.rule_ban_counts.get(rule).unwrap_or(&0);  
            row.push(count.to_string());  
        }  
        row.push(record.total_rule_bans.to_string());
        wtr.write_record(&row).context("写入 Profile CSV 记录失败")?;  
    }
    wtr.flush().context("刷新 Profile CSV 文件失败")?;  
    println!("Profile 数据已保存到: {:?}", profile_csv_path);  
    Ok(())  
}

// -----------------------------------------------------------------
// -                          饱和阶段函数                          -
// -----------------------------------------------------------------

pub fn saturate_circuit(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration, Report, )> {
    // 设置饱和后的节点数量最多为饱和前的config.node_limit 倍 和 node_limit 的最小值
    let node_number_before = egraph.total_size();
    let real_node_limit = std::cmp::min(
        node_number_before * config.node_limit_ratio,
        config.node_limit,
    );

    let mut runner = ModifiedRunner::default()
        .with_explanations_enabled()
        .with_egraph(egraph.clone())
        .with_time_limit(config.time_limit)
        .with_iter_limit(config.saturate_times)
        .with_node_limit(real_node_limit)
        .with_scheduler(BackoffScheduler::default()  
        .with_initial_match_limit(10000000)
        .with_ban_length(0));      

    runner.roots = roots.to_vec();
    // [统计] 重写时间
    let rewrite_start = Instant::now();
    let runner_result = runner.run(rules);
    let rewrite_time = rewrite_start.elapsed();
    
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());
        
    let stop_reason = format!("{:?}", runner_result.stop_reason);
    println!("  >> [信息] 重写停止原因: {}", stop_reason.dimmed());
    let report = runner_result.report();  
    Ok((SaturatedResult {
        egraph: runner_result.egraph,
        roots: runner_result.roots,
    }, rewrite_time, report))
}

// -----------------------------------------------------------------
// -                          萃取阶段函数                          -
// -----------------------------------------------------------------
pub fn extract_best_circuit(  
    egraph: &egg::EGraph<Prop, ()>,  
    roots: &[Id],  
    config: &IterativeRewriteConfig,  
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, f64, ExtractionTiming)> {  
    info!("开始提取阶段，使用算法: {}", config.extract_mode);  
      
    // 1. 序列化 E-graph  
    let (serialized_egraph, root_eclasses, serialize_time) =  
        serialize_egraph_with_costs_fast_json(egraph, roots)?;  
    
    // 2. 执行提取  
    let (extraction_result, extract_time, synthesis_time) =    
        perform_extraction(config, &serialized_egraph, &root_eclasses)?;
      
    // 3. 提取成本  
    let cost = extraction_result.abc_cost.unwrap_or_else(|| {  
        warn!("{}", "提取结果缺少 ABC 成本，使用节点数量作为替代".yellow());  
        extraction_result.choices.len() as f64  
    });
    println!("{}", format!("  >> [信息] 提取完成，成本: {:.2}", cost)); 
    println!("  >> [统计] 提取耗时: {}", format!("{:?}", extract_time).yellow());
    println!("  >> [统计] 综合耗时: {}", format!("{:?}", synthesis_time).yellow());

    // 4. 重建 E-graph  
    let (extracted_egraph, extracted_roots, rebuild_time) =  
        rebuild_egraph(&extraction_result, &serialized_egraph, &root_eclasses)?;  
      
    // 5. 打包时间数据  
    let timing = ExtractionTiming {  
        serialize: serialize_time,  
        extract: extract_time,  
        synthesis: synthesis_time, 
        rebuild: rebuild_time,  
    };  
      
    Ok((extracted_egraph, extracted_roots, cost, timing))  
}


pub fn serialize_egraph_with_costs_fast_json(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
) -> Result<(egraph_serialize::EGraph, Vec<ClassId>, Duration)> {
    let start_total = Instant::now();
    use egraph_serialize::*;
    // --- 阶段 1: ID 规范化 (Roots Normalization) ---
    // 这部分极快 (1µs)，保持原样
    let root_eclasses: Vec<ClassId> = roots
        .iter()
        .map(|id| ClassId::from(format!("{}", egraph.find(*id))))
        .collect();
    // --- 阶段 2 & 3 融合: 生成图的同时计算 Cost ---
    let mut out = EGraph::default();
    // 1. 预分配内存 (防止 Map 扩容)
    let total_nodes = egraph.total_number_of_nodes();
    out.nodes.reserve(total_nodes); 
    // 2. 收集 Class 引用，避免 par_bridge 锁竞争
    let classes: Vec<&egg::EClass<Prop, ()>> = egraph.classes().collect();
    // 3. 并行生成节点 + 计算 Cost
    let all_nodes: Vec<(NodeId, Node)> = classes
        .par_iter() // 使用 par_iter (分治)，无锁竞争，极快
        .flat_map_iter(|class| {
            let class_id_str = class.id.to_string(); 
            let class_id_obj = ClassId::from(class_id_str.clone());

            class.nodes.iter().enumerate().map(move |(i, node)| {
                // key = "{class_id}.{i}"
                let mut node_key_str = class_id_str.clone();
                node_key_str.push('.');
                node_key_str.push_str(&i.to_string());
                let node_key = NodeId::from(node_key_str);

                // children = "{child_id}.0"
                let children: Vec<NodeId> = node.children()
                    .iter()
                    .map(|child_id| {
                        let mut s = child_id.to_string();
                        s.push_str(".0");
                        NodeId::from(s)
                    })
                    .collect();

                // op string
                let op_str = node.to_string();

                // 【关键优化点】在此处直接计算 Cost！
                // 利用已经生成的 op_str，不需要再次 match 或遍历
                let cost_val = match op_str.as_str() {
                    "+" => 3.0,
                    "!" => 2.0,
                    "*" => 4.0,
                    _ => 1.0, // 默认值 (你可以改为 node.cost 如果 egg node 有 cost)
                };

                let serialized_node = Node {
                    op: op_str, 
                    children,
                    eclass: class_id_obj.clone(),
                    cost: Cost::new(cost_val).unwrap(), // 直接写入正确 Cost
                };

                (node_key, serialized_node)
            })
        })
        .collect();

    // 4. 批量插入
    for (key, value) in all_nodes {
        out.nodes.insert(key, value);
    }

    // 设置 roots
    out.root_eclasses = root_eclasses.clone();
    let total_duration = start_total.elapsed();
    println!("  >> [统计] 序列化耗时: {:?}", total_duration);
    Ok((out, root_eclasses, total_duration))
}

/// 根据配置选择并执行提取算法  
fn perform_extraction(    
    config: &IterativeRewriteConfig,    
    serialized_egraph: &egraph_serialize::EGraph,    
    root_eclasses: &[ClassId]  
) -> Result<(ExtractionResult, Duration, Duration)> {  
    let cost_function: Arc<str> = Arc::from(config.rewrite_mode.as_str());    
    let (result, extract_time, synthesis_time) = match config.extract_mode.as_str() {    
        "random-sim-ann-based-faster-bottom-up-fast-par" => {      
            let extractor: Arc<dyn Extractor + Send + Sync> = Arc::new(      
                FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(      
                    FasterBottomUpExtractorRandomIncremental,      
                    config.work_dir.clone(),      
                )      
            );      
            let mut example_eqn_path = config.work_dir.join("circuit0_opt.eqn");    
            if config.use_subgraph {
                example_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");    
            }
            let start = Instant::now();    
            let result = extract_result_par(      
                &extractor,      
                serialized_egraph,      
                root_eclasses,      
                &cost_function,      
                config.temperature_ratio,      
                config.parallel_ann_num as u32,      
                config.ann_iterations,      
                example_eqn_path.to_str().unwrap(),      
            );    
            let duration = start.elapsed();    
              
            (result, duration, Duration::ZERO)    
        }  
        "faster-bottom-up" => {      
            let extractor: Box<dyn Extractor> = Box::new(FasterGreedyDagExtractor);    
              
            let extract_start = Instant::now();    
            let mut extraction_result = extract_result(      
                &extractor,      
                serialized_egraph,      
                root_eclasses,      
                &cost_function,      
            );      
              
            let (dag_cost, dag_cost_extraction_result) = extraction_result      
                .calculate_dag_cost_with_extraction_result(serialized_egraph, root_eclasses);      
            extraction_result.dag_cost_json = Some(      
                serde_json::to_string_pretty(&dag_cost_extraction_result)      
                    .map_err(|e: serde_json::Error| anyhow::anyhow!("Failed to serialize dag_cost_json: {}", e))?      
            );    
            let extract_duration = extract_start.elapsed();    
              
            // 直接传递结构化数据  
            let synthesis_duration = perform_synthesis_task(  
                &mut extraction_result,   
                config,   
                serialized_egraph  // 传递结构化数据而非字符串  
            )?;  
  
            (extraction_result, extract_duration, synthesis_duration)    
        }  
        "fastest-greedy-delay" => {      
            // 同上修改  
            let extractor: Box<dyn Extractor> = Box::new(FastestDelayGreedyExtractor);    
              
            let extract_start = Instant::now();    
            let mut extraction_result = extract_result(      
                &extractor,      
                serialized_egraph,      
                root_eclasses,      
                &cost_function,      
            );      
              
            let (dag_cost, dag_cost_extraction_result) = extraction_result      
                .calculate_dag_cost_with_extraction_result(serialized_egraph, root_eclasses);      
            extraction_result.dag_cost_json = Some(      
                serde_json::to_string_pretty(&dag_cost_extraction_result)      
                    .map_err(|e| anyhow::anyhow!("Failed to serialize dag_cost_json: {}", e))?      
            );    
            let extract_duration = extract_start.elapsed();  
            // 打印 extract_duration
            let synthesis_duration = perform_synthesis_task(  
                &mut extraction_result,   
                config,   
                serialized_egraph  // 传递结构化数据  
            )?;  
  
            (extraction_result, extract_duration, synthesis_duration)    
        }  
        "fastest-greedy-slewdelay" => {      
            let sa_extractor = FastestSlewDelayParallelSA {
                // 模拟退火特定参数
                num_samples: config.parallel_ann_num, // CLI: --parallel-ann-num
                total_iters: config.ann_iterations,   // CLI: --ann-iterations
                cooling_rate: 0.5, // CLI: --temperature-ratio 
                initial_temp: 10.0,  // 初始温度通常固定
                random_prob: 0.80, 
                delay_weight: config.delay_weight,
                // w1_critical_fanout: 1.0,
                // w2_all_fanout: 1.0,  
            };
            // 装箱
            let extractor: Box<dyn Extractor> = Box::new(sa_extractor);
              
            let extract_start = Instant::now();    
            let mut extraction_result = extract_result(      
                &extractor,      
                serialized_egraph,      
                root_eclasses,      
                &cost_function,      
            );      
              
            let (dag_cost, dag_cost_extraction_result) = extraction_result      
                .calculate_dag_cost_with_extraction_result(serialized_egraph, root_eclasses);      
            extraction_result.dag_cost_json = Some(      
                serde_json::to_string_pretty(&dag_cost_extraction_result)      
                    .map_err(|e| anyhow::anyhow!("Failed to serialize dag_cost_json: {}", e))?      
            );    
            let extract_duration = extract_start.elapsed();  
            // 打印 extract_duration
            let synthesis_duration = perform_synthesis_task(  
                &mut extraction_result,   
                config,   
                serialized_egraph  // 传递结构化数据  
            )?;  
  
            (extraction_result, extract_duration, synthesis_duration)    
        }  
        _ => {    
            return Err(anyhow::anyhow!("不支持的提取模式: {}", config.extract_mode));    
        }    
    };    

    Ok((result, extract_time, synthesis_time))  
}

fn perform_synthesis_task(  
    extraction_result: &mut ExtractionResult,   
    config: &IterativeRewriteConfig,                         
    serialized_egraph: &egraph_serialize::EGraph,  // 接收结构化数据  
) -> Result<Duration> {  
    let build_eqn_start = Instant::now();  
    let mut example_eqn_path = config.work_dir.join("circuit0_opt.eqn");  
    // 子图改写需要参考原始子图的eqn
    if config.use_subgraph{
        example_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
    }

    let prefix_path = example_eqn_path  
        .to_str()  
        .ok_or_else(|| anyhow::anyhow!("Invalid path for circuit0_opt.eqn"))?;  

    // 如果extraction_result超过一定大小，则is_large设为true
    let pipeline_out = build_eqns_pipeline_light(  
        vec![extraction_result.clone()],  
        serialized_egraph,  // 传递结构化数据  
        prefix_path,  
        true,  
        false,  
    ).map_err(|e| anyhow::anyhow!(e))?;  
    let (_, eqn_content) = pipeline_out  
            .first()  
            .ok_or_else(|| anyhow::anyhow!("Pipeline output is empty"))?;  

    let build_eqn_duration = build_eqn_start.elapsed();
    println!("  >> [统计] 构建 EQN 耗时: {}", format!("{:?}", build_eqn_duration).yellow());
    let synthesis_start = Instant::now();  
    let example_eqn_path = config.work_dir.join("rewrite_result.eqn");  
    let _ = std::fs::write(&example_eqn_path, eqn_content);  
    // 根据 rewrite_mode 调用不同的 ABC 外部函数
    let call_abc_func = if config.rewrite_mode == "node_sum_cost" {
        call_abc_external_area
    } else {
        call_abc_external_delay
    };
    if let Ok((abc_metric, v_file)) = call_abc_func(&eqn_content, config.work_dir.clone()) {  
        let v_path = config.work_dir.join("rewrite_result.v");  
        // 复制路径为v_file文件内容到 rewrite_result.v  
        std::fs::copy(&v_file, &v_path)?;
        extraction_result.abc_cost = Some(abc_metric as f64);  
        extraction_result.best_eqn = Some(eqn_content.clone());  
    }  
  
    Ok(synthesis_start.elapsed())  
}

pub fn read_eqn_to_egraph(eqn_path: &PathBuf) -> Result<(egg::EGraph<Prop, ()>, Vec<usize>)> {  
    preprocess_file_concat(&eqn_path.to_string_lossy())?;  
    preprocess_file_order(&eqn_path.to_string_lossy())?;  
    let (root_id, _input_vec_id, _input_vec_symbol) = process_file(&eqn_path.to_string_lossy());  
    let json_file = eqn_path.with_extension("eqn.json");  
    let modified_json_file = process_json_prop(&json_file);  
    let converted_json_data = std::fs::read_to_string(&modified_json_file)?;  
    let mut egraph: egg::EGraph<Prop, ()> = serde_json::from_str(&converted_json_data)?;  
    egraph.rebuild();  
    let root_ids = vec![root_id.into()];  
    Ok((egraph, root_ids))  
}

/// 从提取结果重建 E-graph, 以便下一轮改写
fn rebuild_egraph(  
    extraction_result: &ExtractionResult,  
    serialized_egraph: &egraph_serialize::EGraph,  
    root_eclasses: &[ClassId],  
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, Duration)> {  
    let start = Instant::now();  
      
    let (extracted_egraph, extracted_roots) = rebuild_egraph_from_extraction(  
        extraction_result,  
        serialized_egraph,  
        root_eclasses,  
    )?;  
      
    let duration = start.elapsed();  
    println!("  >> [统计] 图重建耗时: {}", format!("{:?}", duration).yellow());  
      
    info!(  
        "重建 e-graph 完成，节点数: {}, 等价类数: {}",  
        extracted_egraph.total_size(),  
        extracted_egraph.number_of_classes()  
    );  
      
    Ok((extracted_egraph, extracted_roots, duration))  
}

fn rebuild_egraph_from_extraction(  
    extraction_result: &extraction_gym::extract::ExtractionResult,  
    serialized_egraph: &egraph_serialize::EGraph,  
    root_eclasses: &[egraph_serialize::ClassId],  
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>)> {  
    use std::collections::HashMap;  
    use egraph_serialize::{ClassId, NodeId};  
    let mut new_egraph: egg::EGraph<Prop, ()> = egg::EGraph::default().with_explanations_enabled();  
    let mut class_id_map: HashMap<ClassId, Id> = HashMap::new();  
    fn process_node(  
        node_id: &NodeId,  
        serialized_egraph: &egraph_serialize::EGraph,  
        extraction_result: &extraction_gym::extract::ExtractionResult,  
        new_egraph: &mut egg::EGraph<Prop, ()>,  
        class_id_map: &mut HashMap<ClassId, Id>,  
    ) -> Result<Id> {  
        let node = &serialized_egraph[node_id];  
        let class_id = &node.eclass;  
        if let Some(&existing_id) = class_id_map.get(class_id) {  
            return Ok(existing_id);  
        }  
        let mut child_ids = Vec::new();  
        for child_node_id in &node.children {  
            let child_class_id = &serialized_egraph[child_node_id].eclass;  
            let chosen_child_node_id = extraction_result.choices.get(child_class_id)  
                .ok_or_else(|| anyhow::anyhow!("Missing choice for class {:?}", child_class_id))?;  
            let child_id = process_node(  
                chosen_child_node_id,  
                serialized_egraph,  
                extraction_result,  
                new_egraph,  
                class_id_map,  
            )?;  
            child_ids.push(child_id);  
        }  
        let prop_node = parse_node_to_prop(&node.op, &child_ids)?;  
        let new_id = new_egraph.add(prop_node);  
        class_id_map.insert(class_id.clone(), new_id);  
        Ok(new_id)  
    }  
    let mut new_roots = Vec::new();  
    for root_class_id in root_eclasses {  
        let chosen_root_node_id = extraction_result.choices.get(root_class_id)  
            .ok_or_else(|| anyhow::anyhow!("Missing choice for root class {:?}", root_class_id))?;  
        let root_id = process_node(  
            chosen_root_node_id,  
            serialized_egraph,  
            extraction_result,  
            &mut new_egraph,  
            &mut class_id_map,  
        )?;  
        new_roots.push(root_id);  
    }  
    new_egraph.rebuild();  
    Ok((new_egraph, new_roots))  
}  
  
pub fn parse_node_to_prop(op: &str, children: &[Id]) -> Result<Prop> {  
    use e_rewriter::utils::language::Prop;  
    match op {  
        "true" => Ok(Prop::Bool(true)),  
        "false" => Ok(Prop::Bool(false)),  
        "*" if children.len() == 2 => Ok(Prop::And([children[0], children[1]])),  
        "!" if children.len() == 1 => Ok(Prop::Not(children[0])),  
        "+" if children.len() == 2 => Ok(Prop::Or([children[0], children[1]])),  
        "->" if children.len() == 2 => Ok(Prop::Implies([children[0], children[1]])),  
        "let" if children.len() == 2 => Ok(Prop::Let([children[0], children[1]])),  
        "&" if children.len() == 2 => Ok(Prop::Concat([children[0], children[1]])),  
        "root" if children.len() == 2 => Ok(Prop::Rooting([children[0], children[1]])),  
        _ if children.is_empty() => {  
            Ok(Prop::Symbol(op.into()))  
        }  
        _ => Err(anyhow::anyhow!("Unknown operator: {} with {} children", op, children.len())),  
    }  
}


pub fn calculate_egraph_depth(egraph: &egg::EGraph<Prop, ()>, roots: &[Id]) -> usize 
{
    let mut depths = HashMap::new();
    let mut max_overall_depth = 0;

    // 内部递归函数
    fn compute_depth(
        egraph: &egg::EGraph<Prop, ()>,
        id: Id,
        depths: &mut HashMap<Id, usize>,
    ) -> usize 
    {
        // 1. 获取规范化的 ID (Canonical Id)
        let id = egraph.find(id);

        // 2. 记忆化检查 (Memoization)
        if let Some(&depth) = depths.get(&id) {
            return depth;
        }

        let class = &egraph[id];
        // 【关键点 1】初始化为 0，因为我们要找最大值
        let mut max_eclass_depth = 0;

        // 3. 遍历该 E-class 中的所有等价节点
        for node in &class.nodes {
            // 计算当前节点的深度
            let node_depth = if node.children().is_empty() {
                // 叶子节点深度为 叶子节点成本
                match node {
                    Prop::And(_) => 4,
                    Prop::Or(_) => 3,
                    Prop::Not(_) => 2,
                    Prop::Implies(_) => 1,
                    Prop::Let(_) => 1,
                    Prop::Concat(_) => 1,
                    Prop::Rooting(_) => 1,
                    Prop::Bool(_) => 1,
                    Prop::Symbol(_) => 1,
                }
            } else {
                let mut max_child_depth = 0;
                // 遍历子节点，找出子节点中最深的那个
                for &child_id in node.children() {
                    let child_depth = compute_depth(egraph, child_id, depths);
                    max_child_depth = max_child_depth.max(child_depth);
                }
                // max_child_depth + cost of current node
                max_child_depth +  // 当前层 + 成本 node.cost as usize
                    match node {
                        Prop::And(_) => 4,
                        Prop::Or(_) => 3,
                        Prop::Not(_) => 2,
                        Prop::Implies(_) => 1,
                        Prop::Let(_) => 1,
                        Prop::Concat(_) => 1,
                        Prop::Rooting(_) => 1,
                        Prop::Bool(_) => 1,
                        Prop::Symbol(_) => 1,
                    }
            };

            // 【关键点 2】在同一个等价类中，取所有写法中 **最深** 的那个
            max_eclass_depth = max_eclass_depth.max(node_depth);
        }

        // 4. 存入缓存并返回
        depths.insert(id, max_eclass_depth);
        max_eclass_depth
    }

    // 遍历所有根节点，取最大值
    for &root in roots {
        let depth = compute_depth(egraph, root, &mut depths);
        max_overall_depth = max_overall_depth.max(depth);
    }

    max_overall_depth
}


pub fn calculate_egraph_unit_depth(egraph: &egg::EGraph<Prop, ()>, roots: &[Id]) -> usize 
{
    let mut depths = HashMap::new();
    let mut max_overall_depth = 0;

    // 内部递归函数
    fn compute_depth(
        egraph: &egg::EGraph<Prop, ()>,
        id: Id,
        depths: &mut HashMap<Id, usize>,
    ) -> usize 
    {
        // 1. 获取规范化的 ID (Canonical Id)
        let id = egraph.find(id);

        // 2. 记忆化检查 (Memoization)
        if let Some(&depth) = depths.get(&id) {
            return depth;
        }

        let class = &egraph[id];
        // 【关键点 1】初始化为 0，因为我们要找最大值
        let mut max_eclass_depth = 0;

        // 3. 遍历该 E-class 中的所有等价节点
        for node in &class.nodes {
            // 计算当前节点的深度
            let node_depth = if node.children().is_empty() {
                1 // 叶子节点深度为 1
            } else {
                let mut max_child_depth = 0;
                // 遍历子节点，找出子节点中最深的那个
                for &child_id in node.children() {
                    let child_depth = compute_depth(egraph, child_id, depths);
                    max_child_depth = max_child_depth.max(child_depth);
                }
                max_child_depth + 1 // 当前层 + 1
            };

            // 【关键点 2】在同一个等价类中，取所有写法中 **最深** 的那个
            max_eclass_depth = max_eclass_depth.max(node_depth);
        }

        // 4. 存入缓存并返回
        depths.insert(id, max_eclass_depth);
        max_eclass_depth
    }

    // 遍历所有根节点，取最大值
    for &root in roots {
        let depth = compute_depth(egraph, root, &mut depths);
        max_overall_depth = max_overall_depth.max(depth);
    }

    max_overall_depth
}