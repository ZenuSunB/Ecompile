// Module for extraction-related functionality
mod extract;

// Re-export the contents of the `extract` module
pub use extract::*;

// Import necessary dependencies
// use egraph_serialize::EGraph;
// use egraph_serialize::ClassId;
use crate::cost_conversion::*;
use crate::extract::circuit_conversion::process_circuit_conversion;
use crate::faster_bottom_up::run_random_based_extraction;
use crate::faster_bottom_up::FasterBottomUpExtractorRandom;
use crate::faster_bottom_up::FasterBottomUpExtractorRandomIncremental;
use crate::faster_bottom_up::FasterBottomUpFastSimulatedAnnealingExtractorParallel;
use crate::faster_greedy_dag::FasterGreedyDagExtractor;
use crate::fastest_delay_greedy::FastestDelayGreedyExtractor;
use crate::fastest_delay_greedy_constrain::PrefixConstrainedFastestDelayGreedyExtractor;
use crate::fastest_slewdelay_greedy::FastestInteractionSA;


use anyhow::Context;
use egraph_serialize::*;
use im_rc::iter;
use indexmap::IndexMap;
use ordered_float::NotNan;
use rayon::ThreadPool;
use rayon::ThreadPoolBuilder;
use serde_json::to_string_pretty;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
// Define a type alias for the cost value
pub type Cost = NotNan<f64>;

// Define a constant for infinity cost
pub const INFINITY: Cost = unsafe { NotNan::new_unchecked(std::f64::INFINITY) };

pub mod vectorservice {
    tonic::include_proto!("vectorservice");
}

// Function to get the fast extractors
// Returns: An `IndexMap` mapping extractor names to their corresponding `Extractor` implementations
fn get_fast_extractors(work_dir: PathBuf) -> IndexMap<&'static str, Box<dyn Extractor>> {
    [
        (
            "random-sim-ann-based-faster-bottom-up-fast-par",
            FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(
                FasterBottomUpExtractorRandomIncremental {}, // ← 这里换成你想要的底层算法
                work_dir,                                    // 传入工作目录
                None, // <--- 加上这一行，表示不提供 SASIMI 配置
                3407,
            )
            .boxed(),
        ),
        (
            "random-based-faster-bottom-up",
            extract::faster_bottom_up::FasterBottomUpExtractorRandom.boxed(),
        ),
        (
            "faster-bottom-up",
            extract::faster_greedy_dag::FasterGreedyDagExtractor.boxed(),
        ),
        (
            "fastest-greedy-delay",
            extract::fastest_delay_greedy::FastestDelayGreedyExtractor.boxed(),
        ),
    ]
    .into_iter()
    .enumerate()
    //.filter(|(index, _)| *index == 1)
    .map(|(_, item)| item)
    .collect()
}

// Function to get the extractor name from the command-line arguments
// Input: A mutable reference to the `pico_args::Arguments` instance
// Returns: The extractor name as a `String`, defaulting to "bottom-up" if not provided
fn get_extractor_name(args: &mut pico_args::Arguments) -> String {
    args.opt_value_from_str("--extractor")
        .unwrap()
        .unwrap_or_else(|| "faster-bottom-up".into())
}

// Function to print the extractor names
// Input: A reference to the `IndexMap` of extractors
fn print_extractor_names(extractors: &IndexMap<&str, Box<dyn Extractor>>) {
    for name in extractors.keys() {
        println!("{}", name);
    }
}

fn get_total_iters(args: &mut pico_args::Arguments) -> usize {  
    args.opt_value_from_str("--total-iters")  
        .unwrap()  
        .unwrap_or_else(|| 6)  // 默认值为6  
}

// Function to get randomized extractors
fn get_random_sampling_settings(args: &mut pico_args::Arguments) -> (u32, f64) {
    let num_samples = args
        .opt_value_from_str("--num-samples")
        .unwrap()
        .unwrap_or_else(|| 30);
    let random_prob = args
        .opt_value_from_str("--random-prob")
        .unwrap()
        .unwrap_or_else(|| 0.1);
    (num_samples, random_prob)
}

