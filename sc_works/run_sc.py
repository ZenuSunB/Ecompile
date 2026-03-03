import siliconcompiler  
from siliconcompiler.targets import asap7_demo  
from lambdapdk import asap7
from lambdapdk.asap7.libs import asap7sc7p5t
import os
import re  
import json
import sys

def set_threads_for_all_flows(chip, max_threads=32):  
    """为所有流程步骤设置线程限制"""  
    flow = chip.get('option', 'flow')  
      
    if not flow:  
        print("错误：流程未设置")  
        return  
      
    # 遍历所有流程步骤  
    for step in chip.getkeys('flowgraph', flow):  
        for index in chip.getkeys('flowgraph', flow, step):  
            tool = chip.get('flowgraph', flow, step, index, 'tool')  
            task = chip.get('flowgraph', flow, step, index, 'task')  
              
            if tool and task:  
                chip.set('tool', tool, 'task', task, 'threads', max_threads,   
                        step=step, index=index)  
                print(f"已设置 {step}.{index} ({tool}/{task}) 线程数为 {max_threads}") 

def run_pnr_and_report(design_name, netlist_file, sdc_file, build_dir):  
    """  
    使用 SiliconCompiler 读取已映射的 Verilog 网表，  
    基于 ASAP7 工艺库进行物理设计，并提取 PPA 指标  
    """  
    # 1. 初始化 Chip 对象  
    chip = siliconcompiler.Chip(design_name)  
  
    # 2. 设置输入文件  
    # 输入已映射的网表  
    chip.input(netlist_file)  
    # 输入时序约束文件，必须指定 filetype='sdc'  
    chip.input(sdc_file, filetype='sdc')  
    # 设置工作区目录（可选）
    build_dir = build_dir+"sc_build/"
    if os.path.exists(build_dir)==False:
        os.makedirs(build_dir)
    chip.set('option', 'builddir',build_dir, clobber=True)

    # 3. 加载 ASAP7 目标配置  
    # 这会自动配置 OpenROAD、Yosys 等工具以及 ASAP7 的 PDK  
    chip.use(asap7_demo)  
    # 3.1 添加所有需要的ASAP7库变体  
    chip.set('asic', 'logiclib', 'asap7sc7p5t_rvt')
    chip.add('asic', 'logiclib', 'asap7sc7p5t_lvt')
    chip.add('asic', 'logiclib', 'asap7sc7p5t_slvt')

    # 4. 配置流程选项  
    chip.set('option', 'quiet', True)  # 减少终端输出干扰  
      
    # 设置多线程加速流程
    # 为主要工具设置32线程限制  
    set_threads_for_all_flows(chip, max_threads=24)

    # 5. 运行流程  
    # 对于已映射网表，Yosys 会将其作为直通处理  
    chip.run()  
  
    # 打印完整的 Summary 表格  
    chip.summary()  
  
