import os
import subprocess
import re
import csv
import time
from datetime import datetime

# ==================== 1. 配置区域 (请确认路径) ====================
# 仿真工具路径
TOOL_PATH = "/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics"

# 原始电路路径 (Benchmark)
ORIG_BASE = "/data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85"

# 近似电路路径 (SimALS)
# 假设结构: .../tmp/<circuit>/<circuit>_MAXHD<bound>_final.blif
APPROX_BASE = "/data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp"

# 仿真帧数
FRAMES = "1000000"

# 输出文件
LOG_FILE = "simals_execution.log"
CSV_FILE = "simals_final_report.csv"

# 任务列表: (电路名, MaxHD约束)
# 数据来源于你提供的图片表格
BENCHMARKS = [
    ("c880", 2), ("c880", 5),
    ("c1355", 3), ("c1355", 6),
    ("c1908", 2), ("c1908", 5),
    ("c2670", 14), ("c2670", 28),
    ("c3540", 2), ("c3540", 4),
    ("c5315", 12), ("c5315", 24),
    ("c6288", 6), ("c6288", 16),
    ("c7552", 10), ("c7552", 21)
]

# ==================== 2. 功能函数 ====================

def parse_output(output_text):
    """从工具输出文本中提取指标"""
    metrics = {
        "Real_MaxHD": "N/A",  # True Max Error Distance
        "Mean_HD": "N/A",     # Mean Error Distance
        "Error_Rate": "N/A"   # Error Rate
    }
    
    # 正则匹配
    p_er = re.search(r"Error Rate \(ER\):\s+([\d\.]+)%", output_text)
    p_mhd = re.search(r"Mean Hamming Distance:\s+([\d\.]+)", output_text)
    p_maxhd = re.search(r"Max Hamming Distance:\s+(\d+)", output_text)

    if p_er:
        metrics["Error_Rate"] = p_er.group(1) + "%"
    if p_mhd:
        metrics["Mean_HD"] = p_mhd.group(1)
    if p_maxhd:
        metrics["Real_MaxHD"] = p_maxhd.group(1)
        
    return metrics

def run_simulation():
    # 初始化 CSV
    headers = ["Circuit", "Bound", "Real_MaxHD", "Mean_HD", "Error_Rate", "Cmd_Status"]
    
    # 打开文件准备写入
    with open(CSV_FILE, 'w', newline='') as f_csv, open(LOG_FILE, 'w') as f_log:
        writer = csv.DictWriter(f_csv, fieldnames=headers)
        writer.writeheader()
        
        f_log.write(f"Simulation Started at {datetime.now()}\n")
        f_log.write("="*60 + "\n")
        
        print(f"{'Circuit':<10} | {'Bound':<5} | {'Status':<10} | {'Real MaxHD':<10} | {'Mean HD':<10} | {'Error Rate'}")
        print("-" * 75)

        for circuit, bound in BENCHMARKS:
            # 1. 构建路径
            orig_file = os.path.join(ORIG_BASE, f"{circuit}.blif")
            approx_file = os.path.join(APPROX_BASE, circuit, f"{circuit}_MAXHD{bound}_final.blif")
            
            # 2. 检查文件
            if not os.path.exists(orig_file):
                print(f"{circuit:<10} | {bound:<5} | Skip(NoOrig) | -          | -          | -")
                f_log.write(f"Error: Original file missing: {orig_file}\n")
                continue
            if not os.path.exists(approx_file):
                print(f"{circuit:<10} | {bound:<5} | Skip(NoApp)  | -          | -          | -")
                f_log.write(f"Error: Approx file missing: {approx_file}\n")
                continue

            # 3. 执行命令
            cmd = [TOOL_PATH, orig_file, approx_file, FRAMES]
            cmd_str = " ".join(cmd)
            
            f_log.write(f"\nProcessing: {circuit} (Bound {bound})\nCMD: {cmd_str}\n")
            f_log.flush() # 确保日志实时写入

            start_time = time.time()
            try:
                # 调用子进程执行 C++ 程序
                result = subprocess.run(cmd, capture_output=True, text=True)
                
                # 记录原始输出到 log
                f_log.write(result.stdout)
                if result.stderr:
                    f_log.write("\n[STDERR]\n" + result.stderr)
                
                # 4. 解析结果
                if result.returncode == 0:
                    metrics = parse_output(result.stdout)
                    status = "Success"
                else:
                    metrics = {"Real_MaxHD": "Err", "Mean_HD": "Err", "Error_Rate": "Err"}
                    status = "Fail"

                # 5. 写入 CSV
                row = {
                    "Circuit": circuit,
                    "Bound": bound,
                    "Real_MaxHD": metrics["Real_MaxHD"],
                    "Mean_HD": metrics["Mean_HD"],
                    "Error_Rate": metrics["Error_Rate"],
                    "Cmd_Status": status
                }
                writer.writerow(row)
                f_csv.flush() # 确保 CSV 实时更新

                # 6. 打印到终端
                print(f"{circuit:<10} | {bound:<5} | {status:<10} | {metrics['Real_MaxHD']:<10} | {metrics['Mean_HD']:<10} | {metrics['Error_Rate']}")

            except Exception as e:
                f_log.write(f"Python Exception: {str(e)}\n")
                print(f"Error running {circuit}: {e}")

    print("-" * 75)
    print(f"All done. \nFull Log: {LOG_FILE}\nFinal CSV: {CSV_FILE}")

if __name__ == "__main__":
    run_simulation()