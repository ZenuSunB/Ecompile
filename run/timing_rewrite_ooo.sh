#!/usr/bin/env bash  
#  
# 迭代式关键路径重写流程  
# 每轮从当前最佳电路提取关键路径，重写后合并评估  
#  
  
set -euo pipefail  
  
# ==============================================================================  
# 🛠️ 1. 配置与环境设置  
# ==============================================================================  
  
# --- 可执行文件与库 ---  
readonly ABC_EXE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"  
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"  
readonly REWRITE_SHELL="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/run_sa.sh"  
readonly DC_RESYN_SCRIPT="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/script/from_sog/dc_resyn_delay.tcl"  
  
# --- 工作目录 ---  
readonly BASE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile"  
readonly DUMP_BASE_DIR="${BASE_DIR}/tmp/timing_rewrite_ooo"  
readonly DC_WORK_BASE_DIR="${BASE_DIR}/tmp/timing_rewrite_ooo_result"  
  
# --- 日志目录 ---  
readonly LOG_DIR="${DUMP_BASE_DIR}/logs"  
readonly MAIN_RUN_LOG="${LOG_DIR}/run_details.log"  
readonly REPORT_LOG_DIR="${LOG_DIR}/report_files"  
  
# --- 基准配置 ---  
declare BENCHMARK_GROUP  
declare BENCHMARK_NAME  
declare TARGET_EQN_FILE  
readonly BENCHMARK_DIR="${BASE_DIR}/converted_circuit_strash"  
  
# --- 综合脚本 ---  
readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; buffer; upsize; dnsize;"  
readonly FINAL_SYN_SCRIPT=$OLD_SCRIPT  
readonly EVAL_SCRIPT_FOR_EQN="st; dch; map; topo; buffer; upsize; dnsize;"  
  
# --- 重写循环配置 ---  
readonly SATURATE_TIMES_LIMIT=20
readonly PARALLEL_ANN_NUM=16  
readonly REWRITE_MODE="delay"  
# fastest-greedy-delay faster-bottom-up random-sim-ann-based-faster-bottom-up-fast-par
# readonly EXTRACT_MODE="random-sim-ann-based-faster-bottom-up-fast-par"  
readonly EXTRACT_MODE="fastest-greedy-delay"  

  
declare -A CONFIG_TEMPLATES  
CONFIG_TEMPLATES[default]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"  
CONFIG_TEMPLATES[fast]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"  
  
declare -a REWRITE_ROUNDS=(  
    "1:2:default"   # Round 1  
    "1:2:default"   # Round 2  
    "1:2:default"   # Round 3  
    "1:2:fast"      # Round 4  
    "1:2:default"   # Round 5  
    "1:5:default"   # Round 6  
    "1:2:default"   # Round 7  
    "1:2:default"   # Round 8  
    "1:2:default"   # Round 9  
    "1:2:default"   # Round 10  
)  
  
# --- 最佳指标跟踪 ---  
declare BEST_DELAY_SO_FAR=""  
declare BEST_ROUND_SO_FAR=0  
  
# --- 派生路径 ---  
declare ORI_EQN_FILE  
declare REWRITE_BASE_EQN_FILE  
declare DC_WORK_DIR  
declare SUMMARY_LOG_FILE  
  
# ==============================================================================  
# 🚀 0. 参数解析与环境设置  
# ==============================================================================  
  
