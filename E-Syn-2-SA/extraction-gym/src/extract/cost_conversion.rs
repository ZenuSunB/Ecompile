use crate::extract::circuit_conversion::build_eqns_pipeline;
use crate::extract::circuit_conversion::build_eqns_pipeline_light;
use crate::extract::circuit_conversion::build_eqns_pipeline_light_;
use crate::extract::circuit_conversion::process_circuit_conversion;
use crate::extract::faster_bottom_up::VERILOG_COUNTER;
use crate::extract::faster_bottom_up::SasimiConfig;
use crate::extract::lib::Abc;
use crate::extract::ExtractionResult;
use rayon::iter::IndexedParallelIterator;
use rayon::iter::IntoParallelIterator;
use rayon::iter::ParallelIterator;
use regex::Regex;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::ser::StdError;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use tempfile::NamedTempFile;
use std::io::{BufReader, BufRead, Read, Write};
use std::process::{Command, Stdio};
use std::thread;
///          cost
// 1. 保留原来的函数名，作为对外接口 (Wrapper)
// 这样旧的代码调用不需要任何修改
fn get_abc_path() -> String {
    std::env::var("ABC_PATH").unwrap_or_else(|_| "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc".to_string())
}

fn get_scl_path() -> String {
    std::env::var("ABC_SCL_PATH").unwrap_or_else(|_| "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl".to_string())
}

fn get_lib_path() -> String {
    std::env::var("ABC_LIB_PATH").unwrap_or_else(|_| "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.lib".to_string())
}

fn get_genlib_path() -> String {
    std::env::var("ABC_GENLIB_PATH").unwrap_or_else(|_| "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean_S100G20.genlib".to_string())
}

fn get_super_path() -> String {
    std::env::var("ABC_SUPER_PATH").unwrap_or_else(|_| "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean_S100G20.super".to_string())
}


pub fn call_abc_external(
    eqn: &str,
    work_dir: PathBuf,
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    //在这里传入默认参数 "delay"
    call_abc_external_with_mode(eqn, work_dir, "delay", is_post_opt)
}


pub fn call_abc_sasimi_score(
    eqn: &str,
    _work_dir: PathBuf, 
    cfg: &SasimiConfig,
    opt_mode: &str, // 【新增】：接收优化模式参数
) -> Result<f64, Box<dyn Error + Send + Sync>> {
    let mut file = NamedTempFile::new_in("/dev/shm")?;
    file.write_all(eqn.as_bytes())?;
    let path = file.path();

    let error_flags = if cfg.error_mode == "error" {
        format!("-E -M {}", cfg.max_error_dist)
    } else {
        format!("-m {}", cfg.max_ham_dist)
    };
    let const_lac_flag = if cfg.lac_mode == 0 || cfg.lac_mode == 2 { "-C" } else { "" };
    let po_config_flag = if !cfg.poconfig.is_empty() {
        format!("-P {}", cfg.poconfig)
    } else {
        String::new()
    };

    // 【修改】：在命令中注入 -O {opt_mode}
    let script = format!(
        "get_sasimi_sim_score -R {R} -t 1 -g {g} {err_flags} -p {p} {P} -k {nTopk} -A {minACC} -W {W} {C} -O {opt_mode} -v {file_in}",
        R = cfg.n_patterns,
        g = cfg.golden_eqn_path,
        err_flags = error_flags, 
        p = cfg.counter_example_path,
        P = po_config_flag,
        W = cfg.n_works,
        C = const_lac_flag,
        opt_mode = opt_mode, // 绑定随机模式
        nTopk = cfg.n_topk,
        minACC = cfg.min_acc,
        file_in = path.display()
    );

    let out = Command::new(get_abc_path())
        .args(["-c", &script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!("abc sasimi exited with {}\nStderr: {}", out.status, String::from_utf8_lossy(&out.stderr)).into());
    }

    match parse_sasimi_score_external(&stdout) {
        Some(score) => Ok(score),
        None => Err(format!("failed to parse sasimi score. ABC output:\n{}", stdout).into()),
    }
}

