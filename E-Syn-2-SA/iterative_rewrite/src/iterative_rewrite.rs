// src/iterative_rewrite.rs
use egg::*;
use regex::Regex;
use std::fs::OpenOptions;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::exit;
use std::sync::Arc;
use std::time::{Duration, Instant}; 
use log::{info, warn};
use anyhow::{Context};
use anyhow::Result;
use colored::*;
use std::collections::HashMap;  
use rayon::prelude::*;
use rustc_hash::FxHashMap;

// 从 e-rewriter 导入
use e_rewriter::utils::language::make_rules;
use e_rewriter::utils::language::Prop;

use e_rewriter::utils::runner_modified::Runner as ModifiedRunner;
use e_rewriter::utils::runner_modified::Report as Report;
use e_rewriter::utils::runner_modified::BackoffScheduler as BackoffScheduler;

// 从 extraction-gym 导入
use extraction_gym::extract::faster_bottom_up::{
    FasterBottomUpExtractorRandomIncremental, FasterBottomUpFastSimulatedAnnealingExtractorParallel, SasimiConfig
};
use extraction_gym::extract::ExtractionResult;
use extraction_gym::extract::Extractor;
use extraction_gym::extract::faster_greedy_dag::FasterGreedyDagExtractor;  
use extraction_gym::extract::fastest_slewdelay_greedy::FastestInteractionSA;
use extraction_gym::extract::fastest_slewdelay_greedy::SAParams;  
use extraction_gym::extract::fastest_delay_greedy::FastestDelayGreedyExtractor;  
use extraction_gym::extract::fastest_delay_greedy_constrain::PrefixConstrainedFastestDelayGreedyExtractor;  
use extraction_gym::extract::fastest_delay_greedy_constrain::OrderedApx;  
use extraction_gym::extract::cost_conversion::call_abc_external_area;
use extraction_gym::extract::cost_conversion::call_abc_external_delay;
use extraction_gym::extract::cost_conversion::call_abc_external_aigADP;
use extraction_gym::extract::cost_conversion::call_abc_external_aigArea;
use extraction_gym::extract::cost_conversion::call_abc_external_aigDepth;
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
    IterativeRewriteConfig,
    work_base_init,
    parser_mode_str,
    saturated_egraph_to_eqn_with_cycles,
    saturated_egraph_to_eqn_with_cycles_with_allpo,
    apply_semantic_eqclass,
    apply_apx_semantic_eqclass,
    apply_apx_semantic_eqclassV2,
    read_approx_eqclass,
    solve_and_save_pattern,
    OriginalChoice,
    collect_original_structure,
    collect_golden_choices
};