def extract_metrics_from_json(build_dir):  
    """  
    从 SiliconCompiler 生成的 metrics.json 文件中提取 PPA 指标  
      
    Args:  
        build_dir: 构建目录路径  
          
    Returns:  
        dict: 包含提取的指标  
    """  
    metrics_file = os.path.join(  
        build_dir,   
        "sc_build/merged_netlist/job0/route.detailed/0/reports/metrics.json"  
    )  
      
    if not os.path.exists(metrics_file):  
        print(f"错误：找不到文件 {metrics_file}")  
        return None  
      
    with open(metrics_file, 'r') as f:  
        data = json.load(f)  
      
    # 提取指定的指标  
    metrics = {  
        # 时序指标  
        'Setup WNS (ns)': data.get('sc__metric__timing__setup__ws', 'N/A'),  
        'Setup TNS (ns)': data.get('sc__metric__timing__setup__tns', 'N/A'),  
        'Fmax (Hz)': data.get('sc__metric__timing__fmax', 'N/A'),  
        'Logic Depth': data.get('sc__metric__design__logic__depth', 'N/A'),  
          
        # 功耗指标  
        'Internal Power (W)': data.get('sc__metric__power__internal__total', 'N/A'),  
        'Switching Power (W)': data.get('sc__metric__power__switching__total', 'N/A'),  
        'Leakage Power (W)': data.get('sc__metric__power__leakage__total', 'N/A'),  
        'Total Power (W)': data.get('sc__metric__power__total', 'N/A'),  
          
        # 面积指标  
        'Die Area (um²)': data.get('sc__metric__design__die__area', 'N/A'),  
        'Core Area (um²)': data.get('sc__metric__design__core__area', 'N/A'),  
        'Stdcell Count': data.get('sc__metric__design__instance__count__stdcell', 'N/A'),  
        'Stdcell Area (um²)': data.get('sc__metric__design__instance__area__stdcell', 'N/A'),  
        'Buffers': data.get('sc__metric__design__buffers', 'N/A'),  
        'Inverters': data.get('sc__metric__design__inverters', 'N/A'),  
        'Wirelength (um)': data.get('sc__step__route__wirelength', 'N/A'),  # 新增  
        'Utilization (%)': data.get('sc__metric__design__instance__utilization', 'N/A'),  
        'Stdcell Utilization (%)': data.get('sc__metric__design__instance__utilization__stdcell', 'N/A'),  
        'Net Count': data.get('sc__metric__design__nets', 'N/A')  
    }  
      
    return metrics  
  
def print_metrics_table(metrics, design_name):  
    """打印指标表格"""  
    print("\n" + "="*60)  
    print(f"  PPA Metrics Report for {design_name}")  
    print("="*60)  
      
    # 定义表格格式  
    col1_width = 25  
    col2_width = 20  
    line = "+" + "-"*col1_width + "+" + "-"*col2_width + "+"  
      
    def print_row(col1, col2):  
        print(f"| {col1:<{col1_width}} | {col2:>{col2_width}} |")  
      
    # 时序指标  
    print("\n📊 Timing Metrics:")  
    print(line)  
    print_row("Metric", "Value")  
    print(line)  
      
    timing_metrics = [  
        ('Setup WNS (ns)', metrics['Setup WNS (ns)']),  
        ('Setup TNS (ns)', metrics['Setup TNS (ns)']),  
        ('Fmax (Hz)', metrics['Fmax (Hz)']),  
        ('Logic Depth', metrics['Logic Depth'])  
    ]  
      
    for metric, value in timing_metrics:  
        if value != 'N/A' and isinstance(value, (int, float)):  
            if 'Hz' in metric:  
                formatted_value = f"{value:.2e}"  
            else:  
                formatted_value = f"{value:.3f}"  
        else:  
            formatted_value = str(value)  
        print_row(metric, formatted_value)  
      
    print(line)  
      
    # 功耗指标  
    print("\n⚡ Power Metrics:")  
    print(line)  
    print_row("Metric", "Value")  
    print(line)  
      
    power_metrics = [  
        ('Internal Power (W)', metrics['Internal Power (W)']),  
        ('Switching Power (W)', metrics['Switching Power (W)']),  
        ('Leakage Power (W)', metrics['Leakage Power (W)']),  
        ('Total Power (W)', metrics['Total Power (W)'])  
    ]  
      
    for metric, value in power_metrics:  
        if value != 'N/A' and isinstance(value, (int, float)):  
            if 'Leakage' in metric:  
                formatted_value = f"{value:.2e}"  
            else:  
                formatted_value = f"{value:.6f}"  
        else:  
            formatted_value = str(value)  
        print_row(metric, formatted_value)  
      
    print(line)  
      
    # 面积指标  
    print("\n📏 Area Metrics:")  
    print(line)  
    print_row("Metric", "Value")  
    print(line)  
      
    area_metrics = [  
        ('Die Area (um²)', metrics['Die Area (um²)']),  
        ('Core Area (um²)', metrics['Core Area (um²)']),  
        ('Stdcell Count', metrics['Stdcell Count']),  
        ('Stdcell Area (um²)', metrics['Stdcell Area (um²)']),  
        ('Buffers', metrics['Buffers']),  
        ('Inverters', metrics['Inverters']),  
        ('Wirelength (um)', metrics['Wirelength (um)']),  # 新增  
        ('Utilization (%)', metrics['Utilization (%)']),  
        ('Stdcell Utilization (%)', metrics['Stdcell Utilization (%)']),  
        ('Net Count', metrics['Net Count'])  
    ]  
      
    for metric, value in area_metrics:  
        if value != 'N/A' and isinstance(value, (int, float)):  
            if 'Count' in metric or metric in ['Buffers', 'Inverters']:  
                formatted_value = f"{int(value)}"  
            elif 'Wirelength' in metric:  
                formatted_value = f"{value:.0f}"  # 整数显示线长  
            elif 'Utilization' in metric:  
                formatted_value = f"{value*100:.2f}"  
            else:  
                formatted_value = f"{value:.3f}"  
        else:  
            formatted_value = str(value)  
        print_row(metric, formatted_value)  
      
    print(line)  
    print("="*60)  
  