// Function to get the cost function from the command-line arguments
// Input: A mutable reference to the `pico_args::Arguments` instance
// Returns: The cost function as a `String`, defaulting to "node_depth_cost" if not provided
fn get_cost_function(args: &mut pico_args::Arguments) -> String {
    args.opt_value_from_str("--cost-function")
        .unwrap()
        .unwrap_or_else(|| "node_depth_cost".into())
}

// Function to get the output filename from the command-line arguments
// Input: A mutable reference to the `pico_args::Arguments` instance
// Returns: The output filename as a `PathBuf`, defaulting to "out.json" if not provided
fn get_output_filename(args: &mut pico_args::Arguments) -> PathBuf {
    args.opt_value_from_str("--out")
        .unwrap()
        .unwrap_or_else(|| "out.json".into())
}

// Function to get the input filename from the command-line arguments
// Input: A mutable reference to the `pico_args::Arguments` instance
// Returns: The input filename as a `String`
fn get_input_filename(args: &mut pico_args::Arguments) -> String {
    args.free_from_str().unwrap()
}

// Function to modify a filename by replacing a prefix
// Input:
//   - `filename`: The original filename
//   - `old_prefix`: The prefix to replace
//   - `new_prefix`: The new prefix to use
// Returns: The modified filename as a `String`
fn modify_filename(filename: &str, old_prefix: &str, new_prefix: &str) -> String {
    filename.replacen(old_prefix, new_prefix, 1)
}

// Function to parse an e-graph from a JSON file
// Input: The filename of the JSON file
// Returns: The parsed `EGraph` instance
fn parse_egraph(filename: &str) -> EGraph {
    EGraph::from_json_file(filename)
        .with_context(|| format!("Failed to parse {filename}"))
        .unwrap()
}

// Function to get the extractor based on the extractor name
// Input:
//   - `extractors`: A reference to the `IndexMap` of extractors
//   - `extractor_name`: The name of the extractor to retrieve
// Returns: A reference to the `Box<dyn Extractor>` corresponding to the extractor name
fn get_extractor<'a>(
    extractors: &'a IndexMap<&str, Box<dyn Extractor>>,
    extractor_name: &str,
) -> &'a Box<dyn Extractor> {
    // print all extractors
    println!("Available extractors:");
    for name in extractors.keys() {
        println!("{}", name);
    }
    println!("Your chosen extractor: {}", extractor_name);
    extractors
        .get(extractor_name)
        .with_context(|| format!("Unknown extractor: {extractor_name}"))
        .unwrap()
}

// Function to format a modified filename with the extractor name
// Input:
//   - `modified_filename`: The modified filename
//   - `extractor_name`: The name of the extractor
// Returns: The formatted filename as a `String`
fn format_modified_name(modified_filename: &Path, extractor_name: &str) -> String {
    format!(
        "{}_{}.json",
        &modified_filename.to_str().unwrap()[..modified_filename.to_str().unwrap().len() - 5],
        extractor_name,
    )
}

// Function to extract the result using the selected extractor
// Input:
//   - `extractor`: A reference to the `Box<dyn Extractor>` representing the extractor
//   - `egraph`: A reference to the `EGraph` instance
//   - `root_eclasses`: A reference to the root e-classes
//   - `cost_function`: The cost function to use
// Returns: The `ExtractionResult` obtained from the extraction process
fn extract_result(
    extractor: &Box<dyn Extractor>,
    egraph: &EGraph,
    root_eclasses: &[ClassId],
    cost_function: &str,
) -> ExtractionResult {
    extractor.extract(egraph, root_eclasses, cost_function, 0.0) // 0.0 here prohibits randomness
}

fn extract_result_par(
    extractor: &Arc<dyn Extractor + Send + Sync>,
    egraph: &EGraph,
    root_eclasses: &[ClassId],
    cost_function: &str,
    random_prob: f64,
    num_samples: u32,
    total_iters: usize, 
    sat_json: &str,  // 直接传入，不从文件读取  
    eqn_path: &str,  // 保留用于 prefix mapping  
) -> ExtractionResult {
    extractor.extract_par(
        egraph,
        root_eclasses,
        cost_function,
        random_prob,
        num_samples,
        total_iters,  
        eqn_path, 
    ) // 0.0 here prohibits randomness
}
// Function to print the DAG cost
// Input: The DAG cost as a `Cost` value
fn print_dag_cost(dag_cost: Cost) {
    print!("-------------------------------------------\n");
    print!("dag cost: {}\n", dag_cost);
    print!("-------------------------------------------\n");
}

