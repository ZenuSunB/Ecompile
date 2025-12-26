use anyhow::Result;
use colored::*;
use egg::*;
use log::{info, warn};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use serde::{Serialize};  
use indexmap::IndexMap; 
// 从 e-rewriter 导入
use e_rewriter::utils::language::Prop;
use e_rewriter::utils::preprocess::{
    preprocess_file_concat, preprocess_file_order, 
    process_file, process_file_with_po_mapping, 
    process_file_with_po_mapping_full,
    process_file_with_anchor_mapping_full,
    process_json_prop,
};
use e_rewriter::utils::runner_modified::Report as Report;
use extraction_gym::extract::Extractor;
// 从 extraction-gym 导入
use extraction_gym::extract::ExtractionResult;

// 从 egraph_serialize 导入
use egraph_serialize::*;

use crate::utils::cost_model::CostAgent;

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
    pub cost_model_time: Duration,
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

    // 
    pub cost_agent: CostAgent,
}
impl Default for IterativeRewriteConfig { 
    fn default() -> Self {
        IterativeRewriteConfig {
            input_eqn: PathBuf::new(),
            work_dir: PathBuf::new(),
            outer_iterations: 10,
            saturate_times: 5,
            node_limit: 100000,
            node_limit_ratio: 10,
            time_limit: Duration::from_secs(3600),
            rewrite_mode: "default".to_string(),
            extract_mode: "fastest_delay_greedy".to_string(),
            parallel_ann_num: 4,
            ann_iterations: 1000,
            temperature_ratio: 0.95,
            delay_weight: 1.0,
            use_subgraph: false,
            num_subgraphs: 10,
            subgraph_w: 5,
            subgraph_d: 5,
            subgraph_m: 3,
            subgraph_f: 2,
            profile: false,
            topo_method: TopologyDistanceMethod::SimpleNodeCount,
            ref_eqn: PathBuf::new(),
            merge_opt_efforts: 3,
            last_global_opt: true,
            temp_flag: false,
            cost_agent: CostAgent::default(),
        }
    }
}

// -----------------------------------------------------------------
// -                            辅助函数                            -
// -----------------------------------------------------------------
// 读取 EQN 并返回 E-graph 及根节点 ID 列表
pub fn read_eqn_to_egraph(eqn_path: &PathBuf) -> Result<(egg::EGraph<Prop, ()>, Vec<usize>)> {
    preprocess_file_concat(&eqn_path.to_string_lossy())?;
    preprocess_file_order(&eqn_path.to_string_lossy())?;
    let (root_id, _input_vec_id, _input_vec_symbol, _) = process_file_with_po_mapping_full(&eqn_path.to_string_lossy());
    let json_file = eqn_path.with_extension("eqn.json");
    let modified_json_file = process_json_prop(&json_file);
    let converted_json_data = std::fs::read_to_string(&modified_json_file)?;
    let mut egraph: egg::EGraph<Prop, ()> = serde_json::from_str(&converted_json_data)?;
    egraph.rebuild();
    let root_ids = vec![root_id.into()];
    Ok((egraph, root_ids))
}

// 读取 EQN 并返回 E-graph 及 PO 映射
pub fn read_eqn_to_egraph_with_po_mapping(
    eqn_path: &PathBuf,
) -> Result<(egg::EGraph<Prop, ()>, Vec<usize>, HashMap<String, Id>)> {
    preprocess_file_concat(&eqn_path.to_string_lossy())?;
    preprocess_file_order(&eqn_path.to_string_lossy())?;
    let (root_id, _input_vec_id, _input_vec_symbol, po_mapping) =
        process_file_with_po_mapping_full(&eqn_path.to_string_lossy());
    let json_file = eqn_path.with_extension("eqn.json");
    let modified_json_file = process_json_prop(&json_file);
    let converted_json_data = std::fs::read_to_string(&modified_json_file)?;
    let mut egraph: egg::EGraph<Prop, ()> = serde_json::from_str(&converted_json_data)?;
    egraph.rebuild();
    let root_ids = vec![root_id.into()];
    Ok((egraph, root_ids, po_mapping)) // 返回PO映射
}

