// src/iterative_rewrite.rs
use egg::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant}; 
use std::collections::{HashMap, HashSet};  
use log::{info, warn};
use serde::{Serialize, Deserialize};  
use anyhow::{Context, Result};
use colored::*;
use std::hash::{Hash, Hasher};  
use std::collections::hash_map::DefaultHasher;  

// 从 e-rewriter 导入
use e_rewriter::utils::language::make_rules;
use e_rewriter::utils::language::Prop;
use e_rewriter::utils::preprocess::{
    egg_to_serialized_egraph, preprocess_file_concat, preprocess_file_order, process_file,
    process_json_prop, process_json_prop_cost,
};
use e_rewriter::utils::runner_modified::Runner as ModifiedRunner;

// 从 extraction-gym 导入
use extraction_gym::extract::circuit_conversion::extraction_result_to_eqn;
use extraction_gym::extract::faster_bottom_up::{
    FasterBottomUpExtractorRandomIncremental, FasterBottomUpFastSimulatedAnnealingExtractorParallel,
};
use extraction_gym::extract::ExtractionResult;
use extraction_gym::extract::Extractor;
use extraction_gym::extract::faster_greedy_dag::FasterGreedyDagExtractor;  
use extraction_gym::extract::circuit_conversion::build_eqns_pipeline;  
use extraction_gym::extract::cost_conversion::call_abc_external;

// 从 egraph_serialize 导入
use egraph_serialize::*;


// -----------------------------------------------------------------
// -                          profile函数                          -
// -----------------------------------------------------------------
#[derive(Debug, Clone, Copy)]  
pub enum TopologyDistanceMethod {  
    SimpleNodeCount,      // 简单节点数量差异  
    StructuralHash,       // 结构哈希距离 (Jaccard)  
    DepthWidth,           // 深度-宽度加权距离  
}  
  
// 1. 定义指标结构体  
#[derive(Debug, Clone, Serialize)]  
struct IterationMetrics {  
    iteration: usize,  
      
    // E-graph 基础统计  
    egraph_classes_before: usize,  
    egraph_nodes_before: usize,  
    egraph_classes_after: usize,  
    egraph_nodes_after: usize,  
      
    // 增长指标  
    growth_rate: f64,  
    new_classes: usize,  
    new_nodes: usize,  
    complexity_after: f64,  
      
    // 提取结果  
    extracted_cost: f64,  
    extraction_improved: bool,  
      
    // 拓扑差异(与前一轮比较)  
    topology_distance: Option<f64>,  
    node_type_diff: Option<f64>,  
      
    // 时间统计  
    saturation_time: Duration,  
    extraction_time: Duration,  
    iteration_total_time: Duration,  
}  
  
// 2. 辅助函数:计算 E-graph 复杂度  
fn calculate_egraph_complexity(egraph: &egg::EGraph<Prop, ()>) -> f64 {  
    let n_classes = egraph.number_of_classes() as f64;  
    let n_nodes = egraph.total_size() as f64;  
      
    if n_classes == 0.0 {  
        return 0.0;  
    }  
      
    let avg_nodes_per_class = n_nodes / n_classes;  
    if avg_nodes_per_class <= 1.0 {  
        return 0.0;  
    }  
      
    n_classes * avg_nodes_per_class.ln()  
}  
  
// 3. 辅助函数:计算节点类型分布  
fn count_node_types(egraph: &egg::EGraph<Prop, ()>) -> HashMap<String, usize> {  
    let mut counts = HashMap::new();  
      
    // 直接遍历 E-graph 的所有节点,不需要递归提取  
    for class in egraph.classes() {  
        for node in class.nodes.iter() {  
            let type_name = format!("{:?}", node)  
                .split('(')  
                .next()  
                .unwrap_or("Unknown")  
                .to_string();  
            *counts.entry(type_name).or_insert(0) += 1;  
        }  
    }  
      
    counts  
}

// 4. 辅助函数:计算节点类型分布差异 (L1 距离的一半)  
fn calculate_node_distribution_diff(  
    counts1: &HashMap<String, usize>,  
    counts2: &HashMap<String, usize>,  
) -> f64 {  
    let sum1: f64 = counts1.values().sum::<usize>() as f64;  
    let sum2: f64 = counts2.values().sum::<usize>() as f64;  
  
    if sum1 == 0.0 || sum2 == 0.0 {  
        return 1.0;  
    }  
  
    let all_types: HashSet<_> = counts1.keys().chain(counts2.keys()).collect();  
    let mut diff_sum = 0.0;  
      
    for node_type in all_types {  
        let c1 = *counts1.get(node_type).unwrap_or(&0) as f64;  
        let c2 = *counts2.get(node_type).unwrap_or(&0) as f64;  
        let p1 = c1 / sum1;  
        let p2 = c2 / sum2;  
        diff_sum += (p1 - p2).abs();  
    }  
  
    0.5 * diff_sum  
}  
  
