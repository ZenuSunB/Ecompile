#!/usr/bin/env bash
#
# 自动化电路重写、综合和评估流程 (v5 - 极简日志)
#
# 变更日志 (v5):
# 1. [日志] 移除了 v4 中大部分打印到终端的次要 echo 语句。
# 2. [日志] 终端现在只显示高级步骤 (Step/Round)、关键决策 (改进/退化) 和最终报告。
# 3. [日志] 所有详细日志仍在 ${LOG_DIR} 中。
#

# --- 脚本控制 ---
set -euo pipefail

# ==============================================================================
# 🛠️ 1. 配置与环境设置 (不变)
# ==============================================================================

# --- 可执行文件与库 (只读) ---
readonly ABC_EXE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
readonly HMETIS_EXE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/hmetis"
readonly SHMETIS_EXE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/shmetis"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly REWRITE_SHELL="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/run_sa.sh"
readonly DC_RESYN_SCRIPT="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/script/from_sog/dc_resyn.tcl"

# --- 工作目录 ---
readonly BASE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile"
readonly DUMP_BASE_DIR="${BASE_DIR}/tmp/hmetis"
readonly DC_WORK_BASE_DIR="${BASE_DIR}/tmp/tmp"

# --- [v4] 日志目录 ---
readonly LOG_DIR="${DUMP_BASE_DIR}/logs"
readonly MAIN_RUN_LOG="${LOG_DIR}/run_details.log" # 存储所有次要/详细日志
readonly REPORT_LOG_DIR="${LOG_DIR}/report_files"  # 存储用于 'grep' 报告的日志

# --- 基准配置 (通过命令行参数设置) ---
declare BENCHMARK_GROUP
declare BENCHMARK_NAME
declare TARGET_EQN_FILE
readonly BENCHMARK_DIR="${BASE_DIR}/converted_circuit_strash"

# --- 综合脚本 ---
readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"
readonly DELAY_ENGINE="b; if -g -K 6; st; b; if -y -K 6; st; b; rw -lz; b; rw -lz; b; if -y -K 8; st; b;"
readonly UTRLA_DELAY="strash; ${DELAY_ENGINE}; ${DELAY_ENGINE}; ${DELAY_ENGINE}; dch -f; map -r; upsize; topo; upsize; topo; upsize; topo; buffer; topo; upsize; topo;"
readonly UTRLA_AREA="strash;fraig_store;&compress2;fraig_store;&drwsat2;fraig_store;fraig_restore;amap;"

readonly FINAL_SYN_SCRIPT=$OLD_SCRIPT
readonly EVAL_SCRIPT_FOR_EQN="st; dch; map; topo; upsize; dnsize;"

# --- 重写循环配置 ---
readonly SATURATE_TIMES_LIMIT=10
readonly PARALLEL_ANN_NUM=16
readonly REWRITE_MODE="delay"
readonly EXTRACT_MODE="random-sim-ann-based-faster-bottom-up-fast-par"

declare -A CONFIG_TEMPLATES
CONFIG_TEMPLATES[default]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"
CONFIG_TEMPLATES[fast]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"
CONFIG_TEMPLATES[wide]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"