if __name__ == "__main__":  
    # 请根据实际情况修改文件名  
    # benchmark
    ALGOS=["baseline_if", "baseline_resyn2", "iterative_rewrite", "my_test1", "my_test2"]
    BENCHMARK_SUITE = "EPFL" 
    BENCHMARK_EQN = "multiplier"  
    ALGO_NAME = ALGOS[0]
    # ALGO_NAME的序号、BENCHMARK_EQN 和 BENCHMARK_SUITE从命令行参数获取
    if len(sys.argv) > 3:
        BENCHMARK_SUITE = sys.argv[1]
        BENCHMARK_EQN = sys.argv[2]
        ALGO_NAME = ALGOS[int(sys.argv[3])]
    print(f"选择的算法: {ALGO_NAME}, 基准套件: {BENCHMARK_SUITE}, 基准电路: {BENCHMARK_EQN}")
    BASE_DIR = f"/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/all_results/{ALGO_NAME}/batch_works/{BENCHMARK_SUITE}/{BENCHMARK_EQN}/"
    # 网表文件路径
    NETLIST_FILE = f"{BASE_DIR}/best.v"  # 你的网表文件路径  
    # 匹配 NETLIST_FILE 中的 module merged_netlist (  作为 DESIGN_NAME
    # 读入网表文件，提取 module 名称
    with open(NETLIST_FILE, 'r') as f:
        verilog_content = f.read()
    module_match = re.search(r'module\s+(\w+)\s*\(', verilog_content)
    if module_match:
        DESIGN_NAME = module_match.group(1)
    else:
        DESIGN_NAME = "merged_netlist"        
    # 默认sdc
    SDC_FILE = "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/sc_works/constraints.sdc"       # 你的 SDC 文件路径  
    print(f"设计名称: {DESIGN_NAME}")  
    print(f"网表文件: {NETLIST_FILE}")  
    print(f"SDC 文件: {SDC_FILE}")
    print(f"工作目录: {BASE_DIR}")
    # 运行脚本  
    try:  
        # 如果BASE_DIR/sc_build/merged_netlist/job0/route.detailed/0/reports/metrics.json已存在，则跳过PNR步骤  
        metrics_json_path = os.path.join(  
            BASE_DIR,   
            "sc_build/merged_netlist/job0/route.detailed/0/reports/metrics.json"  
        )  
        if os.path.exists(metrics_json_path):  
            print("检测到已存在的 metrics.json，跳过 PNR 步骤") 
        else:   
            run_pnr_and_report(DESIGN_NAME, NETLIST_FILE, SDC_FILE, BASE_DIR)  
        # 提取指标  
        metrics = extract_metrics_from_json(BASE_DIR)  
        if metrics:  
            # 打印表格  
            print_metrics_table(metrics, "merged_netlist")
    except Exception as e:  
        print(f"运行出错: {e}")  
        print("请确保已安装 siliconcompiler: pip install siliconcompiler")