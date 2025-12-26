// src/iterative_rewrite.rs
use egg::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant}; 
use log::{info, warn};
use serde::{Serialize};  
use anyhow::{Context};
use anyhow::Result;
use colored::*;
use indexmap::IndexMap; 
use std::collections::HashMap;  
use rayon::prelude::*;
// 从 e-rewriter 导入
use e_rewriter::utils::language::make_rules;
use e_rewriter::utils::language::Prop;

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
use extraction_gym::extract::fastest_slewdelay_greedy::FastestInteractionSA;
use extraction_gym::extract::fastest_slewdelay_greedy::SAParams;  
use extraction_gym::extract::fastest_delay_greedy::FastestDelayGreedyExtractor;  
use extraction_gym::extract::cost_conversion::call_abc_external_area;
use extraction_gym::extract::cost_conversion::call_abc_external_delay;
use extraction_gym::extract::cost_conversion::call_abc_external_with_mode_with_command;
use extraction_gym::extract::circuit_conversion::build_eqns_pipeline_light;  

// 从 egraph_serialize 导入
use egraph_serialize::*;

// 使用 crate:: 开头，指代项目根目录
use crate::utils::utils::{
    read_eqn_to_egraph,
    read_eqn_to_egraph_with_po_mapping,
    read_eqn_to_egraph_with_anchor_mapping,
    rebuild_egraph,
    calculate_egraph_depth,
    calculate_egraph_unit_depth,
    find_po_by_mapping,
    find_leaf_by_name,
    calculate_path_unit_depth,
    calculate_path_depth,   
    SaturatedResult,
    ExtractionTiming,
    RewriteStats,
    RewriteProfileRecord,
    TopologyDistanceMethod,
    IterativeRewriteConfig

};

// -----------------------------------------------------------------
// -                          主迭代重写函数                         -
// -----------------------------------------------------------------
pub fn work_base_init(config: &IterativeRewriteConfig) -> Result<()> {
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
    Ok(())
}