pub fn call_abc_external_area(
    eqn: &str,
    work_dir: PathBuf,
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    //在这里传入默认参数 "area"
    call_abc_external_with_mode(eqn, work_dir, "area", is_post_opt)
}

pub fn call_abc_external_delay(
    eqn: &str,
    work_dir: PathBuf,
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    //在这里传入默认参数 "delay"
    call_abc_external_with_mode(eqn, work_dir, "delay", is_post_opt)
}

pub fn call_abc_external_aigADP(
    eqn: &str,
    work_dir: PathBuf,
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    call_abc_external_with_mode(eqn, work_dir, "aig_adp", is_post_opt)
}

pub fn call_abc_external_aigDepth(
    eqn: &str,
    work_dir: PathBuf,
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    call_abc_external_with_mode(eqn, work_dir, "aig_depth", is_post_opt)
}

pub fn call_abc_external_aigArea(
    eqn: &str,
    work_dir: PathBuf,
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    call_abc_external_with_mode(eqn, work_dir, "aig_area", is_post_opt)
}

// 2. 将核心逻辑移动到这个新函数中，它接受 mode 参数
pub fn call_abc_external_with_mode(
    eqn: &str,
    _work_dir: PathBuf, // 注意：如果这个参数没用到，可以考虑去掉，或者在这个函数里用 _work_dir 忽略警告
    mode: &str,         
    is_post_opt: bool,  
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    let scl_path = get_scl_path();
    let lib_path = get_lib_path();
    let genlib_path = get_genlib_path();
    let super_path = get_super_path();
    // 1. EQN 文件写入 /dev/shm
    let mut file = NamedTempFile::new_in("/dev/shm")?;
    file.write_all(eqn.as_bytes())?;
    let path = file.path();

    // 2. Verilog 文件也写入 /dev/shm
    // 注意：假设 VERILOG_COUNTER 是全局静态变量，需要在外部定义
    let idx = VERILOG_COUNTER.fetch_add(1, Ordering::SeqCst);
    let vout = PathBuf::from("/dev/shm").join(format!("tmp_{idx}.v"));

    // 3. ABC 脚本构建 (修复了作用域问题)
    let script;
    if mode == "delay" {
        if is_post_opt {
            // format!("read_scl {scl_path}; \
            //         read_eqn {p}; \
            //         strash; read_constr -n {work_dir}/subgraphs/subgraph_0.cons; \
            //         &get -n; &st; &dch; &nf; &put; \
            //         topo; buffer; upsize; dnsize; \
            //         stime -r -s {work_dir}/subgraphs/subgraph_0.csv; \
            //         write {v}", p = path.display(), work_dir= _work_dir.display(), v = vout.display())
            script = format!("read_scl {scl_path}; \
                     read_eqn {p}; strash; \
                     read_constr -n {work_dir}/subgraphs/subgraph_0.cons; \
                     dch; map -f; \
                     topo; buffer -p; \
                     upsize -p {work_dir}/subgraphs/subgraph_0.csv; \
                     dnsize -p {work_dir}/subgraphs/subgraph_0.csv; \
                     stime -r -s {work_dir}/subgraphs/subgraph_0.csv; \
                     write {v}", p = path.display(), work_dir= _work_dir.display(), v = vout.display())
            // let super_out = PathBuf::from("/dev/shm").join(format!("tmp_super_{idx}.v"));
            // format!("read_library {genlib_path}; \
            //          read_super {super_path}; \
            //          read_eqn {p}; strash; \
            //          read_constr -n {work_dir}/subgraphs/subgraph_0.cons; dch; map -f; \
            //          write {super_out}; \
            //          read_scl {scl_path}; \
            //          read -m {super_out}; \
            //          topo; buffer; \
            //          upsize -p {work_dir}/subgraphs/subgraph_0.csv; \
            //          dnsize -p {work_dir}/subgraphs/subgraph_0.csv; \
            //          stime -s {work_dir}/subgraphs/subgraph_0.csv; \
            //          write {v}", p = path.display(), work_dir= _work_dir.display(), v = vout.display(), super_out = super_out.display())
        } else {
            // format!("read_scl {scl_path}; read_eqn {p}; &get -n; &st; &dch; &nf; &put; topo; stime; write {v}", p = path.display(), v = vout.display())
            script = format!("read_scl {scl_path}; read_eqn {p}; strash; &get -n; &st; &dch; &nf; &put; topo; buffer; upsize; dnsize; stime; write {v}", p = path.display(), v = vout.display())
            // script = format!("read_scl {scl_path}; read_eqn {p}; st; dch; map -f; topo; buffer; upsize; dnsize; stime; write {v}", p = path.display(), v = vout.display())
        }
    } else if mode == "area" {
        if is_post_opt {
            script = format!("read_scl {scl_path}; read_eqn {p}; &get -n; &st; &dch; &nf -a; &put; topo; upsize; dnsize; stime; write {v}", p = path.display(), v = vout.display())
        } else {
            script = format!("read_scl {scl_path}; read_eqn {p}; &get -n; &st; &dch; &nf -a; &put; topo; stime; write {v}", p = path.display(), v = vout.display())
        }
    } else {
        script = format!("read_eqn {p}; strash; ps;", p = path.display())
    }

    /* 3-4. 运行abc和解析延迟 */
    let out: std::process::Output = Command::new(get_abc_path())
        .args(["-c", &script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!("abc exited with {}", out.status).into());
    }
    // debug, print the stdout
    // println!("ABC stdout:\n{}", stdout);

    if mode == "delay" {
        match parse_delay_external(&stdout) {
            Some(ps) => Ok((ps, vout.to_string_lossy().to_string())),
            None => Err("failed to parse delay".into()),
        }
    } else if mode == "area"  {
        match parse_area_external(&stdout) {
            Some(area) => Ok((area, vout.to_string_lossy().to_string())),
            None => Err("failed to parse area".into()),
        }
    } else if mode == "aig_depth"  {
        match parse_aigDepth_external(&stdout) {
            Some(aig_depth) => Ok((aig_depth, vout.to_string_lossy().to_string())),
            None => Err("failed to parse aig adp".into()),
        }
    } else if mode == "aig_area"  {
        match parse_aigArea_external(&stdout) {
            Some(aig_area) => Ok((aig_area, vout.to_string_lossy().to_string())),
            None => Err("failed to parse aig adp".into()),
        }
    } else {
        match parse_aigADP_external(&stdout) {
            Some(aig_adp) => Ok((aig_adp, vout.to_string_lossy().to_string())),
            None => Err("failed to parse aig adp".into()),
        }
    }
}

