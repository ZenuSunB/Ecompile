use crate::extract::circuit_conversion::build_eqns_pipeline;
use crate::extract::circuit_conversion::build_eqns_pipeline_light;
use crate::extract::circuit_conversion::process_circuit_conversion;
use crate::extract::faster_bottom_up::VERILOG_COUNTER;
use crate::extract::lib::Abc;
use crate::extract::ExtractionResult;
use rayon::iter::IndexedParallelIterator;
use rayon::iter::IntoParallelIterator;
use rayon::iter::ParallelIterator;
use regex::Regex;
use serde::ser::StdError;
use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use tempfile::NamedTempFile;
///          cost
// 1. 保留原来的函数名，作为对外接口 (Wrapper)
// 这样旧的代码调用不需要任何修改
pub fn call_abc_external(
    eqn: &str,
    work_dir: PathBuf,
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    //在这里传入默认参数 "delay"
    call_abc_external_with_mode(eqn, work_dir, "delay")
}

pub fn call_abc_external_area(
    eqn: &str,
    work_dir: PathBuf,
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    //在这里传入默认参数 "area"
    call_abc_external_with_mode(eqn, work_dir, "area")
}

pub fn call_abc_external_delay(
    eqn: &str,
    work_dir: PathBuf,
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    //在这里传入默认参数 "delay"
    call_abc_external_with_mode(eqn, work_dir, "delay")
}

// 2. 将核心逻辑移动到这个新函数中，它接受 mode 参数
pub fn call_abc_external_with_mode(
    eqn: &str,
    _work_dir: PathBuf, // 注意：如果这个参数没用到，可以考虑去掉，或者在这个函数里用 _work_dir 忽略警告
    mode: &str,         // 新增参数
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    // 1. EQN 文件写入 /dev/shm
    let mut file = NamedTempFile::new_in("/dev/shm")?;
    file.write_all(eqn.as_bytes())?;
    let path = file.path();

    // 2. Verilog 文件也写入 /dev/shm
    // 注意：假设 VERILOG_COUNTER 是全局静态变量，需要在外部定义
    let idx = VERILOG_COUNTER.fetch_add(1, Ordering::SeqCst);
    let vout = PathBuf::from("/dev/shm").join(format!("tmp_{idx}.v"));

    // 3. ABC 脚本构建 (修复了作用域问题)
    let script = if mode == "delay" {
        format!(
            // "read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl; read_eqn {p}; &get -n; &st; &dch; &nf; &put; topo; buffer; upsize; dnsize; stime; write {v}",
            "read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl; read_eqn {p}; &get -n; &st; &dch; &nf; &put; topo; stime; write {v}",
            p = path.display(),
            v = vout.display(),
        )
    } else {
        format!(
            "read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl; read_eqn {p}; &get -n; &st; &dch; &nf -a; &put; topo; upsize; dnsize; stime; write {v}",
            p = path.display(),
            v = vout.display(),
        )
    };

    /* 3-4. 运行abc和解析延迟 */
    let out = Command::new("abc")
        .args(["-c", &script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!("abc exited with {}", out.status).into());
    }
    if mode == "delay" {
        match parse_delay_external(&stdout) {
            Some(ps) => Ok((ps, vout.to_string_lossy().to_string())),
            None => Err("failed to parse delay".into()),
        }
    } else {
        match parse_area_external(&stdout) {
            Some(area) => Ok((area, vout.to_string_lossy().to_string())),
            None => Err("failed to parse area".into()),
        }
    }
}

pub fn call_abc_external_with_mode_with_command(
    command: &str,      // abc综合算子
    mode: Option<&str>, // 修正：添加 & 符号
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    // 1. ABC 脚本构建
    let script = format!(
        "read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl; {cmd};",
        cmd = command,
    );

    // 2. 运行abc
    let out = Command::new("abc")
        .args(["-c", &script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!("abc exited with {}", out.status).into());
    }

    // 3. 根据 mode 决定是否提取指标
    match mode {
        Some("node_depth_cost") => match parse_delay_external(&stdout) {
            Some(ps) => Ok((ps, String::new())),
            None => Err("failed to parse delay".into()),
        },
        Some("node_sum_cost") => match parse_area_external(&stdout) {
            Some(area) => Ok((area, String::new())),
            None => Err("failed to parse area".into()),
        },
        Some("critic_po") => match parse_critic_po(&stdout) {
            Some(critic_po) => Ok((0.0, critic_po)),
            None => Err("failed to parse critical paths endpoint".into()),
        },
        Some("cec_check") => match parse_cec_check(&stdout) {
            Some(cec_res) => Ok((0.0, cec_res)),
            None => Err("failed to parse cec check".into()),
        },
        Some("get_aig_depth") => match parse_depth_check(&stdout) {
            Some(depth_res) => Ok((0.0, depth_res)),
            None => Err("failed to parse depth check".into()),
        },
        Some("get_critic_sp_ep") => match parse_critic_sp_ep(&stdout) {
            Some(critic_sp_ep) => Ok((0.0, critic_sp_ep)),
            None => Err("failed to parse critical paths startpoint and endpoint".into()),
        },
        _ => {
            // mode 为 None 或其他值时，不提取指标
            Ok((0.0, String::new()))
        }
    }
}


