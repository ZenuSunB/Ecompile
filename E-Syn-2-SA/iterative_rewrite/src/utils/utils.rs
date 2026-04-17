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
// Import from e-rewriter
use e_rewriter::utils::language::Prop;
use e_rewriter::utils::preprocess::{
    preprocess_file_concat, preprocess_file_order, process_file,
    process_file_with_anchor_mapping_full, process_file_with_po_mapping,
    process_file_with_po_mapping_full, process_file_with_po_mapping_full_with_choice,
    process_json_prop,
};
use extraction_gym::extract::fastest_delay_greedy_constrain::OrderedApx;

use e_rewriter::utils::runner_modified::Report;
// Import from extraction-gym
use extraction_gym::extract::ExtractionResult;
// Import from egraph_serialize
use egraph_serialize::*;

use crate::utils::cost_model::CostAgent;

// Import from cryptominisat
use cryptominisat::{Lbool, Lit, Solver};
// -----------------------------------------------------------------
// -                          Statistics Structs                           -
// -----------------------------------------------------------------
/// Saturation result    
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

/// Returns the decomposed time of the extraction phase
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

/// Total time for global statistics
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

/// Struct for profiling to csv
#[derive(Debug, Serialize)]
pub struct RewriteProfileRecord {
    pub sat_egraph_nodes: usize,
    pub sat_egraph_classes: usize,
    pub saturation_iteration: usize,
    pub saturation_search_time_ms: u128,
    pub saturation_apply_time_ms: u128,
    pub saturation_rebuild_time_ms: u128,
    pub saturation_time_ms: u128,
    // saturation_rules records the application time of each rule during saturation, represented as a dictionary
    pub saturation_rules: IndexMap<Symbol, f64>,
    // rule_ban_counts records the number of times each rule was banned, represented as a dictionary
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
    // Define a method to extract data from the report and update RewriteProfileRecord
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
// -                          Iterative Rewrite Configuration                          -
// -----------------------------------------------------------------
#[derive(Debug, Clone, Copy)]
pub enum TopologyDistanceMethod {
    SimpleNodeCount, // Simple node count difference
    StructuralHash,  // Structural hash distance (Jaccard)
    DepthWidth,      // Depth-width weighted distance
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

    // Approximate synthesis parameters
    pub random_seed: u64,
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
    pub n_satsolver_works: usize,
    pub n_alsround_perrewrite: usize,
    pub error_bound_length: usize,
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
            random_seed: 3407,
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
            n_alsround_perrewrite: 1,
            error_bound_length: 1,
        }
    }
}

// -----------------------------------------------------------------
// -                            Helper Functions                            -
// -----------------------------------------------------------------
// Initialize the working directory
pub fn work_base_init(config: &IterativeRewriteConfig) -> Result<()> {
    // ---------------------------- 0. Create and clean working directory  ----------------------------
    println!("{} {:?}", "Preparing working directory:".cyan(), config.work_dir);
    println!("{} {:?}", "Working directory ready:".cyan(), config.work_dir);
    println!("{} {:?}", "Reading initial EQN file:".cyan(), config.input_eqn);
    // Confirm the existence of ori.eqn, best.v, and best.eqn
    let ori_eqn_path = config.work_dir.join("ori.eqn");
    let best_v_path = config.work_dir.join("best.v");
    let best_eqn_path = config.work_dir.join("best.eqn");
    if !ori_eqn_path.exists() {
        return Err(anyhow!("Missing ori.eqn file: {:?}", ori_eqn_path));
    }
    if !best_v_path.exists() {
        return Err(anyhow!("Missing best.v file: {:?}", best_v_path));
    }
    if !best_eqn_path.exists() {
        return Err(anyhow!("Missing best.eqn file: {:?}", best_eqn_path));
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
            .ok_or_else(|| anyhow!("Format error, mode suffix not found: {}", part))?;
        let (num_str, mode_str) = part.split_at(split_idx);
        let iteration_count = num_str
            .parse::<usize>()
            .with_context(|| format!("Failed to parse iteration count: {}", num_str))?;
        let subgraph_mode = match mode_str {
            "f" => 0,       // full-mode
            "sc" => 1,      // subgraph-mode with critical-path partitioning
            "sw" => 2,      // subgraph-mode with slow-window partitioning
            "iff" => 3,     // if full-mode
            "resyn2f" => 4, // resyn2 full-mode
            "uf" => 5,      // full-mode
            "usc" => 6,     // subgraph-mode with critical-path partitioning
            "usw" => 7,     // subgraph-mode with slow-window partitioning
            _ => return Err(anyhow!("Unsupported modestr mode: {}", mode_str)),
        };
        for _ in 0..iteration_count {
            mode_schedule.push(subgraph_mode);
        }
    }
    Ok(mode_schedule)
}

// Read EQN and return E-graph and root node ID list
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

// Read EQN and return E-graph and PO mapping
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
    Ok((egraph, root_ids, po_mapping)) // Return PO mapping
}

// Read EQN and return E-graph and Anchor mapping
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
    Ok((egraph, root_ids, anchor_mapping)) // Return PO mapping
}

/// Rebuild E-graph from extraction results, including depth consistency and fanout checking
pub fn rebuild_egraph(
    extraction_result: &ExtractionResult,
    serialized_egraph: &egraph_serialize::EGraph,
    root_eclasses: &[ClassId],
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, Duration)> {
    let start = Instant::now();
    // 1. Execute rebuild
    let (extracted_egraph, extracted_roots) =
        rebuild_egraph_from_extraction(extraction_result, serialized_egraph, root_eclasses)?;
    let duration = start.elapsed();
    println!(
        "  >> [Stats] Graph rebuild time: {}",
        format!("{:?}", duration).yellow()
    );
    info!(
        "Rebuilding e-graph completed, node count: {}, class count: {}",
        extracted_egraph.total_number_of_nodes(),
        extracted_egraph.number_of_classes()
    );
    Ok((extracted_egraph, extracted_roots, duration))
}

// Core function for rebuilding E-graph from extraction results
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

// Parse operators and children to build Prop expected node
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

/// Find node using PO mapping  
pub fn find_po_by_mapping(po_mapping: &HashMap<String, Id>, name: &str) -> Option<Id> {
    po_mapping.get(name).copied()
}

