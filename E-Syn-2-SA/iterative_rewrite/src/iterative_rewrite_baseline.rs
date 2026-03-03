// src/profile.rs
use egg::*;
use std::path::PathBuf;
use anyhow::{Context, Result};
use colored::*;
use std::time::{Duration, Instant}; 

// 从 extraction_gym 导入
use extraction_gym::extract::cost_conversion::call_abc_external_with_mode_with_command;

// 从 e_rewriter 导入
use e_rewriter::utils::runner_modified::Report as Report;

// 从 egraph_serialize 导入
use egraph_serialize::*;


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
    work_base_init
};

// -----------------------------------------------------------------
// -         主迭代重写函数 baseline, 采用rsyn2或compressrs代替       -
// -----------------------------------------------------------------
pub fn run_iterative_rewrite_baseline(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // 初始化统计信息的结构体

    // ---------------------------- 0. 创建并清理工作目录  ----------------------------
    work_base_init(&config)?;
    // ---------------------------- 1. 读取初始电路.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("复制初始 EQN 文件失败")?;
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());
        
    // ---------------------------- 2. 初始化最佳成本 ----------------------------
    let mut best_cost = f64::MAX;    
    let mut last_update = 0;
    let subgraph_mode_shift_iter = (config.outer_iterations as f64 * config.subgraph_mode_shift_ratio) as usize;

    // ---------------------------- 3. 迭代循环 ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        if last_update >= 3 {
            println!("{}", "\n========== 连续多轮未改进，提前终止迭代 ==========".red().bold());
            break;
        }

        let mut current_cost = 0.0;
        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        // debug for test
        if outer_iter >= subgraph_mode_shift_iter {
            // config.subgraph_mode = 1; // 后半轮使用局部子图拆分
            // config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
            // config.node_limit_ratio = 10;
            // config.saturate_times = 40;
        }

        if (last_update == 0 || outer_iter == subgraph_mode_shift_iter) {
            // ---------------------------- 4.0 判断是否进行子图改写 ----------------------------
            if config.use_subgraph {
                // ------------------------- 拆分子图 -------------------------  
                if(outer_iter < config.outer_iterations-1 || config.last_global_opt != true) 
                {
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
                            Ok((_, critic_po_mesg)) => { for line in critic_po_mesg.lines() { println!("  >> [关键路径] {}", line); } }  
                            Err(e) => { return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e)); }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "进行局部子图拆分...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {for line in slow_window_mesg.lines() { println!("  >> [时序瓶颈] {}", line); } }  
                            Err(e) => { return Err(anyhow::anyhow!("ABC 拆分子图失败: {}", e)); }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [统计] 拆分子图netlist IO时间: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("不支持的子图拆分模式: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- 转换子图 -------------------------  
                    let convert_start = Instant::now();  
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; strash; write_eqn {}/rewrite_result.eqn", config.work_dir.display(), config.work_dir.display());  
                    call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换子图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    // 累计总IO时间  
                    stats.io_time += split_elapsed + convert_elapsed;
                } 
                else {
                    println!("{}", "进行最后的全局优化...".cyan());   
                    config.use_subgraph = false; // 关闭子图模式，进行全图优化
                    // ------------------------- 转换全图 -------------------------  
                    let convert_start = Instant::now();  
                    let abc_command = format!("read -m {}/best.v; strash; write_eqn {}/rewrite_result.eqn", config.work_dir.display(), config.work_dir.display());  
                    call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    stats.io_time += convert_elapsed ;  
                }
            }
            else{
                    println!("{}", "转换网表为eqn...".cyan());   
                    // ------------------------- 转换全图 -------------------------  
                    let convert_start = Instant::now();  
                    let abc_command = format!("read -m {}/best.v; strash; write_eqn {}/rewrite_result.eqn", config.work_dir.display(), config.work_dir.display());  
                    call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [统计] 转换全图eqn IO时间: {}", format!("{:?}", convert_elapsed).yellow());  
                    stats.io_time += convert_elapsed ;  

            }
        }

        // ---------------------------- 4.1 baseline 重写方法 ----------------------------
        let resyn_start = Instant::now();
        println!("{}", "进行简单改写...".cyan());
        let abc_command;
        if config.rewrite_mode == "node_depth_cost" {
            if config.temp_flag {
                // abc_command = format!("read_eqn {}/rewrite_result.eqn; &get -n; &st; &if -K 6 -g -C 8; &dch; &nf; &put; topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
                abc_command = format!("read_eqn {}/rewrite_result.eqn; st; \
                                       if -K 6 -g -C 8; st; \
                                       dch; map -f; \
                                       topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
                // abc_command = format!("read_eqn {}/rewrite_result.eqn; st; fraig_store \
                //                        compress2rs; fraig_store; \
                //                        if -K 6 -g -C 8; st; fraig_store \
                //                        fraig_restore \
                //                        dch; map -f; \
                //                        topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
            } else {
                // abc_command = format!("read_eqn {}/rewrite_result.eqn; resyn2; &get -n; &st; &dch; &nf; &put; topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
                abc_command = format!("read_eqn {}/rewrite_result.eqn; st; \
                                       resyn2; \
                                       dch; map -f; \
                                       topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
            }
        } else if config.rewrite_mode == "node_sum_cost" {
            abc_command = format!("read_eqn {}/rewrite_result.eqn; compress2rs; &get -n; &st; &dch; &nf -a; &put; topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
        } else {
            abc_command = format!("read_eqn {}/rewrite_result.eqn; resyn2; &get -n; &st; &dch; &nf; &put; topo; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display());
        }
        match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
            Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
            Err(e) => { return Err(anyhow::anyhow!("ABC baseline改写失败: {}", e)); }  
        }
        let resyn_elapsed = resyn_start.elapsed();  
        stats.rewrite_time += resyn_elapsed; // 记录改写时间  
        println!("  >> [统计] baseline改写时间: {}", format!("{:?}", resyn_elapsed).yellow());

        // ---------------------------- 4.2 提取合并阶段 ----------------------------  
        if (config.use_subgraph) {  
            if(outer_iter < config.outer_iterations-1 || config.last_global_opt != true) {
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
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC 合并失败: {}", e)); }  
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
                Ok((_, depth_mesg)) => { for line in depth_mesg.lines() { println!("  >> [网表深度] {}", line);} }  
                Err(e) => { return Err(anyhow::anyhow!("ABC 获取AIG深度失败: {}", e)); }  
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


        // ---------------------------- 4.4 更新时间记录器 ----------------------------
        // 创建一个空的extract_timing
        let extract_timing = ExtractionTiming::default();
        // 更新总时间统计
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.5 检查是否改进 ----------------------------    
        if current_cost < best_cost { 
            last_update = 0;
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
        } else {    
            last_update += 1;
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
    println!("{}", "\n迭代式重写-提取流程完成".green());    
    Ok(())    
}
