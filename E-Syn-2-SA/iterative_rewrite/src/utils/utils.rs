use anyhow::{anyhow, Context, Result};
use colored::*;
use egg::*;
use indexmap::IndexMap;
use log::info;
use rand::seq::SliceRandom;
use rand::Rng;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Serialize;
use std::cmp::{max, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::path::PathBuf;
use std::time::{Duration, Instant};
// 从 e-rewriter 导入
use e_rewriter::utils::language::Prop;
use e_rewriter::utils::preprocess::{
    preprocess_file_concat, preprocess_file_order, process_file,
    process_file_with_anchor_mapping_full, process_file_with_po_mapping,
    process_file_with_po_mapping_full, process_file_with_po_mapping_full_with_choice,
    process_json_prop,
};
use extraction_gym::extract::fastest_delay_greedy_constrain::OrderedApx;

use e_rewriter::utils::runner_modified::Report;
// 从 extraction-gym 导入
use extraction_gym::extract::ExtractionResult;
// 从 egraph_serialize 导入
use egraph_serialize::*;

use crate::utils::cost_model::CostAgent;

// 从cryptominisat导入
use cryptominisat::{Lbool, Lit, Solver};
// -----------------------------------------------------------------
// -                          统计结构体                           -
// -----------------------------------------------------------------
/// 饱和结果    
pub struct SaturatedResult {
    pub egraph: egg::EGraph<Prop, ()>,
    pub roots: Vec<Id>,
}
impl Default for SaturatedResult {
    fn default() -> Self {
        SaturatedResult {
            egraph: egg::EGraph::default(),
            roots: Vec::new(),
        }
    }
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
    pub semantic_check_time: Duration,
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
    pub fn update_from_report(&mut self, report: &Report) {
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
// -                          迭代重写配置                          -
// -----------------------------------------------------------------
#[derive(Debug, Clone, Copy)]
pub enum TopologyDistanceMethod {
    SimpleNodeCount, // 简单节点数量差异
    StructuralHash,  // 结构哈希距离 (Jaccard)
    DepthWidth,      // 深度-宽度加权距离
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
    pub mutation_prob: f64,
    pub delay_weight: f64,
    pub use_subgraph: bool,
    pub num_subgraphs: usize,
    pub subgraph_w: usize,
    pub subgraph_d: usize,
    pub subgraph_m: usize,
    pub subgraph_f: usize,
    pub subgraph_is_use_departure: bool,
    pub subgraph_mode: usize,
    pub subgraph_mode_shift_ratio: f64,
    pub profile: bool,
    pub topo_method: TopologyDistanceMethod,
    pub ref_eqn: PathBuf,
    pub merge_opt_efforts: usize,
    pub last_global_opt: bool,
    pub temp_flag: bool,

    //
    pub cost_agent: CostAgent,

    pub mode_str: String,
    pub is_semantic_eq_check: bool,
    pub current_mode: usize,

    // 近似综合参数
    pub poconfig: String,
    pub error_mode: String,
    pub max_ham_dist: usize,
    pub max_error_dist: String,
    pub nTopk: usize,
    pub minAcc: usize,
    // don't use begin
    pub prefix_apx_serial: Vec<OrderedApx>,
    pub prefix_apx_egg: Vec<EggOrderedApx>,
    pub original_choice: OriginalChoice,
    // don't use endin
    pub golden_choices: HashMap<Id, Prop>,
    pub is_function_reduce: bool,
    pub lac_mode: usize,
    pub n_patterns: usize,
    pub n_works: usize,
    pub n_satsolver_works: usize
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
            mutation_prob: 0.5,
            delay_weight: 1.0,
            use_subgraph: false,
            num_subgraphs: 10,
            subgraph_w: 5,
            subgraph_d: 5,
            subgraph_m: 3,
            subgraph_f: 2,
            subgraph_is_use_departure: false,
            subgraph_mode: 0,
            subgraph_mode_shift_ratio: 0.5,
            profile: false,
            topo_method: TopologyDistanceMethod::SimpleNodeCount,
            ref_eqn: PathBuf::new(),
            merge_opt_efforts: 3,
            last_global_opt: true,
            temp_flag: false,
            cost_agent: CostAgent::default(),
            mode_str: "1f;10sc;9sw".to_string(),
            is_semantic_eq_check: false,
            current_mode: 0,
            error_mode: "ham".to_string(),
            max_ham_dist: 0,
            max_error_dist: "0xFF".to_string(),
            poconfig: "".to_string(),
            prefix_apx_egg: Vec::new(),
            prefix_apx_serial: Vec::new(),
            original_choice: OriginalChoice::default(),
            golden_choices: HashMap::new(),
            lac_mode: 0,
            is_function_reduce: false, 
            n_patterns: 0,
            n_works: 0,
            n_satsolver_works: 0,
            nTopk: 0,
            minAcc: 0,
        }
    }
}

// -----------------------------------------------------------------
// -                            辅助函数                            -
// -----------------------------------------------------------------
// 初始化工作目录
pub fn work_base_init(config: &IterativeRewriteConfig) -> Result<()> {
    // ---------------------------- 0. 创建并清理工作目录  ----------------------------
    println!("{} {:?}", "准备工作目录:".cyan(), config.work_dir);
    println!("{} {:?}", "工作目录已准备:".cyan(), config.work_dir);
    println!("{} {:?}", "读取初始 EQN 文件:".cyan(), config.input_eqn);
    // 确认 ori.eqn\best.v\best.eqn存在
    let ori_eqn_path = config.work_dir.join("ori.eqn");
    let best_v_path = config.work_dir.join("best.v");
    let best_eqn_path = config.work_dir.join("best.eqn");
    if !ori_eqn_path.exists() {
        return Err(anyhow!("缺少 ori.eqn 文件: {:?}", ori_eqn_path));
    }
    if !best_v_path.exists() {
        return Err(anyhow!("缺少 best.v 文件: {:?}", best_v_path));
    }
    if !best_eqn_path.exists() {
        return Err(anyhow!("缺少 best.eqn 文件: {:?}", best_eqn_path));
    }
    Ok(())
}

pub fn parser_mode_str(config: &IterativeRewriteConfig) -> Result<Vec<usize>> {
    let mode_parts: Vec<&str> = config.mode_str.split(';').collect();
    let mut mode_schedule: Vec<usize> = Vec::new();
    for part in mode_parts {
        if part.trim().is_empty() {
            continue;
        }
        let split_idx = part
            .find(|c: char| !c.is_ascii_digit())
            .ok_or_else(|| anyhow!("格式错误，未找到模式后缀: {}", part))?;
        let (num_str, mode_str) = part.split_at(split_idx);
        let iteration_count = num_str
            .parse::<usize>()
            .with_context(|| format!("解析迭代次数失败: {}", num_str))?;
        let subgraph_mode = match mode_str {
            "f" => 0,       // full-mode
            "sc" => 1,      // subgraph-mode with critical-path partitioning
            "sw" => 2,      // subgraph-mode with slow-window partitioning
            "iff" => 3,     // if full-mode
            "resyn2f" => 4, // resyn2 full-mode
            "uf" => 5,      // full-mode
            "usc" => 6,     // subgraph-mode with critical-path partitioning
            "usw" => 7,     // subgraph-mode with slow-window partitioning
            _ => return Err(anyhow!("不支持的 modestr 模式: {}", mode_str)),
        };
        for _ in 0..iteration_count {
            mode_schedule.push(subgraph_mode);
        }
    }
    Ok(mode_schedule)
}

// 读取 EQN 并返回 E-graph 及根节点 ID 列表
pub fn read_eqn_to_egraph(eqn_path: &PathBuf) -> Result<(egg::EGraph<Prop, ()>, Vec<usize>)> {
    preprocess_file_concat(&eqn_path.to_string_lossy())?;
    preprocess_file_order(&eqn_path.to_string_lossy())?;
    let (root_id, _input_vec_id, _input_vec_symbol, _) =
        process_file_with_po_mapping_full_with_choice(&eqn_path.to_string_lossy());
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
        process_file_with_po_mapping_full_with_choice(&eqn_path.to_string_lossy());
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
        extracted_egraph.total_number_of_nodes(),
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
    let mut new_egraph: egg::EGraph<Prop, ()> = egg::EGraph::default();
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
    new_egraph.rebuild();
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
        "apx" if children.len() == 2 => Ok(Prop::Apx([children[0], children[1]])),
        "apx_not" if children.len() == 2 => Ok(Prop::ApxNot([children[0], children[1]])),
        _ if children.is_empty() => Ok(Prop::Symbol(op.into())),
        _ => Err(anyhow::anyhow!(
            "Unknown operator: {} with {} children",
            op,
            children.len()
        )),
    }
}

/// 使用PO映射查找节点  
pub fn find_po_by_mapping(po_mapping: &HashMap<String, Id>, name: &str) -> Option<Id> {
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
                Prop::Symbol(s)
                    if s.as_str().starts_with("pi") || s.as_str().starts_with("boundary") =>
                {
                    "PI"
                }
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
    config: &IterativeRewriteConfig,
) -> f64 {
    // 默认传入 true
    calculate_egraph_depth_with_mode(egraph, roots, config, true)
}