setup_and_parse_args() {  
    local DEFAULT_BENCHMARK_GROUP="EPFL"  
    local DEFAULT_BENCHMARK_NAME="adder"  
  
    if [ "$#" -eq 0 ]; then  
        echo "ℹ️ 用法: $0 <BenchmarkGroup> <BenchmarkName>"  
        echo "➡️ 未提供参数，使用默认值: ${DEFAULT_BENCHMARK_GROUP}/${DEFAULT_BENCHMARK_NAME}"  
        BENCHMARK_GROUP=$DEFAULT_BENCHMARK_GROUP  
        BENCHMARK_NAME=$DEFAULT_BENCHMARK_NAME  
    elif [ "$#" -eq 2 ]; then  
        BENCHMARK_GROUP=$1  
        BENCHMARK_NAME=$2  
        echo "➡️ 运行基准: ${BENCHMARK_GROUP}/${BENCHMARK_NAME}"  
    else  
        echo "❌ 错误: 参数数量不正确。用法: $0 <BenchmarkGroup> <BenchmarkName>" >&2  
        exit 1  
    fi  
  
    TARGET_EQN_FILE="${BENCHMARK_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}.eqn"  
    if [ ! -f "$TARGET_EQN_FILE" ]; then  
        echo "❌ 错误: 找不到目标文件: $TARGET_EQN_FILE" >&2  
        exit 1  
    fi  
  
    ORI_EQN_FILE="${DUMP_BASE_DIR}/ori.eqn"  
    REWRITE_BASE_EQN_FILE="${DUMP_BASE_DIR}/rewrite_best.eqn"  
    DC_WORK_DIR="${DC_WORK_BASE_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}"  
    SUMMARY_LOG_FILE="${LOG_DIR}/synthesis_summary.log"  
  
    echo "🧹 [Step 0] 清理并创建工作目录..."  
    rm -rf "${DUMP_BASE_DIR:?}"/*  
    mkdir -p "$DUMP_BASE_DIR"  
    mkdir -p "$DC_WORK_DIR"  
    mkdir -p "$LOG_DIR"  
    mkdir -p "$REPORT_LOG_DIR"  
    rm -f "${LOG_DIR}/_tmp_metric_*.log"  
      
    echo "迭代式关键路径重写流程启动: ${BENCHMARK_GROUP}/${BENCHMARK_NAME} at $(date)" > "$MAIN_RUN_LOG"  
      
    echo "✅ [Step 0] 准备就绪。详细日志将写入: ${MAIN_RUN_LOG}"  
}  
  
# ==============================================================================  
# 🔬 2. 初始综合  
# ==============================================================================  
run_initial_synthesis() {  
    echo "🔄 [Step 2] 正在执行初始综合..."  
    cp "$TARGET_EQN_FILE" "$ORI_EQN_FILE"  
    cp "$TARGET_EQN_FILE" "$REWRITE_BASE_EQN_FILE"  
      
    # 生成初始 netlist  
    local best_netlist="${DUMP_BASE_DIR}/best_netlist.v"  
    $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1  
read_scl ${LIB_FILE};
read_eqn ${REWRITE_BASE_EQN_FILE};
if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map;
write ${best_netlist};
EOF
  
    echo "✅ [Step 2] 初始综合完成, 网表路径: ${best_netlist}"  
}
  
# ==============================================================================  
# 🔄 3. 迭代式重写循环  
# ==============================================================================  
  
# 从当前最佳 netlist 提取关键路径分区  
extract_critical_path_from_current_best() {  
    local round_num=$1  
    local sub_eqns_dir="${DUMP_BASE_DIR}/round_${round_num}_subgraph"  
      
    rm -rf "$sub_eqns_dir"  
    mkdir -p "$sub_eqns_dir"  
      
    # 直接从最佳 netlist 提取关键路径  
    local best_netlist="${DUMP_BASE_DIR}/best_netlist.v"  

    $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1  
read_scl ${LIB_FILE};
read -m ${best_netlist};
topo;
extract_critical_partition -W 5 -D 5 -o ${sub_eqns_dir} -v;
EOF
  
    if [ ! -f "${sub_eqns_dir}/subgraph_0.eqn" ] || [ ! -f "${sub_eqns_dir}/subgraph_1.eqn" ]; then  
        echo "   ... ❌ 错误: [Round $round_num] 关键路径提取失败" >&2  
        return 1  
    fi  
      
    echo "$sub_eqns_dir"  
}

# 重写关键路径并合并评估  
run_rewrite_iteration() {  
    local r=$1  
    local rewrite_config=$2  
    local num_ann_iters=$3  
      
    echo "🚀 [Round $r] 开始迭代..."  
      
    # Step 1: 从当前最佳电路提取关键路径  
    echo "   ... [Round $r] 正在从当前最佳电路提取关键路径..."  
    local sub_eqns_dir  
    sub_eqns_dir=$(extract_critical_path_from_current_best "$r")  
    if [ $? -ne 0 ]; then  
        echo "   ... ❌ [Round $r] 提取失败，跳过此轮"  
        return  
    fi  
      
    # Step 2: 重写 subgraph_0  
    echo "   ... [Round $r] 正在重写 subgraph_0..."  
    local rewrite_work_dir="$DUMP_BASE_DIR/rewrite_round_$r/subgraph_0/"  
    rm -rf "$rewrite_work_dir"  
    mkdir -p "$rewrite_work_dir"  
  
    local subgraph_0_eqn="${sub_eqns_dir}/subgraph_0.eqn"  
    local opt_eqn_file="$rewrite_work_dir/extraction-gym/rewrite_result.eqn"  
    local opt_v_file="$rewrite_work_dir/extraction-gym/rewrite_result.v"  
      
    echo -e "$rewrite_config" | bash $REWRITE_SHELL "$rewrite_work_dir" "$subgraph_0_eqn" "$num_ann_iters" >> "$MAIN_RUN_LOG" 2>&1  
  
    # Step 3: 合并重写后的 subgraph_0 和原始的 subgraph_1  
    echo "   ... [Round $r] 正在合并子电路..."  
    local optimized_subgraph_0="${sub_eqns_dir}/subgraph_0_optimized.eqn"  
      
    if [ -f "$opt_eqn_file" ]; then  
        $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1  
read_scl ${LIB_FILE}  
read_eqn ${opt_eqn_file}  
st  
write_eqn ${optimized_subgraph_0}  
EOF
    else  
        echo "   ... ❌ 错误: [Round $r] 重写失败，未找到 .eqn 文件"  
        return  
    fi  
      
    # 替换 subgraph_0 为优化后的版本  
    cp "$optimized_subgraph_0" "${sub_eqns_dir}/subgraph_0.eqn"  
      
    # 合并  
    local merged_eqn="${DUMP_BASE_DIR}/round_${r}_merged.eqn"  
    $ABC_EXE -c "read_hmetis_eqns 2 $sub_eqns_dir; st; write_eqn $merged_eqn;" >> "$MAIN_RUN_LOG" 2>&1  
      
    # Step 4: 评估合并后的完整电路  
    echo "   ... [Round $r] 正在评估合并后的完整电路..."  
    local current_delay  
    current_delay=$(extract_delay_from_eqn "$merged_eqn")  
        
    # Step 5: 判断是否接受  
    if should_accept_rewrite "$current_delay" "$r"; then  
        cp "$merged_eqn" "$REWRITE_BASE_EQN_FILE"  
        
        # 关键：同时更新最佳 netlist  
        local best_netlist="${DUMP_BASE_DIR}/best_netlist.v"  
        $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1  
read_scl ${LIB_FILE}  
read_eqn ${merged_eqn}  
${EVAL_SCRIPT_FOR_EQN}  
write ${best_netlist}  
EOF
        
        echo "   ... ✅ [Round $r] 接受此次重写，更新最佳电路和 netlist"  
    else  
        echo "   ... ❌ [Round $r] 拒绝此次重写，保持上一轮结果"  
    fi

    
    # Step 6: CEC 验证  
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
}  
  
main_rewrite_loop() {  
    echo "🔄 [Step 3] 开始执行迭代式重写循环..."  
    local step3_start_time=$(date +%s)  
      
    local num_rounds=${#REWRITE_ROUNDS[@]}  
    if [ $num_rounds -eq 0 ]; then  
        echo "⚠️ 警告: 未定义重写配置，跳过重写循环。"  
        return  
    fi  
  
    for (( r=0; r<$num_rounds; r++ )); do  
        local round_num=$((r + 1))  
        local round_config_str=${REWRITE_ROUNDS[$r]}  
          
        IFS=':' read -r np num_ann_iters config_key <<< "$round_config_str"  
          
        if [ -z "${CONFIG_TEMPLATES[$config_key]+_}" ]; then  
            echo "❌ 错误: 在 Round $round_num 中找不到配置 Key: '$config_key'" >&2  
            exit 1  
        fi  
        local rewrite_config=${CONFIG_TEMPLATES[$config_key]}  
  
        echo "================== [Round $round_num/$num_rounds] (iters=$num_ann_iters, key=$config_key) =================="  
  
        local round_start_time=$(date +%s)  
        run_rewrite_iteration "$round_num" "$rewrite_config" "$num_ann_iters"  
        local round_end_time=$(date +%s)  
        local round_duration=$((round_end_time - round_start_time))  
          
        echo "================== [Round $round_num] 完成 (耗时: ${round_duration}s | 当前最佳: ${BEST_DELAY_SO_FAR}ps @ R${BEST_ROUND_SO_FAR}) =================="  
    done  
      
    local step3_end_time=$(date +%s)  
    local step3_duration=$((step3_end_time - step3_start_time))  
      
    echo "✅ [Step 3] 所有重写循环完成。总耗时: ${step3_duration} 秒"  
}  
  
# ==============================================================================  
# 🚦 4. 生成最终网表  
# ==============================================================================  
  
run_step_4_finalize_and_cec() {  
    echo "🔄 [Step 4] 正在生成最终网表..." >&2  
      
    local best_netlist_v_path="${DUMP_BASE_DIR}/best_rewrite_result.v"  
    local temp_v_file="${DUMP_BASE_DIR}/temp_best.v"  
      
    $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1  
read_scl ${LIB_FILE}  
read_eqn ${REWRITE_BASE_EQN_FILE}  
st  
write_verilog ${temp_v_file}  
EOF
  
    sed 's/\/data1\/home\/sunbin\/workspace\/E-Graph-Syn\/Ecompile\/tmp\/timing_rewrite_ooo\/rewrite_best/test/g' $temp_v_file > "$best_netlist_v_path"  
    rm "${temp_v_file}"  
  
    if [ ! -s "$best_netlist_v_path" ]; then  
        echo "❌ 错误: 未能生成最终 Verilog 文件。" >&2  
        exit 1  
    fi  
    echo "✅ [Step 4] 最终 Verilog 已生成: ${best_netlist_v_path}" >&2  
  
    echo "$best_netlist_v_path"  
}  
  
# ==============================================================================  
# 📊 5. 最终并行综合  
# ==============================================================================  
  
run_final_synthesis() {  
    echo "🔄 [Step 5] 开始最终的并行综合与评估 (ABC + DC)..."  
  
    local ori_log="${REPORT_LOG_DIR}/ori_synthesis.log"  
    local rewrite_log="${REPORT_LOG_DIR}/rewrite_synthesis.log"  
  
    (  
$ABC_EXE <<EOF
read_scl ${LIB_FILE}  
read_eqn ${ORI_EQN_FILE}  
${FINAL_SYN_SCRIPT}  
stime;  
EOF
    ) > "$ori_log" 2>&1 &  
  
    (  
        $ABC_EXE <<EOF
read_scl ${LIB_FILE}  
read_eqn ${REWRITE_BASE_EQN_FILE};  
${EVAL_SCRIPT_FOR_EQN};  
stime;  
EOF
    ) > "$rewrite_log" 2>&1 &  
      
    run_dc_control &  
  
    wait  
    echo "✅ [Step 5] ABC 与 DC 并行综合完成。"  
}  
  
# ==============================================================================  
# 🔬 5b. 对照实验: 原始电路的 DC 综合  
# ==============================================================================  
  
run_dc_control() {  
    echo "   ... 正在运行 [Control] DC 综合 (并行)..."  
      
    local dc_control_input_v_temp="${DUMP_BASE_DIR}/temp_control_module.v"  
    local dc_control_input_v="${DUMP_BASE_DIR}/ori_abc_rtl.v"  
    local dc_control_work_dir="${DC_WORK_DIR}/control_dc"  
    local dc_control_log="${REPORT_LOG_DIR}/dc_ori_synthesis.log"  
      
    mkdir -p "$dc_control_work_dir"  
  
    $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1  
read_scl ${LIB_FILE}  
read_eqn ${ORI_EQN_FILE}  
st  
write_verilog ${dc_control_input_v_temp}  
EOF
  
    sed 's/\/data1\/home\/sunbin\/workspace\/E-Graph-Syn\/Ecompile\/tmp\/timing_rewrite_ooo\/ori/test/g' $dc_control_input_v_temp > "$dc_control_input_v"  
    rm "${dc_control_input_v_temp}"  
  
    if [ ! -s "$dc_control_input_v" ]; then  
        echo "❌ 错误: [Control] 未能生成 ABC 映射的 Verilog 文件。" >&2  
        echo "Control flow failed during Verilog generation." >> "$dc_control_log"  
        return 1  
    fi  
  
    local dc_netlist_out="${dc_control_work_dir}/dc_resyn_out_control.v"  
    local custom_args="set rtl_list ${dc_control_input_v};   
                       set dump_netlist_path $dc_netlist_out;   
                       set top_module test;"  
  
    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" >> "$MAIN_RUN_LOG" 2>&1  
  
    if [ ! -s "$dc_netlist_out" ]; then  
        echo "❌ 错误: [Control] DC 未能生成网表文件。" >&2  
        echo "Control flow failed during DC synthesis." >> "$dc_control_log"  
        return 1  
    fi  
  
    $ABC_EXE <<EOF >> "$dc_control_log" 2>&1  
read_scl ${LIB_FILE}  
read -m ${dc_netlist_out}  
topo; stime  
EOF
}  
  
# ==============================================================================  
# 🏭 6. Design Compiler (DC) 再综合  
# ==============================================================================  
  
run_dc_resynthesis() {  
    local best_rewrite_netlist_path=$1  
      
    echo "🔄 [Step 6] 开始 Design Compiler (DC) 再综合..."  
    mkdir -p "$DC_WORK_DIR"  
  
    local dc_input_netlist_temp="${DC_WORK_DIR}/temp_rewrite_module.v"  
    local dc_input_netlist="${DC_WORK_DIR}/rewrite_result_best.v"  
      
    cp "$best_rewrite_netlist_path" "$dc_input_netlist_temp"  
    sed 's/\/data1\/home\/sunbin\/workspace\/E-Graph-Syn\/Ecompile\/tmp\/timing_rewrite_ooo\/rewrite_best/test/g' $dc_input_netlist_temp > "$dc_input_netlist"  
    rm "${dc_input_netlist_temp}"  
  
    local dc_netlist_out="${DC_WORK_DIR}/dc_resyn_out.v"  
    local dc_eqn_out="${DC_WORK_DIR}/dc_resyn_out.eqn"  
      
    local custom_args="set rtl_list ${dc_input_netlist};   
                       set dump_netlist_path $dc_netlist_out;   
                       set top_module test;"  
  
    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" >> "$MAIN_RUN_LOG" 2>&1  
  
    local dc_dc_map_log="${REPORT_LOG_DIR}/dc_resyn_dc_mapping.log"  
    $ABC_EXE <<EOF > "$dc_dc_map_log" 2>&1  
read_scl ${LIB_FILE}  
read -m ${dc_netlist_out}  
topo; stime  
st  
short_names  
write_eqn ${dc_eqn_out}  
EOF
      
    local dc_abc_map_log="${REPORT_LOG_DIR}/dc_resyn_abc_mapping.log"  
    $ABC_EXE <<EOF > "$dc_abc_map_log" 2>&1  
read_scl ${LIB_FILE}  
read_eqn ${dc_eqn_out}  
${FINAL_SYN_SCRIPT}  
stime;  
EOF
  
    echo "✅ [Step 6] DC 再综合完成。"  
}  
  
# ==============================================================================  
# 📋 7. 报告结果  
# ==============================================================================  
  
report_results() {  
    echo "📊 [Step 7] 生成综合结果总结..."  
      
    rm -f "$SUMMARY_LOG_FILE"  
    {  
        echo "=================================================="  
        echo " 综合结果总结: ${BENCHMARK_GROUP}/${BENCHMARK_NAME} "  
        echo "=================================================="  
        echo  
        echo "🏆 最佳结果来自: Round ${BEST_ROUND_SO_FAR}, Delay=${BEST_DELAY_SO_FAR}ps"  
        echo "   (注意: 每轮迭代提取关键路径并重写)"  
        echo  
        echo ">>> 1. 原始电路 (ABC 映射)"  
        grep 'WireLoad' "${REPORT_LOG_DIR}/ori_synthesis.log" | tail -n 1  
        echo "--------------------------------------------------"  
        echo ">>> 2. 重写后电路 (ABC 映射)"  
        grep 'WireLoad' "${REPORT_LOG_DIR}/rewrite_synthesis.log" | tail -n 1  
        echo "--------------------------------------------------"  
        echo ">>> 3. DC 再综合电路 (DC 映射)"  
        grep 'WireLoad' "${REPORT_LOG_DIR}/dc_resyn_dc_mapping.log" | tail -n 1  
        echo "--------------------------------------------------"  
        echo ">>> 4. DC 再综合电路 (ABC 重新映射)"  
        grep 'WireLoad' "${REPORT_LOG_DIR}/dc_resyn_abc_mapping.log" | tail -n 1  
        echo "--------------------------------------------------"  
        echo ">>> 5. 原始电路 (DC 映射) [对照组]"  
        grep 'WireLoad' "${REPORT_LOG_DIR}/dc_ori_synthesis.log" | tail -n 1  
        echo "=================================================="  
  
    } | tee "$SUMMARY_LOG_FILE"  
      
    echo "✅ [Step 7] 报告完成。摘要已保存到: ${SUMMARY_LOG_FILE}"  
}  
  
# ==============================================================================  
# 📏 评估辅助函数  
# ==============================================================================  
  
extract_delay_from_verilog() {  
    local v_file=$1  
    local temp_log="${LOG_DIR}/_tmp_metric_v.log"   
      
    $ABC_EXE <<EOF > "$temp_log" 2>&1  
read_scl ${LIB_FILE};  
read -m ${v_file};  
topo; stime;  
EOF
      
    grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1  
}  
  
extract_delay_from_eqn() {  
    local eqn_file=$1  
    local temp_log="${LOG_DIR}/_tmp_metric_eqn.log"  
      
    $ABC_EXE <<EOF > "$temp_log" 2>&1  
read_scl ${LIB_FILE};  
read_eqn ${eqn_file};  
${EVAL_SCRIPT_FOR_EQN};  
stime;  
EOF
      
    grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1  
}  
  
should_accept_rewrite() {  
    local current_delay=$1  
    local current_round_num=$2  
      
    if [ -z "$current_delay" ]; then  
        echo "   ... ⚠️ 警告: 无法提取当前延迟,保守地拒绝此次重写" >&2  
        return 1  
    fi  
      
    if [ -z "$BEST_DELAY_SO_FAR" ]; then  
        BEST_DELAY_SO_FAR="$current_delay"  
        BEST_ROUND_SO_FAR=$current_round_num  
        echo "   ... ✅ [Round $current_round_num] 初始化最佳指标: Delay=${BEST_DELAY_SO_FAR}ps"  
        return 0  
    fi  
      
    local is_better=$(echo "$current_delay < $BEST_DELAY_SO_FAR" | bc -l)  
      
    if [ "$is_better" -eq 1 ]; then  
        local improvement=$(echo "scale=2; ($BEST_DELAY_SO_FAR - $current_delay) / $BEST_DELAY_SO_FAR * 100" | bc)  
        echo "   ... ✅ 改进: ${current_delay}ps < ${BEST_DELAY_SO_FAR}ps (改善 ${improvement}%)"  
        BEST_DELAY_SO_FAR="$current_delay"  
        BEST_ROUND_SO_FAR=$current_round_num  
        return 0  
    else  
        local degradation=$(echo "scale=2; ($current_delay - $BEST_DELAY_SO_FAR) / $BEST_DELAY_SO_FAR * 100" | bc)  
        echo "   ... ❌ 退化: ${current_delay}ps >= ${BEST_DELAY_SO_FAR}ps (恶化 ${degradation}%)"  
        return 1  
    fi  
}  
  
# ==============================================================================  
# 🚀 主执行流程  
# ==============================================================================  
  
main() {  
    setup_and_parse_args "$@"  
      
    echo "--- 启动迭代式关键路径重写流程 for ${BENCHMARK_GROUP}/${BENCHMARK_NAME} ---"  
  
    run_initial_synthesis  
      
    local initial_delay  
    initial_delay=$(extract_delay_from_eqn "$REWRITE_BASE_EQN_FILE")  
    BEST_DELAY_SO_FAR=$initial_delay  
    BEST_ROUND_SO_FAR=0  
    echo "📊 初始电路延迟: Delay=${BEST_DELAY_SO_FAR}ps"  
  
    main_rewrite_loop  
  
    local best_netlist_v_path  
    best_netlist_v_path=$(run_step_4_finalize_and_cec)  
  
    run_final_synthesis  
  
    run_dc_resynthesis "$best_netlist_v_path"  
  
    report_results  
      
    echo "--- 流程执行完毕 ---"  
}  
  
# --- 运行主函数 ---  
main "$@"