// ========== 拓扑距离计算方法 ==========  
// 方法 1: 简单节点数量差异 (直接统计 E-graph 节点)  
fn calculate_simple_node_count_distance(    
    egraph1: &egg::EGraph<Prop, ()>,    
    roots1: &[Id],    
    egraph2: &egg::EGraph<Prop, ()>,    
    roots2: &[Id],    
) -> f64 {    
    // 直接使用 E-graph 的节点总数,不需要提取表达式  
    let size1 = egraph1.total_size() as f64;    
    let size2 = egraph2.total_size() as f64;    
        
    if size1 == 0.0 {    
        return 1.0;    
    }    
        
    (size2 - size1).abs() / size1    
}    
  
// 方法 2: 结构哈希距离 (直接遍历 E-graph)  
fn calculate_structural_hash_distance(    
    egraph1: &egg::EGraph<Prop, ()>,    
    roots1: &[Id],    
    egraph2: &egg::EGraph<Prop, ()>,    
    roots2: &[Id],    
) -> f64 {    
    let hashes1 = extract_subexpr_hashes_direct(egraph1);    
    let hashes2 = extract_subexpr_hashes_direct(egraph2);    
        
    let intersection = hashes1.intersection(&hashes2).count();    
    let union = hashes1.union(&hashes2).count();    
        
    if union == 0 {    
        return 0.0;    
    }    
        
    // Jaccard 距离 = 1 - Jaccard 相似度    
    1.0 - (intersection as f64 / union as f64)    
}    
  
// 直接遍历 E-graph 提取节点哈希,不使用 id_to_expr  
fn extract_subexpr_hashes_direct(egraph: &egg::EGraph<Prop, ()>) -> HashSet<u64> {  
    let mut hashes = HashSet::new();  
      
    // 正确: 直接迭代 classes()  
    for class in egraph.classes() {  
        for node in &class.nodes {  
            let mut hasher = DefaultHasher::new();  
            format!("{:?}", node).hash(&mut hasher);  
            hashes.insert(hasher.finish());  
        }  
    }  
      
    hashes  
}
  
// 方法 3: 深度-宽度加权距离 (直接在 E-graph 上计算)  
fn calculate_depth_width_distance(    
    egraph1: &egg::EGraph<Prop, ()>,    
    roots1: &[Id],    
    egraph2: &egg::EGraph<Prop, ()>,    
    roots2: &[Id],    
) -> f64 {    
    // 直接在 E-graph 上计算深度,不使用 id_to_expr  
    let depth1 = calculate_egraph_depth(egraph1, roots1);    
    let depth2 = calculate_egraph_depth(egraph2, roots2);    
        
    // 直接在 E-graph 上计算宽度  
    let width1 = calculate_egraph_width(egraph1);    
    let width2 = calculate_egraph_width(egraph2);    
        
    let max_depth = depth1.max(depth2) as f64;    
    let max_width = width1.max(width2) as f64;    
        
    if max_depth == 0.0 || max_width == 0.0 {    
        return 0.0;    
    }    
        
    let depth_diff = (depth1 as f64 - depth2 as f64).abs() / max_depth;    
    let width_diff = (width1 as f64 - width2 as f64).abs() / max_width;    
        
    // 加权组合: 深度权重 0.99, 宽度权重 0.01    
    0.99 * depth_diff + 0.01 * width_diff    
}  
  
// 辅助函数: 直接在 E-graph 上计算深度  
fn calculate_egraph_depth(egraph: &egg::EGraph<Prop, ()>, roots: &[Id]) -> usize {  
    let mut depths = HashMap::new();  
    let mut max_depth = 0;  
      
    fn compute_depth(  
        egraph: &egg::EGraph<Prop, ()>,  
        id: Id,  
        depths: &mut HashMap<Id, usize>,  
    ) -> usize {  
        let id = egraph.find(id);  
          
        if let Some(&depth) = depths.get(&id) {  
            return depth;  
        }  
          
        // 正确: 通过索引获取 EClass  
        let class = &egraph[id];  
        let mut min_depth = usize::MAX;  
          
        // 遍历该 E-class 的所有节点  
        for node in &class.nodes {  
            // 正确: 使用 node.children() 获取子节点  
            if node.children().is_empty() {  
                min_depth = min_depth.min(1);  
            } else {  
                let mut max_child_depth = 0;  
                for &child_id in node.children() {  
                    let child_depth = compute_depth(egraph, child_id, depths);  
                    max_child_depth = max_child_depth.max(child_depth);  
                }  
                min_depth = min_depth.min(max_child_depth + 1);  
            }  
        }  
          
        depths.insert(id, min_depth);  
        min_depth  
    }  
      
    for &root in roots {  
        let depth = compute_depth(egraph, root, &mut depths);  
        max_depth = max_depth.max(depth);  
    }  
      
    max_depth  
}
  
