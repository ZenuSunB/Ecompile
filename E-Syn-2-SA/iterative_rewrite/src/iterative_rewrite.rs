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
use indexmap::IndexMap; 

// 从 e-rewriter 导入
use e_rewriter::utils::language::make_rules;
use e_rewriter::utils::language::Prop;
use e_rewriter::utils::preprocess::{
    egg_to_serialized_egraph, preprocess_file_concat, preprocess_file_order, process_file,
    process_json_prop, process_json_prop_cost,
};
use e_rewriter::utils::runner_modified::Runner as ModifiedRunner;
use e_rewriter::utils::runner_modified::Report as Report;

// 从 extraction-gym 导入
use extraction_gym::extract::circuit_conversion::extraction_result_to_eqn;
use extraction_gym::extract::faster_bottom_up::{
    FasterBottomUpExtractorRandomIncremental, FasterBottomUpFastSimulatedAnnealingExtractorParallel,
};
use extraction_gym::extract::ExtractionResult;
use extraction_gym::extract::Extractor;
use extraction_gym::extract::faster_greedy_dag::FasterGreedyDagExtractor;  
use extraction_gym::extract::fastest_delay_greedy::FastestDelayGreedyExtractor;  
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
    synthesis_time: Duration, 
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
          
        // 通过索引获取 EClass  
        let class = &egraph[id];  
        let mut min_depth = usize::MAX;  
          
        // 遍历该 E-class 的所有节点  
        for node in &class.nodes {  
            // 使用 node.children() 获取子节点  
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

    // 1.1 读取reference电路，并序列化（可选）
    println!("{} {:?}", "读取参考 EQN 文件:".cyan(), config.ref_eqn);
    let (ref_egraph, ref_root_ids) = read_eqn_to_egraph(&config.ref_eqn).context("读取参考 EQN 文件失败")?;
    let ref_roots: Vec<Id> = ref_root_ids.iter().map(|&id| Id::from(id)).collect();
    let (serialized_ref_egraph, ref_root_eclasses, ref_cost_string, ref_serialize_time) = serialize_egraph_with_costs(&ref_egraph, &ref_roots)?;  
    println!("参考电路序列化完成，耗时: {}", format!("{:?}", ref_serialize_time).yellow());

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
          
        let (saturated, rewrite_dur, rewrite_report) = if config.use_subgraph {  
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
          
        // 包含性检查
        println!("{}", "估算重写距离".cyan());  
        calculate_graph_overlap(&outer_iter, &config, &saturated.egraph, &saturated.roots, &serialized_ref_egraph, &ref_root_eclasses)?;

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
        stats.synthesis_time += extract_timing.synthesis;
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
            synthesis_time: extract_timing.synthesis,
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
      
    // 6. 打印时间统计汇总表    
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
    synthesis: Duration,
    rebuild: Duration,
}
/// 用于全局统计的总时间
#[derive(Default, Debug, Serialize)]
struct RewriteStats {
    io_time: Duration,
    rewrite_time: Duration,
    serialize_time: Duration,
    extract_time: Duration,
    synthesis_time: Duration,
    rebuild_time: Duration,
}
/// 用于profile存储csv的结构体
#[derive(Debug, Serialize)]
struct RewriteProfileRecord {
    pub sat_egraph_nodes: usize,
    pub sat_egraph_classes: usize,
    pub saturation_iteration: usize,
    pub saturation_search_time_ms: u128,
    pub saturation_apply_time_ms: u128,
    pub saturation_rebuild_time_ms: u128,
    pub saturation_time_ms: u128,
    // saturation_rules记录了一个饱和过程中的各个规则的应用时间，是一个字典
    pub saturation_rules: IndexMap<Symbol, f64>,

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
    pub node_limit_ratio: usize,
    pub time_limit: Duration,
    pub rewrite_mode: String,
    pub extract_mode: String,
    pub parallel_ann_num: usize,
    pub ann_iterations: usize,
    pub temperature_ratio: f64,
    pub use_subgraph: bool,
    pub num_subgraphs: usize,
    pub profile: bool,
    pub topo_method: TopologyDistanceMethod,
    pub ref_eqn: PathBuf,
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
    let mut best_depth = f64::MAX;  
    let mut profile_records = Vec::<RewriteProfileRecord>::new();

    // 4. 迭代循环    
    for outer_iter in 0..config.outer_iterations {    
        profile_records.push(RewriteProfileRecord::default()); // 为每轮迭代初始化一个记录

        let iter_start_time = Instant::now();
        let header = format!("\n========== 外层迭代 {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    
            
        // 4.1 饱和阶段    
        println!("{}", "开始饱和阶段...".cyan());    
        
        // 注意：这里 saturate 函数现在返回 (SaturatedResult, Duration, Report)
        let (saturated, rewrite_dur, rewrite_report) = if config.use_subgraph {    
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
            best_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots) as f64;
            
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
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & 初始化", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "逻辑重写 (Rewrite)", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "序列化 (Serialize)", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "提取求解 (Extract)", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "综合 (Synthesis)", format!("{:?}", stats.synthesis_time).cyan());  // 新增这行  
    println!("{:<20} | {}", "图重建 (Rebuild)", format!("{:?}", stats.rebuild_time).cyan());    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "总运行时间", format!("{:?}", total_duration).green().bold());
    // 6.1 将stats保存为csv文件，使用时间戳命名
    save_profile_records(&profile_records, &config.work_dir).context("保存 Profile 记录失败")?;

    println!("{}", "\n迭代式重写-提取流程完成".green());    
    Ok(())    
}

fn save_profile_records(  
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
        wtr.write_record(&row).context("写入 Profile CSV 记录失败")?;  
    }
    wtr.flush().context("刷新 Profile CSV 文件失败")?;  
    println!("Profile 数据已保存到: {:?}", profile_csv_path);  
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
) -> Result<(SaturatedResult, Duration, Report)> {
    // 设置饱和后的节点数量最多为饱和前的config.node_limit 倍 和 node_limit 的最小值
    let node_number_before = egraph.total_size();
    let mut real_node_limit = std::cmp::min(
        node_number_before * config.node_limit_ratio,
        config.node_limit,
    );

    let mut runner = ModifiedRunner::default()
        .with_explanations_enabled()
        .with_egraph(egraph.clone())
        .with_time_limit(config.time_limit)
        .with_iter_limit(config.saturate_times)
        .with_node_limit(real_node_limit);

    runner.roots = roots.to_vec();
    // [统计] 重写时间
    let rewrite_start = Instant::now();
    let runner_result = runner.run(rules);
    let rewrite_time = rewrite_start.elapsed();
    
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());

    let stop_reason = format!("{:?}", runner_result.stop_reason);
    println!("  >> 重写停止原因: {}", stop_reason.dimmed());
    let report = runner_result.report();  
    Ok((SaturatedResult {
        egraph: runner_result.egraph,
        roots: runner_result.roots,
    }, rewrite_time, report))
}

