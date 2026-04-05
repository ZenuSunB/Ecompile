use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::error::Error as StdError;
use rustc_hash::FxHashMap;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant}; 
use std::collections::hash_map::DefaultHasher;
use std::fs::File;
use std::io::{BufRead, BufReader};
use rayon::prelude::*;
use serde_json::json;
use crate::extract::ExtractionResult;
use indexmap::IndexMap; 
//==================================================
//Data Structures
//==================================================

#[derive(Debug, Deserialize, Serialize)]
struct Graph {
    nodes: FxHashMap<String, Node>,
    root_eclasses: Vec<String>,
}


#[derive(Debug, Deserialize, Serialize)]
struct Node {
    op: String,
    children: Vec<String>,
    eclass: String,
    cost: f64,
}

// ==================================================
// Step 1: Process JSON with Choices
// ==================================================
pub fn process_circuit_conversion(
    extraction_result: &crate::extract::ExtractionResult,
    saturated_graph_json: &str,
    prefix_mapping_path: &str,
    is_large: bool,
) -> Result<String, Box<dyn StdError>> {
    let dag_cost_json = extraction_result.dag_cost_json.as_ref()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "DAG cost JSON not found"))?;

    extraction_result_to_eqn(dag_cost_json, saturated_graph_json, prefix_mapping_path, is_large)
}



/// Converts extraction result to equation format
pub fn extraction_result_to_eqn(
    dag_cost_json: &str,
    saturated_graph_json: &str,
    prefix_mapping_path: &str,
    is_large: bool,
) -> Result<String, Box<dyn StdError>> {
    let processed_json = process_json_with_choices(dag_cost_json, saturated_graph_json)?;
    let simplified_json = process_json_simplify_keys(&processed_json)?;
    let final_json = update_root_eclasses(saturated_graph_json, &simplified_json)?;
    json_to_eqn(&final_json, prefix_mapping_path, is_large)
}


// pub fn process_circuit_conversion_extraction_json(
//     extraction_result: &crate::ExtractionResult,
//     saturated_graph_json: &str,
//     prefix_mapping_path: &str,
//     is_large: bool,
// ) -> Result<(String, String), Box<dyn StdError>> {
//     // 获取 DAG Cost JSON
//     build_final_json_and_eqn(
//         extraction_result,
//         saturated_graph_json,
//         prefix_mapping_path,
//         is_large,
//     )
// }

/// Processes JSON with choices to filter nodes
fn process_json_with_choices(
    extraction_result_json: &str,
    saturated_graph_json: &str,
) -> Result<String, Box<dyn StdError>> {
    let extraction_data: Value = serde_json::from_str(extraction_result_json)?;
    let saturated_graph: Graph = serde_json::from_str(saturated_graph_json)?;

    let choices: FxHashMap<String, String> = serde_json::from_value(extraction_data["choices"].clone())?;
    let values: HashSet<&str> = choices.values().map(|v| v.as_str()).collect();

    let new_nodes: FxHashMap<String, Node> = saturated_graph
        .nodes
        .into_iter()
        .filter(|(key, _)| values.contains(key.as_str()))
        .collect();

    let result = serde_json::json!({ "nodes": new_nodes });
    Ok(serde_json::to_string_pretty(&result)?)
}

// ==================================================
// Step 2: Simplify JSON Keys
// ==================================================
/// Simplifies keys in the input JSON
fn process_json_simplify_keys(input_json: &str) -> Result<String, Box<dyn StdError>> {
    let data: Value = serde_json::from_str(input_json)?;
    let mut new_nodes: FxHashMap<String, Node> = FxHashMap::default();

    if let Some(nodes) = data["nodes"].as_object() {
        for (key, value) in nodes {
            let new_key = key.split('.').next().unwrap().to_string();
            let mut node: Node = serde_json::from_value(value.clone())?;
            node.children = node.children
                .iter()
                .map(|child| child.split('.').next().unwrap().to_string())
                .collect();
            new_nodes.insert(new_key, node);
        }
    } else {
        return Err("Input JSON does not contain a 'nodes' object".into());
    }

    let result = serde_json::json!({ "nodes": new_nodes });
    Ok(serde_json::to_string_pretty(&result)?)
}