pub fn calculate_egraph_depth_with_mode(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    config: &IterativeRewriteConfig,
    use_fanout_model: bool,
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
            let node_total_delay = config
                .cost_agent
                .calculate_node_delay(node, current_fanout_stats);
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

pub fn calculate_path_depth(
    egraph: &egg::EGraph<Prop, ()>,
    start: Id,
    end: Id,
    config: &IterativeRewriteConfig,
) -> f64 {
    calculate_path_depth_with_mode(egraph, start, end, config, true)
}

pub fn calculate_path_depth_with_mode(
    egraph: &egg::EGraph<Prop, ()>,
    start: Id,
    end: Id,
    config: &IterativeRewriteConfig,
    use_fanout_model: bool,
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
                let cost = config
                    .cost_agent
                    .calculate_node_delay(n, current_fanout_stats);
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
            let node_total_cost = config
                .cost_agent
                .calculate_node_delay(node, current_fanout_stats);

            for &child_id in node.children().iter() {
                // 递归寻找子节点的路径深度
                if let Some(child_accumulated_depth) =
                    dfs(egraph, child_id, start, memo, fanout_map, config)
                {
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

// ----------------------- saturated Egraph to full eqn-----------------------
/// 将 Raw EGraph 导出为 EQN，包含环路打断机制
// 辅助函数：将符号转为英文，增加可读性
fn sanitize_op(op: &str) -> String {
    let english = match op {
        "*" | "and" => "and",
        "+" | "or" => "or",
        "^" | "xor" => "xor",
        "!" | "not" => "not",
        "&" | "concat" => "cat",
        "Apx" | "apx" => "apx",
        "0" | "false" => "zero",
        "1" | "true" => "one",
        _ => op, // 变量名保持原样
    };
    // 移除非法字符，保留下划线
    english.replace(|c: char| !c.is_alphanumeric() && c != '_', "_")
}

fn node_area_cost(node: &Prop) -> u32 {
    match node {
        Prop::Apx(_) => 0,
        Prop::ApxNot(_) => 0,
        Prop::Symbol(_) => 1,
        Prop::Not(_) => 1,
        Prop::And([_, _]) => 2,
        Prop::Or([_, _]) => 2,
        Prop::Concat([_, _]) => 0,
        _ => 0,
    }
}

fn compute_best_representatives_depth(egraph: &egg::EGraph<Prop, ()>) -> HashMap<Id, usize> {
    // ==========================================
    // 1. 预处理：构建反向索引 (Parents Map)
    // Map: 子节点 ClassId -> [所有引用它的父节点 (父ClassId, 父NodeIndex)]
    // ==========================================
    let mut parents: HashMap<Id, Vec<(Id, usize)>> = HashMap::default();
    for class in egraph.classes() {
        for (node_idx, node) in class.nodes.iter().enumerate() {
            for child in node.children() {
                let child_id = egraph.find(*child);
                parents
                    .entry(child_id)
                    .or_default()
                    .push((class.id, node_idx));
            }
        }
    }

    // ==========================================
    // 2. 初始化状态
    // ==========================================
    let mut best_costs: HashMap<Id, u32> = HashMap::default(); // 记录 Class 的最小 Cost
    let mut best_node_idx: HashMap<Id, usize> = HashMap::default(); // 记录 Class 的最佳 Node 索引

    // 优先队列：存储 (Cost, ClassId, NodeIndex)
    // Reverse 用于实现最小堆 (Rust 默认是最大堆)
    let mut worklist: BinaryHeap<Reverse<(u32, Id, usize)>> = BinaryHeap::new();
    // ==========================================
    // 3. 初始填充：找到所有叶子节点 (Leaves)
    // ==========================================
    for class in egraph.classes() {
        // 默认 Cost 为无穷大
        best_costs.insert(class.id, u32::MAX);
        for (i, node) in class.nodes.iter().enumerate() {
            if node.children().is_empty() {
                // 叶子节点 Cost = 1
                let cost = 1;
                // 更新该 Class 的最优解
                if cost < *best_costs.get(&class.id).unwrap() {
                    best_costs.insert(class.id, cost);
                    best_node_idx.insert(class.id, i);
                    // 将叶子节点加入工作队列，开始向上传播
                    worklist.push(Reverse((cost, class.id, i)));
                }
            }
        }
    }

    // ==========================================
    // 4. 核心传播循环 (Dijkstra Style)
    // ==========================================
    while let Some(Reverse((_, class_id, node_idx))) = worklist.pop() {
        // 逻辑：当一个节点被处理时，意味着它的 Cost 已经确定（或更新）。
        // 我们需要通知所有依赖它的父节点 (Parents)。
        if let Some(parent_list) = parents.get(&class_id) {
            for &(parent_class_id, parent_node_idx) in parent_list {
                // 定位父节点
                let parent_node = &egraph[parent_class_id].nodes[parent_node_idx];
                // 计算父节点的新 Cost (Delay = 1 + Max(Child_Cost))
                let mut max_child_cost = 0;
                let mut is_ready = true;
                for child in parent_node.children() {
                    let child_id = egraph.find(*child);
                    let child_cost = *best_costs.get(&child_id).unwrap();

                    if child_cost == u32::MAX {
                        is_ready = false; // 依赖的子节点还没准备好
                        break;
                    }
                    if child_cost > max_child_cost {
                        max_child_cost = child_cost;
                    }
                }
                if is_ready {
                    let new_cost = 1 + max_child_cost;
                    let current_class_best = *best_costs.get(&parent_class_id).unwrap();
                    // [关键逻辑]：只有当计算出的 Cost 严格优于 父Class 当前已知的 Best Cost 时
                    // 才更新并继续传播。这对应了 Extractor 中的 `is_strictly_better`
                    if new_cost < current_class_best {
                        best_costs.insert(parent_class_id, new_cost);
                        best_node_idx.insert(parent_class_id, parent_node_idx);
                        worklist.push(Reverse((new_cost, parent_class_id, parent_node_idx)));
                    }
                }
            }
        }
    }
    best_node_idx
}

fn compute_best_representatives_area(egraph: &egg::EGraph<Prop, ()>) -> HashMap<Id, usize> {
    let mut parents: HashMap<Id, Vec<(Id, usize)>> = HashMap::default();
    for class in egraph.classes() {
        for (node_idx, node) in class.nodes.iter().enumerate() {
            for child in node.children() {
                let child_id = egraph.find(*child);
                parents
                    .entry(child_id)
                    .or_default()
                    .push((class.id, node_idx));
            }
        }
    }

    let mut best_costs: HashMap<Id, u32> = HashMap::default();
    let mut best_node_idx: HashMap<Id, usize> = HashMap::default();
    let mut worklist: BinaryHeap<Reverse<(u32, Id, usize)>> = BinaryHeap::new();

    // 初始化叶子
    for class in egraph.classes() {
        best_costs.insert(class.id, u32::MAX);

        for (i, node) in class.nodes.iter().enumerate() {
            if node.children().is_empty() {
                let cost = node_area_cost(node);
                if cost < *best_costs.get(&class.id).unwrap() {
                    best_costs.insert(class.id, cost);
                    best_node_idx.insert(class.id, i);
                    worklist.push(Reverse((cost, class.id, i)));
                }
            }
        }
    }

    while let Some(Reverse((_cur_cost, class_id, _node_idx))) = worklist.pop() {
        if let Some(parent_list) = parents.get(&class_id) {
            for &(parent_class_id, parent_node_idx) in parent_list {
                let parent_node = &egraph[parent_class_id].nodes[parent_node_idx];

                let mut sum_child_cost = 0u32;
                let mut is_ready = true;

                for child in parent_node.children() {
                    let child_id = egraph.find(*child);
                    let child_cost = *best_costs.get(&child_id).unwrap();

                    if child_cost == u32::MAX {
                        is_ready = false;
                        break;
                    }
                    sum_child_cost = sum_child_cost.saturating_add(child_cost);
                }

                if is_ready {
                    let self_cost = node_area_cost(parent_node);

                    let new_cost = self_cost.saturating_add(sum_child_cost);

                    let current_best = *best_costs.get(&parent_class_id).unwrap();
                    if new_cost < current_best {
                        best_costs.insert(parent_class_id, new_cost);
                        best_node_idx.insert(parent_class_id, parent_node_idx);
                        worklist.push(Reverse((new_cost, parent_class_id, parent_node_idx)));
                    }
                }
            }
        }
    }

    best_node_idx
}

fn compute_best_representatives_random(
    egraph: &egg::EGraph<Prop, ()>,
) -> HashMap<Id, usize> {
    use std::collections::{HashMap, HashSet};
    use rand::seq::SliceRandom;

    // ==========================================
    // 0. 局部辅助函数
    // ==========================================

    // 对当前部分解 selected，
    // 返回某个 class 当前所有“可安全选择”的 node 索引：
    // 条件：该 node 的所有 child class 都已经完成选择。
    //
    // 这样一旦选中它，新加入的依赖边一定只会指向“更早已完成”的 class，
    // 因而最终整张 chosen graph 必然全局无环。
    fn feasible_nodes_for_class(
        egraph: &egg::EGraph<Prop, ()>,
        class_id: Id,
        selected: &HashMap<Id, usize>,
    ) -> Vec<usize> {
        let class = &egraph[class_id];
        let mut feasible = Vec::new();

        for (idx, node) in class.nodes.iter().enumerate() {
            let op_str = normalize_op_str(&node.to_string());

            // 与你 original 体系保持一致：结构节点不作为候选
            if is_structural_op(&op_str) {
                continue;
            }

            let ok = node.children().iter().all(|&child| {
                let child_id = egraph.find(child);
                selected.contains_key(&child_id)
            });

            if ok {
                feasible.push(idx);
            }
        }

        feasible
    }

    // 统计当前还没被赋值的 class 中，哪些已经变成“可选 class”
    fn collect_available_classes(
        egraph: &egg::EGraph<Prop, ()>,
        all_classes: &[Id],
        selected: &HashMap<Id, usize>,
    ) -> Vec<(Id, Vec<usize>)> {
        let mut out = Vec::new();

        for &cid in all_classes {
            if selected.contains_key(&cid) {
                continue;
            }

            let feasible = feasible_nodes_for_class(egraph, cid, selected);
            if !feasible.is_empty() {
                out.push((cid, feasible));
            }
        }

        out
    }

    // 随机化回溯搜索：
    // - 每次从所有当前可选 class 中挑一个
    // - 优先挑“候选 node 数更少”的 class（减少死路）
    // - 但在同一优先级里仍然随机
    // - 对其候选 node 随机尝试
    fn dfs_search(
        egraph: &egg::EGraph<Prop, ()>,
        all_classes: &[Id],
        selected: &mut HashMap<Id, usize>,
        rng: &mut impl rand::Rng,
    ) -> bool {
        // debug
        println!("DFS Search: selected {}/{} classes", selected.len(), all_classes.len());
        // 全部 class 都已完成选择
        if selected.len() == all_classes.len() {
            return true;
        }

        let mut available = collect_available_classes(egraph, all_classes, selected);

        // 没有任何 class 可继续，但又没填满 => 当前分支失败
        if available.is_empty() {
            return false;
        }

        // 启发式：
        // 优先选择“当前可行 node 数最少”的 class，减少后续冲突
        let min_choices = available
            .iter()
            .map(|(_, feasible)| feasible.len())
            .min()
            .unwrap();

        let mut candidate_classes: Vec<(Id, Vec<usize>)> = available
            .drain(..)
            .filter(|(_, feasible)| feasible.len() == min_choices)
            .collect();

        // 同优先级之间随机打乱
        candidate_classes.shuffle(rng);

        for (class_id, mut feasible_nodes) in candidate_classes {
            // 对这个 class 的候选 node 随机打乱再尝试
            feasible_nodes.shuffle(rng);

            for node_idx in feasible_nodes {
                selected.insert(class_id, node_idx);

                if dfs_search(egraph, all_classes, selected, rng) {
                    return true;
                }

                // 回溯
                selected.remove(&class_id);
            }
        }

        false
    }

    // ==========================================
    // 1. 收集全部 canonical classes
    // ==========================================
    let all_classes: Vec<Id> = egraph.classes().map(|c| egraph.find(c.id)).collect();

    // 去重，防御性处理（有些场景下 classes() 理论上已是唯一，但这里稳一点）
    let mut seen = HashSet::new();
    let all_classes: Vec<Id> = all_classes
        .into_iter()
        .filter(|cid| seen.insert(*cid))
        .collect();

    // ==========================================
    // 2. 随机化回溯求解
    // ==========================================
    let mut selected: HashMap<Id, usize> = HashMap::default();
    let mut rng = rand::thread_rng();

    let ok = dfs_search(egraph, &all_classes, &mut selected, &mut rng);

    if !ok {
        panic!(
            "compute_best_representatives_random: failed to find a global acyclic representative assignment for all classes"
        );
    }

    selected
}

/// 辅助函数：从变量名中提取 Class ID
fn parse_class_id(token: &str) -> Option<Id> {
    let parts: Vec<&str> = token.split('_').collect();
    if parts.len() >= 2 {
        if let Ok(id_val) = parts[1].parse::<usize>() {
            return Some(Id::from(id_val));
        }
    }
    None
}

pub fn apply_semantic_eqclass(
    egraph: &mut egg::EGraph<Prop, ()>,
    path: &PathBuf,
) -> io::Result<usize> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut union_count = 0;
    let mut line_count = 0;
    for line in reader.lines() {
        let line = line?;
        let line = line.trim();
        // 1. 跳过空行和注释
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        // 2. 解析 Leader (这一行的第一个 ID，通常是 Target，如 rc_793)
        let leader_token = tokens[0];
        let leader_id = match parse_class_id(leader_token) {
            Some(id) if usize::from(id) < egraph.total_size() => id,
            _ => {
                continue;
            }
        };
        // 3. 遍历后续的 Substitute Tokens (如 fc_2105 或 !fc_2640)
        for &token in &tokens[1..] {
            // 3.1 检查是否有取反符号 '!'
            let is_negated = token.starts_with('!');
            // 3.2 获取纯净的 ID 字符串 (去掉 '!')
            let clean_token = if is_negated { &token[1..] } else { token };
            // 3.3 解析 ID
            if let Some(sub_id) = parse_class_id(clean_token) {
                // 确保 ID 有效
                if usize::from(sub_id) < egraph.total_size() {
                    let target_id_to_union = if is_negated {
                        let not_node = Prop::Not(sub_id);
                        egraph.add(not_node) // .add 会自动去重，如果存在直接返回已有 ID
                    } else {
                        sub_id
                    };
                    if egraph.find(leader_id) != egraph.find(target_id_to_union) {
                        egraph.union(leader_id, target_id_to_union);
                        union_count += 1;
                    }
                } else {
                    println!(
                        "Warning: ID {} from token '{}' is out of bounds.",
                        sub_id, token
                    );
                }
            }
        }
        line_count += 1;
    }

    // 4. 重建 EGraph 不变量
    egraph.rebuild();
    println!(
        "              -- [语义等价检查] 共处理 {} 语义等价类, 执行了 {} 次 union 操作",
        line_count, union_count
    );
    Ok(union_count)
}

pub fn apply_apx_semantic_eqclass(
    egraph: &mut egg::EGraph<Prop, ()>,
    path: &PathBuf,
) -> io::Result<usize> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut union_count = 0;
    let mut line_count = 0;
    for line in reader.lines() {
        let line = line?;
        let line = line.trim();
        // 1. 跳过空行和注释
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        // 2. 解析 Leader (这一行的第一个 ID 是 Target，如 rc_793)
        let leader_token = tokens[0];
        let leader_id = match parse_class_id(leader_token) {
            Some(id) if usize::from(id) < egraph.total_size() => id,
            _ => {
                continue;
            }
        };
        // 3. 遍历后续的 Substitute Tokens (如 fc_2105 或 !fc_2640)
        for &token in &tokens[1..] {
            // 3.1 检查是否有取反符号 '!'
            let is_negated = token.starts_with('!');
            // 3.2 获取纯净的 ID 字符串 (去掉 '!')
            let clean_token = if is_negated { &token[1..] } else { token };
            // 3.3 解析 ID
            if let Some(sub_id) = parse_class_id(clean_token) {
                if usize::from(sub_id) < egraph.total_size() {
                    let sub_node_id = if is_negated {
                        egraph.add(Prop::Not(sub_id))
                    } else {
                        sub_id
                    };
                    let apx_node = Prop::Apx([sub_node_id, make_apx_tag(egraph, line_count)]);
                    let apx_id = egraph.add(apx_node);
                    if egraph.find(leader_id) != egraph.find(apx_id) {
                        egraph.union(leader_id, apx_id);
                        union_count += 1;
                    }
                }
            }
        }
        line_count += 1;
    }

    // 4. 重建 EGraph 不变量
    egraph.rebuild();
    println!(
        "              -- [语义等价检查] 共处理 {} 语义等价类, 执行了 {} 次 union 操作",
        line_count, union_count
    );
    Ok(union_count)
}

/// 读取近似等价文件，返回近似分组列表，不修改 EGraph
pub fn read_approx_eqclass(
    egraph: &egg::EGraph<Prop, ()>, // 注意：这里变成了不可变引用 &，只用于检查 ID 有效性
    path: &PathBuf,
) -> io::Result<Vec<Vec<Id>>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut approx_groups: Vec<Vec<Id>> = Vec::new();
    let mut line_count = 0;

    for line in reader.lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }

        // 收集这一行里所有有效的 EGraph ID
        let mut ids: Vec<Id> = Vec::new();
        for token in tokens {
            // 假设 parse_class_id 是你已有的辅助函数
            if let Some(id) = parse_class_id(token) {
                // 确保 ID 在当前 EGraph 中是有效的
                if usize::from(id) < egraph.total_size() {
                    // 关键：我们保存的是 Strict EGraph 中的 Class ID
                    // 即使 Strict EGraph 发生过合并（find），这里也最好存规范 ID
                    ids.push(egraph.find(id));
                } else {
                    eprintln!(
                        "Warning: ID {} from token '{}' is out of bounds.",
                        id, token
                    );
                }
            }
        }

        // 存入分组，而不是执行 union
        if !ids.is_empty() {
            // 去重：同一行里的重复 ID (归一化后) 没有意义
            ids.sort();
            ids.dedup();

            if ids.len() > 1 {
                approx_groups.push(ids);
                line_count += 1;
            }
        }
    }

    println!(
        "              -- [近似等价加载] 共读取 {} 组近似关系 (保持 EGraph 纯洁)",
        line_count
    );
    Ok(approx_groups)
}