pub fn run_iterative_rewrite(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录  ----------------------------
    work_base_init(&config)?;
    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path)
        .context("复制初始 EQN 文件失败")?;
    let (mut current_egraph, current_root_ids) = read_eqn_to_egraph(&circuit0_opt_path)    
        .context("读取 EQN 文件失败")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. 加载重写规则 ----------------------------
    let rules = make_rules();    
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. 初始化最佳成本 ----------------------------
    let mut best_cost = f64::MAX;    
    let mut critic_cost_depth_in_best_cost = 0.0;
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
            if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                let split_start = Instant::now();  
                println!("{}", "进行关键路径子图拆分...".cyan());   
                let abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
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
                let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                let convert_elapsed = convert_start.elapsed();  
                println!("  >> [统计] 转换子图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                
                // ------------------------- 读取子图 -------------------------  
                let read_start = Instant::now();  
                let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                let (subgraph_egraph, subgraph_root_ids, subgraph_po_mapping) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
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
                let abc_command = format!("read -m {}/best.v; write_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                let convert_elapsed = convert_start.elapsed();  
                println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                
                // ------------------------- 读取全图 -------------------------  
                let read_start = Instant::now();  
                let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                let (egraph, root_ids, po_mapping) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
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
        // debug, 打印current_egraph深度信息
        // let extracted_cost_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots, &config);
        // println!("  >> [信息] 提取后表达式成本深度: {}", extracted_cost_depth.to_string().purple());

        // ---------------------------- 4.3 提取合并阶段 ----------------------------  
        if config.use_subgraph {  
            if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                let io_start = Instant::now();  
                println!("{}", "进行关键路径子图合并...".cyan());   
                // ------------------------- 调用abc将改写后的.v网表和非关键路径子图合并为完整网表，并覆盖rewrite_result.v
                let abc_command;
                if config.merge_opt_efforts == 2 {
                    // TODO
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer -S 20; unbuffer -i; buffer -S 20 -b; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 1 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 0 {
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

        // -----------------------------收集深度信息并更新成本模型
        let (mut aig_dept, mut expr_cost_depth, mut critic_path_cost_depth, mut critic_path_info) = (0, 0.0, 100.0, String::new());
        // {
        //     let cost_agent_start = Instant::now();  
        //     println!("{}", "计算深度信息...".cyan());   
        //     let anchor_dir = config.work_dir.join("anchor/");
        //     let csv_path = anchor_dir.join("path_samples.csv");
        //     let pure_sop_eqn_path = config.work_dir.join("anchor/pure_sop_network.eqn");  
        //     let abc_command: String = format!("read -m {}/rewrite_result.v; topo; sample_critical_paths_with_anchors -N 30 -A 10 {}; strash; ps;", config.work_dir.display(), anchor_dir.display());  
        //     let (pure_sop_egraph, pure_sop_root_ids, anchor_mapping);
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_aig_depth")) { 
        //         Ok((_, depth_mesg)) => {  
        //             aig_dept = depth_mesg.trim().parse::<i32>().unwrap_or(0);
        //             (pure_sop_egraph, pure_sop_root_ids, anchor_mapping) = read_eqn_to_egraph_with_anchor_mapping(&pure_sop_eqn_path).context("读取 pure_sop_eqn.eqn 文件失败")?;
        //             let pure_sop_roots: Vec<Id> = pure_sop_root_ids.iter().map(|&id| Id::from(id)).collect();
        //             expr_cost_depth = calculate_egraph_depth(&pure_sop_egraph, &pure_sop_roots, &config);

        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC 获取AIG深度失败: {}", e));  
        //         }  
        //     }  

        //     let abc_command = format!("read -m {}/rewrite_result.v; topo; stime -p;", config.work_dir.display());        
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_critic_sp_ep")) {       
        //         Ok((_, sp_ep_str)) => {        
        //             // 解析关键路径起点和终点，例如: "pi001,po005"      
        //             let parts: Vec<&str> = sp_ep_str.trim().split(',').collect();      
        //             let start_name = parts[0].trim();      
        //             let end_name = parts[1].trim();      
        //             critic_path_info = format!("  >> [信息] 关键路径: {} -> {}", start_name, end_name);
        //             // 使用映射查找PO节点    
        //             let end_root = find_po_by_mapping(&anchor_mapping, end_name);    
        //             let start_leaf = find_leaf_by_name(&pure_sop_egraph, start_name);    
        //             match (start_leaf, end_root) {      
        //                 (Some(start_id), Some(end_id)) => {      
        //                     critic_path_cost_depth = calculate_path_depth(&pure_sop_egraph, start_id, end_id, &config);
        //                 }      
        //                 (None, Some(_)) => {      
        //                     println!("  >> [警告] 未找到关键路径起点: {}", start_name);      
        //                 }      
        //                 (Some(_), None) => {      
        //                     println!("  >> [警告] 未找到关键路径终点: {}", end_name);      
        //                 }      
        //                 (None, None) => {      
        //                     println!("  >> [警告] 未找到关键路径起点和终点: {} -> {}", start_name, end_name);      
        //                 }      
        //             }    
        //         }      
        //         Err(e) => {        
        //             return Err(anyhow::anyhow!("ABC 获取关键路径失败: {}", e));        
        //         }        
        //     }

        //     // 集中打印深度信息
        //     println!("  >> [信息] AIG 深度: {}", aig_dept.to_string().purple());
        //     println!("  >> [信息] 表达式成本深度: {}", expr_cost_depth.to_string().purple());
        //     println!("  >> [信息] 关键路径成本深度: {}", critic_path_cost_depth.to_string().purple());
        //     println!("{}", critic_path_info);

        //     // config.cost_agent.clear();
        //     // config.cost_agent.update_data_from_csv(csv_path.to_str().unwrap(), &pure_sop_egraph, &anchor_mapping)?;
        //     // config.cost_agent.update_cost_model_v2();
        //     // config.cost_agent.print_history_data();
        //     stats.cost_model_time += cost_agent_start.elapsed(); 
        //     println!("  >> [统计] 更新成本模型时间: {}", format!("{:?}", cost_agent_start.elapsed()).yellow());
        // }

        // // -----------------------------debug cec检验
        // {
        //     println!("{}", "进行cec等价性检验...".cyan());   
        //     let abc_command = format!("read -m {}/rewrite_result.v; write_eqn {}/temp4cec.eqn; cec {}/temp4cec.eqn {}/ori.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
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


        // ---------------------------- 4.4 更新时间记录器 ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // 更新profile记录
        profile_records[outer_iter].update_from_report(&rewrite_report); // 更新当前轮次的
        profile_records[outer_iter].eqn_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots, &config);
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
                    "✓ 首次提取，成本: {:.2}, 延迟-深度比: {:.2}",      
                    current_cost,
                    current_cost / critic_path_cost_depth as f64
                );
            } else {        
                improv_msg = format!(
                    "✓ 改进: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                    (best_cost - current_cost) / best_cost * 100.0,    
                    best_cost,    
                    critic_cost_depth_in_best_cost as f64 / best_cost,
                    current_cost,
                    critic_path_cost_depth as f64 / current_cost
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
            critic_cost_depth_in_best_cost = critic_path_cost_depth;
            // 这里仅仅当全图改写的时候复用current_egraph和current_roots，子图改写会在下一轮重新读取拆分的子图
            current_egraph = extracted_egraph;  
            current_roots = extracted_roots;  
            
            println!("使用提取后的 e-graph: {} 个节点, {} 个等价类",    
                current_egraph.total_size().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            let degen_msg = format!(
                "✗ 退化: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                (current_cost - best_cost) / best_cost * 100.0,    
                best_cost,    
                critic_cost_depth_in_best_cost as f64 / best_cost,
                current_cost,
                critic_path_cost_depth as f64 / current_cost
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
    println!("{:<20} | {}", "成本模型 (Cost Model)", format!("{:?}", stats.cost_model_time).cyan()); 
    println!("{:<20} | {}", "逻辑重写 (Rewrite)", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "序列化 (Serialize)", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "提取求解 (Extract)", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "综合 (Synthesis)", format!("{:?}", stats.synthesis_time).cyan()); 
    println!("{:<20} | {}", "图重建 (Rebuild)", format!("{:?}", stats.rebuild_time).cyan());    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 将stats保存为csv文件，使用时间戳命名 ----------------------------    
    // save_profile_records(&profile_records, &config.work_dir).context("保存 Profile 记录失败")?;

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
        .with_initial_match_limit(1000)
        .with_ban_length(5));      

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

pub fn extract_best_circuit(  
    egraph: &egg::EGraph<Prop, ()>,  
    roots: &[Id],  
    config: &IterativeRewriteConfig,  
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, f64, ExtractionTiming)> {  
    info!("开始提取阶段，使用算法: {}", config.extract_mode);  
      
    // 1. 序列化 E-graph  
    let (serialized_egraph, root_eclasses, serialize_time) =  
        serialize_egraph_with_costs_fast_json(egraph, roots, config)?;  

    // 2. 执行提取  
    let (extraction_result, extract_time, synthesis_time) =    
        perform_extraction(config, &serialized_egraph, &root_eclasses)?;
      
    // 3. 提取成本  
    let cost = extraction_result.abc_cost.unwrap_or_else(|| {  
        warn!("{}", "提取结果缺少 ABC 成本，使用节点数量作为替代".yellow());  
        extraction_result.choices.len() as f64  
    });
    println!("{}", format!("  >> [信息] 真实成本: {:.2}", cost).blue().bold()); 
    println!("  >> [统计] 提取耗时: {}", format!("{:?}", extract_time).yellow());
    println!("  >> [统计] 综合耗时: {}", format!("{:?}", synthesis_time).yellow());

    // 4. 重建 E-graph  
    let (extracted_egraph, extracted_roots, rebuild_time) = rebuild_egraph(&extraction_result, &serialized_egraph, &root_eclasses)?;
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
    config: &IterativeRewriteConfig,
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
                let cost_val = config.cost_agent.get_cost_by_name(&op_str);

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
            // 1. 配置 SA 参数 (可以使用默认值，或者从 config 中读取)
            let sa_params = SAParams {
                ..Default::default()
            };
            // 2. 初始化提取器
            let sa_extractor = FastestInteractionSA::new(
                sa_params,
                &config.cost_agent.op_cost_map,
                &config.cost_agent.op_interaction_map
            );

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
    // println!("  >> [统计] 构建 EQN 耗时: {}", format!("{:?}", build_eqn_duration).yellow());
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

