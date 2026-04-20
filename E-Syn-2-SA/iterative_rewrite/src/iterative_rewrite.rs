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

// Import from e-rewriter
use e_rewriter::utils::language::make_rules;
use e_rewriter::utils::language::Prop;

use e_rewriter::utils::runner_modified::Runner as ModifiedRunner;
use e_rewriter::utils::runner_modified::Report as Report;
use e_rewriter::utils::runner_modified::BackoffScheduler as BackoffScheduler;

// Import from extraction-gym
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

// Import from egraph_serialize
use egraph_serialize::*;

// Use crate:: prefix to point to the project root directory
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
// -                          Main Iterative Rewrite Function                         -
// -----------------------------------------------------------------
pub fn run_iterative_rewrite(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // Initialize statistics structure

    // ---------------------------- 0. Create and clean working directory ----------------------------
    work_base_init(&config)?;
    // ---------------------------- 1. Read initial circuit .eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path)
        .context("Failed to copy initial EQN file")?;
    let (mut current_egraph, current_root_ids) = read_eqn_to_egraph(&circuit0_opt_path)    
        .context("Failed to read EQN file")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // Record IO time
    println!("Initial file loading time: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. Load rewrite rules ----------------------------
    let rules = make_rules();    
    println!("Loaded {} rewrite rules", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. Initialize best cost ----------------------------
    let mut best_cost = f64::MAX;    
    let mut critic_cost_depth_in_best_cost = 0.0;
    let mut profile_records = Vec::<RewriteProfileRecord>::new();
    let mut is_last_update = true;

    // ---------------------------- 3.1 Rewrite context initialization ----------------------------
    let mut extracted_egraph= egg::EGraph::default();
    let mut extracted_roots = Vec::<Id>::new();
    let mut current_cost = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut rewrite_dur = Duration::ZERO;
    let mut rewrite_report = Report::default();

    // ---------------------------- 4. Iteration Loop ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        profile_records.push(RewriteProfileRecord::default()); // Initialize a record for each iteration round

        let iter_start_time = Instant::now();
        let header = format!("\n========== Outer iteration {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        if is_last_update == true {
            // ---------------------------- 4.0 Determine whether to perform subgraph rewriting ----------------------------
            if config.use_subgraph {  
                // ------------------------- Split subgraph -------------------------  
                if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                    let split_start = Instant::now();  
                    println!("{}", "Splitting Critical path subgraph...".cyan());   
                    let abc_command;
                    if config.subgraph_is_use_departure {
                        abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                    } else {
                        abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                    }
                    match call_abc_external_with_mode_with_command(&abc_command, Some("critic_po")) { 
                        Ok((_, critic_po_mesg)) => {  
                            for line in critic_po_mesg.lines() {
                                println!("  >> [Critical path] {}", line);
                            }
                        }  
                        Err(e) => {  
                            return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                        }  
                    }  
                    let split_elapsed = split_start.elapsed();  
                    println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    
                    // ------------------------- Convert subgraph -------------------------  
                    let convert_start = Instant::now();  
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [Statistics] Convert subgraph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- Read subgraph -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, _) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
                        .context("Failed to read subgraph EQN file")?;  
                    current_egraph = subgraph_egraph;  
                    current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    
                    // Accumulate total IO time  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read subgraph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "Perform final global optimization...".cyan());   
                    config.use_subgraph = false; // Turn off subgraph mode and perform full graph optimization
                    // ------------------------- Convert full graph -------------------------  
                    let convert_start = Instant::now();  
                    let abc_command = format!("read -m {}/best.v; write_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [Statistics] Convert full graph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- Read full graph -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, _) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
                        .context("Failed to read full graph EQN file")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read full graph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
            }

            // ---------------------------- 4.1 Saturation phase ----------------------------
            println!("{}", "Starting Saturation phase...".cyan());    
            (saturated, rewrite_dur, rewrite_report) =  saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
            stats.rewrite_time += rewrite_dur; // Accumulate rewrite time
            println!("  >> [Info] Saturation completed:\n     Before saturation: {} nodes, {} equivalence classes\n     After saturation: {} nodes, {} equivalence classes，Diversity:{:.2}%",      
                current_egraph.total_number_of_nodes().to_string().purple(),      
                current_egraph.number_of_classes().to_string().purple(),    
                saturated.egraph.total_number_of_nodes().to_string().purple(),      
                saturated.egraph.number_of_classes().to_string().purple(),
                saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
            );    
        }


        // ---------------------------- 4.2 Extraction phase ----------------------------
        println!("{}", "Starting Extraction phase...".cyan());    
        (extracted_egraph, extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &mut config,    
        )?;    
        // debug, Print depth info of current_egraph
        // let extracted_cost_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots, &config);
        // println!("  >> [Info] Expression cost depth after extraction: {}", extracted_cost_depth.to_string().purple());

        // ---------------------------- 4.3 Extraction merge phase ----------------------------  
        if config.use_subgraph {  
            if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                let io_start = Instant::now();  
                println!("{}", "Merging Critical path subgraph...".cyan());   
                // ------------------------- Call ABC to merge rewritten .v netlist and non-Critical path subgraph into a full netlist, overwriting rewrite_result.v
                let abc_command;
                if config.merge_opt_efforts == 2 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer -S 20; unbuffer -i; buffer -S 20 -b; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 1 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 0 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else {
                    return Err(anyhow::anyhow!("Unsupported subgraph merge optimization effort parameter: {}", config.merge_opt_efforts));
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => {  
                        current_cost = abc_metric as f64;  
                    }  
                    Err(e) => {  
                        return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                    }  
                }  
                stats.io_time += io_start.elapsed(); // Record IO time  
                println!("  >> [Statistics] Merge netlist IO time: {}", format!("{:?}", io_start.elapsed()).yellow());  
            }
        } 

        // -----------------------------Collect depth info and update cost model
        let (mut aig_dept, mut expr_cost_depth, mut critic_path_cost_depth, mut critic_path_info) = (0, 0.0, 100.0, String::new());
        // {
        //     let cost_agent_start = Instant::now();  
        //     println!("{}", "Calculate depth info...".cyan());   
        //     let anchor_dir = config.work_dir.join("anchor/");
        //     let csv_path = anchor_dir.join("path_samples.csv");
        //     let pure_sop_eqn_path = config.work_dir.join("anchor/pure_sop_network.eqn");  
        //     let abc_command: String = format!("read -m {}/rewrite_result.v; topo; sample_critical_paths_with_anchors -N 30 -A 10 {}; strash; ps;", config.work_dir.display(), anchor_dir.display());  
        //     let (pure_sop_egraph, pure_sop_root_ids, anchor_mapping);
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_aig_depth")) { 
        //         Ok((_, depth_mesg)) => {  
        //             aig_dept = depth_mesg.trim().parse::<i32>().unwrap_or(0);
        //             (pure_sop_egraph, pure_sop_root_ids, anchor_mapping) = read_eqn_to_egraph_with_anchor_mapping(&pure_sop_eqn_path).context("Failed to read pure_sop_eqn.eqn file")?;
        //             let pure_sop_roots: Vec<Id> = pure_sop_root_ids.iter().map(|&id| Id::from(id)).collect();
        //             expr_cost_depth = calculate_egraph_depth(&pure_sop_egraph, &pure_sop_roots, &config);

        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC failed to get AIG depth: {}", e));  
        //         }  
        //     }  

        //     let abc_command = format!("read -m {}/rewrite_result.v; topo; stime -p;", config.work_dir.display());        
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_critic_sp_ep")) {       
        //         Ok((_, sp_ep_str)) => {        
        //             // Parse Critical path source and sink, e.g.: "pi001,po005"      
        //             let parts: Vec<&str> = sp_ep_str.trim().split(',').collect();      
        //             let start_name = parts[0].trim();      
        //             let end_name = parts[1].trim();      
        //             critic_path_info = format!("  >> [Info] Critical path: {} -> {}", start_name, end_name);
        //             // Use mapping to find PO nodes    
        //             let end_root = find_po_by_mapping(&anchor_mapping, end_name);    
        //             let start_leaf = find_leaf_by_name(&pure_sop_egraph, start_name);    
        //             match (start_leaf, end_root) {      
        //                 (Some(start_id), Some(end_id)) => {      
        //                     critic_path_cost_depth = calculate_path_depth(&pure_sop_egraph, start_id, end_id, &config);
        //                 }      
        //                 (None, Some(_)) => {      
        //                     println!("  >> [Warning] Critical path source not found: {}", start_name);      
        //                 }      
        //                 (Some(_), None) => {      
        //                     println!("  >> [Warning] Critical path sink not found: {}", end_name);      
        //                 }      
        //                 (None, None) => {      
        //                     println!("  >> [Warning] Critical path source and sink not found: {} -> {}", start_name, end_name);      
        //                 }      
        //             }    
        //         }      
        //         Err(e) => {        
        //             return Err(anyhow::anyhow!("ABC failed to get Critical path: {}", e));        
        //         }        
        //     }

        //     // Concentrated printing of depth information
        //     println!("  >> [Info] AIG depth: {}", aig_dept.to_string().purple());
        //     println!("  >> [Info] Expression cost depth: {}", expr_cost_depth.to_string().purple());
        //     println!("  >> [Info] Critical path cost depth: {}", critic_path_cost_depth.to_string().purple());
        //     println!("{}", critic_path_info);

        //     // config.cost_agent.clear();
        //     // config.cost_agent.update_data_from_csv(csv_path.to_str().unwrap(), &pure_sop_egraph, &anchor_mapping)?;
        //     // config.cost_agent.update_cost_model_v2();
        //     // config.cost_agent.print_history_data();
        //     stats.cost_model_time += cost_agent_start.elapsed(); 
        //     println!("  >> [Statistics] Update cost model time: {}", format!("{:?}", cost_agent_start.elapsed()).yellow());
        // }

        // // -----------------------------debug cec check
        // {
        //     println!("{}", "Perform cec equivalence check...".cyan());   
        //     let abc_command = format!("read -m {}/rewrite_result.v; write_eqn {}/temp4cec.eqn; cec {}/temp4cec.eqn {}/ori.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
        //         Ok((_, cec_result)) => {  
        //             if cec_result == "Yes" {
        //                 println!("{}", "  >> [Info] ABC equivalence check passed".green());
        //             } else {
        //                 println!("{}", "  >> [Info] ABC equivalence check failed".red());
        //             }
        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC equivalence check failed: {}", e));  
        //         }  
        //     }  
        // }


        // ---------------------------- 4.4 Update time recorder ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // Update profile records
        profile_records[outer_iter].update_from_report(&rewrite_report); // Update current round
        profile_records[outer_iter].eqn_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots, &config);
        profile_records[outer_iter].extracted_cost = current_cost;
        profile_records[outer_iter].ori_egraph_nodes = current_egraph.total_number_of_nodes();
        profile_records[outer_iter].ori_egraph_classes = current_egraph.number_of_classes();
        profile_records[outer_iter].ext_egraph_nodes = extracted_egraph.total_number_of_nodes();
        profile_records[outer_iter].ext_egraph_classes = extracted_egraph.number_of_classes();
        profile_records[outer_iter].extraction_time_ms = extract_timing.extract.as_millis();
        profile_records[outer_iter].synthesis_time_ms = extract_timing.synthesis.as_millis();
        profile_records[outer_iter].rebuild_time_ms = extract_timing.rebuild.as_millis();
        println!("Extraction completed, cost: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.5 Check for improvement ----------------------------    
        if current_cost < best_cost { 
            is_last_update = true;
            let improv_msg;
            if best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ First extraction, cost: {:.2}, Delay-depth ratio: {:.2}",      
                    current_cost,
                    current_cost / critic_path_cost_depth as f64
                );
            } else {        
                improv_msg = format!(
                    "✓ Improvement: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                    (best_cost - current_cost) / best_cost * 100.0,    
                    best_cost,    
                    critic_cost_depth_in_best_cost as f64 / best_cost,
                    current_cost,
                    critic_path_cost_depth as f64 / current_cost
                );
            }
            println!("{}", improv_msg.green().bold());    

            // Save the current best result to the working directory
            let rewrite_v_path = config.work_dir.join("rewrite_result.v");
            let rewrite_eqn_path = config.work_dir.join("rewrite_result.eqn");
            let best_v_path = config.work_dir.join("best.v");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("Failed to copy rewrite_result.v to best.v")?;
            }
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("Failed to copy rewrite_result.eqn to best.eqn")?;
            }
            // Update best result
            best_cost = current_cost;  
            critic_cost_depth_in_best_cost = critic_path_cost_depth;
            // current_egraph and current_roots are reused only for full graph rewriting, and split subgraphs will be re-read in the next round for subgraph rewriting
            current_egraph = extracted_egraph;  
            current_roots = extracted_roots;  
            
            println!("Using extracted e-graph: {} nodes, {} equivalence classes",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            is_last_update = false;
            let degen_msg = format!(
                "✗ Degradation: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                (current_cost - best_cost) / best_cost * 100.0,    
                best_cost,    
                critic_cost_depth_in_best_cost as f64 / best_cost,
                current_cost,
                critic_path_cost_depth as f64 / current_cost
            );
            println!("{}", degen_msg.red());    
        }    

        println!("Total time of this iteration: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. Save final results ----------------------------    
    println!("{}", "\n========== Save final results ==========".blue().bold());    
    println!("Best cost: {}", format!("{:.2}", best_cost).green().bold());
    let total_duration = total_start_time.elapsed();

    // ---------------------------- 6. Print summary of time Statistics ----------------------------    
    println!("{}", "\n========== Performance Statistics Summary ==========".yellow().bold());    
    println!("{:<20} | {:<20}", "Stage", "Duration");    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & Initialization", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "Cost Model", format!("{:?}", stats.cost_model_time).cyan()); 
    println!("{:<20} | {}", "Rewrite", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "Serialize", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "Extract", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "Synthesis", format!("{:?}", stats.synthesis_time).cyan()); 
    println!("{:<20} | {}", "Rebuild", format!("{:?}", stats.rebuild_time).cyan());    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "Total runtime", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 Save stats to csv file, named with timestamp ----------------------------    
    // save_profile_records(&profile_records, &config.work_dir).context("Failed to save Profile records")?;

    println!("{}", "\nIterative rewrite-extraction process completed".green());    
    // Print Total ban count for all Rules
    let mut total_ban_counts: HashMap<Symbol, usize> = HashMap::new();  
    for record in &profile_records {  
        for (rule, &count) in &record.rule_ban_counts {  
            *total_ban_counts.entry(*rule).or_insert(0) += count;  
        }  
    }
    println!("\nTotal ban counts of all rules:");
    for (rule, &count) in &total_ban_counts {
        println!("Rule {:?}: {}", rule, count);
    }
    // Print Total ban count
    let grand_total_bans: usize = total_ban_counts.values().sum();
    println!("Total ban count: {}", grand_total_bans);   
    Ok(())    
}