#[derive(Debug, Clone)]
pub struct EggOrderedApx {
    pub accepted_rank: usize,
    pub leader_class: Id,
    pub raw_sub_class: Id,
    pub is_negated: bool,
}

fn make_apx_tag(egraph: &mut egg::EGraph<Prop, ()>, rank: usize) -> Id {
    let sym = format!("apx_tag_{}", rank);
    egraph.add(Prop::Symbol(sym.into()))
}

pub fn apply_apx_semantic_eqclassV2(
    egraph: &mut egg::EGraph<Prop, ()>,
    path: &PathBuf,
) -> io::Result<Vec<EggOrderedApx>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    let mut union_count = 0;
    let mut line_count = 0;
    let mut ordered_apx = Vec::<EggOrderedApx>::new();

    for line in reader.lines() {
        let line = line?;
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }

        let leader_token = tokens[0];
        let leader_id = match parse_class_id(leader_token) {
            Some(id) if usize::from(id) < egraph.total_size() => id,
            _ => continue,
        };

        for &token in &tokens[1..] {
            let is_negated = token.starts_with('!');
            let clean_token = if is_negated { &token[1..] } else { token };

            let raw_sub_class = match parse_class_id(clean_token) {
                Some(id) if usize::from(id) < egraph.total_size() => id,
                _ => continue,
            };

            let accepted_rank = ordered_apx.len();
            let tag_id = make_apx_tag(egraph, accepted_rank);

            let apx_id = if is_negated {
                egraph.add(Prop::ApxNot([raw_sub_class, tag_id]))
            } else {
                egraph.add(Prop::Apx([raw_sub_class, tag_id]))
            };

            ordered_apx.push(EggOrderedApx {
                accepted_rank,
                leader_class: leader_id,
                raw_sub_class,
                is_negated,
            });

            if egraph.find(leader_id) != egraph.find(apx_id) {
                egraph.union(leader_id, apx_id);
                union_count += 1;
            }
        }

        line_count += 1;
    }

    egraph.rebuild();

    println!(
        "              -- [语义等价检查] 共处理 {} 语义等价类, 执行了 {} 次 union 操作, 记录了 {} 个 APX 候选",
        line_count,
        union_count,
        ordered_apx.len()
    );

    Ok(ordered_apx)
}