pub fn call_abc(eqn_content: &str) -> Result<f32, Box<dyn std::error::Error>> {
    let mut temp_file = NamedTempFile::new()?;
    temp_file.write_all(eqn_content.as_bytes())?;
    let temp_path = temp_file.path().to_str().unwrap();

    let mut abc = Abc::new();

    //println!("Reading equation file...");
    abc.execute_command(&format!("read_eqn {}", temp_path));
    //println!("Reading library...");
    abc.execute_command(&format!(
        "read_lib /data1/home/sunbin/workspace/E-Graph-Syn/E-Syn-2-SA/abc/asap7_clean.lib"
    ));
    //println!("Performing structural hashing...");
    abc.execute_command(&format!("strash"));
    //println!("Performing dump the edgelist...");

    //~~~~~~~~~~~test maping

    //abc.execute_command(&format!("&get; &edgelist  -F src/extract/tmp/opt_1.el -f src/extract/tmp/opt-feats.csv -c src/extract/tmp/opt_1.json; &put"));
    //abc.execute_command(&format!("dch"));

    //println!("Performing technology mapping...");
    abc.execute_command(&format!("map"));
    //println!("Performing post-processing...(topo; gate sizing)");
    abc.execute_command(&format!("topo"));
    abc.execute_command(&format!("upsize"));
    abc.execute_command(&format!("dnsize"));

    //println!("Executing stime command...");
    let stime_output = abc.execute_command_with_output(&format!("stime -d"));

    if let Some(delay) = parse_delay(&stime_output) {
        let delay_ns = delay / 1000.0;
        //println!("Delay in nanoseconds: {} ns", delay_ns);
        Ok(delay)
    } else {
        Err("Failed to parse delay value".into())
    }
}
pub fn parse_delay(output: &str) -> Option<f32> {
    for line in output.lines() {
        if line.contains("Delay") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                return parts[1].parse::<f32>().ok();
            }
        }
    }
    None
}

pub fn parse_delay_external(text: &str) -> Option<f32> {
    for line in text.lines() {
        if let Some(pos) = line.find("Delay =") {
            // 找到 "Delay =" 后，从该位置截取字符串
            let remaining = &line[pos + "Delay =".len()..];
            // 按空格分割，取第一个数字
            if let Some(value_str) = remaining.split_whitespace().next() {
                // 尝试将数字字符串解析为 f32
                if let Ok(value) = value_str.parse::<f32>() {
                    return Some(value);
                }
            }
        }
    }
    None
}

pub fn parse_area_external(text: &str) -> Option<f32> {
    let re = Regex::new(r"Area\s*=\s*([0-9,.]+)").ok()?;
    if let Some(caps) = re.captures(text) {
        if let Some(num_str) = caps.get(1) {
            let cleaned = num_str.as_str().replace(',', ".");
            return cleaned.parse::<f32>().ok();
        }
    }
    None
}


pub fn  parse_depth_check(text: &str) -> Option<String> {
    // 从 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/Adders/01-adder: i/o =    3/    2  lat =    0  and =      8  lev =  4 
    // 中捕获 lev =  后的数字
    let re = Regex::new(r"lev\s*=\s*(\d+)").ok()?;
    if let Some(caps) = re.captures(text) {
        if let Some(num_str) = caps.get(1) {
            return Some(num_str.as_str().to_string());
        }
    }
    None
}