// ==================================================
// Step 3: Update Root Eclasses
// ==================================================

/// Updates root eclasses in the target JSON
fn update_root_eclasses(graph_json: &str, target_json: &str) -> Result<String, Box<dyn StdError>> {
    let source_data: Value = serde_json::from_str(graph_json)?;
    let mut target_data: Value = serde_json::from_str(target_json)?;

    let root_eclasses = source_data["root_eclasses"].as_array().unwrap_or(&Vec::new()).to_owned();
    target_data["root_eclasses"] = serde_json::json!(root_eclasses);

    Ok(serde_json::to_string_pretty(&target_data)?)
}

// ==================================================
// Step 4: Convert JSON to Equation Format
// ==================================================
// fn json_to_eqn(json_str: &str, prefix_mapping_path: &str, is_large: bool) -> Result<String, Box<dyn StdError>> {
//     let graph: Graph = serde_json::from_str(json_str)?;

//     if is_cyclic_graph(&graph.nodes) {
//         return Err("The graph is cyclic.".into());
//     }

//     let prefix_mapping = read_prefix_mapping(prefix_mapping_path);
//     //println!("prefix mapping: {:?}", prefix_mapping);
//     let mut final_content = String::with_capacity(graph.root_eclasses.len() * 1000);

//     for root in &graph.root_eclasses {
//         let mut visited = FxHashMap::default();
//         let mut visit_count = FxHashMap::default();

//         let equation = dag_to_equations(&graph.nodes, root, &mut visited, &mut visit_count, is_large);

//         let variables: Vec<String> = graph.nodes.values()
//             .filter(|node| node.children.is_empty() && node.op != "1" && node.op != "0")
//             .map(|node| node.op.clone())
//             .collect::<HashSet<_>>()
//             .into_iter()
//             .collect();

//         let parts: Vec<String> = equation.split('&').map(str::trim).map(String::from).collect();

//         let content = generate_eqn_content(&variables, parts, "p", visited, &prefix_mapping);
//         final_content.push_str(&content);
//         final_content.push('\n');
//     }

//     Ok(final_content)
// }