// 读取 EQN 并返回 E-graph 及 Anchor 映射
pub fn read_eqn_to_egraph_with_anchor_mapping(
    eqn_path: &PathBuf,
) -> Result<(egg::EGraph<Prop, ()>, Vec<usize>, HashMap<String, Id>)> {
    preprocess_file_concat(&eqn_path.to_string_lossy())?;
    preprocess_file_order(&eqn_path.to_string_lossy())?;
    let (root_id, _input_vec_id, _input_vec_symbol, anchor_mapping) =
        process_file_with_anchor_mapping_full(&eqn_path.to_string_lossy());
    let json_file = eqn_path.with_extension("eqn.json");
    let modified_json_file = process_json_prop(&json_file);
    let converted_json_data = std::fs::read_to_string(&modified_json_file)?;
    let mut egraph: egg::EGraph<Prop, ()> = serde_json::from_str(&converted_json_data)?;
    egraph.rebuild();
    let root_ids = vec![root_id.into()];
    Ok((egraph, root_ids, anchor_mapping)) // 返回PO映射
}

/// 从提取结果重建 E-graph，并包含深度的一致性与扇出校验
pub fn rebuild_egraph(
    extraction_result: &ExtractionResult,
    serialized_egraph: &egraph_serialize::EGraph,
    root_eclasses: &[ClassId],
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, Duration)> {
    let start = Instant::now();
    // 1. 执行重建
    let (extracted_egraph, extracted_roots) =
        rebuild_egraph_from_extraction(extraction_result, serialized_egraph, root_eclasses)?;

    let duration = start.elapsed();

    println!(
        "  >> [统计] 图重建耗时: {}",
        format!("{:?}", duration).yellow()
    );

    info!(
        "重建 e-graph 完成，节点数: {}, 等价类数: {}",
        extracted_egraph.total_size(),
        extracted_egraph.number_of_classes()
    );

    Ok((extracted_egraph, extracted_roots, duration))
}

// 从提取结果重建 E-graph 的核心函数
pub fn rebuild_egraph_from_extraction(
    extraction_result: &extraction_gym::extract::ExtractionResult,
    serialized_egraph: &egraph_serialize::EGraph,
    root_eclasses: &[egraph_serialize::ClassId],
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>)> {
    use egraph_serialize::{ClassId, NodeId};
    use std::collections::HashMap;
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
            let chosen_child_node_id = extraction_result
                .choices
                .get(child_class_id)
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
        let chosen_root_node_id = extraction_result
            .choices
            .get(root_class_id)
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
    // new_egraph.rebuild();
    Ok((new_egraph, new_roots))
}

// 解析操作符和子节点以构建 Prop 节点
pub fn parse_node_to_prop(op: &str, children: &[Id]) -> Result<Prop> {
    use e_rewriter::utils::language::Prop;
    match op {
        "true" => Ok(Prop::Bool(true)),
        "false" => Ok(Prop::Bool(false)),
        "1" => Ok(Prop::Bool(true)),
        "0" => Ok(Prop::Bool(false)),
        "*" if children.len() == 2 => Ok(Prop::And([children[0], children[1]])),
        "!" if children.len() == 1 => Ok(Prop::Not(children[0])),
        "+" if children.len() == 2 => Ok(Prop::Or([children[0], children[1]])),
        "&" if children.len() == 2 => Ok(Prop::Concat([children[0], children[1]])),
        _ if children.is_empty() => Ok(Prop::Symbol(op.into())),
        _ => Err(anyhow::anyhow!(
            "Unknown operator: {} with {} children",
            op,
            children.len()
        )),
    }
}