fn saturate_with_subgraph(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration, Report)> {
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
    let (extraction_result, extract_time, synthesis_time) =    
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
        synthesis: synthesis_time, 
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
) -> Result<(ExtractionResult, Duration, Duration)> {  
    let cost_function: Arc<str> = Arc::from(config.rewrite_mode.as_str());  
    let result = match config.extract_mode.as_str() {  
        "random-sim-ann-based-faster-bottom-up-fast-par" => {    
            let extractor: Arc<dyn Extractor + Send + Sync> = Arc::new(    
                FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(    
                    FasterBottomUpExtractorRandomIncremental,    
                    config.work_dir.clone(),    
                )    
            );    
                
            let example_eqn_path = config.work_dir.join("circuit0_opt.eqn");  
            let start = Instant::now();  
            let result = extract_result_par(    
                &extractor,    
                serialized_egraph,    
                root_eclasses,    
                &cost_function,    
                config.temperature_ratio,    
                config.parallel_ann_num as u32,    
                config.ann_iterations,    
                cost_string,    
                example_eqn_path.to_str().unwrap(),    
            );  
            let duration = start.elapsed();  
            
            (result, duration, Duration::ZERO)  // 模拟退火不单独统计综合时间  
        }
        "faster-bottom-up" => {    
            let extractor: Box<dyn Extractor> = Box::new(FasterGreedyDagExtractor);  
            
            // 提取阶段计时  
            let extract_start = Instant::now();  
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
            let extract_duration = extract_start.elapsed();  // 提取时间  
            
            // 综合阶段计时  
            let synthesis_start = Instant::now();  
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
                        let eqn_path = config.work_dir.join("rewrite_result.eqn");    
                        if let Err(e) = std::fs::write(&eqn_path, eqn_content) {    
                            eprintln!("❌ Failed to save EQN: {}", e);    
                        } else {    
                            println!("✓ Best EQN saved to: {}", eqn_path.display());    
                        }    
                        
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
            let synthesis_duration = synthesis_start.elapsed();  // 综合时间  
            
            (extraction_result, extract_duration, synthesis_duration)  
        }
        "fastest-greedy-delay" => {    
            let extractor: Box<dyn Extractor> = Box::new(FastestDelayGreedyExtractor);  
            
            // 提取阶段计时  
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
            
            // 综合阶段计时  
            let synthesis_start = Instant::now();  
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
                        let eqn_path = config.work_dir.join("rewrite_result.eqn");    
                        if let Err(e) = std::fs::write(&eqn_path, eqn_content) {    
                            eprintln!("❌ Failed to save EQN: {}", e);    
                        } else {    
                            println!("✓ Best EQN saved to: {}", eqn_path.display());    
                        }    
                        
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
            let synthesis_duration = synthesis_start.elapsed();  
            
            (extraction_result, extract_duration, synthesis_duration)  
        }
        _ => {  
            return Err(anyhow::anyhow!("不支持的提取模式: {}", config.extract_mode));  
        }  
    };  
      
    let (result, extract_time, synthesis_time) = result;  
    println!("  >> [统计] 提取求解耗时: {}", format!("{:?}", extract_time).yellow());  
    println!("  >> [统计] 综合耗时: {}", format!("{:?}", synthesis_time).yellow());  
    Ok((result, extract_time, synthesis_time))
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


// -----------------------------------------------------------------
// -                          包含性检查函数                        -
// -----------------------------------------------------------------
fn calculate_graph_overlap(  
    counter: &usize,
    config: &IterativeRewriteConfig,
    current_egraph: &egg::EGraph<Prop, ()>,  
    current_roots: &[Id],  
    serialized_ref_egraph: &egraph_serialize::EGraph,  
    ref_root_eclasses: &[ClassId],  
) -> Result<OverlapResult> {  
    use std::collections::{HashMap, HashSet};  
    use egraph_serialize::{ClassId, NodeId};  
      
    // 1. 克隆当前 E-graph  
    let mut test_egraph = current_egraph.clone();  

    // 2. 记录原始图的所有 canonical IDs（在添加参考图之前）  
    let mut original_canonical_ids: HashSet<Id> = HashSet::new();  
    for class in test_egraph.classes() {  
        original_canonical_ids.insert(test_egraph.find(class.id));  
    }  
      
    let nodes_before = test_egraph.total_size();  
    let classes_before = test_egraph.number_of_classes();  
      
    // 3. 建立 ID 映射并添加参考图节点  
    let mut class_id_map: HashMap<ClassId, Id> = HashMap::new();  
      
    // 递归添加节点  
    fn add_serialized_node(  
        node_id: &NodeId,  
        serialized_egraph: &egraph_serialize::EGraph,  
        target_egraph: &mut egg::EGraph<Prop, ()>,  
        class_id_map: &mut HashMap<ClassId, Id>,  
    ) -> Result<Id> {  
        let node = &serialized_egraph[node_id];  
        let class_id = &node.eclass;  
          
        if let Some(&existing_id) = class_id_map.get(class_id) {  
            return Ok(existing_id);  
        }  
          
        let mut child_ids = Vec::new();  
        for child_node_id in &node.children {  
            let child_id = add_serialized_node(  
                child_node_id,  
                serialized_egraph,  
                target_egraph,  
                class_id_map,  
            )?;  
            child_ids.push(child_id);  
        }  
          
        let prop_node = parse_node_to_prop(&node.op, &child_ids)?;  
        let new_id = target_egraph.add(prop_node);  
        class_id_map.insert(class_id.clone(), new_id);  
          
        Ok(new_id)  
    }  
      
    // 添加所有参考图的根节点  
    for root_class_id in ref_root_eclasses {  
        if let Some(class) = serialized_ref_egraph.classes().get(root_class_id) {  
            if let Some(first_node_id) = class.nodes.first() {  
                add_serialized_node(  
                    first_node_id,  
                    serialized_ref_egraph,  
                    &mut test_egraph,  
                    &mut class_id_map,  
                )?;  
            }  
        }  
    }  
      
    let nodes_after_add = test_egraph.total_size();  
    let classes_after_add = test_egraph.number_of_classes();  
      
    // 4. 调用 rebuild() 触发合并  
    test_egraph.rebuild();  
      
    let nodes_after_rebuild = test_egraph.total_size();  
    let classes_after_rebuild = test_egraph.number_of_classes();  
    let merged_classes = classes_after_add.saturating_sub(classes_after_rebuild);  
      
    // 5. 统计节点重合情况  
    let ref_node_ids: HashSet<Id> = class_id_map.values().cloned().collect();  
    let total_ref_nodes = class_id_map.len();  
      
    let mut ref_nodes_merged = 0;  
    for (ref_class_id, &current_id) in &class_id_map {  
        let current_canonical = test_egraph.find(current_id);  
          
        // 双重检测：检查是否在原始集合中，或者不在参考图节点集合中  
        if original_canonical_ids.contains(&current_canonical)   
            || !ref_node_ids.contains(&current_canonical) {  
            ref_nodes_merged += 1;  
        }  
    }  
      
    let overlap_percentage = (ref_nodes_merged as f64 / total_ref_nodes as f64) * 100.0;  
      
    // 6. 输出详细统计  
    println!("{}", "图重合分析（仅合并，无迭代重写）".cyan());  
    println!("  当前图（合并前）: {} 个节点, {} 个等价类",   
        nodes_before.to_string().purple(),  
        classes_before.to_string().purple()  
    );  
    println!("  参考图: {} 个节点, {} 个等价类",   
        total_ref_nodes.to_string().yellow(),  
        serialized_ref_egraph.classes().len().to_string().yellow()  
    );  
    println!("  添加参考图后: {} 个节点 (+{}), {} 个等价类",  
        nodes_after_add.to_string().blue(),  
        (nodes_after_add - nodes_before).to_string().blue(),  
        classes_after_add.to_string().blue()  
    );  
    println!("  rebuild 后: {} 个节点, {} 个等价类 (-{} 类被合并)",  
        nodes_after_rebuild.to_string().green(),  
        classes_after_rebuild.to_string().green(),  
        merged_classes.to_string().green()  
    );  
    println!("  → 参考图节点重合: {}/{} ({:.1}%)",  
        ref_nodes_merged.to_string().green(),  
        total_ref_nodes.to_string().yellow(),  
        overlap_percentage  
    );  
    // 7. 输出ref电子图的节点信息（逐个节点打印）  
    println!("\n{}", "=== 生成参考图可视化 ===".cyan());  
    
    // 构建 DOT 格式字符串  
    let mut dot_output = String::from("digraph ref_graph {\n");  
    dot_output.push_str("  rankdir=TB;\n");  
    dot_output.push_str("  node [shape=box, style=filled];\n\n");  
    
    // 遍历所有节点，添加节点定义  
    for (node_id, node) in &serialized_ref_egraph.nodes {  
        let ref_class_id = &node.eclass;  
        
        // 检查这个节点是否被吸收  
        let is_absorbed = if let Some(&current_id) = class_id_map.get(ref_class_id) {  
            let canonical = test_egraph.find(current_id);  
            original_canonical_ids.contains(&canonical) || !ref_node_ids.contains(&canonical)  
        } else {  
            false  
        };  
        
        // 根据吸收状态选择颜色  
        let color = if is_absorbed { "lightgreen" } else { "lightcoral" };  
        
        // 添加节点定义  
        let label = &node.op;  
        dot_output.push_str(&format!(  
            "  \"{}\" [label=\"{}\", fillcolor=\"{}\"];\n",  
            node_id, label, color  
        ));  
    }  
    
    // 添加边  
    dot_output.push_str("\n");  
    for (node_id, node) in &serialized_ref_egraph.nodes {  
        for child_id in &node.children {  
            dot_output.push_str(&format!(  
                "  \"{}\" -> \"{}\";\n",  
                node_id, child_id  
            ));  
        }  
    }  
    
    // 标记根节点  
    dot_output.push_str("\n  // 根节点用粗边框标记\n");  
    for root_class_id in ref_root_eclasses {  
        if let Some(class) = serialized_ref_egraph.classes().get(root_class_id) {  
            if let Some(first_node_id) = class.nodes.first() {  
                dot_output.push_str(&format!(  
                    "  \"{}\" [penwidth=3];\n",  
                    first_node_id  
                ));  
            }  
        }  
    }  
    
    dot_output.push_str("}\n");  
    
    // 保存到文件  
    let dot_path = config.work_dir.join(format!("ref_graph_overlap_{}.dot", counter));  
    std::fs::write(&dot_path, &dot_output)?;  
    println!("  ✓ DOT 文件已保存: {}", dot_path.display());  
    
    // 如果安装了 Graphviz，生成 SVG  
    if let Ok(_) = std::process::Command::new("dot")  
        .arg("-Tsvg")  
        .arg(&dot_path)  
        .arg("-o")  
        .arg(config.work_dir.join(format!("ref_graph_overlap_{}.svg", counter)))  
        .status()  
    {  
        println!("  ✓ SVG 文件已生成: {}",   
            config.work_dir.join(format!("ref_graph_overlap_{}.svg", counter)).display()  
        );  
    } else {  
        println!("  ⚠ 未安装 Graphviz，跳过 SVG 生成");  
    }  
    
    // 统计信息  
    println!("\n=== 节点吸收统计 ===");  
    let absorbed_count = serialized_ref_egraph.nodes.iter()  
        .filter(|(node_id, node)| {  
            let ref_class_id = &node.eclass;  
            if let Some(&current_id) = class_id_map.get(ref_class_id) {  
                let canonical = test_egraph.find(current_id);  
                original_canonical_ids.contains(&canonical) || !ref_node_ids.contains(&canonical)  
            } else {  
                false  
            }  
        })  
        .count();  
    
    println!("  已被吸收: {}/{} ({:.1}%)",   
        absorbed_count,   
        serialized_ref_egraph.nodes.len(),  
        (absorbed_count as f64 / serialized_ref_egraph.nodes.len() as f64) * 100.0  
    );  
    println!("  未被吸收: {}/{} ({:.1}%)",   
        serialized_ref_egraph.nodes.len() - absorbed_count,  
        serialized_ref_egraph.nodes.len(),  
        ((serialized_ref_egraph.nodes.len() - absorbed_count) as f64 / serialized_ref_egraph.nodes.len() as f64) * 100.0  
    );
        
    Ok(OverlapResult {  
        total_ref_nodes,  
        merged_ref_nodes: ref_nodes_merged,  
        overlap_percentage,  
        merged_classes,  
    })  
}  
  
#[derive(Debug)]  
struct OverlapResult {  
    total_ref_nodes: usize,  
    merged_ref_nodes: usize,  
    overlap_percentage: f64,  
    merged_classes: usize,  
}