fn json_to_eqn(json_str: &str, prefix_mapping_path: &str, is_large: bool) -> Result<String, Box<dyn StdError>> {
    let graph: Graph = serde_json::from_str(json_str)?;

    if is_cyclic_graph(&graph.nodes) {
        // println!("The graph is cyclic, shutdowning down the process...");
        return Err("The graph is cyclic.".into());
    }

    let prefix_mapping = read_prefix_mapping(prefix_mapping_path);
    let mut final_content = String::with_capacity(graph.root_eclasses.len() * 1000);

    for root in &graph.root_eclasses {
        let mut visited = FxHashMap::default();
        let mut visit_count = FxHashMap::default();
        calculate_ref_counts(&graph.nodes, root, &mut visit_count);
        let equation = dag_to_equations(&graph.nodes, root, &mut visited, &mut visit_count, is_large);
        let variables: Vec<String> = graph.nodes.values()
        .filter(|node| {
            node.children.is_empty()
                && node.op != "1"
                && node.op != "0"
                && !node.op.starts_with("apx_tag_")
                && !node.op.starts_with("__tag_apx_")
        })
        .map(|node| node.op.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
        // 处理拼接符
        let parts: Vec<String> = equation.split(" & ").map(str::trim).map(String::from).collect();
        let content = generate_eqn_content(&variables, parts, "p", visited, &prefix_mapping);
        final_content.push_str(&content);
        final_content.push('\n');
    }

    Ok(final_content)
}

// ✅ 新增辅助函数：递归计算引用计数
fn calculate_ref_counts(
    nodes: &FxHashMap<String, Node>,
    current_id: &str,
    counts: &mut FxHashMap<String, usize>,
) {

    let node = match nodes.get(current_id) {
        Some(n) => n,
        None => return,
    };
    // 如果是 apx 节点，它只是一个“指针”或“包装”
    if node.op == "apx" || node.op == "apx_not" {
        // 我们不增加 apx 节点本身的计数，而是直接递归它的孩子
        // 这样 apx 孩子的引用计数会真实反映它在逻辑中被使用的次数
        for child_id in &node.children {
            calculate_ref_counts(nodes, child_id, counts);
        }
        return; 
    }

    // 获取当前计数并加 1
    let count = counts.entry(current_id.to_string()).or_insert(0);
    *count += 1;

    // 如果计数 > 1，说明该节点已经被访问过，不需要再次遍历其子节点
    if *count > 1 {
        return;
    }

    // 如果是第一次访问，则递归遍历子节点
    if let Some(node) = nodes.get(current_id) {
        for child_id in &node.children {
            calculate_ref_counts(nodes, child_id, counts);
        }
    }
}

fn stage1_choices(dag_cost_json: &str, saturated: &str) -> Result<String, Box<dyn StdError>> {
    process_json_with_choices(dag_cost_json, saturated)
}

fn stage2_simplify(json1: &str) -> Result<String, Box<dyn StdError>> {
    process_json_simplify_keys(json1)
}

fn stage3_add_roots(saturated: &str, json2: &str) -> Result<String, Box<dyn StdError>> {
    update_root_eclasses(saturated, json2)
}

fn stage4_to_eqn(json3: &str, map_path: &str, is_large: bool)
    -> Result<String, Box<dyn StdError>> {
    json_to_eqn(json3, map_path, is_large)
}
// ------------------------------------------------------------

pub fn build_eqns_pipeline(
    extractions: Vec<ExtractionResult>,
    saturated_graph_json: &str,
    prefix_mapping_path: &str,
    is_large: bool,
    dump_intermediate: bool,
) -> Result<Vec<(String, String)>, String> {
    // -------- 阶段 0：准备 DAG JSON ---------------------------------
    let p0: Vec<&str> = extractions
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            e.dag_cost_json
                .as_deref()
                .ok_or_else(|| format!("[{idx}] missing dag_cost_json"))
        })
        .collect::<Result<_, _>>()?; // 主线程收集 Result

    // -------- 阶段 1：并行 choices ----------------------------------
    let p1: Vec<String> = p0
        .par_iter()
        .map(|dag_json| {
            stage1_choices(dag_json, saturated_graph_json)
                .map_err(|e: Box<dyn StdError>| e.to_string())
        })
        .collect::<Vec<_>>()              // Vec<Result<String, String>>
        .into_iter()
        .collect::<Result<_, _>>()?;      // 折叠到 Result<Vec<_>, String>

    if dump_intermediate {
        p1.iter()
            .enumerate()
            .for_each(|(i, s)| std::fs::write(format!("tmp/1_choices_{i}.json"), s).unwrap());
    }

    // -------- 阶段 2：并行 simplify ---------------------------------
    let p2: Vec<String> = p1
        .par_iter()
        .map(|j1| stage2_simplify(j1).map_err(|e| e.to_string()))
        .collect::<Vec<_>>()
        .into_iter()
        .collect::<Result<_, _>>()?;

    if dump_intermediate {
        p2.iter()
            .enumerate()
            .for_each(|(i, s)| std::fs::write(format!("tmp/2_simpl_{i}.json"), s).unwrap());
    }

    // -------- 阶段 3：并行 add roots --------------------------------
    let p3: Vec<String> = p2
        .par_iter()
        .map(|j2| stage3_add_roots(saturated_graph_json, j2).map_err(|e| e.to_string()))
        .collect::<Vec<_>>()
        .into_iter()
        .collect::<Result<_, _>>()?;

    if dump_intermediate {
        p3.iter()
            .enumerate()
            .for_each(|(i, s)| std::fs::write(format!("tmp/3_roots_{i}.json"), s).unwrap());
    }

    // -------- 阶段 4：并行 to .eqn ---------------------------------
    let pairs: Vec<(String, String)> = p3
        .par_iter()
        .map(|j3| {
            stage4_to_eqn(j3, prefix_mapping_path, is_large)
                .map(|eqn| (j3.clone(), eqn))
                .map_err(|e| e.to_string())
        })
        .collect::<Vec<_>>()
        .into_iter()
        .collect::<Result<_, _>>()?;

    Ok(pairs) // 与输入顺序一致
}