// -----------------------------------------------------------------
// -                          主迭代重写函数                         -
// -----------------------------------------------------------------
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
    let mut is_last_update = true;

    // ---------------------------- 3.1 重写上下文初始化 ----------------------------
    let mut extracted_egraph= egg::EGraph::default();
    let mut extracted_roots = Vec::<Id>::new();
    let mut current_cost = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut rewrite_dur = Duration::ZERO;
    let mut rewrite_report = Report::default();

    // ---------------------------- 4. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        profile_records.push(RewriteProfileRecord::default()); // 为每轮迭代初始化一个记录

        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        if is_last_update == true {
            // ---------------------------- 4.0 判断是否进行子图改写 ----------------------------
            if config.use_subgraph {  
                // ------------------------- 拆分子图 -------------------------  
                if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                    let split_start = Instant::now();  
                    println!("{}", "进行关键路径子图拆分...".cyan());   
                    let abc_command;
                    if config.subgraph_is_use_departure {
                        abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                    } else {
                        abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                    }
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
                    let (subgraph_egraph, subgraph_root_ids, _) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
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
                    let (egraph, root_ids, _) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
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
            (saturated, rewrite_dur, rewrite_report) =  saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
            stats.rewrite_time += rewrite_dur; // 累加重写时间
            println!("  >> [信息] 饱和完成:\n     饱和前: {} 个节点, {} 个等价类\n     饱和后: {} 个节点, {} 个等价类，多样性：{:.2}%",      
                current_egraph.total_number_of_nodes().to_string().purple(),      
                current_egraph.number_of_classes().to_string().purple(),    
                saturated.egraph.total_number_of_nodes().to_string().purple(),      
                saturated.egraph.number_of_classes().to_string().purple(),
                saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
            );    
        }


        // ---------------------------- 4.2 提取阶段 ----------------------------
        println!("{}", "开始提取阶段...".cyan());    
        (extracted_egraph, extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &mut config,    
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
        profile_records[outer_iter].ori_egraph_nodes = current_egraph.total_number_of_nodes();
        profile_records[outer_iter].ori_egraph_classes = current_egraph.number_of_classes();
        profile_records[outer_iter].ext_egraph_nodes = extracted_egraph.total_number_of_nodes();
        profile_records[outer_iter].ext_egraph_classes = extracted_egraph.number_of_classes();
        profile_records[outer_iter].extraction_time_ms = extract_timing.extract.as_millis();
        profile_records[outer_iter].synthesis_time_ms = extract_timing.synthesis.as_millis();
        profile_records[outer_iter].rebuild_time_ms = extract_timing.rebuild.as_millis();
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.5 检查是否改进 ----------------------------    
        if current_cost < best_cost { 
            is_last_update = true;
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
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            is_last_update = false;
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

pub fn run_iterative_rewrite_new(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录  ----------------------------
    work_base_init(&config)?;
    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("复制初始 EQN 文件失败")?;
    let (mut current_egraph, current_root_ids) = read_eqn_to_egraph(&circuit0_opt_path).context("读取 EQN 文件失败")?;    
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
    let mut last_update = 0;
    let subgraph_mode_shift_iter = (config.outer_iterations as f64 * config.subgraph_mode_shift_ratio) as usize;

    // ---------------------------- 3.1 重写上下文初始化 ----------------------------
    let mut extracted_egraph= egg::EGraph::default();
    let mut extracted_roots = Vec::<Id>::new();
    let mut current_cost = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut rewrite_dur = Duration::ZERO;
    let mut rewrite_report = Report::default();
    
    // ---------------------------- 4. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        if last_update >= 1000 {
            println!("{}", "\n========== 连续多轮未改进，提前终止迭代 ==========".red().bold());
            break;
        }

        profile_records.push(RewriteProfileRecord::default()); // 为每轮迭代初始化一个记录

        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        // debug for test
        if outer_iter >= subgraph_mode_shift_iter {
            config.subgraph_mode = 1; // 后半轮使用局部子图拆分
            config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
            // config.node_limit_ratio = 10;
            // config.saturate_times = 40;
        }

        if last_update == 0 || outer_iter >= subgraph_mode_shift_iter {
            // ---------------------------- 4.0 判断是否进行子图改写 ----------------------------
            if config.use_subgraph {  
                // ------------------------- 拆分子图 -------------------------  
                if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "进行全局子图拆分...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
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
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "进行局部子图拆分...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [时序瓶颈] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("不支持的子图拆分模式: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- 转换子图 -------------------------  
                    let convert_start = Instant::now();  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; \
                                                        write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换子图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  


                    // -----------------------------debug cec检验
                    // {
                    //     println!("{}", "进行cec等价性检验...".cyan());   
                    //     let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; write_eqn {}/subgraphs/subgraph_0_tempcec.eqn; cec {}/subgraphs/subgraph_0.eqn {}/subgraphs/subgraph_0_tempcec.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                    //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
                    //         Ok((_, cec_result)) => {  
                    //             if cec_result == "Yes" {
                    //                 println!("{}", "  >> [信息] ABC 等价检验通过".green());
                    //             } else {
                    //                 println!("{}", "  >> [信息] ABC 等价检验失败".red());
                    //                 assert!(false);
                    //             }
                    //         }  
                    //         Err(e) => {  
                    //             return Err(anyhow::anyhow!("ABC 等价检验失败: {}", e));  
                    //         }  
                    //     }  
                    // }

                    // ------------------------- 读取子图 -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, _) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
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
                    // let abc_command = format!("read -m {}/best.v; write_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    let abc_command = format!("read -m {}/best.v; st; fraig_store; \
                                                       compress2rs; st; fraig_store; \
                                                       if -K 6 -g -C 8; st; fraig_store; \
                                                       fraig_restore; \
                                                       write_choice_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- 读取全图 -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, _) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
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
            (saturated, rewrite_dur, rewrite_report) =  saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
            stats.rewrite_time += rewrite_dur; // 累加重写时间
            println!("  >> [信息] 饱和完成:\n     饱和前: {} 个节点, {} 个等价类\n     饱和后: {} 个节点, {} 个等价类，多样性：{:.2}%",      
                current_egraph.total_number_of_nodes().to_string().purple(),      
                current_egraph.number_of_classes().to_string().purple(),    
                saturated.egraph.total_number_of_nodes().to_string().purple(),      
                saturated.egraph.number_of_classes().to_string().purple(),
                saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
            );    
        }


        // ---------------------------- 4.2 提取阶段 ----------------------------
        println!("{}", "开始提取阶段...".cyan());    
        (extracted_egraph, extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &mut config,    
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
                let mut abc_command;
                if config.merge_opt_efforts == 2 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 1 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 0 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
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
        //                 assert!(false);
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
        profile_records[outer_iter].ori_egraph_nodes = current_egraph.total_number_of_nodes();
        profile_records[outer_iter].ori_egraph_classes = current_egraph.number_of_classes();
        profile_records[outer_iter].ext_egraph_nodes = extracted_egraph.total_number_of_nodes();
        profile_records[outer_iter].ext_egraph_classes = extracted_egraph.number_of_classes();
        profile_records[outer_iter].extraction_time_ms = extract_timing.extract.as_millis();
        profile_records[outer_iter].synthesis_time_ms = extract_timing.synthesis.as_millis();
        profile_records[outer_iter].rebuild_time_ms = extract_timing.rebuild.as_millis();
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.5 检查是否改进 ----------------------------    
        if current_cost < best_cost || (outer_iter >= subgraph_mode_shift_iter && ((current_cost - best_cost) / best_cost < 0.01)) { 
            last_update = 0;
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
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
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

pub fn run_iterative_rewrite_modestr(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录并解析modestr  ----------------------------
    work_base_init(&config)?;
    let mode_schedule = parser_mode_str(&config)?; 
    config.outer_iterations = mode_schedule.len();
    println!("总迭代轮数: {}", config.outer_iterations.to_string().yellow());

    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("复制初始 EQN 文件失败")?;
    let (mut current_egraph, current_root_ids) = read_eqn_to_egraph(&circuit0_opt_path).context("读取 EQN 文件失败")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. 加载重写规则 ----------------------------
    let rules = make_rules();    
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. 初始化最佳成本 ----------------------------
    let mut best_cost = f64::MAX;    
    let mut critic_cost_depth_in_best_cost = 0.0;
    let mut last_update = 0;

    // ---------------------------- 3.1 重写上下文初始化 ----------------------------
    let mut extracted_egraph:anyhow::Result<egg::EGraph<_, _>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut extracted_roots:anyhow::Result<Vec<Id>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut current_cost = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut rewrite_dur = Duration::ZERO;
    let mut rewrite_report = Report::default();
    let mut is_update_best = false;
    // ---------------------------- 4. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        if last_update >= 30000 && (2 < config.current_mode && config.current_mode <= 4) {
            println!("{}", "\n========== 连续多轮未改进，提前终止迭代 ==========".red().bold());
            break;
        }
        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        config.current_mode = mode_schedule[outer_iter];
        let mode_change = outer_iter == 0 || config.current_mode != mode_schedule[outer_iter - 1];
        match config.current_mode {
            0 => {
                config.use_subgraph = false;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
            }
            1 => { 
                config.use_subgraph = true;
                config.subgraph_mode = 0;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
            }
            2 =>  { 
                config.use_subgraph = true;
                config.subgraph_mode = 1;
                config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
            }
            3 => {
                config.use_subgraph = false;
            }
            4 => {
                config.use_subgraph = false;
            }
            5 => {
                config.use_subgraph = false;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
                is_update_best = true;
                config.current_mode = 0; // 切换回模式0
            }
            6 => { 
                config.use_subgraph = true;
                config.subgraph_mode = 0;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
                is_update_best = true;
                config.current_mode = 1; // 切换回模式1
            }
            7 =>  { 
                config.use_subgraph = true;
                config.subgraph_mode = 1;
                config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
                is_update_best = true;
                config.current_mode = 2; // 切换回模式2
            }
            _ => println!("{}", format!("当前模式: 不支持的模式编号 {}", config.current_mode).red()),
        }
        

        if last_update == 0 || mode_change {
            // ---------------------------- 4.0 A 进行Egraph优化 ----------------------------
            if 0 <= config.current_mode && config.current_mode <= 2 {
                // ---------------------------- 4.1 判断是否进行子图改写 ----------------------------
                if config.use_subgraph {  
                    // ------------------------- 拆分子图 -------------------------  
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "进行全局子图拆分...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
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
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "进行局部子图拆分...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [时序瓶颈] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("不支持的子图拆分模式: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- 转换子图 -------------------------  
                    let convert_start = Instant::now();
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; fraig_store; \
                    //                                     choice2; \
                    //                                     write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; fraig_store; \
                    //                                     compress2rs; fraig_store; \
                    //                                     if -K 6 -g -C 8; fraig_store; \
                    //                                     fraig_restore; \
                    //                                     write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换子图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  

                    // -----------------------------debug cec检验
                    // {
                    //     println!("{}", "进行cec等价性检验...".cyan());   
                    //     let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; write_eqn {}/subgraphs/subgraph_0_tempcec.eqn; cec {}/subgraphs/subgraph_0.eqn {}/subgraphs/subgraph_0_tempcec.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                    //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
                    //         Ok((_, cec_result)) => {  
                    //             if cec_result == "Yes" {
                    //                 println!("{}", "  >> [信息] ABC 等价检验通过".green());
                    //             } else {
                    //                 println!("{}", "  >> [信息] ABC 等价检验失败".red());
                    //                 assert!(false);
                    //             }
                    //         }  
                    //         Err(e) => {  
                    //             return Err(anyhow::anyhow!("ABC 等价检验失败: {}", e));  
                    //         }  
                    //     }  
                    // }

                    // ------------------------- 读取子图 -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, _) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
                        .context("读取子图 EQN 文件失败")?;  
                    current_egraph = subgraph_egraph;  
                    current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    
                    // 累计总IO时间  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [统计] 读取子图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "进行全局优化...".cyan());   
                    // ------------------------- 转换全图 -------------------------  
                    let convert_start = Instant::now();
                    let abc_command = format!("read -m {}/best.v; write_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/best.v; st; fraig_store; \
                    //                                     choice2; \
                    //                                     write_choice_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display()); 
                    // let abc_command = format!("read -m {}/best.v; st; fraig_store; \
                    //                                    compress2rs; fraig_store; \
                    //                                    if -K 6 -g -C 8; fraig_store; \
                    //                                    fraig_restore; \
                    //                                    write_choice_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- 读取全图 -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, _) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
                        .context("读取全图 EQN 文件失败")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    // 累计总IO时间  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [统计] 读取全图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
                }
                        
                // ---------------------------- 4.2 饱和阶段 ----------------------------
                println!("{}", "开始饱和阶段...".cyan());    
                if config.is_semantic_eq_check {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit_with_semantic_check(&current_egraph, &current_roots, &rules, &config)?;
                } else {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
                }
                stats.rewrite_time += rewrite_dur; // 累加重写时间
                println!("  >> [信息] 饱和完成:\n     饱和前: {} 个节点, {} 个等价类\n     饱和后: {} 个节点, {} 个等价类，多样性：{:.2}%",      
                    current_egraph.total_number_of_nodes().to_string().purple(),      
                    current_egraph.number_of_classes().to_string().purple(),    
                    saturated.egraph.total_number_of_nodes().to_string().purple(),      
                    saturated.egraph.number_of_classes().to_string().purple(),
                    saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
                );    
            }
            else if 2 < config.current_mode && config.current_mode <= 4 {
            // ---------------------------- 4.0 B 进行传统优化 ----------------------------
                println!("{}", "开始简单改写...".cyan());  
                let rewrite_start = Instant::now();  
                let mut abc_command= String::new();
                match config.current_mode {
                    3 => { // 3 if
                        abc_command = format!("read -m {}/best.v; st; \
                                            if -K 6 -g -C 8; st; \
                                            dch; map -f; \
                                            topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());  
                        // abc_command = format!("read -m {}/best.v; st; &get -n; \
                        //                     &if -K 6 -g -C 8; &st; \
                        //                     &dch; &nf; &put; \
                        //                     topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());  
                    }
                    4 => { // 4 resyn2
                        abc_command = format!("read -m {}/best.v; st; \
                                            resyn2; \
                                            dch; map -f; \
                                            topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());  
                        // abc_command = format!("read -m {}/best.v; st; \
                        //                     resyn2; &get -n; \
                        //                     &dch; &nf; &put; \
                        //                     topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());  
                    }
                    _ => {
                        assert!(false, "不支持的传统优化模式: {}", config.current_mode);
                    }
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC baseline改写失败: {}", e)); }  
                }
                let rewrite_elapsed = rewrite_start.elapsed();  
                stats.rewrite_time += rewrite_elapsed; // 记录 IO 时间
                println!("  >> [统计] 传统优化算法时间: {}", format!("{:?}", rewrite_elapsed).yellow());  
            }
        }

        // ---------------------------- 4.3 提取阶段 ----------------------------
        if 0 <= config.current_mode && config.current_mode <= 2  {
            println!("{}", "开始提取阶段...".cyan());    
            let temp_extracted_egraph;
            let temp_extracted_roots;
            (temp_extracted_egraph, temp_extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
                &saturated.egraph,    
                &saturated.roots,    
                &mut config,    
            )?;    
            extracted_egraph = Ok(temp_extracted_egraph);
            extracted_roots = Ok(temp_extracted_roots);
        }

        // ---------------------------- 4.4 提取合并阶段 ----------------------------  
        if config.use_subgraph {  
            let io_start = Instant::now();  
            println!("{}", "进行关键路径子图合并...".cyan());   
            // ------------------------- 调用abc将改写后的.v网表和非关键路径子图合并为完整网表，并覆盖rewrite_result.v
            let mut abc_command;
            if config.merge_opt_efforts == 2 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 1 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 0 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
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
        //                 assert!(false);
        //             }
        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC 等价检验失败: {}", e));  
        //         }  
        //     }  
        // }

        // ---------------------------- 4.5 更新时间记录器 ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.6 检查是否改进 ----------------------------    
        if current_cost < best_cost || ((current_cost - best_cost) / best_cost < 0.005) || is_update_best  { 
            is_update_best = false;
            last_update = 0;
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
            match extracted_egraph {
                Ok(ref egraph) => {
                    current_egraph = egraph.clone();
                },
                Err(_) => {},
            }
            match extracted_roots {
                Ok(ref roots) => {
                    current_roots = roots.clone();
                },
                Err(_) => {},
            }
            println!("使用提取后的 e-graph: {} 个节点, {} 个等价类",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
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
    println!("{:<20} | {}", "语义等价检查 (Semantic Check)", format!("{:?}", stats.semantic_check_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 将stats保存为csv文件，使用时间戳命名 ----------------------------    

    println!("{}", "\n迭代式重写-提取流程完成".green());    
    Ok(())    
}
pub fn run_iterative_rewrite_modestrV2(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats: RewriteStats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录并解析modestr  ----------------------------
    work_base_init(&config)?;
    let mode_schedule = parser_mode_str(&config)?; 
    config.outer_iterations = mode_schedule.len();
    println!("总迭代轮数: {}", config.outer_iterations.to_string().yellow());

    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("复制初始 EQN 文件失败")?;
    let (mut current_egraph, current_root_ids, mut current_po_mapping) = read_eqn_to_egraph_with_po_mapping(&circuit0_opt_path).context("读取 EQN 文件失败")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. 加载重写规则 ----------------------------
    let rules = make_rules();    
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. 初始化最佳成本 ----------------------------
    let mut best_aig_adp = f64::MAX;
    let mut best_aig_depth = f64::MAX;
    let mut best_aig_area = f64::MAX;
    let mut best_delay = f64::MAX;
    let mut best_area = f64::MAX;
    let mut last_update = 0;

    // ---------------------------- 3.1 重写上下文初始化 ----------------------------
    let mut extracted_egraph:anyhow::Result<egg::EGraph<_, _>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut extracted_roots:anyhow::Result<Vec<Id>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut current_cost: f64  = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut saturated_back = SaturatedResult::default();
    let mut rewrite_dur: Duration = Duration::ZERO;
    let mut rewrite_report = Report::default();
    let mut is_update_best = false;
    let mut num_continuous_touch_error_bound = 0;
    // ---------------------------- 4. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    
        let last_rewrite_mode = config.rewrite_mode.clone();
        let abc_read_command;
        if last_rewrite_mode.contains("aig") {
            abc_read_command = format!("read_eqn {}/best.eqn; st", config.work_dir.display());
        } else {
            abc_read_command = format!("read -m {}/best.v", config.work_dir.display());
        } 

        config.current_mode = mode_schedule[outer_iter];
        let mode_change = outer_iter == 0 || config.current_mode != mode_schedule[outer_iter - 1];
        match config.current_mode {
            0 => {
                config.use_subgraph = false;
                config.rewrite_mode = "aigArea".to_string();
                config.extract_mode = "fastest-greedy-delay".to_string(); 
                config.extract_mode = "fastest-greedy-delay-constrain".to_string(); 
                if num_continuous_touch_error_bound >= 3 {
                    println!("{}", "触及误差界限超过上限，跳过近似".red().bold());
                    continue;
                }
                if last_update >= 100 {
                    println!("{}", "连续多轮未改进，跳过近似".red().bold());
                    continue;
                }
            }
            1 => { 
                config.use_subgraph = true;
                config.rewrite_mode = "node_depth_cost".to_string();
                config.subgraph_mode = 0;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
            }
            2 =>  { 
                config.use_subgraph = true;
                config.rewrite_mode = "node_depth_cost".to_string();
                config.subgraph_mode = 1;
                config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
            }
            3 => {  
                config.use_subgraph = false;
                config.rewrite_mode = "node_depth_cost".to_string();
            }
            4 => {
                config.use_subgraph = false;
                config.rewrite_mode = "node_depth_cost".to_string();
            }
            _ => println!("{}", format!("当前模式: 不支持的模式编号 {}", config.current_mode).red()),
        }


        if last_update == 0 || mode_change {
            // ---------------------------- 4.0 A 进行Egraph优化 ----------------------------
            if 0 <= config.current_mode && config.current_mode <= 2 {
                // ---------------------------- 4.1 判断是否进行子图改写 ----------------------------
                if config.use_subgraph {  
                    // ------------------------- 拆分子图 -------------------------  
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "进行全局子图拆分...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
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
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "进行局部子图拆分...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [时序瓶颈] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("不支持的子图拆分模式: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- 转换子图 -------------------------  
                    let convert_start = Instant::now();
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; fraig_store; \
                    //                                     choice2; \
                    //                                     write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; fraig_store; \
                    //                                     compress2rs; fraig_store; \
                    //                                     if -K 6 -g -C 8; fraig_store; \
                    //                                     fraig_restore; \
                    //                                     write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());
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
                    current_po_mapping = subgraph_po_mapping;


                    let read_elapsed = read_start.elapsed();  
                    // 累计总IO时间  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [统计] 读取子图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "进行全局优化...".cyan());   
                    // ------------------------- 转换全图 -------------------------  
                    let convert_start = Instant::now();
                    let abc_command = format!("{read_commd}; st; {fraig} st; write_eqn {dir}/circuit0_opt.eqn", 
                                            read_commd = abc_read_command, 
                                            dir = config.work_dir.display(),
                                            fraig = if config.is_function_reduce { "fraig;" } else { "" },);  
                    // let abc_command = format!("{read_commd}; st; fraig_store; \
                    //                             choice2; \
                    //                             write_choice_eqn {dir}/circuit0_opt.eqn", read_commd = abc_read_command, dir = config.work_dir.display());  
                    // let abc_command = format!("{read_commd}; st; fraig_store; \
                    //                                    compress2rs; fraig_store; \
                    //                                    if -K 6 -g -C 8; fraig_store; \
                    //                                    fraig_restore; \
                    //                                    write_choice_eqn {dir}/circuit0_opt.eqn", read_commd = abc_read_command, dir = config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- 读取全图 -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, po_mapping) = read_eqn_to_egraph_with_po_mapping(&eqn_path).context("读取全图 EQN 文件失败")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    current_po_mapping = po_mapping;

                    // 关键：按 PO 名字排序，形成稳定的 (po_name, root_id) 列表
                    let mut sorted_po_entries: Vec<(String, Id)> = current_po_mapping
                        .iter()
                        .map(|(name, &id)| (name.clone(), id))
                        .collect();
                    sorted_po_entries.sort_by(|a, b| a.0.cmp(&b.0));
                    config.original_choice = collect_original_structure(&current_egraph, &sorted_po_entries);
                    
                    let read_elapsed = read_start.elapsed();  
                    // 累计总IO时间  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [统计] 读取全图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
                }
                
                // ---------------------------- 4.2 饱和阶段 ----------------------------
                println!("{}", "开始饱和阶段...".cyan());    
                if config.is_semantic_eq_check {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit_with_exact_semantic_check(&current_egraph, &current_roots, &rules, &config, &current_po_mapping)?;
                } else {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
                }
                saturated_back.egraph = saturated.egraph.clone();
                saturated_back.roots = saturated.roots.clone();
                stats.rewrite_time += rewrite_dur; // 累加重写时间
                println!("  >> [信息] 饱和完成:\n     饱和前: {} 个节点, {} 个等价类\n     饱和后: {} 个节点, {} 个等价类，多样性：{:.2}%",      
                    current_egraph.total_number_of_nodes().to_string().purple(),      
                    current_egraph.number_of_classes().to_string().purple(),    
                    saturated.egraph.total_number_of_nodes().to_string().purple(),      
                    saturated.egraph.number_of_classes().to_string().purple(),
                    saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
                );    
            }
            else if 2 < config.current_mode && config.current_mode <= 4 {
            // ---------------------------- 4.0 B 进行传统优化 ----------------------------
                println!("{}", "开始简单改写...".cyan());  
                let rewrite_start = Instant::now();  
                let mut abc_command= String::new();
                match config.current_mode {
                    3 => { // 3 if
                        abc_command = format!("{read_commd}; st; \
                                            if -K 6 -g -C 8; st; \
                                            dch; map -f; \
                                            topo; buffer; upsize; dnsize; stime; write {dir}/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                        // abc_command = format!("{read_commd}; st; &get -n; \
                        //                     &if -K 6 -g -C 8; &st; \
                        //                     &dch; &nf; &put; \
                        //                     topo; buffer; upsize; dnsize; stime; write {dir}/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                    }
                    4 => { // 4 resyn2
                        abc_command = format!("{read_commd}; st; \
                                            resyn2; \
                                            dch; map -f; \
                                            topo; buffer; upsize; dnsize; stime; write {dir}/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                        // abc_command = format!("{read_commd}; st; \
                        //                     resyn2; &get -n; \
                        //                     &dch; &nf; &put; \
                        //                     topo; buffer; upsize; dnsize; stime; write {dir/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                    }
                    _ => {
                        assert!(false, "不支持的传统优化模式: {}", config.current_mode);
                    }
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC baseline改写失败: {}", e)); }  
                }
                let rewrite_elapsed = rewrite_start.elapsed();  
                stats.rewrite_time += rewrite_elapsed; // 记录 IO 时间
                println!("  >> [统计] 传统优化算法时间: {}", format!("{:?}", rewrite_elapsed).yellow());  
            }
        } else {
            if 0 <= config.current_mode && config.current_mode <= 2  { 
                saturated.egraph = saturated_back.egraph.clone();
                saturated.roots = saturated_back.roots.clone();
            }
        }

        // ---------------------------- 4.3 近似语义等价检查和提取阶段 ----------------------------
        if 1==1 && 0 <= config.current_mode && config.current_mode <= 2 {
            if (!(config.max_ham_dist <= 0 && config.error_mode == "ham") && !(config.max_error_dist == "0".to_string() && config.error_mode == "error")) {
                println!("{}", "  >> [执行] 开始近似等价语义等价检查...".yellow());    
                // - step1: 生成带所有allpo的eqn文件
                let const_extract_start = Instant::now();  
                let eqn_content;
                let real_po_outorder;
                let all_po_outorder;
                if num_continuous_touch_error_bound == 0 {
                    (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&saturated.egraph, &current_po_mapping, Some(&config.original_choice), None, false).unwrap();
                } else {
                    (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&saturated.egraph, &current_po_mapping, None, None, false).unwrap();
                }
                // let union_lac_path = config.work_dir.join("union_lac_cands.txt"); 
                // let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&saturated.egraph, &current_po_mapping, Some((&union_lac_path, 10000))).unwrap();
                let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
                let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
                let const_extract_elapsed = const_extract_start.elapsed();
                println!("  >> [统计] 提取时间: {}", format!("{:?}", const_extract_elapsed).yellow());  

                std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  保存 saturated.allpo.eqn 失败")?;
                {
                    // - step2: 调用abc进行近似等价类划分文件，并读取反例文件
                    let abc_command = format!(
                                "get_sasimi_classes -v {is_const_lac_option} -t 1 -R {nPatterns} {error_mode_option} {error_bound} -k 100 -p {dir}/counterexamples.pat -g {dir}/ori.eqn -o {dir}/circuit0_opt.eqn -P {poconfig} -B {dir}/blacklist.txt -W {nWorks} -T {nSatWorks} {dir}/saturated.allpo.eqn {dir}/saturated.txt;", 
                                error_bound = if config.error_mode == "ham" { config.max_ham_dist.clone().to_string() } else { config.max_error_dist.clone() },
                                poconfig = config.poconfig,
                                dir=config.work_dir.display(),
                                error_mode_option = if config.error_mode == "ham" { "-m" } else { "-E -M" },
                                is_const_lac_option = if config.lac_mode == 0 || config.lac_mode == 2 { "-C" } else { "" },
                                nWorks = config.n_works,
                                nSatWorks = config.n_satsolver_works,
                                nPatterns = config.n_patterns,
                                // ulp = union_lac_path.display(),
                        );
                            
                    match call_abc_external_with_mode_with_command(&abc_command, Some("get_log")) { 
                        Ok((_, log)) => {  
                            if log.contains("Final Valid Candidates (SAT Verified): 0 / 0") {
                                if config.lac_mode == 2 {
                                    println!("{}", "  >> [信息] ABC未找到近似等价类，触及常数LAC误差界限".red().bold());
                                    config.lac_mode = 1; // 直接切换到SASIMI模式，继续进行普通的近似等价类划分
                                } else if config.lac_mode == 1 {
                                    println!("{}", "  >> [信息] ABC未找到近似等价类，触及SASIMI误差界限".red().bold());
                                    num_continuous_touch_error_bound = 10000;
                                } else if config.lac_mode == 0 {
                                    println!("{}", "  >> [信息] ABC未找到近似等价类，触及误差界限".red().bold());
                                    num_continuous_touch_error_bound = 10000;
                                }

                            } else {
                                num_continuous_touch_error_bound = 0; // 只要找到至少一个近似等价类，就重置连续触及误差界限的计数
                            }
                        }  
                        Err(e) => {  
                            return Err(anyhow::anyhow!("ABC 合并失败: {}", e));  
                        }  
                    }  
                    // let class_map_path = config.work_dir.join("saturated.txt");
                    // apply_apx_semantic_eqclass(&mut saturated.egraph, &class_map_path).context("  读取 saturated.eqn 进行语义检查失败")?;
                    // config.prefix_apx_egg = apply_apx_semantic_eqclassV2(&mut saturated.egraph, &class_map_path).context("  读取 saturated.eqn 进行语义检查失败")?;
                }
            }

            // -------------------------------------------------------------------------------------------------------
            // -                                       提取阶段                                                       -
            // -------------------------------------------------------------------------------------------------------
            // 复制{dir}/circuit0_opt.eqn为{dir}/rewrite.eqn
            std::fs::copy(&config.work_dir.join("circuit0_opt.eqn"), &config.work_dir.join("rewrite_result.eqn")).context("  复制改写后的.eqn文件失败")?;
            let call_abc_func = if config.rewrite_mode == "node_sum_cost" {
                            call_abc_external_area
                        } else if config.rewrite_mode == "node_depth_cost" {
                            call_abc_external_delay
                        } else if config.rewrite_mode == "aigArea" {
                            call_abc_external_aigArea
                        } else if config.rewrite_mode == "aigDepth" {
                            call_abc_external_aigDepth
                        } else {
                            call_abc_external_aigADP
                        };
            let eqn_content = std::fs::read_to_string(&config.work_dir.join("rewrite_result.eqn")).context("  读取改写后的.eqn文件失败")?;
            if let Ok((abc_metric, v_file)) = call_abc_func(&eqn_content, config.work_dir.clone(), false) {  
                current_cost = abc_metric as f64;  
                println!("{}", format!("  >> [信息] 真实成本: {:.2}", current_cost).blue().bold()); 

            }  

            // println!("{}", "开始提取阶段...".cyan());    
            // let temp_extracted_egraph;
            // let temp_extracted_roots;
            // (temp_extracted_egraph, temp_extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
            //     &saturated.egraph,    
            //     &saturated.roots,    
            //     &mut config,    
            // )?;    
            // extracted_egraph = Ok(temp_extracted_egraph);
            // extracted_roots = Ok(temp_extracted_roots);
        }

        // ---------------------------- 4.4 提取合并阶段 ----------------------------  
        if config.use_subgraph {  
            let io_start = Instant::now();  
            println!("{}", "进行关键路径子图合并...".cyan());   
            // ------------------------- 调用abc将改写后的.v网表和非关键路径子图合并为完整网表，并覆盖rewrite_result.v
            let mut abc_command;
            if config.merge_opt_efforts == 2 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 1 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 0 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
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

        // ---------------------------- 4.5 引用绑定阶段 ----------------------------
        let best_cost;
        if config.rewrite_mode == "aigADP" {
            best_cost = &mut best_aig_adp;
        } else if config.rewrite_mode == "aigArea" {
            best_cost = &mut best_aig_area;
        } else if config.rewrite_mode == "aigDepth" {
            best_cost = &mut best_aig_depth;
        } else if config.rewrite_mode == "node_depth_cost" {
            best_cost = &mut best_delay;
        } else if config.rewrite_mode == "node_sum_cost" {
            best_cost = &mut best_area;
        } else {
            best_cost = &mut best_aig_adp;
        }

        // ---------------------------- 4.6 更新时间记录器 ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    

        // ---------------------------- 4.8 检查是否改进 ----------------------------    
        if current_cost < *best_cost || ((current_cost - *best_cost) / *best_cost <= 0.5) || is_update_best {
            // 替换abc_read_command中的best关键字为rewrite_result
            // let abc_read_command = abc_read_command.replace("best", "rewrite_result");
            // let sat_passed = perform_sat_check(&config, &abc_read_command)?;
            // if !sat_passed { 
            //     last_update += 1;
            //     println!("{}", "✗ 警告: SAT 检查未通过，跳过本次改进结果的保存".red().bold());
            //     continue;
            // }

            let improv_msg;
            if *best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ 首次提取，{} 成本: {:.2}, 延迟-深度比: {:.2}",      
                    config.rewrite_mode,
                    current_cost,
                    current_cost / 100.0
                );
            } else {        
                improv_msg = format!(
                    "✓ {} 改进: {:.2}% ({:.2}) -> {:.2})",      
                    config.rewrite_mode,
                    (*best_cost - current_cost) / *best_cost * 100.0,    
                    *best_cost,    
                    current_cost,
                );
            }
            println!("{}", improv_msg.green().bold());    

            last_update = 0;
            is_update_best = false;

            // 保存当前最佳结果到工作目录
            let rewrite_v_path: PathBuf = config.work_dir.join("rewrite_result.v");
            let best_v_path = config.work_dir.join("best.v");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("复制 rewrite_result.v 到 best.v 失败")?;
            }
            let rewrite_eqn_path: PathBuf = config.work_dir.join("rewrite_result.eqn");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("复制 rewrite_result.eqn 到 best.eqn 失败")?;
            }
            // 更新最佳结果
            *best_cost = current_cost;
            // 这里仅仅当全图改写的时候复用current_egraph和current_roots，子图改写会在下一轮重新读取拆分的子图
            match extracted_egraph {
                Ok(ref egraph) => { current_egraph = egraph.clone();},
                Err(_) => {},
            }
            match extracted_roots {
                Ok(ref roots) => { current_roots = roots.clone(); },
                Err(_) => {},
            }
            println!("使用提取后的 e-graph: {} 个节点, {} 个等价类",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
            let degen_msg = format!(
                "✗ {} 退化: {:.2}% ({:.2}) -> {:.2})",      
                config.rewrite_mode,
                (current_cost - *best_cost) / *best_cost * 100.0,    
                *best_cost,    
                current_cost,
            );
            println!("{}", degen_msg.red());    
        }    
        println!("本轮迭代总耗时: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. 保存最终结果 ----------------------------    
    // println!("{}", "\n========== 保存最终结果 ==========".blue().bold());    
    // println!("最佳成本: {}", format!("{:.2}", best_delay).green().bold());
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
    println!("{:<20} | {}", "语义等价检查 (Semantic Check)", format!("{:?}", stats.semantic_check_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 将stats保存为csv文件，使用时间戳命名 ----------------------------    

    println!("{}", "\n迭代式重写-提取流程完成".green());    
    Ok(())    
}

pub fn run_iterative_rewrite_modestrV3(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats: RewriteStats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录并解析modestr  ----------------------------
    work_base_init(&config)?;
    let mode_schedule = parser_mode_str(&config)?; 
    config.outer_iterations = mode_schedule.len();
    println!("总迭代轮数: {}", config.outer_iterations.to_string().yellow());

    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("复制初始 EQN 文件失败")?;
    let (mut current_egraph, current_root_ids, mut current_po_mapping) = read_eqn_to_egraph_with_po_mapping(&circuit0_opt_path).context("读取 EQN 文件失败")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. 加载重写规则 ----------------------------
    let rules = make_rules();    
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. 初始化最佳成本 ----------------------------
    let mut best_aig_adp = f64::MAX;
    let mut best_aig_depth = f64::MAX;
    let mut best_aig_area = f64::MAX;
    let mut best_delay = f64::MAX;
    let mut best_area = f64::MAX;
    let mut last_update = 0;

    // ---------------------------- 3.1 重写上下文初始化 ----------------------------
    let mut extracted_egraph:anyhow::Result<egg::EGraph<_, _>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut extracted_roots:anyhow::Result<Vec<Id>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut current_cost: f64  = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut saturated_back = SaturatedResult::default();
    let mut rewrite_dur: Duration = Duration::ZERO;
    let mut rewrite_report = Report::default();
    let mut is_update_best = false;
    let mut num_continuous_touch_error_bound = 0;
    // ---------------------------- 4. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    
        let last_rewrite_mode = config.rewrite_mode.clone();
        let abc_read_command;
        if last_rewrite_mode.contains("aig") {
            abc_read_command = format!("read_eqn {}/best.eqn; st", config.work_dir.display());
        } else {
            abc_read_command = format!("read -m {}/best.v", config.work_dir.display());
        } 

        config.current_mode = mode_schedule[outer_iter];
        let mode_change = outer_iter == 0 || config.current_mode != mode_schedule[outer_iter - 1];
        match config.current_mode {
            0 => {
                config.use_subgraph = false;
                config.rewrite_mode = "aigArea".to_string();
                // config.extract_mode = "fastest-greedy-delay".to_string(); 
                // config.extract_mode = "fastest-greedy-delay-constrain".to_string(); 
                config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
                if num_continuous_touch_error_bound >= 3 {
                    println!("{}", "触及误差界限超过上限，跳过近似".red().bold());
                    continue;
                }
                if last_update >= 100 {
                    println!("{}", "连续多轮未改进，跳过近似".red().bold());
                    continue;
                }
            }
            1 => { 
                config.use_subgraph = true;
                config.rewrite_mode = "node_depth_cost".to_string();
                config.subgraph_mode = 0;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
            }
            2 =>  { 
                config.use_subgraph = true;
                config.rewrite_mode = "node_depth_cost".to_string();
                config.subgraph_mode = 1;
                config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
            }
            3 => {  
                config.use_subgraph = false;
                config.rewrite_mode = "node_depth_cost".to_string();
            }
            4 => {
                config.use_subgraph = false;
                config.rewrite_mode = "node_depth_cost".to_string();
            }
            _ => println!("{}", format!("当前模式: 不支持的模式编号 {}", config.current_mode).red()),
        }


        if last_update == 0 || mode_change {
            // ---------------------------- 4.0 A 进行Egraph优化 ----------------------------
            if 0 <= config.current_mode && config.current_mode <= 2 {
                // ---------------------------- 4.1 判断是否进行子图改写 ----------------------------
                if config.use_subgraph {  
                    // ------------------------- 拆分子图 -------------------------  
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "进行全局子图拆分...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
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
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "进行局部子图拆分...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [时序瓶颈] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("不支持的子图拆分模式: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- 转换子图 -------------------------  
                    let convert_start = Instant::now();
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; fraig_store; \
                    //                                     choice2; \
                    //                                     write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; fraig_store; \
                    //                                     compress2rs; fraig_store; \
                    //                                     if -K 6 -g -C 8; fraig_store; \
                    //                                     fraig_restore; \
                    //                                     write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());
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
                    current_po_mapping = subgraph_po_mapping;


                    let read_elapsed = read_start.elapsed();  
                    // 累计总IO时间  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [统计] 读取子图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "进行全局优化...".cyan());   
                    // ------------------------- 转换全图 -------------------------  
                    let convert_start = Instant::now();
                    let abc_command = format!("{read_commd}; st; {fraig} st; write_eqn {dir}/circuit0_opt.eqn", 
                                            read_commd = abc_read_command, 
                                            dir = config.work_dir.display(),
                                            fraig = if config.is_function_reduce { "fraig;" } else { "" },);  
                    // let abc_command = format!("{read_commd}; st; fraig_store; \
                    //                             choice2; \
                    //                             write_choice_eqn {dir}/circuit0_opt.eqn", read_commd = abc_read_command, dir = config.work_dir.display());  
                    // let abc_command = format!("{read_commd}; st; fraig_store; \
                    //                                    compress2rs; fraig_store; \
                    //                                    if -K 6 -g -C 8; fraig_store; \
                    //                                    fraig_restore; \
                    //                                    write_choice_eqn {dir}/circuit0_opt.eqn", read_commd = abc_read_command, dir = config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- 读取全图 -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, po_mapping) = read_eqn_to_egraph_with_po_mapping(&eqn_path).context("读取全图 EQN 文件失败")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    current_po_mapping = po_mapping;
                    config.golden_choices = collect_golden_choices(&current_egraph);
                    
                    let read_elapsed = read_start.elapsed();  
                    // 累计总IO时间  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [统计] 读取全图eqn IO时间: {}", format!("{:?}", read_elapsed).yellow());  
                }
                
                // ---------------------------- 4.2 饱和阶段 ----------------------------
                println!("{}", "开始饱和阶段...".cyan());    
                if config.is_semantic_eq_check {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit_with_exact_semantic_check(&current_egraph, &current_roots, &rules, &config, &current_po_mapping)?;
                } else {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
                }
                saturated_back.egraph = saturated.egraph.clone();
                saturated_back.roots = saturated.roots.clone();
                stats.rewrite_time += rewrite_dur; // 累加重写时间
                println!("  >> [信息] 饱和完成:\n     饱和前: {} 个节点, {} 个等价类\n     饱和后: {} 个节点, {} 个等价类，多样性：{:.2}%",      
                    current_egraph.total_number_of_nodes().to_string().purple(),      
                    current_egraph.number_of_classes().to_string().purple(),    
                    saturated.egraph.total_number_of_nodes().to_string().purple(),      
                    saturated.egraph.number_of_classes().to_string().purple(),
                    saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
                );    
            }
            else if 2 < config.current_mode && config.current_mode <= 4 {
            // ---------------------------- 4.0 B 进行传统优化 ----------------------------
                println!("{}", "开始简单改写...".cyan());  
                let rewrite_start = Instant::now();  
                let mut abc_command= String::new();
                match config.current_mode {
                    3 => { // 3 if
                        abc_command = format!("{read_commd}; st; \
                                            if -K 6 -g -C 8; st; \
                                            dch; map -f; \
                                            topo; buffer; upsize; dnsize; stime; write {dir}/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                        // abc_command = format!("{read_commd}; st; &get -n; \
                        //                     &if -K 6 -g -C 8; &st; \
                        //                     &dch; &nf; &put; \
                        //                     topo; buffer; upsize; dnsize; stime; write {dir}/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                    }
                    4 => { // 4 resyn2
                        abc_command = format!("{read_commd}; st; \
                                            resyn2; \
                                            dch; map -f; \
                                            topo; buffer; upsize; dnsize; stime; write {dir}/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                        // abc_command = format!("{read_commd}; st; \
                        //                     resyn2; &get -n; \
                        //                     &dch; &nf; &put; \
                        //                     topo; buffer; upsize; dnsize; stime; write {dir/rewrite_result.v;",  read_commd = abc_read_command, dir = config.work_dir.display());  
                    }
                    _ => {
                        assert!(false, "不支持的传统优化模式: {}", config.current_mode);
                    }
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC baseline改写失败: {}", e)); }  
                }
                let rewrite_elapsed = rewrite_start.elapsed();  
                stats.rewrite_time += rewrite_elapsed; // 记录 IO 时间
                println!("  >> [统计] 传统优化算法时间: {}", format!("{:?}", rewrite_elapsed).yellow());  
            }
        } else {
            if 0 <= config.current_mode && config.current_mode <= 2  { 
                saturated.egraph = saturated_back.egraph.clone();
                saturated.roots = saturated_back.roots.clone();
            }
        }

        // ---------------------------- 4.3 提取阶段 ----------------------------
        if 0 <= config.current_mode && config.current_mode <= 2 {
            // -------------------------------------------------------------------------------------------------------
            // -                                       提取阶段-a : 通过改写提取出最好的eqn形式                         -
            // -------------------------------------------------------------------------------------------------------
            println!("{}", "开始提取阶段...".cyan());    
            let (egraph, roots, cost, timing) = extract_best_circuit(
                &saturated.egraph,
                &saturated.roots,
                &mut config,
            )?;
            extracted_egraph = Ok(egraph);
            extracted_roots = Ok(roots);
            current_cost = cost;
            extract_timing = timing;
            // -------------------------------------------------------------------------------------------------------
            // -                                       提取阶段-b : 执行近似                                           -
            // -------------------------------------------------------------------------------------------------------
            // - step1: 调用abc进行近似等价类划分文件，并读取反例文件
            // =====================================================================
            // rewrite_result.eqn 中读取 opt_mode 记录
            // =====================================================================
            let rewrite_eqn_path = config.work_dir.join("rewrite_result.eqn");
            let mut parsed_opt_mode = String::new();
            if let Ok(content) = std::fs::read_to_string(&rewrite_eqn_path) {
                for line in content.lines() {
                    // 使用 find 可以兼容 "# OPT_MODE: " 也可以兼容 "| OPT_MODE: "
                    if let Some(idx) = line.find("OPT_MODE: ") {
                        parsed_opt_mode = line[idx + 10..].trim().to_string();
                        break;
                    }
                }
            }
            // 构造传给 ABC 的选项参数，如果没找到则为空字符串，避免 ABC 解析报错
            let opt_mode_option = if parsed_opt_mode.is_empty() {
                String::new()
            } else {
                println!("{}", format!("  >> [信息] 检测到最佳拓扑携带的前置优化策略: {}", parsed_opt_mode).cyan());
                format!("-O {}", parsed_opt_mode)
            };
            // =====================================================================

            println!("{}", "  >> [执行] 开始近似...".yellow());    
            let abc_command = format!(
                        "sasimi_baseline_sat -v -r {round_id} {is_const_lac_option} -t 1 -R {nPatterns} {error_mode_option} {error_bound} {opt_mode_option} -k {nTopk} -A {minAcc} -p {dir}/counterexamples.pat -g {dir}/ori.eqn -o {dir}/circuit0_opt.eqn -P {poconfig} -B {dir}/blacklist.txt -W {nWorks} -T {nSatWorks} {dir}/rewrite_result.eqn {dir}/saturated.txt;", 
                        round_id = outer_iter,
                        error_bound = if config.error_mode == "ham" { config.max_ham_dist.clone().to_string() } else { config.max_error_dist.clone() },
                        poconfig = config.poconfig,
                        dir=config.work_dir.display(),
                        error_mode_option = if config.error_mode == "ham" { "-m" } else { "-E -M" },
                        is_const_lac_option = if config.lac_mode == 0 || config.lac_mode == 2 { "-C" } else { "" },
                        nWorks = config.n_works,
                        nSatWorks = config.n_satsolver_works,
                        nPatterns = config.n_patterns,
                        opt_mode_option = opt_mode_option, // 绑定变量
                        nTopk = config.nTopk,
                        minAcc = config.minAcc,
            );
                    
            match call_abc_external_with_mode_with_command(&abc_command, Some("get_log")) { 
                Ok((_, log)) => {  
                    if log.contains("Final Valid Candidates (SAT Verified): 0 / 0") {
                        if config.lac_mode == 2 {
                            println!("{}", "  >> [信息] ABC未找到近似等价类，触及常数LAC误差界限".red().bold());
                            config.lac_mode = 1; // 直接切换到SASIMI模式，继续进行普通的近似等价类划分
                        } else if config.lac_mode == 1 {
                            println!("{}", "  >> [信息] ABC未找到近似等价类，触及SASIMI误差界限".red().bold());
                            num_continuous_touch_error_bound = 10000;
                        } else if config.lac_mode == 0 {
                            println!("{}", "  >> [信息] ABC未找到近似等价类，触及误差界限".red().bold());
                            num_continuous_touch_error_bound = 10000;
                        }

                    } else {
                        num_continuous_touch_error_bound = 0; // 只要找到至少一个近似等价类，就重置连续触及误差界限的计数
                    }
                }  
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC 合并失败: {}", e));  
                }  
            }  
  
            // - step2:  复制{dir}/circuit0_opt.eqn为{dir}/rewrite.eqn
            std::fs::copy(&config.work_dir.join("circuit0_opt.eqn"), &config.work_dir.join("rewrite_result.eqn")).context("  复制改写后的.eqn文件失败")?;
            let call_abc_func = if config.rewrite_mode == "node_sum_cost" {
                            call_abc_external_area
                        } else if config.rewrite_mode == "node_depth_cost" {
                            call_abc_external_delay
                        } else if config.rewrite_mode == "aigArea" {
                            call_abc_external_aigArea
                        } else if config.rewrite_mode == "aigDepth" {
                            call_abc_external_aigDepth
                        } else {
                            call_abc_external_aigADP
                        };
            let eqn_content = std::fs::read_to_string(&config.work_dir.join("rewrite_result.eqn")).context("  读取改写后的.eqn文件失败")?;
            if let Ok((abc_metric, v_file)) = call_abc_func(&eqn_content, config.work_dir.clone(), false) {  
                current_cost = abc_metric as f64;  
                println!("{}", format!("  >> [信息] 真实成本: {:.2}", current_cost).blue().bold()); 
            }  
            
        }

        // ---------------------------- 4.4 提取合并阶段 ----------------------------  
        if config.use_subgraph {  
            let io_start = Instant::now();  
            println!("{}", "进行关键路径子图合并...".cyan());   
            // ------------------------- 调用abc将改写后的.v网表和非关键路径子图合并为完整网表，并覆盖rewrite_result.v
            let mut abc_command;
            if config.merge_opt_efforts == 2 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 1 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 0 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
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

        // ---------------------------- 4.5 引用绑定阶段 ----------------------------
        let best_cost;
        if config.rewrite_mode == "aigADP" {
            best_cost = &mut best_aig_adp;
        } else if config.rewrite_mode == "aigArea" {
            best_cost = &mut best_aig_area;
        } else if config.rewrite_mode == "aigDepth" {
            best_cost = &mut best_aig_depth;
        } else if config.rewrite_mode == "node_depth_cost" {
            best_cost = &mut best_delay;
        } else if config.rewrite_mode == "node_sum_cost" {
            best_cost = &mut best_area;
        } else {
            best_cost = &mut best_aig_adp;
        }

        // ---------------------------- 4.6 更新时间记录器 ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    

        // ---------------------------- 4.8 检查是否改进 ----------------------------    
        if current_cost < *best_cost || ((current_cost - *best_cost) / *best_cost <= 0.5) || is_update_best {
            // 替换abc_read_command中的best关键字为rewrite_result
            // let abc_read_command = abc_read_command.replace("best", "rewrite_result");
            // let sat_passed = perform_sat_check(&config, &abc_read_command)?;
            // if !sat_passed { 
            //     last_update += 1;
            //     println!("{}", "✗ 警告: SAT 检查未通过，跳过本次改进结果的保存".red().bold());
            //     continue;
            // }

            let improv_msg;
            if *best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ 首次提取，{} 成本: {:.2}, 延迟-深度比: {:.2}",      
                    config.rewrite_mode,
                    current_cost,
                    current_cost / 100.0
                );
            } else {        
                improv_msg = format!(
                    "✓ {} 改进: {:.2}% ({:.2}) -> {:.2})",      
                    config.rewrite_mode,
                    (*best_cost - current_cost) / *best_cost * 100.0,    
                    *best_cost,    
                    current_cost,
                );
            }
            println!("{}", improv_msg.green().bold());    

            last_update = 0;
            is_update_best = false;

            // 保存当前最佳结果到工作目录
            let rewrite_v_path: PathBuf = config.work_dir.join("rewrite_result.v");
            let best_v_path = config.work_dir.join("best.v");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("复制 rewrite_result.v 到 best.v 失败")?;
            }
            let rewrite_eqn_path: PathBuf = config.work_dir.join("rewrite_result.eqn");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("复制 rewrite_result.eqn 到 best.eqn 失败")?;
            }
            // 更新最佳结果
            *best_cost = current_cost;
            // 这里仅仅当全图改写的时候复用current_egraph和current_roots，子图改写会在下一轮重新读取拆分的子图
            match extracted_egraph {
                Ok(ref egraph) => { current_egraph = egraph.clone();},
                Err(_) => {},
            }
            match extracted_roots {
                Ok(ref roots) => { current_roots = roots.clone(); },
                Err(_) => {},
            }
            println!("使用提取后的 e-graph: {} 个节点, {} 个等价类",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
            let degen_msg = format!(
                "✗ {} 退化: {:.2}% ({:.2}) -> {:.2})",      
                config.rewrite_mode,
                (current_cost - *best_cost) / *best_cost * 100.0,    
                *best_cost,    
                current_cost,
            );
            println!("{}", degen_msg.red());    
        }    
        println!("本轮迭代总耗时: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. 保存最终结果 ----------------------------    
    // println!("{}", "\n========== 保存最终结果 ==========".blue().bold());    
    // println!("最佳成本: {}", format!("{:.2}", best_delay).green().bold());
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
    println!("{:<20} | {}", "语义等价检查 (Semantic Check)", format!("{:?}", stats.semantic_check_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 将stats保存为csv文件，使用时间戳命名 ----------------------------    

    println!("{}", "\n迭代式重写-提取流程完成".green());    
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
    let node_number_before = egraph.total_number_of_nodes();
    let real_node_limit = std::cmp::min(
        node_number_before * config.node_limit_ratio,
        config.node_limit,
    );

    let mut scheduler_initial_match_limit: usize = 10000;
    let mut scheduler_ban_length: usize = 1;

    if config.use_subgraph == false {
        scheduler_initial_match_limit = 10000;
        scheduler_ban_length = 1;
    }
   
    let mut runner = ModifiedRunner::default()
        .with_egraph(egraph.clone())
        .with_time_limit(config.time_limit)
        .with_iter_limit(config.saturate_times)
        .with_node_limit(real_node_limit)
        .with_scheduler(BackoffScheduler::default()  
        .with_initial_match_limit(scheduler_initial_match_limit)
        .with_ban_length(scheduler_ban_length));      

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

// 语义等价检查版本的饱和
pub fn saturate_circuit_with_semantic_check(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration, Report, )> {
    // 设置饱和后的节点数量最多为饱和前的config.node_limit 倍 和 node_limit 的最小值
    let node_number_before = egraph.total_number_of_nodes();
    let real_node_limit = std::cmp::min(
        node_number_before * config.node_limit_ratio,
        config.node_limit,
    );

    let mut scheduler_initial_match_limit: usize = 10000;
    let mut scheduler_ban_length: usize = 1;

    if config.use_subgraph == false {
        scheduler_initial_match_limit = 10000;
        scheduler_ban_length = 1;
    }
    let rewrite_start = Instant::now();
    let mut runner_result;
    let mut report: Option<Report> = None;
    let mut current_egraph = egraph.clone();
    let mut current_roots = roots.to_vec();
    let max_total_iterations = 4; // 语义检查的总迭代次数
    println!("{}", "  >> [执行] 开始语法重写和语义等价检查...".yellow());    
    for iter_idx in 0..max_total_iterations {
        // --------------------------------- 语法改写等价检查
        let grammar_check_start = Instant::now();
        let current_iter_max_node_limit = real_node_limit * (iter_idx + 1) / max_total_iterations as usize;
        let current_iter_limit = config.saturate_times / max_total_iterations as usize;
        let mut runner = ModifiedRunner::default()
            .with_egraph(current_egraph.clone())
            .with_time_limit(config.time_limit)
            .with_iter_limit(current_iter_limit)
            .with_node_limit(current_iter_max_node_limit)  // 每次迭代允许的节点数逐步增加
            .with_scheduler(BackoffScheduler::default()  
            .with_initial_match_limit(scheduler_initial_match_limit)
            .with_ban_length(scheduler_ban_length));

        runner.roots = current_roots.to_vec();
        runner_result = runner.run(rules);
        report = Some(runner_result.report());  
        let stop_reason = format!("{:?}", runner_result.stop_reason);
        let grammar_check_elapsed = grammar_check_start.elapsed();
        println!("    >> [信息] 语法重写    : {} | 检查后: {} 个节点, {} 个等价类 | 停止原因: {}",      
            format!("{:?}", grammar_check_elapsed).yellow(),
            runner_result.egraph.total_number_of_nodes().to_string().purple(),      
            runner_result.egraph.number_of_classes().to_string().purple(),
            stop_reason.dimmed()
        );  
        // --------------------------------- 语义等价检查
        let semantic_check_start = Instant::now();
        let (eqn_content, _)  = saturated_egraph_to_eqn_with_cycles_with_allpo(&runner_result.egraph, &runner_result.roots)?;
        let saturated_eqn_path = config.work_dir.join("saturated.eqn");
        std::fs::write(&saturated_eqn_path, eqn_content).context("  保存 saturated.eqn 失败")?;
        let abc_command = format!("get_eq_class -R 8192 -a {}/saturated.eqn {}/saturated.txt;", config.work_dir.display(), config.work_dir.display());
        let _ = call_abc_external_with_mode_with_command(&abc_command, None);
        let class_map_path = config.work_dir.join("saturated.txt");
        apply_semantic_eqclass(&mut runner_result.egraph, &class_map_path).context("  读取 saturated.eqn 进行语义检查失败")?;
        let semantic_check_elapsed = semantic_check_start.elapsed();
        // println!("    >> [信息] 语义等价检查: {} | 检查后: {} 个节点, {} 个等价类",      
        //     format!("{:?}", semantic_check_elapsed).yellow(),
        //     runner_result.egraph.total_number_of_nodes().to_string().purple(),      
        //     runner_result.egraph.number_of_classes().to_string().purple()    
        // );    
        current_egraph = runner_result.egraph.clone();
        current_roots = runner_result.roots.clone();

        if current_egraph.total_size() >= real_node_limit {
            println!("{}", "  >> [信息] 达到节点上限，停止语义等价检查重写循环".yellow());
            break;
        }
    }
    // [统计] 重写时间
    let rewrite_time = rewrite_start.elapsed();
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());
    Ok((SaturatedResult {
        egraph: current_egraph,
        roots: current_roots,
    }, rewrite_time, report.expect("语义等价检查后应有结果")))
}

pub fn saturate_circuit_with_exact_semantic_check(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
    po_mapping : &HashMap<String, Id>
) -> Result<(SaturatedResult, Duration, Report, )> {
    // 设置饱和后的节点数量最多为饱和前的config.node_limit 倍 和 node_limit 的最小值
    let node_number_before = egraph.total_number_of_nodes();
    let real_node_limit = std::cmp::min(
        node_number_before * config.node_limit_ratio,
        config.node_limit,
    );
    let mut scheduler_initial_match_limit: usize = 10000;
    let mut scheduler_ban_length: usize = 1;
    if config.use_subgraph == false {
        scheduler_initial_match_limit = 10000;
        scheduler_ban_length = 1;
    }
    let rewrite_start = Instant::now();
    let mut runner_result;
    let mut report: Option<Report> = None;
    let mut current_egraph = egraph.clone();
    let mut current_roots = roots.to_vec();
    let max_total_iterations = 4; // 语义检查的总迭代次数
    println!("{}", "  >> [执行] 开始语法重写和语义等价检查...".yellow());    
    let mut iter_idx = 0;
    while iter_idx < max_total_iterations {
        // -------------------------------------------------------------------------------------------------------
        // -                                           语法改写等价检查                                           -
        // -------------------------------------------------------------------------------------------------------
        let grammar_check_start = Instant::now();
        let current_iter_max_node_limit = real_node_limit * (iter_idx + 1) / max_total_iterations as usize;
        let current_iter_limit = config.saturate_times / max_total_iterations as usize;
        let mut runner = ModifiedRunner::default()
            .with_egraph(current_egraph.clone())
            .with_time_limit(config.time_limit)
            .with_iter_limit(current_iter_limit)
            .with_node_limit(current_iter_max_node_limit)  // 每次迭代允许的节点数逐步增加
            .with_scheduler(BackoffScheduler::default()  
            .with_initial_match_limit(scheduler_initial_match_limit)
            .with_ban_length(scheduler_ban_length));
        runner.roots = current_roots.to_vec();
        runner_result = runner.run(rules);
        report = Some(runner_result.report());  
        let stop_reason = format!("{:?}", runner_result.stop_reason);
        let grammar_check_elapsed = grammar_check_start.elapsed();
        println!("    >> [信息] 语法重写    : {} | 检查后: {} 个节点, {} 个等价类 | 停止原因: {}",      
            format!("{:?}", grammar_check_elapsed).yellow(),
            runner_result.egraph.total_number_of_nodes().to_string().purple(),      
            runner_result.egraph.number_of_classes().to_string().purple(),
            stop_reason.dimmed()
        );  
        let semantic_check_start = Instant::now();
        // -------------------------------------------------------------------------------------------------------
        // -                                              语义等价检查                                            -
        // -------------------------------------------------------------------------------------------------------
        {
            // - step1: 生成带所有allpo的eqn文件
            let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&runner_result.egraph, &po_mapping, None, None, true).unwrap();
            let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
            let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
            std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  保存 saturated.allpo.eqn 失败")?;

            // - step2: 调用abc进行等价类划分文件
            let abc_command: String = format!("get_eq_class -R 8196 -C 100 {dir}/saturated.allpo.eqn {dir}/saturated.txt;", dir = config.work_dir.display());
            let _ = call_abc_external_with_mode_with_command(&abc_command, None);
            let class_map_path = config.work_dir.join("saturated.txt");
            apply_semantic_eqclass(&mut runner_result.egraph, &class_map_path).context("  读取 saturated.eqn 进行语义检查失败")?;
            current_egraph = runner_result.egraph.clone();
            current_roots = runner_result.roots.clone();
        }
        let semantic_check_elapsed = semantic_check_start.elapsed();
        println!("              -- [本轮耗时] {}", format!("{:?}", semantic_check_elapsed));
        if current_egraph.total_size() >= real_node_limit {
            println!("{}", "  >> [信息] 达到节点上限，停止语义等价检查重写循环".yellow());
            break;
        }
        iter_idx += 1;
    }

    // [统计] 重写时间
    let rewrite_time = rewrite_start.elapsed();
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());
    Ok((SaturatedResult {
        egraph: current_egraph,
        roots: current_roots,
    }, rewrite_time, report.expect("语义等价检查后应有结果")))
}

pub fn saturate_circuit_with_appr_semantic_check(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
    po_mapping : &HashMap<String, Id>
) -> Result<(SaturatedResult, Duration, Report, )> {
    // 设置饱和后的节点数量最多为饱和前的config.node_limit 倍 和 node_limit 的最小值
    let node_number_before = egraph.total_number_of_nodes();
    let real_node_limit = std::cmp::min(
        node_number_before * config.node_limit_ratio,
        config.node_limit,
    );
    let mut scheduler_initial_match_limit: usize = 10000;
    let mut scheduler_ban_length: usize = 1;
    if config.use_subgraph == false {
        scheduler_initial_match_limit = 10000;
        scheduler_ban_length = 1;
    }
    let rewrite_start = Instant::now();
    let mut runner_result;
    let mut report: Option<Report> = None;
    let mut current_egraph = egraph.clone();
    let mut current_roots = roots.to_vec();
    let max_total_iterations = 1; // 语义检查的总迭代次数
    println!("{}", "  >> [执行] 开始语法重写和语义等价检查...".yellow());    
    let mut iter_idx = 0;
    while iter_idx < max_total_iterations {
        // -------------------------------------------------------------------------------------------------------
        // -                                           语法改写等价检查                                           -
        // -------------------------------------------------------------------------------------------------------
        let grammar_check_start = Instant::now();
        let current_iter_max_node_limit = real_node_limit * (iter_idx + 1) / max_total_iterations as usize;
        let current_iter_limit = config.saturate_times / max_total_iterations as usize;
        let mut runner = ModifiedRunner::default()
            .with_egraph(current_egraph.clone())
            .with_time_limit(config.time_limit)
            .with_iter_limit(current_iter_limit)
            .with_node_limit(current_iter_max_node_limit)  // 每次迭代允许的节点数逐步增加
            .with_scheduler(BackoffScheduler::default()  
            .with_initial_match_limit(scheduler_initial_match_limit)
            .with_ban_length(scheduler_ban_length));
        runner.roots = current_roots.to_vec();
        runner_result = runner.run(rules);
        report = Some(runner_result.report());  
        let stop_reason = format!("{:?}", runner_result.stop_reason);
        let grammar_check_elapsed = grammar_check_start.elapsed();
        println!("    >> [信息] 语法重写    : {} | 检查后: {} 个节点, {} 个等价类 | 停止原因: {}",      
            format!("{:?}", grammar_check_elapsed).yellow(),
            runner_result.egraph.total_number_of_nodes().to_string().purple(),      
            runner_result.egraph.number_of_classes().to_string().purple(),
            stop_reason.dimmed()
        );  
        // -------------------------------------------------------------------------------------------------------
        // -                                              语义等价检查                                            -
        // -------------------------------------------------------------------------------------------------------
        let exact_semantic_check_start = Instant::now();
        {
            // - step1: 生成带所有allpo的eqn文件
            let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&runner_result.egraph, &po_mapping, None, None, true).unwrap();
            let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
            let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
            std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  保存 saturated.allpo.eqn 失败")?;

            // - step2: 调用abc进行等价类划分文件
            let abc_command: String = format!("get_eq_class -R 8196 -C 1000 {dir}/saturated.allpo.eqn {dir}/saturated.txt;", dir = config.work_dir.display());
            let _ = call_abc_external_with_mode_with_command(&abc_command, None);
            let class_map_path = config.work_dir.join("saturated.txt");
            apply_semantic_eqclass(&mut runner_result.egraph, &class_map_path).context("  读取 saturated.eqn 进行语义检查失败")?;
            current_egraph = runner_result.egraph.clone();
            current_roots = runner_result.roots.clone();
        }
        let exact_semantic_check_elapsed = exact_semantic_check_start.elapsed();
        println!("              -- [本轮耗时] {}", format!("{:?}", exact_semantic_check_elapsed));

        // -------------------------------------------------------------------------------------------------------
        // -                                          近似语义等价检查                                            -
        // -------------------------------------------------------------------------------------------------------
        let appr_semantic_check_start = Instant::now();
        {
            // - step1: 生成带所有allpo的eqn文件
            let union_lac_path = config.work_dir.join("union_lac_cands.txt"); 
            // let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&current_egraph, &po_mapping, Some((&union_lac_path, 10000))).unwrap();
            let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&current_egraph, &po_mapping, None, None, true).unwrap();
            let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
            let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
            std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  保存 saturated.allpo.eqn 失败")?;

            // - step2: 调用abc进行近似等价类划分文件，并读取反例文件
            // let abc_command: String = format!(
            //     "get_sasimi_classes -v -R 8196 -m {error_bound} -k 100 -p {dir}/counterexamples.pat -g {dir}/ori.eqn -c {ulp} {dir}/saturated.allpo.eqn {dir}/saturated.txt;", 
            //     error_bound = config.max_ham_dist,
            //     dir=config.work_dir.display(),
            //     ulp = union_lac_path.display()
            // );
            let abc_command: String = format!(
                "get_sasimi_classes -v -R 8196 -m {error_bound} -k 100 -p {dir}/counterexamples.pat -g {dir}/ori.eqn {dir}/saturated.allpo.eqn {dir}/saturated.txt;", 
                error_bound = config.max_ham_dist,
                dir=config.work_dir.display()
            );
            // debug, print abc_command
            println!("{}", format!("{:?}",abc_command));
            let _ = call_abc_external_with_mode_with_command(&abc_command, Some("print_log"));
            // let _ = call_abc_external_with_mode_with_command(&abc_command, None);
            let class_map_path = config.work_dir.join("saturated.txt");
            apply_apx_semantic_eqclass(&mut current_egraph, &class_map_path).context("  读取 saturated.eqn 进行语义检查失败")?;
        }
        let appr_semantic_check_elapsed = appr_semantic_check_start.elapsed();
        println!("              -- [本轮耗时] {}", format!("{:?}", appr_semantic_check_elapsed));

        if current_egraph.total_size() >= real_node_limit {
            println!("{}", "  >> [信息] 达到节点上限，停止语义等价检查重写循环".yellow());
            break;
        }
        iter_idx += 1;
    }

    // [统计] 重写时间
    let rewrite_time = rewrite_start.elapsed();
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());
    Ok((SaturatedResult {
        egraph: current_egraph,
        roots: current_roots,
    }, rewrite_time, report.expect("语义等价检查后应有结果")))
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
    config: &mut IterativeRewriteConfig,  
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

// 返回值: Ok(true) 表示通过 (UNSAT), Ok(false) 表示失败 (SAT), Err 表示出错
fn perform_sat_check(config: &IterativeRewriteConfig, abc_read_command: &String) -> Result<bool> {
    // 只在特定模式下启用
    if !(0 <= config.current_mode && config.current_mode <= 2) {
        return Ok(true); // 其他模式默认通过
    }

    let miter_cnf_file_path = config.work_dir.join("error_check_miter.cnf");
    let counterexample_temp_path = config.work_dir.join("counterexample_temp.pat");
    let ori_eqn_path = config.work_dir.join("ori.eqn");
    let temp_eqn_path = config.work_dir.join("temp4hamingcheck.eqn");

    // 1. 获取 PI 数量
    let num_pi: usize;
    let abc_cmd_stats = format!("read_eqn {}; print_stats;", ori_eqn_path.display());
    match call_abc_external_with_mode_with_command(&abc_cmd_stats, Some("get_num_pi")) {
        Ok((n, _)) => num_pi = n as usize,
        Err(e) => return Err(anyhow::anyhow!("Abc: 获取 PI 数量失败 {}", e)),
    }

    // 2. 生成 CNF
    // 注意：使用 rewrite_result.v 生成临时 eqn 用于比较
    let abc_cmd_cnf: String;
    if config.error_mode == "ham" {
        abc_cmd_cnf = format!(
            "{}; write_eqn {}; \
            get_hamming_distance_check_cnf -e {} -d {} {} {};",
            abc_read_command,
            temp_eqn_path.display(),
            config.max_ham_dist,
            miter_cnf_file_path.display(),
            ori_eqn_path.display(),
            temp_eqn_path.display()
        );
    } else {
        abc_cmd_cnf = format!(
            "{}; write_eqn {}; \
            get_error_distance_check_cnf -e {} -p {} -d {} {} {};",
            abc_read_command,
            temp_eqn_path.display(),
            config.max_error_dist,
            config.poconfig,
            miter_cnf_file_path.display(),
            ori_eqn_path.display(),
            temp_eqn_path.display()
        );
    }

    call_abc_external_with_mode_with_command(&abc_cmd_cnf,None);

    // 3. 求解
    // solve_and_save_pattern 返回 true 表示 SAT (有反例/失败), false 表示 UNSAT (成功)
    let is_sat = solve_and_save_pattern(&miter_cnf_file_path, &counterexample_temp_path, num_pi).context("SAT 求解过程失败")?;

    if is_sat {
        println!("{}", "  >> [信息] 汉明距离检查未通过，存在不满足约束的输出".red());
        // 保存反例
        let counterexamples_path = config.work_dir.join("counterexamples.pat");
        let temp_content = fs::read_to_string(&counterexample_temp_path)
            .context("读取 counterexample_temp.pat 失败")?;
        
        let mut file = File::options()
            .create(true)
            .append(true)
            .open(&counterexamples_path)
            .context("打开或创建 counterexamples.pat 失败")?;
        writeln!(file, "{}", temp_content.trim())?;
        
        // 清理临时反例文件
        let _ = fs::remove_file(&counterexample_temp_path);
        
        Ok(false) // 检查不通过
    } else {
        println!("{}", "  >> [信息] 汉明距离检查通过，所有输出均在汉明距离限制内".green());
        Ok(true) // 检查通过
    }
}

// pub fn serialize_egraph_with_costs_fast_json(
//     egraph: &egg::EGraph<Prop, ()>,
//     roots: &[Id],
//     config: &IterativeRewriteConfig,
// ) -> Result<(egraph_serialize::EGraph, Vec<ClassId>, Duration)> {
//     let start_total = Instant::now();
//     use egraph_serialize::*;
//     // --- 阶段 1: ID 规范化 (Roots Normalization) ---
//     // 这部分极快 (1µs)，保持原样
//     let root_eclasses: Vec<ClassId> = roots
//         .iter()
//         .map(|id| ClassId::from(format!("{}", egraph.find(*id))))
//         .collect();
//     // --- 阶段 2 & 3 融合: 生成图的同时计算 Cost ---
//     let mut out = EGraph::default();
//     // 1. 预分配内存 (防止 Map 扩容)
//     let total_nodes = egraph.total_number_of_nodes();
//     out.nodes.reserve(total_nodes); 
//     // 2. 收集 Class 引用，避免 par_bridge 锁竞争
//     let classes: Vec<&egg::EClass<Prop, ()>> = egraph.classes().collect();
//     // 3. 并行生成节点 + 计算 Cost
//     let all_nodes: Vec<(NodeId, Node)> = classes
//         .par_iter() // 使用 par_iter (分治)，无锁竞争，极快
//         .flat_map_iter(|class| {
//             let class_id_str = class.id.to_string(); 
//             let class_id_obj = ClassId::from(class_id_str.clone());

//             class.nodes.iter().enumerate().map(move |(i, node)| {
//                 // key = "{class_id}.{i}"
//                 let mut node_key_str = class_id_str.clone();
//                 node_key_str.push('.');
//                 node_key_str.push_str(&i.to_string());
//                 let node_key = NodeId::from(node_key_str);

//                 // children = "{child_id}.0"
//                 let children: Vec<NodeId> = node.children()
//                     .iter()
//                     .map(|child_id| {
//                         let mut s = child_id.to_string();
//                         s.push_str(".0"); 
//                         NodeId::from(s)
//                     })
//                     .collect();

//                 // op string
//                 let op_str = node.to_string();
//                 // 【关键优化点】在此处直接计算 Cost！
//                 // 利用已经生成的 op_str，不需要再次 match 或遍历
//                 let cost_val = config.cost_agent.get_cost_by_name(&op_str);
//                 // debug test
//                 // println!("Node: {}, Cost: {}", op_str, cost_val);
                
//                 let serialized_node = Node {
//                     op: op_str, 
//                     children,
//                     eclass: class_id_obj.clone(),
//                     cost: Cost::new(cost_val).unwrap(), // 直接写入正确 Cost
//                 };

//                 (node_key, serialized_node)
//             })
//         })
//         .collect();

//     // 4. 批量插入
//     for (key, value) in all_nodes {
//         out.nodes.insert(key, value);
//     }

//     // 设置 roots
//     out.root_eclasses = root_eclasses.clone();
//     let total_duration = start_total.elapsed();
//     println!("  >> [统计] 序列化耗时: {:?}", total_duration);
//     Ok((out, root_eclasses, total_duration))
// }

pub fn serialize_egraph_with_costs_fast_json(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    config: &mut IterativeRewriteConfig,
) -> Result<(egraph_serialize::EGraph, Vec<ClassId>, Duration)> {
    let start_total = Instant::now();
    use egraph_serialize::*;

    // --- 阶段 1: ID 规范化 (Roots Normalization) ---
    let root_eclasses: Vec<ClassId> = roots
        .iter()
        .map(|id| ClassId::from(format!("{}", egraph.find(*id))))
        .collect();

    // --- 阶段 2 & 3 融合: 生成图的同时计算 Cost ---
    let mut out = EGraph::default();

    // 1. 预分配内存
    let total_nodes = egraph.total_number_of_nodes();
    out.nodes.reserve(total_nodes);

    // 2. 收集 Class 引用
    let classes: Vec<&egg::EClass<Prop, ()>> = egraph.classes().collect();

    // 3. 并行生成节点 + 计算 Cost
    let cost_agent = &config.cost_agent;
    let all_nodes: Vec<(NodeId, Node)> = classes
        .par_iter()
        .flat_map_iter(|class| {
            let class_id_str = class.id.to_string();
            let class_id_obj = ClassId::from(class_id_str.clone());
            let cost_agent = cost_agent;

            class.nodes.iter().enumerate().map(move |(i, node)| {
                let node_key = NodeId::from(format!("{}.{}", class_id_str, i));

                let children: Vec<NodeId> = node
                    .children()
                    .iter()
                    .map(|child_id| NodeId::from(format!("{}.0", child_id)))
                    .collect();

                let op_str = node.to_string();
                let cost_val = cost_agent.get_cost_by_name(&op_str);

                let serialized_node = Node {
                    op: op_str,
                    children,
                    eclass: class_id_obj.clone(),
                    cost: Cost::new(cost_val).unwrap(),
                };

                (node_key, serialized_node)
            })
        })
        .collect();

    // 4. 批量插入
    for (key, value) in all_nodes {
        out.nodes.insert(key, value);
    }

    // =========================================================================
    // 阶段 4: 跨维映射 Golden Choices (将原始节点映射到序列化图中)
    // =========================================================================
    for (&old_id, orig_node) in &config.golden_choices {
        // 1. 追踪原始节点在重写后所属的新 Class
        let new_cid = egraph.find(old_id);
        
        // 2. 追踪原始节点的每个子节点，在重写后变成了谁
        let mapped_children: Vec<egg::Id> = orig_node
            .children()
            .iter()
            .map(|c| egraph.find(*c))
            .collect();

        // 3. 在饱和后 E-Graph 的这个新 Class 里，寻找操作符和子节点都一致的那个节点
        let class = &egraph[new_cid];
        let orig_op_str = orig_node.to_string(); 

        if let Some((i, _)) = class.nodes.iter().enumerate().find(|(_, n)| {
            n.to_string() == orig_op_str && n.children() == mapped_children.as_slice()
        }) {
            // 找到了！根据我们在上面 map 闭包里定义的 NodeId 格式组装字符串
            let cid_str = new_cid.to_string();
            let nid_str = format!("{}.{}", cid_str, i);
            
            // 存入 Serial EGraph 结构体中
            out.golden_choices.insert(ClassId::from(cid_str), NodeId::from(nid_str));
        }
    }


    // don't use begin
    // -------------------- 基于 EggOrderedApx 重建 OrderedApx --------------------
    {
        // fn find_serialized_apx_node(
        //     out: &egraph_serialize::EGraph,
        //     leader_class: &ClassId,
        //     child_node: &NodeId,
        //     is_negated: bool,
        // ) -> Option<NodeId> {
        //     let expected_op = if is_negated { "apx_not" } else { "apx" };

        //     for (node_id, node) in &out.nodes {
        //         if &node.eclass != leader_class {
        //             continue;
        //         }
        //         if node.op != expected_op {
        //             continue;
        //         }
        //         if node.children.len() < 1 {
        //             continue;
        //         }
        //         if node.children[0] == *child_node {
        //             return Some(node_id.clone());
        //         }
        //     }
        //     None
        // }
        // let mut prefix_apx_serial = Vec::<OrderedApx>::new();
        // prefix_apx_serial.reserve(config.prefix_apx_egg.len());
        // for item in &config.prefix_apx_egg {
        //     // leader class -> serialized ClassId
        //     let leader_class_rep = egraph.find(item.leader_class);
        //     let leader_class_serial = ClassId::from(format!("{}", leader_class_rep));

        //     // raw substitute class -> serialized child node
        //     let raw_sub_rep = egraph.find(item.raw_sub_class);
        //     let sub_node_serial = NodeId::from(format!("{}.0", raw_sub_rep));

        //     // 在 serialized 图中按结构定位具体的 apx/apx_not 节点
        //     let apx_node_serial = find_serialized_apx_node(
        //         &out,
        //         &leader_class_serial,
        //         &sub_node_serial,
        //         item.is_negated,
        //     )
        //     .ok_or_else(|| {
        //         anyhow::anyhow!(
        //             "无法在 serialized egraph 中找到对应的 APX 节点: leader_class={}, raw_sub_class={}, sub_node={}, is_negated={}",
        //             leader_class_serial,
        //             raw_sub_rep,
        //             sub_node_serial,
        //             item.is_negated
        //         )
        //     })?;
        //     prefix_apx_serial.push(OrderedApx {
        //         accepted_rank: item.accepted_rank,
        //         leader_class: leader_class_serial,
        //         apx_node: apx_node_serial,
        //         sub_node: sub_node_serial,
        //         is_negated: item.is_negated,
        //     });
        //     // debug
        // }
        // config.prefix_apx_serial = prefix_apx_serial;
    }
    // don't use endin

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
            let mut example_eqn_path = config.work_dir.join("circuit0_opt.eqn");    
            if config.use_subgraph {
                example_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");    
            }
            // 1. 构建近似综合参数包
            let sasimi_cfg = SasimiConfig {
                poconfig: config.poconfig.clone(),
                error_mode: config.error_mode.clone(),
                max_ham_dist: config.max_ham_dist,
                max_error_dist: config.max_error_dist.clone(),
                lac_mode: config.lac_mode,
                n_patterns: config.n_patterns,
                n_works: config.n_works,
                n_topk : config.nTopk,
                min_acc : config.minAcc,
                golden_eqn_path: config.input_eqn.to_string_lossy().to_string(), 
                counter_example_path: config.work_dir.join("counterexamples.pat").to_string_lossy().to_string(),
            };

            // 2. 传递给 Extractor
            let extractor: Arc<dyn Extractor + Send + Sync> = Arc::new(      
                FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(      
                    FasterBottomUpExtractorRandomIncremental,      
                    config.work_dir.clone(),      
                    Some(sasimi_cfg), // 传入参数包
                    3407,
                )      
            );
            let start = Instant::now();    
            let result = extract_result_par(      
                &extractor,      
                serialized_egraph,      
                root_eclasses,      
                &cost_function,      
                config.mutation_prob,      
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
        "fastest-greedy-delay-constrain" => {
            let full_prefix_apx: Vec<OrderedApx> = config.prefix_apx_serial.clone();

            let extractor: Box<dyn Extractor> =
                Box::new(PrefixConstrainedFastestDelayGreedyExtractor::new(full_prefix_apx));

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

            let synthesis_duration = perform_synthesis_task(
                &mut extraction_result,
                config,
                serialized_egraph,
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
    // -------------  删除旧的 rewrite_result.v 和 rewrite_result.eqn 文件（如果存在）
    let old_v_path = config.work_dir.join("rewrite_result.v");  
    if old_v_path.exists() {  
        std::fs::remove_file(&old_v_path)?;  
    }
    let old_eqn_path = config.work_dir.join("rewrite_result.eqn");  
    if old_eqn_path.exists() {  
        std::fs::remove_file(&old_eqn_path)?;  
    }

    // ------------- 建立Extracted Egraph到eqn的转换管道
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
    
    // ------------- 执行Extracted Egraph的再综合流
    let synthesis_start = Instant::now();  
    let example_eqn_path = config.work_dir.join("rewrite_result.eqn");  
    let _ = std::fs::write(&example_eqn_path, eqn_content);  
    // 根据 rewrite_mode 调用不同的 ABC 外部函数
    let call_abc_func = if config.rewrite_mode == "node_sum_cost" {
                            call_abc_external_area
                        } else if config.rewrite_mode == "node_depth_cost" {
                            call_abc_external_delay
                        } else if config.rewrite_mode == "aigArea" {
                            call_abc_external_aigArea
                        } else if config.rewrite_mode == "aigDepth" {
                            call_abc_external_aigDepth
                        } else {
                            call_abc_external_aigADP
                        };
    if let Ok((abc_metric, v_file)) = call_abc_func(&eqn_content, config.work_dir.clone(), false) {  
        // 如果 v_file文件 存在， 则复制路径为v_file文件内容到 rewrite_result.v  
        if !v_file.is_empty() {
            let v_path = config.work_dir.join("rewrite_result.v");  
            std::fs::copy(&v_file, &v_path)?;
        }
        extraction_result.abc_cost = Some(abc_metric as f64);  
        extraction_result.best_eqn = Some(eqn_content.clone());  
    }  
  
    Ok(synthesis_start.elapsed())  
}

