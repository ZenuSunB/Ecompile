#!/usr/bin/env bash
#
# 自动化电路重写、综合和评估流程
#
# 此脚本执行以下步骤:
# 1. 设置所有路径、参数和基准。
# 2. 对原始电路进行初始综合，作为重写的基础。
# 3. 循环执行一系列重写配置（全电路或分区）。
# 4. 对最终的重写电路进行等价性检查 (CEC)。
# 5. 并行综合“原始”电路和“重写后”的电路以进行比较。
# 6. (可选) 使用 Design Compiler (DC) 对重写后的网表进行再综合。
# 7. 生成并打印所有综合结果的摘要。
#

# --- 脚本控制 ---
# -e: 如果命令失败，立即退出
# -u: 将未设置的变量视为错误
# -o pipefail: 如果管道中的任何命令失败，则整个管道失败
set -euo pipefail

# ==============================================================================
# 🛠️ 1. 配置与环境设置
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

# --- 基准配置 (在此处修改以运行不同的测试) ---
readonly BENCHMARK_DIR="${BASE_DIR}/converted_circuit_strash"
readonly BENCHMARK_GROUP="EPFL"
readonly BENCHMARK_NAME="adder" # 例如: adder, arbiter, sin, multiplier, square
readonly TARGET_EQN_FILE="${BENCHMARK_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}.eqn"

# --- 重写循环配置 ---
readonly SATURATE_TIMES_LIMIT=20
readonly PARALLEL_ANN_NUM=16
readonly REWRITE_MODE="delay"
# 可选项: "faster-bottom-up", "random-sim-ann-based-faster-bottom-up-fast-par"
readonly EXTRACT_MODE="random-sim-ann-based-faster-bottom-up-fast-par"
readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"
readonly DELAY_ENGINE="b; if -g -K 6; st; b; if -y -K 6; st; b; rw -lz; b; rw -lz; b; if -y -K 8; st; b;"
readonly UTRLA_DELAY="strash; ${DELAY_ENGINE}; ${DELAY_ENGINE}; ${DELAY_ENGINE}; dch -f; map -r; upsize; topo; upsize; topo; upsize; topo; buffer; topo; upsize; topo;"
readonly UTRLA_AREA="strash;fraig_store;&compress2;fraig_store;&drwsat2;fraig_store;fraig_restore;amap;"
if [ "$REWRITE_MODE" == "delay" ]; then
    ABC_SCRIPT=$OLD_SCRIPT
else
    ABC_SCRIPT=$UTRLA_AREA
fi
# 配置重写循环
# 每个列表中的元素通过索引一一对应
declare -a REWRITE_CONFIGS
declare -a NUM_PARTITIONS_LIST
declare -a NUM_ANN_ITERS_LIST
# --- 最佳指标跟踪 ---  
declare BEST_DELAY=""           # 最佳延迟(ps)  
declare BEST_AREA=""            # 最佳面积  
declare BEST_EQN_FILE=""        # 最佳结果的eqn文件路径  
declare BEST_ROUND=0            # 达到最佳结果的轮次

setup_rewrite_configs() {
    local config1="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"
    # local config2="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n32\n0.8\n"

    REWRITE_CONFIGS=(
        "${config1}" "${config1}" "${config1}" "${config1}" "${config1}" "${config1}" "${config1}"  "${config1}"  "${config1}"  "${config1}"  "${config1}"  "${config1}"  "${config1}"  "${config1}"  "${config1}" 
        # "${config2}"
    )
    NUM_PARTITIONS_LIST=(
        1 2 1 2 1 2 1 2 1 2 1 2 1 2 1
        # 5
    )
    NUM_ANN_ITERS_LIST=(
        2 2 2 2 2 2 2 2 2 2 2 2 2 2 2
        # 20
    )
}

# --- 派生路径 (在 main 中设置) ---
declare ORI_EQN_FILE
declare REWRITE_BASE_EQN_FILE
declare DC_WORK_DIR
declare SUMMARY_LOG_FILE

# ==============================================================================
# 🔬 2. 初始综合
# ==============================================================================