pub fn build_eqns_pipeline_light_(      
    extractions: Vec<ExtractionResult>,      
    saturated_graph: &egraph_serialize::EGraph,  
    prefix_mapping_path: &str,      
    is_large: bool,      
    dump_intermediate: bool,      
) -> Vec<Result<(String, String), String>> {
        
    let nodes = &saturated_graph.nodes; 
    let root_eclasses = &saturated_graph.root_eclasses;  

    // 将整个转换流程包装在一个闭包里，方便对每一个 Extraction 单独处理
    extractions.into_par_iter().enumerate().map(|(idx, e)| {
        // 内部逻辑：将原来的 5 个阶段合并对单体进行操作，这样某个单体失败不会影响他人
        let dag_json = e.dag_cost_json
            .as_deref()
            .ok_or_else(|| format!("[{idx}] missing dag_cost_json"))?;

        let j1 = stage1_choices_optimized(dag_json, nodes, root_eclasses)
            .map_err(|e| e.to_string())?;

        let j2 = stage2_simplify(&j1).map_err(|e| e.to_string())?;

        let j3 = stage3_add_roots_optimized(root_eclasses, &j2)
            .map_err(|e| e.to_string())?;

        let eqn = stage4_to_eqn(&j3, prefix_mapping_path, is_large)
            .map_err(|e| format!("Cyclic Error at [{}]: {}", idx, e))?;

        Ok((j3, eqn))
    }).collect() // 这里不再有 ?，返回 Vec<Result<...>>
}

pub fn build_eqns_pipeline_light(      
    extractions: Vec<ExtractionResult>,      
    saturated_graph: &egraph_serialize::EGraph,  // 接收结构化数据  
    prefix_mapping_path: &str,      
    is_large: bool,      
    dump_intermediate: bool,      
) -> Result<Vec<(String, String)>, String> {      
        
    // ===== 直接使用结构化数据，无需解析 =====    
    let nodes = &saturated_graph.nodes; 
    let root_eclasses = &saturated_graph.root_eclasses;  
    // -------- 阶段 1：准备 DAG JSON ---------------------------------    
    let p0: Vec<&str> = extractions    
        .iter()    
        .enumerate()    
        .map(|(idx, e)| {    
            e.dag_cost_json    
                .as_deref()    
                .ok_or_else(|| format!("[{idx}] missing dag_cost_json"))    
        })    
        .collect::<Result<_, _>>()?;    
    // -------- 阶段 2：并行 choices（使用预解析数据）----------------    
    let p1: Vec<String> = p0    
        .par_iter()    
        .map(|dag_json| {    
            stage1_choices_optimized(dag_json, &nodes, &root_eclasses)    
                .map_err(|e: Box<dyn StdError>| e.to_string())    
        })    
        .collect::<Vec<_>>()    
        .into_iter()    
        .collect::<Result<_, _>>()?;    
    // -------- 阶段 3：并行 simplify（不变）-------------------------    
    let p2: Vec<String> = p1    
        .par_iter()    
        .map(|j1| stage2_simplify(j1).map_err(|e| e.to_string()))    
        .collect::<Vec<_>>()    
        .into_iter()    
        .collect::<Result<_, _>>()?;    
    // -------- 阶段 4：并行 add roots（使用预解析数据）--------------    
    let p3: Vec<String> = p2    
        .par_iter()    
        .map(|j2| stage3_add_roots_optimized(&root_eclasses, j2)    
            .map_err(|e| e.to_string()))    
        .collect::<Vec<_>>()    
        .into_iter()    
        .collect::<Result<_, _>>()?;    
    // -------- 阶段 5：并行 to .eqn（不变）-------------------------    
    let pairs: Vec<(String, String)> = p3    
        .par_iter()    
        .map(|j3| {    
            stage4_to_eqn(j3, prefix_mapping_path, is_large)    
                .map(|eqn| (j3.clone(), eqn))    
                .map_err(|e| e.to_string())    
        })    
        .collect::<Vec<_>>()    
        .into_iter()    
        .collect::<Result<_, _>>()?;    
    Ok(pairs)    
}
// 优化后的阶段函数，直接使用预解析的数据  
#[derive(Deserialize)]
struct ChoicesOnly {
    choices: HashMap<String, String>,
}