// 辅助函数: 直接在 E-graph 上计算宽度(最大分支因子)  
fn calculate_egraph_width(egraph: &egg::EGraph<Prop, ()>) -> usize {  
    let mut max_width = 0;  
      
    // 正确: 直接迭代 classes()  
    for class in egraph.classes() {  
        for node in &class.nodes {  
            // 正确: 使用 node.children() 获取子节点  
            max_width = max_width.max(node.children().len());  
        }  
    }  
      
    max_width  
}
// ========== 统一的拓扑距离计算接口 ==========  
fn calculate_topology_distance(  
    method: TopologyDistanceMethod,  
    egraph1: &egg::EGraph<Prop, ()>,  
    roots1: &[Id],  
    egraph2: &egg::EGraph<Prop, ()>,  
    roots2: &[Id],  
) -> f64 {  
    match method {  
        TopologyDistanceMethod::SimpleNodeCount => {  
            calculate_simple_node_count_distance(egraph1, roots1, egraph2, roots2)  
        }  
        TopologyDistanceMethod::StructuralHash => {  
            calculate_structural_hash_distance(egraph1, roots1, egraph2, roots2)  
        }  
        TopologyDistanceMethod::DepthWidth => {  
            calculate_depth_width_distance(egraph1, roots1, egraph2, roots2)  
        }  
    }  
}  
  
// 5. 辅助函数:保存指标到 CSV  
fn save_metrics_to_csv(metrics: &[IterationMetrics], path: &PathBuf) -> Result<()> {  
    use std::fs::File;  
    use std::io::Write;  
      
    let mut file = File::create(path)?;  
      
    writeln!(file, "iteration,classes_before,nodes_before,classes_after,nodes_after,\
                    growth_rate,new_classes,new_nodes,complexity_after,\
                    extracted_cost,extraction_improved,topology_distance,node_type_diff,\
                    saturation_time_ms,extraction_time_ms,iteration_time_ms")?;  
      
    for m in metrics {  
        writeln!(  
            file,  
            "{},{},{},{},{},{:.4},{},{},{:.2},{:.4},{},{},{},{},{},{}",  
            m.iteration,  
            m.egraph_classes_before,  
            m.egraph_nodes_before,  
            m.egraph_classes_after,  
            m.egraph_nodes_after,  
            m.growth_rate,  
            m.new_classes,  
            m.new_nodes,  
            m.complexity_after,  
            m.extracted_cost,  
            m.extraction_improved,  
            m.topology_distance.map_or("".to_string(), |v| format!("{:.4}", v)),  
            m.node_type_diff.map_or("".to_string(), |v| format!("{:.4}", v)),  
            m.saturation_time.as_millis(),  
            m.extraction_time.as_millis(),  
            m.iteration_total_time.as_millis()  
        )?;  
    }  
      
    Ok(())  
}  
  
// 6. 辅助函数:保存指标到 JSON  
fn save_metrics_to_json(metrics: &[IterationMetrics], path: &PathBuf) -> Result<()> {  
    let file = std::fs::File::create(path)?;  
    serde_json::to_writer_pretty(file, metrics)?;  
    Ok(())  
}  
  