# declare -a REWRITE_ROUNDS=(
#     "1:2:default"   # Round 1
#     "1:2:default"   # Round 2
#     "1:2:default"   # Round 3
#     "1:2:fast"      # Round 4
#     "1:2:default"   # Round 5
#     "1:5:default"   # Round 6
#     "1:2:default"   # Round 7
#     "1:2:default"   # Round 8
#     "1:2:default"   # Round 9
#     "1:2:default"   # Round 10
#     "1:2:default"   # Round 11
#     "1:2:default"   # Round 12
#     "1:2:default"   # Round 13
#     "1:2:default"   # Round 14
#     "1:2:default"   # Round 15
# )
declare -a REWRITE_ROUNDS=(
    "1:2:default"   # Round 1: np=1, iter=2
    "2:2:default"   # Round 2: np=2, iter=2
    "1:2:default"   # Round 3: np=1, iter=2
    "4:2:fast"      # Round 4: np=4, iter=2 
    "1:2:default"   # Round 5: np=1, iter=2
    "8:5:default"   # Round 6: np=8, iter=5
    "1:2:default"   # Round 7: np=1, iter=2
    "16:2:default"   # Round 8: np=16, iter=2
    "1:2:default"   # Round 9: np=1, iter=2
    "8:2:default"   # Round 10: np=8, iter=2
    "1:2:default"   # Round 11: np=1, iter=2
    "4:2:default"   # Round 12: np=4, iter=2
    "1:2:default"   # Round 13: np=1, iter=2
    "2:2:default"   # Round 14: np=2, iter=2
    "1:2:default"   # Round 15: np=1, iter=2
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
# 🚀 0. 参数解析与环境设置 (不变)
# ==============================================================================

setup_and_parse_args() {
    local DEFAULT_BENCHMARK_GROUP="EPFL"
    local DEFAULT_BENCHMARK_NAME="adder"

    if [ "$#" -eq 0 ]; then
        echo "ℹ️ 用法: $0 <BenchmarkGroup> <BenchmarkName> (例如: $0 EPFL adder)"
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
    
    echo "E-Graph 综合流程启动: ${BENCHMARK_GROUP}/${BENCHMARK_NAME} at $(date)" > "$MAIN_RUN_LOG"
    
    echo "✅ [Step 0] 准备就绪。详细日志将写入: ${MAIN_RUN_LOG}"
}

# ==============================================================================
# 🔬 2. 初始综合 (不变)
# ==============================================================================

run_initial_synthesis() {
    echo "🔄 [Step 2] 正在执行初始综合: ${TARGET_EQN_FILE}"
    cp "$TARGET_EQN_FILE" "$ORI_EQN_FILE"

    $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1
read_scl ${LIB_FILE}
read_eqn ${TARGET_EQN_FILE}
if -K 6 -g -C 8
st; dch; map;
st; dch; map;
st; dch; map;
st;
write_eqn ${REWRITE_BASE_EQN_FILE}
EOF

    if [ ! -s "$REWRITE_BASE_EQN_FILE" ]; then
        echo "❌ 错误: 初始综合失败。未生成 ${REWRITE_BASE_EQN_FILE}。" >&2
        echo "   请查看日志: ${MAIN_RUN_LOG}" >&2
        exit 1
    fi

    echo "✅ [Step 2] 初始综合完成。"
}

# ==============================================================================
# 🔄 3. 重写循环 (日志简化)
# ==============================================================================

# --- 辅助函数: 全电路重写 (np=1) ---
run_rewrite_full() {
    local r=$1
    local rewrite_config=$2
    local num_ann_iters=$3
    
    local rewrite_work_dir="$DUMP_BASE_DIR/rewrite_round_$r/subgraph_0/"
    rm -rf "$DUMP_BASE_DIR/rewrite.hgr*"
    rm -rf "$rewrite_work_dir"
    mkdir -p "$rewrite_work_dir"

    local opt_eqn_file="$rewrite_work_dir/extraction-gym/rewrite_result.eqn"
    local opt_v_file="$rewrite_work_dir/extraction-gym/rewrite_result.v"
    
    echo "🚀 [Round $r] 启动全电路重写 (np=1)..."
    echo -e "$rewrite_config" | bash $REWRITE_SHELL "$rewrite_work_dir" "$REWRITE_BASE_EQN_FILE" "$num_ann_iters" >> "$MAIN_RUN_LOG" 2>&1

    local current_delay
    if [ -f "$opt_v_file" ]; then
        # [日志 v5] 移除 "正在使用..."
        current_delay=$(extract_delay_from_verilog "$opt_v_file")
    elif [ -f "$opt_eqn_file" ]; then
        echo "   ... ⚠️ 警告: [Round $r] 未找到 .v 文件, 回退到 .eqn 评估"
        current_delay=$(extract_delay_from_eqn "$opt_eqn_file")
    else
        echo "   ... ❌ 错误: [Round $r] 重写失败, 未找到 .v 或 .eqn 文件。"
        echo "   ... ❌ [Round $r] 拒绝此次重写, 保持上一轮结果"
        return
    fi
    
    if should_accept_rewrite "$current_delay" "$r"; then
        # [日志 v5] 移除 "正在 strash..."
        $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1
read_scl ${LIB_FILE}
read_eqn ${opt_eqn_file}
st
write_eqn ${REWRITE_BASE_EQN_FILE}
EOF
        # 决策已在 should_accept_rewrite 中打印
    else
        # 决策已在 should_accept_rewrite 中打印
        : # no-op
    fi

    # [日志 v5] 移除 "正在进行 CEC..."
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
}

# --- 辅助函数: 分区重写 (np>1) ---
run_rewrite_partitioned() {
    local r=$1
    local rewrite_config=$2
    local num_ann_iters=$3
    local num_partitions=$4

    echo "🚀 [Round $r] 启动分区重写 (np=${num_partitions})..."

    # ... (Step 0 - 动态调整分区数) ...
    local num_ori_eqn_lines=$(wc -l < "$TARGET_EQN_FILE")
    local min_partition_size=40
    local min_num_partitions=$(( num_ori_eqn_lines / min_partition_size ))
    [ $min_num_partitions -lt 2 ] && min_num_partitions=2
    if [ $min_num_partitions -lt $num_partitions ]; then
        num_partitions=$min_num_partitions
        # [日志 v5] 移除 "分区数调整为..."
    fi

    # Step 1: 清理目录
    local rewrite_work_dir="$DUMP_BASE_DIR/rewrite_round_$r/"
    local sub_eqns_dir="$rewrite_work_dir/sub_eqns/"
    rm -rf "$DUMP_BASE_DIR/rewrite.hgr"*
    rm -rf "$rewrite_work_dir"
    mkdir -p "$sub_eqns_dir"

    # Step 2-4:
    $ABC_EXE -c "read_eqn $REWRITE_BASE_EQN_FILE; st; write_hmetis_ir $DUMP_BASE_DIR/rewrite.hgr;" >> "$MAIN_RUN_LOG" 2>&1
    $SHMETIS_EXE "$DUMP_BASE_DIR/rewrite.hgr" "$num_partitions" 10 >> "$MAIN_RUN_LOG" 2>&1
    $ABC_EXE -c "read_eqn $REWRITE_BASE_EQN_FILE; st; read_hmetis_part $DUMP_BASE_DIR/rewrite.hgr.part.$num_partitions $sub_eqns_dir;" >> "$MAIN_RUN_LOG" 2>&1

    # Step 4.1: 并行重写子电路
    # [日志 v5] 移除 "正在并行重写..."
    for (( i=0; i<$num_partitions; i++ )); do
        (
            local sub_eqn_file="$sub_eqns_dir/subgraph_${i}.eqn"
            local sub_rewrite_work_dir="$rewrite_work_dir/subgraph_${i}"
            local sub_opt_eqn_file="$sub_rewrite_work_dir/extraction-gym/rewrite_result.eqn"
            local log_file="${LOG_DIR}/round_${r}_subgraph_${i}.log"

            rm -rf "$sub_rewrite_work_dir"
            mkdir -p "$sub_rewrite_work_dir"
            echo -e "$rewrite_config" | bash $REWRITE_SHELL "$sub_rewrite_work_dir" "$sub_eqn_file" "$num_ann_iters" > "$log_file" 2>&1
            cp -f "$sub_opt_eqn_file" "$sub_eqn_file"
        ) &
    done
    wait
    # [日志 v5] 移除 "并行重写完成。"

    # Step 5 & 6: 合并子电路
    local merged_eqn="$DUMP_BASE_DIR/rewrite_candidate.eqn"
    $ABC_EXE -c "read_hmetis_eqns $num_partitions $sub_eqns_dir; st; write_eqn $merged_eqn;" >> "$MAIN_RUN_LOG" 2>&1
    
    # [日志 v5] 移除 "正在使用..."
    local current_delay=$(extract_delay_from_eqn "$merged_eqn")

    if should_accept_rewrite "$current_delay" "$r"; then
        mv "$merged_eqn" "$REWRITE_BASE_EQN_FILE"
    else
        rm -f "$merged_eqn"
    fi

    # [日志 v5] 移除 "正在进行 CEC..."
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
}

# --- 主循环函数 (不变) ---
main_rewrite_loop() {
    echo "🔄 [Step 3] 开始执行重写循环..."
    local step3_start_time=$(date +%s) # [计时] Step 3 总计时开始
    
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

        echo "================== [Round $round_num/$num_rounds] $np 分区 (iters=$num_ann_iters, key=$config_key) =================="

        local round_start_time=$(date +%s) # [计时] 单轮计时开始

        if [ "$np" -eq 1 ]; then
            run_rewrite_full "$round_num" "$rewrite_config" "$num_ann_iters"
        else
            run_rewrite_partitioned "$round_num" "$rewrite_config" "$num_ann_iters" "$np"
        fi
        
        local round_end_time=$(date +%s) # [计时] 单轮计时结束
        local round_duration=$((round_end_time - round_start_time))
        
        # [计时] 更新日志以包含耗时
        echo "================== [Round $round_num] 完成 (耗时: ${round_duration}s | 当前最佳: ${BEST_DELAY_SO_FAR}ps @ R${BEST_ROUND_SO_FAR}) =================="
    done
    
    local step3_end_time=$(date +%s) # [计时] Step 3 总计时结束
    local step3_duration=$((step3_end_time - step3_start_time))
    
    # [计时] 更新日志以包含总耗时
    echo "✅ [Step 3] 所有重写循环完成。总耗时: ${step3_duration} 秒"
}

# ==============================================================================
# 🚦 4. 生成最终网表并执行 CEC (不变)
# ==============================================================================

run_step_4_finalize_and_cec() {
    # [修复] 所有状态日志必须重定向到 stderr (>&2)
    # 这样它们才能显示在终端上，但不会被 $(...) 捕获
    
    echo "🔄 [Step 4] 正在从最佳 .eqn ($REWRITE_BASE_EQN_FILE) 生成最终 Verilog 网表..." >&2
    local best_netlist_v_path="${DUMP_BASE_DIR}/best_rewrite_result.v"
    local temp_v_file="${DUMP_BASE_DIR}/temp_best.v"
    
    $ABC_EXE <<EOF >> "$MAIN_RUN_LOG" 2>&1
read_scl ${LIB_FILE}
read_eqn ${REWRITE_BASE_EQN_FILE}
st
write_verilog ${temp_v_file}
EOF

    local original_module_name=$(sed -n 's/module \([^ ]*\).*/\1/p' "${temp_v_file}" | head -1)
    if [ -z "$original_module_name" ]; then
        echo "❌ 错误: 无法在 ${temp_v_file} 中找到原始模块名 (sed 提取失败)" >&2
        exit 1
    fi
    sed "s#module ${original_module_name}#module test#" "${temp_v_file}" > "$best_netlist_v_path"
    
    rm "${temp_v_file}"

    if [ ! -s "$best_netlist_v_path" ]; then
        echo "❌ 错误: 未能从 $REWRITE_BASE_EQN_FILE 生成 Verilog 文件。" >&2
        exit 1
    fi
    echo "✅ [Step 4] 最佳 Verilog 已生成: ${best_netlist_v_path}" >&2

    # echo "🔄 [Step 4b] 正在对*最佳*结果执行最终等价性检查 (CEC)..." >&2
    # $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
    # echo "✅ [Step 4b] CEC 完成。" >&2

    # [修复] 这是*唯一*应该打印到 stdout 的东西
    # 它将被 main() 中的 $(...) 捕获
    echo "$best_netlist_v_path"
}

# ==============================================================================
# 📊 5. 最终并行综合 (日志简化)
# ==============================================================================

run_final_synthesis() {
    echo "🔄 [Step 5] 开始最终的并行综合与评估 (ABC + DC)..."

    local ori_log="${REPORT_LOG_DIR}/ori_synthesis.log"
    local rewrite_log="${REPORT_LOG_DIR}/rewrite_synthesis.log"

    # [日志 v5] 移除 "正在综合..."
    (
$ABC_EXE <<EOF
read_scl ${LIB_FILE}
read_eqn ${ORI_EQN_FILE}
${FINAL_SYN_SCRIPT}
stime -p;
EOF
    ) > "$ori_log" 2>&1 &

    # [日志 v5] 移除 "正在综合..."
    (
        $ABC_EXE <<EOF
read_scl ${LIB_FILE}
read_eqn ${REWRITE_BASE_EQN_FILE};
${EVAL_SCRIPT_FOR_EQN};
stime -p;
EOF
    ) > "$rewrite_log" 2>&1 &
    
    run_dc_control &

    # [日志 v5] 移除 "等待..."
    wait
    echo "✅ [Step 5] ABC 与 DC 并行综合完成。"
}

# ==============================================================================
# 🔬 5b. 对照实验: 原始电路的 DC 综合 (日志简化)
# ==============================================================================

run_dc_control() {
    # [日志 v5] 简化启动信息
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

    local original_module_name=$(sed -n 's/module \([^ ]*\).*/\1/p' "${dc_control_input_v_temp}" | head -1)
    if [ -z "$original_module_name" ]; then
        echo "❌ 错误: [Control] 无法在 ${dc_control_input_v_temp} 中找到原始模块名" >&2
        echo "Control flow failed: Verilog module name not found." > "$dc_control_log"
        return 1
    fi
    sed "s#module ${original_module_name}#module test#" "${dc_control_input_v_temp}" > "$dc_control_input_v"
    rm "${dc_control_input_v_temp}"

    if [ ! -s "$dc_control_input_v" ]; then
        echo "❌ 错误: [Control] 未能生成 ABC 映射的 Verilog 文件。" >&2
        echo "Control flow failed during Verilog generation." > "$dc_control_log"
        return 1
    fi

    local dc_netlist_out="${dc_control_work_dir}/dc_resyn_out_control.v"
    local custom_args="set rtl_list ${dc_control_input_v}; 
                       set dump_netlist_path $dc_netlist_out; 
                       set top_module test;"

    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" >> "$MAIN_RUN_LOG" 2>&1

    if [ ! -s "$dc_netlist_out" ]; then
        echo "❌ 错误: [Control] DC 未能生成网表文件。" >&2
        echo "Control flow failed during DC synthesis." > "$dc_control_log"
        return 1
    fi

    $ABC_EXE <<EOF > "$dc_control_log" 2>&1
read_scl ${LIB_FILE}
read -m ${dc_netlist_out}
topo; stime -p
EOF

    # [日志 v5] 移除 "DC 综合完成。" (由 Step 5 统一报告)
}

# ==============================================================================
# 🏭 6. Design Compiler (DC) 再综合 (日志简化)
# ==============================================================================

run_dc_resynthesis() {
    local best_rewrite_netlist_path=$1
    local best_rewrite_eqn_path=$2
    
    echo "🔄 [Step 6] 开始 Design Compiler (DC) 再综合 (基于*最佳*结果)..."
    mkdir -p "$DC_WORK_DIR"

    local dc_input_netlist_temp="${DC_WORK_DIR}/temp_rewrite_module.v"
    local dc_input_netlist="${DC_WORK_DIR}/rewrite_result_best.v"
    
    cp "$best_rewrite_netlist_path" "$dc_input_netlist_temp"
    
    local original_module_name=$(sed -n 's/module \([^ ]*\).*/\1/p' "${dc_input_netlist_temp}" | head -1)
    if [ -z "$original_module_name" ]; then
        echo "❌ 错误: [DC Resyn] 无法在 ${dc_input_netlist_temp} 中找到原始模块名" >&2
        return 1
    fi
    sed "s#module ${original_module_name}#module test#" "${dc_input_netlist_temp}" > "$dc_input_netlist"
    rm "${dc_input_netlist_temp}"

    cp "$best_rewrite_eqn_path" "${DC_WORK_DIR}/rewrite_result_best.eqn"

    local dc_netlist_out="${DC_WORK_DIR}/dc_resyn_out.v"
    local dc_eqn_out="${DC_WORK_DIR}/dc_resyn_out.eqn"
    
    local custom_args="set rtl_list ${dc_input_netlist}; 
                       set dump_netlist_path $dc_netlist_out; 
                       set top_module test;"

    # [日志 v5] 移除 "正在运行 DC..."
    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" >> "$MAIN_RUN_LOG" 2>&1

    local dc_dc_map_log="${REPORT_LOG_DIR}/dc_resyn_dc_mapping.log"
    # [日志 v5] 移除 "正在评估..."
    $ABC_EXE <<EOF > "$dc_dc_map_log" 2>&1
read_scl ${LIB_FILE}
read -m ${dc_netlist_out}
topo; stime -p
st
short_names
write_eqn ${dc_eqn_out}
EOF
    
    local dc_abc_map_log="${REPORT_LOG_DIR}/dc_resyn_abc_mapping.log"
    # [日志 v5] 移除 "正在评估..."
    $ABC_EXE <<EOF > "$dc_abc_map_log" 2>&1
read_scl ${LIB_FILE}
read_eqn ${dc_eqn_out}
${FINAL_SYN_SCRIPT}
stime -p;
EOF

    echo "✅ [Step 6] DC 再综合完成。"
}

# ==============================================================================
# 📋 7. 报告结果 (不变)
# ==============================================================================

report_results() {
    echo "📊 [Step 7] 生成综合结果总结..."
    
    rm -f "$SUMMARY_LOG_FILE"
    {
        echo "=================================================="
        echo " 综合结果总结: ${BENCHMARK_GROUP}/${BENCHMARK_NAME} "
        echo "=================================================="
        echo
        echo "🏆 最佳结果来自: Round ${BEST_ROUND_SO_FAR}, Delay=${BEST_DELAY_SO_FAR}ps (基于循环内部评估)"
        echo "   (注意: 以下是基于 FINAL_SYN_SCRIPT 和 DC 的最终报告)"
        echo
        echo ">>> 1. 原始电路 (ABC 映射)"
        grep 'WireLoad' "${REPORT_LOG_DIR}/ori_synthesis.log" | tail -n 1
        echo "--------------------------------------------------"
        echo ">>> 2. 重写后电路 (ABC 映射, 基于*最佳* .v 网表)"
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
# 📏 评估辅助函数 (日志缩进)
# ==============================================================================

extract_delay_from_verilog() {
    local v_file=$1
    local temp_log="${LOG_DIR}/_tmp_metric_v.log" 
    
    $ABC_EXE <<EOF > "$temp_log" 2>&1
read_scl ${LIB_FILE};
read -m ${v_file};
topo; stime -p;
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
stime -p;
EOF
    
    grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1
}

should_accept_rewrite() {
    local current_delay=$1
    local current_round_num=$2
    
    if [ -z "$current_delay" ]; then
        # [日志 v5] 缩进
        echo "   ... ⚠️ 警告: 无法提取当前延迟,保守地拒绝此次重写" >&2
        return 1
    fi
    
    if [ -z "$BEST_DELAY_SO_FAR" ]; then
        BEST_DELAY_SO_FAR="$current_delay"
        BEST_ROUND_SO_FAR=$current_round_num
        # [日志 v5] 缩进
        echo "   ... ✅ [Round $current_round_num] 初始化最佳指标: Delay=${BEST_DELAY_SO_FAR}ps"
        return 0
    fi
    
    local is_better=$(echo "$current_delay < $BEST_DELAY_SO_FAR" | bc -l)
    
    if [ "$is_better" -eq 1 ]; then
        local improvement=$(echo "scale=2; ($BEST_DELAY_SO_FAR - $current_delay) / $BEST_DELAY_SO_FAR * 100" | bc)
        # [日志 v5] 缩进
        echo "   ... ✅ 改进: ${current_delay}ps < ${BEST_DELAY_SO_FAR}ps (改善 ${improvement}%)"
        BEST_DELAY_SO_FAR="$current_delay"
        BEST_ROUND_SO_FAR=$current_round_num
        return 0
    else
        local degradation=$(echo "scale=2; ($current_delay - $BEST_DELAY_SO_FAR) / $BEST_DELAY_SO_FAR * 100" | bc)
        # [日志 v5] 缩进
        echo "   ... ❌ 退化: ${current_delay}ps >= ${BEST_DELAY_SO_FAR}ps (恶化 ${degradation}%)"
        return 1
    fi
}

# ==============================================================================
# 🚀 主执行流程 (日志简化)
# ==============================================================================

main() {
    setup_and_parse_args "$@"
    
    echo "--- 启动 E-Graph 综合流程 for ${BENCHMARK_GROUP}/${BENCHMARK_NAME} ---"

    run_initial_synthesis
    
    # [日志 v5] 合并 "正在计算" 和 "结果"
    local initial_delay
    initial_delay=$(extract_delay_from_eqn "$REWRITE_BASE_EQN_FILE")
    BEST_DELAY_SO_FAR=$initial_delay
    BEST_ROUND_SO_FAR=0
    echo "📊 初始基准 (EVAL_SCRIPT_FOR_EQN) 计算完毕: Delay=${BEST_DELAY_SO_FAR}ps"

    main_rewrite_loop

    local best_netlist_v_path
    best_netlist_v_path=$(run_step_4_finalize_and_cec)

    run_final_synthesis

    run_dc_resynthesis "$best_netlist_v_path" "$REWRITE_BASE_EQN_FILE"

    report_results
    
    echo "--- 流程执行完毕 ---"
}

# --- 运行主函数 ---
main "$@"