fn stage1_choices_optimized(
    dag_json: &str,
    nodes: &IndexMap<egraph_serialize::NodeId, egraph_serialize::Node>,
    _root_eclasses: &[egraph_serialize::ClassId], // 这个参数目前没用到，可以忽略
) -> Result<String, Box<dyn StdError>> {
    // 1. 快速解析：只提取 choices 字段
    // 使用结构体反序列化比 serde_json::Value 更快
    let parsed: ChoicesOnly = serde_json::from_str(dag_json)?;
    // 2. 精准查找：只处理 choices 中涉及的节点
    // 使用 HashMap 收集结果，Key 是 String，Value 是 &Node (引用，避免克隆节点数据)
    let mut filtered_nodes = HashMap::with_capacity(parsed.choices.len());
    for node_id_str in parsed.choices.values() {
        // 注意：这里假设 egraph_serialize::NodeId 可以从 String 构建
        // 如果你的 NodeId 是其他类型，可能需要调整 key 的构建方式
        let key = egraph_serialize::NodeId::from(node_id_str.clone());
        // 直接在 IndexMap 中查找 (O(1) 复杂度)
        if let Some(node) = nodes.get(&key) {
            // 直接存入引用，直到最后一步才序列化
            filtered_nodes.insert(node_id_str, node);
        } else {
            // 可选：处理找不到节点的情况（通常不应发生）
            // eprintln!("Warning: Node {} found in choices but not in saturated graph", node_id_str);
        }
    }
    // 3. 构造最终 JSON
    // 使用 serde_json::json! 宏直接构建结构，serde 会自动处理 &Node 的序列化
    let result = serde_json::json!({
        "nodes": filtered_nodes,
    });
    // 4. 生成字符串
    Ok(serde_json::to_string_pretty(&result)?)
}
  
fn stage3_add_roots_optimized(    
    root_eclasses: &[egraph_serialize::ClassId],  // 修改类型  
    input_json: &str,    
) -> Result<String, Box<dyn StdError>> {    
    let mut data: serde_json::Value = serde_json::from_str(input_json)?;    
        
    // 将 Vec<ClassId> 转换为 Vec<String>  
    let root_eclasses_str: Vec<String> = root_eclasses  
        .iter()  
        .map(|class_id| class_id.to_string())  
        .collect();  
        
    data["root_eclasses"] = serde_json::to_value(root_eclasses_str)?;    
        
    Ok(serde_json::to_string_pretty(&data)?)    
}
// ===================================================
// Helper functions for JSON to Equation Conversion
// ===================================================

// ===================================================
// Helper functions (in json2eqn): Check for Cycles
// ===================================================

/// Checks if the given graph contains cycles
fn is_cyclic_graph(nodes: &FxHashMap<String, Node>) -> bool {
    let mut visited = FxHashMap::default();
    let mut rec_stack = FxHashMap::default();

    nodes.keys().any(|node_id| {
        !visited.contains_key(node_id) && is_cyclic_util(nodes, node_id, &mut visited, &mut rec_stack)
    })
}