// Function to write a JSON result to a file
// Input:
//   - `filename`: The filename to write the JSON result to
//   - `data`: A reference to the data to serialize and write as JSON
fn write_json_result<T: serde::Serialize>(filename: &str, data: &T) {
    let json_result = to_string_pretty(data).unwrap();
    //let _ = fs::create_dir_all("out_json");
    let __ = fs::write(filename, json_result);
}

// Function to log the result
// Input:
//   - `filename`: The filename associated with the result
//   - `extractor_name`: The name of the extractor used
//   - `dag_cost`: The DAG cost
//   - `us`: The elapsed time in microseconds
fn log_result(filename: &str, extractor_name: &str, dag_cost: Cost, us: u128) {
    log::info!("{filename:40}\t{extractor_name:10}\t{dag_cost:5}\t{us:5}");
}

// Function to write the result to the output file
// Input:
//   - `out_file`: A mutable reference to the output file
//   - `filename`: The filename associated with the result
//   - `modified_name1`: The modified filename
//   - `extractor_name`: The name of the extractor used
//   - `dag_cost`: The DAG cost
//   - `us`: The elapsed time in microseconds
fn write_output_file(
    out_file: &mut File,
    filename: &str,
    modified_name1: &str,
    extractor_name: &str,
    dag_cost: Cost,
    us: u128,
) {
    writeln!(
        out_file,
        r#"{{ 
    "name": "{filename}",
    "md_name": "{modified_name1}",
    "extractor": "{extractor_name}", 
    "dag": {dag_cost}, 
    "micros": {us}
}}"#
    )
    .unwrap();
}

fn get_iteration(args: &mut pico_args::Arguments) -> u32 {
    args.opt_value_from_str("--iteration")
        .unwrap()
        .unwrap_or_else(|| 1)
}