// 7. 打印迭代过程中的关键指标趋势  
fn print_metrics_trends(metrics_history: &[IterationMetrics]) {  
    println!("{}", "\n========== 关键指标趋势 ==========".yellow().bold());  
      
    println!("\nE-graph 规模变化(饱和后):");  
    for m in metrics_history {  
        let bar_len = (m.egraph_nodes_after as f64 / 1000.0).min(50.0) as usize;  
        let bar = "█".repeat(bar_len);  
        println!("  轮次 {:2}: {} {} 节点",  
            m.iteration + 1,  
            bar,  
            m.egraph_nodes_after  
        );  
    }  
      
    println!("\n提取后的节点数量变化:");  
    for m in metrics_history {  
        let bar_len = (m.egraph_nodes_before as f64 / 1000.0).min(50.0) as usize;  
        let bar = "▓".repeat(bar_len);  
        println!("  轮次 {:2}: {} {} 节点",  
            m.iteration + 1,  
            bar,  
            m.egraph_nodes_before  
        );  
    }  
      
    println!("\n提取成本变化:");  
    let mut prev_cost = f64::MAX;  
    for m in metrics_history {  
        let symbol = if m.extraction_improved { "✓" } else { "✗" };  
        let change = if prev_cost == f64::MAX {  
            "首次".to_string()  
        } else {  
            format!("{:+.1}%", (m.extracted_cost - prev_cost) / prev_cost * 100.0)  
        };  
        println!("  轮次 {:2}: {} {:.2} ({})",  
            m.iteration + 1,  
            symbol,  
            m.extracted_cost,  
            change  
        );  
        prev_cost = m.extracted_cost;  
    }  

    println!("\n拓扑变化趋势:");  
    for m in metrics_history {  
        if let Some(dist) = m.topology_distance {  
            let bar_len = (dist * 100.0).min(50.0) as usize;  
            let bar = "▪".repeat(bar_len);  
            println!("  轮次 {:2}: {} {:.1}%",  
                m.iteration + 1,  
                bar,  
                dist * 100.0  
            );  
        } else {  
            println!("  轮次 {:2}: (首次,无对比)", m.iteration + 1);  
        }  
    }  
      
    // 节点类型相似度  
    println!("\n节点类型相似度:");  
    for m in metrics_history {  
        if let Some(sim) = m.node_type_diff {  
            let bar_len = (sim * 50.0) as usize;  
            let bar = "●".repeat(bar_len);  
            println!("  轮次 {:2}: {} {:.3}",  
                m.iteration + 1,  
                bar,  
                sim  
            );  
        } else {  
            println!("  轮次 {:2}: (首次,无对比)", m.iteration + 1);  
        }  
    }  
}
// 7. 主函数:带指标收集的迭代重写  
pub fn run_iterative_rewrite_profile(  
    config: IterativeRewriteConfig,  
    topo_method: TopologyDistanceMethod,  // 新增参数:选择拓扑距离计算方法  
) -> Result<()> {  
    let total_start_time = Instant::now();  
    let mut stats = RewriteStats::default();  
    let mut metrics_history: Vec<IterationMetrics> = Vec::new();  
    let mut prev_node_types: Option<HashMap<String, usize>> = None;  
    let mut prev_egraph: Option<egg::EGraph<Prop, ()>> = None;  
    let mut prev_roots: Option<Vec<Id>> = None;  
  
    // 0. 创建并清理工作目录  
    println!("{} {:?}", "准备工作目录:".cyan(), config.work_dir);  
      
    if config.work_dir.exists() {  
        std::fs::remove_dir_all(&config.work_dir)  
            .context("清理旧工作目录失败")?;  
    }  
      
    std::fs::create_dir_all(&config.work_dir)  
        .context("创建工作目录失败")?;  
      
    println!("{} {:?}", "工作目录已准备:".cyan(), config.work_dir);  
    println!("{} {:?}", "读取初始 EQN 文件:".cyan(), config.input_eqn);  
      
    // 1. 读取初始电路  
    let io_start = Instant::now();  
    let circuit0_opt_path = config.work_dir.join("circuit0_opt.eqn");  
    std::fs::copy(&config.input_eqn, &circuit0_opt_path)  
        .context("复制初始 EQN 文件失败")?;  
  
    let (mut current_egraph, root_ids) = read_eqn_to_egraph(&circuit0_opt_path)  
        .context("读取 EQN 文件失败")?;  
      
    let mut current_roots: Vec<Id> = root_ids.iter().map(|&id| Id::from(id)).collect();  
      
    stats.io_time = io_start.elapsed();  
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());  
  
    // 2. 生成重写规则  
    let rules = make_rules();  
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());  
      
    // 3. 初始化最佳成本  
    let mut best_cost = f64::MAX;  
    let mut best_egraph = current_egraph.clone();  
    let mut best_roots = current_roots.clone();  
    let mut best_depth = f64::MAX;  
    
    // 4. 迭代循环(带指标收集)  
    for outer_iter in 0..config.outer_iterations {  
        let iter_start_time = Instant::now();  
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);  
        println!("{}", header.blue().bold());  
          
        // === 饱和前记录 E-graph 基础统计 ===  
        let classes_before = current_egraph.number_of_classes();  
        let nodes_before = current_egraph.total_size();  
          
        println!("饱和前状态: {} 节点, {} 类",  
            nodes_before.to_string().purple(),  
            classes_before.to_string().purple()  
        );  
          
        // 4.1 饱和阶段  
        println!("{}", "开始饱和阶段...".cyan());  
        let saturation_start = Instant::now();  
          
        let (saturated, rewrite_dur) = if config.use_subgraph {  
            saturate_with_subgraph(&current_egraph, &current_roots, &rules, &config)?  
        } else {  
            saturate_full_circuit(&current_egraph, &current_roots, &rules, &config)?  
        };  
          
        let saturation_time = saturation_start.elapsed();  
        stats.rewrite_time += rewrite_dur;  
          
        // === 饱和后记录 E-graph 状态和复杂度 ===  
        let classes_after = saturated.egraph.number_of_classes();  
        let nodes_after = saturated.egraph.total_size();  
        let complexity_after = calculate_egraph_complexity(&saturated.egraph);  
          
        let growth_rate = if nodes_before > 0 {  
            nodes_after as f64 / nodes_before as f64  
        } else {  
            1.0  
        };  
        let new_classes = classes_after.saturating_sub(classes_before);  
        let new_nodes = nodes_after.saturating_sub(nodes_before);  
  
        println!("饱和完成:\n  饱和前: {} 个节点, {} 个等价类\n  饱和后: {} 个节点, {} 个等价类\n  增长率: {:.2}x, 复杂度: {:.2}",  
            nodes_before.to_string().purple(),  
            classes_before.to_string().purple(),  
            nodes_after.to_string().purple(),  
            classes_after.to_string().purple(),  
            growth_rate,  
            complexity_after  
        );  
          
        // 4.2 提取阶段  
        println!("{}", "开始提取阶段...".cyan());  
        let extraction_start = Instant::now();  
          
        let (extracted_egraph, extracted_roots, current_cost, extract_timing) = extract_best_circuit(  
            &saturated.egraph,  
            &saturated.roots,  
            &config,  
        )?;  
          
        let extraction_time = extraction_start.elapsed();  
        stats.serialize_time += extract_timing.serialize;  
        stats.extract_time += extract_timing.extract;  
        stats.rebuild_time += extract_timing.rebuild;  
          
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());  
          
        // === 计算拓扑差异指标 ===  
        let current_node_types = count_node_types(&extracted_egraph);  
        let (topology_distance, node_type_diff) = if let (Some(ref prev_eg), Some(ref prev_rt), Some(ref prev_types)) =   
            (&prev_egraph, &prev_roots, &prev_node_types) {  
              
            // 使用选定的方法计算拓扑距离  
            let topo_dist = calculate_topology_distance(  
                topo_method,  
                prev_eg,  
                prev_rt,  
                &extracted_egraph,  
                &extracted_roots  
            );  
              
            // 计算节点类型分布差异  
            let diff = calculate_node_distribution_diff(prev_types, &current_node_types);  
              
            (Some(topo_dist), Some(diff))  
        } else {  
            (None, None)  
        };  

        // 4.3 检查是否改进  
        let extraction_improved = current_cost < best_cost;  
        if extraction_improved {  
            if best_cost == f64::MAX {  
                println!("{} 首次提取，成本: {:.2}", "✓".green(), current_cost);  
            } else {  
                let improv_msg = format!(  
                    "✓ 改进: {:.2}% ({:.2} -> {:.2})",  
                    (best_cost - current_cost) / best_cost * 100.0,  
                    best_cost,  
                    current_cost  
                );  
                println!("{}", improv_msg.green().bold());  
            }  
              
            // 保存当前最佳结果  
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
            best_egraph = extracted_egraph.clone();  
            best_roots = extracted_roots.clone();  
            best_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots) as f64;

            current_egraph = extracted_egraph.clone();  
            current_roots = extracted_roots.clone();  
              
            println!("使用提取后的 e-graph: {} 个节点, {} 个等价类",  
                current_egraph.total_size().to_string().purple(),  
                current_egraph.number_of_classes().to_string().purple()  
            );  
              
            // 更新历史记录(用于下一轮比较)  
            prev_node_types = Some(current_node_types);  
            prev_egraph = Some(extracted_egraph);  
            prev_roots = Some(extracted_roots);  
        } else {  
            let degen_msg = format!(  
                "✗ 退化: {:.2}% ({:.2} -> {:.2})",  
                (current_cost - best_cost) / best_cost * 100.0,  
                best_cost,  
                current_cost  
            );  
            println!("{}", degen_msg.red());  
        }  
          
        // === 记录本轮指标 ===  
        let iteration_total_time = iter_start_time.elapsed();  
          
        let metrics = IterationMetrics {  
            iteration: outer_iter,  
            egraph_classes_before: classes_before,  
            egraph_nodes_before: nodes_before,  
            egraph_classes_after: classes_after,  
            egraph_nodes_after: nodes_after,  
            growth_rate,  
            new_classes,  
            new_nodes,  
            complexity_after,  
            extracted_cost: current_cost,  
            extraction_improved,  
            topology_distance,  
            node_type_diff,  
            saturation_time,  
            extraction_time,  
            iteration_total_time,  
        };  
          
        metrics_history.push(metrics.clone());  
          
        // 输出本轮汇总  
        println!("\n{}", "=== 本轮指标汇总 ===".yellow());  
        println!("E-graph 增长: {:.2}x (复杂度: {:.2})",  
            growth_rate, complexity_after);  
        if let Some(dist) = topology_distance {  
            println!("拓扑变化: {:.1}%", dist * 100.0);  
        }  
        if let Some(sim) = node_type_diff {  
            println!("节点类型差异: {:.3}", sim);  
        }  
        println!("本轮总耗时: {}", format!("{:?}", iteration_total_time).blue());  
    }  
      
    // 5. 保存最终结果  
    println!("{}", "\n========== 保存最终结果 ==========".blue().bold());  
    println!("最佳ABC成本: {}", format!("{:.2}", best_cost).green().bold());  
    println!("最佳表达式深度: {}", format!("{:.2}", best_depth).green().bold());  
      
    let total_duration = total_start_time.elapsed();  
      
    // 6. 保存指标到文件  
    let csv_path = config.work_dir.join("iteration_metrics.csv");  
    let json_path = config.work_dir.join("iteration_metrics.json");  
      
    save_metrics_to_csv(&metrics_history, &csv_path)  
        .context("保存 CSV 指标失败")?;  
    save_metrics_to_json(&metrics_history, &json_path)  
        .context("保存 JSON 指标失败")?;  
      
    println!("指标已保存:");  
    println!("  CSV:  {:?}", csv_path);  
    println!("  JSON: {:?}", json_path);  
      
    // 7. 打印时间统计汇总表  
    println!("{}", "\n========== 性能统计汇总 ==========".yellow().bold());  
    println!("{:<20} | {:<20}", "阶段 (Stage)", "耗时 (Duration)");  
    println!("{:-<20}-+-{:-<20}", "", "");  
      
    println!("{:<20} | {}", "IO & 初始化", format!("{:?}", stats.io_time).cyan());  
    println!("{:<20} | {}", "逻辑重写 (Rewrite)", format!("{:?}", stats.rewrite_time).cyan());  
    println!("{:<20} | {}", "序列化 (Serialize)", format!("{:?}", stats.serialize_time).cyan());  
    println!("{:<20} | {}", "提取求解 (Extract)", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "图重建 (Rebuild)", format!("{:?}", stats.rebuild_time).cyan());  
    println!("{:-<20}-+-{:-<20}", "", "");  
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());  
      
    // 8. 打印关键指标趋势  
    print_metrics_trends(&metrics_history);  
      
    println!("{}", "\n迭代式重写-提取流程完成 (带性能分析)".green());  
    Ok(())  
}
// -----------------------------------------------------------------
// -                          统计结构体                           -
// -----------------------------------------------------------------