/// Helper function for is_cyclic_graph to perform depth-first search
fn is_cyclic_util(
    nodes: &FxHashMap<String, Node>,
    node_id: &str,
    visited: &mut FxHashMap<String, bool>,
    rec_stack: &mut FxHashMap<String, bool>,
) -> bool {
    visited.insert(node_id.to_string(), true);
    rec_stack.insert(node_id.to_string(), true);

    if let Some(node) = nodes.get(node_id) {
        for child_id in &node.children {
            if !visited.get(child_id).unwrap_or(&false) {
                if is_cyclic_util(nodes, child_id, visited, rec_stack) {
                    return true;
                }
            } else if *rec_stack.get(child_id).unwrap_or(&false) {
                return true;
            }
        }
    }

    rec_stack.remove(node_id);
    false
}

// ===================================================
// Helper functions (in json2eqn): Generate Unique IDs
// ===================================================

/// Generates a unique ID for a given string
fn string_to_unique_id(s: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}

// ===================================================
// Helper functions (in json2eqn): Convert DAG to Equations
// ===================================================

/// Converts a DAG to equations
// fn dag_to_equations(
//     nodes: &FxHashMap<String, Node>,
//     node_id: &str,
//     visited: &mut FxHashMap<String, String>,
//     visit_count: &mut FxHashMap<String, usize>,
//     is_large: bool,
// ) -> String {
//     *visit_count.entry(node_id.to_string()).or_insert(0) += 1;

//     if let Some(expr) = visited.get(node_id) {
//         return format!("new_n_{}", node_id);
//     }

//     let node = &nodes[node_id];
//     let expression = match node.op.as_str() {
//         "&" => {
//             let mut result = String::with_capacity(node.children.len() * 20);
//             for (i, child_id) in node.children.iter().enumerate() {
//                 if i > 0 {
//                     result.push_str(" & ");
//                 }
//                 result.push_str(&dag_to_equations(nodes, child_id, visited, visit_count, is_large));
//             }
//             result
//         }
//         _ => {
//             let operands: Vec<String> = node.children
//                 .iter()
//                 .map(|child_id| dag_to_equations(nodes, child_id, visited, visit_count, is_large))
//                 .collect();

//             match operands.len() {
//                 0 => node.op.clone(),
//                 1 => format!("{}({})", node.op, operands[0]),
//                 2 => {
//                     if is_large {
//                         let (lhs, rhs) = (operands[0].clone(), operands[1].clone());
//                         let (lhs_id, rhs_id) = (
//                             if lhs.len() > 50 { Some(string_to_unique_id(&lhs)) } else { None },
//                             if rhs.len() > 50 { Some(string_to_unique_id(&rhs)) } else { None },
//                         );
//                         if let Some(id) = lhs_id { visited.insert(id.to_string(), lhs.clone()); }
//                         if let Some(id) = rhs_id { visited.insert(id.to_string(), rhs.clone()); }
//                         format!(
//                             "({} {} {})",
//                             lhs_id.map_or_else(|| lhs, |id| format!("new_n_{}", id)),
//                             node.op,
//                             rhs_id.map_or_else(|| rhs, |id| format!("new_n_{}", id))
//                         )
//                     } else {
//                         format!("({} {} {})", operands[0], node.op, operands[1])
//                     }
//                 }
//                 _ => unreachable!(),
//             }
//         }
//     };

//     if visit_count[node_id] > 1 && (expression.contains(' ') || expression.contains('(')) {
//         visited.insert(node_id.to_string(), expression.clone());
//     }

//     expression
// }