initial_synthesis() {
    echo "🔄 [Step 2] 正在执行初始综合: ${TARGET_EQN_FILE}"
    
    # 复制初始电路文件到 dump 目录作为参考
    cp "$TARGET_EQN_FILE" "$ORI_EQN_FILE"

    # 运行初始映射以获得用于重写的基础网表
    $ABC_EXE <<EOF > /dev/null 2>&1
read_scl ${LIB_FILE}
read_eqn ${TARGET_EQN_FILE}
if -K 6 -g -C 8
st; dch; map;
st; dch; map;
st; dch; map;
st;
write_eqn ${REWRITE_BASE_EQN_FILE}
EOF
    echo "✅ [Step 2] 初始综合完成。基础文件: ${REWRITE_BASE_EQN_FILE}"
}

# ==============================================================================
# 🔄 3. 重写循环
# ==============================================================================

# --- 辅助函数: 全电路重写 (num_partitions = 1) ---
run_rewrite_full() {  
    local r=$1  
    local rewrite_config=$2  
    local num_ann_iters=$3  
      
    local rewrite_work_dir="$DUMP_BASE_DIR/rewrite_round_$r/subgraph_0/"  
    rm -rf "$DUMP_BASE_DIR/rewrite.hgr*"  
    rm -rf "$rewrite_work_dir"  
    mkdir -p "$rewrite_work_dir"  
  
    local opt_eqn_file="$rewrite_work_dir/extraction-gym/rewrite_result.eqn"  
      
    echo "🚀 [Round $r] 启动全电路重写 (np=1)..."  
    echo -e "$rewrite_config" | bash $REWRITE_SHELL "$rewrite_work_dir" "$REWRITE_BASE_EQN_FILE" "$num_ann_iters"  
  
    # 评估重写结果  
    if should_accept_rewrite "$opt_eqn_file"; then  
        # 接受:使用改写后的电路覆盖基础电路  
        cp -f "$opt_eqn_file" "$REWRITE_BASE_EQN_FILE"  
        BEST_ROUND=$r  
        echo "   ✅ [Round $r] 接受此次重写"  
    else  
        # 拒绝:保持原有电路不变  
        echo "   ❌ [Round $r] 拒绝此次重写,保持上一轮结果"  
    fi  
  
    # 进行等价性检查  
    echo "   正在进行等价性检查 (CEC)..."  
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"  
}

# --- 辅助函数: 分区重写 (num_partitions > 1) ---
run_rewrite_partitioned() {
    local r=$1
    local rewrite_config=$2
    local num_ann_iters=$3
    local num_partitions=$4

    echo "🚀 [Round $r] 启动分区重写 (np=${num_partitions})..."

    # Step 0: 动态调整分区数
    local num_ori_eqn_lines=$(wc -l < "$TARGET_EQN_FILE")
    local min_partition_size=40
    local min_num_partitions=$(( num_ori_eqn_lines / min_partition_size ))
    [ $min_num_partitions -lt 2 ] && min_num_partitions=2
    if [ $min_num_partitions -lt $num_partitions ]; then
        num_partitions=$min_num_partitions
        echo "    分区数调整为: $num_partitions"
    fi

    # Step 1: 清理目录
    local rewrite_work_dir="$DUMP_BASE_DIR/rewrite_round_$r/"
    local sub_eqns_dir="$rewrite_work_dir/sub_eqns/"
    rm -rf "$DUMP_BASE_DIR/rewrite.hgr"*
    rm -rf "$rewrite_work_dir"
    mkdir -p "$sub_eqns_dir"

    # Step 2: 生成超图
    $ABC_EXE -c "read_eqn $REWRITE_BASE_EQN_FILE; st; write_hmetis_ir $DUMP_BASE_DIR/rewrite.hgr;"

    # Step 3: 运行 hmetis
    $SHMETIS_EXE "$DUMP_BASE_DIR/rewrite.hgr" "$num_partitions" 10

    # Step 4: 生成子电路
    $ABC_EXE -c "read_eqn $REWRITE_BASE_EQN_FILE; st; read_hmetis_part $DUMP_BASE_DIR/rewrite.hgr.part.$num_partitions $sub_eqns_dir;"

    # Step 4.1: 并行重写子电路
    echo "    正在并行重写 $num_partitions 个分区..."
    for (( i=0; i<$num_partitions; i++ )); do
        (
            local sub_eqn_file="$sub_eqns_dir/subgraph_${i}.eqn"
            local sub_rewrite_work_dir="$rewrite_work_dir/subgraph_${i}"
            local sub_opt_eqn_file="$sub_rewrite_work_dir/extraction-gym/rewrite_result.eqn"
            local log_file="$sub_rewrite_work_dir/rewrite_log_${i}.txt"

            rm -rf "$sub_rewrite_work_dir"
            mkdir -p "$sub_rewrite_work_dir"
            
            echo -e "$rewrite_config" | bash $REWRITE_SHELL "$sub_rewrite_work_dir" "$sub_eqn_file" "$num_ann_iters" > "$log_file" 2>&1
            
            cp -f "$sub_opt_eqn_file" "$sub_eqn_file"
        ) &
    done
    wait
    echo "    ...并行重写完成。"

    # Step 5 & 6: 合并子电路  
    local merged_eqn="$DUMP_BASE_DIR/rewrite_candidate.eqn"  
    $ABC_EXE -c "read_hmetis_eqns $num_partitions $sub_eqns_dir; st; write_eqn $merged_eqn;"  
      
    # 评估合并后的结果  
    if should_accept_rewrite "$merged_eqn"; then  
        # 接受:覆盖基础文件  
        mv "$merged_eqn" "$REWRITE_BASE_EQN_FILE"  
        BEST_ROUND=$r  
        echo "   ✅ [Round $r] 接受此次分区重写"  
    else  
        # 拒绝:删除候选文件,保持原有电路  
        rm -f "$merged_eqn"  
        echo "   ❌ [Round $r] 拒绝此次分区重写,保持上一轮结果"  
    fi  
  
    # Step 7: 进行等价性检查  
    echo "   正在进行等价性检查 (CEC)..."  
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"  
}