// pub fn call_abc_external_with_mode_with_command(
//     command: &str,      // abc综合算子
//     mode: Option<&str>, // 修正：添加 & 符号
// ) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
//     let scl_path = get_scl_path();
//     let lib_path = get_lib_path();
//     let genlib_path = get_genlib_path();
//     let super_path = get_super_path();
//     // 1. ABC 脚本构建
//     let script = format!(
//         "read_scl {scl_path}; {cmd};",
//         cmd = command,
//     );

//     // 2. 运行abc
//     let out = Command::new(get_abc_path())
//         .args(["-c", &script])
//         .stdout(Stdio::piped())
//         .stderr(Stdio::piped())
//         .output()?;

//     let stdout = String::from_utf8_lossy(&out.stdout);
//     if !out.status.success() {
//         return Err(format!("abc exited with {}", out.status).into());
//     }

//     // 3. 根据 mode 决定是否提取指标
//     match mode {
//         Some("node_depth_cost") => match parse_delay_external(&stdout) {
//             Some(ps) => Ok((ps, String::new())),
//             None => Err("failed to parse delay".into()),
//         },
//         Some("node_sum_cost") => match parse_area_external(&stdout) {
//             Some(area) => Ok((area, String::new())),
//             None => Err("failed to parse area".into()),
//         },
//         Some("critic_po") => match parse_critic_po(&stdout) {
//             Some(critic_po) => Ok((0.0, critic_po)),
//             None => Err("failed to parse critical paths endpoint".into()),
//         },
//         Some("slow_window") => match parse_slow_window(&stdout) {
//             Some(slow_window) => Ok((0.0, slow_window)),
//             None => Err("failed to parse critical paths endpoint".into()),
//         },
//         Some("cec_check") => match parse_cec_check(&stdout) {
//             Some(cec_res) => Ok((0.0, cec_res)),
//             None => Err("failed to parse cec check".into()),
//         },
//         Some("get_aig_depth") => match parse_depth_check(&stdout) {
//             Some(depth_res) => Ok((0.0, depth_res)),
//             None => Err("failed to parse depth check".into()),
//         },
//         Some("get_critic_sp_ep") => match parse_critic_sp_ep(&stdout) {
//             Some(critic_sp_ep) => Ok((0.0, critic_sp_ep)),
//             None => Err("failed to parse critical paths startpoint and endpoint".into()),
//         },
//         Some("hamming_check") => match parse_hamming_check(&stdout) {
//             Some(check_res) => Ok((0.0, check_res)),
//             None => Err("failed to parse hamming check".into()),
//         },
//         Some("get_num_pi") => match get_num_pi(&stdout) {
//             Some(num_pi) => Ok((num_pi, String::new())),
//             None => Err("failed to parse hamming check".into()),
//         },
//         Some("print_log") => {
//             println!("{}", stdout);
//             Ok((0.0, stdout.to_string()))
//         }
//         Some("get_log") => {
//             Ok((0.0, stdout.to_string()))
//         }
//         _ => {
//             // mode 为 None 或其他值时，不提取指标
//             Ok((0.0, String::new()))
//         }
//     }
// }
fn forward_reader_line_by_line<R: std::io::Read + Send + 'static>(
    reader: R,
    also_print: bool,
    is_stderr: bool,
    collected: Arc<Mutex<String>>,
) -> thread::JoinHandle<std::io::Result<()>> {
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut line = String::new();

        loop {
            line.clear();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                break;
            }

            // 1. 依然收集到字符串中，供后续解析使用
            {
                let mut s = collected.lock().unwrap();
                s.push_str(&line);
            }

            // 2. 打印时进行拦截
            if also_print {
                // 使用 trim_start() 防止行首有意外的空格
                if !line.trim_start().starts_with("ABC command line:") && !line.trim_start().starts_with("Warning: ") {
                    if is_stderr {
                        eprint!("{}", line);
                        std::io::stderr().flush()?;
                    } else {
                        print!("{}", line);
                        std::io::stdout().flush()?;
                    }
                }
            }
        }

        Ok(())
    })
}

