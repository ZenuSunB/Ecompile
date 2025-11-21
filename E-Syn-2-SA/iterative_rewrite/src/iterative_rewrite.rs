// src/iterative_rewrite.rs
use anyhow::{Context, Result};
use egg::*;
use log::{info, warn};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant}; 

// 引入 colored crate 用于终端着色
use colored::*;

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

// 从 egraph_serialize 导入
use egraph_serialize::*;

// -----------------------------------------------------------------
// -                          简单结构体                           -
// -----------------------------------------------------------------

/// 饱和结果    
struct SaturatedResult {
    egraph: egg::EGraph<Prop, ()>,
    roots: Vec<Id>,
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
    // 修复: 使用 format!("{:?}", ...) 来转换 Duration
    println!("初始文件加载耗时: {}", format!("{:?}", io_start.elapsed()).yellow());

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
        let saturated = if config.use_subgraph {    
            saturate_with_subgraph(&current_egraph, &current_roots, &rules, &config)?    
        } else {    
            saturate_full_circuit(&current_egraph, &current_roots, &rules, &config)?    
        };    
            
        println!("饱和完成:\n  饱和前: {} 个节点, {} 个等价类\n  饱和后: {} 个节点, {} 个等价类",      
            current_egraph.total_size().to_string().purple(),      
            current_egraph.number_of_classes().to_string().purple(),    
            saturated.egraph.total_size().to_string().purple(),      
            saturated.egraph.number_of_classes().to_string().purple()    
        );    
            
        // 4.2 提取阶段  
        println!("{}", "开始提取阶段...".cyan());    
        let (extracted_egraph, extracted_roots, current_cost) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &config,    
        )?;    
            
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

        // 修复: 使用 format!("{:?}", ...)
        println!("本轮迭代总耗时: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // 5. 保存最终结果    
    println!("{}", "\n========== 保存最终结果 ==========".blue().bold());    
    println!("最佳成本: {}", format!("{:.2}", best_cost).green().bold());
    // 修复: 使用 format!("{:?}", ...)
    println!("总运行耗时: {}", format!("{:?}", total_start_time.elapsed()).green().bold());
        
        
    println!("{}", "迭代式重写-提取流程完成".green());    
    Ok(())    
}

// -----------------------------------------------------------------
// -                          饱和阶段函数                          -
// -----------------------------------------------------------------

fn saturate_full_circuit(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<SaturatedResult> {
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
    // 修复: 使用 format!("{:?}", ...)
    println!("  >> [统计] 重写耗时: {}", format!("{:?}", rewrite_time).yellow());

    let stop_reason = format!("{:?}", runner_result.stop_reason);
    println!("  >> 重写停止原因: {}", stop_reason.dimmed());

    Ok(SaturatedResult {
        egraph: runner_result.egraph,
        roots: runner_result.roots,
    })
}

fn saturate_with_subgraph(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<SaturatedResult> {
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
) -> Result<(egg::EGraph<Prop, ()>, Vec<Id>, f64)> {    
    info!("开始提取阶段，使用算法: {}", config.extract_mode);       
    
    let serialize_start = Instant::now();

    let root_eclasses: Vec<ClassId> = roots  
        .iter()  
        .map(|id| ClassId::from(format!("{}", id)))  
        .collect();  
    let mut serialized_egraph = egg_to_serialized_egraph(egraph);  
    serialized_egraph.root_eclasses = root_eclasses.clone();  

    for node in serialized_egraph.nodes.values_mut() {  
        node.cost = match node.op.as_str() {  
            "+" => Cost::new(3.0).unwrap(),  
            "!" => Cost::new(2.0).unwrap(),  
            "*" => Cost::new(4.0).unwrap(),  
            _ => node.cost,  
        };  
    }  

    let cost_string_with_roots = serde_json::to_string(&serialized_egraph)?;
    
    let serialize_time = serialize_start.elapsed();
    // 修复: 使用 format!("{:?}", ...)
    println!("  >> [统计] 序列化转化耗时: {}", format!("{:?}", serialize_time).yellow());
      
    let extractor: Arc<dyn Extractor + Send + Sync> =       
        Arc::new(FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(       
            FasterBottomUpExtractorRandomIncremental,       
            config.work_dir.clone(),       
        ));       
    let cost_function: Arc<str> = Arc::from(config.rewrite_mode.as_str());       
          
    let extract_start = Instant::now();
    let example_eqn_path = config.work_dir.join("circuit0_opt.eqn");  
    let gym_extraction_result = extract_result_par(       
        &extractor,       
        &serialized_egraph,       
        &root_eclasses,       
        &cost_function,       
        config.temperature_ratio,       
        config.parallel_ann_num as u32,       
        config.ann_iterations,       
        &cost_string_with_roots,
        example_eqn_path.to_str().unwrap(),    
    );       
    let extract_time = extract_start.elapsed();
    // 修复: 使用 format!("{:?}", ...)
    println!("  >> [统计] 提取求解耗时: {}", format!("{:?}", extract_time).yellow());

    let cost = gym_extraction_result.abc_cost.unwrap_or_else(|| {       
        warn!("{}", "提取结果缺少 ABC 成本，使用节点数量作为替代".yellow());    
        gym_extraction_result.choices.len() as f64       
    });       
          
    info!("提取完成，成本: {:.2}", cost);       
          
    let rebuild_start = Instant::now();      
    let (extracted_egraph, extracted_roots) = rebuild_egraph_from_extraction(       
        &gym_extraction_result,       
        &serialized_egraph,    
        &root_eclasses,       
    )?;       
    let rebuild_time = rebuild_start.elapsed();
    // 修复: 使用 format!("{:?}", ...)
    println!("  >> [统计] 图重建耗时: {}", format!("{:?}", rebuild_time).yellow());
          
    info!("重建 e-graph 完成，节点数: {}, 等价类数: {}",        
          extracted_egraph.total_size(),        
          extracted_egraph.number_of_classes());       
          
    Ok((extracted_egraph, extracted_roots, cost))       
}

// 下面的函数保持不变，为了完整性包含在内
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