# --- 主循环函数 ---
main_rewrite_loop() {
    echo "🔄 [Step 3] 开始执行重写循环..."
    
    local num_rounds=${#NUM_PARTITIONS_LIST[@]}
    if [ $num_rounds -eq 0 ]; then
        echo "⚠️ 警告: 未定义重写配置，跳过重写循环。"
        return
    fi

    for (( r=0; r<$num_rounds; r++ )); do
        local round_num=$((r + 1))
        local np=${NUM_PARTITIONS_LIST[$r]}
        local rewrite_config=${REWRITE_CONFIGS[$r]}
        local num_ann_iters=${NUM_ANN_ITERS_LIST[$r]}

        echo "================== [Round $round_num/$num_rounds] $np 分区 =================="
        echo -e "使用重写配置:\n$rewrite_config"

        if [ "$np" -eq 1 ]; then
            run_rewrite_full "$round_num" "$rewrite_config" "$num_ann_iters"
        else
            run_rewrite_partitioned "$round_num" "$rewrite_config" "$num_ann_iters" "$np"
        fi
        
        echo "================== [Round $round_num] 完成 =================="
    done
    
    echo "✅ [Step 3] 所有重写循环完成。"


}

# ==============================================================================
# 🚦 4. 等价性检查 (CEC)
# ==============================================================================

run_final_cec() {
    echo "🔄 [Step 4] 正在执行最终等价性检查 (CEC)..."
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
    echo "✅ [Step 4] CEC 完成。"
}

# ==============================================================================
# 📊 5. 最终并行综合 (ABC) (已修改)
# ==============================================================================

run_final_synthesis() {
    local rewrite_netlist_path=$1
    echo "🔄 [Step 5] 开始最终的并行综合与评估 (ABC + DC)..."

    # 1. 综合原始电路 (后台)
    echo "    ...正在综合原始电路 -> ori_synthesis.log"
    (
$ABC_EXE <<EOF
# --- Phase 1: 技术无关 (AIG) 优化 (目标: 最小逻辑深度) ---

# 0. 读入库和网表
read_scl ${LIB_FILE}
read_eqn ${ORI_EQN_FILE}
${ABC_SCRIPT}
stime -p;
EOF
    ) > "$DUMP_BASE_DIR/ori_synthesis.log" 2>&1 &

    # 2. 综合重写后的电路 (后台)
    echo "    ...正在综合重写后网表 ($rewrite_netlist_path) -> rewrite_synthesis.log"
    (
        $ABC_EXE <<EOF
read_scl ${LIB_FILE}
read -m ${rewrite_netlist_path}
topo; stime -p
EOF
    ) > "$DUMP_BASE_DIR/rewrite_synthesis.log" 2>&1 &
    
    # 3. (新增) 综合原始电路 (DC 对照组) (后台)
    run_dc_control &

    # 4. 等待所有任务完成
    echo "    ...等待所有并行综合任务完成..."
    wait
    echo "✅ [Step 5] ABC 与 DC 并行综合完成。"
}

# ==============================================================================
# 🔬 5b. (新增) 对照实验: 原始电路的 DC 综合
# ==============================================================================
run_dc_control() {
    echo "    ...[Control] 正在启动原始电路的 DC 综合... -> dc_ori_synthesis.log"
    
    # 定义此对照实验专用的文件和目录
    local dc_control_input_v="${DUMP_BASE_DIR}/ori_abc_rtl.v"
    local dc_control_work_dir="${DC_WORK_BASE_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}"
    local dc_control_log="${DUMP_BASE_DIR}/dc_ori_synthesis.log"
    
    mkdir -p "$dc_control_work_dir"

    # --- Step A: 生成 DC 的输入 (即 Flow 1 的结果) ---
    # 我们运行与 "1. 原始电路" 完全相同的 ABC 映射流程
    # 然后将其保存为 Verilog，作为 DC 的输入。
    echo "    ...[Control] 正在生成 ABC 映射的基准 Verilog: ${dc_control_input_v}"
    $ABC_EXE <<EOF > /dev/null 2>&1
read_scl ${LIB_FILE}
read_eqn ${ORI_EQN_FILE}
st
write_verilog ${dc_control_input_v}_
EOF
    # /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis/ori 替换为 test
    sed 's/\/data1\/home\/sunbin\/workspace\/E-Graph-Syn\/Ecompile\/tmp\/hmetis\/ori/test/g' ${dc_control_input_v}_ > ${dc_control_input_v}
    if [ ! -s "$dc_control_input_v" ]; then
        echo "❌ 错误: [Control] 未能生成 ABC 映射的 Verilog 文件。" >&2
        # 即使失败，也不 'exit 1'，以免终止其他并行任务
        # 我们只写入一个空的日志文件
        echo "Control flow failed during Verilog generation." > "$dc_control_log"
        return
    fi

    # --- Step B: 运行 DC 再综合 (与 run_dc_resynthesis 相同的流程) ---
    echo "    ...[Control] 正在运行 DC (docker exec)..."
    local dc_netlist_out="${dc_control_work_dir}/dc_resyn_out_control.v"
    local custom_args="set rtl_list ${dc_control_input_v}; 
                       set dump_netlist_path $dc_netlist_out; 
                       set top_module test;"

    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" > "${dc_control_work_dir}/dc_resyn_control.log" 2>&1

    if [ ! -s "$dc_netlist_out" ]; then
        echo "❌ 错误: [Control] DC 未能生成网表文件。" >&2
        echo "Control flow failed during DC synthesis." > "$dc_control_log"
        return
    fi

    # --- Step C: 评估 DC 的输出 (DC 映射) ---
    echo "    ...[Control] 正在评估 DC 映射结果..."
    $ABC_EXE <<EOF > "$dc_control_log" 2>&1
read_scl ${LIB_FILE}
read -m ${dc_netlist_out}
topo; stime -p
EOF

    echo "    ...[Control] DC 综合完成。"
}

# ==============================================================================
# 🏭 6. Design Compiler (DC) 再综合
# ==============================================================================

run_dc_resynthesis() {
    local rewrite_netlist_path=$1
    local rewrite_eqn_path=$2
    
    echo "🔄 [Step 6] 开始 Design Compiler (DC) 再综合..."
    mkdir -p "$DC_WORK_DIR"

    # 准备 DC 使用的网表 (替换路径)
    local dc_input_netlist="${DC_WORK_DIR}/rewrite_result.v"
    sed 's/\/dev\/shm\//test/g' "$rewrite_netlist_path" > "$dc_input_netlist"
    cp "$rewrite_eqn_path" "${DC_WORK_DIR}/rewrite_result.eqn"

    # 准备 DC Tcl 脚本参数
    local dc_netlist_out="${DC_WORK_DIR}/dc_resyn_out.v"
    local dc_eqn_out="${DC_WORK_DIR}/dc_resyn_out.eqn"
    
    local custom_args="set rtl_list ${dc_input_netlist}; 
                       set dump_netlist_path $dc_netlist_out; 
                       set top_module test;"

    # 调用 Docker 运行 DC
    echo "    ...正在运行 DC (docker exec)... -> dc_resyn.log"
    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" > "${DC_WORK_DIR}/dc_resyn.log" 2>&1

    # 使用 ABC 评估 DC 的输出 (DC 映射)
    echo "    ...正在评估 DC 映射结果 -> dc_resyn_dc_mapping.log"
    $ABC_EXE <<EOF > "$DUMP_BASE_DIR/dc_resyn_dc_mapping.log" 2>&1
read_scl ${LIB_FILE}
read -m ${dc_netlist_out}
topo; stime -p
st
short_names
write_eqn ${dc_eqn_out}
EOF
    
    # 使用 ABC 重新映射 DC 的输出 (ABC 映射)
    echo "    ...正在评估 DC (ABC 映射)结果 -> dc_resyn_abc_mapping.log"
    $ABC_EXE <<EOF > "$DUMP_BASE_DIR/dc_resyn_abc_mapping.log" 2>&1
read_scl ${LIB_FILE}
read_eqn ${dc_eqn_out}
${ABC_SCRIPT}
stime -p;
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
        echo "🏆 最佳结果来自: Round ${BEST_ROUND}, Delay=${BEST_DELAY}ps"  
        echo  
        echo "=================================================="
        echo " 综合结果总结: ${BENCHMARK_GROUP}/${BENCHMARK_NAME} "
        echo "=================================================="
        echo
        echo ">>> 1. 原始电路 (ABC 映射)"
        grep 'WireLoad' "$DUMP_BASE_DIR/ori_synthesis.log"
        echo "--------------------------------------------------"
        echo ">>> 2. 重写后电路 (ABC 映射, 基于最终 .v 网表)"
        grep 'WireLoad' "$DUMP_BASE_DIR/rewrite_synthesis.log"
        echo "--------------------------------------------------"
        echo ">>> 3. DC 再综合电路 (DC 映射)"
        grep 'WireLoad' "$DUMP_BASE_DIR/dc_resyn_dc_mapping.log"
        echo "--------------------------------------------------"
        echo ">>> 4. DC 再综合电路 (ABC 重新映射)"
        grep 'WireLoad' "$DUMP_BASE_DIR/dc_resyn_abc_mapping.log"
        echo "--------------------------------------------------"
        echo ">>> 5. 原始电路 (DC 映射) [对照组]"
        grep 'WireLoad' "$DUMP_BASE_DIR/dc_ori_synthesis.log"
        echo "=================================================="

    } | tee "$SUMMARY_LOG_FILE" # 同时打印到控制台和文件
    
    echo "✅ [Step 7] 报告完成。摘要已保存到: ${SUMMARY_LOG_FILE}"
}