pub fn parse_critic_po(text: &str) -> Option<String> {
    // 这里的正则匹配整行关键信息：
    // Critical paths endpoint PO   -> 固定前缀
    // \s+\d+                       -> 空格 + ID (如 257)
    // \(.*?\)                      -> (信号名)，非贪婪匹配
    // :\s+                         -> 冒号 + 空格
    // [\d\.]+                      -> 延迟数值 (如 140693.58)
    // \s+\w+                       -> 单位 (如 ps)
    //修改这个，匹配Critical paths endpoint PO [后面任意] 对应的行和后面的字符
    // let re = Regex::new(r"Critical paths endpoint PO\s+\d+\(.*\):\s+[\d\.]+\s+\w+").unwrap();
    let re = Regex::new(r"Critical paths endpoint PO.*").ok()?;
    // find_iter 会返回所有匹配到的子串 (Match对象)
    let matches: Vec<&str> = re
        .find_iter(text)
        .map(|m| m.as_str()) // 获取匹配到的整行文本
        .collect();

    if matches.is_empty() {
        None
    } else {
        // 将所有找到的行用换行符拼接，方便打印
        Some(matches.join("\n"))
    }
}

pub fn parse_cec_check(text: &str) -> Option<String> {
    // 这里的正则匹配是否存在equivalent关键字, 如果有，返回Yes；否则返回No
    let re = Regex::new(r"equivalent").ok()?;
    if re.is_match(text) {
        Some("Yes".to_string())
    } else {
        Some("No".to_string())
    }
}

pub fn parse_critic_sp_ep(text: &str) -> Option<String> {
    // Start-point = pi131.  End-point = po088.
    let re = Regex::new(r"Start-point\s*=\s*(\S+)\.\s*End-point\s*=\s*(\S+)\.").ok()?;
    if let Some(caps) = re.captures(text) {
        if let (Some(start), Some(end)) = (caps.get(1), caps.get(2)) {
            return Some(format!(
                "{},{}",
                start.as_str(),
                end.as_str()
            ));
        }
    }
    None
}


pub fn call_abc_ml(eqn_content: &str) -> Result<(), Box<dyn Error>> {
    let mut temp_file = NamedTempFile::new()?;
    temp_file.write_all(eqn_content.as_bytes())?;
    let temp_path = temp_file.path().to_str().unwrap();

    let mut abc = Abc::new();

    // Execute commands
    abc.execute_command(&format!("read_eqn {}", temp_path));
    //abc.execute_command(&format!("read_lib /data1/home/sunbin/workspace/E-Graph-Syn/E-Syn-2-SA/abc/asap7_clean.lib"));
    abc.execute_command("strash");

    // Perform mapping and extract data
    abc.execute_command("&get; &edgelist -F src/extract/tmp/opt_1.el -f src/extract/tmp/opt-feats.csv -c src/extract/tmp/opt_1.json; &put");

    Ok(())
}

pub fn calculate_abc_cost_or_dump(
    result: &ExtractionResult,
    saturated_graph_json: &str,
    prefix_mapping_path: &str,
    dump_to_file: bool,
) -> f64 {
    let eqn_content = match process_circuit_conversion(
        result,
        saturated_graph_json,
        prefix_mapping_path,
        false,
    ) {
        Ok(content) => content,
        Err(e) => {
            eprintln!("Error in circuit conversion: {}", e);
            return f64::INFINITY;
        }
    };
    // dump file mode
    if dump_to_file {
        if let Err(e) = std::fs::write("src/extract/tmp/output.eqn", &eqn_content) {
            eprintln!("Error writing to file: {}", e);
            // Handle the error appropriately
        }
        return f64::INFINITY;
    // abc cost calculation mode
    } else {
        match call_abc(&eqn_content) {
            Ok(delay) => delay as f64,
            Err(e) => {
                eprintln!("Error in ABC processing: {}", e);
                f64::INFINITY
            }
        }
    }
}