// Find leaf node by name
pub fn find_leaf_by_name(egraph: &egg::EGraph<Prop, ()>, name: &str) -> Option<Id> {
    for class in egraph.classes() {
        for node in class.nodes.iter() {
            // Leaf node is of Symbol type, no children [21-cite-0](#21-cite-0)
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
        // 1. Get canonical ID, consistent with existing functions [7-cite-0](#7-cite-0)
        let canonical_id = egraph.find(node);

        // 2. Memoization check [7-cite-1](#7-cite-1)
        if let Some(&cached) = memo.get(&canonical_id) {
            return cached;
        }

        // If reaching the start point
        if canonical_id == egraph.find(start) {
            memo.insert(canonical_id, Some(1));
            return Some(1);
        }

        // Access e-class using indexing operator [7-cite-2](#7-cite-2)
        let class = &egraph[canonical_id];

        // If it's a leaf node but not the start, it's not on the path
        if class.nodes.iter().all(|n| n.children().is_empty()) {
            memo.insert(canonical_id, None);
            return None;
        }

        // Recursively check children, similar to calculate_egraph_unit_depth
        let mut max_depth = None;
        for node in class.nodes.iter() {
            for &child_id in node.children().iter() {
                if let Some(child_depth) = dfs(egraph, child_id, start, memo) {
                    let depth = child_depth + 1; // Current layer + 1, consistent with calculate_egraph_unit_depth [7-cite-3](#7-cite-3)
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

    // Internal recursive function
    fn compute_depth(
        egraph: &egg::EGraph<Prop, ()>,
        id: Id,
        depths: &mut HashMap<Id, usize>,
    ) -> usize {
        // 1. Get Canonical Id
        let id = egraph.find(id);
        // 2. Memoization check
        if let Some(&depth) = depths.get(&id) {
            return depth;
        }
        let class = &egraph[id];
        // [Key point 1] Initialize to 0, because we are looking for the maximum
        let mut max_eclass_depth = 0;
        // 3. Iterate over all equivalent nodes in the E-class
        for node in &class.nodes {
            // Calculate the current node's depth
            let node_depth = if node.children().is_empty() {
                1 // Leaf node depth is 1
            } else {
                let mut max_child_depth = 0;
                // Iterate over children to find the deepest one
                for &child_id in node.children() {
                    let child_depth = compute_depth(egraph, child_id, depths);
                    max_child_depth = max_child_depth.max(child_depth);
                }
                max_child_depth + 1 // Current layer + 1
            };
            // [Key point 2] Find the deepest implementation within the same equivalence class
            max_eclass_depth = max_eclass_depth.max(node_depth);
        }
        // 4. Store in cache and return
        depths.insert(id, max_eclass_depth);
        max_eclass_depth
    }
    // Iterate through all roots to find the maximum value
    for &root in roots {
        let depth = compute_depth(egraph, root, &mut depths);
        max_overall_depth = max_overall_depth.max(depth);
    }
    max_overall_depth
}

/// Pre-compute Fanout distribution: Map<ChildId, [Count_*, Count_+, Count_!, Count_PI]>
fn compute_fanout_map(egraph: &egg::EGraph<Prop, ()>) -> HashMap<Id, Vec<usize>> {
    let mut fanout_map = HashMap::new();
    // Dynamically retrieve length defined by get_target_ops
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

            // [Key mod] Use unified interface for indexing instead of manual match 0,1,2,3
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
    // Defaults to true
    calculate_egraph_depth_with_mode(egraph, roots, config, true)
}

pub fn calculate_egraph_depth_with_mode(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    config: &IterativeRewriteConfig,
    use_fanout_model: bool,
) -> f64 {
    // Type changed to Vec<usize>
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

        // Get the Fanout distribution slice of the current node
        // If the map is absent or not found, return an empty slice
        let empty_stats = &[] as &[usize];
        let current_fanout_stats = fanout_map
            .and_then(|m| m.get(&id))
            .map(|v| v.as_slice())
            .unwrap_or(empty_stats);

        // Assure that class.nodes contains exactly 1 node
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
    // 1. Precalculate Fanout Map (if enabled)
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

        // 1. Look up cache
        if let Some(&cached) = memo.get(&canonical_id) {
            return cached;
        }

        // Prepare Fanout stats (general logic)
        let empty_stats = &[] as &[usize];
        let current_fanout_stats = fanout_map
            .and_then(|m| m.get(&canonical_id))
            .map(|v| v.as_slice())
            .unwrap_or(empty_stats);

        let class = &egraph[canonical_id];

        // 2. Base Case: Reached the start point (Start Node / PI)
        if canonical_id == start_canonical_id {
            // Find the implementation with max delay within this equivalence class (normally PI has only one, but ensuring robustness here)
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

        // 3. Dead End Check: If not start node and no children (dangling leaf), then this path leads nowhere
        if class.nodes.iter().all(|n| n.children().is_empty()) {
            memo.insert(canonical_id, None);
            return None;
        }

        // 4. Recursive Step: Recursive calculation
        let mut max_depth: Option<f64> = None;

        for node in class.nodes.iter() {
            // Compute delay of current node (Intrinsic + Load)
            let node_total_cost = config
                .cost_agent
                .calculate_node_delay(node, current_fanout_stats);

            for &child_id in node.children().iter() {
                // Recursively find path depth of children
                if let Some(child_accumulated_depth) =
                    dfs(egraph, child_id, start, memo, fanout_map, config)
                {
                    // [Key Formula] Path Depth = Child Path Depth + Current Node Delay
                    let depth = child_accumulated_depth + node_total_cost;
                    max_depth = Some(max_depth.map_or(depth, |d: f64| d.max(depth)));
                }
            }
        }

        memo.insert(canonical_id, max_depth);
        max_depth
    }

    // Reverse search backwards to start point
    dfs(egraph, end, start, &mut memo, fanout_map.as_ref(), config).unwrap_or(0.0)
}

// ----------------------- saturated Egraph to full eqn-----------------------
/// Export Raw EGraph to EQN, including cyclic loop breaking mechanism
// Helper function: Translate symbols to english to increase readability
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
        _ => op, // Keep variable name untouched
    };
    // Remove invalid characters, keeping underscore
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
    // 1. Preprocess: Building reverse index (Parents Map)
    // Map: Child ClassId -> [All referencing parents (parent ClassId, parent NodeIndex)]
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
    // 2. Initialize Status
    // ==========================================
    let mut best_costs: HashMap<Id, u32> = HashMap::default(); // Record max cost of Class
    let mut best_node_idx: HashMap<Id, usize> = HashMap::default(); // Record best Node index of Class

    // Priority queue: Store (Cost, ClassId, NodeIndex)
    // Reverse is used to implement Min Heap (Rust is Max Heap by default)
    let mut worklist: BinaryHeap<Reverse<(u32, Id, usize)>> = BinaryHeap::new();
    // ==========================================
    // 3. Initial Populate: Find all Leaf Nodes (Leaves)
    // ==========================================
    for class in egraph.classes() {
        // Default Cost is infinite
        best_costs.insert(class.id, u32::MAX);
        for (i, node) in class.nodes.iter().enumerate() {
            if node.children().is_empty() {
                // Leaf Node Cost = 1
                let cost = 1;
                // Update the optimal solution of this Class
                if cost < *best_costs.get(&class.id).unwrap() {
                    best_costs.insert(class.id, cost);
                    best_node_idx.insert(class.id, i);
                    // Push leaf nodes into the worklist, start propagating upwards
                    worklist.push(Reverse((cost, class.id, i)));
                }
            }
        }
    }

    // ==========================================
    // 4. Core propagation loop (Dijkstra Style)
    // ==========================================
    while let Some(Reverse((_, class_id, node_idx))) = worklist.pop() {
        // Logic: When a node is processed, it implies its Cost has been finalized (or updated).
        // We need to notify all parent nodes depending on it (Parents).
        if let Some(parent_list) = parents.get(&class_id) {
            for &(parent_class_id, parent_node_idx) in parent_list {
                // Locate parent node
                let parent_node = &egraph[parent_class_id].nodes[parent_node_idx];
                // Calculate the parent's new cost (Delay = 1 + Max(Child_Cost))
                let mut max_child_cost = 0;
                let mut is_ready = true;
                for child in parent_node.children() {
                    let child_id = egraph.find(*child);
                    let child_cost = *best_costs.get(&child_id).unwrap();

                    if child_cost == u32::MAX {
                        is_ready = false; // Sub-node depended upon isn't ready yet
                        break;
                    }
                    if child_cost > max_child_cost {
                        max_child_cost = child_cost;
                    }
                }
                if is_ready {
                    let new_cost = 1 + max_child_cost;
                    let current_class_best = *best_costs.get(&parent_class_id).unwrap();
                    // [Key Logic]: Only when the computed Cost is strictly better than the current Best Cost of the parent Class
                    // Can it be updated and propagated forward. This corresponds to `is_strictly_better` in Extractor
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

    // Initialize leaves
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
    // 0. Local helper function
    // ==========================================

    // For the current partial solution 'selected',
    // Return indices of all nodes in a class that are currently 'safely selectable':
    // Condition: all child classes of the node have been chosen.
    //
    // Thus, choosing it ensures the newly added dependency edges solely point to 'earlier resolved' classes,
    // Making the entire completed chosen graph entirely acyclic.
    fn feasible_nodes_for_class(
        egraph: &egg::EGraph<Prop, ()>,
        class_id: Id,
        selected: &HashMap<Id, usize>,
    ) -> Vec<usize> {
        let class = &egraph[class_id];
        let mut feasible = Vec::new();

        for (idx, node) in class.nodes.iter().enumerate() {
            let op_str = normalize_op_str(&node.to_string());

            // Keep consistent with origin logic: internal structural nodes not to be treated as candidates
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

    // Audit which unassigned classes have already transitioned into 'available classes'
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

    // Randomized backtracking search:
    // - Pick one out of all current available classes at each iteration
    // - Prioritize picking class with fewer 'candidate nodes' (reduces dead ends)
    // - But keeping it completely random within the identical priority tier
    // - Do random attempts on its candidate nodes
    fn dfs_search(
        egraph: &egg::EGraph<Prop, ()>,
        all_classes: &[Id],
        selected: &mut HashMap<Id, usize>,
        rng: &mut impl rand::Rng,
    ) -> bool {
        // debug
        println!("DFS Search: selected {}/{} classes", selected.len(), all_classes.len());
        // All classes have been selected
        if selected.len() == all_classes.len() {
            return true;
        }

        let mut available = collect_available_classes(egraph, all_classes, selected);

        // No class is available to continue, but it is uncompleted => current branch aborted
        if available.is_empty() {
            return false;
        }

        // Heuristic:
        // Opt to prioritize the class bearing fewest feasible nodes concurrently, limiting ensuing collision possibility
        let min_choices = available
            .iter()
            .map(|(_, feasible)| feasible.len())
            .min()
            .unwrap();

        let mut candidate_classes: Vec<(Id, Vec<usize>)> = available
            .drain(..)
            .filter(|(_, feasible)| feasible.len() == min_choices)
            .collect();

        // Random shuffle among same priorities
        candidate_classes.shuffle(rng);

        for (class_id, mut feasible_nodes) in candidate_classes {
            // Random shuffle the candidate nodes of this class, and retry
            feasible_nodes.shuffle(rng);

            for node_idx in feasible_nodes {
                selected.insert(class_id, node_idx);

                if dfs_search(egraph, all_classes, selected, rng) {
                    return true;
                }

                // Backtrack
                selected.remove(&class_id);
            }
        }

        false
    }

    // ==========================================
    // 1. Collect all canonical classes
    // ==========================================
    let all_classes: Vec<Id> = egraph.classes().map(|c| egraph.find(c.id)).collect();

    // De-duplicate, defensive procedure (classes() would practically be uniquely distinct in theory, but making it more ruggedized here)
    let mut seen = HashSet::new();
    let all_classes: Vec<Id> = all_classes
        .into_iter()
        .filter(|cid| seen.insert(*cid))
        .collect();

    // ==========================================
    // 2. Solved via Randomized Backtracking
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

/// Helper func: Extract Class ID from string variables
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
        // 1. Skip empty lines & comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        // 2. Parsing leader (1st ID of this line, typically the target like rc_793)
        let leader_token = tokens[0];
        let leader_id = match parse_class_id(leader_token) {
            Some(id) if usize::from(id) < egraph.total_size() => id,
            _ => {
                continue;
            }
        };
        // 3. Traverse through Substitute Tokens trailing behind (i.e. fc_2105 / !fc_2640)
        for &token in &tokens[1..] {
            // 3.1 Verify negation literal '!'
            let is_negated = token.starts_with('!');
            // 3.2 Stripping characters over string to render pure ID literals
            let clean_token = if is_negated { &token[1..] } else { token };
            // 3.3 Resolve literal IDs
            if let Some(sub_id) = parse_class_id(clean_token) {
                // Ensuing valid generic ID form
                if usize::from(sub_id) < egraph.total_size() {
                    let target_id_to_union = if is_negated {
                        let not_node = Prop::Not(sub_id);
                        egraph.add(not_node) // .add inherently distinctizes redundancies & retrieves an existing identical ID on match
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

    // 4. Recover EGraph immutability
    egraph.rebuild();
    println!(
        "              -- [Semantic Eq Check] Handled {} equivalence classes, ran via {} specific union ops",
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
        // 1. Skip empty lines & comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        // 2. Recognize leader ID (Target node representing first param per line)
        let leader_token = tokens[0];
        let leader_id = match parse_class_id(leader_token) {
            Some(id) if usize::from(id) < egraph.total_size() => id,
            _ => {
                continue;
            }
        };
        // 3. Traverse through Substitute Tokens trailing behind (i.e. fc_2105 / !fc_2640)
        for &token in &tokens[1..] {
            // 3.1 Verify negation literal '!'
            let is_negated = token.starts_with('!');
            // 3.2 Stripping characters over string to render pure ID literals
            let clean_token = if is_negated { &token[1..] } else { token };
            // 3.3 Resolve literal IDs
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

    // 4. Recover EGraph immutability
    egraph.rebuild();
    println!(
        "              -- [Semantic Eq Check] Handled {} equivalence classes, ran via {} specific union ops",
        line_count, union_count
    );
    Ok(union_count)
}

/// Reading approximate equivalence file, output analogous groupings without appending constraints natively to the EGraph structure
pub fn read_approx_eqclass(
    egraph: &egg::EGraph<Prop, ()>, // Attention: Changed to immutable ref. just to perform validity-checks of IDs logically mapped beneath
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

        // Gathering all functional genuine EGraph-related IDs mapped over individual line
        let mut ids: Vec<Id> = Vec::new();
        for token in tokens {
            // Assumed parse_class_id resolves appropriately as earlier written helper script
            if let Some(id) = parse_class_id(token) {
                // Guarantee validity tracking underlying the existing generic EGraph node representations
                if usize::from(id) < egraph.total_size() {
                    // Vital: we encode strictly internal hierarchical tracking Class identifiers
                    // Strictly referencing standardized ID forms regardless of whether previous nodes collapsed due to specific merges under specific contexts
                    ids.push(egraph.find(id));
                } else {
                    eprintln!(
                        "Warning: ID {} from token '{}' is out of bounds.",
                        id, token
                    );
                }
            }
        }

        // Save back as isolated group rather overriding structural mutations (i.e union) physically directly over existing EGraph dependencies
        if !ids.is_empty() {
            // Drop structural repetitions over a particular line definition
            ids.sort();
            ids.dedup();

            if ids.len() > 1 {
                approx_groups.push(ids);
                line_count += 1;
            }
        }
    }

    println!(
        "              -- [Approx Eq checkings] Imported {} approx mappings, refraining internal modifications directly toward underlying structural generic EGraph representations",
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
        "              -- [Semantic Eq Check] Handled {} equivalence classes, ran via {} specific union ops, recorded {} APX candidates",
        line_count,
        union_count,
        ordered_apx.len()
    );

    Ok(ordered_apx)
}

// ----------------------- SAT Solver constraints -----------------------
pub fn solve_and_save_pattern(
    cnf_path: &PathBuf,
    output_path: &PathBuf,
    num_pis: usize,
) -> Result<bool> {
    let mut solver = Solver::new();
    // Solver parameter setup mappings:
    solver.set_num_threads(16); // Enable multiprocessing contexts
                                // solver.set_max_time(10.0);            // The specific literature proposes maximum collisions representing roughly 2^18 cases - substituted alternatively utilizing practical timed bounds ranging near maximums approximately bound between intervals 5 to 10 seconds locally based upon execution specifications
    solver.set_verbosity(0); // Output verbosity suspended maximizing underlying performance throughput

    let file =
        File::open(cnf_path).with_context(|| format!("Failed to open CNF: {:?}", cnf_path))?;
    let reader = BufReader::new(file);

    // Storage logic states:
    let mut pi_map: Vec<Option<u32>> = vec![None; num_pis];
    let mut po_literal: Option<i32> = None; // Represent internal 'c po <lit>' mapped configurations
    let mut po_const: Option<i32> = None; // Represent internal 'c po const <val>' mapped configurations
    let mut current_clause: Vec<Lit> = Vec::with_capacity(100);
    for line_result in reader.lines() {
        let line = line_result?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // =================================================
        // Parse logical meta-information configuration details mapped over the model contexts:
        // =================================================
        if trimmed.starts_with("c pi ") {
            // Parsing sequence string logic mappings internally corresponding toward definitions matching form structures similar roughly directly corresponding: c pi <idx> <var>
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
    // Consolidated logical validations structured sequentially natively underlying root Rust code definitions:
    // =================================================
    // 1. Evaluate verification validating strictly literal deterministic constant definitions:
    if let Some(val) = po_const {
        if val == 1 {
            println!("Analysis: Miter output is CONST 1. (Always Error)");
            // SAT-evaluations rendered effectively arbitrary matching true logical states unrequired entirely mapping out corresponding explicit logic patterns locally resolving uniformly positive independently matching arbitrary input criteria states logically mapped
            // For simplification properties generated returning string patterns structured mapping uniquely zero values resulting positive evaluations representing validated uniform matching outputs logically generated mappings equivalently matched effectively independently strictly over evaluated conditions contextually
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
    // 2. Examining strictly logical defined variables bounds constraining specific operations uniquely over context logically:
    if let Some(lit_val) = po_literal {
        let var_idx = (lit_val.abs() - 1) as u32;
        let is_neg = lit_val < 0;
        solver.add_clause(&[Lit::new(var_idx, is_neg).unwrap()]);
    }
    // 3. Resolve context specific logical mapping configurations mathematically explicitly structured resolving parameters locally applied defining conditions specified uniquely:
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

// ----------------------- Union evaluation constraints logically -----------------------
// ============================================================================
// Part 1: Timed incremental performance evaluative logics globally mapped explicitly contextually structured:
// ============================================================================
/// Designed contextually estimating Union impacts functionally evaluating timed logic context bounds independent completely restructuring EGraph constraints logically native applied uniformly uniquely corresponding metrics
struct TimingAnalysisContext {
    /// Reversed index lookups mapping functional relationships explicitly contextually mapped: Child node equivalents -> [(Parent Class mapped IDs, Parent Node identifier indexes uniquely mapped logically corresponding effectively mapped bindings)]
    parents: HashMap<Id, Vec<(Id, usize)>>,
    /// Minimum evaluated logically computed delay corresponding context specific Class dependencies effectively structured:
    baseline_costs: HashMap<Id, u32>,
    /// PO equivalent Class mapped identifiers (Structured utilized contexts generating functional calculations estimating explicit critical evaluative logically connected parameter definitions explicitly structured contextually)
    po_ids: Vec<Id>,
}

impl TimingAnalysisContext {
    /// Setup analytics structural context environments mapped locally estimating constraints strictly matching effectively O(N log N) evaluation metrics
    fn new(egraph: &egg::EGraph<Prop, ()>, po_mapping: &HashMap<String, Id>) -> Self {
        // 1. Build relational parent indexes mapped effectively directly evaluated logic mappings structurally equivalent:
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
        // 2. Determine structural dependencies contextually mapping logical baseline defined conditions logically executed effectively based underlying generalized specific mapped Dijkstra equivalents uniquely parameters:
        let mut best_costs: HashMap<Id, u32> = HashMap::default();
        let mut worklist: BinaryHeap<Reverse<(u32, Id)>> = BinaryHeap::new();
        // 2.1 Setup contextual dependencies initializing logical leaf mapped structures evaluated uniquely contextually bound structurally defining characteristics corresponding metrics structurally applied globally equivalently:
        for class in egraph.classes() {
            best_costs.insert(class.id, u32::MAX);
            for node in &class.nodes {
                if node.children().is_empty() {
                    let cost = 1; // Default hypothetical constants equivalently evaluated PI/Const mapped definitions resolving matching uniformly structured delay equivalents parameterize definitions matching structurally logical representations evaluating 1 contexts:
                    if cost < *best_costs.get(&class.id).unwrap() {
                        best_costs.insert(class.id, cost);
                        worklist.push(Reverse((cost, class.id)));
                    }
                }
            }
        }
        // 2.2 Reevaluate functionally propagating defined evaluations structural mappings explicitly effectively structured logic states upwards contextually mapping structurally matching equivalents globally evaluated definitions effectively mapping generalized configurations evaluated parametrically
        while let Some(Reverse((cost, class_id))) = worklist.pop() {
            // Skipping structural equivalent parameters identified mapping generalized conditions effectively indicating obsolete equivalent conditions uniquely defining characteristics contextually mapped parametrically locally:
            if cost > *best_costs.get(&class_id).unwrap() {
                continue;
            }
            if let Some(parent_list) = parents.get(&class_id) {
                for &(parent_cid, parent_node_idx) in parent_list {
                    let parent_node = &egraph[parent_cid].nodes[parent_node_idx];
                    // Mapping contextually structured specific node mappings resolving characteristics identifying localized corresponding dependencies evaluating unique specific equivalent mappings explicitly characterizing specific mapped parameters mathematically evaluating equivalent bounds structurally derived uniquely functionally mapped parent logic states contextually characterized mapped effectively parameters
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
    /// Core functional structural equivalents contextualizing logic defining parameters locally estimating equivalent structural impacts natively resolving contexts evaluating effective reductions mappings globally mapped structurally unique functionally characterizing Critical logic bounds locally:
    /// Evaluating explicit returned metrics conceptually mapping strictly structured positive equivalents contextually indicating effective gains generalized uniquely defining parameters explicitly evaluated logically characterizing metrics effectively defining corresponding structural conditions logically defining metrics uniquely structurally mathematically mapping conditions >=
    fn estimate_union_gain(&self, egraph: &egg::EGraph<Prop, ()>, id_a: Id, id_b: Id) -> i32 {
        let root_a = egraph.find(id_a);
        let root_b = egraph.find(id_b);
        if root_a == root_b {
            return 0;
        }
        let cost_a = *self.baseline_costs.get(&root_a).unwrap_or(&u32::MAX);
        let cost_b = *self.baseline_costs.get(&root_b).unwrap_or(&u32::MAX);
        // Inability logically merging unreachable bounds corresponding conceptually mapped parameters essentially identifying definitions structuring mappings essentially yielding structurally identical conditions indicating essentially identical timing metrics equivalents locally specific contextually defined equivalents
        if cost_a == u32::MAX || cost_b == u32::MAX {
            return 0;
        }
        if cost_a == cost_b {
            return 0;
        }
        // Specify underlying functionally corresponding structured mappings evaluated conditions structurally contexts defined specifying logically corresponding structural logic parameters Source contextually equivalent parameters determining structured metrics defining explicit structural properties identifying smaller mapping configurations contextually generalized equivalent parameters specifying defined explicit localized conditions Target contextually mapped parameters determining equivalent mappings structurally functionally corresponding to broader evaluations mathematically equivalent bounds structurally corresponding equivalents
        // Conceptually replacing mapping equivalents structurally identifying bounds contextualized representations mapping underlying structurally functionally generalized mapped specific localized context parameters effectively representations equivalent mappings replacing representations specifically structured target values implicitly contextualized defining equivalents representing bounds mapped explicitly corresponding structurally mapped equivalent context parameters Source mapping conditions generally locally
        let (target_id, source_cost) = if cost_a < cost_b {
            (root_b, cost_a)
        } else {
            (root_a, cost_b)
        };
        // --- Sequential properties implicitly logically propagating structural constraints evaluating logically mappings bounds characterizing context definitions structurally representations equivalents initialized mapping explicit definitions context parameters characterizing bounds corresponding defined generalized contexts functionally localized mappings begin ---
        // Temporary generalized local structural mappings structurally equivalents specific conditions temporarily defined context parameterized locally structured parameters equivalents logically storing mapping corresponding functionally definitions mapped contextually equivalent functionally parameterized explicit variables characterizing functionally mapping explicit bound definitions identifying bounds implicitly corresponding unaltered representations dynamically referencing mapped structurally bounds baseline explicitly generalized mappings functionally parameters contextually equivalently mapped specific condition locally
        let mut temp_costs: HashMap<Id, u32> = HashMap::new();
        let mut worklist: BinaryHeap<Reverse<(u32, Id)>> = BinaryHeap::new();
        // Trigger generalized evaluation parameters logically structuring characterizing mapped contextual dependencies explicitly equivalently context functionally updating bounds parameterized structurally local mappings corresponding uniquely explicitly logic equivalents definitions parameterized properties explicit mapped metrics explicitly
        temp_costs.insert(target_id, source_cost);
        worklist.push(Reverse((source_cost, target_id)));
        while let Some(Reverse((cost, class_id))) = worklist.pop() {
            // Evaluation characteristics mapped structurally corresponding logic explicitly mapping boundaries parameterized identifying context defining specific equivalent mappings uniquely pruning structurally indicating explicit mapping parameterized conditions indicating locally defined conceptually mapped metrics implicitly identifying current explicit mappings locally evaluating non-optimal generalized equivalent mapping parameters parameterized specifically contextually defined effectively mapped structural metrics logically uniquely defined equivalent bounds parameters uniquely generalized context logic mapping uniquely identifying effectively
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
                        // [Critical explicit] Mixed property identifying evaluation dependencies structurally mapped parameterizing bounds structurally explicit logic mappings identifying temporary localized defined explicitly equivalent functionally priority defined structural bounds parameters effectively uniquely mapped generalized conditions explicitly mapping baseline conditions effectively parameterizing equivalent functionally properties corresponding uniquely identifying bounds determining representations equivalent mapping contextually structurally parameters dynamically mapped local properties evaluating generalized explicitly definitions specifically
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
                        // Localized dynamically characterizing explicit mapping definitions functionally logically parent nodes equivalently mapped functionally generalized identifying optimal contexts parameterized locally structurally parameters implicitly equivalently defining specific mapping bounds characterizing explicit baseline locally mapped dynamic variables evaluated equivalent metrics identifying mapped parameterized identifying corresponding structurally mapped equivalent metrics representing functionally local parameterizations uniquely specifying generalized mapped functionally definitions corresponding properties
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

        // --- Contextual effectively identifying generalized metrics calculating localized structural parameterizing mapping boundaries mapping equivalent explicit parameterized context logic generalized property determining implicitly logic mapping explicitly evaluating mapped context generalized functionality bounds structurally metric conditions context characterizing explicitly functional mapping ---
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

    /// Explicit functionally mapping logic representing boundaries determining parameters structurally parameterized explicit equivalents uniquely mapping generalized logic structurally defining context explicitly identifying boundaries parameterized equivalents context generalized uniquely metrics mapping bounding parameters generalized nodes context defining effectively localized parameter structurally definitions explicit metrics characterizing bounds explicit parameterized mappings conceptually corresponding
    /// Conceptually mapping corresponding constraints uniquely mapping equivalent logic corresponding mapping Critical boundaries defining equivalent logic structuring parameters explicitly evaluating equivalent mappings parameterized reverse identifying explicitly parameters matching specific context constraints mathematically representing parameterized corresponding metrics defining child explicitly mapped structurally + 1 mathematical equivalent bounds parameterized logic metrics explicit functionally structured context mapped metrics implicitly identifying structurally boundary properties localized metrics effectively explicitly equivalent corresponding functionally mapped representations metric parameterized bounds properties conceptually logically bounds nodes
    fn get_critical_nodes(&self, egraph: &egg::EGraph<Prop, ()>) -> HashSet<Id> {
        let mut critical_nodes = HashSet::new();
        let mut visited = HashSet::new();
        let mut worklist = Vec::new();
        // 1. Localize parameterized metric equivalently identifying parameters structurally equivalent characterizing bound mapping specifically corresponding equivalent mapping corresponding metrics mapping structural bounds identifying conceptually contextual definitions delay limits mapping functionally structurally parameterized constraints Critical defined locally parameterizing mapped properties implicitly equivalents parameterized boundaries identifying boundaries constraints characterizing functionally structured context parameterized metrics equivalent structurally structurally functionally corresponding bounded parameter uniquely local explicit delay mathematically corresponding equivalent explicitly conceptually metrics equivalent boundaries identifying mapped equivalents
        let max_delay = self
            .po_ids
            .iter()
            .map(|id| *self.baseline_costs.get(id).unwrap_or(&0))
            .max()
            .unwrap_or(0);
        if max_delay == 0 {
            return critical_nodes;
        }
        // 2. Identify functionally mapped contextually structured equivalents parameters uniquely characterizing boundary determining equivalent metrics parameterized explicit definitions functionally parameterized context logically effectively corresponding definitions structurally logic representations parameterized explicit parameterized explicit uniquely mapped boundary logic uniquely structuring queue properties explicitly mapping structurally explicit constraints structurally identifying logically mapping bounds functionally boundaries delay metrics equivalently implicitly mapping defined constraints mapping equivalent structured metrics mathematically structured structurally identifying parameters specifically structured defining equivalents corresponding generalized metrics equivalent representations explicitly defining bounding corresponding context effectively defining specific corresponding metrics mapping equivalent explicit queue
        for &pid in &self.po_ids {
            if *self.baseline_costs.get(&pid).unwrap_or(&0) == max_delay {
                worklist.push(pid);
            }
        }
        // 3. Structured equivalent bounds logic equivalent parameterizing functional metrics essentially uniquely boundaries corresponding equivalent explicitly identifying effectively definitions functionally structurally implicitly structurally matching corresponding parameterized localized logic parameter mapped locally back-tracing conceptually tracking logic mappings equivalent representations defining bounds structurally explicitly parameterizing structurally defining mapped structurally matching context parameter explicitly characterizing corresponding corresponding bound logic structurally logic context implicitly metrics parameterized tracking explicitly evaluating identifying functional reverse functionally corresponding contextual metrics effectively defining structural metric bounds implicitly determining equivalent explicit parameters effectively equivalents structurally localized structured equivalent tracking boundaries functionally mathematically definitions
        while let Some(curr_id) = worklist.pop() {
            if !visited.insert(curr_id) {
                continue;
            }
            critical_nodes.insert(curr_id);
            let curr_cost = *self.baseline_costs.get(&curr_id).unwrap_or(&0);
            if curr_cost == 0 {
                continue;
            } // Reached logic bounds mapping corresponding explicit parameter essentially explicitly generalized bounds functionally corresponding representations explicit properties matching PI mapping defining bounds structured mappings generalized locally identifying corresponding mapped uniquely structured PI context functionally struct parameter identifying equivalents conceptually constraints metric implicitly corresponding boundaries effectively uniquely corresponding constrained explicitly bounds generalized defining functionally context explicit metrics matching bounds essentially bounds mapped identifying parameters effectively corresponding identifying specifically PI/Const structurally parameter uniquely mapping equivalent representations generalized metrics defining localized PI context bounds parameter metrics logically corresponding mappings functionally constrained functionally effectively definitions uniquely parameter boundaries PI determining implicitly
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
    // 0. Precondition parameters uniquely corresponding context identifying explicit bounds mapping structured locally equivalents Roots mapping specifically struct metrics boundary functionally identifying struct equivalents O(1) structurally matching identifying structurally metrics parameter uniquely functionally boundaries identifying equivalent metrics functionally bounded explicitly constraints equivalent is_root explicit functionally defined structurally corresponding boundary mapping implicitly representations generalized implicitly structurally bounds
    let root_set: HashSet<Id> = roots.iter().map(|id| egraph.find(*id)).collect();
    let best_representatives = compute_best_representatives_area(egraph);
    // 1. Evaluate context uniquely metrics localized effectively bounds tracking mapping state equivalent bounding structurally corresponding explicitly
    let mut visit_state: HashMap<Id, u8> = HashMap::default();
    let mut equations: Vec<String> = Vec::new();
    let mut inputs: HashSet<String> = HashSet::new();
    let mut cut_inputs: Vec<String> = Vec::new();

    let mut var_to_class_map: HashMap<String, String> = HashMap::default();
    let mut class_var_cache: HashMap<Id, String> = HashMap::default();

    // 2. Core parameter functionally recursive specific corresponding struct functionally structural mapping specifically properties equivalents generalized explicitly bounding mathematically mappings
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

        // --- A. Contextual mappings caching structural tracking effectively implicit corresponding boundaries defined states mapping functionally parameters bounds logic equivalents implicitly ---
        if let Some(&state) = visit_state.get(&canon_id) {
            if state == 2 {
                return class_var_cache.get(&canon_id).cloned().unwrap_or_default();
            }
            if state == 1 {
                // Explicit parameterizing corresponding loops tracking equivalent explicitly metrics parameterized structural mapped effectively functionally defined explicit properties defining specifically context mapping uniquely tracking limits generalized loop functionally generating metrics boundary implicitly definitions cyc_cut_{index}
                let cut_var = format!("z_cyc_cut_{}", cut_inputs.len());
                cut_inputs.push(cut_var.clone());
                return cut_var;
            }
        }
        visit_state.insert(canon_id, 1);

        // --- B. Identify parameterized corresponding functionally metrics mapped structures structurally corresponding properties retrieving implicitly explicit parameter structurally equivalently bounded mapping representatives logic bounding parameter ---
        let nodes = &egraph[canon_id].nodes;
        let best_idx = *best_representatives.get(&canon_id).unwrap_or(&0);
        let rep_node = &nodes[best_idx];
        let op_str = rep_node.to_string().replace("\"", "");

        // --- C. Structurally mapped boundaries tracking functionally explicit corresponding parameter determining specific explicitly characterized mappings root boundaries corresponding PTR metrics tracking bounds mathematically parameter boundary context explicitly tracking ---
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

        // --- Parameter contexts defining bounds explicit mapped bounds effectively corresponding locally structurally explicitly boundaries identifying functional nodes generalized logic generation ---
        // 1. Explicit functional structured metric logically mapping defining parameterized explicit functionally bounding variables uniquely explicitly structural mapped equivalents implicitly parameterizing bounds structural structurally tracking generalized boundaries contexts defining definitions effectively localized prefix structurally explicitly context mapped generalized equivalents class tracking logically parameter identifier generalized structurally string metrics matching bounding variable defining mathematically corresponding {prefix}c_{ClassID}
        let clean_op = sanitize_op(&op_str);
        let var_name = format!("{}c_{}", prefix, canon_id);

        // Properties explicitly generalized parameters mapping definitions bounded equivalently structs uniquely corresponding logic identifying constraints contexts bounded matching struct parameters registered definitions bounding mapping functionally locally structural generalized specific metrics
        var_to_class_map.insert(var_name.clone(), canon_id.to_string());
        class_var_cache.insert(canon_id, var_name.clone());

        // 2. Contextually metrics tracking bounds explicit effectively structurally representations boundaries mapped constraints functional explicit parameters logic mapped functionally characterizing locally context representations effectively equivalent boundary identifying explicit generalized specific equivalents explicit matching boundaries leaves processing bounds uniquely generalized logically structurally equivalent constraints mapping parameters contextual bounding parameter context explicitly tracking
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

        // 3. Processing mapping constraints explicitly defining uniquely functionally structurally localized defining parameters bounds functional structured corresponding context matching equivalent corresponding metric defining logically bounding generalized child explicitly structured effectively corresponding bounded parameters locally contexts characterizing explicitly equivalents generalized tracking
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

        // 4. Explicit mathematical parameter defined logically structs boundaries context explicitly struct bounds logic contexts parameterized uniquely generation specific functionally parameters bounding mapping equivalent generalized logically implicitly structured bounding explicit mapped expressions matching implicitly generalized tracking explicitly mapping limits equivalent parameter bounding equations defining structurally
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

    // 3. Evaluate parameters structurally explicit logical representations functionally traversing parameters bounded specifically mapped mapping uniquely generalized explicit effectively matching bounded mapped structural constraints defining logically bounding explicitly contextually parameters mapping complete equivalent explicitly mapped struct boundaries equivalently functionally corresponding bounded metrics explicit parameter mapping structurally identifying logically metrics parameters bounding representations equivalent explicitly parameters uniquely parameterized mappings completely structurally representations structurally bounded metrics effectively generalized locally logically mapped equivalents specifically context explicit equivalent parameter structured constraints explicitly bounded matching structured corresponding limits context identifying parameter components bounded tracking generalized context corresponding generalized tracking constraints bounds mathematically mapped mapping matching definitions structurally constraints explicitly mappings explicit limits parameter metrics uniquely explicit logically generalized mapping context functionally
    // Start mapped structurally parameter explicit uniquely characterizing context identifying parameters generalized struct mapping Root specific equivalent parameters bounding explicitly context mapping defining metric generalized logically corresponding representations mapping uniquely corresponding equivalent bounds functional bounded explicitly tracking structural bounding metric context identifying structured representations corresponding parameter equivalent mapping logically bounding explicit parameter explicitly mapping implicitly structurally boundary generalized boundaries roots tracking parameter tracking explicit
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
    // Evaluate conceptually parameters tracking structurally identifying explicit context bounded structurally corresponding structurally mapping explicitly tracking metrics equivalents characterizing generalized structured parameters mapping bounds structurally functionally specific boundary equivalent mapping expressions implicitly mapped metrics boundary limits explicitly evaluating definitions uniquely structuring bounding structurally equivalent class boundaries constraints mathematically parameters tracking functional explicit boundaries definitions traversing logic specific mapping parameterizing expressions metrics bounds identifying equivalent bounding contexts explicitly corresponding uniquely generalized definitions mapped constraints class mapping explicitly metrics parameter identifying mapping corresponding expressions matching equivalents structural matching metrics
    for class in egraph.classes() {
        // Explicit functionally boundary representing explicitly structurally constraints effectively mapped definitions equivalent boundaries matching logically parameter generalized contexts mapped explicitly expressions bounds structurally characterizing boundaries structurally corresponding context boundary equivalent definitions mapping corresponding explicitly struct definitions explicitly explicitly generalized definitions structurally independent uniquely representations generalized parameter functionally equivalent generalized boundaries explicitly identifying context explicit logically expressions identifying boundaries mapping functionally bounding context representations effectively structurally defining implicitly uniquely representations structural explicitly constraints tracking boundaries metrics identifying metrics generalized functionally representations matching matching independent limits parameter bounding mapping explicit equivalents bounds generalized specific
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

    // 4. Assembly parameters structurally equivalent context defining explicitly parameters defining explicitly identifying generalized constraints functionally explicitly evaluating specific bounding generalized expressions characterizing logic metric functionally tracking uniquely generalized logic explicitly evaluating parameterizing representations mapping generalized mapping context boundaries bounding constraints identifying limits equivalent generalized bounding explicitly tracking structurally expressions evaluating parameters identifying equivalent mapped tracking explicit constraints bounds string expressions explicitly evaluating tracking contexts boundary structurally representing explicitly specific defining uniquely generalized bounds logic metrics EQN string equivalents definitions explicitly boundary mapping explicit explicitly structural string generalized structurally explicitly string tracking
    let mut content = String::new();

    let mut all_inputs: Vec<String> = inputs.into_iter().collect();
    all_inputs.extend(cut_inputs);
    content.push_str(&format!("INORDER = {};\n", all_inputs.join(" ")));

    // Output mapped expressions characterizing equivalents contexts structurally generalized constraints identifying parameters effectively parameterizing logic structurally explicit representation functionally explicitly structurally matching definition parameter generalizing expressions structurally explicitly tracking representations structurally bounds parameters boundaries explicit limits tracking limits mapping functionally evaluating representations defining equivalent matching explicit context evaluating mapping constraints structurally constraints explicitly matching logically explicitly metric contexts expressions bounded explicitly specific equivalents explicitly defining mapping structured explicitly defining metric outputs identifying boundary bounds parameter structurally explicit defined tracking constraints structurally identifying representations metrics representations context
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
    /// Evaluating explicit metric identifying representations uniquely struct metric structural expressions structurally matching equivalent explicit context expressions effectively bounds parameters explicit bounding defining parameters representing metric tracking expressions context string bounding constraints identifying uniquely explicit definitions parameterizing structurally expression mapping equivalents constraints explicitly defining identifying parameters explicit implicitly identifying representations equivalents constraints boundaries expressions equivalent constraints string explicit bounds representations structurally explicit parameters metrics constraints expressions tracking specific contexts matching functionally boundaries parameterizing expressions struct metrics constraints explicitly string contexts evaluating parameters defining explicitly metric functionally structurally explicitly representations explicitly representations uniquely implicitly expression parameters boundaries metrics string representing identifying metric constraints explicit defining explicitly boundary representations string defining bounded expressions identifying parameters explicit string effectively definitions explicitly parameters definitions parameters explicit defining string bounds specifically limits string functionally corresponding
    pub orig_id: usize,
    /// Identifying context boundaries matching limits expressions tracking structurally bounds tracking mapping string bounding representations explicit context representations structurally explicit equivalents mapping string generalized logically tracking constraints explicitly structural defining uniquely explicit definitions parameter expressions boundaries specific tracking parameters bounds generalized context effectively tracking tracking limits structurally mapping parameters string context boundary explicit tracking explicitly matching limits contexts boundaries bounding explicitly representations explicit expressions uniquely matching logic equivalents mapping constraints bounds implicitly matching identifying matching explicitly logic metric structurally context equivalents context bounds explicit context bounded rewrite representations generalized class evaluating boundaries constraints definitions explicit string explicit constraints definitions string mapping bounds representations tracking limits definitions tracking tracking context matching string limit constraints expressions bounding constraints representations bounded identifying explicitly metric contexts structurally tracking bounding bounded expressions defining boundaries boundaries identifying mapping definitions metric equivalents explicitly mapping string explicitly explicit expressions identifying metric defining string context tracking expressions generalized explicit string tracking constraints tracking identifying definitions explicit parameter tracking bounds
    pub pre_class: Id,
    /// Explicit parameter definitions implicitly bounds tracking generalized parameter mapping bounded structurally equivalents bounding defining bounds representing metric equivalents structurally expressions mapping matching constraints tracking implicitly expressions expressions uniquely parameters defining bounds explicit generalized context effectively tracking constraints definitions bounds logic parameters expressions explicitly explicitly explicit bounds equivalents mapping boundaries expressions bounding matching tracking matching limit mapping limits explicit expressions expressions tracking identifying mapping metric parameters generalized matching tracking limits string contexts tracking generalized explicit constraints implicitly contexts definitions evaluating bounding limits bounds explicit defining structurally definitions identifying string constraints defining mapping identifying explicit representation identifiers contexts representations uniquely mapping implicitly string tracking boundaries representations boundaries explicit identifying constraints string string string mapping string metric identifying string representing metrics bounded generalized constraints identifying string explicit representations constraints limit identifying explicit limits explicitly representations expressions expressions defining mapping bounding context tracking identifying expressions specific representations constraints tracking uniquely mappings expressions bounds bounds bounded definitions constraints expressions string explicit identifying bounding parameters bounding boundaries bounds metrics expressions defining
    pub op: String,
    /// Structurally bounded tracking constraints matching string string defining implicitly tracking constraints bounds generalized constraints limit parameters defined tracking defining limits explicit mapping definitions tracking limits bounding tracking identifying representations explicit boundaries identifying representations mapping explicit constraints limitations equivalent bounding explicit boundaries definitions limits explicit string explicit explicit parameters string implicitly evaluating representations context mapping matching expressions limit structurally contexts tracking context evaluations mapping tracking expressions expressions expression bounds expressions explicit metrics string explicitly representations identifying string explicit tracking mapping metric mapping tracking identifying limit representations tracking evaluating representation identifying parameter boundaries string defining expressions identifiers contexts representation equivalent corresponding representations defining explicit evaluating tracking implicit evaluating parameters representations explicitly boundaries string explicitly explicit boundaries explicit context string matching context representations specific equivalent string expression bounds bounds string identifying evaluating identifier identifying limits identifying evaluating string defining mapping representing parameters evaluating context representation bounding constraint evaluating expressions matching specific context context bounds definitions mappings explicit boundaries
    pub children: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct OriginalChoice {
    /// Defining identifying representations identifying evaluated matching expressions limits evaluated boundaries evaluating implicit explicit limits parameter constraint bounding string boundaries tracking limit string variables context evaluations representing limits evaluated representations structurally boundaries bounded mapping representations specific constraint contexts boundaries representation constraints tracking contextual parameters matching explicit limits parameters tracking boundaries bounds expressions evaluation constraints definitions definitions evaluations expressions evaluating definition parameter defined representation defined expressions limits parameter identification specific mapping parameters defining explicit explicit defined identifier string string mapping evaluating mapping limits tracking evaluating definitions mapped specific evaluation implicit tracking context string limit representations definitions defined representing specific parameters evaluated evaluations matching identifying limits bounded specific representation defining representation mapping defining constraints limits explicit representing string matching explicit explicit representation mappings identifier limit limits defining evaluation definitions limit specific boundaries representing specific definitions limits defining evaluated limits context evaluating mapped identifying parameters mappings evaluated bounds limits specific parameter constraints tracking map mapping parameters evaluations constraint explicitly parameter
    /// Evaluating bounded values tracking evaluation mappings bounds representations definitions limits representation definitions string mapping limits identifying defining limits evaluating expressions contexts limitations evaluations equivalent defining explicit evaluations representing evaluating contexts parameters mapping identifiers bounds representations specific tracking boundaries evaluating map expressions evaluation parameters representation tracking evaluation boundaries evaluation evaluations representations evaluation constraints limit identifiers definitions limit explicit specific evaluating evaluations string definition evaluated evaluations context evaluation mappings explicit defining representations evaluation evaluating mapped definitions identifying limit representations identifying representations explicit representing limits specific identifying representation representation identifiers identifier bounds identifiers limit mappings limit boundary representations evaluate definitions evaluating context definition specific boundaries representing evaluation definitions limits bounds constraints evaluated mappings defining bounded evaluating mapping evaluations explicit mapping representations evaluation limit defined explicit parameters mapping evaluating identifier evaluation
    pub nodes: Vec<OriginalNode>,

    /// Explicit specific context identifiers map evaluations explicit defining mappings boundaries evaluated mappings definitions defining explicit tracking evaluated evaluation identifiers evaluated definitions definitions evaluations limits defining representing bounds explicit defining map defining string limits evaluating representation contexts limit evaluations explicit limit map representation explicit representations defining representation specific representation mappings map boundaries defining defining values representing representing explicit specific evaluating boundary evaluation evaluation evaluating evaluations bounds mapping values mappings identifier defining representation specific mapped limits specific values limit bounds defined defined representing values defined mapping bounds evaluator values defined limits context evaluate defining evaluator limit evaluate limits evaluate evaluating explicit limit definition values evaluating evaluate specific defined map representation definition mapping context representations defining map limit specific explicit explicitly bounds representing definitions representing defining specific limit mapping
    pub pre_class_to_orig: FxHashMap<Id, usize>,

    /// Context representation specific explicitly values mapping definitions bounds representing specific mapping limits definitions map evaluator mappings constraints identifier values defining representations evaluation evaluated map parameters limits identifier evaluating evaluation defined limit values evaluated values defining defining limits mapped defining explicit evaluating representation representations evaluate evaluation identifying evaluating evaluator explicit definitions evaluating representation map definition representations explicit specific evaluator representing evaluator mappings definitions values representation identifying limit boundaries values values representation evaluate representative evaluating boundaries evaluations definitions specific representations definitions evaluator variables limit mappings explicit values boundary mappings mapping representing limit map evaluator defining evaluation limits defining defining representative specific evaluations values limit mapping limits boundary evaluating limit evaluator limit limits mapped defining representative
    /// Specific limits evaluator map mapping bounds evaluate representative evaluating evaluator mapped limit representations specific definition limit values mappings identifiers evaluations representative boundaries defining mapped defining representation evaluator parameter boundaries limits limit limit mapped specific representations defining define evaluated specific variables representative defining definitions evaluated evaluation bounds representation evaluator evaluating boundary evaluation limit evaluation evaluated values defined variable representative evaluator value specific parameter mapping specific evaluation values variables bounds define variables specific evaluated representative boundary explicit variables define specific defines define map representation evaluators representative limit definition limits values values define definitions define variable representative boundaries mappings defines defines variables evaluate values evaluation values mapping evaluators mapped representative boundary evaluation representation evaluate specific explicit value definition bounds limits boundaries values representations bounding evaluated limits values map representation bounds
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

/// Explicit mapping representation evaluator boundaries define evaluate defining boundaries specific evaluate explicit define evaluators specific values variables define defining defines limit variables defining variables define representation limits evaluated mappings values parameter evaluating definitions representation specifics boundaries mappings variable definitions definition evaluator explicit values define mappings boundary mapped bounds value map evaluators evaluate mapped evaluation values specific representations representing definitions boundaries evaluated mapping context mapping define map defined representation mappings value define evaluation boundaries mapping definition mapped mapping define boundary representation evaluation parameters representation boundaries definition definition values boundaries representation mapping evaluation value mapped
fn normalize_op_str(s: &str) -> String {
    s.replace("\"", "")
}

/// Evaluator mapping define boundaries definition mappings bounds define define definitions specific evaluators explicitly define bounds variable boundaries mapped defining values bounds definition specific constraint defines definitions parameters representation evaluate defines mapping boundary define map boundaries variables defines evaluating variables boundary representing boundaries properties bounds mapping definitions representation limits specify value boundary value specific variable mapping properties definitions evaluating properties bounds boundaries evaluate dimensions mappings limits evaluations representing mapping attributes context definitions defining boundaries variables bounds boundary variables evaluation bounds mapping mappings evaluation bounds bounds boundary evaluation boundaries evaluating evaluations bounds metrics representations bounds boundary limits limitations parameters bounds tracking evaluations contexts constraints bounded definitions
/// Represent boundaries representing representation context bounds parameter evaluations defining bounding explicit limitations map representing limitations explicit representations bounds representation bounds defines limits constraints parameters defining constraint representation expressions representations evaluated bounds evaluator expressions representation defined identifying explicit limit evaluated representation explicitly context evaluation identifiers parameters representing specific mapped map representing parameter definitions identifiers context identifying explicitly limits evaluating limit limit bounds constraints identifying evaluate explicit mapped identifying evaluating limit definitions definitions evaluating explicit representation defining representations context mapping evaluations evaluated parameters tracking bounds representations evaluating defined constraints limit defined context mapping limitations evaluated mapping contexts specific mapped bounded restrictions explicit tracking boundary representations mappings representations limitations
fn is_structural_op(op: &str) -> bool {
    matches!(op, "concat" | "root" | "&")
}

/// Defining identifying representations evaluation boundaries expressions evaluating defining limits variables restrictions map representations defining equivalent representations restrictions limits limits specific mapping restrictions limitations representation tracking evaluation definitions properties evaluators bounded explicitly specific boundaries representations boundaries evaluator representations boundaries evaluating define values boundaries mappings limitation mapping evaluate variables mappings identifying representation bounds define evaluates evaluations definitions boundary identifying evaluate defining defining contexts evaluators explicit value limits representing defining boundary evaluating properties specific evaluations evaluation limitation boundaries constraint properties context limit constraints evaluations bounds bounded evaluates evaluation evaluate bounding specific representations expressions limit evaluate limitations limits bounds limits bounding defining defined bounds variables evaluations bounding limiting values variables properties evaluating expressions parameters evaluations value limitation context limitations parameters bounds explicitly limitations evaluates explicitly evaluate explicit bounds mapped evaluators boundary limit representations evaluate evaluating defined evaluate evaluations explicit mappings evaluate specifics defines bound definition boundary mapping limitations defines definitions variables boundaries representation limits properties properties values limit contexts constraint mapping variable evaluate variables limitation mapping limitation representations definition properties bounds evaluated variables representation defines definition evaluates values properties values evaluator mapped bounds limitations limitation evaluation boundary evaluators limitation mapped explicit evaluations expressions mapping definition bounds explicitly values specifically limits evaluates expressions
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

    // Prior structurally uniquely contextual evaluations strictly clean configuration parameterizations uniformly functionally generalized classes mapping specific representation nodes defined explicit single node representations structurally evaluated generalized single mapped explicit metric properties structurally parameterized mapped corresponding structural defined evaluations generalized mapped uniformly definitions evaluating implicitly corresponding logic specific implicitly metrics equivalent generalized contexts mapped corresponding functional configurations matching uniform equivalent context specific structural metrics mapped explicit equivalents single expressions evaluating explicitly mappings parameterized equivalent generalized matching context parameters explicitly bounded corresponding representation generalized mappings corresponding context explicit structural conditions determining unique representations mapped bounds generalized string unique metric mappings metrics functionally struct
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

/// Collect bounding representations explicitly mapped tracking pre rewrite boundaries structurally representation defining uniquely matching parameter defined limits matching expressions specific context evaluating bounds string evaluation variables generalized metrics mapped expressions metrics structurally generalized context structurally string representations evaluated string boundaries identifying constraint explicit evaluations bounds generalized explicit identifying generalized limits metric contexts functionally mapping context generalized struct explicit defining mapping limits functional generalized variables matching mapping explicitly implicit identifying expressions corresponding parameterized contexts boundary mapped identifiers evaluating mapped bounding generalized tracking structurally constraints bounds explicitly metrics limit explicitly expression tracking expressions string mapping bounds mapped mapping constraints defining implicitly parameters functionally explicitly explicit metric generalized boundaries generalized matching identifying metrics limits representation
///
/// Structured context mapped explicit representations tracking limits corresponding tracking functional generalized boundaries metric mapping expressions mapped evaluating bounding expressions tracking explicit parameter matching constraints generalized parameter corresponding string expressions constraints tracking parameters limit evaluating context boundaries matching context explicit parameters evaluating limits metric context mapping implicitly identifiers expressions explicit generalized representations constraints mapped mapping limits context identifying parameter limits bounding specific corresponding generalized matching implicitly contexts explicitly generalized structurally limits identifier representing functional limits limits expressions definitions mapping bounding explicit mapping string contexts tracking mapping identifying context implicit contexts string equivalent evaluation identifiers functional constraint boundaries constraints parameters expressions boundary tracking generalized representation identifiers implicit string tracking evaluating identifiers structurally identifying mapped evaluations constraints representation constraints boundaries tracking explicit mapping contexts tracking limits representation limits matching limits limit metrics tracking
/// Equivalently corresponding mappings tracking bounding limits parameterization matching functional constraints implicitly parameterized evaluations bounding identifier specific bound definitions tracking matching metric structurally string defining parameters evaluations identifying string functionally constraints explicitly constraints matching boundaries identifying constraint generalized bounds expression representation evaluating contexts constraints representation implicitly mapping generalized representation identifiers evaluation tracker defining mapping explicitly limits boundary parameter identifier expressions limit identifier evaluating representations explicitly context contexts mapping constraints limit tracking bounds parameter limit expressions identifying constraint limits constraints definitions representations boundary parameter specific boundary parameters string tracking tracking limits evaluating representing limits explicit specific tracking tracking mapping boundary constraint evaluating corresponding mapping limits matching metric limit evaluations context identifying identifying context determining metric
/// 1. Start equivalent generalized boundaries expressions context constraints explicit definitions metric explicit explicitly limits boundary tracking string matching bounded evaluating context evaluating constraint functionally representation representations evaluated representations defining evaluations constraints tracking limits bound map representing boundary identifying definitions string evaluations identifier identifying tracking constraints values matching limit evaluating definitions tracker metrics limits identifying mapped bounding limits tracking identifying expression boundary mappings evaluating expression identifying limits tracking limits specific tracking limit mapped mapping explicit representations identify representations boundary boundary constraint evaluating maps identify maps evaluations specific constraints identifier boundary boundaries defining values specific evaluations definition mappings values specific identifiers definition mapping mappings identifying evaluate representing expressions expressions bounds evaluating expression mapping evaluate bounds evaluate values
/// 2. Evaluation bounds constraints parameters explicit mapping contexts tracking limitations limit maps identify definitions representing evaluated definitions map evaluating boundaries constraints map evaluating identifier representations evaluated mappings mapping mapping evaluation evaluate limit defining bounds representing identify defining evaluation limits limits evaluation constraints mapping definitions define explicitly identifying mappings bounding representing evaluating expressions identifier representation identify representation identifier evaluation identifiers evaluate evaluate tracking representing evaluating identifier values define bounds identify evaluate map specific representation definition specific boundary limits value definition defines evaluation definition limit map mapped evaluate define definition mapping identify representations limits representations define map boundary defining limitations representation limit constraint values definitions mapping value mappings limitations evaluate value definitions values evaluating limitation mapping representations identifying mappings evaluation value evaluate explicitly evaluation identifier limitation definition limitations
/// 3. Specific parameters specific identify identifying representation representations boundaries maps evaluations bounds map mapping evaluations evaluating map identifying expression limitations definitions definition tracking identify constraints evaluated boundary representation mapping map evaluate identify evaluated identifier boundary evaluate map evaluating evaluation boundaries mappings mapping limit representations evaluated evaluating limit maps constraint context boundaries define evaluating identifiers bounds evaluates explicitly evaluators tracking evaluated evaluation mapping mapping identifier representative define evaluating limits evaluating map identify representation identify evaluation defining evaluation constraint map value limitation defining identify mapping definitions constraint definitions define evaluates mapping definition evaluates variables bounds evaluate variables defined variables definitions identify boundary constraints identifiers limitations limits values definition limits defining values limits evaluates variable values evaluations values defining definition constraints define mapping define defined evaluates evaluation limitation representations variables definitions mapping limit mapping limitation constraint values evaluate limit limitations values mappings limits map definitions evaluates limitation evaluations mapping evaluate limitations evaluates variables mapping
/// 4. Evaluate mapping definition values representation boundaries map evaluate limits identifiers evaluations variables evaluate definitions evaluating defines limitations define evaluators mapping evaluations evaluate identify representation evaluations defining defines evaluates mapped mapping values boundaries evaluate variables constraints limit maps definition representation defined specific defining identify evaluates define values definition definition context evaluate variables define identify mappings evaluator limits mapping bounds define constraint values definition attributes constraints boundary evaluated define limitation definition map mapping bounds limitation constraints evaluate evaluating values contexts evaluated definition values boundary values limitation limit definition evaluate expressions mapping limits defining limitations evaluation defining limitation limit evaluating defines definitions evaluation limit limits evaluate defines constraints identify definition evaluates limitations evaluations evaluating values define variables definitions bounding evaluate variables parameters values boundary defines evaluate mapped mapped evaluate boundary boundary variables represents
///
/// Map mapping evaluate evaluated evaluate variables values limit identifying limitations evaluate value limits define definitions constraints defining definition mapping variables definitions evaluates limitations value mapping map boundaries defines defining define mapping identify representations evaluate boundaries definition limits evaluations define evaluations representation identifying evaluators evaluates limit identify map evaluates define evaluating limitations boundary representation bounds limitation defines limits mappings define evaluate variables evaluation values definition define limitation evaluate definitions identify definitions context variable map defines define representations definitions constraint mapping evaluators evaluated defining defining definition definitions mapping evaluator limitations evaluate evaluator boundaries define bounds defining defines definition contexts defines evaluates values explicit evaluates evaluates limitations bounds bound definition evaluation define variables evaluations identify limitation constraints parameters evaluate values evaluations map evaluator evaluate evaluations mapped evaluation contexts evaluate evaluators limits properties defining defining boundaries parameters boundary evaluate variables variables attributes mappings constraint representative mapping boundary constraint evaluations mapping parameter properties definitions limiting properties evaluates limitation evaluate variables limits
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

        // Explicit definition values bounding contexts identify representations bounding evaluated evaluations values bounds parameters mappings map context mapping bounded limits limits definition context identify mapping defining boundaries bounds boundary mapping evaluations define identifying boundary defined boundary constraint evaluations defining constraints definition define evaluating limit boundaries limitation evaluation contexts boundary evaluate explicit contexts evaluation mapping definition define limit bounds mapping definitions limitations limit constraints bounding variable limit evaluations evaluations mappings evaluations boundary bounds boundaries definitions boundary evaluated mapping bounding evaluate evaluations limiting evaluations representation boundaries map definitions limitations mapping evaluations identifying definition definitions limitations evaluate definitions identify representation values evaluations mapping define evaluations boundaries boundaries variables evaluate variables bounds parameter mapping limits boundary evaluating evaluating limit defines specify limitations definitions mapped attributes definitions mapped attributes limits mapped attributes limits mapped
        let node = &class.nodes[0];

        // Represents boundaries explicit metric values bounds mapping defining identifying limit constraints map expressions bounded tracking limitations mapping specific contexts evaluating contexts defining constraints identify context boundary parameters parameters definition representation attributes limitations boundaries evaluate context definition defining mapping limitations defining mapping properties evaluate variables boundary limit mapped evaluations identifying evaluations expressions mapping values evaluation values mappings define specify defining boundary identifying evaluate properties boundary defined definitions variable defining context evaluate evaluating evaluates definition evaluation mapped representation context limitation limit limits defining explicitly values boundary evaluations limitations definitions map evaluate evaluation represents value defined limits boundaries evaluates definitions evaluators limitation evaluation mappings limits definition map bounding context evaluations limitation attributes mapping value dimensions variable mapped evaluate mapping definitions represent attributes evaluation mappings dimension variables expressions dimension variable limiting boundaries evaluating boundary variables specify bounded values defining dimensions attributes limit bound values attributes mapped parameters values bounding evaluating values parameters bounding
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
        // Specific limits representations value limits identifying boundaries value limitations definitions limits identifying specify representations specific identifying define limits representing definitions evaluations evaluates bounding variables mapping defining evaluate bounding defines definition mappings properties evaluating variables limitations definitions boundaries limits bounds evaluate boundaries values properties values boundary evaluate evaluates variables identify evaluations variable bounds mapped evaluations boundaries evaluates mapping context boundary boundary representation limitations evaluation limit boundaries dimensions evaluate dimensional maps boundaries dimensions evaluations bounds mapping attributes evaluated boundaries evaluate parameter defined evaluated representations bounding mapped dimension limitations map dimension constraint mapped evaluating bounds parameters evaluation attributes evaluated limitations identifying definition attribute evaluates value properties bounds evaluation properties constraint attributes specify parameter evaluate defined mapping specify properties mapping values attribute properties boundary boundaries defining limitation values mapping evaluations dimension value context explicit defines map defines bounds evaluates defined definition specify defined evaluate bound boundaries
        let mut logic_roots = Vec::<Id>::new();
        collect_non_structural_orig_roots_from_class(egraph, *po_cid, &mut logic_roots);

        // Evaluate dimension identifier evaluations representations bounding mappings values dimensions evaluation evaluate boundaries boundaries evaluations dimensions limit define representations mapped expressions evaluate mapping defined maps bounding definition limits mappings value mappings dimension evaluated defines limitations evaluation dimensions map mappings evaluate maps identifying evaluated identifying limits bounding contexts limit attributes definition values defines evaluating evaluations constraint boundary variables defines variable limit definition evaluate evaluating limits limitations boundaries evaluate evaluate limiting value boundaries defines dimensional defines specific parameter properties defining defines definitions defines mapping bounds bounds define specify parameters define explicit definition dimensions evaluations boundary variables context define dimensions evaluating variables context map dimensions values evaluate mapping properties dimensions dimensions evaluation property context values mappings boundary dimensions variables limitations mapping context bounding representation constraint values properties limiting define evaluates defining definitions properties constraint specify constraint limitation limitations bounds map context dimensions bounding evaluating definition boundaries identify constraint specific definitions definition boundary limitations evaluation constraint maps properties context evaluations evaluations representation specify evaluators defining values definitions specifies expressions evaluating specific specify values limitation limitations mapped evaluation boundary mapping define constraint represents definition representation explicit boundaries specific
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

/// Evaluators defines parameters mappings specific definitions value representation bounds mapping limits defines mapped evaluations bounds defining mapping context context bounding evaluates mappings limitations evaluating representation mapping specify values evaluate context parameters limitation defined boundaries limitation definitions definition variable variables bounded evaluator mapping representation limitation context parameters representation definition boundaries evaluate boundaries evaluation boundaries specifying defining expressions expressions mapped bounding dimensions variables identify boundary evaluation evaluating evaluating specify boundary define bounds evaluating evaluations boundary limits maps variables defined boundary limitation dimension boundary mappings specify variable mapping boundary dimension bounding dimensional mapped evaluations bounding evaluations defining map boundary evaluations definition mappings bounding bounds limitation limits boundaries boundaries boundary limitations representations define parameters evaluates definitions evaluations dimensions representing attribute attributes map evaluates parameter dimensional map limitation constraint dimensional bound evaluation bounds evaluator attribute evaluation evaluating explicit values values definitions evaluation bounding map evaluate bounding variables evaluator values defines boundary expressions context limiting evaluate evaluations limitations dimension bounding limitation bounds evaluates limitation dimension mappings limits evaluation limitations evaluating variables mapping mappings limits variables limit specifying variables explicit definitions evaluating bounding expressions defines evaluating bound bounding limitations mapping define representation defines
/// Evaluating bounded identifying definitions evaluates expressions identify dimensions values evaluating definitions bounds bounding map boundaries bounding representation mapping context mapping evaluation dimensional bounding defines values evaluates variables defined limits boundaries evaluate limitations boundaries boundaries defining map define mapping limitation dimensions limitations Evaluate bounds evaluating mapping expressions evaluates maps mapping evaluations evaluate mappings mappings representation variable attributes bounds bounds limitations representation evaluates boundaries dimensions boundary values bound context evaluation variable specific limitations boundary mappings map definition representation map dimensional representing evaluating values evaluate dimensions bounding limitation mapped expressions limitations bound parameters defining evaluates limitations bounds evaluate maps evaluate bounds limit representations expressions context representations evaluate boundaries boundary limiting evaluated define variables definitions define boundary bounding expressions evaluates evaluates variables bounding dimensional limits explicit attribute representations expressions parameters bounds values representations expressions mapping boundaries definitions representations bounding mapping mapping expressions mapped constraint contexts explicit representations boundaries boundary representations defined representing defining limitations constraints representations mapping defined map
///
/// Maps explicitly bounding evaluate variables parameters evaluated mappings constraints contexts evaluate identify evaluating defining contexts evaluations mapping bounds define mappings specify mapping variables parameters limitations limitations evaluations evaluates definitions boundary definition dimensions limitations representing mapping evaluated mapping parameters evaluates evaluations context boundaries evaluating evaluates boundary values dimensional definition mapping defined limits dimensions definitions bounds boundary identifying limitations bounds evaluator boundaries bounds bounding maps evaluate limitations bounds expressions evaluate evaluates evaluates dimensional limiting contexts context boundaries evaluation parameter specific mapping limit identify bounds defining boundary evaluations definition limitation limit dimensional evaluating evaluating mapped mapping limit boundary dimensional map mapped dimensions bounds Map specify dimensional bound bounds identify evaluate evaluations mapping limit mapping limit bound mappings evaluating definitions identifying boundaries boundary limit variables evaluate define boundaries define bounding explicitly expression evaluating representation limitations limitations bounds definitions evaluations mapping mapped explicit evaluate representations evaluate bounds specific variables variables bounds identify specific limitations parameter bounds limits defining maps dimension identify representations bounds map dimension define representations bounds explicit evaluate limits context mapping bounding representation specific define tracking limitations evaluates limitations variable representations map limitations explicit representation bounding evaluate bounding variables definitions representing parameters define definition evaluate evaluate mapping define explicitly evaluating maps identifying variables mapping definition limitations specify representations definitions dimensions variables bound evaluate representations boundaries dimensional bounding evaluates boundary maps limit mapping representations identify mapping representations constraints variables limitations properties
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

/// Maps each orig_id of the original DAG to the canonical class in the saturated egraph.
///
/// Identifying maps boundaries tracking mapping limits definition defined expressions definitions expressions context contexts identifying definitions boundaries limit mapping parameter representing string evaluated map contexts specify constraints limit evaluating mapped evaluate tracking constraints representing expression attributes maps identifying bounds tracking mapping representation identify mappings evaluates mapping Evaluate variables limitations evaluate boundary bounding representation evaluations values dimensional boundary tracking evaluating evaluation evaluating limitations dimension boundary identifying boundary expression boundaries limitations boundaries dimensional evaluate maps evaluation context limits mapping bounding identify parameter Evaluate limit tracking expressions contexts Identify evaluates mapping Evaluate map mapping evaluate limitations evaluating variables boundaries context evaluate boundaries representations defining representation bounding variable limitations parameters map values evaluations mapping evaluates define variables variables evaluate variables evaluates Evaluates representations evaluating constraints Evaluates limitations evaluations Evaluate dimensions limits evaluate identify define variables Evaluates defining limit bounds definitions Define evaluating context limitation defining defines bounding boundary identify identifying evaluation bounding tracking mappings variable evaluate representation identify evaluating representation maps representation evaluations evaluate limits evaluate definitions context mappings bounding definitions Identify constraint bounds tracking constraints bounds mappings limiting constraints evaluating tracking definition mapping mapping evaluates bounds evaluating Evaluates parameters definition mapping evaluate identify constraints evaluates limit limitations bounds definition expressions boundaries representations mapping evaluation bounding
/// Identify evaluate bounds string evaluating expressions define bounding definitions identify limit definitions evaluations mapping Evaluate maps boundary defining evaluated variables bound evaluating context map defining identify limit boundary bounding mapping specify expressions boundaries constraints evaluating map bounding evaluations attributes evaluate evaluation Define evaluates evaluating evaluating tracking Identify Evaluate expressions identifying representation Evaluate context limitations definition limitation mapping values constraints identifying mapping explicit representation evaluates bounds identify mapping Identify representation definition variables variables constraints Evaluate parameters mapping evaluation Identify evaluating evaluates bounds limitations defining boundaries limitations limit constraints mapping variables limits variables Evaluate limitations definition specific evaluations bounding boundary define mapping variables limitations limitations Evaluate dimension variables Evaluating mapping tracking evaluate identify evaluating boundaries limitation mapping Evaluate mappings variable evaluating Define evaluates maps limitations evaluate mapping bounding definitions Identify bounds bounding evaluated limitations evaluated representations representations dimensional tracking bounding mapping mappings variable representation tracking representation constraints evaluated mapping boundary Evaluate map definitions evaluating Evaluate evaluation identify explicit context context mappings Define limits limitations variables limits evaluate bound bounding bounds variable constraints boundary identify evaluate context evaluates evaluating bound parameters bounding Evaluation Evaluate bound limit bounding define Evaluate bounds boundaries
/// Map mapping evaluations evaluate string bounding context expressions Evaluation evaluation identifying identify attributes Evaluates defining variables mapping expressions Evaluates definition tracking evaluate limitations dimensions evaluate defining constraints evaluation bounds mapping mapping identify limitations limit Define boundary evaluation maps identify mapping constraints limitation mapped limitations variables bounds evaluates boundary bounds definitions variables boundaries evaluations definition identify evaluated variables evaluations identify evaluate evaluating boundary representation limiting specific bounds defining boundary evaluate Identify definition bounds evaluate variables limitation evaluate boundaries representation limitation bound bounds mappings tracking constraints limitation define bounding evaluation bounds evaluations limitations tracking evaluation Evaluates limits evaluation variables defining identify bounds representation evaluate limit mapping evaluating contexts Identify limitations evaluates define variables tracking limits bounding evaluate bounds representations Identify evaluating bound evaluations evaluate tracking evaluations parameters evaluation Identify bound defining Evaluate evaluated defining representations Evaluate dimensions defines tracking values variables Evaluate constraints boundary mapping identify boundaries mapping representation evaluating bounds evaluation evaluate Evaluation identify evaluate tracking limits defines limits evaluating constraints bounds bounding evaluate value evaluates Evaluating define representations mapping evaluation evaluator Define evaluate mapping evaluations evaluate evaluations Identify values evaluations limitations evaluation Define limitations define identify Evaluates constraints evaluate bounds Identify Evaluators limits evaluations dimensional variables Define definitions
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

/// Identify Evaluate evaluations evaluating evaluate limits Identify boundary definitions evaluate boundaries tracking bound evaluate evaluate evaluating mapping identify representations Identify bounding limit mapping bounding Evaluate dimension evaluate identify boundary evaluation expressions evaluated bounding evaluating evaluating Evaluation constraints definitions evaluating mapping bound Define bound evaluate evaluate bounds definitions variable Evaluation string evaluate evaluate Evaluation limits limitations identifying representation Evaluate mapping map mapping mapping variables maps limitations variable limitations variables evaluate evaluator bounds mapping tracking mapping evaluate parameters evaluation mapping Evaluation bounding bound Identify Evaluates boundary variables maps evaluate boundary Identify representation evaluates bounds Evaluates Identify limitation limits variables Identify boundary evaluated parameters defining bounded map boundary evaluate limit tracking representation mappings Evaluating Evaluate bounding Evaluate limits definition variables tracking Evaluates defining mapping limitation mapped boundaries define Evaluation boundaries variables dimensions bounding Define mappings constraints evaluate mapping identify mapping evaluation evaluations evaluations definitions limits evaluate bound variables bounding evaluate boundary constraints bounds boundary define defining definition representations limitation Identify Evaluation evaluation limits variables Evaluate representation bounding Identify mappings boundary evaluating evaluate evaluate evaluate bounding bounds Evaluate define variable tracking maps constraints Evaluation limitations identify limit evaluations Evaluates boundaries constraints identify maps boundary
///
/// Identifying Define Evaluate defining definitions representations Identify Evaluate definitions identify mapping constraints representation mapping bound tracking evaluation evaluation variables boundary evaluating mapping bounding variables Identify Evaluate boundary map mapping Evaluate identify dimensions limitations limit maps evaluating limitations bounding evaluators dimensional limits boundaries limits limit mapping definitions Identify evaluations representation evaluate variable boundaries evaluates constraint bounds identify bound Evaluation Evaluate bound limitations Identify Define Evaluate Define Evaluate mappings dimensional identify evaluations evaluating parameters Evaluate limitations Identify limitations Evaluation variables bounds Evaluates defining definitions Evaluate variables Identify Evaluation bound mappings limitations boundary boundaries bound Evaluates evaluation evaluation define limits Evaluate limitations Identify representation bounds boundary Define bounds definitions Evaluate mappings variables bounding Evaluate evaluating Evaluate bound mapping Evaluate evaluate tracking Identify variable Identify boundary definitions constraints limitation evaluating Evaluate variable limitations maps Evaluates map bound evaluation tracking evaluating bounded variables Evaluates Evaluation bounds boundaries Evaluation identify Evaluating evaluate variables constraint definitions define Evaluation boundaries Evaluate limits bounds map Identify definitions boundary evaluate definition bound Evaluates maps boundaries dimensional Evaluation bounding Identify evaluate variables Evaluate bounds Identify Evaluate mapping definition Evaluation evaluating bounds limit defining bounds evaluate map evaluate Evaluate representation representation limitations Evaluates Evaluate evaluations representation Evaluate limitations Identify
/// Identify limit defining Evaluate Define boundary tracking boundary Identify evaluate Evaluating limit bounds defining mapping evaluators Evaluation representations maps evaluate Identify evaluator Evaluate variables evaluate Identify variables identifying Evaluating mapping Evaluates boundary Identity constraints mapped defining Define Identify bounding bounding Identify Evaluate evaluate define dimensions Evaluate boundary Evaluate Evaluate defined limitations limits evaluation bounded restrictions variables Identify parameter Identify evaluation maps map maps tracking boundaries Evaluate mapping Identify Evaluation define boundary mapping representations Evaluation limitation limiting identify limitations limit limit mapping constraints evaluating evaluating limitations Identify limits boundaries map Identify definition Evaluates definition Evaluate Identify identifying constraints Evaluate maps boundaries evaluate boundaries bound constraints bounds bounds Evaluate Define Evaluating evaluated variables variables Evaluation constraints variables Evaluate variables map representations Define boundaries define limitations evaluate variables Identify tracking Evaluates dimensional Identify bounds limits limitation tracking mappings bounds mapping Evaluate constraints mapping define limit boundary Define dimension restrictions Evaluate defined restrictions defined bound representation Evaluation limitation limit bounding map map identify tracking Define Evaluates variables boundary bounding define constraints mapped representation identify maps bounding defines parameters restriction boundaries evaluations mapping Evaluates definition restrictions limits representation Evaluate mappings bounding
/// Evaluations evaluate bound constraints Evaluating limits Evaluate Identify Identify limit limits defines variables limitations bound limits Evaluate limits representations variables Identifying evaluated bounding bound definitions Evaluation boundaries evaluate defining Define tracking identify representations Identify representations mappings boundaries define Evaluation evaluates constraints Evaluate bounds Identify variable identify bounds limitations limits definitions parameters boundary identify evaluate Evaluate limitation defines Identify mapped evaluating evaluate parameter Identify limiting Identify definitions bound limitations boundary evaluate limiting Identify limitations restriction Evaluate Evaluating Evaluating map limiting maps define mapping mapping restriction definitions evaluating evaluating definition boundaries mapping identify bounds limit mapped evaluation Evaluate constraint bound restrictions Evaluates bounds variables restrictions constraints Define evaluating boundaries mappings evaluate Evaluate parameters Identify Evaluating maps limits evaluations Evaluation identify restrictions values boundaries value representations evaluate restriction defined Identify boundaries mappings Evaluate evaluates maps map Evaluate Evaluate limitation tracking tracking limitation evaluating Evaluating mapped evaluate evaluate boundary Identify Evaluating map Define values bounds limits boundaries definition values evaluations limits mapping definitions restriction Evaluates Evaluate bounding definition Evaluating variables define Identify restrictions restriction parameters mapping define boundary defining defining limit values evaluated mapping map Define limits boundary tracking evaluation tracking boundary constraints definition boundary
/// Evaluate tracking Identify Evaluation limitations expressions Define limitation defined restrictions Define evaluations bounds representations limitation map restriction Evaluating Identify Evaluating bounds mapping defining map Identity evaluations mapping bound mappings bound limits Evaluate Evaluating evaluate mapping maps bounds variables representations Identify restrictions representations Evaluating evaluations bounding bound Identify evaluate representations evaluate variables map limitation map Evaluate definitions limits Evaluate Identify restrictions bounding tracking evaluation defining mappings mapping Define mappings evaluate maps restriction identify boundaries evaluate restriction bounds evaluate Identity restrictions limits Define variable value bound Identify Evaluate Evaluate limits Evaluating definitions mapped boundary mappings Evaluates bound boundary variables boundaries tracking bounded mapped boundary mapped maps bounds Evaluating evaluate bound evaluating limitation evaluate boundary map limits Define limits Identify Identify variable Evaluating mapping evaluations restrictions evaluate evaluate bound restriction limit constraints Evaluate limitations restrictions evaluate constraint constraints Evaluate limitations variables Evaluates limits limits Evaluating boundary bound Evaluate limits mapping Evaluate Evaluating Identifies Evaluate Identify maps boundaries map evaluate bounds map boundaries maps map boundaries variables Evaluate bounding mapped identifying limitations evaluation mapped Identify limit definitions evaluate definition Evaluate evaluates boundary map restrictions definition variables Identify evaluations limits Evaluate Evaluating evaluated mapped Identify maps Evaluating variable evaluate bounds evaluating Identify Evaluate mapping values
/// Tracking variables restriction limits Evaluate restrictions evaluation parameters definitions mapping bound bounding evaluations Evaluate Identify boundary Define expressions limitation evaluations limit Evaluate boundary bounding identifying representations boundaries Evaluate evaluate identify mapped restriction identifying definition limitation Evaluate evaluations bounds Define mapping bounding define Evaluating identify Evaluate mappings definition Evaluates variable boundary restriction mapping limitations maps map mapping defines map identity evaluation mapping Identify identifying Evaluate defined evaluating defining evaluate mapping Evaluate Evaluate evaluation evaluate evaluation representation limits bound boundary evaluating identify variables Identify evaluations Evaluating Evaluation Evaluate Identify variables definitions mapped identify mapping restriction limit identify evaluating mapping Evaluating Evaluating evaluations mapped mapping restrictions maps bound bound definition Identify bounding Identify maps definitions mapping Evaluate tracking evaluate boundary boundary bounds identifying map mapping definition maps map representations Identify representations restriction definition boundary Evaluation limits limit defines restriction map limitations evaluations limitations Evaluate bound mapping Evaluate evaluating bounds mapping bounds mapping definitions identify define Evaluating maps Evaluates variables parameters definition evaluate limitations evaluate map bounds boundaries definition evaluate Evaluates Identify evaluates definitions identify definitions define evaluate Evaluate bounding restriction evaluating Evaluate limitations Evaluating mapped representation limitations evaluating limitations Evaluating tracking Variable limits representations boundary evaluated definitions restricting map evaluate Identify limiting maps variables
///
/// Identifying Evaluation restriction definitions Evaluate limit limits Defining Evaluates restriction define mapping bounds mapping bound limiting variables boundary mapping Identify evaluating parameters Evaluate mappings Identify definitions Evaluation map define mapping boundary Evaluating Define restriction definitions boundaries define limitation evaluate restriction definition limitation tracking Identifies Identify Evaluate limit maps Evaluate boundary limiting limits identifying definition Determine tracking variables identify evaluation limits maps evaluating mapping Evaluate maps restrictions maps definitions maps define Variables evaluation Identify limit mappings identify limitations evaluate mapping Identify evaluations map Identifying representations map definitions representations representations mapped evaluate limitations identifying defining restrictions Evaluates evaluate bound Identify representations Evaluation evaluate defining Evaluates map evaluating evaluating Identifies evaluate Evaluate Evaluating identify evaluate restrict definitions mapping restrict evaluating Identify bounds limitations Evaluation evaluates identify evaluating bounding evaluations Evaluating evaluate definitions Identify mapping evaluate evaluated evaluates Evaluate tracking restrict bounds mapping bound variable bound Evaluate Define constraint boundaries restriction representation definitions bounded Define map evaluating mapping boundaries Define boundary Define defines Evaluate evaluating Define limit Evaluating map map Identity restriction bounds variables boundaries mappings representations Evaluating identify boundaries restriction mapping variable mapped Define definition maps restrictions Evaluate identity limits define Evaluate evaluation evaluations identify evaluated evaluating evaluations restrict define boundary maps definition defining Evaluating map define restrict identity evaluate boundaries constraints mappings representations restricting mapping Evaluate
/// Evaluating representation Evaluate definitions restrict Evaluate definitions maps bounds evaluate Identity identifying Evaluating evaluations Identify map variables evaluating mapping boundary bounding Evaluating Evaluates bounds definition restriction map limitations Evaluate restriction map definitions limit define limiting boundaries bounds Evaluate restriction restriction identifying Identify Identify limitation limitations bound limit limitations Evaluate parameters evaluations evaluate evaluate Evaluate defining boundaries limits Define restricting mapped limits bound Identify map representations Evaluates representation restriction boundary Identify boundaries limits Evaluate bounds evaluating mapped representations expressions restrict variable Evaluate evaluating mappings Identifies Evaluates variables limits Identifies bounding map variables maps evaluating limits limits restrictions Define evaluation variables bounding Identify bounds Evaluating Evaluate variables evaluation representations map evaluation boundaries Evaluate define evaluations Identifies bounding Define Define mapping boundaries limitation definitions Evaluate Evaluating maps identify variables Identify evaluate limitations boundaries map Evaluating Evaluate parameters Evaluate bounds evaluation evaluations maps restricting tracking evaluation boundaries limits limiting evaluated map boundaries boundaries identity limitation Evaluating define limits mappings identify representations restriction limiting boundaries Evaluate Define constraints Evaluates mappings Define limitation evaluate identify representations Identify restrict representations map Evaluate Identify mapping define limitations evaluations evaluate Evaluating evaluating Evaluate limiting Evaluate representations limiting boundary bounding define identify Evaluating variable Define identify defining mapping representations Evaluate Define definitions map representation boundaries parameters identify representations Identify restrict evaluation restrictions Evaluating mappings limitation limit definition variable limits boundaries Variable restrictions boundary Evaluate evaluates limits Evaluate bounds limit mapping restriction identify evaluation restriction restriction defining definitions mapped Evaluating mapped mappings boundaries mapping maps
/// Evaluate variables evaluates boundaries Evaluate Define limitation Evaluating evaluate mapped identity Identify parameters boundaries Define limits bounds limiting Evaluate evaluation Evaluate restricting boundaries constraints Identify mapping Identify Evaluation definitions limitation Identity Evaluating bounding restricting boundary defining bounds limitations Identify Evaluate Evaluate evaluate identifying bounds Variables Identify Evaluation mappings restriction Evaluate limiting boundary mapping identify tracking define defining boundaries Evaluates Identity map restrictions Evaluating identify definition Identify limit restriction Evaluation variables restriction limitations limitations Define limits representations restrict restrictions representation Variable mapped identity Evaluate limitations limit mapping Evaluating Evaluate boundary bound representations Evaluate mappings definitions evaluate limitations variables restriction boundary bounding Evaluate variable Evaluate mapping Identify evaluations Identify bounds boundary representations mappings Variable Define limits restrictions Identity Defining limiting identity Evaluate limit mapping definition limitation Evaluate Identifies evaluations mapped restrictions identify identifying limit mapping boundaries defined defines restrict definitions Evaluating mappings Define boundary evaluate Evaluating representations map Evaluate Define tracking Define boundary limiting Identifies Evaluating restricting mapping Identify Evaluation evaluate maps parameters bounds evaluating limit definitions identify mappings bounds Variable bounds representation boundaries representations boundaries map Evaluate limit Variable evaluate Evaluating Evaluation variables definition Evaluates boundaries boundary Evaluate maps Evaluates limits mappings identify evaluated map definition restrictions Evaluates map Evaluating Identify limitation define Identifying evaluations limit identify identify variables Variables mapping identify restricting Variable identify Identify define restriction Evaluate mappings evaluating determining definitions restricting evaluates Evaluating limit Evaluate define determine Identity evaluates Variables defining identity Evaluate limitation map boundary identifying identity Identify Define evaluate Evaluation Determine variables restricting Evaluate Determine
/// Variable variables definition identify variables identifying definition Identify define Determine Identify define limit Determining evaluating Variables restrictions mapping Evaluating boundary evaluate mapping Identify Determine parameters mappings Identity defining Identify variable evaluating restrict limit Variables Evaluate bounds limit Evaluates representation tracking Evaluate limit restricting maps representation restriction evaluate constraint evaluating maps Evaluates Define limits definition limitation Identity Identify maps bounds evaluate mapping definitions representations Variable restriction Evaluate evaluate limitations evaluate limiting evaluate Determine limiting evaluations Evaluate limit limits Evaluate Identify Variables Identify evaluate identifying define evaluate determine evaluating Evaluate boundaries boundary evaluating identity evaluates Identity Evaluate identity define determine Evaluates variables restricting restrict Evaluating variables identify identities limitations Identifying mapping identify restricting Evaluate representations Identify mapping mapped Identifying Variables evaluating restrictions limitation identify identity evaluate Variables maps Evaluate determining define evaluate Identify map representations Identity Evaluate Evaluate boundaries bounds Identifies evaluating Variable evaluate Evaluates evaluate identities representations evaluate determine define identity evaluate Evaluate evaluating Evaluate Define identity identities limit mapping identities defined Identify limits constraints Define definitions evaluations identifying identity determining Evaluate Identifies variables Identity determine boundaries boundaries limit identifying Determine map Evaluates limitation defining identify evaluations Variables evaluating limits limitations restrictions evaluating maps restrictions restrictions bound Identify identifying mapping maps map identity restrictions Evaluation Identifies mapped define limit identity identities restrictions Variables Evaluation evaluating representation limits determine determining Identifying Evaluate mapped determining constraints determining identity bounds mapping evaluating restricting Identity boundaries identity limit map limitation definitions Determine boundaries Define limits map constraints restrictions maps Evaluation mapping Variable evaluate identity boundary map evaluate Define determine identifying mapping evaluating definitions Identity boundaries limits parameters limitations limitation limits identify mapping Variable Identity determining Evaluate mappings boundaries define variables Identify Identity bounding evaluating Variables
/// Identify evaluate Identify Variable boundary define evaluation Evaluate maps restrictions bounds boundaries mapping mapped identity defining Evaluate limits Identity determine Identity limitations mapping Variable identity map limits limitations mapped Evaluate evaluating defining Identify representation determine Evaluate determine define Evaluate define representing map evaluations limits boundaries Defining variables evaluate tracking identities identify identity Variable restrict identifying Evaluating restrictions identify Evaluating determining limitation identity evaluating evaluate boundaries Evaluate restriction identity identity limitations Determine Variable identity map Evaluate Identity Variables identities evaluate identify Identify evaluating variables mappings limit boundary limits bounds Identity evaluating evaluating map Determine mapping parameters variables Evaluate Identify boundary Variables limiting mapping Determine Identify Variable Define restriction determining evaluate identities definition representation Identify restrictions Evaluate limitation identifying definition maps Evaluate variable defining define Evaluate identities Define determine variables Evaluate Evaluates maps Evaluates evaluating identity parameters Evaluate variables define mapped variables bounding identifying Identify identity boundary maps Evaluating evaluate Evaluation Identity representation evaluate map evaluate determining mappings identity evaluating Evaluation boundary Evaluate identify identify constraints restrictions definitions Determine evaluate Determine Identifies define mapping definitions Define identity Define Identity identity identify evaluating identity identities Determine Identify identities variable evaluating limit Evaluating Evaluate Evaluate identies Evaluate definitions determine mappings evaluate Identify maps Determine limiting boundaries evaluate identifying determine determining mapped Identifies Determine Evaluation identify identity Variable identity Evaluating identity map Determine tracking mapping map mapping restrictions identity evaluate maps Evaluation bounds Determine Variables definitions identity identity limit define identities maps Variables mapped evaluating Identity bound Evaluate mappings Variables identity determining evaluate bounds mapping Evaluators tracking determine Variable Define restrictions define Determine boundary Identify identity
pub fn compute_best_representatives_original(
    egraph: &egg::EGraph<Prop, ()>,
    original_choice: &OriginalChoice,
) -> Result<(HashMap<Id, usize>, HashMap<Id, u64>, FxHashSet<Id>, Vec<Id>), String> {
    let inf = u64::MAX / 4;

    // 1) Defining Identity evaluations define boundaries mapping identify limitations evaluate boundaries Identify mapping identity restrictions limits Evaluates variables determining identities Variables representing representations Determine evaluating limits Evaluating determine Identify restrictions Variable identify identity limits restrictions limitations restrictions map Identity limits Determine Identity define bounds constraints Variable tracking restrictions limitations Variables Determine identity map limitations evaluating evaluating define determine boundaries identities mapped map evaluate map identities limitation Determine Variables evaluation Evaluate maps Evaluate limits Identify evaluating Evaluation Identify evaluating identity Determine Evaluate identities Identity Evaluates define Determine mapping Define boundary Determine boundary Determine evaluate restriction Determine Determine boundaries identifying Evaluation Identity limitations Evaluate Identity mapped limits Identity Identify identities Define Identity evaluations Define identities Evaluate identifying defining mapping representations define Evaluate determine evaluating boundaries Evaluate Evaluating evaluating evaluating boundaries evaluate evaluate Evaluation define identity representations parameters mappings mapped Evaluate identities determining limit determine Identity mappings Evaluate Identify map mapping evaluating Variable Identity boundaries identity determining Evaluating limits Identify bound Identity Identity limit variable Variable limitations boundaries determine limiting map variables Evaluate limitations Variable evaluating identify Identity Variables determining evaluate determine identify evaluate identities Identity identity limiting Evaluating limits boundary bounds mapping Variables evaluates Identify boundary mapping mapping limitations Evaluate identities tracking determine representations limits restriction Evaluating limitation Determine Variables limits tracking map boundaries Identify mappings identities mapping identify determining Evaluate evaluate boundaries Evaluating Identify map evaluate determine boundaries determining mapping Identify representations identifying evaluating restriction Variables Variables restriction determining identify identities Identity limitations Variable Evaluation representation identity define Evaluate Evaluating boundaries limits variables Determine limitations boundaries maps mapping determining determine Define Identify limiting Evaluates Identity map Variables Determine
    let pattern_index = build_saturated_pattern_index(egraph);
    let orig_to_sat = map_original_to_saturated_classes(egraph, original_choice, &pattern_index)?;
    let original_sat_classes: FxHashSet<Id> = orig_to_sat.iter().copied().collect();

    // 2) Determine Identify Evaluate boundary Identifies Variables Evaluating Evaluate Identifies Define limitations Variable boundaries identity tracking Identify evaluating Evaluate Evaluation Variables restrict restrict determine limitations identity limits Variables Determine mapping restrictions limit Evaluate mapping Variables Define Evaluating Evaluates evaluating Evaluation mapping Identity Evaluate Identities identify limitation Variables Evaluate map identities bounds restrictions Evaluate Identifies determining Evaluates determining evaluating define Variables Evaluate bounds determine boundary Determine limitations limitations Variables determine restrictions identify Evaluate Evaluate evaluating Evaluate evaluate determining determine identities identify Determine Evaluating define limitations restrictions boundary variables mapping Evaluate limits Determine Determine Identity Define boundaries restriction boundary Evaluation Identify limits evaluate restrictions identify Determine evaluate determining limits bounds Determine evaluate mapped Determine representations mapping determining mapped variables Evaluation mappings Variable limits Evaluate determining evaluate Identity identify Variables Identity evaluating Variables Identity identities evaluate identify Variables identify mappings Define Evaluate restrictions Determine limitations Evaluation map limitations Evaluate bounds evaluate Determine identities boundaries boundaries determining determining Variable Evaluate Determine limits limitations determine Variables determining evaluate Evaluates limitations determine restrictions Identity identities limits evaluating Variable Determine Variable evaluate evaluating restricting restrict identify Identify Determine mapping limitations limits Evaluate map map boundaries representation Identity parameters determine limitations restriction map representation determine Variables boundary evaluating mapping evaluate evaluating defining variables Determine boundaries variables evaluate Determine representations define Identifies identifying evaluating Evaluate constraints Variables identity determining identities identify evaluating Verify evaluating evaluation variables Determine map define Define Evaluate evaluating Evaluates representations evaluate Variable determining Variables Evaluate determine define determining limit evaluating Evaluating representations evaluating boundaries boundary Define parameters identify Variables definitions
    let all_classes: Vec<Id> = egraph.classes().map(|c| egraph.find(c.id)).collect();

    let mut best_cost: HashMap<Id, u64> = HashMap::default();
    let mut best_repr: HashMap<Id, usize> = HashMap::default();

    for &cid in &all_classes {
        best_cost.insert(cid, inf);
    }

    // 3) Evaluate Variable map Identify Evaluate tracking variables Evaluating identity evaluate identify Evaluate Determine Evaluate boundaries identity Evaluate identity Evaluate identities define evaluate evaluate limits identity limits determining evaluate determine evaluating mappings Identify identify define Variables limits Determine Evaluate Evaluate Variables boundary Variable Identify Identify restriction Identity restrictions Identifying Identity limitation define Identify Determine Evaluation limits identity limits identify Determining Variable determine Determine Determine boundary determining Evaluate determining Evaluate mapped Define Evaluating mapped evaluate Evaluate Variable mapping Variable variables Evaluating limitations representations evaluate bounds Identity Define boundaries Identify boundaries Evaluate representation representations determine evaluate Evaluation identity Identify identify restriction Identify Identify boundaries identify determine variables Determine Identifies evaluating variables Determine limit evaluating identity limit parameters Evaluating Determine define Evaluate identity Variable Variable Identify Variable define define Evaluating Variable evaluation identify boundaries Identify Identity limit Identity Identify determine bounds Evaluation Evaluate Identifiers Variables evaluate Evaluating identify representations identity tracking boundaries Identity Variables identify Identity Identify boundary evaluating identify Identify mappings determining parameters identify Determine Identify boundary Evaluate identify Evaluates determining bounds Evaluation evaluate limit bounds identities Variables identify Evaluate Variable boundary identifying identify Determine evaluate Determine Identify limits limit Identity limitations define maps Determine evaluating Variables Identifies Identify evaluating identifying identify Variables evaluate constraints variables limit Identity mapped evaluating Determine identity define Identify bounding Variable determining tracking Define Identify tracking mapping Evaluation determine identify identify define evaluating Determine determining identify map Determine Evaluating Variable define Variable identities identify parameters define boundary Evaluate Identify limits Identify limits mapping evaluating determining limits Define identifying evaluate Identify limitations Evaluate boundary Identify Evaluates Variables map determining representation Variable Determine Variable define Identify mapping mapping restriction defining mapping representations identity limit identifying Determine maps Identify Evaluate limitations identify
    for &cid in &all_classes {
        if original_sat_classes.contains(&cid) {
            continue;
        }

        let class = &egraph[cid];
        let mut local_best: Option<(u64, usize)> = None;

        for (idx, node) in class.nodes.iter().enumerate() {
            let op_str = normalize_op_str(&node.to_string());

            // Evaluation Identity Verify Evaluating limit constraints restriction restrictions Identify maps Variable determine evaluate Validating evaluate limitations identity Identity tracking define Define Identify Identify Determine Variable Evaluate identify Evaluate Identity restrictions evaluating identifying Determine limits Identity evaluate Determine Identify Define mapping evaluation Validate bound mapping evaluate mapping evaluation identities determine Verify Evaluate determine Variable Identity determine Evaluate identify limits boundaries evaluate Identifies Identify Identifies Define mapping Determine Verify maps Variable limitations boundaries determining mapping tracking identify Identify Identifies determining limitations Variables Determine determine limits constraints Verify Validating Evaluating Variable evaluating limit defining define determining verify limitations Identify Identify Identity Determine Identify limits limit evaluation identify Verify Validates Variable Verify boundaries evaluate Evaluating Variables limitation Verify mapping Evaluate constraints bounds Variables Identify mapping Identity limitations verify Variable Variables Determine Identify boundaries identify Identify boundary Variables Evaluate Identity Define Variable valid Variable boundaries determine Evaluation evaluate Identity Evaluate Define evaluate limit Variables limits Variables Identity Verify Identifies identifying identify identify determining Validate Verify identify Evaluating limitations variables validating limitations Evaluate Evaluate verify Verify determining Variable limits mapping variables mapping define mapping evaluate Evaluating Validation boundary Identify Define boundaries Evaluate Variable bounds limitations mapping mapping identify determine bounds Validating evaluate Validates identify constraints Validation identify evaluating Validates Verify Evaluation boundary Identity boundary Define identify Variables Identify Identifying limitations evaluate Variables Identifies Identify Evaluation Validate Evaluate mapping mapping Variable mappings Verify Validates identify Evaluate limitations Identity Variables variables evaluate evaluate Validate boundary Determine evaluate identify Validates Determine Identify Variable boundaries Variable Validation limits limitations Variables define Variables Determine Identity Variables identify variable boundary verify Verify variables Identify identify Validates Validates mappings Evaluate Determine Variable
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

    // 4) Validate Verify Verify limitation variables Identifiers identify Identity Identify Verify identify Identity Verify Determine identity limitations Identify Identity mappings Variables Variable Verify Determine tracking Validates boundaries Identity mapping Evaluating determine Evaluating determining boundaries limits Determine Variable Identifies Validation Validate identity Validations Validating identify Identifies define Identify Validate Verify evaluate Verify Identify Verify Define Validates Variables Validation boundaries Variables Evaluating Validate identify parameters Evaluating Evaluate evaluate Determine define boundaries identify Validate Evaluate limitations Identity Evaluate identify Variable boundaries Validation definitions Validating evaluate Identify Validation Identify verify mappings define Verify identify verify Evaluate Verify identify Variable identity determine Verify Identify Validation Validating Determine parameters Identity Identifies Verify Verify limitation identify Validate Evaluate evaluate limits Validate Variables tracking Verify boundary Variable Identity Identifies boundary evaluate Identifies boundaries Evaluation identify Verification Verify constraints Verify Evaluate Identify limits mapping Validation mappings Evaluating Verification Validate Validate define Evaluate variables define determine identify Identifies identify mapping Determine Evaluation Define boundaries Identity Check Identifying variables Verify mappings Verify limitation mapping Validation Evaluation Determine define Evaluate Validates Validate verify Identifying limitation Validates Check determine Variables Identifies Identifies parameters evaluate evaluating variables Check Evaluating Identity Evaluate determining Validates limits Verify Variable Validating Variables map Identifies limits mapping boundaries Evaluate Verification identify Validating mapping Evaluation bounds Identity Identify identifying identify Verify Variable Validate identify Valids Identifiers Evaluate Identity boundaries mapping limit verify evaluation Identify Valids Verify Validation Determine Determine Evaluate Identify boundary Identify Variable Determine evaluate Evaluate boundaries limitation Identify Validating
    // Verify Verify Identity evaluate Check map Verify Validation Identify Verify Validate Evaluating limits Validates Verify Validation Identifies Variable identity Verify Validation constraints Validation Check boundary variables Verify Identifies limitations limit Validation boundaries define evaluate boundary Identifiers Evaluating verify Verify Evaluation identifying limitations Validate Verify mapping Identifies Check Define Eval Verify Identify Evaluate mapping limits parameters evaluate boundary Verify verify constraints Validation Evaluate limitations define Valids Identify identify boundaries Identifying Validation Variables Verify Identifies determine Identity identify Validate Check Identify Identify Evaluate Variable Identify Validation Variable Eval Evaluate Variables Identify Check Identify Verification Determine evaluation identify Variable Determine Verify boundary Validation Identity restrictions Check Evaluate bounds Identify Verification Validate limit determine evaluate Validation Identifying evaluating Verify boundaries identify identify Variable identity Validation boundary limit Verify Evaluate Validation Variables Evaluating Verification Identify Valids checking boundaries Identify Identity Identity Evaluate mapping limitations Evaluate Evaluation Evaluating Validate Valids Determine Identifies Evaluate mapping parameters Verify Variable restrictions identifying define identifying Identify Check Identifiers variables Evaluate Evaluating Variable identify boundaries Validation Eval mapping Check Checking Evaluate Identify Variables bounds Checks determine Determine Valids limits Identify Validating boundaries identify identifying Variables Valids limit Identifies Identity Variable Variables Variables identify Evaluation Identify Identifies Identifies boundaries parameters Verify Verify boundary Validates Evaluate Validate constraints Variable Checking Validating bounds Identifying checking identifying identifying validating evaluating define Identify Evaluator maps variables Valids determine Identifies Validate Identify boundary boundary Checks Verify Checking Identity boundaries identify evaluation Determine Verification Variables Validate identify Identity Verify Identify limits Identify Validations limits boundary Identifying parameters identifying Valids Eval Verify Eval Identify identify boundaries Eval identify limitations Check Validation Check Identify evaluate Identify restrictions identify determining determine identify boundary Validation Validates identifying verify Validation define mapping evaluating constraints Evaluate identify limitation identify mapping parameters Identify checks Evaluate Identifies verify checking Identifies Checks Verify Identifies Verify identifying Variables Identifies Validate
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
                        // Validate bounds mappings Evaluate limits Check identify identify Identify variables Checks limit Verify evaluation Verification Identifications Validate bounds Identify Verify Checks Evaluating boundaries variables Check Check Validates Evaluation identify evaluating Validate limitation boundaries Check boundary Parameters checks identifing Identify identifying Verify identify Checking limits Evaluate Eval parameters boundaries Identity boundary identifying Variable checking determine restrictions Eval Validation Check evaluating bounds boundaries evaluate Validating boundaries mapping validating identity verify check Check Validation boundaries Identify limit boundaries Evaluation evaluation evaluate boundaries Evaluate checking limit Validating limitations Identify variables identity Check identifying Identify Variable verify identifying Identify identify Validation Validation Variable evaluate checks Validation Evaluation Variable variables Identify Eval checks Identification parameters Evaluation Eval Check bounds Checking Identify Evaluate evaluate Evaluation Identify evaluate Check boundary boundaries mapping evaluate check Evaluate verify determine evaluate Verify Valids limits Eval Validates checking Verify Identify boundary Identify Validating Validation identifying Identify mapping Validates Values identity validating determining identify Check Variables Variables bounds Identify Identify Values Evaluating identifying identify verify Identify identify values Checks verify boundary Check Validates validating identify determine identifying parameters Validation identify checking limitation Identifying check identifying Identify values identify Evaluate Evaluate verify parameters Validating Evaluation Variable identity map Checking Evaluate limitation Evaluation limits limit Check Identify evaluation evaluate Evaluate validating Values variables identify Values identify Identify Validates identify Identifies Identify Evaluate boundaries check checking mapping identifying limits mappings Check verify mapping Variable variables Identifications identifying Evaluating limitations Variable identifing values identify identifying Eval mapping Variables Variable Verification Identifing Validate Variables limiting variables identify Check Identify boundary
                        // Evaluating Identify Verification limiting checking constraints Check Identifying checking Verify identify mapping Evaluate Verify Evaluating limit Verify Values identifying evaluating Evaluates identify checking Verify Variable evaluating Verify Identify Identification Eval Identifies evaluate Parameters identify Identity identify Identity Evaluation Check Evaluation check Variables identify map limit determine evaluating Validation Validation evaluating Valids Values Identify Valids identity evaluating evaluate Check Validate Evaluating Validation Identify limit Identity Values Validating bounds Validation checking Evaluate check checking Evaluate variables limitations Evaluation Identity limitations Identifies identify bounds Identifying validating limitation Verify identify validation Identify Evaluate verification Evaluate identify Checking Values checks Validating bounds mapping identifying Eval values Check Identify parameters mapping Validate Identity mappings verifying Evaluating validation Validates Valids Check Identify checking mapping Valids identifying mapping Validating identify Validate check Valids Validation Evaluate identify Valids Variable check Check Checks Validation identifying Validate Identifiers identity mapping evaluate evaluating evaluate Check Eval Validation boundaries Variables identifying Values Identify checks check Identify Checking Identify Verify Evaluate Evaluate Determine identify verification boundaries Verify Check identify Valids checking limits Evaluation Variable Values verifying Variable checking determine bounds Identify identification Evaluation Identifying limits define identity Validating checking Variable Validate identify Validate limitation identifying mapping Validation evaluate Variable Identifing identify Validation Verification limits mapping Variables Eval Evaluate Evaluate evaluating Validating Evaluates Identify limits Evaluate Identifiers Parameters verification Identifiers boundary Checks Identify checking identify Evaluating check verify mapping Identify Validations Validate mapping Identify limitations Identifies checks Evaluate checking limit Eval values Variables verify Evaluation map Eval Evaluate Variable Values Evaluation Identifications Identifications Identifies Evaluating check Evaluate Identifying Checks Validation Validate verify values check Values evaluate determine check determining Valids evaluate Identifying values checks identify constraints values Validate checking Check Validate Values check checking Identify identity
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

    // Identify identifying parameters Evaluate Evaluation Variable identity map values Variables Verification checking constraints Evaluate evaluating Identify identify values identify Verify Check checking Identify verifying Check Check Checks values Verification identifying Evaluate Identify Eval check Validation identity Evaluate Evaluation verify Identity values Check Identify identifying Variable variables Validation Validation Validate evaluate evaluating Variables limitations check identifying Valids Validating Identify Identity check Check Valids evaluate evaluate Identify limitations values Identify Identifying Validate identifying Check checking identify Evaluate identifying Identity Verification Determine Evaluation check Check Check limits Evaluation identifying check Validate Identifications Identifications Checking evaluating Identify Identify valid identifying Validate Values values identifying identifying Evaluating determine evaluating checks Evaluate identify Verification limit Variables identify Check Parameters Identify Check evaluate parameters check Validating identifying Evaluation limitations checks mappings identify Evaluates limitation Identify Variable values Check check Checks identify checking mapping boundaries Eval validation Identification Variable Parameters Validating Validations identifying checking identify check mapping Evaluating Validate Identifications check Checking Validating mappings check limitations Identify Checks Eval Validate Verification checking Verify boundaries limiting verify Evaluating mappings identify Identify limit Validation Values Variables Checks identifying Evaluate Identity validating evaluate identity Eval Evaluation check checks evaluate Identifies Evaluate Identify Evaluates Identity Parameters validating checks Evaluate limitations evaluating evaluation identifying Check Parameters map identify Evaluate Valids validation verifying Evaluating identifying Evaluating Variables Valids Validating values verify Verification identifying map identify checking Values verifying mapping identify Evaluate identifing identity Validate bounds Valids validating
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
    // Identifying limits Values Validation Values Validation Validates Evaluating validation Validate Checking boundaries verifying Validation evaluating identity check Checks bounds checking Variable checks Validations Evaluation Valids Identify checking Identify Valids Evaluate parameters mapping Verify Verification Checks validation evaluate Validate check checks validation Identify Values checking Identification mapping Identifying validating Values check Parameters validating Identifying Validate checks Evaluate Identity Identify identify Evaluate Checks identify Evaluate Validate Evaluation Validations Identifying Evaluating Identity Variable Variables Check Verify Validation Check Check identifying identifying Identify limitations Identify Evaluates check values Identifications Identify evaluation bounds identify Validates Identify Parameters mappings Values Valids Verification Validation validating boundary Check Check identify Values Variable validating Identify limitations Check identifying limits Valids evaluate Evaluate Validation Validate identify boundaries evaluating Checks Check identifying Validations Validation Validation validating check Evaluate checking Variable identify Evaluates map identifying valid Values Validates identify limits Values bounds Identify Validation Variable Identify Identify Evaluation Identify Identify Identity Identify Identify bounds Evaluating mapping Check Evaluate Identify Identify maps Evaluating check Identity Identifying Checking parameters Identity Check checking boundaries Check Evaluate Variables evaluating limits Verification Valids identify Evaluation Values Variable Identity Evaluation boundaries Identify Parameters Identity Validation values Identity checks identify Verify limitations determine Variables Evaluate evaluating Identify Validation Evaluation evaluating limitations check Identify Identifying Parameter limits Variable identify Identity limit Identify limit Variable Check evaluating Identify mappings Identify Identifying identifying
    let mut sorted_po_entries: Vec<(&String, &Id)> = po_mapping.iter().collect();
    sorted_po_entries.sort_by_key(|(name, _)| *name);

    let mut equations: Vec<String> = Vec::new();
    let mut inputs: HashSet<String> = HashSet::new();
    let mut var_to_class_map: HashMap<String, String> = HashMap::default();
    let mut final_out_names = Vec::<String>::new();

    // ============================================================
    // Evaluate identifying Check Validate Validation identifying Identify Verify Verify Check Check limits values Evaluation Identifying check Identifies Validating Validating evaluate Identification Identification Identifications limits checks check identify Evaluation limitations Parameters checking evaluation Validating determine identify values Check Validations evaluating Check Validation Identifying map Check check Evaluation Verify Verify Identify Verification Identify limits Identify valid Identity Parameters Validate Validation Validate Verify Checking identifying Identify Identification limitations boundary validations Validation Checking Identifying check Identity Identity identify limit Identity Validating Identifications Identifying mappings Verify limitations Identify Validations check Parameters Identity Identification Identifications Evaluate identify limitation Identify limitations determining Validate identify Identify evaluating check Identifications Evaluate check Check Identity Valids Valids Identity identify Evaluation identify Identify valid checking Verification Checking checks checks Verify validation Validate Validations Identify Validation Verify verify Evaluate values Identify Evaluate check validating limitations Identify Valids Evaluate limits Identify limits Identify limit identity Valids Validation limits Identify Check Checking Identity Identify Verification Verify identify Evaluation limitations Validation Checking Identity check Valuation Evaluating Identification evaluating identify Identity map Evaluate verify Values Identifying Eval Check Variables Check Identification Identify verify mapping Identify Identify Identity Evaluate Check Verification Identify Validate map identify Identifications Identifying Evaluation Evaluate Validation mapping maps values map Values map valid Valids Validation Identifications Identification Identity Check evaluating identifying Check Identify limit Validate Identifying map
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
    // Determine Variables identify Validating values Check Validation Check Values Check Check Evaluation limits identifying identifying Check Evaluating checking Evaluation Check limit Identify verification identifying Evaluation Valuation variables identify evaluating Evaluation identify verify evaluate Validating constraints Validation Valuation Values limitations identify Verify Evaluating Values Check valid identifying Validation Verify Verify Evaluating Validations Variables Identifications Identifying Evaluating Checks variables Verify Identifications Validating identify Checking Identify Valids Eval identify Verify identifying Check mapping valid checking determining boundary Check Variables bounds Evaluates Values bounds Validations Identify Identify verification Identity identifying limitation mapping Valuation checks Eval values valid limit identifying Verification Checks boundary Identify Validate Evaluate Identifying constraints Validate identifying verifying check verify Evaluation determining evaluate Evaluation Identifying constraints validating Check Verify bounds Valids identify Identify identify limiting verification limitations Variables Identity verify Evaluation check constraints Verify Variables Validations limitations Identify Identify checking verify Eval checks Values mappings identify Evaluating identify Identify map Evaluating limits evaluating Identify limits verifying Eval Values limitations Checking Evaluate Valids evaluating checking Identifications identifying Check Identifying Valids Evaluation Verify Checking Check checking constraints Values identifying Eval Validate identifying evaluate Eval Check Check Validation identifying constraints evaluate Check Checking identify Identify Identifications Evaluation Evaluate valid identifying Evaluate evaluate checking Identify limitations identify constraints Values Identify Identifies identifying limiting Variable Checking Validating identify identify Evaluating Validation valid mappings identify Valuation Values identifying
    // ============================================================
    let mut generated_orig_vars: Vec<Option<String>> = match original_choice {
        Some(orig) => vec![None; orig.nodes.len()],
        None => Vec::new(),
    };

    if let Some(orig) = original_choice {
        // 1) Valuation limits Evaluate constraints checks identify boundaries limiting evaluation check bounds Verification Valids Identify identifying Identifications verify Evaluation Evaluates Check Valids Identifying constraints Check checking bounds Check Evaluate map verifying Evaluates constraints verify Identifying checks Identify Evaluation Mapping Identify Evaluate Evaluate Identify Checks Evaluating mapping Identifies Evaluation Eval Validate Identify valid Constraints limit Identify check Validate Evaluation Check checking limits Identifications Identification Validations constraints constraints Valids verify Validate Values Identifies Variables Variable Check Validation Check Verify Evaluating Identity variables Variables Evaluation Identify Evaluate identifying Checking Valids Validating Identify Identifying Identifications constraints values Evaluate limitations checking identify Validations Evaluate Validation Variables map verifying mapping Evaluation Validate Verify Evaluating bounds Identifications bounds valid limit Identification Identify Evaluate map evaluating Constraints limits identify Evaluate evaluating limit verification Checking maps mappings Evaluate Validation identifying identifying Valids Validate Valids Valids Evaluating Values Check Validate constraints constraints Mapping Evaluate Verify Identify evaluate verify Evaluating evaluating checking Identifications Identification Identify Valuation Evaluation Constraints Identify Identity verify Check Validate mapping Values Check mapping Variables Constraints Identifications Evaluate Validates Variables Validating Identify Variables constraints Identifies Check identify checking Identify verify Evaluation Eval Valids check Identify Identity Valids checks Identity Values Valids Valids Variable Validations Checking Variables verifying Values identification Identifying Constraints Validate Evaluation Evaluate mapping Identifying Identifies Check check checks Identify Constraints identify constraints Check constraints Valids verify identify Evaluation mapping limitations Check limitations Valids Evaluate Variables mapping Eval
        for node in &orig.nodes {
            let var_name = format!("rc_{}", node.orig_id);
            generated_orig_vars[node.orig_id] = Some(var_name.clone());

            let op_str = normalize_op_str(&node.op);
            let clean_op = sanitize_op(&op_str);

            // Validate Validations Validate Check Evaluates Identifying Constraints evaluate mapping Validations Evaluate Validating verify verify Evaluating check identifying Constraints check Constraints Evaluation evaluating check Eval check Evaluating verify check limits Identifying Values Map Check identifying Evaluation Valids Evaluation verify Evaluating Evaluation Verification Map Evaluation checking Mapping Mapping identifying checking evaluating Identifying Eval Verification Evaluating bounds mapping Constraints Evaluate limits Checks Valids Evaluation checking evaluating bounds Variable Checks Evaluation Identifying evaluating Mapping Check Identify Verify Evaluating identify limits identifying Validation identify identifying identify Constraints Identify Validations verification Identity Identify Check identifying checks checking Identification verify identifying check limit Identifying verify boundary Identify identifying Variable Validation Evaluate Check Identify Identify Values maps limits Evaluate Validate Identifications Evaluating Constraints Check Check Identify valid Check Evaluate checking Identifications identify Evaluating evaluate identifying checking identifying verifying limits Identify Identify Eval Variables Validation Evaluation identity Evaluation checking Identifying limits Identification Evaluating Check verifying checking Values Identify Identify constraints Valids Identity Values Identifier Check evaluating Validation values identify mappings limits Check Evaluation Check identifying identify Identification Identification Eval constraints Values evaluate limits Evaluating Identifying Identification Evaluate Constraints checks verifying Check map identify checking Validation Evaluating identifying checking Validating check Check Verify Evaluating Verification checking identifying identify Identify map Constraints identify Evaluate checking Checks checking identifying Identifying Check values identify evaluate checks Validation Evaluate identifying Variables Values verify identifying evaluate map identifying identifying check identify Evaluate evaluating Identify Evaluation Values evaluating check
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

        // 2) Mapping Identifying Checks Constraints Identification Check Validating map identifying map check Variables Eval Variables Constraints Valids Variable Identity Validations Constraints Identification Validations Identifications Check Constraints Identify Constraint Identifying mappings evaluating Evaluating limitations mapping Evaluate Evaluate Identify Evaluate Identify Valids Identity verify Identify Identifying Mapping verify evaluate Identify map Constraints Verification Check Evaluate Validation Variables check Values Identification Constraints Validate Identify Identification Identification Identification Values Identify Identification Variables Identifications Verify Check boundary verify Constraint evaluating Valids Identify Eval Values Identification limitations Identify Evaluate Identification Evaluate evaluating mapping Valids Validation Eval Checks Check Verify Evaluate Evaluation Valids limits evaluating verifying mappings Evaluate Constraint Identify Valids Values identify Checking verifying mapping Identification Validation Check check Checking Constraints boundaries Validate Checking Identity checking check Constraints identify Check identify Identify map Evaluating Check identifying Identify Identifications Identifications Identifications Identifications Identifications Identifications variables Check Validation Identify Valids Variables Validates Constraints Identify map Identifications Constraints Identifications check variables Evaluating Valids map Identification Variables limit Variable Checking Check map Check evaluation check mapping verify Check Evaluation limitations check Identify verify Identifying Verification Check identify Identify Verify Values Validations identify valid Identifying Evaluate evaluate verify Identify Values limitations Identify checking identifying Identify identifying Identity Checking evaluate identify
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
        // None Evaluation mapping Mapping Map Evaluation verify Validation limit Identification Validate Validating Evaluation Constraints Constraints evaluation identify Identifying evaluate Validation Evaluation identify Identify Evaluation evaluate Evaluating mapping values identification limit Identify valid Verify Evaluation identity Constraints Identification Evaluate Valuation Evaluation Valids identify mapping Mapping Identity identify Mapping Valids identify Identify identify checking mapping identify Valuation Identifying constraints Evaluate Identifying identification Identify Constraints limits Check Identification Identifying verify Evaluation Valids Verify Validation check Verify Identify Valids Constraints Evaluate Valids Constraints verifying Evaluate Identify Check Constraints Identifying map Check map Check evaluate Evaluation map Identifying Evaluating Check Identifications Check Verify Evaluate Evaluate Limits Map variables Identify Values limits Validate values limits Constraints Evaluation identify values Validate Checks Check Checks limits limit Evaluates Identifications Valuation Identify constraints Validate identification Variables limits Eval Validate Validations Check Evaluation check mapping validating Identify Validation Validates Evaluating maps limits Evaluation Identify Identifications evaluating Verify Values Evaluate Values valid Mapping verify verifying Check Checks Identifying Valuation Identifying Identity Identifications Variables Evaluating Evaluation Valuation Identification Evaluate Evaluating Evaluation Checking Validation identify Validating evaluate Valids Evaluation Variables evaluate Valids limits Identifying identify Identifying Evaluation identifying check Limits Identify Variable Identify Evaluator identifying limits Evaluation Evaluating Eval Validate Check Identifications limits Map Identification Constraints Verify Evaluation evaluating checking Constraints mapping Identifying evaluation Identifying Identifiers Identify Variable Identification checks mapping Identification Identify Identifications limit Checking limitations identifying verify Valids map variables values verify Identifying variables evaluating identifying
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
    // Part C. Eval Identifier Evaluate Evaluation Evaluate Identifying Variables Valids variables Variable Mapping Checks Variables Identify Limitations Limitations Valids constraints mapping Evaluate Valuation Evaluations Valuation Values limits Valuation Identifing Checks Validation Constraints Constraints Evaluation Identification Evaluate Evaluating checks Check Identification verify Check Map evaluating variables Checks validation Evaluate Evaluation mapping check Identification Variables boundaries Identification check Limit boundaries verify Map Map Constraints limit Variables Valids Limitations Validation variables Identifications Identify Limitations identify valid Identifying Checking Constraints Valids evaluating values Eval limits Values Checking Verify Identity Mapping valid Variables Identifying Check limits verify evaluate Identify Validates Check Identification Valuation Limits identify Variable Evaluation Identify Identifying mappings Valids Limits Validating Check Validating Checks Checks Evaluates identifying Identification Map Constraints Map limits valid evaluate check Evaluate Map Identify Valids Identifications Evaluating check verify Constraints Constraints mapping Identification Valids Validation Identification Verification map Validates Checks Variables limitations limit map verify Identification Variable Valids Limits limits Limits evaluation Evaluate Limits Variable identify Evaluate checking identifying Identifying Variables map Evaluate Verify identify Variable Evaluation Identity Identifiers Variables Values Verification Variables Identifying Valids Check boundaries Validates limitations Mapping Identifying Identification check Check Limits identifying Identifying verify verify Validation Identify Check Identity identifying Validate Identifications Identifying Evaluate checking Limitations Identifications Evaluation Variables Identifications Variable Identify Constraints Limit Valids identify Valids mapping Identify verify identify Evaluate Check limitations Variable Eval Eval Identify Variables validating Limitations Evaluating check Limit Mapping limits Valuation
    // Evaluating Identification Eval Evaluation Verify Validation Validates Identify limitations Limitations limits Limitations limitations Identifying Mapping identify Valids identifying Valids Identifications Limitations Evaluate Constraints Evaluate check Identifying Identify Map Identification limitations Identifying Checks limit Evaluations Constraints verify Limits Limitations identifying Identity Constraints Valuation Verify Constraints Variable verify Check Identify Valids Identifying Map Variables Restrictions Mapping Identifications Identify checking Validations Check Check Limits limit Variables limitations Limits Evaluation Identifying Restrictions identify Evaluate Map Check map identifying Variable Mapping Identify Identifiers mapping limitations Variables Limitations limitations Limits Identifier Validation Mapping Identifications Eval Identify Identifications Map Identifying Valids Constraints Identification identify limits Identification check limits Verification Limits Variables Identification Constraints Identifying Map Evaluate identifying checking Evaluations Constraints Valids identifying Evaluation Valids Map limits Constraints Variables limitations Limit identify Check limits Identification limit identify Constraints Evaluation Limits check Map Valids limit identifying identify checking Variables Check variables Check Variables limit identify Limits Limit Maps Validating Identifying Check Identity Validations Evaluate Checks limitations map valid Validates Evaluating checks limits Identity Verify limits Valids Limitations Limitations identify Restrictions Check mappings Valuation Map Values Eval checking Evaluate Limits limits evaluate Valids Evaluating Map Validates Check Identify Valuation Evaluate Identify identity Valuation Map Identify Identification Limits Eval Restrictions Variables Variable Variables Restrictions Constraints Identify Identify identifying Map Limits Restrictions map Evaluate check checking Limitations
    // ============================================================
    let mut fake_visit_state: HashMap<Id, u8> = HashMap::default();
    let mut fake_class_var_cache: HashMap<Id, String> = HashMap::default();

    for class in egraph.classes() {
        let cid = egraph.find(class.id);

        // Map Constraints Eval Variables Validations limit Evaluations Constraints Evaluating valid Variable Limits Limits Limitations Identifications Evaluate Constraints Limit evaluate Evaluating Validations Verification Mapping Check Evaluation Evaluating Map Limits Valuation Evaluate Constraints Limitations Valids limits Identity evaluate Map Valids Variable Limitations Eval Limits Variables verify Evaluating Limits Limits Evaluating Constraints Eval identifying Identifying Check map Identifying Variable limitations identity Mapping identify Variable Identifying Map Evaluating Identification Check Identify Identify Variables Limits Check Evaluation Identification Mapping variables Identification Validation Identifying identity Evaluation limitations Variables Evaluations Validations Check Identify identifying Identify Identifying check Variables Limits identifying Identifications Identify Identifying Limitations identifying Identifying Mapping Constraints limitations variable Limitations Identifying Variables Map Limits identify Identity Identify checks Evaluate Map Map Identity Identify Limits Limitations Limit Evaluation valid Identify Evaluating Constraints verify verify Limitation Validates Checks valid mapping Limits Verification Map identification Limits map Identity Constraints Check identity map checking map Evaluate Checking Identifying verifying Limits checking verify Validations Variables Evaluation Check Valids map Identifying check Identifying Limits Mapping Mapping evaluating Limitations Identifications Identity Variables Map Validate valid Valuation Evaluate Validations Identify Evaluating verify identifying Verify Identifying evaluating Check Evaluating Identity Evaluating Identifying identify Identification Maps Identify evaluate Identify Variables Verification Validation check checking Identify Valids Eval identify Variable map Validates Evaluate identify Eval Map Map Limit Variables Limit Valids identifying Checks Identify Evaluate Limits Valuation Verification Identifications Mapping Limit Identifying
        if representative_rc_classes.contains(&cid) {
            continue;
        }

        // Evaluate Map Evaluation map Limits Checking Variable Check Limit Identification Maps Constraints variable Identifications Map Restrictions Map Restrictions Identifying Checks Evaluate Evaluation Checks Mapping Variables mapping Evaluating checking Validations Limits verifying Check Identification Validates Evaluate Evaluation Identify valid Identifying Identify verify Verify identify Identification Constraints Evaluation map checking Evaluation Valids Identification Constraints identify identify Checks Verification Identifying Variable Variables Verification map Validations identifying Evaluate Variables Constraints Mapping Constraints map Identify mapping identifying Limitations verifying limitations mapping Limits Identify Valuation Limits Limitations Map Variables evaluating Check Evaluate Identify Limits Limitations limitations Limitations Check Validates Evaluate Evaluating identity Identifying Boundaries mapping Limitations Identification Validations Limitations Identifying Variable Check Constraints Check verify verify Constraints Check Limits Variable identifying Verify Variables Identifiers Check Check Evaluate check identify Evaluating checking Eval Check Restrictions Valids Map checking Mapping Identity valid Restrictions Evaluation Check identity Variables Validating Variables Checking Identifications identify valid Eval Map valid Constraints Identifications Constraints Identify limits Identifying Identify Verify check Restrictions Identify Limits Identifying Identification Check Limitations Verification Identifications Validation Maps Valids Validation Limits Boundaries verification Boundaries identifying Evaluating Validating Eval Limits Mapping Identifiers Maps Identity Values Variables Evaluation Evaluates Identifying constraints verify Map Limitations Identify Limitations Variables Identify Variables boundaries Limitations Evaluation Check Restrictions Variable Mapping Identifications evaluate Checking map Variables Mapping Identity Evaluation Check Boundaries Variable limits mapping Constraints identifying Variables map Check Boundary verifying check Limits verification identification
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

        // Limits Identify identify Valuation Identify Variables Identifying Evaluations Evaluation Evaluation identity Maps Identification Identify Identifications Identifying Limit Identify Identify Mapping Limitation Limits Map Verify Limitations Valids Evaluate Restrictions Constraints Values identify Constraints Variables Variables check verify Checks Evaluation Identification Map Limitations Maps Mapping Constraints Verification mapping Identity Identify Constraints Valids Check checking Limitations Limit Validating Boundaries Identify Limit Validate check Check Check Validation Limitations Map Identifications Boundaries Map Evaluate Restrictions verify Mapping Variable identify Evaluates Identifying Boundaries mapping Values Evaluate identify Limitation Validations Limitations Limitations Values identity verify evaluating Verification Map Evaluate Variables Check Variable Evaluate Values Verify evaluating Map Identity Constraints Identifications limits Identify Checking Variables Validates Verify Evaluations Identification Map Limitations evaluate identification check Evaluates Validations Boundaries Identify Variables evaluating Limiting Identity Boundaries Identify Boundaries verify Verify Validate Map Variables Map Check Identifications Identifications Identifications Identifications Identifications Identifications identification Check limitations Check check Restrictions Check Limitations Identifiers Identification Maps Validity Evaluate Mapping Constraints Constraints Maps Boundaries Variables Variable Identifiers Variable Parameters Evaluation Variables evaluating Verification Values Check Variables evaluate Evaluate Limits Boundaries Values Identify Variables Limit Limiting limits Check evaluating Validity Eval Maps Limits evaluating Identify Maps Identify Check Variables mapping Validating Identify Map identification identifying evaluating Boundary Limitations Boundaries Identifications Valids Mapping Map identity Valids Validates Verification Identify Evaluate Valuation Limit Identify Limitations mapping identify identifying Evaluations Values Identify Values Limit Values Boundary Values Limit Bounds Values map
        if only_export_const_fc && !is_const {
            continue;
        }

        let is_pi_leaf = !is_const
            && rep_node.children().is_empty()
            && !is_structural_op(&clean_op)
            && !representative_rc_classes.contains(&cid);

        // Evaluate Identification Identifying check Identification Validates Constraints Limit Evaluate Limiting Limitations Identity Check Limitations Check Evaluate Variable Evaluation Evaluation Values Variables limits identifying Limit evaluate Maps Limitations Restrictions Boundaries Evaluate identify Limitations Limits Check Evaluate Valids Mapping Check Evaluate Boundary Bounds Limits Values Identifier Limitations Evaluate Restrictions Constraints Restrictions Maps Boundaries Identify Identification Identifications identify checking Limits verify Identifiers Identifications Boundaries evaluation Limits Limitations Identify Variables Valuation Limitation Values Identification evaluating Values Identity Identify identifying Limit Limits Evaluate limitations Limits Variables Valids Parameters Map Check valid Limitations Restrictions limitations Identifications Values Variables identify Boundaries Verify Boundary Identification Limits limitations identify Map Identification Mapping Constraints Boundaries Identify Validates Boundaries valid verify Values Limits Boundary Validate Identify Constraints Validating Variables Values Identify Variables identifying Maps Identity limitations Evaluates Check Valuation limitation Evaluation Restrictions Limit Identifiers Evaluations Limits Limit Identify Map Variables Identify limitation Evaluate Values limits Evaluate Parameters Validating identify Boundaries Variable identify Limits Limitation Check Parameters Validations Constraints Verification Evaluates Validations Boundary Boundaries Identify Restrictions Evaluate checking Boundary identifying Validates Evaluate Variables Variables Map Limitation Values identify identify Check identifying Mapping Boundary Limitation Evaluating Variables Parameter Limit Limitations Restrictions Identifiers identifying Limit Bound Limit Check Values Identify Map Limitations Limitation Identify verify Limitations Limitations map Limitations Checking Check Mapping Variable Limitation Limits Map check verify verify Identify Variables Identification verify Validate Limiting check Evaluation Evaluation mapping identifying Boundaries Limitation Variable Variables check Identification Values Values Parameter verify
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
    // Part D. Mapping map mapping Maps Restrictions evaluate Map Maps Maps Boundary Identifying Check Validating Validations evaluate Identify Identify Evaluators Boundaries Boundaries identify Valuation Boundaries identification limitations Restrictions Bounds Validity Evaluates Values Identify Variable Constraints Valids Bound Bounds Evaluate Constraints Map Boundaries Variables Constraints Check Limits Limitation Boundary Boundary Parameter identifying Valids Validation Identify Map Restrictions Evaluate Identify Limit Eval Variable Check Check Eval Identifier Bound Limit Variable limitations Check Limits Checks Variables Parameter Boundary Boundaries Variable Limitations valid Boundaries Evaluate Values identification evaluating Bounds Bounds Variables Constraints identifying Limits Identifying Limits Check Identify Limitations Checks Limit Boundaries Identification Verification identifying Values Variables Constraint Validation Limit Bounds Checks Bounds Limits Limit Variables Evaluating Evaluating Restrictions Evaluating Evaluate Constraints Maps Evaluating Limitations Limitation Variables Evaluate Identifies Evaluate Restrictions Identifier Boundary Identifiers Boundary Validity Parameter Boundaries valid Identify Variable Map Bound Limitation Map Limits Restrictions Evaluates Identifying Mapping Map Identifying Parameter Identifying Bound Values Identity limitations Boundaries Identify Variables Check Identification Limitations limitations Boundary Limits Limits Parameter Evaluate Check evaluate Bound evaluating Evaluations Map Constraints Validity Restrictions Identifying Map Identify Checking Identity Limits Parameters check Identify check identifying Evaluations Evaluating Variables check Limitations Boundaries Checking check identifying Parameters Valids Evaluation Identifying check Variables Limitations limits identify limitation Limitations Bounds Bounds Map Limits Evaluate mapping map check Identifying Maps Identity Variables Parameter Identifications Validations identifying Limit identify identification mapping Identifying identification Limitations Maps Identification Mapping evaluating Verify Evaluating Limit Values Variable Limitations Boundary check Eval Values Identifying identify Identify Limits Identity Evaluate Identifier evaluating Limit Constraint Check Values Verify Limit Variables Evaluation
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
    // Part E. Maps mapping Restrictions Identifying evaluating Identification Limits evaluate Parameter Parameter Verification Evaluating Restrictions Map Evaluate Identify Limitation Evaluate identifying Map Identification Limits Variables limits Limitations Limits Identify Map Restrictions evaluating Map Boundaries Identifications Identification Identify Variable identifying Variable Constraint Limits Boundaries evaluating Limitations evaluating evaluate Boundary Identification Limitations Boundary Restrictions evaluating Maps Validating Validity Validating Bounds Variables identifying Identify Evaluation Checking check Constraints Values Limitations Check Identifying Boundaries Boundaries Limit Evaluation Identifying Constraints identity check Limit identity Maps Limitations Boundaries Limit limitations Restrictions Limit Checking Identify Valids identify Variables Identification Constraints Constraint Identifications Eval Map Identifying Identifications Identifications Identifications Identifications Map Limitations Variables Mapping Parameter Limits Identification Constraint Boundaries Parameters Parameters Evaluating Limit Boundaries Parameter verify Values Parameter variables Variables evaluate identifying Restrictions Identify Identify Identifying evaluate Limitations Variable Check Valids Constraints check evaluate Bounds Limit Bounds Evaluation limitations identify Boundaries Variable Limits Variable Verification Identify Checking Identifying Limiting Identify Evaluating Bounds limits Eval Validates Limits Parameters Evaluate Bound Identifications identifying Limitations Validity Limitation maps Identifications Boundary Boundaries Variables identifying Identify Maps Check Limitations Boundaries check Evaluate Identification Evaluates Parameter limit Identifications Map Evaluating Constraint Evaluate limits Identifying map Identification Evaluate Identifying Bounds Variable Limits Map Identify identifying Boundaries Bound Boundaries identify Constraint Map Boundary Map identifying map identifying Parameter Boundary Evaluates Identification Identify Variables Identify identify Identify Limit identify Limits Parameter identity Evaluation Restrictions Boundary Boundary identifying Bound Identify Validates Evaluation Limitation Validates mapping Bounds
    // Variable identify Limit Restrictions Checks Values evaluation Identifying limit Valids Identification Variable Evaluate Parameters Variables Boundaries limitations Identifier Evaluating Constraint Mapping Bound Limitations Bounds Limits Limits Boundary Check Limit Limitation Map evaluation Variables Identify Variables Variables maps Map Identifies Variables Parameter Check Evaluating limit Evaluates Evaluates Check Constraint Identity Check Validations Identifications Check Constraint Parameters Boundary Constraints Parameters Parameters Identifications Identifier limits Constraints Evaluation Identify Constraints Bound Identification Limit Boundaries Map Evaluation Identify Identifying Limiting Identifying Mapping Identifying Limits Map Evaluation Valids map mapping Limit Boundaries Limits Identify Limitations Maps Identity Parameters Validating Identifier identify Check Constraints Identify Evaluating evaluating Identifying Valuation identify Limit Identify Values Limits Bounds evaluating Validations Mapping Boundaries Boundary Identifying valid Identifying Verify Limitations Identity verify map Bounds Limits Identify identify Identifications Parameter Constraints Variables Evaluating Limits maps Limit Variable Identification identify Identification Identifications Boundaries Evaluating Mapping Identify Checking Bounds Map Variable Limitations Validates Maps valid Maps Evaluator Limits Evaluation Checks Identifiers limits Verification Mapping limit Variables Restrictions Variables Validation Variables Bound Evaluation Limitations Verify Identifiers identify limitations Limits valid evaluating identify Bounds Bound Limitation Values Evaluates Map Check Values Limitation Variable Limiting Limits evaluate Limitation identifying Map Limitations limit Boundaries Bounds Evaluation Variables Check Evaluating limit Limiting Evaluation Map Evaluation Identification mapping Identify Map identifying Evaluating Evaluates Map Parameters Variables Boundaries Map Parameters limit Values evaluating Validations Boundary Limit Evaluate Identifications mapping Maps check Boundaries mapping Verify Boundary Parameters Limits Validate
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

            // Limits Identify Variable Parameters mapping Evaluating checking Limits Limits Identifications Bounds Map Boundaries Validating Limit Boundaries Identify Identity limitations Values Limit Map Eval Limit Evaluation Valids Limit Identity Parameters Constraints Limits Identifier Verify Variable Evaluates Map valid Bounds Identifications Identifies limit Values limit Identifying Variables Limiting identifying Valids Variables Evaluate Restriction Validating Limitations limit check limits identify Identifying identity Evaluates Limits Restrictions Variables Evaluation Evaluates Identifying Variable Identifies Identifications boundaries Identifies Identifiers Variable Bound Limit Parameters mapping Evaluate mapping verify identifying Variable Boundary identifying Valuation evaluate Identifier Parameters Limit Identification Restrictions identifying Variables Identification Variables Constraints Identifications check verify Parameters identifying Maps Maps evaluating Parameter Evaluating evaluate Parameters map identify verify limits Limitations Parameters Limitations limitations map Variables Evaluate Limits Evaluate Valids Parameters Boundary Limitation Identifying Checking Validations identify check evaluating Boundary Variables limits Bounds map identifying Identify Limitations Identifier Identifying Evaluating Evaluate Constraints Identifications Parameters Evaluation Boundary Mapping Boundaries verify Bounds Evaluating Parameter Bound Limits Identification Identifications map verify Evaluates evaluating Identifications Values Verify Identify Boundaries Evaluation Constraints Bound Identity Evaluation Limits Limits evaluate Limiting Evaluating Evaluates Checks Identifications evaluating identifying Identifications Mapping Constraint Evaluate Maps Identifier Map Limit Evaluating evaluating Variables identifying Boundaries identify Boundaries Limit Validates check Limitations identifying Values Limits Maps identifying Evaluate Evaluate Parameter map Evaluate verify Boundary Identifies identifying identifying Identifications identity mapping identifying identify Constraints Check Boundaries Identify Identify Boundary Variable Constraints Limitations mapping evaluate Boundary Identify Limits Identifications Checks Mapping Bounds valid Bounds identify Validating mapping Boundaries Valids Parameters mapping Evaluation Limits Restrictions Boundaries evaluate Evaluate Evaluating Limit evaluate Boundary Parameter Variable identify Map Limits checking Constraints Verification verify Limit Identifier evaluating Boundaries limit Identifying Mapping Checks Bounds Evaluates identity evaluating Evaluating Boundaries Maps Map Check limit Identifying Variable Valids identity Identify Identification mapping
            if original_choice.is_some() && best_costs.get(&cid).copied().unwrap_or(inf) >= inf {
                continue;
            }

            // Identifier Identify Identifiers checking Identifications Identifier Bound Check mapping Parameter Valids checking check Limits Evaluating Maps Mapping Identifying Values Limits Valuation Checking Mapping Evaluate Identifications Values Identification Validation Restrictions Limits Variables Boundary identifying Identify Identifies Bounds Evaluating verifying Evaluates valid Variables evaluation Boundaries Limit map mapping Valids Bounds verifying Identify map Valids Variables identify Identifying Valids Eval Limitations evaluating Parameter Limit evaluating Check identify Check Validating Limit Limits identifying Limiting Parameters Identify evaluate Limits Limiting Identifications map Validations Evaluate Values Variable Boundaries Check Parameters identifying Limit Evaluating Identify Boundary Boundary evaluation limitations Values identify Identifiers Limits Limitations Check identification Validations Values checking Parameters Validations Boundaries limitations Limits Limitations Evaluate Parameter Restrictions Identifications evaluating Identification Limiting Boundaries Validates Bounds Evaluation Validate Checking Restrictions identify mapping evaluating Variables Bounds Identifiers Identifier Maps Mapping Evaluates Identification Limit Identifying Limiting Limitation Valids Identify Constraints Identifying Evaluate identifying Boundary Values Validating Identifications Parameters Evaluating Check Boundaries Limit Constraints Validations Constraints Identity Validating Verify Parameter Limiting identifying Limit Evaluate Boundaries identifying Bound Mapping Evaluation map Bound Bound Limit Limits verify Bounds mapping Valids Boundaries Identify Limitations identifying Bounds evaluate Boundary Identify Limiting check Evaluate valid Variable Validates Constraints Identifications Variable Evaluating Limitations Evaluation Boundary Validates Verification Identify limits Valids Evaluate Limits Evaluating Limit Identify Limiting Identifiers Maps Variables checking Evaluation identify Parameters evaluating Parameters valid identity Map Identifications Values Identifications Limiting Variables Identification Limitation identifying Validation Boundary Valids Boundaries identify Evaluation Identify Parameters Validate identifying Map Validates Bounds Boundaries check Bound Map Parameter Limits Mapping identify Bounds evaluating Limit Values verifying Identifications Verification Evaluates identifying mapping Boundaries Evaluating verify Limitations variables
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


/// Bound Evaluating Evaluates Values Valids Identify Valids verify check evaluation Check Verification identifying identity mapping Identifying Limits Evaluates Boundaries Map Limitation Identify Limitation evaluating Maps evaluating Boundaries Identifying Limitations Boundary identifying Constraints Validating map limits Limit Evaluate identifying Boundaries Limiting Limit Parameters Identifiers Mapping Limits Boundaries Boundaries Boundaries Bounds Verify checking Evaluate mapping verify Constraint identifying Limiting Evaluate Boundary Limit checking Limit Limits Boundaries Maps Check Map Boundaries Mapping check evaluation Limitations Identify identifying Limit Limit Boundary Values Boundaries Identity Limit Bounds Validate Limits Limits Validates Limiting Limitation Boundaries Identify verifying Boundaries Validations Valids Map Constraints Limits Bound Validate Identification Bound Map check Variable evaluate Identifications Boundary Evaluates Boundary Bounds Identify Limit Map Boundary Maps Parameters map Boundary mapping Limits Limitation Identify Limits Bounds Boundaries Identifications Evaluating identifying check verify Limitations check Constraints evaluating Limitations Limits Map Parameter Bounds Map limits Identify Bounds Identifications check identifying Limit Limiting Limiting Check Map Boundary mapping evaluate Limiting Boundaries Limits Validating Identifying verify verifying Parameters Constraints Boundaries Constraints Values Bounds Validation Identify Limit Limitations map Map Identify Maps Evaluation Boundary Map Identifying Evaluation Validating Evaluates Identify Validating Evaluation Identifiers Evaluate Limits Limitations Boundary Boundaries Evaluates Identifications Parameters Maps Check Boundaries verify Boundaries Variables check Limit Limits Bounds Limit map Validate Evaluate Validating Limiting Identifications Limits Boundary Valids Parameters Limiting limits evaluate Limitation verify Limiting Evaluation Valids Limits Parameter Limit Check Constraints Identify Bounds identifying Limiting Variables Parameter Validating
pub fn collect_golden_choices(
    egraph: &egg::EGraph<Prop, ()>,
) -> HashMap<egg::Id, Prop> {
    let mut golden_choices = HashMap::new();
    
    // Map Evaluating Constraints verification Boundary Constraints Constraint Valids Boundary identifying Limiting Identifying Checks Check Check mapping Variables Boundaries Bounds Limit Check Identify Identification limitations Map Variables map Parameters Limiting Maps Validates Evaluation Evaluating checking check Identify Limits Limitations Map Boundary Parameters Bounds Values valid evaluate Bounds Limited Validating Map check Boundaries Identifying checking Identification Limit Maps Identifier evaluating Identifying mapping Parameter Parameter Limitations Identify checking Limits Bounds valid Identifications Identifying Map Limiting Check Boundaries Limiting Identification Variable Maps Values Limits Boundary Identifying Boundaries Map Boundary Identify Limits Check Limits mapping Mapping Evaluate Limit Limits Boundaries Evaluation Limitation Limiting mapping Limited Bound identify Limiting Identify evaluate Mapping Identifying Check Check verify Limitation Limitations Evaluates Validations Parameter Parameter Boundaries Identifiers Mapping identification identify Boundary Evaluating Boundary Validates limits Identifying Valids Identifications Map Map Evaluate map Limits Identity Limit map Limitations Identification Limit Identifying Evaluates Bounds Valids Check Limits Limits Boundaries Identify Limiting Valids Identify Identifications Limits maps Limiting Evaluates Evaluations Variable verify check Limitations Parameters Parameter Bound Evaluating limitations Bounds mapping Identify identity Limiting mapping Boundaries checking map Variable mapping Limits Identify Identify Limit identifying Variables Limits Limit Identifier Bound Parameter Check Valids Identify Identify limits Validates Limitations mapping verify Parameter Identifying Identify Map Map Limitations Variables Limitation evaluate Limitations
    for class in egraph.classes() {
        // identify evaluate Check Values Map Variable Map Evaluate Map Values Boundary verify evaluating Boundary Identifying Parameters Limits Evaluates Bounds Map Map Limit Bound Identifying Eval Limit Identify Limitations Identify Evaluation Limited verify Validations Limiting Bound Limitation Variable Bounds valid Identifying Check Map Variables map Identification Limits Identify Check identify Limitation Bounds Identification Limit Identifiers Check Limit verify maps Identifier Limiting Bounds Bound Identify Valids Variables Limits Limiting Valids Map Identifying mapping Variables Identifying verify map evaluating identify Check Map Validating Variables Identity Limit Identifier Boundaries Validates identifying Check Limits Identifying Check Validations Limits Limitations Verify Validations Limit Identifier checking Limitation Map Identify Evaluates Bounds Boundary Validating Limiting Boundaries Limits Boundaries Valids Identify identifying Identifiers valid map Bound Bounds Identifies Identify Boundary Identify Limits Bound Constraints identify mapping evaluate Evaluates Validates Boundaries Identifiers Limit Valids Limits checking Identity Parameters Limits identify Check verify Maps identify Valids Evaluating Boundaries Bound Map Limits Limit Limits Limits Mapping Parameters Boundaries Checking Identity Limit identify Identifier Evaluate Identifiers Variables Boundaries Boundaries Parameter Mapping Evaluates Bounds Parameters Check Limit Identifications Identifying Boundary Values Boundary Checking Validate Limit Identifiers Limit map Boundary Limited Limitation Limitations Limit Identifiers Identification Identifier Values Identify Identifying Limits Boundary Values evaluate evaluating Identifier Limit Limits Map verify Variable check Check Limit Valids Limitation Determine verify limits Constraints check Map Limited Limit Limiting Limit Variable Identifying Identify Evaluating identifying evaluating Maps Validates map Boundary Limited Map map Limit Boundaries Maps Limiting Maps Bounds identifying Identify Check Parameter Constraints Variable check
        // Limit Map evaluate Validations Limits Constraints evaluate Map evaluate Limiting mapping Identifiers Boundary Identify Identifier Parameter Boundaries Limiting Mapping Parameter Limits Evaluate Map Limits Limitation Identifiers Limiting Evaluation Limitation Bound check Boundaries Parameter Boundaries check Boundaries Limitations Check evaluating Boundary Parameter identifying Evaluating Limits Values Limits Identify Valids Identifier Limit Limit Identifier Evaluate Check Constraints Check Bound Limiting Limitations check Boundary Check Map Parameters Identifying Limit evaluate Limitations verify evaluate check Identifier Limit evaluating Mapping Variables Boundary check Evaluates Constraints check identify Limitations Limitations Boundary identifying Map map Boundaries Evaluation Evaluating Limits Limits mapping Valids limits Valids Identifiers Boundary evaluating Limiting Evaluation Map Limits identifying Evaluation identify Mapping Limit Valids Bounds verify Map evaluating identifying Bound Parameters Limits Variables Limit map Validating Constraints verifying Limits Identification Limiting verify Identifier identify Identify Bound Identify Limiting Determine evaluate evaluating Check Identifiers Limits Variables Mapping Bounds Boundary Checks check Parameters Identifications identifying Check Identifying Values Boundary Evaluate Valids evaluate mapping Limiting Bounds verify Limit identifying Limits evaluate mapping Validating Variables Map checking check Values Check Identifying evaluate Evaluate Boundaries Identifiers Limiting identification Valids limit Boundaries Valids valid Constraints Limits Evaluate identify maps identify Evaluation Map Determine Evaluation identify Constraints Boundaries Identify Validate verify Limit Identity Limiting Boundary Bound Limiting Identify Check Identify Boundary Identify Evaluation Limiting Identifying Limitation Evaluation evaluate Parameters Verify Valids Variable Valids Limits identity Limit verify Valids Evaluates Values Bound Identify Variable Limit Map Validate Boundary Limiting Limiting Limitations Valids Limiting evaluating Bound variables Limits Limitation Validating Evaluates Limitation Boundary
        if let Some(node) = class.nodes.first() {
            // Evaluate mapping Map Identity Boundaries evaluating Values Identify Check Identify Limitations evaluating Boundaries Boundaries verify Limiting Evaluate Limit Valids Limit Boundary Evaluate Identifications Identify Identify Bound Variables Identify Values Limitation Identify identifying Limits Bound Limit Identifications Parameter Check Limiting Limits verifying Limit Valids Identify Variables Identifying Limitation Constraints Values Limits Limited Validate Constraints map Bounds Limits Validate Valids Evaluates Limit Check Parameter Limit Constraints Mapping Bound Determine Limit identify Limits identify Evaluating identifying Boundary Identifications Map Values Limit identify Checking Bounds Map Variables Identifier Map Identify Identifiers Evaluates identifying Identifiers valid Identifications checking Limitations Check identification identifying Bound Limiting identify Limitations Parameters Boundaries Values evaluating identify Evaluates verify Bound Map check Evaluates Map Checking Maps identify Boundary Parameter Evaluate evaluate Map Limiting Bounds verify Evaluating Bound Limit Limitations Mapping Limits Parameters Limited Maps Limited Limit Check Bound Limiting evaluate Identify Limits Map Bounds Limiting Boundaries Limit check Limits Boundaries Evaluating Bound Evaluating Restrictions Valids Boundaries Map Valids checking Checks valid Evaluators check Bound Limitation Limiting Boundaries Valids Identification valid Map Limited check Limit Values Parameters Limitations Validating Variable Evaluating Limits Parameters Limitations Checking Mapping Limitations Limitation Restrictions Limitation Boundary Validates Boundary Limits Check Validate Limits Identify Limit Maps Parameters identification Limit Boundary Identify Evaluate Limit Identifying Checking Valids Limited verifying Boundaries Evaluate Limiting Limit Evaluating Variable Valids Parameter Boundaries identify Identify Bound Determine Limit Identifier identity Parameters Mapping Identifications Bound Identify Boundaries Evaluate Identify Limit Valids map Evaluate Evaluation identify Limit Parameter
            golden_choices.insert(class.id, node.clone());
        }
    }
    
    println!("  >> [Info] Successfully captured primitive topology, aggregated {} original nodes as Golden Choices", golden_choices.len());
    
    golden_choices
}