/// 使用PO映射查找节点  
pub  fn find_po_by_mapping(po_mapping: &HashMap<String, Id>, name: &str) -> Option<Id> {
    po_mapping.get(name).copied()
}

// 使用名称查找叶子节点
pub fn find_leaf_by_name(egraph: &egg::EGraph<Prop, ()>, name: &str) -> Option<Id> {
    for class in egraph.classes() {
        for node in class.nodes.iter() {
            // 叶子节点是Symbol类型，没有子节点 [21-cite-0](#21-cite-0)
            if node.children().is_empty() && node.to_string().contains(name) {
                return Some(class.id);
            }
        }
    }
    None
}

pub fn calculate_path_unit_depth(egraph: &egg::EGraph<Prop, ()>, start: Id, end: Id) -> usize {
    use std::collections::HashMap;
    let mut memo: HashMap<Id, Option<usize>> = HashMap::new();

    fn dfs(
        egraph: &egg::EGraph<Prop, ()>,
        node: Id,
        start: Id,
        memo: &mut HashMap<Id, Option<usize>>,
    ) -> Option<usize> {
        // 1. 获取规范化的 ID，与现有函数一致 [7-cite-0](#7-cite-0)
        let canonical_id = egraph.find(node);

        // 2. 记忆化检查 [7-cite-1](#7-cite-1)
        if let Some(&cached) = memo.get(&canonical_id) {
            return cached;
        }

        // 如果到达起点
        if canonical_id == egraph.find(start) {
            memo.insert(canonical_id, Some(1));
            return Some(1);
        }

        // 使用索引操作符访问 e-class [7-cite-2](#7-cite-2)
        let class = &egraph[canonical_id];

        // 如果是叶子节点但不是起点，则不在路径上
        if class.nodes.iter().all(|n| n.children().is_empty()) {
            memo.insert(canonical_id, None);
            return None;
        }

        // 递归检查子节点，类似 calculate_egraph_unit_depth 的模式
        let mut max_depth = None;
        for node in class.nodes.iter() {
            for &child_id in node.children().iter() {
                if let Some(child_depth) = dfs(egraph, child_id, start, memo) {
                    let depth = child_depth + 1; // 当前层 + 1，与 calculate_egraph_unit_depth 一致 [7-cite-3](#7-cite-3)
                    max_depth = Some(max_depth.map_or(depth, |d: usize| d.max(depth)));
                }
            }
        }

        memo.insert(canonical_id, max_depth);
        max_depth
    }

    dfs(egraph, end, start, &mut memo).unwrap_or(0)
}