pub fn calculate_abc_costs_parallel(
    mut results: Vec<ExtractionResult>,
    saturated_graph_json: &str,
    prefix_mapping_path: &str,
    dump_to_file: bool,
    init: bool,
    work_dir: PathBuf, // 新增参数
) -> Result<(ExtractionResult, String, f64), String> {
    // 1. 先跑四段流水线，得到每个 ExtractionResult 的 (final_json, eqn)
    let pipeline_out = build_eqns_pipeline(
        results.clone(), // 需要 .clone()；若 ExtractionResult 不大可直接派生 Clone
        saturated_graph_json,
        prefix_mapping_path,
        false, // is_large
        false, // dump_intermediate
    )?; // Vec<(final_json, eqn)>

    // 2. 与原 ExtractionResult 一一对应，再并行调用 ABC
    let cost_results: Vec<Result<(ExtractionResult, String, f64), String>> = results
        .into_par_iter()
        .zip(pipeline_out.into_par_iter()) // 保证索引一致
        .enumerate()
        .map(
            |(idx, (extraction, (final_json, eqn_content))): (
                usize,
                (ExtractionResult, (String, String)),
            )| {
                // —— dump eqn （可选）——
                // if dump_to_file {
                //     let path = format!("src/extract/tmp/output_{idx}.eqn");
                //     std::fs::write(&path, &eqn_content)
                //         .map_err(|e| format!("File write error: {e}"))?;
                //     return Ok((extraction, final_json, f64::INFINITY));
                // }

                // —— 调 ABC —— //
                let (delay_ps, _v_file) =
                    call_abc_external(&eqn_content, work_dir.clone()) // 传入work_dir
                        .map_err(|e| format!("ABC processing error: {e}"))?;

                Ok((extraction, final_json, delay_ps as f64))
            },
        )
        .collect();

    // 3. 过滤失败并按 cost 排序
    let mut valid: Vec<(ExtractionResult, String, f64)> =
        cost_results.into_iter().filter_map(Result::ok).collect();

    // 打印所有有效结果的组号和延迟
    // println!("Valid results (group index and delay):");
    // for (i, (_, _, delay)) in valid.iter().enumerate() {
    //     println!("Group {}: Delay = {} ns", i, delay);
    // }
    if init {
        println!("Valid results (group index and delay):");
        for (i, (_, _, delay)) in valid.iter().enumerate() {
            println!("Group {}: Delay = {} ns", i, delay);
        }
    }

    // 按延迟排序
    valid.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    // 选择最佳结果并打印
    if let Some(best) = valid.first() {
        println!("Best result: Group 0 (sorted) with delay = {} ns", best.2);
    }

    valid
        .into_iter()
        .next()
        .ok_or_else(|| "No valid results found".to_owned())
}

// pub fn evaluate_candidates_parallel(
//     results: Vec<ExtractionResult>,
//     sat_json: &str,
//     prefix_path: &str,
//     work_dir: PathBuf,  // 新增参数
// ) -> Result<Vec<(ExtractionResult, String, f64, String, String)>, String> {
//     let pipeline_out = build_eqns_pipeline(
//         results.clone(),
//         sat_json,
//         prefix_path,
//         false,
//         false,
//     )?;

//     let mut sorted_results = results
//         .into_par_iter()
//         .zip(pipeline_out.into_par_iter())
//         .map(|(extraction, (final_json, eqn)): (ExtractionResult, (String, String))| {
//             let (delay, v_file) = call_abc_external(&eqn, work_dir.clone())
//                 .map_err(|e| format!("ABC error: {e}"))?;
//             Ok::<_, String>((extraction, final_json, delay as f64, v_file, eqn))  // 添加eqn到返回值
//         })
//         .collect::<Result<Vec<_>, String>>()?;

//     sorted_results.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());

//     Ok(sorted_results)
// }

pub fn evaluate_candidates_parallel(
    results: Vec<ExtractionResult>,
    saturated_graph: &egraph_serialize::EGraph, // 修改参数类型
    cost_function: &str,
    prefix_path: &str,
    work_dir: PathBuf,
) -> Result<Vec<(ExtractionResult, String, f64, String, String)>, String> {
    // 调用优化后的管线函数
    let pipeline_out = build_eqns_pipeline_light(
        results.clone(),
        saturated_graph, // 传递结构化数据
        prefix_path,
        false,
        false,
    )?;

    let call_abc_func = if cost_function == "node_sum_cost" {
        call_abc_external_area
    } else {
        call_abc_external
    };

    let mut sorted_results = results
        .into_par_iter()
        .zip(pipeline_out.into_par_iter())
        .map(
            |(extraction, (final_json, eqn)): (ExtractionResult, (String, String))| {
                let (delay, v_file) =
                    call_abc_func(&eqn, work_dir.clone()).map_err(|e| format!("ABC error: {e}"))?;
                Ok::<_, String>((extraction, final_json, delay as f64, v_file, eqn))
            },
        )
        .collect::<Result<Vec<_>, String>>()?;

    sorted_results.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
    Ok(sorted_results)
}