# ==============================================================================  
# 📏 指标提取与比较  
# ==============================================================================  
extract_delay_from_eqn() {  
    local eqn_file=$1  
    local temp_log="${DUMP_BASE_DIR}/temp_metric.log"  
      
    $ABC_EXE <<EOF > "$temp_log" 2>&1  
read_scl ${LIB_FILE};
read_eqn ${eqn_file};
${ABC_SCRIPT};
stime -p;
EOF
      
    local delay=$(grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1)  
    echo "$delay"  
}  
  
should_accept_rewrite() {  
    local current_eqn=$1  
    local current_delay=$(extract_delay_from_eqn "$current_eqn")  
      
    if [ -z "$current_delay" ]; then  
        echo "⚠️ 警告: 无法提取当前延迟,保守地拒绝此次重写" >&2  
        return 1  # 拒绝  
    fi  
      
    # 如果是第一轮,直接接受  
    if [ -z "$BEST_DELAY" ]; then  
        BEST_DELAY="$current_delay"  
        BEST_EQN_FILE="$current_eqn"  
        echo "✅ [Round $BEST_ROUND] 初始化最佳指标: Delay=${BEST_DELAY}ps"  
        return 0  # 接受  
    fi  
      
    # 比较延迟 (使用bc进行浮点数比较)  
    local is_better=$(echo "$current_delay < $BEST_DELAY" | bc -l)  
      
    if [ "$is_better" -eq 1 ]; then  
        echo "✅ 改进: ${current_delay}ps < ${BEST_DELAY}ps (改善 $(echo "scale=2; ($BEST_DELAY - $current_delay) / $BEST_DELAY * 100" | bc)%)"  
        BEST_DELAY="$current_delay"  
        BEST_EQN_FILE="$current_eqn"  
        return 0  # 接受  
    else  
        echo "❌ 退化: ${current_delay}ps >= ${BEST_DELAY}ps (恶化 $(echo "scale=2; ($current_delay - $BEST_DELAY) / $BEST_DELAY * 100" | bc)%)"  
        return 1  # 拒绝  
    fi  
}