pub fn calculate_egraph_unit_depth(egraph: &egg::EGraph<Prop, ()>, roots: &[Id]) -> usize {
    let mut depths = HashMap::new();
    let mut max_overall_depth = 0;

    // 内部递归函数
    fn compute_depth(
        egraph: &egg::EGraph<Prop, ()>,
        id: Id,
        depths: &mut HashMap<Id, usize>,
    ) -> usize {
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

/// 预计算 Fanout 分布: Map<ChildId, [Count_*, Count_+, Count_!, Count_PI]>
fn compute_fanout_map(egraph: &egg::EGraph<Prop, ()>) -> HashMap<Id, Vec<usize>> {
    let mut fanout_map = HashMap::new();
    // 动态获取由 get_target_ops 定义的长度
    let num_types = CostAgent::get_target_ops().len(); 

    for class in egraph.classes() {
        for node in &class.nodes {
            let parent_op = match node {
                Prop::And(_) => "*",
                Prop::Or(_) => "+",
                Prop::Not(_) => "!",
                Prop::Symbol(s) if s.as_str().starts_with("pi") || s.as_str().starts_with("boundary") => "PI",
                _ => "default",
            };

            // 【关键修改】使用统一接口获取索引，而不是手动 match 0,1,2,3
            if let Some(type_idx) = CostAgent::get_op_index(parent_op) {
                for &child_id in node.children() {
                    let stats = fanout_map.entry(child_id).or_insert(vec![0; num_types]);
                    stats[type_idx] += 1;
                }
            }
        }
    }
    fanout_map
}

pub fn calculate_egraph_depth(
    egraph: &egg::EGraph<Prop, ()>, 
    roots: &[Id], 
    config: &IterativeRewriteConfig
) -> f64 {
    // 默认传入 true
    calculate_egraph_depth_with_mode(egraph, roots, config, true)
}

pub fn calculate_egraph_depth_with_mode(
    egraph: &egg::EGraph<Prop, ()>, 
    roots: &[Id], 
    config: &IterativeRewriteConfig,
    use_fanout_model: bool 
) -> f64 {
    // 类型变为 Vec<usize>
    let fanout_map = if use_fanout_model {
        Some(compute_fanout_map(egraph))
    } else {
        None
    };
    
    let mut depths = HashMap::new();
    let mut max_overall_depth: f64 = 0.0;

    fn compute_depth(
        egraph: &egg::EGraph<Prop, ()>,
        id: Id,
        depths: &mut HashMap<Id, f64>,
        fanout_map: Option<&HashMap<Id, Vec<usize>>>,
        config: &IterativeRewriteConfig,
    ) -> f64 {
        let id = egraph.find(id);
        if let Some(&depth) = depths.get(&id) {
            return depth;
        }

        let class = &egraph[id];
        let mut max_eclass_depth: f64 = 0.0;
        
        // 获取当前节点的 Fanout 分布切片
        // 如果 map 不存在或查不到，返回空切片
        let empty_stats = &[] as &[usize];
        let current_fanout_stats = fanout_map
            .and_then(|m| m.get(&id))
            .map(|v| v.as_slice())
            .unwrap_or(empty_stats);

        // 这里可以确保class.nodes 只有1一个节点
        assert_eq!(class.nodes.len(), 1, "Expected exactly one node per class");
        for node in &class.nodes {
            let node_total_delay = config.cost_agent.calculate_node_delay(node, current_fanout_stats);
            let node_path_depth = if node.children().is_empty() {
                node_total_delay 
            } else {
                let mut max_child_depth: f64 = 0.0;
                for &child_id in node.children() {
                    let child_depth = compute_depth(egraph, child_id, depths, fanout_map, config);
                    max_child_depth = max_child_depth.max(child_depth);
                }
                max_child_depth + node_total_delay
            };
            max_eclass_depth = max_eclass_depth.max(node_path_depth);
        }
        depths.insert(id, max_eclass_depth);
        max_eclass_depth
    }

    for &root in roots {
        let depth = compute_depth(egraph, root, &mut depths, fanout_map.as_ref(), config);
        max_overall_depth = max_overall_depth.max(depth);
    }

    max_overall_depth
}

// pub fn calculate_egraph_depth_with_mode(
//     egraph: &egg::EGraph<Prop, ()>, 
//     roots: &[Id], 
//     config: &IterativeRewriteConfig,
//     use_fanout_model: bool 
// ) -> f64 {
//     // 1. 准备 Fanout Map
//     let fanout_map = if use_fanout_model {
//         Some(compute_fanout_map(egraph))
//     } else {
//         None
//     };
    
//     // memo: 记录 id -> max_depth
//     let mut depths = HashMap::new();
    
//     // [新增] trace_map: 记录 id -> (选择的节点, 该节点自身的延迟, 关键子节点id)
//     // 用于后续回溯打印路径
//     let mut trace_map: HashMap<Id, (Prop, f64, Option<Id>)> = HashMap::new();
    
//     let mut max_overall_depth: f64 = 0.0;
//     // 记录导致全局最大深度的那个 root
//     let mut critical_root: Option<Id> = None;

//     // 内部递归函数
//     fn compute_depth(
//         egraph: &egg::EGraph<Prop, ()>,
//         id: Id,
//         depths: &mut HashMap<Id, f64>,
//         trace_map: &mut HashMap<Id, (Prop, f64, Option<Id>)>, // 传入 trace_map
//         fanout_map: Option<&HashMap<Id, Vec<usize>>>,
//         config: &IterativeRewriteConfig,
//     ) -> f64 {
//         let canonical_id = egraph.find(id);
//         if let Some(&depth) = depths.get(&canonical_id) {
//             return depth;
//         }

//         let class = &egraph[canonical_id];
//         let mut max_eclass_depth: f64 = -1.0; // 初始为负，确保至少更新一次(考虑全0情况)
        
//         // 临时变量，用于记录当前 Class 的最优选择
//         let mut best_node: Option<&Prop> = None;
//         let mut best_node_delay: f64 = 0.0;
//         let mut best_critical_child: Option<Id> = None;

//         let empty_stats = &[] as &[usize];
//         let current_fanout_stats = fanout_map
//             .and_then(|m| m.get(&canonical_id))
//             .map(|v| v.as_slice())
//             .unwrap_or(empty_stats);

//         for node in &class.nodes {
//             // 1. 计算当前节点的单体延迟 (Intrinsic + Load)
//             let node_total_delay = config.cost_agent.calculate_node_delay(node, current_fanout_stats);

//             let node_path_depth;
//             let mut critical_child_for_this_node: Option<Id> = None;

//             if node.children().is_empty() {
//                 // 叶子节点 (如 PI, Constant)
//                 node_path_depth = node_total_delay;
//             } else {
//                 // 非叶子节点，寻找延迟最大的子路径
//                 let mut max_child_depth: f64 = 0.0;
                
//                 for &child_id in node.children() {
//                     let child_depth = compute_depth(egraph, child_id, depths, trace_map, fanout_map, config);
//                     if child_depth >= max_child_depth {
//                         max_child_depth = child_depth;
//                         critical_child_for_this_node = Some(child_id);
//                     }
//                 }
//                 node_path_depth = max_child_depth + node_total_delay;
//             };

//             // 2. 更新 Class 的最大深度
//             if node_path_depth > max_eclass_depth {
//                 max_eclass_depth = node_path_depth;
                
//                 // 记录最佳候选
//                 best_node = Some(node);
//                 best_node_delay = node_total_delay;
//                 best_critical_child = critical_child_for_this_node;
//             }
//         }

//         // 3. 记录回溯信息
//         if let Some(node) = best_node {
//             trace_map.insert(canonical_id, (node.clone(), best_node_delay, best_critical_child));
//         }

//         depths.insert(canonical_id, max_eclass_depth);
//         max_eclass_depth
//     }

//     // --- 主循环 ---
//     for &root in roots {
//         let depth = compute_depth(egraph, root, &mut depths, &mut trace_map, fanout_map.as_ref(), config);
//         if depth > max_overall_depth {
//             max_overall_depth = depth;
//             critical_root = Some(root);
//         }
//     }

//     // --- 打印关键路径 ---
//     if let Some(start_node) = critical_root {
//         println!("\n{}", "=== Critical Path Trace ===".yellow().bold());
//         let mut current_id = Some(start_node);
//         let mut path_step = 0;
//         let mut accum_delay = 0.0;

//         while let Some(id) = current_id {
//             let canonical = egraph.find(id);
            
//             if let Some((node, delay, next_child)) = trace_map.get(&canonical) {
//                 // 简单的 Op 名称提取，根据你的 Prop 定义可能需要调整
//                 let op_name = match node {
//                     Prop::Symbol(s) => s.to_string(),
//                     Prop::And(_) => "*".to_string(),
//                     Prop::Or(_) => "+".to_string(),
//                     Prop::Not(_) => "!".to_string(),
//                     // 这里补充其他可能的匹配，或者直接用 Debug format
//                     _ => format!("{:?}", node), 
//                 };

//                 accum_delay += delay;
                
//                 println!(
//                     "  [{:02}] Cost: {:6.2} | Sum: {:6.2} | Node: {}", 
//                     path_step, 
//                     delay, 
//                     accum_delay, // 这里显示累加延迟，即到达该节点输出端的总延迟
//                     op_name.green()
//                 );

//                 current_id = *next_child;
//                 path_step += 1;
//             } else {
//                 println!("  [End] Trace broken or leaf reached.");
//                 break;
//             }
//         }
//         println!("===========================\n");
//     }

//     max_overall_depth
// }

pub fn calculate_path_depth(
    egraph: &egg::EGraph<Prop, ()>, 
    start: Id, 
    end: Id, 
    config: &IterativeRewriteConfig
) -> f64 {
    calculate_path_depth_with_mode(egraph, start, end, config, true)
}

pub fn calculate_path_depth_with_mode(
    egraph: &egg::EGraph<Prop, ()>, 
    start: Id, 
    end: Id, 
    config: &IterativeRewriteConfig,
    use_fanout_model: bool
) -> f64 {
    // 1. 预计算 Fanout Map (如果启用)
    let fanout_map = if use_fanout_model {
        Some(compute_fanout_map(egraph))
    } else {
        None
    };

    let mut memo: HashMap<Id, Option<f64>> = HashMap::new();

    fn dfs(
        egraph: &egg::EGraph<Prop, ()>,
        node: Id,
        start: Id,
        memo: &mut HashMap<Id, Option<f64>>,
        fanout_map: Option<&HashMap<Id, Vec<usize>>>, 
        config: &IterativeRewriteConfig,
    ) -> Option<f64> {
        let canonical_id = egraph.find(node);
        let start_canonical_id = egraph.find(start);

        // 1. 查表缓存
        if let Some(&cached) = memo.get(&canonical_id) {
            return cached;
        }

        // 准备 Fanout 统计数据 (通用逻辑)
        let empty_stats = &[] as &[usize];
        let current_fanout_stats = fanout_map
            .and_then(|m| m.get(&canonical_id))
            .map(|v| v.as_slice())
            .unwrap_or(empty_stats);

        let class = &egraph[canonical_id];

        // 2. Base Case: 到达了起点 (Start Node / PI)
        if canonical_id == start_canonical_id {
            // 找到该等价类中延迟最大的那个实现 (通常 PI 只有一个实现，但为了鲁棒性)
            let mut max_start_cost = 0.0;
            for n in &class.nodes {
                let cost = config.cost_agent.calculate_node_delay(n, current_fanout_stats);
                if cost > max_start_cost {
                    max_start_cost = cost;
                }
            }
            memo.insert(canonical_id, Some(max_start_cost));
            return Some(max_start_cost);
        }

        // 3. Dead End Check: 如果不是起点，且没有子节点 (悬空的叶子)，则此路不通
        if class.nodes.iter().all(|n| n.children().is_empty()) {
            memo.insert(canonical_id, None);
            return None;
        }

        // 4. Recursive Step: 递归计算
        let mut max_depth: Option<f64> = None;
        
        for node in class.nodes.iter() {
            // 计算当前节点的延迟 (Intrinsic + Load)
            let node_total_cost = config.cost_agent.calculate_node_delay(node, current_fanout_stats);

            for &child_id in node.children().iter() {
                // 递归寻找子节点的路径深度
                if let Some(child_accumulated_depth) = dfs(egraph, child_id, start, memo, fanout_map, config) {
                    // [关键公式] 路径深度 = 子路径深度 + 当前节点延迟
                    let depth = child_accumulated_depth + node_total_cost;
                    max_depth = Some(max_depth.map_or(depth, |d: f64| d.max(depth)));
                }
            }
        }

        memo.insert(canonical_id, max_depth);
        max_depth
    }

    // 从终点开始逆向搜索回起点
    dfs(egraph, end, start, &mut memo, fanout_map.as_ref(), config).unwrap_or(0.0)
}