pub fn run_iterative_rewrite_new(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // Initialize statistics structure

    // ---------------------------- 0. Create and clean working directory  ----------------------------
    work_base_init(&config)?;
    // ---------------------------- 1. Read initial circuit.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("Failed to copy initial EQN file")?;
    let (mut current_egraph, current_root_ids) = read_eqn_to_egraph(&circuit0_opt_path).context("Failed to read EQN file")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // Record IO time
    println!("Initial file loading time: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. Load rewrite rules ----------------------------
    let rules = make_rules();    
    println!("Loaded {} rewrite rules", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. Initialize best cost ----------------------------
    let mut best_cost = f64::MAX;    
    let mut critic_cost_depth_in_best_cost = 0.0;
    let mut profile_records = Vec::<RewriteProfileRecord>::new();
    let mut last_update = 0;
    let subgraph_mode_shift_iter = (config.outer_iterations as f64 * config.subgraph_mode_shift_ratio) as usize;

    // ---------------------------- 3.1 Rewrite context initialization ----------------------------
    let mut extracted_egraph= egg::EGraph::default();
    let mut extracted_roots = Vec::<Id>::new();
    let mut current_cost = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut rewrite_dur = Duration::ZERO;
    let mut rewrite_report = Report::default();
    
    // ---------------------------- 4. Iteration Loop ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        if last_update >= 1000 {
            println!("{}", "\n========== No improvement for multiple rounds, early termination of iteration ==========".red().bold());
            break;
        }

        profile_records.push(RewriteProfileRecord::default()); // Initialize a record for each iteration round

        let iter_start_time = Instant::now();
        let header = format!("\n========== Outer iteration {}/{} ==========", outer_iter + 1, config.outer_iterations);
        println!("{}", header.blue().bold());    

        // debug for test
        if outer_iter >= subgraph_mode_shift_iter {
            config.subgraph_mode = 1; // Use local subgraph splitting in the second half
            config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
            // config.node_limit_ratio = 10;
            // config.saturate_times = 40;
        }

        if last_update == 0 || outer_iter >= subgraph_mode_shift_iter {
            // ---------------------------- 4.0 Determine whether to perform subgraph rewriting ----------------------------
            if config.use_subgraph {  
                // ------------------------- Split subgraph -------------------------  
                if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "Perform global subgraph splitting...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
                        match call_abc_external_with_mode_with_command(&abc_command, Some("critic_po")) { 
                            Ok((_, critic_po_mesg)) => {  
                                for line in critic_po_mesg.lines() {
                                    println!("  >> [Critical path] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "Perform local subgraph splitting...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [Timing bottleneck] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("Unsupported subgraph split mode: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- Convert subgraph -------------------------  
                    let convert_start = Instant::now();  
                    // let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; write_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; \
                                                        write_choice_eqn {}/subgraphs/subgraph_0.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [Statistics] Convert subgraph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  


                    // -----------------------------debug cec check
                    // {
                    //     println!("{}", "Perform cec equivalence check...".cyan());   
                    //     let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; write_eqn {}/subgraphs/subgraph_0_tempcec.eqn; cec {}/subgraphs/subgraph_0.eqn {}/subgraphs/subgraph_0_tempcec.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                    //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
                    //         Ok((_, cec_result)) => {  
                    //             if cec_result == "Yes" {
                    //                 println!("{}", "  >> [Info] ABC equivalence check passed".green());
                    //             } else {
                    //                 println!("{}", "  >> [Info] ABC equivalence check failed".red());
                    //                 assert!(false);
                    //             }
                    //         }  
                    //         Err(e) => {  
                    //             return Err(anyhow::anyhow!("ABC equivalence check failed: {}", e));  
                    //         }  
                    //     }  
                    // }

                    // ------------------------- Read subgraph -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, _) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
                        .context("Failed to read subgraph EQN file")?;  
                    current_egraph = subgraph_egraph;  
                    current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    
                    // Accumulate total IO time  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read subgraph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "Perform final global optimization...".cyan());   
                    config.use_subgraph = false; // Turn off subgraph mode and perform full graph optimization
                    // ------------------------- Convert full graph -------------------------  
                    let convert_start = Instant::now();  
                    // let abc_command = format!("read -m {}/best.v; write_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    let abc_command = format!("read -m {}/best.v; st; fraig_store; \
                                                       compress2rs; st; fraig_store; \
                                                       if -K 6 -g -C 8; st; fraig_store; \
                                                       fraig_restore; \
                                                       write_choice_eqn {}/circuit0_opt.eqn", config.work_dir.display(), config.work_dir.display());  
                    let _ = call_abc_external_with_mode_with_command(&abc_command, None);  
                    let convert_elapsed = convert_start.elapsed();  
                    println!("  >> [Statistics] Convert full graph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- Read full graph -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, _) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
                        .context("Failed to read full graph EQN file")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read full graph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
            }

            // ---------------------------- 4.1 Saturation phase ----------------------------
            println!("{}", "Starting Saturation phase...".cyan());    
            (saturated, rewrite_dur, rewrite_report) =  saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
            stats.rewrite_time += rewrite_dur; // Accumulate rewrite time
            println!("  >> [Info] Saturation completed:\n     Before saturation: {} nodes, {} equivalence classes\n     After saturation: {} nodes, {} equivalence classes，Diversity:{:.2}%",      
                current_egraph.total_number_of_nodes().to_string().purple(),      
                current_egraph.number_of_classes().to_string().purple(),    
                saturated.egraph.total_number_of_nodes().to_string().purple(),      
                saturated.egraph.number_of_classes().to_string().purple(),
                saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
            );    
        }


        // ---------------------------- 4.2 Extraction phase ----------------------------
        println!("{}", "Starting Extraction phase...".cyan());    
        (extracted_egraph, extracted_roots, current_cost, extract_timing) = extract_best_circuit(    
            &saturated.egraph,    
            &saturated.roots,    
            &mut config,    
        )?;    
        // debug, Print depth info of current_egraph
        // let extracted_cost_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots, &config);
        // println!("  >> [Info] Expression cost depth after extraction: {}", extracted_cost_depth.to_string().purple());

        // ---------------------------- 4.3 Extraction merge phase ----------------------------  
        if config.use_subgraph {  
            if outer_iter < config.outer_iterations-1 || config.last_global_opt != true {
                let io_start = Instant::now();  
                println!("{}", "Merging Critical path subgraph...".cyan());   
                // ------------------------- Call ABC to merge rewritten .v netlist and non-Critical path subgraph into a full netlist, overwriting rewrite_result.v
                let mut abc_command;
                if config.merge_opt_efforts == 2 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 1 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else if config.merge_opt_efforts == 0 {
                    abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                } else {
                    return Err(anyhow::anyhow!("Unsupported subgraph merge optimization effort parameter: {}", config.merge_opt_efforts));
                }

                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => {  
                        current_cost = abc_metric as f64;  
                    }  
                    Err(e) => {  
                        return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                    }  
                }  
                stats.io_time += io_start.elapsed(); // Record IO time  
                println!("  >> [Statistics] Merge netlist IO time: {}", format!("{:?}", io_start.elapsed()).yellow());  
            }
        } 

        // -----------------------------Collect depth info and update cost model
        let (mut aig_dept, mut expr_cost_depth, mut critic_path_cost_depth, mut critic_path_info) = (0, 0.0, 100.0, String::new());
        // {
        //     let cost_agent_start = Instant::now();  
        //     println!("{}", "Calculate depth info...".cyan());   
        //     let anchor_dir = config.work_dir.join("anchor/");
        //     let csv_path = anchor_dir.join("path_samples.csv");
        //     let pure_sop_eqn_path = config.work_dir.join("anchor/pure_sop_network.eqn");  
        //     let abc_command: String = format!("read -m {}/rewrite_result.v; topo; sample_critical_paths_with_anchors -N 30 -A 10 {}; strash; ps;", config.work_dir.display(), anchor_dir.display());  
        //     let (pure_sop_egraph, pure_sop_root_ids, anchor_mapping);
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_aig_depth")) { 
        //         Ok((_, depth_mesg)) => {  
        //             aig_dept = depth_mesg.trim().parse::<i32>().unwrap_or(0);
        //             (pure_sop_egraph, pure_sop_root_ids, anchor_mapping) = read_eqn_to_egraph_with_anchor_mapping(&pure_sop_eqn_path).context("Failed to read pure_sop_eqn.eqn file")?;
        //             let pure_sop_roots: Vec<Id> = pure_sop_root_ids.iter().map(|&id| Id::from(id)).collect();
        //             expr_cost_depth = calculate_egraph_depth(&pure_sop_egraph, &pure_sop_roots, &config);

        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC failed to get AIG depth: {}", e));  
        //         }  
        //     }  

        //     let abc_command = format!("read -m {}/rewrite_result.v; topo; stime -p;", config.work_dir.display());        
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_critic_sp_ep")) {       
        //         Ok((_, sp_ep_str)) => {        
        //             // Parse Critical path source and sink, e.g.: "pi001,po005"      
        //             let parts: Vec<&str> = sp_ep_str.trim().split(',').collect();      
        //             let start_name = parts[0].trim();      
        //             let end_name = parts[1].trim();      
        //             critic_path_info = format!("  >> [Info] Critical path: {} -> {}", start_name, end_name);
        //             // Use mapping to find PO nodes    
        //             let end_root = find_po_by_mapping(&anchor_mapping, end_name);    
        //             let start_leaf = find_leaf_by_name(&pure_sop_egraph, start_name);    
        //             match (start_leaf, end_root) {      
        //                 (Some(start_id), Some(end_id)) => {      
        //                     critic_path_cost_depth = calculate_path_depth(&pure_sop_egraph, start_id, end_id, &config);
        //                 }      
        //                 (None, Some(_)) => {      
        //                     println!("  >> [Warning] Critical path source not found: {}", start_name);      
        //                 }      
        //                 (Some(_), None) => {      
        //                     println!("  >> [Warning] Critical path sink not found: {}", end_name);      
        //                 }      
        //                 (None, None) => {      
        //                     println!("  >> [Warning] Critical path source and sink not found: {} -> {}", start_name, end_name);      
        //                 }      
        //             }    
        //         }      
        //         Err(e) => {        
        //             return Err(anyhow::anyhow!("ABC failed to get Critical path: {}", e));        
        //         }        
        //     }

        //     // Concentrated printing of depth information
        //     println!("  >> [Info] AIG depth: {}", aig_dept.to_string().purple());
        //     println!("  >> [Info] Expression cost depth: {}", expr_cost_depth.to_string().purple());
        //     println!("  >> [Info] Critical path cost depth: {}", critic_path_cost_depth.to_string().purple());
        //     println!("{}", critic_path_info);

        //     // config.cost_agent.clear();
        //     // config.cost_agent.update_data_from_csv(csv_path.to_str().unwrap(), &pure_sop_egraph, &anchor_mapping)?;
        //     // config.cost_agent.update_cost_model_v2();
        //     // config.cost_agent.print_history_data();
        //     stats.cost_model_time += cost_agent_start.elapsed(); 
        //     println!("  >> [Statistics] Update cost model time: {}", format!("{:?}", cost_agent_start.elapsed()).yellow());
        // }

        // // -----------------------------debug cec check
        // {
        //     println!("{}", "Perform cec equivalence check...".cyan());   
        //     let abc_command = format!("read -m {}/rewrite_result.v; write_eqn {}/temp4cec.eqn; cec {}/temp4cec.eqn {}/ori.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
        //         Ok((_, cec_result)) => {  
        //             if cec_result == "Yes" {
        //                 println!("{}", "  >> [Info] ABC equivalence check passed".green());
        //             } else {
        //                 println!("{}", "  >> [Info] ABC equivalence check failed".red());
        //                 assert!(false);
        //             }
        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC equivalence check failed: {}", e));  
        //         }  
        //     }  
        // }


        // ---------------------------- 4.4 Update time recorder ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // Update profile records
        profile_records[outer_iter].update_from_report(&rewrite_report); // Update current round
        profile_records[outer_iter].eqn_depth = calculate_egraph_depth(&extracted_egraph, &extracted_roots, &config);
        profile_records[outer_iter].extracted_cost = current_cost;
        profile_records[outer_iter].ori_egraph_nodes = current_egraph.total_number_of_nodes();
        profile_records[outer_iter].ori_egraph_classes = current_egraph.number_of_classes();
        profile_records[outer_iter].ext_egraph_nodes = extracted_egraph.total_number_of_nodes();
        profile_records[outer_iter].ext_egraph_classes = extracted_egraph.number_of_classes();
        profile_records[outer_iter].extraction_time_ms = extract_timing.extract.as_millis();
        profile_records[outer_iter].synthesis_time_ms = extract_timing.synthesis.as_millis();
        profile_records[outer_iter].rebuild_time_ms = extract_timing.rebuild.as_millis();
        println!("Extraction completed, cost: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.5 Check for improvement ----------------------------    
        if current_cost < best_cost || (outer_iter >= subgraph_mode_shift_iter && ((current_cost - best_cost) / best_cost < 0.01)) { 
            last_update = 0;
            let improv_msg;
            if best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ First extraction, cost: {:.2}, Delay-depth ratio: {:.2}",      
                    current_cost,
                    current_cost / critic_path_cost_depth as f64
                );
            } else {        
                improv_msg = format!(
                    "✓ Improvement: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                    (best_cost - current_cost) / best_cost * 100.0,    
                    best_cost,    
                    critic_cost_depth_in_best_cost as f64 / best_cost,
                    current_cost,
                    critic_path_cost_depth as f64 / current_cost
                );
            }
            println!("{}", improv_msg.green().bold());    

            // Save the current best result to the working directory
            let rewrite_v_path = config.work_dir.join("rewrite_result.v");
            let rewrite_eqn_path = config.work_dir.join("rewrite_result.eqn");
            let best_v_path = config.work_dir.join("best.v");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("Failed to copy rewrite_result.v to best.v")?;
            }
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("Failed to copy rewrite_result.eqn to best.eqn")?;
            }
            // Update best result
            best_cost = current_cost;  
            critic_cost_depth_in_best_cost = critic_path_cost_depth;
            // current_egraph and current_roots are reused only for full graph rewriting, and split subgraphs will be re-read in the next round for subgraph rewriting
            current_egraph = extracted_egraph;  
            current_roots = extracted_roots;  
            
            println!("Using extracted e-graph: {} nodes, {} equivalence classes",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
            let degen_msg = format!(
                "✗ Degradation: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                (current_cost - best_cost) / best_cost * 100.0,    
                best_cost,    
                critic_cost_depth_in_best_cost as f64 / best_cost,
                current_cost,
                critic_path_cost_depth as f64 / current_cost
            );
            println!("{}", degen_msg.red());    
        }    

        println!("Total time of this iteration: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. Save final results ----------------------------    
    println!("{}", "\n========== Save final results ==========".blue().bold());    
    println!("Best cost: {}", format!("{:.2}", best_cost).green().bold());
    let total_duration = total_start_time.elapsed();

    // ---------------------------- 6. Print summary of time Statistics ----------------------------    
    println!("{}", "\n========== Performance Statistics Summary ==========".yellow().bold());    
    println!("{:<20} | {:<20}", "Stage", "Duration");    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & Initialization", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "Cost Model", format!("{:?}", stats.cost_model_time).cyan()); 
    println!("{:<20} | {}", "Rewrite", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "Serialize", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "Extract", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "Synthesis", format!("{:?}", stats.synthesis_time).cyan()); 
    println!("{:<20} | {}", "Rebuild", format!("{:?}", stats.rebuild_time).cyan());    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "Total runtime", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 Save stats to csv file, named with timestamp ----------------------------    
    // save_profile_records(&profile_records, &config.work_dir).context("Failed to save Profile records")?;

    println!("{}", "\nIterative rewrite-extraction process completed".green());    
    // Print Total ban count for all Rules
    let mut total_ban_counts: HashMap<Symbol, usize> = HashMap::new();  
    for record in &profile_records {  
        for (rule, &count) in &record.rule_ban_counts {  
            *total_ban_counts.entry(*rule).or_insert(0) += count;  
        }  
    }
    println!("\nTotal ban counts of all rules:");
    for (rule, &count) in &total_ban_counts {
        println!("Rule {:?}: {}", rule, count);
    }
    // Print Total ban count
    let grand_total_bans: usize = total_ban_counts.values().sum();
    println!("Total ban count: {}", grand_total_bans);   
    Ok(())    
}

pub fn run_iterative_rewrite_modestr(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats = RewriteStats::default(); // Initialize statistics structure

    // ---------------------------- 0. Create and clean working directory and parse modestr  ----------------------------
    work_base_init(&config)?;
    let mode_schedule = parser_mode_str(&config)?; 
    config.outer_iterations = mode_schedule.len();
    println!("Total number of iterations: {}", config.outer_iterations.to_string().yellow());

    // ---------------------------- 1. Read initial circuit.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("Failed to copy initial EQN file")?;
    let (mut current_egraph, current_root_ids) = read_eqn_to_egraph(&circuit0_opt_path).context("Failed to read EQN file")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // Record IO time
    println!("Initial file loading time: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. Load rewrite rules ----------------------------
    let rules = make_rules();    
    println!("Loaded {} rewrite rules", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. Initialize best cost ----------------------------
    let mut best_cost = f64::MAX;    
    let mut critic_cost_depth_in_best_cost = 0.0;
    let mut last_update = 0;

    // ---------------------------- 3.1 Rewrite context initialization ----------------------------
    let mut extracted_egraph:anyhow::Result<egg::EGraph<_, _>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut extracted_roots:anyhow::Result<Vec<Id>> = Err(anyhow::anyhow!("Uninitialized"));
    let mut current_cost = 0.0;
    let mut extract_timing= ExtractionTiming::default();
    let mut saturated = SaturatedResult::default();
    let mut rewrite_dur = Duration::ZERO;
    let mut rewrite_report = Report::default();
    let mut is_update_best = false;
    // ---------------------------- 4. Iteration Loop ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        if last_update >= 30000 && (2 < config.current_mode && config.current_mode <= 4) {
            println!("{}", "\n========== No improvement for multiple rounds, early termination of iteration ==========".red().bold());
            break;
        }
        let iter_start_time = Instant::now();
        let header = format!("\n========== Outer iteration {}/{} ==========", outer_iter + 1, config.outer_iterations);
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
                config.current_mode = 0; // switch back to mode 0
            }
            6 => { 
                config.use_subgraph = true;
                config.subgraph_mode = 0;
                config.extract_mode = "fastest-greedy-delay".to_string(); 
                is_update_best = true;
                config.current_mode = 1; // switch back to mode 1
            }
            7 =>  { 
                config.use_subgraph = true;
                config.subgraph_mode = 1;
                config.extract_mode = "random-sim-ann-based-faster-bottom-up-fast-par".to_string(); 
                is_update_best = true;
                config.current_mode = 2; // switch back to mode 2
            }
            _ => println!("{}", format!("Current mode: unsupported mode number {}", config.current_mode).red()),
        }
        

        if last_update == 0 || mode_change {
            // ---------------------------- 4.0 A Perform Egraph optimization ----------------------------
            if 0 <= config.current_mode && config.current_mode <= 2 {
                // ---------------------------- 4.1 Determine whether to perform subgraph rewriting ----------------------------
                if config.use_subgraph {  
                    // ------------------------- Split subgraph -------------------------  
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "Perform global subgraph splitting...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
                        match call_abc_external_with_mode_with_command(&abc_command, Some("critic_po")) { 
                            Ok((_, critic_po_mesg)) => {  
                                for line in critic_po_mesg.lines() {
                                    println!("  >> [Critical path] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "Perform local subgraph splitting...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [Timing bottleneck] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("Unsupported subgraph split mode: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- Convert subgraph -------------------------  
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
                    println!("  >> [Statistics] Convert subgraph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  

                    // -----------------------------debug cec check
                    // {
                    //     println!("{}", "Perform cec equivalence check...".cyan());   
                    //     let abc_command = format!("read -m {}/subgraphs/subgraph_0.v; st; write_eqn {}/subgraphs/subgraph_0_tempcec.eqn; cec {}/subgraphs/subgraph_0.eqn {}/subgraphs/subgraph_0_tempcec.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
                    //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
                    //         Ok((_, cec_result)) => {  
                    //             if cec_result == "Yes" {
                    //                 println!("{}", "  >> [Info] ABC equivalence check passed".green());
                    //             } else {
                    //                 println!("{}", "  >> [Info] ABC equivalence check failed".red());
                    //                 assert!(false);
                    //             }
                    //         }  
                    //         Err(e) => {  
                    //             return Err(anyhow::anyhow!("ABC equivalence check failed: {}", e));  
                    //         }  
                    //     }  
                    // }

                    // ------------------------- Read subgraph -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, _) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
                        .context("Failed to read subgraph EQN file")?;  
                    current_egraph = subgraph_egraph;  
                    current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    
                    // Accumulate total IO time  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read subgraph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "Perform global optimization...".cyan());   
                    // ------------------------- Convert full graph -------------------------  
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
                    println!("  >> [Statistics] Convert full graph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- Read full graph -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, _) = read_eqn_to_egraph_with_po_mapping(&eqn_path)      
                        .context("Failed to read full graph EQN file")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read full graph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                        
                // ---------------------------- 4.2 Saturation phase ----------------------------
                println!("{}", "Starting Saturation phase...".cyan());    
                if config.is_semantic_eq_check {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit_with_semantic_check(&current_egraph, &current_roots, &rules, &config)?;
                } else {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
                }
                stats.rewrite_time += rewrite_dur; // Accumulate rewrite time
                println!("  >> [Info] Saturation completed:\n     Before saturation: {} nodes, {} equivalence classes\n     After saturation: {} nodes, {} equivalence classes，Diversity:{:.2}%",      
                    current_egraph.total_number_of_nodes().to_string().purple(),      
                    current_egraph.number_of_classes().to_string().purple(),    
                    saturated.egraph.total_number_of_nodes().to_string().purple(),      
                    saturated.egraph.number_of_classes().to_string().purple(),
                    saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
                );    
            }
            else if 2 < config.current_mode && config.current_mode <= 4 {
            // ---------------------------- 4.0 B Perform traditional optimization ----------------------------
                println!("{}", "Start simple rewrite...".cyan());  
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
                        assert!(false, "Unsupported traditional optimization mode: {}", config.current_mode);
                    }
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC baseline rewrite failed: {}", e)); }  
                }
                let rewrite_elapsed = rewrite_start.elapsed();  
                stats.rewrite_time += rewrite_elapsed; // Record IO time
                println!("  >> [Statistics] Traditional optimization algorithm time: {}", format!("{:?}", rewrite_elapsed).yellow());  
            }
        }

        // ---------------------------- 4.3 Extraction phase ----------------------------
        if 0 <= config.current_mode && config.current_mode <= 2  {
            println!("{}", "Starting Extraction phase...".cyan());    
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

        // ---------------------------- 4.4 Extraction merge phase ----------------------------  
        if config.use_subgraph {  
            let io_start = Instant::now();  
            println!("{}", "Merging Critical path subgraph...".cyan());   
            // ------------------------- Call ABC to merge rewritten .v netlist and non-Critical path subgraph into a full netlist, overwriting rewrite_result.v
            let mut abc_command;
            if config.merge_opt_efforts == 2 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 1 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 0 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else {
                return Err(anyhow::anyhow!("Unsupported subgraph merge optimization effort parameter: {}", config.merge_opt_efforts));
            }

            match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                Ok((abc_metric, _)) => {  
                    current_cost = abc_metric as f64;  
                }  
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                }  
            }  
            stats.io_time += io_start.elapsed(); // Record IO time  
            println!("  >> [Statistics] Merge netlist IO time: {}", format!("{:?}", io_start.elapsed()).yellow());  
        }

        // -----------------------------Collect depth info and update cost model
        let (mut aig_dept, mut expr_cost_depth, mut critic_path_cost_depth, mut critic_path_info) = (0, 0.0, 100.0, String::new());
        // {
        //     let cost_agent_start = Instant::now();  
        //     println!("{}", "Calculate depth info...".cyan());   
        //     let anchor_dir = config.work_dir.join("anchor/");
        //     let csv_path = anchor_dir.join("path_samples.csv");
        //     let pure_sop_eqn_path = config.work_dir.join("anchor/pure_sop_network.eqn");  
        //     let abc_command: String = format!("read -m {}/rewrite_result.v; topo; sample_critical_paths_with_anchors -N 30 -A 10 {}; strash; ps;", config.work_dir.display(), anchor_dir.display());  
        //     let (pure_sop_egraph, pure_sop_root_ids, anchor_mapping);
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_aig_depth")) { 
        //         Ok((_, depth_mesg)) => {  
        //             aig_dept = depth_mesg.trim().parse::<i32>().unwrap_or(0);
        //             (pure_sop_egraph, pure_sop_root_ids, anchor_mapping) = read_eqn_to_egraph_with_anchor_mapping(&pure_sop_eqn_path).context("Failed to read pure_sop_eqn.eqn file")?;
        //             let pure_sop_roots: Vec<Id> = pure_sop_root_ids.iter().map(|&id| Id::from(id)).collect();
        //             expr_cost_depth = calculate_egraph_depth(&pure_sop_egraph, &pure_sop_roots, &config);

        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC failed to get AIG depth: {}", e));  
        //         }  
        //     }  

        //     let abc_command = format!("read -m {}/rewrite_result.v; topo; stime -p;", config.work_dir.display());        
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("get_critic_sp_ep")) {       
        //         Ok((_, sp_ep_str)) => {        
        //             // Parse Critical path source and sink, e.g.: "pi001,po005"      
        //             let parts: Vec<&str> = sp_ep_str.trim().split(',').collect();      
        //             let start_name = parts[0].trim();      
        //             let end_name = parts[1].trim();      
        //             critic_path_info = format!("  >> [Info] Critical path: {} -> {}", start_name, end_name);
        //             // Use mapping to find PO nodes    
        //             let end_root = find_po_by_mapping(&anchor_mapping, end_name);    
        //             let start_leaf = find_leaf_by_name(&pure_sop_egraph, start_name);    
        //             match (start_leaf, end_root) {      
        //                 (Some(start_id), Some(end_id)) => {      
        //                     critic_path_cost_depth = calculate_path_depth(&pure_sop_egraph, start_id, end_id, &config);
        //                 }      
        //                 (None, Some(_)) => {      
        //                     println!("  >> [Warning] Critical path source not found: {}", start_name);      
        //                 }      
        //                 (Some(_), None) => {      
        //                     println!("  >> [Warning] Critical path sink not found: {}", end_name);      
        //                 }      
        //                 (None, None) => {      
        //                     println!("  >> [Warning] Critical path source and sink not found: {} -> {}", start_name, end_name);      
        //                 }      
        //             }    
        //         }      
        //         Err(e) => {        
        //             return Err(anyhow::anyhow!("ABC failed to get Critical path: {}", e));        
        //         }        
        //     }

        //     // Concentrated printing of depth information
        //     println!("  >> [Info] AIG depth: {}", aig_dept.to_string().purple());
        //     println!("  >> [Info] Expression cost depth: {}", expr_cost_depth.to_string().purple());
        //     println!("  >> [Info] Critical path cost depth: {}", critic_path_cost_depth.to_string().purple());
        //     println!("{}", critic_path_info);

        //     // config.cost_agent.clear();
        //     // config.cost_agent.update_data_from_csv(csv_path.to_str().unwrap(), &pure_sop_egraph, &anchor_mapping)?;
        //     // config.cost_agent.update_cost_model_v2();
        //     // config.cost_agent.print_history_data();
        //     stats.cost_model_time += cost_agent_start.elapsed(); 
        //     println!("  >> [Statistics] Update cost model time: {}", format!("{:?}", cost_agent_start.elapsed()).yellow());
        // }

        // // -----------------------------debug cec check
        // {
        //     println!("{}", "Perform cec equivalence check...".cyan());   
        //     let abc_command = format!("read -m {}/rewrite_result.v; write_eqn {}/temp4cec.eqn; cec {}/temp4cec.eqn {}/ori.eqn;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
        //     match call_abc_external_with_mode_with_command(&abc_command, Some("cec_check")) { 
        //         Ok((_, cec_result)) => {  
        //             if cec_result == "Yes" {
        //                 println!("{}", "  >> [Info] ABC equivalence check passed".green());
        //             } else {
        //                 println!("{}", "  >> [Info] ABC equivalence check failed".red());
        //                 assert!(false);
        //             }
        //         }  
        //         Err(e) => {  
        //             return Err(anyhow::anyhow!("ABC equivalence check failed: {}", e));  
        //         }  
        //     }  
        // }

        // ---------------------------- 4.5 Update time recorder ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        println!("Extraction completed, cost: {}", format!("{:.2}", current_cost).yellow());    
            
        // ---------------------------- 4.6 Check for improvement ----------------------------    
        if current_cost < best_cost || ((current_cost - best_cost) / best_cost < 0.005) || is_update_best  { 
            is_update_best = false;
            last_update = 0;
            let improv_msg;
            if best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ First extraction, cost: {:.2}, Delay-depth ratio: {:.2}",      
                    current_cost,
                    current_cost / critic_path_cost_depth as f64
                );
            } else {        
                improv_msg = format!(
                    "✓ Improvement: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                    (best_cost - current_cost) / best_cost * 100.0,    
                    best_cost,    
                    critic_cost_depth_in_best_cost as f64 / best_cost,
                    current_cost,
                    critic_path_cost_depth as f64 / current_cost
                );
            }
            println!("{}", improv_msg.green().bold());    

            // Save the current best result to the working directory
            let rewrite_v_path = config.work_dir.join("rewrite_result.v");
            let rewrite_eqn_path = config.work_dir.join("rewrite_result.eqn");
            let best_v_path = config.work_dir.join("best.v");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("Failed to copy rewrite_result.v to best.v")?;
            }
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("Failed to copy rewrite_result.eqn to best.eqn")?;
            }
            // Update best result
            best_cost = current_cost;  
            critic_cost_depth_in_best_cost = critic_path_cost_depth;
            // current_egraph and current_roots are reused only for full graph rewriting, and split subgraphs will be re-read in the next round for subgraph rewriting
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
            println!("Using extracted e-graph: {} nodes, {} equivalence classes",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
            let degen_msg = format!(
                "✗ Degradation: {:.2}% ({:.2} /{:.2}) -> {:.2} /{:.2})",      
                (current_cost - best_cost) / best_cost * 100.0,    
                best_cost,    
                critic_cost_depth_in_best_cost as f64 / best_cost,
                current_cost,
                critic_path_cost_depth as f64 / current_cost
            );
            println!("{}", degen_msg.red());    
        }    

        println!("Total time of this iteration: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. Save final results ----------------------------    
    println!("{}", "\n========== Save final results ==========".blue().bold());    
    println!("Best cost: {}", format!("{:.2}", best_cost).green().bold());
    let total_duration = total_start_time.elapsed();

    // ---------------------------- 6. Print summary of time Statistics ----------------------------    
    println!("{}", "\n========== Performance Statistics Summary ==========".yellow().bold());    
    println!("{:<20} | {:<20}", "Stage", "Duration");    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & Initialization", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "Cost Model", format!("{:?}", stats.cost_model_time).cyan()); 
    println!("{:<20} | {}", "Rewrite", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "Serialize", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "Extract", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "Synthesis", format!("{:?}", stats.synthesis_time).cyan()); 
    println!("{:<20} | {}", "Rebuild", format!("{:?}", stats.rebuild_time).cyan());   
    println!("{:<20} | {}", "Semantic Check", format!("{:?}", stats.semantic_check_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "Total runtime", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 Save stats to csv file, named with timestamp ----------------------------    

    println!("{}", "\nIterative rewrite-extraction process completed".green());    
    Ok(())    
}
pub fn run_iterative_rewrite_modestrV2(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats: RewriteStats = RewriteStats::default(); // Initialize statistics structure

    // ---------------------------- 0. Create and clean working directory and parse modestr  ----------------------------
    work_base_init(&config)?;
    let mode_schedule = parser_mode_str(&config)?; 
    config.outer_iterations = mode_schedule.len();
    println!("Total number of iterations: {}", config.outer_iterations.to_string().yellow());

    // ---------------------------- 1. Read initial circuit.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("Failed to copy initial EQN file")?;
    let (mut current_egraph, current_root_ids, mut current_po_mapping) = read_eqn_to_egraph_with_po_mapping(&circuit0_opt_path).context("Failed to read EQN file")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // Record IO time
    println!("Initial file loading time: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. Load rewrite rules ----------------------------
    let rules = make_rules();    
    println!("Loaded {} rewrite rules", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. Initialize best cost ----------------------------
    let mut best_aig_adp = f64::MAX;
    let mut best_aig_depth = f64::MAX;
    let mut best_aig_area = f64::MAX;
    let mut best_delay = f64::MAX;
    let mut best_area = f64::MAX;
    let mut last_update = 0;

    // ---------------------------- 3.1 Rewrite context initialization ----------------------------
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
    // ---------------------------- 4. Iteration Loop ----------------------------
    for outer_iter in 0..config.outer_iterations {    
        let iter_start_time = Instant::now();
        let header = format!("\n========== Outer iteration {}/{} ==========", outer_iter + 1, config.outer_iterations);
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
                    println!("{}", "Hit error bound exceeds upper limit, skip approximation".red().bold());
                    continue;
                }
                if last_update >= 100 {
                    println!("{}", "No improvement for multiple rounds, skip approximation".red().bold());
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
            _ => println!("{}", format!("Current mode: unsupported mode number {}", config.current_mode).red()),
        }


        if last_update == 0 || mode_change {
            // ---------------------------- 4.0 A Perform Egraph optimization ----------------------------
            if 0 <= config.current_mode && config.current_mode <= 2 {
                // ---------------------------- 4.1 Determine whether to perform subgraph rewriting ----------------------------
                if config.use_subgraph {  
                    // ------------------------- Split subgraph -------------------------  
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "Perform global subgraph splitting...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
                        match call_abc_external_with_mode_with_command(&abc_command, Some("critic_po")) { 
                            Ok((_, critic_po_mesg)) => {  
                                for line in critic_po_mesg.lines() {
                                    println!("  >> [Critical path] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "Perform local subgraph splitting...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [Timing bottleneck] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("Unsupported subgraph split mode: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- Convert subgraph -------------------------  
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
                    println!("  >> [Statistics] Convert subgraph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  

                    // ------------------------- Read subgraph -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, subgraph_po_mapping) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
                        .context("Failed to read subgraph EQN file")?;  
                    current_egraph = subgraph_egraph;  
                    current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    current_po_mapping = subgraph_po_mapping;


                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read subgraph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "Perform global optimization...".cyan());   
                    // ------------------------- Convert full graph -------------------------  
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
                    println!("  >> [Statistics] Convert full graph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- Read full graph -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, po_mapping) = read_eqn_to_egraph_with_po_mapping(&eqn_path).context("Failed to read full graph EQN file")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    current_po_mapping = po_mapping;

                    // Key: sort by PO name to form a stable (po_name, root_id) list
                    let mut sorted_po_entries: Vec<(String, Id)> = current_po_mapping
                        .iter()
                        .map(|(name, &id)| (name.clone(), id))
                        .collect();
                    sorted_po_entries.sort_by(|a, b| a.0.cmp(&b.0));
                    config.original_choice = collect_original_structure(&current_egraph, &sorted_po_entries);
                    
                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read full graph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                
                // ---------------------------- 4.2 Saturation phase ----------------------------
                println!("{}", "Starting Saturation phase...".cyan());    
                if config.is_semantic_eq_check {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit_with_exact_semantic_check(&current_egraph, &current_roots, &rules, &config, &current_po_mapping)?;
                } else {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
                }
                saturated_back.egraph = saturated.egraph.clone();
                saturated_back.roots = saturated.roots.clone();
                stats.rewrite_time += rewrite_dur; // Accumulate rewrite time
                println!("  >> [Info] Saturation completed:\n     Before saturation: {} nodes, {} equivalence classes\n     After saturation: {} nodes, {} equivalence classes，Diversity:{:.2}%",      
                    current_egraph.total_number_of_nodes().to_string().purple(),      
                    current_egraph.number_of_classes().to_string().purple(),    
                    saturated.egraph.total_number_of_nodes().to_string().purple(),      
                    saturated.egraph.number_of_classes().to_string().purple(),
                    saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
                );    
            }
            else if 2 < config.current_mode && config.current_mode <= 4 {
            // ---------------------------- 4.0 B Perform traditional optimization ----------------------------
                println!("{}", "Start simple rewrite...".cyan());  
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
                        assert!(false, "Unsupported traditional optimization mode: {}", config.current_mode);
                    }
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC baseline rewrite failed: {}", e)); }  
                }
                let rewrite_elapsed = rewrite_start.elapsed();  
                stats.rewrite_time += rewrite_elapsed; // Record IO time
                println!("  >> [Statistics] Traditional optimization algorithm time: {}", format!("{:?}", rewrite_elapsed).yellow());  
            }
        } else {
            if 0 <= config.current_mode && config.current_mode <= 2  { 
                saturated.egraph = saturated_back.egraph.clone();
                saturated.roots = saturated_back.roots.clone();
            }
        }

        // ---------------------------- 4.3 Approximate semantic equivalence check and Extraction phase ----------------------------
        if 1==1 && 0 <= config.current_mode && config.current_mode <= 2 {
            if (!(config.max_ham_dist <= 0 && config.error_mode == "ham") && !(config.max_error_dist == "0".to_string() && config.error_mode == "error")) {
                println!("{}", "  >> [Execute] Start approximate equivalence semantic equivalence checking...".yellow());    
                // - step1: Generate eqn file with allpo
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
                println!("  >> [Statistics] Extraction time: {}", format!("{:?}", const_extract_elapsed).yellow());  

                std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  Failed to save saturated.allpo.eqn")?;
                {
                    // - step2: Call abc to perform approximate equivalence class partitioning and read counterexample file
                    let abc_command = format!(
                                "get_sasimi_classes -v {is_const_lac_option} -t 0 -R {nPatterns} {error_mode_option} {error_bound} -k 100 -p {dir}/counterexamples.pat -g {dir}/ori.eqn -o {dir}/circuit0_opt.eqn -P {poconfig} -B {dir}/blacklist.txt -W {nWorks} -T {nSatWorks} {dir}/saturated.allpo.eqn {dir}/saturated.txt;", 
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
                                    println!("{}", "  >> [Info] ABC found no approximate equivalence class, hit constant LAC error bound".red().bold());
                                    config.lac_mode = 1; // Switch directly to SASIMI mode and continue with standard approximate equivalence class partitioning
                                } else if config.lac_mode == 1 {
                                    println!("{}", "  >> [Info] ABC found no approximate equivalence class, hit SASIMI error bound".red().bold());
                                    num_continuous_touch_error_bound = 10000;
                                } else if config.lac_mode == 0 {
                                    println!("{}", "  >> [Info] ABC found no approximate equivalence class, hit error bound".red().bold());
                                    num_continuous_touch_error_bound = 10000;
                                }

                            } else {
                                num_continuous_touch_error_bound = 0; // Reset continuous error bound hitting count as long as at least one approximate equivalence class is found
                            }
                        }  
                        Err(e) => {  
                            return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                        }  
                    }  
                    // let class_map_path = config.work_dir.join("saturated.txt");
                    // apply_apx_semantic_eqclass(&mut saturated.egraph, &class_map_path).context("  Failed to read saturated.eqn for semantic check")?;
                    // config.prefix_apx_egg = apply_apx_semantic_eqclassV2(&mut saturated.egraph, &class_map_path).context("  Failed to read saturated.eqn for semantic check")?;
                }
            }

            // -------------------------------------------------------------------------------------------------------
            // -                                       Extraction phase                                                       -
            // -------------------------------------------------------------------------------------------------------
            // Copy {dir}/circuit0_opt.eqn to {dir}/rewrite.eqn
            std::fs::copy(&config.work_dir.join("circuit0_opt.eqn"), &config.work_dir.join("rewrite_result.eqn")).context("  Failed to copy rewritten .eqn file")?;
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
            let eqn_content = std::fs::read_to_string(&config.work_dir.join("rewrite_result.eqn")).context("  Failed to read rewritten .eqn file")?;
            if let Ok((abc_metric, v_file)) = call_abc_func(&eqn_content, config.work_dir.clone(), false) {  
                current_cost = abc_metric as f64;  
                println!("{}", format!("  >> [Info] Real cost: {:.2}", current_cost).blue().bold()); 

            }  

            // println!("{}", "Starting Extraction phase...".cyan());    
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

        // ---------------------------- 4.4 Extraction merge phase ----------------------------  
        if config.use_subgraph {  
            let io_start = Instant::now();  
            println!("{}", "Merging Critical path subgraph...".cyan());   
            // ------------------------- Call ABC to merge rewritten .v netlist and non-Critical path subgraph into a full netlist, overwriting rewrite_result.v
            let mut abc_command;
            if config.merge_opt_efforts == 2 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 1 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 0 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else {
                return Err(anyhow::anyhow!("Unsupported subgraph merge optimization effort parameter: {}", config.merge_opt_efforts));
            }

            match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                Ok((abc_metric, _)) => {  
                    current_cost = abc_metric as f64;  
                }  
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                }  
            }  
            stats.io_time += io_start.elapsed(); // Record IO time  
            println!("  >> [Statistics] Merge netlist IO time: {}", format!("{:?}", io_start.elapsed()).yellow());  
        }

        // ---------------------------- 4.5 Reference binding phase ----------------------------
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

        // ---------------------------- 4.6 Update time recorder ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // println!("Extraction completed, cost: {}", format!("{:.2}", current_cost).yellow());    

        // ---------------------------- 4.8 Check for improvement ----------------------------    
        if current_cost < *best_cost || ((current_cost - *best_cost) / *best_cost <= 0.5) || is_update_best {
            // Replace 'best' keyword in abc_read_command with 'rewrite_result'
            // let abc_read_command = abc_read_command.replace("best", "rewrite_result");
            // let sat_passed = perform_sat_check(&config, &abc_read_command)?;
            // if !sat_passed { 
            //     last_update += 1;
            //     println!("{}", "✗ Warning: SAT check failed, skipping saving of improved result this time".red().bold());
            //     continue;
            // }

            let improv_msg;
            if *best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ First extraction, {} cost: {:.2}, Delay-depth ratio: {:.2}",      
                    config.rewrite_mode,
                    current_cost,
                    current_cost / 100.0
                );
            } else {        
                improv_msg = format!(
                    "✓ {} Improvement: {:.2}% ({:.2}) -> {:.2})",      
                    config.rewrite_mode,
                    (*best_cost - current_cost) / *best_cost * 100.0,    
                    *best_cost,    
                    current_cost,
                );
            }
            println!("{}", improv_msg.green().bold());    

            last_update = 0;
            is_update_best = false;

            // Save the current best result to the working directory
            let rewrite_v_path: PathBuf = config.work_dir.join("rewrite_result.v");
            let best_v_path = config.work_dir.join("best.v");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("Failed to copy rewrite_result.v to best.v")?;
            }
            let rewrite_eqn_path: PathBuf = config.work_dir.join("rewrite_result.eqn");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("Failed to copy rewrite_result.eqn to best.eqn")?;
            }
            // Update best result
            *best_cost = current_cost;
            // current_egraph and current_roots are reused only for full graph rewriting, and split subgraphs will be re-read in the next round for subgraph rewriting
            match extracted_egraph {
                Ok(ref egraph) => { current_egraph = egraph.clone();},
                Err(_) => {},
            }
            match extracted_roots {
                Ok(ref roots) => { current_roots = roots.clone(); },
                Err(_) => {},
            }
            println!("Using extracted e-graph: {} nodes, {} equivalence classes",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
            let degen_msg = format!(
                "✗ {} Degradation: {:.2}% ({:.2}) -> {:.2})",      
                config.rewrite_mode,
                (current_cost - *best_cost) / *best_cost * 100.0,    
                *best_cost,    
                current_cost,
            );
            println!("{}", degen_msg.red());    
        }    
        println!("Total time of this iteration: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. Save final results ----------------------------    
    // println!("{}", "\n========== Save final results ==========".blue().bold());    
    // println!("Best cost: {}", format!("{:.2}", best_delay).green().bold());
    let total_duration = total_start_time.elapsed();

    // ---------------------------- 6. Print summary of time Statistics ----------------------------    
    println!("{}", "\n========== Performance Statistics Summary ==========".yellow().bold());    
    println!("{:<20} | {:<20}", "Stage", "Duration");    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & Initialization", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "Cost Model", format!("{:?}", stats.cost_model_time).cyan()); 
    println!("{:<20} | {}", "Rewrite", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "Serialize", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "Extract", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "Synthesis", format!("{:?}", stats.synthesis_time).cyan()); 
    println!("{:<20} | {}", "Rebuild", format!("{:?}", stats.rebuild_time).cyan());   
    println!("{:<20} | {}", "Semantic Check", format!("{:?}", stats.semantic_check_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "Total runtime", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 Save stats to csv file, named with timestamp ----------------------------    

    println!("{}", "\nIterative rewrite-extraction process completed".green());    
    Ok(())    
}

pub fn run_iterative_rewrite_modestrV3(mut config: IterativeRewriteConfig) -> Result<()> {    
    let total_start_time = Instant::now();
    let mut stats: RewriteStats = RewriteStats::default(); // Initialize statistics structure

    // ---------------------------- 0. Create and clean working directory and parse modestr  ----------------------------
    work_base_init(&config)?;
    let mode_schedule = parser_mode_str(&config)?; 
    config.outer_iterations = mode_schedule.len();
    println!("Total number of iterations: {}", config.outer_iterations.to_string().yellow());

    // ---------------------------- 1. Read initial circuit.eqn ----------------------------
    let io_start = Instant::now();
    let circuit0_opt_path: PathBuf = config.work_dir.join("circuit0_opt.eqn");
    std::fs::copy(&config.input_eqn, &circuit0_opt_path).context("Failed to copy initial EQN file")?;
    let (mut current_egraph, current_root_ids, mut current_po_mapping) = read_eqn_to_egraph_with_po_mapping(&circuit0_opt_path).context("Failed to read EQN file")?;    
    let mut current_roots: Vec<Id> = current_root_ids.iter().map(|&id| Id::from(id)).collect();    
    stats.io_time = io_start.elapsed(); // Record IO time
    println!("Initial file loading time: {}", format!("{:?}", stats.io_time).yellow());

    // ---------------------------- 2. Load rewrite rules ----------------------------
    let rules = make_rules();    
    println!("Loaded {} rewrite rules", rules.len().to_string().yellow());    
        
    // ---------------------------- 3. Initialize best cost ----------------------------
    // When error_bound_length = 1, generate [1.0]
    // When error_bound_length = 5, generate [0.2, 0.4, 0.6, 0.8, 1.0]
    let sim_error_budget_band_list: Vec<f64> = (1..=config.error_bound_length)
        .map(|i| i as f64 / config.error_bound_length as f64)
        .collect();

    print!("Error budget band list: [");
    for band in &sim_error_budget_band_list {
        print!("{}, ", band);
    }
    println!("]");
    let mut best_aig_adp = f64::MAX;
    let mut best_aig_depth = f64::MAX;
    let mut best_aig_area = f64::MAX;
    let mut best_delay = f64::MAX;
    let mut best_area = f64::MAX;
    let mut last_update = 0;

    // ---------------------------- 3.1 Rewrite context initialization ----------------------------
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
    let mut max_ham_dist_back = config.max_ham_dist;
    let mut max_error_dist_back = config.max_error_dist.clone();
    // ---------------------------- 4. Iteration Loop ----------------------------
    // for outer_iter in 0..config.outer_iterations {    
    // for outer_iter in 0..config.error_bound_length {   
    for outer_iter in 0..100 {    
        let iter_start_time = Instant::now();
        // let header = format!("\n========== Outer iteration {}/{} ==========", outer_iter + 1, config.outer_iterations);
        let header = format!("\n========== Outer iteration {} ==========", outer_iter + 1);

        println!("{}", header.blue().bold());    
        let last_rewrite_mode = config.rewrite_mode.clone();
        let abc_read_command;
        if last_rewrite_mode.contains("aig") {
            abc_read_command = format!("read_eqn {}/best.eqn; st", config.work_dir.display());
        } else {
            abc_read_command = format!("read -m {}/best.v", config.work_dir.display());
        } 
        let sim_error_budget_band = sim_error_budget_band_list[outer_iter.min(sim_error_budget_band_list.len() - 1)];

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
                    println!("{}", "Hit error bound exceeds upper limit, skip approximation".red().bold());
                    continue;
                }
                if last_update >= 100 {
                    println!("{}", "No improvement for multiple rounds, skip approximation".red().bold());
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
            _ => println!("{}", format!("Current mode: unsupported mode number {}", config.current_mode).red()),
        }


        if last_update == 0 || mode_change {
            // ---------------------------- 4.0 A Perform Egraph optimization ----------------------------
            if 0 <= config.current_mode && config.current_mode <= 2 {
                // ---------------------------- 4.1 Determine whether to perform subgraph rewriting ----------------------------
                if config.use_subgraph {  
                    // ------------------------- Split subgraph -------------------------  
                    let mut split_elapsed = Duration::ZERO;
                    if config.subgraph_mode == 0 {
                        let split_start = Instant::now();  
                        println!("{}", "Perform global subgraph splitting...".cyan());   
                        let abc_command;
                        if config.subgraph_is_use_departure {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -d -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        } else {
                            abc_command = format!("read -m {}/best.v; topo; extract_critical_partition_netlist -v -W {} -D {} -M {} -F {} -o {}/subgraphs/;", config.work_dir.display(), config.subgraph_w, config.subgraph_d, config.subgraph_m, config.subgraph_f, config.work_dir.display());  
                        }
                        match call_abc_external_with_mode_with_command(&abc_command, Some("critic_po")) { 
                            Ok((_, critic_po_mesg)) => {  
                                for line in critic_po_mesg.lines() {
                                    println!("  >> [Critical path] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else if config.subgraph_mode == 1 {
                        let split_start = Instant::now();
                        println!("{}", "Perform local subgraph splitting...".cyan()); 
                        let abc_command = format!("read -m {}/best.v; topo; extract_slow_window_netlist -d -v -W 1000 -D 6 -o {}/subgraphs/;", config.work_dir.display(), config.work_dir.display());  
                        match call_abc_external_with_mode_with_command(&abc_command, Some("slow_window")) { 
                            Ok((_, slow_window_mesg)) => {  
                                for line in slow_window_mesg.lines() {
                                    println!("  >> [Timing bottleneck] {}", line);
                                }
                            }  
                            Err(e) => {  
                                return Err(anyhow::anyhow!("ABC Split subgraph failed: {}", e));  
                            }  
                        }  
                        split_elapsed = split_start.elapsed();  
                        println!("  >> [Statistics] Split subgraph netlist IO time: {}", format!("{:?}", split_elapsed).yellow());  
                    } else {
                        return Err(anyhow::anyhow!("Unsupported subgraph split mode: {}", config.subgraph_mode));
                    }
                    
                    // ------------------------- Convert subgraph -------------------------  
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
                    println!("  >> [Statistics] Convert subgraph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  

                    // ------------------------- Read subgraph -------------------------  
                    let read_start = Instant::now();  
                    let subgraph_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
                    let (subgraph_egraph, subgraph_root_ids, subgraph_po_mapping) = read_eqn_to_egraph_with_po_mapping(&subgraph_eqn_path)      
                        .context("Failed to read subgraph EQN file")?;  
                    current_egraph = subgraph_egraph;  
                    current_roots = subgraph_root_ids.iter().map(|&id| Id::from(id)).collect();  
                    current_po_mapping = subgraph_po_mapping;


                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += split_elapsed + convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read subgraph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                else {
                    println!("{}", "Perform global optimization...".cyan());   
                    // ------------------------- Convert full graph -------------------------  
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
                    println!("  >> [Statistics] Convert full graph eqn IO time: {}", format!("{:?}", convert_elapsed).yellow());  
                    
                    // ------------------------- Read full graph -------------------------  
                    let read_start = Instant::now();  
                    let eqn_path = config.work_dir.join("circuit0_opt.eqn");  
                    let (egraph, root_ids, po_mapping) = read_eqn_to_egraph_with_po_mapping(&eqn_path).context("Failed to read full graph EQN file")?;  
                    current_egraph = egraph;  
                    current_roots = root_ids.iter().map(|&id| Id::from(id)).collect();  
                    current_po_mapping = po_mapping;
                    config.golden_choices = collect_golden_choices(&current_egraph);
                    
                    let read_elapsed = read_start.elapsed();  
                    // Accumulate total IO time  
                    stats.io_time += convert_elapsed + read_elapsed;  
                    println!("  >> [Statistics] Read full graph eqn IO time: {}", format!("{:?}", read_elapsed).yellow());  
                }
                
                // ---------------------------- 4.2 Saturation phase ----------------------------
                println!("{}", "Starting Saturation phase...".cyan());    
                if config.is_semantic_eq_check {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit_with_exact_semantic_check(&current_egraph, &current_roots, &rules, &config, &current_po_mapping)?;
                } else {
                    (saturated, rewrite_dur, rewrite_report) = saturate_circuit(&current_egraph, &current_roots, &rules, &config)?;
                }
                saturated_back.egraph = saturated.egraph.clone();
                saturated_back.roots = saturated.roots.clone();
                stats.rewrite_time += rewrite_dur; // Accumulate rewrite time
                println!("  >> [Info] Saturation completed:\n     Before saturation: {} nodes, {} equivalence classes\n     After saturation: {} nodes, {} equivalence classes，Diversity:{:.2}%",      
                    current_egraph.total_number_of_nodes().to_string().purple(),      
                    current_egraph.number_of_classes().to_string().purple(),    
                    saturated.egraph.total_number_of_nodes().to_string().purple(),      
                    saturated.egraph.number_of_classes().to_string().purple(),
                    saturated.egraph.total_number_of_nodes() as f64 / saturated.egraph.number_of_classes() as f64 * 100.0    
                );    
            }
            else if 2 < config.current_mode && config.current_mode <= 4 {
            // ---------------------------- 4.0 B Perform traditional optimization ----------------------------
                println!("{}", "Start simple rewrite...".cyan());  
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
                        assert!(false, "Unsupported traditional optimization mode: {}", config.current_mode);
                    }
                }
                match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                    Ok((abc_metric, _)) => { current_cost = abc_metric as f64; }  
                    Err(e) => { return Err(anyhow::anyhow!("ABC baseline rewrite failed: {}", e)); }  
                }
                let rewrite_elapsed = rewrite_start.elapsed();  
                stats.rewrite_time += rewrite_elapsed; // Record IO time
                println!("  >> [Statistics] Traditional optimization algorithm time: {}", format!("{:?}", rewrite_elapsed).yellow());  
            }
        } else {
            if 0 <= config.current_mode && config.current_mode <= 2  { 
                saturated.egraph = saturated_back.egraph.clone();
                saturated.roots = saturated_back.roots.clone();
            }
        }

        // ---------------------------- 4.3 Extraction phase ----------------------------
        if 0 <= config.current_mode && config.current_mode <= 2 {
            // -------------------------------------------------------------------------------------------------------
            // -                                       Extraction phase-a : Extract the best eqn form through rewriting                         -
            // -------------------------------------------------------------------------------------------------------
            println!("{}", "Starting Extraction phase...".cyan());    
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
            // -                                       Extraction phase-b : Execute approximation                                           -
            // -------------------------------------------------------------------------------------------------------
            // - step1: Call abc to perform approximate equivalence class partitioning and read counterexample file
            // Read opt_mode record from rewrite_result.eqn
            let rewrite_eqn_path = config.work_dir.join("rewrite_result.eqn");
            let mut parsed_opt_mode = String::new();
            if let Ok(content) = std::fs::read_to_string(&rewrite_eqn_path) {
                for line in content.lines() {
                    // Use find to be compatible with both '# OPT_MODE: ' and '| OPT_MODE: '
                    if let Some(idx) = line.find("OPT_MODE: ") {
                        parsed_opt_mode = line[idx + 10..].trim().to_string();
                        break;
                    }
                }
            }
            // Construct option param for ABC, empty string if not found to avoid ABC parsing error
            let opt_mode_option = if parsed_opt_mode.is_empty() {
                String::new()
            } else {
                // println!("{}", format!("  >> [Info] Detected prior optimization strategy from best topology: {}", parsed_opt_mode).cyan());
                format!("-O {}donothing", parsed_opt_mode)
            };
            // =====================================================================
            println!("{}", "  >> [Execute] Starting approximation...".yellow());    
            let is_touch_max_error_bound;
            if config.error_mode == "ham" {
                let max_ham_dist: usize = max_ham_dist_back;
                config.max_ham_dist = (max_ham_dist as f64 * sim_error_budget_band).ceil() as usize;
                if config.max_ham_dist == max_ham_dist_back {
                    is_touch_max_error_bound = true;
                } else {
                    is_touch_max_error_bound = false;
                }
            } else {
                let max_error_dist: f64 = max_error_dist_back.clone().parse().unwrap_or(0.0);
                config.max_error_dist = (max_error_dist * sim_error_budget_band).ceil().to_string();
                if config.max_error_dist == max_error_dist_back {
                    is_touch_max_error_bound = true;
                } else {
                    is_touch_max_error_bound = false;
                }
            };

            let abc_command = format!(
                        "sasimi_baseline_sat -S {rand_seed} -n {n_alsround_perrewrite} -v -r {round_id} {is_const_lac_option} -t 0 -R {nPatterns} {error_mode_option} {error_bound} {opt_mode_option} -k {nTopk} -A {minAcc} -p {dir}/counterexamples.pat -g {dir}/ori.eqn -o {dir}/circuit0_opt.eqn -P {poconfig} -B {dir}/blacklist.txt -W {nWorks} -T {nSatWorks} {dir}/rewrite_result.eqn {dir}/saturated.txt;", 
                        round_id = outer_iter,
                        rand_seed = config.random_seed,
                        error_bound = if config.error_mode == "ham" { config.max_ham_dist.clone().to_string() } else { config.max_error_dist.clone() },
                        poconfig = config.poconfig,
                        dir=config.work_dir.display(),
                        error_mode_option = if config.error_mode == "ham" { "-m" } else { "-E -M" },
                        is_const_lac_option = if config.lac_mode == 0 || config.lac_mode == 2 { "-C" } else { "" },
                        nWorks = config.n_works,
                        nSatWorks = config.n_satsolver_works,
                        nPatterns = config.n_patterns,
                        opt_mode_option = opt_mode_option,
                        nTopk = config.nTopk,
                        minAcc = config.minAcc,
                        n_alsround_perrewrite = config.n_alsround_perrewrite
            );
                    
            match call_abc_external_with_mode_with_command(&abc_command, Some("get_log")) { 
                Ok((_, log)) => {  
                    if is_touch_max_error_bound && (log.contains("Final Valid Candidates (SAT Verified): 0 / 0") || log.contains("No candidate generated in round 1.")) {
                        if config.lac_mode == 2 {
                            println!("{}", "  >> [Info] ABC found no approximate equivalence class, hit constant LAC error bound".red().bold());
                            config.lac_mode = 1; // Switch directly to SASIMI mode and continue with standard approximate equivalence class partitioning
                        } else if config.lac_mode == 1 {
                            println!("{}", "  >> [Info] ABC found no approximate equivalence class, hit SASIMI error bound".red().bold());
                            num_continuous_touch_error_bound = 10000;
                        } else if config.lac_mode == 0 {
                            println!("{}", "  >> [Info] ABC found no approximate equivalence class, hit error bound".red().bold());
                            num_continuous_touch_error_bound = 10000;
                        }

                    } else {
                        num_continuous_touch_error_bound = 0; // Reset continuous error bound hitting count as long as at least one approximate equivalence class is found
                    }
                }  
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                }  
            }  
  
            // - step2:  Copy {dir}/circuit0_opt.eqn to {dir}/rewrite.eqn
            std::fs::copy(&config.work_dir.join("circuit0_opt.eqn"), &config.work_dir.join("rewrite_result.eqn")).context("  Failed to copy rewritten .eqn file")?;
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
            let eqn_content = std::fs::read_to_string(&config.work_dir.join("rewrite_result.eqn")).context("  Failed to read rewritten .eqn file")?;
            if let Ok((abc_metric, v_file)) = call_abc_func(&eqn_content, config.work_dir.clone(), false) {  
                current_cost = abc_metric as f64;  
                println!("{}", format!("  >> [Info] Real cost: {:.2}", current_cost).blue().bold()); 
            }  
            
            // Restore
            if config.error_mode == "ham" {
                config.max_ham_dist = max_ham_dist_back;
            } else {
                config.max_error_dist = max_error_dist_back.clone().parse().unwrap_or("0.0".to_string());
            };
        }

        // ---------------------------- 4.4 Extraction merge phase ----------------------------  
        if config.use_subgraph {  
            let io_start = Instant::now();  
            println!("{}", "Merging Critical path subgraph...".cyan());   
            // ------------------------- Call ABC to merge rewritten .v netlist and non-Critical path subgraph into a full netlist, overwriting rewrite_result.v
            let mut abc_command;
            if config.merge_opt_efforts == 2 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer -i; buffer -b; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 1 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; unbuffer; buffer; upsize; dnsize; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else if config.merge_opt_efforts == 0 {
                abc_command = format!("read_merged_netlists {}/rewrite_result.v {}/subgraphs/subgraph_1.v; topo; stime; write {}/rewrite_result.v;", config.work_dir.display(), config.work_dir.display(), config.work_dir.display());  
            } else {
                return Err(anyhow::anyhow!("Unsupported subgraph merge optimization effort parameter: {}", config.merge_opt_efforts));
            }

            match call_abc_external_with_mode_with_command(&abc_command, Some(config.rewrite_mode.as_str())) { 
                Ok((abc_metric, _)) => {  
                    current_cost = abc_metric as f64;  
                }  
                Err(e) => {  
                    return Err(anyhow::anyhow!("ABC Merge failed: {}", e));  
                }  
            }  
            stats.io_time += io_start.elapsed(); // Record IO time  
            println!("  >> [Statistics] Merge netlist IO time: {}", format!("{:?}", io_start.elapsed()).yellow());  
        }

        // ---------------------------- 4.5 Reference binding phase ----------------------------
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

        // ---------------------------- 4.6 Update time recorder ----------------------------
        stats.serialize_time += extract_timing.serialize;
        stats.extract_time += extract_timing.extract;
        stats.synthesis_time += extract_timing.synthesis;
        stats.rebuild_time += extract_timing.rebuild;
        // println!("Extraction completed, cost: {}", format!("{:.2}", current_cost).yellow());    

        // ---------------------------- 4.8 Check for improvement ----------------------------    
        if current_cost < *best_cost || ((current_cost - *best_cost) / *best_cost <= 0.5) || is_update_best {
            // Replace 'best' keyword in abc_read_command with 'rewrite_result'
            // let abc_read_command = abc_read_command.replace("best", "rewrite_result");
            // let sat_passed = perform_sat_check(&config, &abc_read_command)?;
            // if !sat_passed { 
            //     last_update += 1;
            //     println!("{}", "✗ Warning: SAT check failed, skipping saving of improved result this time".red().bold());
            //     continue;
            // }

            let improv_msg;
            if *best_cost == f64::MAX {
                improv_msg = format!(
                    "✓ First extraction, {} cost: {:.2}, Delay-depth ratio: {:.2}",      
                    config.rewrite_mode,
                    current_cost,
                    current_cost / 100.0
                );
            } else {        
                improv_msg = format!(
                    "✓ {} Improvement: {:.2}% ({:.2}) -> {:.2})",      
                    config.rewrite_mode,
                    (*best_cost - current_cost) / *best_cost * 100.0,    
                    *best_cost,    
                    current_cost,
                );
            }
            println!("{}", improv_msg.green().bold());    

            last_update = 0;
            is_update_best = false;

            // Save the current best result to the working directory
            let rewrite_v_path: PathBuf = config.work_dir.join("rewrite_result.v");
            let best_v_path = config.work_dir.join("best.v");
            if rewrite_v_path.exists() {
                 std::fs::copy(&rewrite_v_path, &best_v_path)
                .context("Failed to copy rewrite_result.v to best.v")?;
            }
            let rewrite_eqn_path: PathBuf = config.work_dir.join("rewrite_result.eqn");
            let best_eqn_path = config.work_dir.join("best.eqn");
            if rewrite_eqn_path.exists() {
                 std::fs::copy(&rewrite_eqn_path, &best_eqn_path)
                .context("Failed to copy rewrite_result.eqn to best.eqn")?;
            }
            // Update best result
            *best_cost = current_cost;
            // current_egraph and current_roots are reused only for full graph rewriting, and split subgraphs will be re-read in the next round for subgraph rewriting
            match extracted_egraph {
                Ok(ref egraph) => { current_egraph = egraph.clone();},
                Err(_) => {},
            }
            match extracted_roots {
                Ok(ref roots) => { current_roots = roots.clone(); },
                Err(_) => {},
            }
            println!("Using extracted e-graph: {} nodes, {} equivalence classes",    
                current_egraph.total_number_of_nodes().to_string().purple(),    
                current_egraph.number_of_classes().to_string().purple()    
            );    
        } else {    
            last_update += 1;
            let degen_msg = format!(
                "✗ {} Degradation: {:.2}% ({:.2}) -> {:.2})",      
                config.rewrite_mode,
                (current_cost - *best_cost) / *best_cost * 100.0,    
                *best_cost,    
                current_cost,
            );
            println!("{}", degen_msg.red());    
        }    
        println!("Total time of this iteration: {}", format!("{:?}", iter_start_time.elapsed()).blue());
    }    
        
    // ---------------------------- 5. Save final results ----------------------------    
    // println!("{}", "\n========== Save final results ==========".blue().bold());    
    // println!("Best cost: {}", format!("{:.2}", best_delay).green().bold());
    let total_duration = total_start_time.elapsed();

    // ---------------------------- 6. Print summary of time Statistics ----------------------------    
    println!("{}", "\n========== Performance Statistics Summary ==========".yellow().bold());    
    println!("{:<20} | {:<20}", "Stage", "Duration");    
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "IO & Initialization", format!("{:?}", stats.io_time).cyan());    
    println!("{:<20} | {}", "Cost Model", format!("{:?}", stats.cost_model_time).cyan()); 
    println!("{:<20} | {}", "Rewrite", format!("{:?}", stats.rewrite_time).cyan());    
    println!("{:<20} | {}", "Serialize", format!("{:?}", stats.serialize_time).cyan());    
    println!("{:<20} | {}", "Extract", format!("{:?}", stats.extract_time).cyan());  
    println!("{:<20} | {}", "Synthesis", format!("{:?}", stats.synthesis_time).cyan()); 
    println!("{:<20} | {}", "Rebuild", format!("{:?}", stats.rebuild_time).cyan());   
    println!("{:<20} | {}", "Semantic Check", format!("{:?}", stats.semantic_check_time).cyan());
    println!("{:-<20}-+-{:-<20}", "", "");    
    println!("{:<20} | {}", "Total runtime", format!("{:?}", total_duration).green().bold());
    // ---------------------------- 6.1 Save stats to csv file, named with timestamp ----------------------------    

    println!("{}", "\nIterative rewrite-extraction process completed".green());    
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
        .context("Failed to create Profile CSV file")?;  
    
    // Collect Rule names to build header
    let mut rule_names: Vec<Symbol> = Vec::new();  
    for record in records {  
        for rule in record.saturation_rules.keys() {  
            if !rule_names.contains(rule) {  
                rule_names.push(*rule);  
            }  
        }  
    }
    // Write header  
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

    wtr.write_record(&header).context("Failed to write Profile CSV header")?;
    
    // Write data records  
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
        wtr.write_record(&row).context("Failed to write Profile CSV record")?;  
    }
    wtr.flush().context("Failed to flush Profile CSV file")?;  
    println!("Profile data saved to: {:?}", profile_csv_path);  
    Ok(())  
}

// -----------------------------------------------------------------
// -                          Saturation phase function                          -
// -----------------------------------------------------------------
pub fn saturate_circuit(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration, Report, )> {
    // Set saturated node limit to the minimum of config.node_limit times pre-saturation size and node_limit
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
    // [Statistics] Rewrite time
    let rewrite_start = Instant::now();
    let runner_result = runner.run(rules);
    let rewrite_time = rewrite_start.elapsed();
    
    println!("  >> [Statistics] Rewrite time: {}", format!("{:?}", rewrite_time).yellow());
        
    let stop_reason = format!("{:?}", runner_result.stop_reason);
    println!("  >> [Info] Rewrite stop reason: {}", stop_reason.dimmed());
    let report = runner_result.report();  
    Ok((SaturatedResult {
        egraph: runner_result.egraph,
        roots: runner_result.roots,
    }, rewrite_time, report))
}

// Saturation of semantic equivalence check version
pub fn saturate_circuit_with_semantic_check(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
) -> Result<(SaturatedResult, Duration, Report, )> {
    // Set saturated node limit to the minimum of config.node_limit times pre-saturation size and node_limit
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
    let max_total_iterations = 4; // Total iteration count for semantic check
    println!("{}", "  >> [Execute] Starting syntax rewrite and semantic equivalence check...".yellow());    
    for iter_idx in 0..max_total_iterations {
        // --------------------------------- Syntax rewrite equivalence check
        let grammar_check_start = Instant::now();
        let current_iter_max_node_limit = real_node_limit * (iter_idx + 1) / max_total_iterations as usize;
        let current_iter_limit = config.saturate_times / max_total_iterations as usize;
        let mut runner = ModifiedRunner::default()
            .with_egraph(current_egraph.clone())
            .with_time_limit(config.time_limit)
            .with_iter_limit(current_iter_limit)
            .with_node_limit(current_iter_max_node_limit)  // Gradually increase allowed node count per iteration
            .with_scheduler(BackoffScheduler::default()  
            .with_initial_match_limit(scheduler_initial_match_limit)
            .with_ban_length(scheduler_ban_length));

        runner.roots = current_roots.to_vec();
        runner_result = runner.run(rules);
        report = Some(runner_result.report());  
        let stop_reason = format!("{:?}", runner_result.stop_reason);
        let grammar_check_elapsed = grammar_check_start.elapsed();
        println!("    >> [Info] Syntax rewrite    : {} | after check: {} nodes, {} equivalence classes | stop reason: {}",      
            format!("{:?}", grammar_check_elapsed).yellow(),
            runner_result.egraph.total_number_of_nodes().to_string().purple(),      
            runner_result.egraph.number_of_classes().to_string().purple(),
            stop_reason.dimmed()
        );  
        // --------------------------------- Semantic equivalence check
        let semantic_check_start = Instant::now();
        let (eqn_content, _)  = saturated_egraph_to_eqn_with_cycles_with_allpo(&runner_result.egraph, &runner_result.roots)?;
        let saturated_eqn_path = config.work_dir.join("saturated.eqn");
        std::fs::write(&saturated_eqn_path, eqn_content).context("  Failed to save saturated.eqn")?;
        let abc_command = format!("get_eq_class -R 8192 -a {}/saturated.eqn {}/saturated.txt;", config.work_dir.display(), config.work_dir.display());
        let _ = call_abc_external_with_mode_with_command(&abc_command, None);
        let class_map_path = config.work_dir.join("saturated.txt");
        apply_semantic_eqclass(&mut runner_result.egraph, &class_map_path).context("  Failed to read saturated.eqn for semantic check")?;
        let semantic_check_elapsed = semantic_check_start.elapsed();
        // println!("    >> [Info] Semantic equivalence check: {} | after check: {} nodes, {} equivalence classes",      
        //     format!("{:?}", semantic_check_elapsed).yellow(),
        //     runner_result.egraph.total_number_of_nodes().to_string().purple(),      
        //     runner_result.egraph.number_of_classes().to_string().purple()    
        // );    
        current_egraph = runner_result.egraph.clone();
        current_roots = runner_result.roots.clone();

        if current_egraph.total_size() >= real_node_limit {
            println!("{}", "  >> [Info] Node limit reached, stopping semantic equivalence check rewrite loop".yellow());
            break;
        }
    }
    // [Statistics] Rewrite time
    let rewrite_time = rewrite_start.elapsed();
    println!("  >> [Statistics] Rewrite time: {}", format!("{:?}", rewrite_time).yellow());
    Ok((SaturatedResult {
        egraph: current_egraph,
        roots: current_roots,
    }, rewrite_time, report.expect("Should have a result after semantic equivalence check")))
}

pub fn saturate_circuit_with_exact_semantic_check(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
    po_mapping : &HashMap<String, Id>
) -> Result<(SaturatedResult, Duration, Report, )> {
    // Set saturated node limit to the minimum of config.node_limit times pre-saturation size and node_limit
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
    let max_total_iterations = 4; // Total iteration count for semantic check
    println!("{}", "  >> [Execute] Starting syntax rewrite and semantic equivalence check...".yellow());    
    let mut iter_idx = 0;
    while iter_idx < max_total_iterations {
        // -------------------------------------------------------------------------------------------------------
        // -                                           Syntax rewrite equivalence check                                           -
        // -------------------------------------------------------------------------------------------------------
        let grammar_check_start = Instant::now();
        let current_iter_max_node_limit = real_node_limit * (iter_idx + 1) / max_total_iterations as usize;
        let current_iter_limit = config.saturate_times / max_total_iterations as usize;
        let mut runner = ModifiedRunner::default()
            .with_egraph(current_egraph.clone())
            .with_time_limit(config.time_limit)
            .with_iter_limit(current_iter_limit)
            .with_node_limit(current_iter_max_node_limit)  // Gradually increase allowed node count per iteration
            .with_scheduler(BackoffScheduler::default()  
            .with_initial_match_limit(scheduler_initial_match_limit)
            .with_ban_length(scheduler_ban_length));
        runner.roots = current_roots.to_vec();
        runner_result = runner.run(rules);
        report = Some(runner_result.report());  
        let stop_reason = format!("{:?}", runner_result.stop_reason);
        let grammar_check_elapsed = grammar_check_start.elapsed();
        println!("    >> [Info] Syntax rewrite    : {} | after check: {} nodes, {} equivalence classes | stop reason: {}",      
            format!("{:?}", grammar_check_elapsed).yellow(),
            runner_result.egraph.total_number_of_nodes().to_string().purple(),      
            runner_result.egraph.number_of_classes().to_string().purple(),
            stop_reason.dimmed()
        );  
        let semantic_check_start = Instant::now();
        // -------------------------------------------------------------------------------------------------------
        // -                                              Semantic equivalence check                                            -
        // -------------------------------------------------------------------------------------------------------
        {
            // - step1: Generate eqn file with allpo
            let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&runner_result.egraph, &po_mapping, None, None, true).unwrap();
            let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
            let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
            std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  Failed to save saturated.allpo.eqn")?;

            // - step2: Call abc for equivalence class partition file
            let abc_command: String = format!("get_eq_class -R 8196 -C 100 {dir}/saturated.allpo.eqn {dir}/saturated.txt;", dir = config.work_dir.display());
            let _ = call_abc_external_with_mode_with_command(&abc_command, None);
            let class_map_path = config.work_dir.join("saturated.txt");
            apply_semantic_eqclass(&mut runner_result.egraph, &class_map_path).context("  Failed to read saturated.eqn for semantic check")?;
            current_egraph = runner_result.egraph.clone();
            current_roots = runner_result.roots.clone();
        }
        let semantic_check_elapsed = semantic_check_start.elapsed();
        println!("              -- [Time taken this round] {}", format!("{:?}", semantic_check_elapsed));
        if current_egraph.total_size() >= real_node_limit {
            println!("{}", "  >> [Info] Node limit reached, stopping semantic equivalence check rewrite loop".yellow());
            break;
        }
        iter_idx += 1;
    }

    // [Statistics] Rewrite time
    let rewrite_time = rewrite_start.elapsed();
    println!("  >> [Statistics] Rewrite time: {}", format!("{:?}", rewrite_time).yellow());
    Ok((SaturatedResult {
        egraph: current_egraph,
        roots: current_roots,
    }, rewrite_time, report.expect("Should have a result after semantic equivalence check")))
}

pub fn saturate_circuit_with_appr_semantic_check(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    rules: &[Rewrite<Prop, ()>],
    config: &IterativeRewriteConfig,
    po_mapping : &HashMap<String, Id>
) -> Result<(SaturatedResult, Duration, Report, )> {
    // Set saturated node limit to the minimum of config.node_limit times pre-saturation size and node_limit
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
    let max_total_iterations = 1; // Total iteration count for semantic check
    println!("{}", "  >> [Execute] Starting syntax rewrite and semantic equivalence check...".yellow());    
    let mut iter_idx = 0;
    while iter_idx < max_total_iterations {
        // -------------------------------------------------------------------------------------------------------
        // -                                           Syntax rewrite equivalence check                                           -
        // -------------------------------------------------------------------------------------------------------
        let grammar_check_start = Instant::now();
        let current_iter_max_node_limit = real_node_limit * (iter_idx + 1) / max_total_iterations as usize;
        let current_iter_limit = config.saturate_times / max_total_iterations as usize;
        let mut runner = ModifiedRunner::default()
            .with_egraph(current_egraph.clone())
            .with_time_limit(config.time_limit)
            .with_iter_limit(current_iter_limit)
            .with_node_limit(current_iter_max_node_limit)  // Gradually increase allowed node count per iteration
            .with_scheduler(BackoffScheduler::default()  
            .with_initial_match_limit(scheduler_initial_match_limit)
            .with_ban_length(scheduler_ban_length));
        runner.roots = current_roots.to_vec();
        runner_result = runner.run(rules);
        report = Some(runner_result.report());  
        let stop_reason = format!("{:?}", runner_result.stop_reason);
        let grammar_check_elapsed = grammar_check_start.elapsed();
        println!("    >> [Info] Syntax rewrite    : {} | after check: {} nodes, {} equivalence classes | stop reason: {}",      
            format!("{:?}", grammar_check_elapsed).yellow(),
            runner_result.egraph.total_number_of_nodes().to_string().purple(),      
            runner_result.egraph.number_of_classes().to_string().purple(),
            stop_reason.dimmed()
        );  
        // -------------------------------------------------------------------------------------------------------
        // -                                              Semantic equivalence check                                            -
        // -------------------------------------------------------------------------------------------------------
        let exact_semantic_check_start = Instant::now();
        {
            // - step1: Generate eqn file with allpo
            let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&runner_result.egraph, &po_mapping, None, None, true).unwrap();
            let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
            let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
            std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  Failed to save saturated.allpo.eqn")?;

            // - step2: Call abc for equivalence class partition file
            let abc_command: String = format!("get_eq_class -R 8196 -C 1000 {dir}/saturated.allpo.eqn {dir}/saturated.txt;", dir = config.work_dir.display());
            let _ = call_abc_external_with_mode_with_command(&abc_command, None);
            let class_map_path = config.work_dir.join("saturated.txt");
            apply_semantic_eqclass(&mut runner_result.egraph, &class_map_path).context("  Failed to read saturated.eqn for semantic check")?;
            current_egraph = runner_result.egraph.clone();
            current_roots = runner_result.roots.clone();
        }
        let exact_semantic_check_elapsed = exact_semantic_check_start.elapsed();
        println!("              -- [Time taken this round] {}", format!("{:?}", exact_semantic_check_elapsed));

        // -------------------------------------------------------------------------------------------------------
        // -                                          Approximate semantic equivalence check                                            -
        // -------------------------------------------------------------------------------------------------------
        let appr_semantic_check_start = Instant::now();
        {
            // - step1: Generate eqn file with allpo
            let union_lac_path = config.work_dir.join("union_lac_cands.txt"); 
            // let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&current_egraph, &po_mapping, Some((&union_lac_path, 10000))).unwrap();
            let (eqn_content, real_po_outorder, all_po_outorder)  = saturated_egraph_to_eqn_with_cycles(&current_egraph, &po_mapping, None, None, true).unwrap();
            let all_po_eqn_content = format!("OUTORDER = {} {};\n{}", real_po_outorder, all_po_outorder, eqn_content);
            let saturated_eqn_path = config.work_dir.join("saturated.allpo.eqn");
            std::fs::write(&saturated_eqn_path, all_po_eqn_content).context("  Failed to save saturated.allpo.eqn")?;

            // - step2: Call abc to perform approximate equivalence class partitioning and read counterexample file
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
            apply_apx_semantic_eqclass(&mut current_egraph, &class_map_path).context("  Failed to read saturated.eqn for semantic check")?;
        }
        let appr_semantic_check_elapsed = appr_semantic_check_start.elapsed();
        println!("              -- [Time taken this round] {}", format!("{:?}", appr_semantic_check_elapsed));

        if current_egraph.total_size() >= real_node_limit {
            println!("{}", "  >> [Info] Node limit reached, stopping semantic equivalence check rewrite loop".yellow());
            break;
        }
        iter_idx += 1;
    }

    // [Statistics] Rewrite time
    let rewrite_time = rewrite_start.elapsed();
    println!("  >> [Statistics] Rewrite time: {}", format!("{:?}", rewrite_time).yellow());
    Ok((SaturatedResult {
        egraph: current_egraph,
        roots: current_roots,
    }, rewrite_time, report.expect("Should have a result after semantic equivalence check")))
}


// -----------------------------------------------------------------
// -                          Extraction phase function                          -
// -----------------------------------------------------------------
/// Helper function: call extractor  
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
/// Helper function: synchronous extraction (for FasterGreedyDagExtractor)  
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
    info!("Starting Extraction phase, using algorithm: {}", config.extract_mode);  

    // 1. Serialize E-graph  
    let (serialized_egraph, root_eclasses, serialize_time) =  
        serialize_egraph_with_costs_fast_json(egraph, roots, config)?;  

    // 2. Execute extraction  
    let (extraction_result, extract_time, synthesis_time) =    
        perform_extraction(config, &serialized_egraph, &root_eclasses)?;

    // 3. Extraction cost  
    let cost = extraction_result.abc_cost.unwrap_or_else(|| {  
        warn!("{}", "ABC cost missing in extraction result, using node count as alternative".yellow());  
        extraction_result.choices.len() as f64  
    });
    println!("{}", format!("  >> [Info] Real cost: {:.2}", cost).blue().bold()); 
    println!("  >> [Statistics] Extraction time: {}", format!("{:?}", extract_time).yellow());
    println!("  >> [Statistics] Synthesis time: {}", format!("{:?}", synthesis_time).yellow());

    // 4. Rebuild E-graph  
    let (extracted_egraph, extracted_roots, rebuild_time) = rebuild_egraph(&extraction_result, &serialized_egraph, &root_eclasses)?;
    // 5. Package time data  
    let timing = ExtractionTiming {  
        serialize: serialize_time,  
        extract: extract_time,  
        synthesis: synthesis_time, 
        rebuild: rebuild_time,  
    };  
      
    Ok((extracted_egraph, extracted_roots, cost, timing))  
}

// Returns Ok(true) for pass (UNSAT), Ok(false) for fail (SAT), Err for error
fn perform_sat_check(config: &IterativeRewriteConfig, abc_read_command: &String) -> Result<bool> {
    // Only enabled in specific modes
    if !(0 <= config.current_mode && config.current_mode <= 2) {
        return Ok(true); // Other modes pass by default
    }

    let miter_cnf_file_path = config.work_dir.join("error_check_miter.cnf");
    let counterexample_temp_path = config.work_dir.join("counterexample_temp.pat");
    let ori_eqn_path = config.work_dir.join("ori.eqn");
    let temp_eqn_path = config.work_dir.join("temp4hamingcheck.eqn");

    // 1. Get PI count
    let num_pi: usize;
    let abc_cmd_stats = format!("read_eqn {}; print_stats;", ori_eqn_path.display());
    match call_abc_external_with_mode_with_command(&abc_cmd_stats, Some("get_num_pi")) {
        Ok((n, _)) => num_pi = n as usize,
        Err(e) => return Err(anyhow::anyhow!("Abc: Failed to get PI count {}", e)),
    }

    // 2. Generate CNF
    // Note: use rewrite_result.v to generate temporary eqn for comparison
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

    // 3. Solve
    // solve_and_save_pattern returns true for SAT (has counterexample/fail), false for UNSAT (success)
    let is_sat = solve_and_save_pattern(&miter_cnf_file_path, &counterexample_temp_path, num_pi).context("SAT solving process failed")?;

    if is_sat {
        println!("{}", "  >> [Info] Hamming distance check failed, found outputs not satisfying constraints".red());
        // Save counterexample
        let counterexamples_path = config.work_dir.join("counterexamples.pat");
        let temp_content = fs::read_to_string(&counterexample_temp_path)
            .context("Failed to read counterexample_temp.pat")?;
        
        let mut file = File::options()
            .create(true)
            .append(true)
            .open(&counterexamples_path)
            .context("Failed to open or create counterexamples.pat")?;
        writeln!(file, "{}", temp_content.trim())?;
        
        // Cleanup temporary counterexample file
        let _ = fs::remove_file(&counterexample_temp_path);
        
        Ok(false) // Check failed
    } else {
        println!("{}", "  >> [Info] Hamming distance check passed, all outputs within limit".green());
        Ok(true) // Check passed
    }
}

// pub fn serialize_egraph_with_costs_fast_json(
//     egraph: &egg::EGraph<Prop, ()>,
//     roots: &[Id],
//     config: &IterativeRewriteConfig,
// ) -> Result<(egraph_serialize::EGraph, Vec<ClassId>, Duration)> {
//     let start_total = Instant::now();
//     use egraph_serialize::*;
//     // --- Phase 1: ID Normalization (Roots Normalization) ---
//     // This part is extremely fast (1µs)，Keep it as is
//     let root_eclasses: Vec<ClassId> = roots
//         .iter()
//         .map(|id| ClassId::from(format!("{}", egraph.find(*id))))
//         .collect();
//     // --- Phase 2 & 3 Fusion: Generate graph and calculate Cost simultaneously ---
//     let mut out = EGraph::default();
//     // 1. Pre-allocate memory (to avoid Map resizing)
//     let total_nodes = egraph.total_number_of_nodes();
//     out.nodes.reserve(total_nodes); 
//     // 2. Collect Class references to avoid par_bridge lock contention
//     let classes: Vec<&egg::EClass<Prop, ()>> = egraph.classes().collect();
//     // 3. Parallel generation of nodes + Cost calculation
//     let all_nodes: Vec<(NodeId, Node)> = classes
//         .par_iter() // Use par_iter (divide & conquer), lock-free, extremely fast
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
//                 // [Key optimization] Calculate Cost directly here!
//                 // Use the generated op_str, no need to match or traverse again
//                 let cost_val = config.cost_agent.get_cost_by_name(&op_str);
//                 // debug test
//                 // println!("Node: {}, Cost: {}", op_str, cost_val);
                
//                 let serialized_node = Node {
//                     op: op_str, 
//                     children,
//                     eclass: class_id_obj.clone(),
//                     cost: Cost::new(cost_val).unwrap(), // Write correct Cost directly
//                 };

//                 (node_key, serialized_node)
//             })
//         })
//         .collect();

//     // 4. Batch insertion
//     for (key, value) in all_nodes {
//         out.nodes.insert(key, value);
//     }

//     // Set roots
//     out.root_eclasses = root_eclasses.clone();
//     let total_duration = start_total.elapsed();
//     println!("  >> [Statistics] Serialization time: {:?}", total_duration);
//     Ok((out, root_eclasses, total_duration))
// }

pub fn serialize_egraph_with_costs_fast_json(
    egraph: &egg::EGraph<Prop, ()>,
    roots: &[Id],
    config: &mut IterativeRewriteConfig,
) -> Result<(egraph_serialize::EGraph, Vec<ClassId>, Duration)> {
    let start_total = Instant::now();
    use egraph_serialize::*;

    // --- Phase 1: ID Normalization (Roots Normalization) ---
    let root_eclasses: Vec<ClassId> = roots
        .iter()
        .map(|id| ClassId::from(format!("{}", egraph.find(*id))))
        .collect();

    // --- Phase 2 & 3 Fusion: Generate graph and calculate Cost simultaneously ---
    let mut out = EGraph::default();

    // 1. Pre-allocate memory
    let total_nodes = egraph.total_number_of_nodes();
    out.nodes.reserve(total_nodes);

    // 2. Collect Class references
    let classes: Vec<&egg::EClass<Prop, ()>> = egraph.classes().collect();

    // 3. Parallel generation of nodes + Cost calculation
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

    // 4. Batch insertion
    for (key, value) in all_nodes {
        out.nodes.insert(key, value);
    }

    // =========================================================================
    // Phase 4: Cross-dimensional mapping Golden Choices (map original nodes to serialized graph)
    // =========================================================================
    for (&old_id, orig_node) in &config.golden_choices {
        // 1. Track the new Class of original nodes after rewriting
        let new_cid = egraph.find(old_id);
        
        // 2. Track the new mappings of each child of original nodes
        let mapped_children: Vec<egg::Id> = orig_node
            .children()
            .iter()
            .map(|c| egraph.find(*c))
            .collect();

        // 3. In the new Class of saturated E-Graph, find the node with exact matching operator and children
        let class = &egraph[new_cid];
        let orig_op_str = orig_node.to_string(); 

        if let Some((i, _)) = class.nodes.iter().enumerate().find(|(_, n)| {
            n.to_string() == orig_op_str && n.children() == mapped_children.as_slice()
        }) {
            // Found! Construct the string according to the NodeId format defined in the map closure above
            let cid_str = new_cid.to_string();
            let nid_str = format!("{}.{}", cid_str, i);
            
            // Save into Serial EGraph structure
            out.golden_choices.insert(ClassId::from(cid_str), NodeId::from(nid_str));
        }
    }


    // don't use begin
    // -------------------- Rebuild OrderedApx based on EggOrderedApx --------------------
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

        //     // Determine specific apx/apx_not nodes by structure in the serialized graph
        //     let apx_node_serial = find_serialized_apx_node(
        //         &out,
        //         &leader_class_serial,
        //         &sub_node_serial,
        //         item.is_negated,
        //     )
        //     .ok_or_else(|| {
        //         anyhow::anyhow!(
        //             "Failed to find the corresponding APX node in serialized egraph: leader_class={}, raw_sub_class={}, sub_node={}, is_negated={}",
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

    // Set roots
    out.root_eclasses = root_eclasses.clone();
    let total_duration = start_total.elapsed();
    println!("  >> [Statistics] Serialization time: {:?}", total_duration);
    Ok((out, root_eclasses, total_duration))
}

/// Select and Execute extraction algorithm based on config  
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
            // 1. Construct approximate synthesis param package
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

            // 2. Pass to Extractor
            let extractor: Arc<dyn Extractor + Send + Sync> = Arc::new(      
                FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(      
                    FasterBottomUpExtractorRandomIncremental,      
                    config.work_dir.clone(),      
                    Some(sasimi_cfg), // Pass the param package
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
              
            // Pass structured data  
            let synthesis_duration = perform_synthesis_task(  
                &mut extraction_result,   
                config,   
                serialized_egraph  // Pass structured data instead of strings  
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
            // Print extract_duration
            let synthesis_duration = perform_synthesis_task(  
                &mut extraction_result,   
                config,   
                serialized_egraph  // Pass structured data  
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
            // 1. Configure SA parameters (use defaults or read from config)
            let sa_params = SAParams {
                ..Default::default()
            };
            // 2. Initialize extractor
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
            // Print extract_duration
            let synthesis_duration = perform_synthesis_task(  
                &mut extraction_result,   
                config,   
                serialized_egraph  // Pass structured data  
            )?;  
  
            (extraction_result, extract_duration, synthesis_duration)    
        }  
        _ => {    
            return Err(anyhow::anyhow!("Unsupported extraction mode: {}", config.extract_mode));    
        }    
    };    

    Ok((result, extract_time, synthesis_time))  
}

fn perform_synthesis_task(  
    extraction_result: &mut ExtractionResult,   
    config: &IterativeRewriteConfig,                         
    serialized_egraph: &egraph_serialize::EGraph,  // Receive structured data  
) -> Result<Duration> {  
    let build_eqn_start = Instant::now();  
    // -------------  Delete old rewrite_result.v and rewrite_result.eqn files (if exist)
    let old_v_path = config.work_dir.join("rewrite_result.v");  
    if old_v_path.exists() {  
        std::fs::remove_file(&old_v_path)?;  
    }
    let old_eqn_path = config.work_dir.join("rewrite_result.eqn");  
    if old_eqn_path.exists() {  
        std::fs::remove_file(&old_eqn_path)?;  
    }

    // ------------- Build the Extracted Egraph to eqn conversion pipeline
    let mut example_eqn_path = config.work_dir.join("circuit0_opt.eqn");  
    // Subgraph rewriting needs to reference original subgraph eqn
    if config.use_subgraph{
        example_eqn_path = config.work_dir.join("subgraphs").join("subgraph_0.eqn");  
    }
    let prefix_path = example_eqn_path  
        .to_str()  
        .ok_or_else(|| anyhow::anyhow!("Invalid path for circuit0_opt.eqn"))?;  
    
    // Set is_large to true if extraction_result exceeds a certain size
    let pipeline_out = build_eqns_pipeline_light(  
        vec![extraction_result.clone()],  
        serialized_egraph,  // Pass structured data  
        prefix_path,  
        true,  
        false,  
    ).map_err(|e| anyhow::anyhow!(e))?;  
    let (_, eqn_content) = pipeline_out  
            .first()  
            .ok_or_else(|| anyhow::anyhow!("Pipeline output is empty"))?;  
    let build_eqn_duration = build_eqn_start.elapsed();
    // println!("  >> [Statistics] Build EQN time: {}", format!("{:?}", build_eqn_duration).yellow());
    
    // ------------- Execute resynthesis flow of Extracted Egraph
    let synthesis_start = Instant::now();  
    let example_eqn_path = config.work_dir.join("rewrite_result.eqn");  
    let _ = std::fs::write(&example_eqn_path, eqn_content);  
    // Call different ABC external functions based on rewrite_mode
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
        // If v_file exists, copy its content to rewrite_result.v  
        if !v_file.is_empty() {
            let v_path = config.work_dir.join("rewrite_result.v");  
            std::fs::copy(&v_file, &v_path)?;
        }
        extraction_result.abc_cost = Some(abc_metric as f64);  
        extraction_result.best_eqn = Some(eqn_content.clone());  
    }  
  
    Ok(synthesis_start.elapsed())  
}