pub fn call_abc_external_with_mode_with_command(
    command: &str,
    mode: Option<&str>,
) -> Result<(f32, String), Box<dyn Error + Send + Sync>> {
    let scl_path = get_scl_path();
    let lib_path = get_lib_path();
    let genlib_path = get_genlib_path();
    let super_path = get_super_path();
    let script = format!(
        "read_scl {scl_path}; {cmd};",
        cmd = command,
    );

    // 调试期建议直接设 true，确认日志链路没问题
    let also_print = matches!(mode, Some("print_log") | Some("get_log"));

    let mut child = Command::new(get_abc_path())
        .args(["-c", &script])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let stdout = child.stdout.take().ok_or("failed to capture abc stdout")?;
    let stderr = child.stderr.take().ok_or("failed to capture abc stderr")?;

    let collected = Arc::new(Mutex::new(String::new()));

    let t1 = forward_reader_line_by_line(stdout, also_print, false, Arc::clone(&collected));
    let t2 = forward_reader_line_by_line(stderr, also_print, true, Arc::clone(&collected));

    let status = child.wait()?;

    t1.join().map_err(|_| "stdout thread panicked")??;
    t2.join().map_err(|_| "stderr thread panicked")??;

    let full_log = collected.lock().unwrap().clone();

    if !status.success() {
        return Err(format!("abc exited with {}", status).into());
    }

    match mode {
        Some("node_depth_cost") => match parse_delay_external(&full_log) {
            Some(ps) => Ok((ps, String::new())),
            None => Err("failed to parse delay".into()),
        },
        Some("node_sum_cost") => match parse_area_external(&full_log) {
            Some(area) => Ok((area, String::new())),
            None => Err("failed to parse area".into()),
        },
        Some("critic_po") => match parse_critic_po(&full_log) {
            Some(critic_po) => Ok((0.0, critic_po)),
            None => Err("failed to parse critical paths endpoint".into()),
        },
        Some("slow_window") => match parse_slow_window(&full_log) {
            Some(slow_window) => Ok((0.0, slow_window)),
            None => Err("failed to parse slow window".into()),
        },
        Some("cec_check") => match parse_cec_check(&full_log) {
            Some(cec_res) => Ok((0.0, cec_res)),
            None => Err("failed to parse cec check".into()),
        },
        Some("get_aig_depth") => match parse_depth_check(&full_log) {
            Some(depth_res) => Ok((0.0, depth_res)),
            None => Err("failed to parse depth check".into()),
        },
        Some("get_critic_sp_ep") => match parse_critic_sp_ep(&full_log) {
            Some(critic_sp_ep) => Ok((0.0, critic_sp_ep)),
            None => Err("failed to parse critical paths startpoint and endpoint".into()),
        },
        Some("hamming_check") => match parse_hamming_check(&full_log) {
            Some(check_res) => Ok((0.0, check_res)),
            None => Err("failed to parse hamming check".into()),
        },
        Some("get_num_pi") => match get_num_pi(&full_log) {
            Some(num_pi) => Ok((num_pi, String::new())),
            None => Err("failed to parse num pi".into()),
        },
        Some("print_log") | Some("get_log") => Ok((0.0, full_log)),
        _ => Ok((0.0, String::new())),
    }
}
pub fn call_abc(eqn_content: &str) -> Result<f32, Box<dyn std::error::Error>> {
    let scl_path = get_scl_path();
    let lib_path = get_lib_path();
    let genlib_path = get_genlib_path();
    let super_path = get_super_path();
    let mut temp_file = NamedTempFile::new()?;
    temp_file.write_all(eqn_content.as_bytes())?;
    let temp_path = temp_file.path().to_str().unwrap();

    let mut abc = Abc::new();

    //println!("Reading equation file...");
    abc.execute_command(&format!("read_eqn {}", temp_path));
    //println!("Reading library...");
    abc.execute_command(&format!(
        "read_lib {lib_path}"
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

pub fn parse_aigADP_external(text: &str) -> Option<f32> {
    let re_and = Regex::new(r"and\s*=\s*([0-9,]+)").ok()?;
    let re_lev = Regex::new(r"lev\s*=\s*([0-9,]+)").ok()?;
    if let (Some(caps_and), Some(caps_lev)) = (re_and.captures(text), re_lev.captures(text)) {
        if let (Some(num_str_and), Some(num_str_lev)) = (caps_and.get(1), caps_lev.get(1)) {
            let cleaned_and = num_str_and.as_str().replace(',', ".");
            let cleaned_lev = num_str_lev.as_str().replace(',', ".");
            if let (Ok(num_and), Ok(num_lev)) = (cleaned_and.parse::<f32>(), cleaned_lev.parse::<f32>()) {
                return Some(num_and * num_lev);
            }
        }
    }
    None
}

pub fn parse_aigDepth_external(text: &str) -> Option<f32> {
    let re_lev = Regex::new(r"lev\s*=\s*([0-9,]+)").ok()?;
    if let Some(caps_lev) = re_lev.captures(text) {
        if let Some(num_str_lev) = caps_lev.get(1) {
            let cleaned_lev = num_str_lev.as_str().replace(',', ".");
            if let Ok(num_lev) = cleaned_lev.parse::<f32>() {
                return Some(num_lev);
            }
        }
    }
    None
}

pub fn parse_aigArea_external(text: &str) -> Option<f32> {
    let re_and = Regex::new(r"and\s*=\s*([0-9,]+)").ok()?;
    if let Some(caps_and) = re_and.captures(text) {
        if let Some(num_str_and) = caps_and.get(1) {
            let cleaned_and = num_str_and.as_str().replace(',', ".");
            if let Ok(num_and)= cleaned_and.parse::<f32>() {
                return Some(num_and);
            }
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

pub fn parse_slow_window(text: &str) -> Option<String> {
    // 这里的正则匹配整行关键信息：
    // Worst delay increment cell: n628 (delay increment = 45.26 ps, score = 55.25)
    // let re = Regex::new(r"Critical paths endpoint PO\s+\d+\(.*\):\s+[\d\.]+\s+\w+").unwrap();
    let re = Regex::new(r"Worst delay increment cell.*").ok()?;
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

pub fn parse_hamming_check(text: &str) -> Option<String> {
    // if UNSAT in text, return "UNSAT"; else return "SAT"
    if text.contains("UNSAT") {
        Some("UNSAT".to_string())
    } else {
        Some("SAT".to_string())
    }
}

pub fn get_num_pi(text: &str) -> Option<f32> {
    // 从文本 /dev/shm/                     : i/o =  256/  129  lat =    0  nd =  1935  edge =   4684  area =130.55  delay =11.00  lev = 11
    // 提取 i/o = 后的数字对中的第一个数字（PI数量）
    let re = Regex::new(r"i/o\s*=\s*(\d+)\s*/\s*(\d+)").ok()?;
    if let Some(caps) = re.captures(text) {
        if let Some(num_str) = caps.get(1) {
            if let Ok(num) = num_str.as_str().parse::<f32>() {
                return Some(num);
            }
        }
    }
    None
}

/// 解析 ABC 终端打印的 SASIMI 评估分数
fn parse_sasimi_score_external(stdout: &str) -> Option<f64> {
    for line in stdout.lines() {
        let trimmed_line = line.trim();
        
        // 关键词对齐 C 语言的新 printf 输出
        if trimmed_line.starts_with("Expected Final Cost") {
            if let Some(val_str) = trimmed_line.split('=').nth(1) {
                if let Ok(val) = val_str.trim().parse::<f64>() {
                    // 因为已经是 Cost (预期节点数)，越小越好，直接返回正值即可
                    return Some(val); 
                }
            }
        }
    }
    
    // 如果碰巧是以非 Verbose 模式运行，只有纯数字的一行
    if let Some(last_line) = stdout.lines().last() {
        if let Ok(val) = last_line.trim().parse::<f64>() {
            return Some(val);
        }
    }

    // [修改点]：如果解析彻底失败，不返回 None 导致上层报错，
    // 而是返回一个极大的惩罚代价，让模拟退火算法自然拒绝这个损坏的候选解。
    Some(1_000_000_000.0) 
}

pub fn call_abc_ml(eqn_content: &str) -> Result<(), Box<dyn Error>> {
    let mut temp_file = NamedTempFile::new()?;
    temp_file.write_all(eqn_content.as_bytes())?;
    let temp_path = temp_file.path().to_str().unwrap();

    let mut abc = Abc::new();

    // Execute commands
    abc.execute_command(&format!("read_eqn {}", temp_path));
    //abc.execute_command(&format!("read_lib {lib_path}"));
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
                    call_abc_external(&eqn_content, work_dir.clone(), true) // 传入work_dir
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
                    call_abc_func(&eqn, work_dir.clone(), true).map_err(|e| format!("ABC error: {e}"))?;
                Ok::<_, String>((extraction, final_json, delay as f64, v_file, eqn))
            },
        )
        .collect::<Result<Vec<_>, String>>()?;

    sorted_results.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
    Ok(sorted_results)
}

// pub fn evaluate_LAC_candidates_parallel(
//     results: Vec<ExtractionResult>,
//     saturated_graph: &egraph_serialize::EGraph, 
//     _cost_function: &str, 
//     prefix_path: &str,
//     work_dir: PathBuf,
//     cfg: &SasimiConfig, 
//     seed: u64, // 【新增】：传入种子以保证随机可复现
// ) -> Result<Vec<(ExtractionResult, String, f64, String, String)>, String> {
//     let pipeline_results = build_eqns_pipeline_light_(
//         results.clone(),
//         saturated_graph,
//         prefix_path,
//         false,
//         false,
//     );
    
//     // 预先生成随机的优化模式列表
//     let pre_opt_choices = ["1resyn2rs", "1compress2rs", "1if", "1dc2", "1resyn2", "1b-rw_l-rf_l-b", "1fast"];
//     let post_opt = "1compress2rs";
//     let mut rng = StdRng::seed_from_u64(seed);

//     let mut pre_modes = Vec::with_capacity(results.len());
//     for i in 0..results.len() {
//         pre_modes.push(pre_opt_choices[i % pre_opt_choices.len()].to_string());
//     }
//     pre_modes.shuffle(&mut rng);

//     let opt_modes: Vec<String> = pre_modes
//         .into_iter()
//         .map(|pre| format!("{}-{}", pre, post_opt))
//         .collect();

//     // 2. 并行评估
//     let sorted_results = results
//         .into_par_iter()
//         .zip(pipeline_results.into_par_iter())
//         .zip(opt_modes.into_par_iter()) // 【新增】：将随机模式和任务绑定
//         .map(|((extraction, pipeline_res), opt_mode)| {
//             match pipeline_res {
//                 Ok((final_json, eqn)) => {
//                     // 1. 传递 opt_mode 进行代价计算
//                     let score = call_abc_sasimi_score(&eqn, work_dir.clone(), cfg, &opt_mode)
//                         .unwrap_or(1_000_000_000.0); 
//                     // 2. 【修改】：将 opt_mode 作为注释追加到 eqn 字符串的最后一行
//                     let mut annotated_eqn = eqn;
//                     // 在字符串最末尾追加换行符和注释信息
//                     annotated_eqn.push_str(&format!("\n# OPT_MODE: {}\n", opt_mode));
//                     Ok::<_, String>((extraction, final_json, score, String::new(), annotated_eqn))
//                 }
//                 Err(_e) => {
//                     Ok::<_, String>((
//                         extraction, String::new(), 1_000_000_000.0, String::new(), String::new()
//                     ))
//                 }
//             }
//         })
//         .collect::<Result<Vec<_>, String>>()?;

//     let mut final_vec = sorted_results;
//     final_vec.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    
//     Ok(final_vec)
// }


// pub fn noEvaluate_LAC_candidates_parallel(
//     results: Vec<ExtractionResult>,
//     saturated_graph: &egraph_serialize::EGraph, 
//     _cost_function: &str, 
//     prefix_path: &str,
//     _work_dir: PathBuf,   // 【修改】：不再用于评估，加下划线消警
//     _cfg: &SasimiConfig,  // 【修改】：不再用于评估，加下划线消警
//     seed: u64,
// ) -> Result<Vec<(ExtractionResult, String, f64, String, String)>, String> {
    
//     let pipeline_results = build_eqns_pipeline_light_(
//         results.clone(),
//         saturated_graph,
//         prefix_path,
//         false,
//         false,
//     );
    
//     // 预先生成随机的优化模式列表 (保留不变)
//     let pre_opt_choices = ["1resyn2rs", "1compress2rs", "1if", "1dc2", "1resyn2", "1b-rw_l-rf_l-b", "1fast"];
//     let post_opt = "1compress2rs";
//     let mut rng = StdRng::seed_from_u64(seed);

//     let mut pre_modes = Vec::with_capacity(results.len());
//     for i in 0..results.len() {
//         pre_modes.push(pre_opt_choices[i % pre_opt_choices.len()].to_string());
//     }
//     pre_modes.shuffle(&mut rng);

//     let opt_modes: Vec<String> = pre_modes
//         .into_iter()
//         .map(|pre| format!("{}-{}", pre, post_opt))
//         .collect();

//     // 2. 并行处理 (直接转换，不评估)
//     let sorted_results = results
//         .into_par_iter()
//         .zip(pipeline_results.into_par_iter())
//         .zip(opt_modes.into_par_iter())
//         .map(|((extraction, pipeline_res), opt_mode)| {
//             match pipeline_res {
//                 Ok((final_json, eqn)) => {
//                     // 1. 【核心修改】：直接给定一个默认的虚假分数，彻底跳过 ABC 调用
//                     let dummy_score = 0.0; 
                    
//                     // 2. 依然将 opt_mode 作为注释追加到 eqn 字符串的最后一行
//                     let mut annotated_eqn = eqn;
//                     annotated_eqn.push_str(&format!("\n# OPT_MODE: {}\n", opt_mode));
                    
//                     Ok::<_, String>((extraction, final_json, dummy_score, String::new(), annotated_eqn))
//                 }
//                 Err(_e) => {
//                     // 如果 pipeline 转换失败，依然给一个巨大的惩罚值，方便后面的排序把它踢到队尾
//                     Ok::<_, String>((
//                         extraction, String::new(), 1_000_000_000.0, String::new(), String::new()
//                     ))
//                 }
//             }
//         })
//         .collect::<Result<Vec<_>, String>>()?;

//     // 3. 排序 (由于大家都是 0.0，正常的解会保留它们原来的顺序，而转换失败的 10 亿惩罚值会被排到最后)
//     let mut final_vec = sorted_results;
//     final_vec.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    
//     Ok(final_vec)
// }

pub fn evaluate_LAC_candidates_parallel(
    results: Vec<ExtractionResult>,
    saturated_graph: &egraph_serialize::EGraph, 
    _cost_function: &str, 
    prefix_path: &str,
    work_dir: PathBuf,
    cfg: &SasimiConfig, 
    seed: u64, // 【新增】：传入种子以保证随机可复现
) -> Result<Vec<(ExtractionResult, String, f64, String, String)>, String> {
    // 【修改为轻量级接口并解包】
    let pipeline_results = build_eqns_pipeline_light(
        results.clone(),
        saturated_graph,
        prefix_path,
        false,
        false,
    )?; 
    
    // 预先生成随机的优化模式列表
    // let pre_opt_choices: [&str; 8] = ["1resyn2rs", "1compress2rs", "1resyn2", "1dc2", "1resyn2", "1b-rw_l-rf_l-b", "1fast", "1strash"];
    let pre_opt_choices: [&str; 8] = ["1resyn2rs", "1compress2rs", "1if", "1dc2", "1resyn2", "1b-rw_l-rf_l-b", "1fast", "1strash"];
    let post_opt = "1compress2rs";
    let mut rng = StdRng::seed_from_u64(seed);

    let mut pre_modes = Vec::with_capacity(results.len());
    for i in 0..results.len() {
        pre_modes.push(pre_opt_choices[i % pre_opt_choices.len()].to_string());
    }
    pre_modes.shuffle(&mut rng);

    let opt_modes: Vec<String> = pre_modes
        .into_iter()
        .map(|pre| format!("{}-{}", pre, post_opt))
        .collect();

    // 2. 并行评估
    let sorted_results = results
        .into_par_iter()
        .zip(pipeline_results.into_par_iter())
        .zip(opt_modes.into_par_iter()) 
        .map(|((extraction, (final_json, mut eqn)), opt_mode)| {
            // 1. 传递 opt_mode 进行代价计算
            let score = call_abc_sasimi_score(&eqn, work_dir.clone(), cfg, &opt_mode)
                .unwrap_or(1_000_000_000.0); 
            // 2. 追加参数注释
            eqn.push_str(&format!("\n# OPT_MODE: {}\n", opt_mode));
            Ok::<_, String>((extraction, final_json, score, String::new(), eqn))
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut final_vec = sorted_results;
    final_vec.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    
    Ok(final_vec)
}


pub fn noEvaluate_LAC_candidates_parallel(
    results: Vec<ExtractionResult>,
    saturated_graph: &egraph_serialize::EGraph, 
    _cost_function: &str, 
    prefix_path: &str,
    _work_dir: PathBuf,   // 不再用于评估，加下划线消警
    _cfg: &SasimiConfig,  // 不再用于评估，加下划线消警
    _seed: u64,           // 【修改】：不再生成随机 opt_mode，加下划线消警
) -> Result<Vec<(ExtractionResult, String, f64, String, String)>, String> {
    
    // 【修改为轻量级接口并解包】
    let pipeline_results = build_eqns_pipeline_light(
        results.clone(),
        saturated_graph,
        prefix_path,
        false,
        false,
    )?;
    
    // 2. 并行处理 (直接转换，不评估，不附加随机 opt_mode)
    let sorted_results = results
        .into_par_iter()
        .zip(pipeline_results.into_par_iter())
        .map(|(extraction, (final_json, eqn))| {
            let dummy_score = 0.0; 
            Ok::<_, String>((extraction, final_json, dummy_score, String::new(), eqn))
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(sorted_results)
}