// ----------------------- SAT求解器-----------------------
pub fn solve_and_save_pattern(
    cnf_path: &PathBuf,
    output_path: &PathBuf,
    num_pis: usize,
) -> Result<bool> {
    let mut solver = Solver::new();
    // 求解器设置参数
    solver.set_num_threads(16); // 开启多线程并行
                                // solver.set_max_time(10.0);            // 论文用 2^18 冲突，你可用 5-10 秒时间限制替代
    solver.set_verbosity(0); // 关闭日志输出以减少 I/O 开销

    let file =
        File::open(cnf_path).with_context(|| format!("Failed to open CNF: {:?}", cnf_path))?;
    let reader = BufReader::new(file);

    // 状态存储
    let mut pi_map: Vec<Option<u32>> = vec![None; num_pis];
    let mut po_literal: Option<i32> = None; // 存储 c po <lit>
    let mut po_const: Option<i32> = None; // 存储 c po const <val>
    let mut current_clause: Vec<Lit> = Vec::with_capacity(100);
    for line_result in reader.lines() {
        let line = line_result?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // =================================================
        // 解析元数据
        // =================================================
        if trimmed.starts_with("c pi ") {
            // 解析: c pi <idx> <var>
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 4 {
                if let (Ok(idx), Ok(var_id)) = (parts[2].parse::<usize>(), parts[3].parse::<i32>())
                {
                    if idx < num_pis && var_id > 0 {
                        pi_map[idx] = Some((var_id - 1) as u32);
                    }
                }
            }
            continue;
        }

        if trimmed.starts_with("c po ") {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            // Case 1: c po const <val>
            if parts.len() >= 4 && parts[2] == "const" {
                if let Ok(val) = parts[3].parse::<i32>() {
                    po_const = Some(val);
                }
            }
            // Case 2: c po <lit>
            else if parts.len() >= 3 {
                if let Ok(lit) = parts[2].parse::<i32>() {
                    po_literal = Some(lit);
                }
            }
            continue;
        }

        if trimmed.starts_with('c') {
            continue;
        }
        if trimmed.starts_with('p') {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 3 {
                let total_vars: usize = parts[2].parse().unwrap_or(0);
                solver.new_vars(total_vars);
            }
            continue;
        }
        for token in trimmed.split_whitespace() {
            let val: i32 = match token.parse() {
                Ok(v) => v,
                Err(_) => continue,
            };
            if val == 0 {
                solver.add_clause(&current_clause);
                current_clause.clear();
            } else {
                let var_idx = (val.abs() - 1) as u32;
                let is_neg = val < 0;
                current_clause.push(Lit::new(var_idx, is_neg).unwrap());
            }
        }
    }

    if !current_clause.is_empty() {
        solver.add_clause(&current_clause);
    }

    // =================================================
    // 在 Rust 端统一判决
    // =================================================
    // 1. 检查是否为常量
    if let Some(val) = po_const {
        if val == 1 {
            println!("Analysis: Miter output is CONST 1. (Always Error)");
            // 不需要跑 SAT，直接视为 SAT，但我们没有具体的 pattern (任意 pattern 都行)
            // 这里为了简单，我们生成全 0 pattern，返回 true
            let mut pattern_string = String::new();
            for _ in 0..num_pis {
                pattern_string.push('0');
            }
            let mut out_file = File::create(&output_path)?;
            writeln!(out_file, "{}", pattern_string)?;
            return Ok(true);
        } else {
            println!("Analysis: Miter output is CONST 0. (Safe)");
            return Ok(false); // UNSAT
        }
    }
    // 2. 检查是否有变量约束
    if let Some(lit_val) = po_literal {
        let var_idx = (lit_val.abs() - 1) as u32;
        let is_neg = lit_val < 0;
        solver.add_clause(&[Lit::new(var_idx, is_neg).unwrap()]);
    }
    // 3. 求解
    solver.simplify(&[]);
    let result: Lbool = solver.solve();

    if result == Lbool::True || result == Lbool::Undef {
        let model = solver.get_model();
        let mut pattern_string = String::with_capacity(num_pis);
        for i in 0..num_pis {
            if let Some(var_idx) = pi_map[i] {
                if (var_idx as usize) < model.len() {
                    match model[var_idx as usize] {
                        Lbool::True => pattern_string.push('1'),
                        _ => pattern_string.push('0'),
                    }
                } else {
                    pattern_string.push('0');
                }
            } else {
                pattern_string.push('0'); // PI unused
            }
        }
        let mut out_file = File::create(&output_path)?;
        writeln!(out_file, "{}", pattern_string)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

// ----------------------- Union评估器 -----------------------
// ============================================================================
// Part 1: 增量时序分析上下文 (Timing Analysis Context)
// ============================================================================
/// 用于在不修改 E-Graph 的情况下估算 Union 操作的时序收益
struct TimingAnalysisContext {
    /// 反向索引: 子节点 -> [(父ClassId, 父NodeIndex)]
    parents: HashMap<Id, Vec<(Id, usize)>>,
    /// 基准状态下每个 Class 的最小 Delay Cost
    baseline_costs: HashMap<Id, u32>,
    /// PO 对应的 Class ID 列表 (用于计算 Critical Path)
    po_ids: Vec<Id>,
}

impl TimingAnalysisContext {
    /// 初始化分析上下文 (耗时: O(N log N))
    fn new(egraph: &egg::EGraph<Prop, ()>, po_mapping: &HashMap<String, Id>) -> Self {
        // 1. 构建 Parents Map
        let mut parents: HashMap<Id, Vec<(Id, usize)>> = HashMap::default();
        for class in egraph.classes() {
            for (node_idx, node) in class.nodes.iter().enumerate() {
                for child in node.children() {
                    let child_id = egraph.find(*child);
                    parents
                        .entry(child_id)
                        .or_default()
                        .push((class.id, node_idx));
                }
            }
        }
        // 2. 计算基准 Cost (Dijkstra 传播)
        let mut best_costs: HashMap<Id, u32> = HashMap::default();
        let mut worklist: BinaryHeap<Reverse<(u32, Id)>> = BinaryHeap::new();
        // 2.1 初始化叶子节点
        for class in egraph.classes() {
            best_costs.insert(class.id, u32::MAX);
            for node in &class.nodes {
                if node.children().is_empty() {
                    let cost = 1; // 假设叶子(PI/Const) Delay 为 1
                    if cost < *best_costs.get(&class.id).unwrap() {
                        best_costs.insert(class.id, cost);
                        worklist.push(Reverse((cost, class.id)));
                    }
                }
            }
        }
        // 2.2 向上波前传播
        while let Some(Reverse((cost, class_id))) = worklist.pop() {
            // 如果取出的 cost 已经过时(比当前最优值大)，跳过
            if cost > *best_costs.get(&class_id).unwrap() {
                continue;
            }
            if let Some(parent_list) = parents.get(&class_id) {
                for &(parent_cid, parent_node_idx) in parent_list {
                    let parent_node = &egraph[parent_cid].nodes[parent_node_idx];
                    // 计算父节点在这个 Specific Node 实现下的 Delay
                    let mut max_child_cost = 0;
                    let mut ready = true;
                    for child in parent_node.children() {
                        let cid = egraph.find(*child);
                        let c_cost = *best_costs.get(&cid).unwrap_or(&u32::MAX);
                        if c_cost == u32::MAX {
                            ready = false;
                            break;
                        }
                        max_child_cost = max(max_child_cost, c_cost);
                    }
                    if ready {
                        let new_cost = max_child_cost.saturating_add(1);
                        let current_best = *best_costs.get(&parent_cid).unwrap();
                        if new_cost < current_best {
                            best_costs.insert(parent_cid, new_cost);
                            worklist.push(Reverse((new_cost, parent_cid)));
                        }
                    }
                }
            }
        }
        let po_ids = po_mapping
            .values()
            .cloned()
            .map(|id| egraph.find(id))
            .collect();
        Self {
            parents,
            baseline_costs: best_costs,
            po_ids,
        }
    }
    /// 核心算法：估算合并两个 Class 后的 Critical Path 减少量
    /// 返回值: gain (>=0)
    fn estimate_union_gain(&self, egraph: &egg::EGraph<Prop, ()>, id_a: Id, id_b: Id) -> i32 {
        let root_a = egraph.find(id_a);
        let root_b = egraph.find(id_b);
        if root_a == root_b {
            return 0;
        }
        let cost_a = *self.baseline_costs.get(&root_a).unwrap_or(&u32::MAX);
        let cost_b = *self.baseline_costs.get(&root_b).unwrap_or(&u32::MAX);
        // 无法合并不可达节点，或者 Cost 相同则无 Timing 收益
        if cost_a == u32::MAX || cost_b == u32::MAX {
            return 0;
        }
        if cost_a == cost_b {
            return 0;
        }
        // 确定 Source (小 Delay) 和 Target (大 Delay)
        // 逻辑上：我们将 Target 替换为 Source
        let (target_id, source_cost) = if cost_a < cost_b {
            (root_b, cost_a)
        } else {
            (root_a, cost_b)
        };
        // --- 增量传播开始 ---
        // temp_costs 只存储受影响节点的 Cost，未受影响的查 baseline_costs
        let mut temp_costs: HashMap<Id, u32> = HashMap::new();
        let mut worklist: BinaryHeap<Reverse<(u32, Id)>> = BinaryHeap::new();
        // 触发更新
        temp_costs.insert(target_id, source_cost);
        worklist.push(Reverse((source_cost, target_id)));
        while let Some(Reverse((cost, class_id))) = worklist.pop() {
            // 剪枝：如果当前路径不是最优
            if let Some(&best) = temp_costs.get(&class_id) {
                if cost > best {
                    continue;
                }
            }
            if let Some(parent_list) = self.parents.get(&class_id) {
                for &(parent_cid, parent_node_idx) in parent_list {
                    let parent_node = &egraph[parent_cid].nodes[parent_node_idx];
                    let mut max_child_cost = 0;
                    let mut ready = true;
                    for child in parent_node.children() {
                        let cid = egraph.find(*child);
                        // [关键] 混合查找：优先查 temp (已更新)，否则查 baseline
                        let c_cost = *temp_costs
                            .get(&cid)
                            .or_else(|| self.baseline_costs.get(&cid))
                            .unwrap_or(&u32::MAX);
                        if c_cost == u32::MAX {
                            ready = false;
                            break;
                        }
                        max_child_cost = max(max_child_cost, c_cost);
                    }

                    if ready {
                        let new_cost = max_child_cost.saturating_add(1);
                        // 父节点的当前最优 Cost (可能是 Baseline，也可能是已更新过的 Temp)
                        let current_best = *temp_costs
                            .get(&parent_cid)
                            .or_else(|| self.baseline_costs.get(&parent_cid))
                            .unwrap_or(&u32::MAX);

                        if new_cost < current_best {
                            temp_costs.insert(parent_cid, new_cost);
                            worklist.push(Reverse((new_cost, parent_cid)));
                        }
                    }
                }
            }
        }

        // --- 计算收益 ---
        let original_critical = self
            .po_ids
            .iter()
            .map(|id| *self.baseline_costs.get(id).unwrap_or(&0))
            .max()
            .unwrap_or(0);

        let new_critical = self
            .po_ids
            .iter()
            .map(|id| {
                *temp_costs
                    .get(id)
                    .unwrap_or_else(|| self.baseline_costs.get(id).unwrap_or(&0))
            })
            .max()
            .unwrap_or(0);

        if new_critical < original_critical {
            (original_critical - new_critical) as i32
        } else {
            0
        }
    }

    /// 识别关键路径上的所有节点 ID
    /// 逻辑：从 Critical POs 开始，反向查找满足 Arrival(child) + 1 == Arrival(parent) 的节点
    fn get_critical_nodes(&self, egraph: &egg::EGraph<Prop, ()>) -> HashSet<Id> {
        let mut critical_nodes = HashSet::new();
        let mut visited = HashSet::new();
        let mut worklist = Vec::new();
        // 1. 找到最大时延 (Critical Delay)
        let max_delay = self
            .po_ids
            .iter()
            .map(|id| *self.baseline_costs.get(id).unwrap_or(&0))
            .max()
            .unwrap_or(0);
        if max_delay == 0 {
            return critical_nodes;
        }
        // 2. 将所有达到最大时延的 PO 加入队列
        for &pid in &self.po_ids {
            if *self.baseline_costs.get(&pid).unwrap_or(&0) == max_delay {
                worklist.push(pid);
            }
        }
        // 3. 反向遍历 (Back-tracing)
        while let Some(curr_id) = worklist.pop() {
            if !visited.insert(curr_id) {
                continue;
            }
            critical_nodes.insert(curr_id);
            let curr_cost = *self.baseline_costs.get(&curr_id).unwrap_or(&0);
            if curr_cost == 0 {
                continue;
            } // 到达 PI/Const
            for node in &egraph[curr_id].nodes {
                for child in node.children() {
                    let child_id = egraph.find(*child);
                    let child_cost = *self.baseline_costs.get(&child_id).unwrap_or(&0);
                    if child_cost + 1 == curr_cost {
                        worklist.push(child_id);
                    }
                }
            }
        }

        critical_nodes
    }
}

pub fn saturated_egraph_to_eqn_with_cycles_with_allpo(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
) -> Result<(String, HashMap<String, String>)> {
    // 0. 预处理 Roots 集合 (为了在 O(1) 时间内判断 is_root)
    let root_set: HashSet<Id> = roots.iter().map(|id| egraph.find(*id)).collect();
    let best_representatives = compute_best_representatives_area(egraph);
    // 1. 状态追踪
    let mut visit_state: HashMap<Id, u8> = HashMap::default();
    let mut equations: Vec<String> = Vec::new();
    let mut inputs: HashSet<String> = HashSet::new();
    let mut cut_inputs: Vec<String> = Vec::new();

    let mut var_to_class_map: HashMap<String, String> = HashMap::default();
    let mut class_var_cache: HashMap<Id, String> = HashMap::default();

    // 2. 核心递归函数
    fn generate(
        prefix: &str,
        class_id: Id,
        egraph: &egg::EGraph<Prop, ()>,
        visit_state: &mut HashMap<Id, u8>,
        equations: &mut Vec<String>,
        inputs: &mut HashSet<String>,
        cut_inputs: &mut Vec<String>,
        var_to_class_map: &mut HashMap<String, String>,
        class_var_cache: &mut HashMap<Id, String>,
        best_representatives: &HashMap<Id, usize>,
    ) -> String {
        let canon_id = egraph.find(class_id);

        // --- A. 状态检查与缓存 ---
        if let Some(&state) = visit_state.get(&canon_id) {
            if state == 2 {
                return class_var_cache.get(&canon_id).cloned().unwrap_or_default();
            }
            if state == 1 {
                // 环路切断：生成辅助输入 cyc_cut_{index}
                let cut_var = format!("z_cyc_cut_{}", cut_inputs.len());
                cut_inputs.push(cut_var.clone());
                return cut_var;
            }
        }
        visit_state.insert(canon_id, 1);

        // --- B. 获取代表节点 ---
        let nodes = &egraph[canon_id].nodes;
        let best_idx = *best_representatives.get(&canon_id).unwrap_or(&0);
        let rep_node = &nodes[best_idx];
        let op_str = rep_node.to_string().replace("\"", "");

        // --- C. 特殊结构节点透传 (Root / Ptr) ---
        if op_str == "&" || op_str == "root" {
            for child_id in rep_node.children() {
                generate(
                    prefix,
                    *child_id,
                    egraph,
                    visit_state,
                    equations,
                    inputs,
                    cut_inputs,
                    var_to_class_map,
                    class_var_cache,
                    best_representatives,
                );
            }
            visit_state.insert(canon_id, 2);
            return String::new();
        }

        // --- 逻辑节点生成 ---
        // 1. 构造变量名：{prefix}c_{ClassID}
        let clean_op = sanitize_op(&op_str);
        let var_name = format!("{}c_{}", prefix, canon_id);

        // 注册
        var_to_class_map.insert(var_name.clone(), canon_id.to_string());
        class_var_cache.insert(canon_id, var_name.clone());

        // 2. 处理叶子
        if rep_node.children().is_empty() {
            let is_const = matches!(op_str.as_str(), "true" | "false" | "0" | "1");
            if is_const {
                let val = if matches!(op_str.as_str(), "true" | "1") {
                    "1"
                } else {
                    "0"
                };
                equations.push(format!("{} = {};", var_name, val));
            } else {
                inputs.insert(op_str.clone());
                equations.push(format!("{} = {};", var_name, op_str));
            }
            visit_state.insert(canon_id, 2);
            return var_name;
        }

        // 3. 处理子节点
        let mut child_vars = Vec::with_capacity(rep_node.children().len());
        for child_id in rep_node.children() {
            let cv = generate(
                prefix,
                *child_id,
                egraph,
                visit_state,
                equations,
                inputs,
                cut_inputs,
                var_to_class_map,
                class_var_cache,
                best_representatives,
            );
            if !cv.is_empty() {
                child_vars.push(cv);
            }
        }

        // 4. 生成方程
        let eqn_expr = match clean_op.as_str() {
            "and" => format!("({} * {})", child_vars[0], child_vars[1]),
            "or" => format!("({} + {})", child_vars[0], child_vars[1]),
            "not" => format!("(!{})", child_vars[0]),
            "apx" => format!("({})", child_vars[0]),
            "xor" => format!("({} ^ {})", child_vars[0], child_vars[1]),
            _ => format!("ERR_{}({})", clean_op, child_vars.join(",")),
        };

        equations.push(format!("{} = {};", var_name, eqn_expr));
        visit_state.insert(canon_id, 2);

        var_name
    }

    // 3. 全量遍历 (Cover Disconnected Components)
    // 首先从 Roots 开始
    for &root_id in &root_set {
        if !visit_state.contains_key(&root_id) {
            generate(
                "r",
                root_id,
                egraph,
                &mut visit_state,
                &mut equations,
                &mut inputs,
                &mut cut_inputs,
                &mut var_to_class_map,
                &mut class_var_cache,
                &best_representatives,
            );
        }
    }
    // 然后遍历所有 Class，补充未访问的部分
    for class in egraph.classes() {
        // 如果该 Class 尚未被访问（说明它是独立的，或者是一个 Root）
        if !visit_state.contains_key(&class.id) {
            generate(
                "f",
                class.id,
                egraph,
                &mut visit_state,
                &mut equations,
                &mut inputs,
                &mut cut_inputs,
                &mut var_to_class_map,
                &mut class_var_cache,
                &best_representatives,
            );
        }
    }

    // 4. 组装 EQN
    let mut content = String::new();

    let mut all_inputs: Vec<String> = inputs.into_iter().collect();
    all_inputs.extend(cut_inputs);
    content.push_str(&format!("INORDER = {};\n", all_inputs.join(" ")));

    // 导出所有有效的逻辑节点作为观察点
    let all_outputs: Vec<String> = var_to_class_map.keys().cloned().collect();
    content.push_str(&format!("OUTORDER = {};\n", all_outputs.join(" ")));

    for eq in equations {
        content.push_str(&eq);
        content.push('\n');
    }

    Ok((content, var_to_class_map))
}

#[derive(Clone, Debug)]
pub struct OriginalNode {
    /// 原始 DAG 中的稳定编号
    pub orig_id: usize,
    /// rewrite 前所属的 canonical class
    pub pre_class: Id,
    /// 原始节点操作符
    pub op: String,
    /// 指向原始 DAG 子节点（不是 class id）
    pub children: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct OriginalChoice {
    /// 原始 DAG 全部节点
    /// 约定：children 总是先于 parent 出现（后序 DFS 构造）
    pub nodes: Vec<OriginalNode>,

    /// rewrite 前 canonical class -> orig_id
    pub pre_class_to_orig: FxHashMap<Id, usize>,

    /// 关键：显式保存 “po_name -> 原始逻辑根 orig_id”
    /// 这样后续任何一轮导出时，都不会因为顺序漂移而把 PO 绑错
    pub po_name_to_root: FxHashMap<String, usize>,
}

impl Default for OriginalChoice {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            pre_class_to_orig: FxHashMap::default(),
            po_name_to_root: FxHashMap::default(),
        }
    }
}

/// 规范化节点操作符字符串
fn normalize_op_str(s: &str) -> String {
    s.replace("\"", "")
}

/// 判断是否为“结构节点”
/// 这类节点只用于在 egraph/eqn 层面组织多输出，不代表真实逻辑门
fn is_structural_op(op: &str) -> bool {
    matches!(op, "concat" | "root" | "&")
}

/// 在 rewrite 前的干净图中，从某个 class 出发，穿透结构节点，拿到真正逻辑根
fn collect_non_structural_orig_roots_from_class(
    egraph: &egg::EGraph<Prop, ()>,
    cid: Id,
    out: &mut Vec<Id>,
) {
    let cid = egraph.find(cid);
    let class = &egraph[cid];
    if class.nodes.is_empty() {
        return;
    }

    // rewrite 前是干净图，每个 class 只有一个 node
    let node = &class.nodes[0];
    let op = normalize_op_str(&node.to_string());

    if is_structural_op(&op) {
        for &ch in node.children() {
            collect_non_structural_orig_roots_from_class(egraph, ch, out);
        }
    } else {
        out.push(cid);
    }
}

/// 收集 rewrite 前原始 DAG。
///
/// 传入的 `sorted_po_entries` 必须已经按 PO 名字排好序。
/// 这个函数会：
/// 1. 从每个 PO 对应的 root 出发
/// 2. 穿透结构节点（concat/root/&）
/// 3. 收集真正逻辑根对应的原始 DAG
/// 4. 显式记录 `po_name -> root_orig_id`
///
/// 这样以后导出 EQN 时，不会再因为“按位置 zip”而发生 PO 整体错位。
pub fn collect_original_structure(
    egraph: &egg::EGraph<Prop, ()>,
    sorted_po_entries: &[(String, Id)],
) -> OriginalChoice {
    fn dfs(
        egraph: &egg::EGraph<Prop, ()>,
        cid: Id,
        nodes: &mut Vec<OriginalNode>,
        pre_class_to_orig: &mut FxHashMap<Id, usize>,
    ) -> usize {
        let cid = egraph.find(cid);

        if let Some(&oid) = pre_class_to_orig.get(&cid) {
            return oid;
        }

        let class = &egraph[cid];
        assert!(
            !class.nodes.is_empty(),
            "collect_original_structure: class {:?} has no nodes",
            cid
        );

        // rewrite 前默认每个 class 只有一个 node
        let node = &class.nodes[0];

        // 后序 DFS：先递归 children，保证 child orig_id < parent orig_id
        let child_orig_ids: Vec<usize> = node
            .children()
            .iter()
            .map(|&ch| dfs(egraph, egraph.find(ch), nodes, pre_class_to_orig))
            .collect();

        let orig_id = nodes.len();
        pre_class_to_orig.insert(cid, orig_id);

        nodes.push(OriginalNode {
            orig_id,
            pre_class: cid,
            op: node.to_string(),
            children: child_orig_ids,
        });

        orig_id
    }

    let mut nodes = Vec::<OriginalNode>::new();
    let mut pre_class_to_orig = FxHashMap::<Id, usize>::default();
    let mut po_name_to_root = FxHashMap::<String, usize>::default();

    for (po_name, po_cid) in sorted_po_entries {
        // 先把结构层穿透到真正逻辑根
        let mut logic_roots = Vec::<Id>::new();
        collect_non_structural_orig_roots_from_class(egraph, *po_cid, &mut logic_roots);

        // 对于“正常多输出电路”，每个 po_name 应该只对应一个真正逻辑根
        if logic_roots.len() != 1 {
            panic!(
                "collect_original_structure: PO {} expands to {} logic roots instead of 1: {:?}",
                po_name,
                logic_roots.len(),
                logic_roots
            );
        }

        let root_cid = logic_roots[0];
        let root_orig_id = dfs(egraph, root_cid, &mut nodes, &mut pre_class_to_orig);

        po_name_to_root.insert(po_name.clone(), root_orig_id);
    }

    OriginalChoice {
        nodes,
        pre_class_to_orig,
        po_name_to_root,
    }
}

type PatternKey = (String, Vec<Id>);

/// 为 saturated egraph 建立一个索引：
/// (op, child canonical classes) -> (所在 canonical class, node idx)
///
/// 用于把 rewrite 前的原始 DAG 节点映射回 saturated egraph。
fn build_saturated_pattern_index(
    egraph: &egg::EGraph<Prop, ()>,
) -> HashMap<PatternKey, (Id, usize)> {
    let mut index = HashMap::<PatternKey, (Id, usize)>::default();

    for class in egraph.classes() {
        let cid = egraph.find(class.id);
        for (idx, node) in class.nodes.iter().enumerate() {
            let key = (
                normalize_op_str(&node.to_string()),
                node.children()
                    .iter()
                    .map(|&ch| egraph.find(ch))
                    .collect::<Vec<_>>(),
            );
            index.entry(key).or_insert((cid, idx));
        }
    }

    index
}

/// 把原始 DAG 的每个 orig_id 映射到 saturated egraph 中的 canonical class。
///
/// 这是“原始骨架”和“重写后图”之间唯一需要的桥梁：
/// 我们并不要求 old class -> new class 一一对应，
/// 只要求每个原始节点 `(op, children)` 在 saturated 图里还能找到落点。
fn map_original_to_saturated_classes(
    egraph: &egg::EGraph<Prop, ()>,
    original: &OriginalChoice,
    pattern_index: &HashMap<PatternKey, (Id, usize)>,
) -> Result<Vec<Id>, String> {
    let mut orig_to_sat = vec![Id::from(0); original.nodes.len()];
    let mut mapped = vec![false; original.nodes.len()];

    for node in &original.nodes {
        let child_sat_classes: Vec<Id> = node
            .children
            .iter()
            .map(|&chid| {
                if !mapped[chid] {
                    Err(format!(
                        "map_original_to_saturated_classes: child orig_id {} of orig_id {} not mapped yet",
                        chid, node.orig_id
                    ))
                } else {
                    Ok(orig_to_sat[chid])
                }
            })
            .collect::<Result<_, _>>()?;

        let key = (normalize_op_str(&node.op), child_sat_classes.clone());

        let (cid, _idx) = pattern_index.get(&key).copied().ok_or_else(|| {
            format!(
                "map_original_to_saturated_classes: cannot find saturated match for orig_id {} op={} child_classes={:?}",
                node.orig_id, node.op, child_sat_classes
            )
        })?;

        orig_to_sat[node.orig_id] = cid;
        mapped[node.orig_id] = true;
    }

    Ok(orig_to_sat)
}

/// 在 saturated egraph 上，只对“非原生 class”做 tree-cost 最小提取。
///
/// 重要语义：
/// - 原生 class 不在这里修改 choice
/// - fake node 若依赖原生 class，则允许直接复用 `rc_*`
/// - 这种依赖不计入 fake 内部 tree cost
/// - 纯 fake 的不可解闭环会保持为 INF，并在导出阶段被忽略
///
/// 返回：
/// - best_repr: fake class 选择到的 node idx
/// - best_cost: fake class 的最小 tree cost
/// - original_sat_classes: 原始骨架在 saturated 图中的落点集合
/// - orig_to_sat: 每个原始节点对应的 saturated class
pub fn compute_best_representatives_original(
    egraph: &egg::EGraph<Prop, ()>,
    original_choice: &OriginalChoice,
) -> Result<(HashMap<Id, usize>, HashMap<Id, u64>, FxHashSet<Id>, Vec<Id>), String> {
    let inf = u64::MAX / 4;

    // 1) 原始 DAG -> saturated class
    let pattern_index = build_saturated_pattern_index(egraph);
    let orig_to_sat = map_original_to_saturated_classes(egraph, original_choice, &pattern_index)?;
    let original_sat_classes: FxHashSet<Id> = orig_to_sat.iter().copied().collect();

    // 2) 只对非原生 class 求最优 tree-cost representative
    let all_classes: Vec<Id> = egraph.classes().map(|c| egraph.find(c.id)).collect();

    let mut best_cost: HashMap<Id, u64> = HashMap::default();
    let mut best_repr: HashMap<Id, usize> = HashMap::default();

    for &cid in &all_classes {
        best_cost.insert(cid, inf);
    }

    // 3) 叶子播种：先给 fake 叶子初始化 cost
    for &cid in &all_classes {
        if original_sat_classes.contains(&cid) {
            continue;
        }

        let class = &egraph[cid];
        let mut local_best: Option<(u64, usize)> = None;

        for (idx, node) in class.nodes.iter().enumerate() {
            let op_str = normalize_op_str(&node.to_string());

            // 结构节点不作为 fake 提取候选
            if is_structural_op(&op_str) {
                continue;
            }

            if node.children().is_empty() {
                let c = node_area_cost(node) as u64;
                match local_best {
                    None => local_best = Some((c, idx)),
                    Some((bc, bidx)) => {
                        if c < bc || (c == bc && idx < bidx) {
                            local_best = Some((c, idx));
                        }
                    }
                }
            }
        }

        if let Some((c, idx)) = local_best {
            best_cost.insert(cid, c);
            best_repr.insert(cid, idx);
        }
    }

    // 4) 迭代松弛，直到收敛
    //    这就是你要的“类似 Dijkstra 的消息传播”
    let max_rounds = all_classes.len().saturating_mul(16).max(64);
    let mut round = 0;

    loop {
        round += 1;
        if round > max_rounds {
            break;
        }

        let mut changed = false;

        for &cid in &all_classes {
            if original_sat_classes.contains(&cid) {
                continue;
            }

            let class = &egraph[cid];

            let mut local_best_cost = inf;
            let mut local_best_idx: Option<usize> = None;

            for (idx, node) in class.nodes.iter().enumerate() {
                let op_str = normalize_op_str(&node.to_string());

                if is_structural_op(&op_str) {
                    continue;
                }

                let mut feasible = true;
                let mut total_cost = node_area_cost(node) as u64;

                for &child in node.children().iter() {
                    let ccid = egraph.find(child);

                    if original_sat_classes.contains(&ccid) {
                        // child 属于原始骨架：
                        // 允许 fake 节点复用 rc_*，但不计入 fake 内部 tree cost
                        continue;
                    }

                    let c = *best_cost.get(&ccid).unwrap_or(&inf);
                    if c >= inf {
                        feasible = false;
                        break;
                    }
                    total_cost = total_cost.saturating_add(c);
                }

                if !feasible {
                    continue;
                }

                match local_best_idx {
                    None => {
                        local_best_cost = total_cost;
                        local_best_idx = Some(idx);
                    }
                    Some(prev_idx) => {
                        if total_cost < local_best_cost
                            || (total_cost == local_best_cost && idx < prev_idx)
                        {
                            local_best_cost = total_cost;
                            local_best_idx = Some(idx);
                        }
                    }
                }
            }

            if let Some(idx) = local_best_idx {
                let old_cost = *best_cost.get(&cid).unwrap_or(&inf);
                let old_idx = best_repr.get(&cid).copied();

                if local_best_cost < old_cost
                    || (local_best_cost == old_cost && old_idx != Some(idx))
                {
                    best_cost.insert(cid, local_best_cost);
                    best_repr.insert(cid, idx);
                    changed = true;
                }
            }
        }

        if !changed {
            break;
        }
    }

    let extractable_fake_count = all_classes
        .iter()
        .filter(|&&cid| {
            !original_sat_classes.contains(&cid)
                && best_cost.get(&cid).copied().unwrap_or(inf) < inf
        })
        .count();

    Ok((best_repr, best_cost, original_sat_classes, orig_to_sat))
}

fn collect_reachable_extracted_classes(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    best_representatives: &HashMap<Id, usize>,
) -> FxHashSet<Id> {
    fn dfs(
        egraph: &egg::EGraph<Prop, ()>,
        cid: Id,
        best_representatives: &HashMap<Id, usize>,
        visited: &mut FxHashSet<Id>,
    ) {
        let cid = egraph.find(cid);
        if !visited.insert(cid) {
            return;
        }

        let Some(&idx) = best_representatives.get(&cid) else {
            return;
        };

        let node = &egraph[cid].nodes[idx];
        let op_str = normalize_op_str(&node.to_string());

        if is_structural_op(&op_str) {
            for &ch in node.children() {
                dfs(egraph, ch, best_representatives, visited);
            }
            return;
        }

        for &ch in node.children() {
            dfs(egraph, ch, best_representatives, visited);
        }
    }

    let mut visited = FxHashSet::default();
    for &root in roots {
        dfs(egraph, root, best_representatives, &mut visited);
    }
    visited
}

fn emit_extracted_class(
    class_id: Id,
    egraph: &egg::EGraph<Prop, ()>,
    visit_state: &mut HashMap<Id, u8>,
    equations: &mut Vec<String>,
    inputs: &mut HashSet<String>,
    var_to_class_map: &mut HashMap<String, String>,
    class_var_cache: &mut HashMap<Id, String>,
    best_representatives: &HashMap<Id, usize>,
    best_costs: Option<&HashMap<Id, u64>>,
    rc_class_to_var: &HashMap<Id, String>,
    emit_prefix: &str, // "rc" or "fc"
    inf: u64,
) -> Option<String> {
    let canon_id = egraph.find(class_id);

    // 若该 class 已经有固定 rc 绑定，直接复用
    if let Some(v) = rc_class_to_var.get(&canon_id) {
        return Some(v.clone());
    }

    if let Some(costs) = best_costs {
        if costs.get(&canon_id).copied().unwrap_or(inf) >= inf {
            return None;
        }
    }

    if let Some(&state) = visit_state.get(&canon_id) {
        if state == 2 {
            return class_var_cache.get(&canon_id).cloned();
        }
        if state == 1 {
            return None;
        }
    }
    visit_state.insert(canon_id, 1);

    let best_idx = best_representatives.get(&canon_id).copied()?;
    let rep_node = &egraph[canon_id].nodes[best_idx];
    let op_str = normalize_op_str(&rep_node.to_string());

    if is_structural_op(&op_str) {
        let mut last = None;
        for &child_id in rep_node.children() {
            last = emit_extracted_class(
                child_id,
                egraph,
                visit_state,
                equations,
                inputs,
                var_to_class_map,
                class_var_cache,
                best_representatives,
                best_costs,
                rc_class_to_var,
                emit_prefix,
                inf,
            )
            .or(last);
        }
        visit_state.insert(canon_id, 2);
        return last;
    }

    let clean_op = sanitize_op(&op_str);
    let var_name = format!("{}_{}", emit_prefix, canon_id);
    var_to_class_map.insert(var_name.clone(), canon_id.to_string());
    class_var_cache.insert(canon_id, var_name.clone());

    if rep_node.children().is_empty() {
        let is_const = matches!(op_str.as_str(), "true" | "false" | "0" | "1");
        if is_const {
            let val = if matches!(op_str.as_str(), "true" | "1") {
                "1"
            } else {
                "0"
            };
            equations.push(format!("{} = {};", var_name, val));
        } else {
            inputs.insert(op_str.clone());
            equations.push(format!("{} = {};", var_name, op_str));
        }
        visit_state.insert(canon_id, 2);
        return Some(var_name);
    }

    let mut child_vars = Vec::new();
    for &child_id in rep_node.children() {
        let cv = emit_extracted_class(
            child_id,
            egraph,
            visit_state,
            equations,
            inputs,
            var_to_class_map,
            class_var_cache,
            best_representatives,
            best_costs,
            rc_class_to_var,
            emit_prefix,
            inf,
        )?;
        child_vars.push(cv);
    }

    let eqn_expr = match clean_op.as_str() {
        "and" => {
            if child_vars.len() != 2 {
                format!("ERR_and({})", child_vars.join(","))
            } else {
                format!("({} * {})", child_vars[0], child_vars[1])
            }
        }
        "or" => {
            if child_vars.len() != 2 {
                format!("ERR_or({})", child_vars.join(","))
            } else {
                format!("({} + {})", child_vars[0], child_vars[1])
            }
        }
        "not" => {
            if child_vars.len() != 1 {
                format!("ERR_not({})", child_vars.join(","))
            } else {
                format!("(!{})", child_vars[0])
            }
        }
        "apx" => {
            if child_vars.len() != 1 {
                format!("ERR_apx({})", child_vars.join(","))
            } else {
                format!("({})", child_vars[0])
            }
        }
        "apx_not" => {
            if child_vars.len() != 1 {
                format!("ERR_apx_not({})", child_vars.join(","))
            } else {
                format!("(!{})", child_vars[0])
            }
        }
        "xor" => {
            if child_vars.len() != 2 {
                format!("ERR_xor({})", child_vars.join(","))
            } else {
                format!("({} ^ {})", child_vars[0], child_vars[1])
            }
        }
        _ => format!("ERR_{}({})", clean_op, child_vars.join(",")),
    };

    equations.push(format!("{} = {};", var_name, eqn_expr));
    visit_state.insert(canon_id, 2);
    Some(var_name)
}

pub fn saturated_egraph_to_eqn_with_cycles(
    egraph: &egg::EGraph<Prop, ()>,
    po_mapping: &HashMap<String, Id>,
    original_choice: Option<&OriginalChoice>,
    export_union_candidates: Option<(&PathBuf, usize)>,
    only_export_const_fc: bool,
) -> Result<(String, String, String), String> {
    let inf = u64::MAX / 4;
    // 当前轮 PO 按名字排序，保证确定性
    let mut sorted_po_entries: Vec<(&String, &Id)> = po_mapping.iter().collect();
    sorted_po_entries.sort_by_key(|(name, _)| *name);

    let mut equations: Vec<String> = Vec::new();
    let mut inputs: HashSet<String> = HashSet::new();
    let mut var_to_class_map: HashMap<String, String> = HashMap::default();
    let mut final_out_names = Vec::<String>::new();

    // ============================================================
    // Part A. 准备 representative / rc class 集
    // ============================================================
    let (best_representatives, best_costs, representative_rc_classes, orig_to_sat) =
        if let Some(orig) = original_choice {
            compute_best_representatives_original(egraph, orig)?
        } else {
            let repr = compute_best_representatives_depth(egraph);

            let po_roots: Vec<Id> = sorted_po_entries
                .iter()
                .map(|(_, &cid)| egraph.find(cid))
                .collect();

            let rc_classes = collect_reachable_extracted_classes(egraph, &po_roots, &repr);

            (repr, HashMap::default(), rc_classes, Vec::new())
        };

    // class -> rc variable name
    let mut rc_class_to_var: HashMap<Id, String> = HashMap::default();

    if let Some(orig) = original_choice {
        for (orig_id, &cid) in orig_to_sat.iter().enumerate() {
            let op = normalize_op_str(&orig.nodes[orig_id].op);
            if is_structural_op(&op) {
                continue;
            }
            rc_class_to_var
                .entry(cid)
                .or_insert_with(|| format!("rc_{}", orig_id));
        }
    } else {
        for &cid in &representative_rc_classes {
            rc_class_to_var.insert(cid, format!("rc_{}", cid));
        }
    }

    // ============================================================
    // Part B. 导出 rc_*
    // ============================================================
    let mut generated_orig_vars: Vec<Option<String>> = match original_choice {
        Some(orig) => vec![None; orig.nodes.len()],
        None => Vec::new(),
    };

    if let Some(orig) = original_choice {
        // 1) 按原始 DAG 导出 rc_<orig_id>
        for node in &orig.nodes {
            let var_name = format!("rc_{}", node.orig_id);
            generated_orig_vars[node.orig_id] = Some(var_name.clone());

            let op_str = normalize_op_str(&node.op);
            let clean_op = sanitize_op(&op_str);

            // 结构节点不生成逻辑方程
            if is_structural_op(&op_str) {
                continue;
            }

            if node.children.is_empty() {
                let is_const = matches!(op_str.as_str(), "true" | "false" | "0" | "1");
                if is_const {
                    let val = if matches!(op_str.as_str(), "true" | "1") {
                        "1"
                    } else {
                        "0"
                    };
                    equations.push(format!("{} = {};", var_name, val));
                } else {
                    inputs.insert(op_str.clone());
                    equations.push(format!("{} = {};", var_name, op_str));
                }
            } else {
                let child_vars: Vec<String> = node
                    .children
                    .iter()
                    .map(|&chid| {
                        generated_orig_vars[chid]
                            .clone()
                            .unwrap_or_else(|| format!("rc_{}", chid))
                    })
                    .collect();

                let eqn_expr = match clean_op.as_str() {
                    "and" => {
                        if child_vars.len() != 2 {
                            format!("ERR_and({})", child_vars.join(","))
                        } else {
                            format!("({} * {})", child_vars[0], child_vars[1])
                        }
                    }
                    "or" => {
                        if child_vars.len() != 2 {
                            format!("ERR_or({})", child_vars.join(","))
                        } else {
                            format!("({} + {})", child_vars[0], child_vars[1])
                        }
                    }
                    "not" => {
                        if child_vars.len() != 1 {
                            format!("ERR_not({})", child_vars.join(","))
                        } else {
                            format!("(!{})", child_vars[0])
                        }
                    }
                    "apx" => {
                        if child_vars.len() != 1 {
                            format!("ERR_apx({})", child_vars.join(","))
                        } else {
                            format!("({})", child_vars[0])
                        }
                    }
                    "apx_not" => {
                        if child_vars.len() != 1 {
                            format!("ERR_apx_not({})", child_vars.join(","))
                        } else {
                            format!("(!{})", child_vars[0])
                        }
                    }
                    "xor" => {
                        if child_vars.len() != 2 {
                            format!("ERR_xor({})", child_vars.join(","))
                        } else {
                            format!("({} ^ {})", child_vars[0], child_vars[1])
                        }
                    }
                    _ => format!("ERR_{}({})", clean_op, child_vars.join(",")),
                };

                equations.push(format!("{} = {};", var_name, eqn_expr));
            }
        }

        // 2) 按名字绑定 PO
        if orig.po_name_to_root.len() != sorted_po_entries.len() {
            return Err(format!(
                "PO count mismatch: original_choice has {} POs, current po_mapping has {}",
                orig.po_name_to_root.len(),
                sorted_po_entries.len()
            ));
        }

        for (po_name, _) in &sorted_po_entries {
            let &root_orig_id = orig
                .po_name_to_root
                .get(*po_name)
                .ok_or_else(|| format!("missing original root binding for PO {}", po_name))?;

            let root_var = generated_orig_vars[root_orig_id].clone().ok_or_else(|| {
                format!("missing generated var for original root {}", root_orig_id)
            })?;

            equations.push(format!("{} = {};", po_name, root_var));
            final_out_names.push((*po_name).clone());
        }
    } else {
        // None 分支：只把 PO 可达 extracted classes 导出为 rc_*
        let mut rc_visit_state: HashMap<Id, u8> = HashMap::default();
        let mut rc_class_var_cache: HashMap<Id, String> = HashMap::default();
        let empty_rc_map: HashMap<Id, String> = HashMap::default();

        for (po_name, &class_id) in &sorted_po_entries {
            let internal_var = emit_extracted_class(
                class_id,
                egraph,
                &mut rc_visit_state,
                &mut equations,
                &mut inputs,
                &mut var_to_class_map,
                &mut rc_class_var_cache,
                &best_representatives,
                None,
                &empty_rc_map,
                "rc",
                inf,
            )
            .ok_or_else(|| format!("failed to generate PO {}", po_name))?;

            equations.push(format!("{} = {};", po_name, internal_var));
            final_out_names.push((*po_name).clone());
        }
    }

    // ============================================================
    // Part C. 导出非 rc 的 extracted fake 逻辑 fc_*
    // only_export_const_fc=true 时，只导出 const 0/1 的 fc_*
    // ============================================================
    let mut fake_visit_state: HashMap<Id, u8> = HashMap::default();
    let mut fake_class_var_cache: HashMap<Id, String> = HashMap::default();

    for class in egraph.classes() {
        let cid = egraph.find(class.id);

        // rc 集不再生成 fc
        if representative_rc_classes.contains(&cid) {
            continue;
        }

        // original_choice 分支：只导出可提取 fake
        if original_choice.is_some() && best_costs.get(&cid).copied().unwrap_or(inf) >= inf {
            continue;
        }

        let rep_idx = match best_representatives.get(&cid).copied() {
            Some(i) => i,
            None => continue,
        };
        let rep_node = &egraph[cid].nodes[rep_idx];
        let op_str = normalize_op_str(&rep_node.to_string());
        let clean_op = sanitize_op(&op_str);

        let is_const = matches!(op_str.as_str(), "true" | "false" | "0" | "1");

        // 开关打开时：只保留 const fc
        if only_export_const_fc && !is_const {
            continue;
        }

        let is_pi_leaf = !is_const
            && rep_node.children().is_empty()
            && !is_structural_op(&clean_op)
            && !representative_rc_classes.contains(&cid);

        // 非原始骨架/非PO可达骨架的 PI leaf 不需要额外生成 fc_ 变量
        if !fake_visit_state.contains_key(&cid) && !is_pi_leaf {
            let _ = emit_extracted_class(
                cid,
                egraph,
                &mut fake_visit_state,
                &mut equations,
                &mut inputs,
                &mut var_to_class_map,
                &mut fake_class_var_cache,
                &best_representatives,
                if original_choice.is_some() {
                    Some(&best_costs)
                } else {
                    None
                },
                &rc_class_to_var,
                "fc",
                inf,
            );
        }
    }

    // ============================================================
    // Part D. 输出拼装
    // ============================================================
    let mut content = String::new();

    let mut all_inputs: Vec<String> = inputs.into_iter().collect();
    all_inputs.sort();
    content.push_str(&format!("INORDER = {};\n", all_inputs.join(" ")));

    for eq in equations {
        content.push_str(&eq);
        content.push('\n');
    }

    let mut all_po_outorder_vec: Vec<String> = var_to_class_map.keys().cloned().collect();

    if let Some(orig) = original_choice {
        for node in &orig.nodes {
            let op = normalize_op_str(&node.op);
            if is_structural_op(&op) {
                continue;
            }
            all_po_outorder_vec.push(format!("rc_{}", node.orig_id));
        }
    } else {
        for &cid in &representative_rc_classes {
            all_po_outorder_vec.push(format!("rc_{}", cid));
        }
    }

    all_po_outorder_vec.sort();
    all_po_outorder_vec.dedup();

    let all_po_outorder = format!("{}\n", all_po_outorder_vec.join(" "));
    let real_po_outorder = format!("{}\n", final_out_names.join(" "));

    // ============================================================
    // Part E. union candidates（只从可提取 fake 中找）
    // only_export_const_fc=true 时，也只从 const fc 中找
    // ============================================================
    if let Some((cand_path, target_count)) = export_union_candidates {
        println!(
            "[Info] Starting CRITICAL-AWARE candidate exploration (Target: {})...",
            target_count
        );

        let timing_ctx = TimingAnalysisContext::new(egraph, po_mapping);

        let mut valid_classes: Vec<Id> = Vec::new();
        for class in egraph.classes() {
            let cid = egraph.find(class.id);

            if representative_rc_classes.contains(&cid) {
                continue;
            }

            // original_choice 分支下仍然只从可提取 fake 中找
            if original_choice.is_some() && best_costs.get(&cid).copied().unwrap_or(inf) >= inf {
                continue;
            }

            // 开关打开时：union candidates 也只考虑 const fc
            if only_export_const_fc {
                let rep_idx = match best_representatives.get(&cid).copied() {
                    Some(i) => i,
                    None => continue,
                };
                let rep_node = &egraph[cid].nodes[rep_idx];
                let op_str = normalize_op_str(&rep_node.to_string());
                let is_const = matches!(op_str.as_str(), "true" | "false" | "0" | "1");
                if !is_const {
                    continue;
                }
            }

            let cost = *timing_ctx.baseline_costs.get(&cid).unwrap_or(&0);
            if cost != u32::MAX && cost != 0 {
                valid_classes.push(cid);
            }
        }

        let critical_set = timing_ctx.get_critical_nodes(egraph);
        let critical_classes: Vec<Id> = valid_classes
            .iter()
            .filter(|id| critical_set.contains(id))
            .copied()
            .collect();

        println!(
            "[Info] Pool Size: Total={}, Critical={}",
            valid_classes.len(),
            critical_classes.len()
        );

        let mut candidates: Vec<(String, String, i32)> = Vec::new();
        let mut rng = rand::thread_rng();
        let max_attempts = target_count * 2;
        let mut attempts = 0;
        let mut seen_pairs: HashSet<(Id, Id)> = HashSet::new();

        if valid_classes.len() >= 2 {
            while candidates.len() < target_count && attempts < max_attempts {
                attempts += 1;

                let use_critical = !critical_classes.is_empty() && rng.gen_bool(0.8);
                let id_a = if use_critical {
                    *critical_classes.choose(&mut rng).unwrap()
                } else {
                    *valid_classes.choose(&mut rng).unwrap()
                };
                let id_b = *valid_classes.choose(&mut rng).unwrap();

                if id_a == id_b {
                    continue;
                }

                let pair_key = if id_a < id_b {
                    (id_a, id_b)
                } else {
                    (id_b, id_a)
                };
                if seen_pairs.contains(&pair_key) {
                    continue;
                }
                seen_pairs.insert(pair_key);

                let name_a = format!("fc_{}", egraph.find(id_a));
                let name_b = format!("fc_{}", egraph.find(id_b));

                let gain = timing_ctx.estimate_union_gain(egraph, id_a, id_b);
                if gain > 0 {
                    candidates.push((name_a, name_b, gain));
                }
            }
        }

        candidates.sort_by(|a, b| b.2.cmp(&a.2));

        if let Ok(mut file) = File::create(&cand_path) {
            for (name_a, name_b, gain) in candidates.iter().take(target_count) {
                writeln!(file, "{} {} {}", name_a, name_b, gain).map_err(|e| e.to_string())?;
            }
            println!(
                "[Info] Evaluated {} pairs, found {} candidates. Exported.",
                seen_pairs.len(),
                candidates.len()
            );
        }
    }

    Ok((content, real_po_outorder, all_po_outorder))
}


/// 从刚刚解析完毕的原生 EGraph 中收集原始拓扑作为黄金种子
pub fn collect_golden_choices(
    egraph: &egg::EGraph<Prop, ()>,
) -> HashMap<egg::Id, Prop> {
    let mut golden_choices = HashMap::new();
    
    // 遍历当前图中的所有等价类
    for class in egraph.classes() {
        // 因为还没有进行重写饱和，此时每个 class 里通常只有 1 个 node。
        // 如果因为 hash consing 出现了复用合并，取第一个即可，它们在结构上是等价的。
        if let Some(node) = class.nodes.first() {
            // 记录：这个等价类 (class.id) 最初是由哪个门 (node) 构成的
            golden_choices.insert(class.id, node.clone());
        }
    }
    
    println!("  >> [信息] 成功捕获原始拓扑，共收集 {} 个原生节点作为 Golden Choices", golden_choices.len());
    
    golden_choices
}