// Main function
fn main() {
    // Initialize the logger
    env_logger::init();

    // Parse command-line arguments
    let mut args = pico_args::Arguments::from_env();

    // 设置工作区路径
    let work_dir = args
        .opt_value_from_str::<_, PathBuf>("--work-dir")
        .unwrap()
        .unwrap_or_else(|| PathBuf::from("."));
    // Get the fast extractors
    let extractors = get_fast_extractors(work_dir.clone());

    // Get the extractor name from the arguments
    let extractor_name = get_extractor_name(&mut args);
    if extractor_name == "print" {
        // Print the extractor names and exit
        print_extractor_names(&extractors);
        return;
    }

    // Get the cost function from the arguments
    let cost_function = get_cost_function(&mut args);
    // Get the output filename from the arguments
    let out_filename = get_output_filename(&mut args);
    // Get the input filename from the arguments
    let filename = get_input_filename(&mut args);

    // Modify the filename for JSON output
    // 修改路径计算:
    let modified_filename_for_tree_cost = work_dir
        .join("out_json")
        .join(Path::new(&filename).file_name().unwrap());
    let modified_filename_for_dag_cost = work_dir
        .join("out_dag_json")
        .join(Path::new(&filename).file_name().unwrap());

    // 确保输出目录存在
    fs::create_dir_all(work_dir.join("out_json"));
    fs::create_dir_all(work_dir.join("out_dag_json"));

    let (num_samples, random_prob) = get_random_sampling_settings(&mut args);
    let total_iters = get_total_iters(&mut args);  // 新增
    // Check for any remaining arguments
    let rest = args.finish();
    if !rest.is_empty() {
        panic!("Unknown arguments: {:?}", rest);
    }

    // Create the output file
    let mut out_file = std::fs::File::create(out_filename.clone()).unwrap();

    // Parse the e-graph from the input file
    let egraph = parse_egraph(&filename);

    // visulize the egraph
    // egraph.to_dot_file("egraph_saturated.dot").unwrap();

    // Get the extractor based on the extractor name
    let extractor = get_extractor(&extractors, &extractor_name);

    // Format the modified filename with the extractor name
    let modified_name_for_tree_cost =
        format_modified_name(&modified_filename_for_tree_cost, &extractor_name);
    let modified_name_for_dag_cost =
        format_modified_name(&modified_filename_for_dag_cost, &extractor_name);

    // Record the start time
    let start_time = std::time::Instant::now();

    // if the extractor is not random
    if extractor_name == "random-based-faster-bottom-up" {
        let extractor: Arc<dyn Extractor + Send + Sync> = Arc::new(FasterBottomUpExtractorRandom);
        let cost_function: Arc<str> = Arc::from(cost_function);
        println!(
            "Running extract_result_par with random_prob: {}, num_samples: {}",
            random_prob, num_samples
        );
        run_random_based_extraction(
            extractor,
            Arc::new(egraph.clone()),
            Arc::from(egraph.root_eclasses.clone()),
            cost_function,
            random_prob,
            num_samples,
            &modified_name_for_dag_cost,
            3407,
        );
    } else if extractor_name == "random-sim-ann-based-faster-bottom-up-fast-par" {
        println!(
            "Running extract_result_par with random_prob: {}, num_samples: {}",
            random_prob, num_samples
        );
        let extractor: Arc<dyn Extractor + Send + Sync> =
            Arc::new(FasterBottomUpFastSimulatedAnnealingExtractorParallel::new(
                FasterBottomUpExtractorRandomIncremental,
                work_dir.clone(),
                None, // <--- 不提供 SASIMI 配置
                3407,
            ));
        let cost_function: Arc<str> = Arc::from(cost_function);

        let sat_path_buf = work_dir.join("input/rewritten_egraph_with_weight_cost_serd.json");
        let sat_path = sat_path_buf.to_str().unwrap();
        let sat_json = std::fs::read_to_string(sat_path).expect("read sat graph");

        let eqn_path_buf = work_dir.join("../e-rewriter/circuit0_opt.eqn");
        let eqn_path = eqn_path_buf.to_str().unwrap();

        let tree_cost_extraction_result = extract_result_par(
            &extractor,
            &egraph,
            &egraph.root_eclasses,
            &cost_function,
            random_prob,
            num_samples,
            total_iters, 
            &sat_json,
            eqn_path,
        );
        let us = start_time.elapsed().as_micros();
        // translate best result to .eqn file, and save to work_dir
        // let sat_path = work_dir.join("input/rewritten_egraph_with_weight_cost_serd.json");
        // let sat_json = std::fs::read_to_string(sat_path).expect("read sat graph");
        // let prefix_mapping_path_buf = work_dir.join("../e-rewriter/circuit0_opt.eqn");
        // let prefix_mapping_path = prefix_mapping_path_buf.to_str().expect("Invalid path");
        // match process_circuit_conversion(
        //     &tree_cost_extraction_result,
        //     &sat_json,
        //     prefix_mapping_path,
        //     false,
        // ) {
        //     Ok(eqn_content) => {
        //         let output_path = work_dir.join("rewrite_result.eqn");
        //         if let Err(e) = std::fs::write(&output_path, eqn_content) {
        //             eprintln!("Failed to write .eqn file: {}", e);
        //         } else {
        //             println!("✓ Best .eqn file saved to: {}", output_path.display());
        //         }
        //     }
        //     Err(e) => {
        //         eprintln!("Failed to generate .eqn content: {}", e);
        //     }
        // }
    } else if extractor_name == "faster-bottom-up" || extractor_name == "fastest-greedy-delay" {
        let mut tree_cost_extraction_result =
            extract_result(extractor, &egraph, &egraph.root_eclasses, &cost_function);

        let us = start_time.elapsed().as_micros();

        let cycles = tree_cost_extraction_result.find_cycles(&egraph, &egraph.root_eclasses);
        println!("Cycles: {:?}", cycles);
        assert!(cycles.is_empty());

        let (dag_cost, dag_cost_extraction_result) = tree_cost_extraction_result
            .calculate_dag_cost_with_extraction_result(&egraph, &egraph.root_eclasses);
        print_dag_cost(dag_cost);

        write_json_result(&modified_name_for_tree_cost, &tree_cost_extraction_result);
        write_json_result(&modified_name_for_dag_cost, &dag_cost_extraction_result);
        tree_cost_extraction_result.dag_cost_json = Some(  
            serde_json::to_string_pretty(&dag_cost_extraction_result).unwrap()  
        );  

        // 电路转换
        let sat_path = work_dir.join("input/rewritten_egraph_with_weight_cost_serd.json");
        let sat_json = std::fs::read_to_string(sat_path).expect("read sat graph");
        let prefix_mapping_path_buf = work_dir.join("../e-rewriter/circuit0_opt.eqn");
        let prefix_mapping_path = prefix_mapping_path_buf.to_str().expect("Invalid path");
        match process_circuit_conversion(
            &tree_cost_extraction_result,
            &sat_json,
            prefix_mapping_path,
            false,
        ) {
            Ok(eqn_content) => {
                let output_path = work_dir.join("rewrite_result.eqn");
                if let Err(e) = std::fs::write(&output_path, eqn_content) {
                    eprintln!("Failed to write .eqn file: {}", e);
                } else {
                    println!("✓ Best .eqn file saved to: {}", output_path.display());
                }
            }
            Err(e) => {
                eprintln!("Failed to generate .eqn content: {}", e);
            }
        }

        // 日志记录
        log_result(&filename, &extractor_name, dag_cost, us);
        write_output_file(
            &mut out_file,
            &filename,
            &modified_name_for_dag_cost,
            &extractor_name,
            dag_cost,
            us,
        );

        // 时间统计
        println!(
            "Time consumption of tree-based extraction: {} seconds",
            us as f64 / 1000000.0
        );
    } else {
        let tree_cost_extraction_result =
            extract_result(extractor, &egraph, &egraph.root_eclasses, &cost_function);

        // Calculate the elapsed time in microseconds
        let us = start_time.elapsed().as_micros();

        // print cycles if any
        let cycles = tree_cost_extraction_result.find_cycles(&egraph, &egraph.root_eclasses);
        println!("Cycles: {:?}", cycles);
        assert!(cycles.is_empty());

        // Calculate the DAG cost and the DAG cost with extraction result
        let (dag_cost, dag_cost_extraction_result) = tree_cost_extraction_result
            .calculate_dag_cost_with_extraction_result(&egraph, &egraph.root_eclasses);
        print_dag_cost(dag_cost);

        // Write the JSON result to files
        write_json_result(&modified_name_for_tree_cost, &tree_cost_extraction_result);
        write_json_result(&modified_name_for_dag_cost, &dag_cost_extraction_result);

        // translate rewrite result to .eqn file, and save to work_dir
        // let sat_path = work_dir.join("input/rewritten_egraph_with_weight_cost_serd.json");
        // let sat_json = std::fs::read_to_string(sat_path).expect("read sat graph");
        // let prefix_mapping_path_buf = work_dir.join("../e-rewriter/circuit0_opt.eqn");
        // let prefix_mapping_path = prefix_mapping_path_buf.to_str().expect("Invalid path");
        // match process_circuit_conversion(
        //     &tree_cost_extraction_result,
        //     &sat_json,
        //     prefix_mapping_path,
        //     false,
        // ) {
        //     Ok(eqn_content) => {
        //         let output_path = work_dir.join("best_result.eqn");
        //         if let Err(e) = std::fs::write(&output_path, eqn_content) {
        //             eprintln!("Failed to write .eqn file: {}", e);
        //         } else {
        //             println!("✓ Best .eqn file saved to: {}", output_path.display());
        //         }
        //     }
        //     Err(e) => {
        //         eprintln!("Failed to generate .eqn content: {}", e);
        //     }
        // }
        // Log the result
        log_result(&filename, &extractor_name, dag_cost, us);
        write_output_file(
            &mut out_file,
            &filename,
            &modified_name_for_dag_cost,
            &extractor_name,
            dag_cost,
            us,
        );

        // print time consumption of tree-based extraction as seconds
        println!(
            "Time consumption of tree-based extraction: {} seconds",
            us as f64 / 1000000.0
        );
    }
}