/// 饱和结果    
struct SaturatedResult {
    egraph: egg::EGraph<Prop, ()>,
    roots: Vec<Id>,
}

/// 用于返回提取阶段的细分时间
struct ExtractionTiming {
    serialize: Duration,
    extract: Duration,
    rebuild: Duration,
}

/// 用于全局统计的总时间
#[derive(Default, Debug)]
struct RewriteStats {
    io_time: Duration,
    rewrite_time: Duration,
    serialize_time: Duration,
    extract_time: Duration,
    rebuild_time: Duration,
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
    sat_json: &str,  
    eqn_path: &str,  
) -> ExtractionResult {
    extractor.extract_par(
        egraph,
        root_eclasses,
        cost_function,
        random_prob,
        num_samples,
        total_iters,  
        sat_json,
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

pub struct IterativeRewriteConfig {
    pub input_eqn: PathBuf,
    pub work_dir: PathBuf,
    pub outer_iterations: usize,
    pub saturate_times: usize,
    pub node_limit: usize,
    pub time_limit: Duration,
    pub rewrite_mode: String,
    pub extract_mode: String,
    pub parallel_ann_num: usize,
    pub ann_iterations: usize,
    pub temperature_ratio: f64,
    pub use_subgraph: bool,
    pub num_subgraphs: usize,
}

// -----------------------------------------------------------------
// -                          主迭代重写函数                          -
// -----------------------------------------------------------------
pub fn run_iterative_rewrite(config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // 初始化统计信息的结构体

    // 0. 创建并清理工作目录  
    println!("{} {:?}", "准备工作目录:".cyan(), config.work_dir);  
      
    if config.work_dir.exists() {  
        std::fs::remove_dir_all(&config.work_dir)  
            .context("清理旧工作目录失败")?;  
    }  
      
    std::fs::create_dir_all(&config.work_dir)  
        .context("创建工作目录失败")?;  
      
    println!("{} {:?}", "工作目录已准备:".cyan(), config.work_dir);  

    println!("{} {:?}", "读取初始 EQN 文件:".cyan(), config.input_eqn);    
        
    // 1. 读取初始电路
    let io_start = Instant::now();
    let circuit0_opt_path = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path)
        .context("复制初始 EQN 文件失败")?;

    let (mut current_egraph, root_ids) = read_eqn_to_egraph(&circuit0_opt_path)    
        .context("读取 EQN 文件失败")?;    
    
    let mut current_roots: Vec<Id> = root_ids.iter().map(|&id| Id::from(id)).collect();    
    
    stats.io_time = io_start.elapsed(); // 记录 IO 时间
    println!("初始文件加载耗时: {}", format!("{:?}", stats.io_time).yellow());

    // 2. 生成重写规则    
    let rules = make_rules();    
    println!("加载了 {} 条重写规则", rules.len().to_string().yellow());    
        
    // 3. 初始化最佳成本    
    let mut best_cost = f64::MAX;    
    let mut best_egraph = current_egraph.clone();    
    let mut best_roots = current_roots.clone();    
        
    // 4. 迭代循环    
    for outer_iter in 0..config.outer_iterations {    
        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    
            
        // 4.1 饱和阶段    
        println!("{}", "开始饱和阶段...".cyan());    
        
        // 注意：这里 saturate 函数现在返回 (SaturatedResult, Duration)
        let (saturated, rewrite_dur) = if config.use_subgraph {    
            saturate_with_subgraph(&current_egraph, &current_roots, &rules, &config)?    
        } else {    
            saturate_full_circuit(&current_egraph, &current_roots, &rules, &config)?    
        };    
        
        stats.rewrite_time += rewrite_dur; // 累加重写时间

        println!("饱和完成:\n  饱和前: {} 个节点, {} 个等价类\n  饱和后: {} 个节点, {} 个等价类",      
            current_egraph.total_size().to_string().purple(),      
            current_egraph.number_of_classes().to_string().purple(),    
            saturated.egraph.total_size().to_string().purple(),      
            saturated.egraph.number_of_classes().to_string().purple()    
        );    
            
        // 4.2 提取阶段 
        println!("{}", "开始提取阶段...".cyan());    
        
        // 注意：这里 extract 函数现在返回 (EGraph, Vec<Id>, f64, ExtractionTiming)
        let (extracted_egraph, extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &config,    
        )?;    

        // 累加各个阶段的时间
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.rebuild_time += extract_timing.rebuild;
            
        println!("提取完成，成本: {}", format!("{:.2}", current_cost).yellow());    
            
        // 4.3 检查是否改进    
        if current_cost < best_cost { 
            if best_cost == f64::MAX {
                println!("{} 首次提取，成本: {:.2}", "✓".green(), current_cost);
            } else {        
                let improv_msg = format!(
                    "✓ 改进: {:.2}% ({:.2} -> {:.2})",      
                    (best_cost - current_cost) / best_cost * 100.0,    
                    best_cost,    
                    current_cost    
                );
                println!("{}", improv_msg.green().bold());    
            }
            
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
            best_egraph = extracted_egraph.clone();  
            best_roots = extracted_roots.clone();  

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
        
    // 5. 保存最终结果    
    println!("{}", "\n========== 保存最终结果 ==========".blue().bold());    
    println!("最佳成本: {}", format!("{:.2}", best_cost).green().bold());
    
    let total_duration = total_start_time.elapsed();

    // 6. 打印时间统计汇总表
    println!("{}", "\n========== 性能统计汇总 ==========".yellow().bold());
    println!("{:<20} | {:<20}", "阶段 (Stage)", "耗时 (Duration)");
    println!("{:-<20}-+-{:-<20}", "", ""); // 分隔线
    
    println!("{:<20} | {}", "IO & 初始化", format!("{:?}", stats.io_time).cyan());
    println!("{:<20} | {}", "逻辑重写 (Rewrite)", format!("{:?}", stats.rewrite_time).cyan());
    println!("{:<20} | {}", "序列化 (Serialize)", format!("{:?}", stats.serialize_time).cyan());
    println!("{:<20} | {}", "提取求解 (Extract)", format!("{:?}", stats.extract_time).cyan());
    println!("{:<20} | {}", "图重建 (Rebuild)", format!("{:?}", stats.rebuild_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", ""); // 分隔线
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());

    println!("{}", "\n迭代式重写-提取流程完成".green());    
    Ok(())    
}

// -----------------------------------------------------------------
// -                          饱和阶段函数                          -
// -----------------------------------------------------------------

// 修改返回类型: Result<SaturatedResult> -> Result<(SaturatedResult, Duration)>
fn saturate_full_circuit(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration)> {
    let mut runner = ModifiedRunner::default()
        .with_explanations_enabled()
        .with_egraph(egraph.clone())
        .with_time_limit(config.time_limit)
        .with_iter_limit(config.saturate_times)
        .with_node_limit(config.node_limit);

    runner.roots = roots.to_vec();
    
    // [统计] 重写时间
    let rewrite_start = Instant::now();
    let runner_result = runner.run(rules);
    let rewrite_time = rewrite_start.elapsed();
    
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());

    let stop_reason = format!("{:?}", runner_result.stop_reason);
    println!("  >> 重写停止原因: {}", stop_reason.dimmed());

    Ok((SaturatedResult {
        egraph: runner_result.egraph,
        roots: runner_result.roots,
    }, rewrite_time))
}

fn saturate_with_subgraph(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration)> {
    warn!("{}", "子图模式暂未实现，回退到全图模式".yellow());
    saturate_full_circuit(egraph, roots, rules, config)
}

// -----------------------------------------------------------------
// -                          萃取阶段函数                          -
// -----------------------------------------------------------------
fn extract_best_circuit(  
    egraph: &egg::EGraph<Prop, ()>,  
    roots: &[Id],  
    config: &IterativeRewriteConfig,  
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, f64, ExtractionTiming)> {  
    info!("开始提取阶段，使用算法: {}", config.extract_mode);  
      
    // 1. 序列化 E-graph  
    let (serialized_egraph, root_eclasses, cost_string, serialize_time) =  
        serialize_egraph_with_costs(egraph, roots)?;  
      
    // 2. 执行提取  
    let (extraction_result, extract_time) =  
        perform_extraction(config, &serialized_egraph, &root_eclasses, &cost_string)?;  
      
    // 3. 提取成本  
    let cost = extraction_result.abc_cost.unwrap_or_else(|| {  
        warn!("{}", "提取结果缺少 ABC 成本，使用节点数量作为替代".yellow());  
        extraction_result.choices.len() as f64  
    });
    info!("提取完成，成本: {:.2}", cost);  
      
    // 4. 重建 E-graph  
    let (extracted_egraph, extracted_roots, rebuild_time) =  
        rebuild_egraph(&extraction_result, &serialized_egraph, &root_eclasses)?;  
      
    // 5. 打包时间数据  
    let timing = ExtractionTiming {  
        serialize: serialize_time,  
        extract: extract_time,  
        rebuild: rebuild_time,  
    };  
      
    Ok((extracted_egraph, extracted_roots, cost, timing))  
}

/// 将 E-graph 序列化并设置节点成本  
fn serialize_egraph_with_costs(  
    egraph: &egg::EGraph<Prop, ()>,  
    roots: &[Id],  
) -> Result<(egraph_serialize::EGraph, Vec<ClassId>, String, Duration)> {  
    let start = Instant::now();  
      
    let root_eclasses: Vec<ClassId> = roots  
        .iter()  
        .map(|id| ClassId::from(format!("{}", id)))  
        .collect();  
      
    let mut serialized_egraph = egg_to_serialized_egraph(egraph);  
    serialized_egraph.root_eclasses = root_eclasses.clone();  
      
    // 设置节点成本  
    for node in serialized_egraph.nodes.values_mut() {  
        node.cost = match node.op.as_str() {  
            "+" => Cost::new(3.0).unwrap(),  
            "!" => Cost::new(2.0).unwrap(),  
            "*" => Cost::new(4.0).unwrap(),  
            _ => node.cost,  
        };  
    }  
      
    let cost_string = serde_json::to_string(&serialized_egraph)?;  
    let duration = start.elapsed();  
      
    println!("  >> [统计] 序列化转化耗时: {}", format!("{:?}", duration).yellow());  
      
    Ok((serialized_egraph, root_eclasses, cost_string, duration))  
}

/// 根据配置选择并执行提取算法  
fn perform_extraction(  
    config: &IterativeRewriteConfig,  
    serialized_egraph: &egraph_serialize::EGraph,  
    root_eclasses: &[ClassId],  
    cost_string: &str,  
) -> Result<(ExtractionResult, Duration)> {  
    let cost_function: Arc<str> = Arc::from(config.rewrite_mode.as_str());  
    let start = Instant::now();  
      
    let result = match config.extract_mode.as_str() {  
        "random-sim-ann-based-faster-bottom-up-fast-par" => {  
            // 模拟退火提取器  
            let extractor: Arc<dyn Extractor + Send + Sync> = Arc::new(  
                FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(  
                    FasterBottomUpExtractorRandomIncremental,  
                    config.work_dir.clone(),  
                )  
            );  
              
            let example_eqn_path = config.work_dir.join("circuit0_opt.eqn");  
            extract_result_par(  
                &extractor,  
                serialized_egraph,  
                root_eclasses,  
                &cost_function,  
                config.temperature_ratio,  
                config.parallel_ann_num as u32,  
                config.ann_iterations,  
                cost_string,  
                example_eqn_path.to_str().unwrap(),  
            )  
        }  
        "faster-bottom-up" => {  
            let extractor: Box<dyn Extractor> = Box::new(FasterGreedyDagExtractor);  // 显式类型标注  
            let mut extraction_result = extract_result(  
                &extractor,  
                serialized_egraph,  
                root_eclasses,  
                &cost_function,  
            );  

            // 计算 DAG 成本并设置 dag_cost_json  
            let (dag_cost, dag_cost_extraction_result) = extraction_result  
                .calculate_dag_cost_with_extraction_result(serialized_egraph, root_eclasses);  
            extraction_result.dag_cost_json = Some(  
                serde_json::to_string_pretty(&dag_cost_extraction_result)  
                    .map_err(|e| anyhow::anyhow!("Failed to serialize dag_cost_json: {}", e))?  
            );
            
            // 保存 EQN 和 Verilog 文件  
            let example_eqn_path = config.work_dir.join("circuit0_opt.eqn");  
            let prefix_path = example_eqn_path.to_str().unwrap();  
            
            match build_eqns_pipeline(  
                vec![extraction_result.clone()],  
                cost_string,  
                prefix_path,  
                false,  
                false,  
            ) {  
                Ok(pipeline_out) => {  
                    if let Some((_, eqn_content)) = pipeline_out.first() {  
                        // 保存 EQN 文件  
                        let eqn_path = config.work_dir.join("rewrite_result.eqn");  
                        if let Err(e) = std::fs::write(&eqn_path, eqn_content) {  
                            eprintln!("❌ Failed to save EQN: {}", e);  
                        } else {  
                            println!("✓ Best EQN saved to: {}", eqn_path.display());  
                        }  
                        
                        // 调用 ABC 生成 Verilog  
                        match call_abc_external(eqn_content, config.work_dir.clone()) {  
                            Ok((delay, v_file)) => {  
                                let v_path = config.work_dir.join("rewrite_result.v");  
                                if let Ok(v_content) = std::fs::read_to_string(&v_file) {  
                                    if let Err(e) = std::fs::write(&v_path, v_content) {  
                                        eprintln!("❌ Failed to save Verilog: {}", e);  
                                    } else {  
                                        println!("✓ Best Verilog netlist saved to: {}", v_path.display());  
                                    }  
                                }  
                                
                                // 关键: 设置 abc_cost 和 best_eqn,与模拟退火保持一致  
                                extraction_result.abc_cost = Some(delay as f64);  
                                extraction_result.best_eqn = Some(eqn_content.clone());  
                            }  
                            Err(e) => {  
                                eprintln!("⚠️ ABC synthesis failed: {}", e);  
                            }  
                        }  
                    }  
                }  
                Err(e) => {  
                    eprintln!("⚠️ EQN pipeline failed: {}", e);  
                }  
            }  
            
            extraction_result  
        } 
        _ => {  
            return Err(anyhow::anyhow!("不支持的提取模式: {}", config.extract_mode));  
        }  
    };  
      
    let duration = start.elapsed();  
    println!("  >> [统计] 提取求解耗时: {}", format!("{:?}", duration).yellow());  
      
    Ok((result, duration))  
}  

/// 从提取结果重建 E-graph  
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

fn read_eqn_to_egraph(eqn_path: &PathBuf) -> Result<(egg::EGraph<Prop, ()>, Vec<usize>)> {  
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
  
fn parse_node_to_prop(op: &str, children: &[Id]) -> Result<Prop> {  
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