// ==================================================
// Core: DAG to Equation String
// ==================================================
// ==================================================
// Core: DAG to Equation String
// ==================================================
fn dag_to_equations(
    nodes: &FxHashMap<String, Node>,
    node_id: &str,
    visited: &mut FxHashMap<String, String>,
    ref_counts: &FxHashMap<String, usize>,
    is_large: bool,
) -> String {
    // 1. Cache hit
    if visited.contains_key(node_id) {
        return format!("new_n_{}", node_id);
    }

    let node = &nodes[node_id];

    let is_concat_op = node.op == "&";
    let is_apx_op = node.op == "apx" || node.op == "apx_not";

    // 2. Formatting
    let expression = if is_concat_op {
        // 拼接节点：递归所有孩子
        let mut child_exprs = Vec::with_capacity(node.children.len());
        for child_id in &node.children {
            child_exprs.push(dag_to_equations(nodes, child_id, visited, ref_counts, is_large));
        }
        child_exprs.join(" & ")
    } else if is_apx_op {
        // apx/apx_not:
        // child[0] = 真正逻辑输入
        // child[1] = tag，忽略
        let child = if let Some(real_child) = node.children.get(0) {
            dag_to_equations(nodes, real_child, visited, ref_counts, is_large)
        } else {
            "0".to_string()
        };

        if node.op == "apx_not" {
            format!("!({})", child)
        } else {
            child
        }
    } else {
        // 普通逻辑节点：递归所有孩子
        let mut child_exprs = Vec::with_capacity(node.children.len());
        for child_id in &node.children {
            child_exprs.push(dag_to_equations(nodes, child_id, visited, ref_counts, is_large));
        }

        match child_exprs.len() {
            0 => node.op.clone(),
            1 => format!("{}({})", node.op, child_exprs[0]),
            2 => format!("({} {} {})", child_exprs[0], node.op, child_exprs[1]),
            _ => unreachable!("Unknown op arity for logic node: {}", node.op),
        }
    };

    // 3. APX / concat 不提取成中间变量
    if is_concat_op || is_apx_op {
        return expression;
    }

    // 4. 普通逻辑节点决定是否抽成中间变量
    let count = *ref_counts.get(node_id).unwrap_or(&0);
    let is_shared = count > 1;
    let is_complex_logic = is_large && !node.children.is_empty();

    if is_shared || is_complex_logic {
        visited.insert(node_id.to_string(), expression);
        format!("new_n_{}", node_id)
    } else {
        expression
    }
}



// ===================================================
// Helper functions (in json2eqn): Read Prefix Mapping
// ===================================================

/// Reads the prefix mapping from a file
fn read_prefix_mapping(file_path: &str) -> FxHashMap<String, String> {
    //println!("file path: {}", file_path);
    let file = File::open(file_path).expect("Unable to open file");
    let reader = BufReader::new(file);
    let mut mapping = FxHashMap::default();

    for line in reader.lines() {
        let line = line.expect("Unable to read line");
        if line.starts_with("OUTORDER = ") {
            let parts: Vec<&str> = line
                .trim_start_matches("OUTORDER = ")
                .trim_end_matches(';')
                .split_whitespace()
                .collect();
            for (index, part) in parts.iter().enumerate() {
                mapping.insert(format!("p[{}]", index), part.to_string());
            }
            break;
        }
    }

    mapping
}


// ===================================================
// Helper function (in json2eqn): Equation Content Generation
// ===================================================

/// Generates the content for the equation file
fn generate_eqn_content(
    variables: &[String],
    parts: Vec<String>,
    f_prefix: &str,
    visited: FxHashMap<String, String>,
    prefix_mapping: &FxHashMap<String, String>,
) -> String {
    let mut content = format!("INORDER = {};\n", variables.join(" "));

    for (index, part) in parts.iter().enumerate() {
        let f_number = format!("{}[{}]", f_prefix, index);
        let mapped_prefix = prefix_mapping.get(&f_number).unwrap_or(&f_number);
        content.push_str(&format!("{} = {};\n", mapped_prefix, part));
    }

    let outorder: Vec<String> = (0..parts.len())
        .map(|i| format!("{}[{}]", f_prefix, i))
        .map(|f_number| prefix_mapping.get(&f_number).unwrap_or(&f_number).to_string())
        .collect();

    content.push_str(&format!("OUTORDER = {};\n", outorder.join(" ")));

    for (node_id, expr) in visited {
        content.push_str(&format!("new_n_{} = {};\n", node_id, expr));
    }

    content
}