# ==============================================================================
# 🚀 主执行流程
# ==============================================================================

main() {
    echo "--- 启动 E-Graph 综合流程 ---"
    
    # 1. 设置变量和配置
    setup_rewrite_configs
    
    # 派生路径
    ORI_EQN_FILE="${DUMP_BASE_DIR}/ori.eqn"
    REWRITE_BASE_EQN_FILE="${DUMP_BASE_DIR}/rewrite.eqn"
    DC_WORK_DIR="${DC_WORK_BASE_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}"
    SUMMARY_LOG_FILE="${DC_WORK_DIR}/synthesis_summary.log"

    # 清理工作目录
    echo "🧹 [Step 1] 清理并创建工作目录: ${DUMP_BASE_DIR}"
    rm -rf "${DUMP_BASE_DIR:?}"/* # :? 增加保护，防止 DUMP_BASE_DIR 为空
    mkdir -p "$DUMP_BASE_DIR"

    # 2. 初始综合  
    initial_synthesis  
    
    # 初始化最佳指标  
    BEST_DELAY=$(extract_delay_from_eqn "$REWRITE_BASE_EQN_FILE")  
    BEST_EQN_FILE="$REWRITE_BASE_EQN_FILE"  
    BEST_ROUND=0  
    echo "📊 初始基准: Delay=${BEST_DELAY}ps"

    # 3. 重写循环
    main_rewrite_loop

    # 4. CEC
    # run_final_cec

    # --- 准备最终综合的路径 ---
    # 假定最后一个重写配置是 np=1 (根据原始脚本逻辑)
    local last_round_num=${#NUM_PARTITIONS_LIST[@]}
    if [ $last_round_num -eq 0 ]; then
        echo "错误: 重写列表为空，无法确定最终网表。" >&2
        exit 1
    fi
    
    # 警告：此路径依赖于最后一个重写步骤是 np=1
    local last_rewrite_dir="$DUMP_BASE_DIR/rewrite_round_${last_round_num}/subgraph_0/extraction-gym"
    local last_rewrite_netlist="${last_rewrite_dir}/rewrite_result.v"
    local last_rewrite_eqn="${last_rewrite_dir}/rewrite_result.eqn"

    if [ ! -f "$last_rewrite_netlist" ]; then
        echo "错误: 找不到预期的最终网表: $last_rewrite_netlist" >&2
        echo "这通常意味着最后一次重写运行 (Round $last_round_num) 不是 np=1，或者运行失败。" >&2
        # 如果 CEC 通过了，至少 REWRITE_BASE_EQN_FILE 是存在的
        echo "将回退使用 $REWRITE_BASE_EQN_FILE 进行 DC 综合。"
        
        # 回退逻辑：如果 .v 文件不存在，则使用最终的 .eqn 文件
        # 注意：这需要修改 run_dc_resynthesis 来处理 .eqn 输入
        # 为简单起见，我们在此处停止以匹配原始脚本的依赖关系
        exit 1 # 严格模式
    fi

    # 5. 最终 ABC 综合
    run_final_synthesis "$last_rewrite_netlist"

    # 6. DC 再综合
    run_dc_resynthesis "$last_rewrite_netlist" "$last_rewrite_eqn"

    # 7. 报告
    report_results
    
    echo "--- 流程执行完毕 ---"
}

# --- 运行主函数 ---
main "$@"