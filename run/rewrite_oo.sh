#!/usr/bin/env bash
#
# 自动化电路重写、综合和评估流程 (v3 - 修正评估逻辑)
#
# 此脚本执行以下步骤:
# 1. 解析命令行参数 (基准组/名称)。
# 2. 设置所有路径、参数和配置模板。
# 3. 对原始电路进行初始综合，作为重写的基础 (baseline)。
# 4. 根据 REWRITE_ROUNDS 列表循环执行重写/分区。
#    - (新) 如果是 np=1:
#      - 调用 run_sa.sh，查找其生成的 .v 网表。
#      - 通过 'read -m' 加载 .v 并使用 'stime -p' 评估延迟。
#    - (新) 如果是 np>1:
#      - 合并分区的 .eqn 文件。
#      - 使用指定的 EVAL_SCRIPT_FOR_EQN (st; dch; map...) 综合并评估延迟。
#    - 只有当延迟改善时，才接受重写结果 (保存 .eqn 文件以供下一轮使用)。
# 5. 从*最佳*的 .eqn 结果生成最终的 .v 网表。
# 6. 对*最佳*的 .v 网表执行最终的 CEC。
# 7. 并行综合“原始”电路、“重写后”电路和“DC对照”电路。
#    - 此时使用 *重量级* 的 FINAL_SYN_SCRIPT。
# 8. (可选) 使用 Design Compiler (DC) 对*最佳*的 .v 网表进行再综合。
# 9. 生成并打印所有综合结果的摘要。
#

# --- 脚本控制 ---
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

# --- 基准配置 (通过命令行参数设置) ---
declare BENCHMARK_GROUP
declare BENCHMARK_NAME
declare TARGET_EQN_FILE
readonly BENCHMARK_DIR="${BASE_DIR}/converted_circuit_strash"

# --- 综合脚本 ---
# 用于最终报告的*重量级*脚本
readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"
readonly DELAY_ENGINE="b; if -g -K 6; st; b; if -y -K 6; st; b; rw -lz; b; rw -lz; b; if -y -K 8; st; b;"
readonly UTRLA_DELAY="strash; ${DELAY_ENGINE}; ${DELAY_ENGINE}; ${DELAY_ENGINE}; dch -f; map -r; upsize; topo; upsize; topo; upsize; topo; buffer; topo; upsize; topo;"
readonly UTRLA_AREA="strash;fraig_store;&compress2;fraig_store;&drwsat2;fraig_store;fraig_restore;amap;"

# 决定最终使用哪个脚本
readonly FINAL_SYN_SCRIPT=$OLD_SCRIPT

# (新) 用于循环中评估*未映射的 .eqn* 的脚本 (根据您的要求)
readonly EVAL_SCRIPT_FOR_EQN="st; dch; map; topo; upsize; dnsize;"

# --- 重写循环配置 (新结构) ---
readonly SATURATE_TIMES_LIMIT=20
readonly PARALLEL_ANN_NUM=16
readonly REWRITE_MODE="delay"
readonly EXTRACT_MODE="random-sim-ann-based-faster-bottom-up-fast-par"

# 1. 定义可重用的配置“模板” (Bash 4.0+ 关联数组)
declare -A CONFIG_TEMPLATES
CONFIG_TEMPLATES[default]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n"
CONFIG_TEMPLATES[fast]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n" # 示例: 8个并行
CONFIG_TEMPLATES[wide]="${SATURATE_TIMES_LIMIT}\n${REWRITE_MODE}\n${EXTRACT_MODE}\n${PARALLEL_ANN_NUM}\n0.8\n" # 示例: 32个并行

# 2. 定义要运行的轮次列表
# 格式: "分区数:退火迭代次数:配置模板Key"
# declare -a REWRITE_ROUNDS=(
#     "1:2:default"   # Round 1: np=1, iter=2
#     "2:2:default"   # Round 2: np=2, iter=2
#     "1:2:default"   # Round 3: np=1, iter=2
#     "4:2:fast"      # Round 4: np=4, iter=2 (使用 'fast' 模板)
#     "1:2:default"   # Round 5: np=1, iter=2
#     "8:5:default"   # Round 6: np=8, iter=5
#     "1:2:default"   # Round 7: np=1, iter=2
#     "1:2:default"   # Round 8: np=1, iter=2
#     "2:2:default"   # Round 9: np=2, iter=2
#     "1:2:default"   # Round 10: np=1, iter=2
#     "2:2:default"   # Round 11: np=2, iter=2
#     "1:2:default"   # Round 12: np=1, iter=2
#     "2:2:default"   # Round 13: np=2, iter=2
#     "1:2:default"   # Round 14: np=1, iter=2
#     "2:2:default"   # Round 15: np=2, iter=2
# )
declare -a REWRITE_ROUNDS=(
    "1:2:default"   # Round 1: np=1, iter=2
    "1:2:default"   # Round 2: np=2, iter=2
    "1:2:default"   # Round 3: np=1, iter=2
    "1:2:fast"      # Round 4: np=4, iter=2 (使用 'fast' 模板)
    "1:2:default"   # Round 5: np=1, iter=2
    "1:5:default"   # Round 6: np=8, iter=5
    "1:2:default"   # Round 7: np=1, iter=2
    "1:2:default"   # Round 8: np=1, iter=2
    "1:2:default"   # Round 9: np=2, iter=2
    "1:2:default"   # Round 10: np=1, iter=2
    "1:2:default"   # Round 11: np=2, iter=2
    "1:2:default"   # Round 12: np=1, iter=2
    "1:2:default"   # Round 13: np=2, iter=2
    "1:2:default"   # Round 14: np=1, iter=2
    "1:2:default"   # Round 15: np=2, iter=2
)
# --- 最佳指标跟踪 ---
declare BEST_DELAY_SO_FAR=""    # 最佳延迟(ps)
declare BEST_ROUND_SO_FAR=0     # 达到最佳结果的轮次

# --- 派生路径 ---
declare ORI_EQN_FILE
declare REWRITE_BASE_EQN_FILE
declare DC_WORK_DIR
declare SUMMARY_LOG_FILE

# ==============================================================================
# 🚀 0. 参数解析与环境设置
# ==============================================================================

setup_and_parse_args() {
    # --- 默认基准 ---
    local DEFAULT_BENCHMARK_GROUP="EPFL"
    local DEFAULT_BENCHMARK_NAME="adder"

    if [ "$#" -eq 0 ]; then
        echo "ℹ️ 用法: $0 <BenchmarkGroup> <BenchmarkName>"
        echo "ℹ️ 示例: $0 EPFL adder"
        echo "ℹ️ 示例: $0 ISCAS85 c432"
        echo "➡️ 未提供参数，使用默认值: ${DEFAULT_BENCHMARK_GROUP}/${DEFAULT_BENCHMARK_NAME}"
        BENCHMARK_GROUP=$DEFAULT_BENCHMARK_GROUP
        BENCHMARK_NAME=$DEFAULT_BENCHMARK_NAME
    elif [ "$#" -eq 2 ]; then
        BENCHMARK_GROUP=$1
        BENCHMARK_NAME=$2
        echo "➡️ 运行基准: ${BENCHMARK_GROUP}/${BENCHMARK_NAME}"
    else
        echo "❌ 错误: 参数数量不正确。" >&2
        echo "用法: $0 <BenchmarkGroup> <BenchmarkName>" >&2
        exit 1
    fi

    TARGET_EQN_FILE="${BENCHMARK_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}.eqn"

    if [ ! -f "$TARGET_EQN_FILE" ]; then
        echo "❌ 错误: 找不到目标文件: $TARGET_EQN_FILE" >&2
        exit 1
    fi

    # 派生路径
    ORI_EQN_FILE="${DUMP_BASE_DIR}/ori.eqn"
    REWRITE_BASE_EQN_FILE="${DUMP_BASE_DIR}/rewrite_best.eqn" # 此文件将始终保存*最佳*的 .eqn
    DC_WORK_DIR="${DC_WORK_BASE_DIR}/${BENCHMARK_GROUP}/${BENCHMARK_NAME}"
    SUMMARY_LOG_FILE="${DC_WORK_DIR}/synthesis_summary.log"

    # 清理工作目录
    echo "🧹 [Step 0] 清理并创建工作目录: ${DUMP_BASE_DIR}"
    rm -rf "${DUMP_BASE_DIR:?}"/* # :? 增加保护，防止 DUMP_BASE_DIR 为空
    mkdir -p "$DUMP_BASE_DIR"
    mkdir -p "$DC_WORK_DIR"
}

# ==============================================================================
# 🔬 2. 初始综合
# ==============================================================================

run_initial_synthesis() {
    echo "🔄 [Step 2] 正在执行初始综合: ${TARGET_EQN_FILE}"
    local log_file="${DUMP_BASE_DIR}/initial_synthesis.log"
    
    cp "$TARGET_EQN_FILE" "$ORI_EQN_FILE"

    # 运行初始映射以获得用于重写的基础网表
    $ABC_EXE <<EOF > "$log_file" 2>&1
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
         echo "查看日志: ${log_file}" >&2
         exit 1
    fi

    echo "✅ [Step 2] 初始综合完成。基础文件: ${REWRITE_BASE_EQN_FILE}"
}

# ==============================================================================
# 🔄 3. 重写循环 (已更新)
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
    echo -e "$rewrite_config" | bash $REWRITE_SHELL "$rewrite_work_dir" "$REWRITE_BASE_EQN_FILE" "$num_ann_iters"

    # (新) 评估逻辑：优先使用 .v 文件
    local current_delay
    if [ -f "$opt_v_file" ]; then
        echo "   ... 正在使用 $opt_v_file (Verilog) 评估"
        current_delay=$(extract_delay_from_verilog "$opt_v_file")
    elif [ -f "$opt_eqn_file" ]; then
        echo "   ⚠️ 警告: [Round $r] 未找到 .v 文件, 回退到 .eqn 评估 (将运行 ${EVAL_SCRIPT_FOR_EQN})"
        current_delay=$(extract_delay_from_eqn "$opt_eqn_file")
    else
        echo "   ❌ 错误: [Round $r] 重写失败, 未找到 .v 或 .eqn 文件。"
        # 保持上一轮结果
        echo "   ❌ [Round $r] 拒绝此次重写, 保持上一轮结果"
        return
    fi
    
    if should_accept_rewrite "$current_delay" "$r"; then
        # ----------------------------------------------------------------------
        # BUG 修复:
        # 不要直接 'cp'。 'opt_eqn_file' (来自 e-rewriter) 很可能不是 strashed 的。
        # 我们必须读取它， 'st' (strash) 它，然后写入 $REWRITE_BASE_EQN_FILE。
        # 这可以确保 $REWRITE_BASE_EQN_FILE 始终是 strashed AIG 格式。
        # ----------------------------------------------------------------------
        # 原来的错误代码:
        # cp -f "$opt_eqn_file" "$REWRITE_BASE_EQN_FILE"
        #
        # 修复后的代码:
        echo "   ... 正在将 $opt_eqn_file 重新 strash 并保存为 $REWRITE_BASE_EQN_FILE"
        local strash_log="${rewrite_work_dir}/strash_save.log"
        $ABC_EXE <<EOF > "$strash_log" 2>&1
read_scl ${LIB_FILE}
read_eqn ${opt_eqn_file}
st
write_eqn ${REWRITE_BASE_EQN_FILE}
EOF
        # ----------------------------------------------------------------------
        
        echo "   ✅ [Round $r] 接受此次重写"
    else
        echo "   ❌ [Round $r] 拒绝此次重写, 保持上一轮结果"
    fi

    # 进行等价性检查
    echo "   正在进行等价性检查 (CEC)..."
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
}

# --- 辅助函数: 分区重写 (np>1) ---
run_rewrite_partitioned() {
    local r=$1
    local rewrite_config=$2
    local num_ann_iters=$3
    local num_partitions=$4

    echo "🚀 [Round $r] 启动分区重写 (np=${num_partitions})..."

    # ... (Step 0 - 4.1 保留不变) ...
    # Step 0: 动态调整分区数 (逻辑保留)
    local num_ori_eqn_lines=$(wc -l < "$TARGET_EQN_FILE")
    local min_partition_size=40
    local min_num_partitions=$(( num_ori_eqn_lines / min_partition_size ))
    [ $min_num_partitions -lt 2 ] && min_num_partitions=2
    if [ $min_num_partitions -lt $num_partitions ]; then
        num_partitions=$min_num_partitions
        echo "     分区数调整为: $num_partitions"
    fi

    # Step 1: 清理目录
    local rewrite_work_dir="$DUMP_BASE_DIR/rewrite_round_$r/"
    local sub_eqns_dir="$rewrite_work_dir/sub_eqns/"
    rm -rf "$DUMP_BASE_DIR/rewrite.hgr"*
    rm -rf "$rewrite_work_dir"
    mkdir -p "$sub_eqns_dir"

    # Step 2: 生成超图 (基于当前的*最佳*电路)
    $ABC_EXE -c "read_eqn $REWRITE_BASE_EQN_FILE; st; write_hmetis_ir $DUMP_BASE_DIR/rewrite.hgr;"

    # Step 3: 运行 hmetis
    $SHMETIS_EXE "$DUMP_BASE_DIR/rewrite.hgr" "$num_partitions" 10

    # Step 4: 生成子电路
    $ABC_EXE -c "read_eqn $REWRITE_BASE_EQN_FILE; st; read_hmetis_part $DUMP_BASE_DIR/rewrite.hgr.part.$num_partitions $sub_eqns_dir;"

    # Step 4.1: 并行重写子电路
    echo "     正在并行重写 $num_partitions 个分区..."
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
    echo "     ...并行重写完成。"

    # Step 5 & 6: 合并子电路
    local merged_eqn="$DUMP_BASE_DIR/rewrite_candidate.eqn"
    $ABC_EXE -c "read_hmetis_eqns $num_partitions $sub_eqns_dir; st; write_eqn $merged_eqn;"
    
    # (新) 评估逻辑: 必须使用 .eqn 评估脚本
    echo "   ... 正在使用 $merged_eqn (merged .eqn) 评估 (将运行 ${EVAL_SCRIPT_FOR_EQN})"
    local current_delay=$(extract_delay_from_eqn "$merged_eqn")

    # 评估合并后的结果
    if should_accept_rewrite "$current_delay" "$r"; then
        # 接受:覆盖*最佳*文件
        mv "$merged_eqn" "$REWRITE_BASE_EQN_FILE"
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
    
    local num_rounds=${#REWRITE_ROUNDS[@]}
    if [ $num_rounds -eq 0 ]; then
        echo "⚠️ 警告: 未定义重写配置，跳过重写循环。"
        return
    fi

    for (( r=0; r<$num_rounds; r++ )); do
        local round_num=$((r + 1))
        local round_config_str=${REWRITE_ROUNDS[$r]}
        
        # 解析配置字符串 "np:iters:config_key"
        IFS=':' read -r np num_ann_iters config_key <<< "$round_config_str"
        
        # 检查配置 Key 是否存在
        if [ -z "${CONFIG_TEMPLATES[$config_key]+_}" ]; then
            echo "❌ 错误: 在 Round $round_num 中找不到配置 Key: '$config_key'" >&2
            exit 1
        fi
        local rewrite_config=${CONFIG_TEMPLATES[$config_key]}

        echo "================== [Round $round_num/$num_rounds] $np 分区 (iters=$num_ann_iters) =================="
        echo -e "使用重写配置 ($config_key):\n$rewrite_config"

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
    echo "🔄 [Step 4] 正在对*最佳*结果执行最终等价性检查 (CEC)..."
    $ABC_EXE -c "cec $REWRITE_BASE_EQN_FILE $ORI_EQN_FILE;"
    echo "✅ [Step 4] CEC 完成。"
}

# ==============================================================================
# 📊 5. 最终并行综合 (ABC)
# ==============================================================================

run_final_synthesis() {
    echo "🔄 [Step 5] 开始最终的并行综合与评估 (ABC + DC)..."

    # 1. 综合原始电路 (后台)
    echo "     ...正在综合原始电路 (使用 FINAL_SYN_SCRIPT) -> ori_synthesis.log"
    (
$ABC_EXE <<EOF
read_scl ${LIB_FILE}
read_eqn ${ORI_EQN_FILE}
${FINAL_SYN_SCRIPT}
stime -p;
EOF
    ) > "$DUMP_BASE_DIR/ori_synthesis.log" 2>&1 &

    # 2. 综合重写后的电路 (后台) (新: 只需读取 .v 网表并报告)
    echo "     ...正在综合重写后网表 ($REWRITE_BASE_EQN_FILE) -> rewrite_synthesis.log"
    (
        $ABC_EXE <<EOF
read_scl ${LIB_FILE}
read_eqn ${REWRITE_BASE_EQN_FILE};
st; dch; map;
topo; upsize; dnsize; stime -p;
EOF
    ) > "$DUMP_BASE_DIR/rewrite_synthesis.log" 2>&1 &
    
    # 3. 综合原始电路 (DC 对照组) (后台)
    run_dc_control &

    # 4. 等待所有任务完成
    echo "     ...等待所有并行综合任务完成..."
    wait
    echo "✅ [Step 5] ABC 与 DC 并行综合完成。"
}

# ==============================================================================
# 🔬 5b. (新增) 对照实验: 原始电路的 DC 综合 (已更新)
# ==============================================================================

# (此函数保留 v2 版本，逻辑正确)
run_dc_control() {
    echo "     ...[Control] 正在启动原始电路的 DC 综合... -> dc_ori_synthesis.log"
    
    local dc_control_input_v_temp="${DUMP_BASE_DIR}/temp_control_module.v"
    local dc_control_input_v="${DUMP_BASE_DIR}/ori_abc_rtl.v"
    local dc_control_work_dir="${DC_WORK_DIR}/control_dc" # 专用目录
    local dc_control_log="${DUMP_BASE_DIR}/dc_ori_synthesis.log"
    
    mkdir -p "$dc_control_work_dir"

    # --- Step A: 生成 DC 的输入 (Verilog) ---
    echo "     ...[Control] 正在生成 ABC 映射的基准 Verilog..."
    $ABC_EXE <<EOF > "${DUMP_BASE_DIR}/dc_control_abc_gen.log" 2>&1
read_scl ${LIB_FILE}
read_eqn ${ORI_EQN_FILE}
st
write_verilog ${dc_control_input_v_temp}
EOF

    # (新) 使用 sed 提取模块名
    local original_module_name=$(sed -n 's/module \([^ ]*\).*/\1/p' "${dc_control_input_v_temp}" | head -1)
    if [ -z "$original_module_name" ]; then
        echo "❌ 错误: [Control] 无法在 ${dc_control_input_v_temp} 中找到原始模块名 (sed 提取失败)" >&2
        echo "Control flow failed: Verilog module name not found." > "$dc_control_log"
        return 1
    fi
    # (保留) 必须使用 '#' 作为分隔符
    sed "s#module ${original_module_name}#module test#" "${dc_control_input_v_temp}" > "$dc_control_input_v"
    
    rm "${dc_control_input_v_temp}"

    if [ ! -s "$dc_control_input_v" ]; then
        echo "❌ 错误: [Control] 未能生成 ABC 映射的 Verilog 文件。" >&2
        echo "Control flow failed during Verilog generation." > "$dc_control_log"
        return 1
    fi

    # --- Step B: 运行 DC 再综合 ---
    echo "     ...[Control] 正在运行 DC (docker exec)..."
    local dc_netlist_out="${dc_control_work_dir}/dc_resyn_out_control.v"
    local custom_args="set rtl_list ${dc_control_input_v}; 
                       set dump_netlist_path $dc_netlist_out; 
                       set top_module test;"

    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" > "${dc_control_work_dir}/dc_resyn_control.log" 2>&1

    if [ ! -s "$dc_netlist_out" ]; then
        echo "❌ 错误: [Control] DC 未能生成网表文件。" >&2
        echo "Control flow failed during DC synthesis." > "$dc_control_log"
        return 1
    fi

    # --- Step C: 评估 DC 的输出 (DC 映射) ---
    echo "     ...[Control] 正在评估 DC 映射结果..."
    $ABC_EXE <<EOF > "$dc_control_log" 2>&1
read_scl ${LIB_FILE}
read -m ${dc_netlist_out}
topo; stime -p
EOF

    echo "     ...[Control] DC 综合完成。"
}

# ==============================================================================
# 🏭 6. Design Compiler (DC) 再综合 (已更新)
# ==============================================================================

# (此函数保留 v2 版本，逻辑正确)
run_dc_resynthesis() {
    local best_rewrite_netlist_path=$1
    local best_rewrite_eqn_path=$2
    
    echo "🔄 [Step 6] 开始 Design Compiler (DC) 再综合 (基于*最佳*结果)..."
    mkdir -p "$DC_WORK_DIR"

    # 准备 DC 使用的网表 (动态模块名替换)
    local dc_input_netlist_temp="${DC_WORK_DIR}/temp_rewrite_module.v"
    local dc_input_netlist="${DC_WORK_DIR}/rewrite_result_best.v"
    
    cp "$best_rewrite_netlist_path" "$dc_input_netlist_temp"
    # (新) 使用 sed 提取模块名
    local original_module_name=$(sed -n 's/module \([^ ]*\).*/\1/p' "${dc_input_netlist_temp}" | head -1)
    if [ -z "$original_module_name" ]; then
        echo "❌ 错误: [DC Resyn] 无法在 ${dc_input_netlist_temp} 中找到原始模块名 (sed 提取失败)" >&2
        return 1
    fi
    # (保留) 必须使用 '#' 作为分隔符
    sed "s#module ${original_module_name}#module test#" "${dc_input_netlist_temp}" > "$dc_input_netlist"
    rm "${dc_input_netlist_temp}"

    cp "$best_rewrite_eqn_path" "${DC_WORK_DIR}/rewrite_result_best.eqn"

    # 准备 DC Tcl 脚本参数
    local dc_netlist_out="${DC_WORK_DIR}/dc_resyn_out.v"
    local dc_eqn_out="${DC_WORK_DIR}/dc_resyn_out.eqn"
    
    local custom_args="set rtl_list ${dc_input_netlist}; 
                       set dump_netlist_path $dc_netlist_out; 
                       set top_module test;"

    # 调用 Docker 运行 DC
    echo "     ...正在运行 DC (docker exec)... -> dc_resyn.log"
    docker exec dc_data1 bash -c "dc_shell -f ${DC_RESYN_SCRIPT} -x \"${custom_args}\"" > "${DC_WORK_DIR}/dc_resyn.log" 2>&1

    # 使用 ABC 评估 DC 的输出 (DC 映射)
    echo "     ...正在评估 DC 映射结果 -> dc_resyn_dc_mapping.log"
    $ABC_EXE <<EOF > "$DUMP_BASE_DIR/dc_resyn_dc_mapping.log" 2>&1
read_scl ${LIB_FILE}
read -m ${dc_netlist_out}
topo; stime -p
st
short_names
write_eqn ${dc_eqn_out}
EOF
    
    # 使用 ABC 重新映射 DC 的输出 (ABC 映射)
    echo "     ...正在评估 DC (ABC 重新映射)结果 -> dc_resyn_abc_mapping.log"
    $ABC_EXE <<EOF > "$DUMP_BASE_DIR/dc_resyn_abc_mapping.log" 2>&1
read_scl ${LIB_FILE}
read_eqn ${dc_eqn_out}
${FINAL_SYN_SCRIPT}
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
        echo "🏆 最佳结果来自: Round ${BEST_ROUND_SO_FAR}, Delay=${BEST_DELAY_SO_FAR}ps (基于循环内部评估)"
        echo "   (注意: 以下是基于 FINAL_SYN_SCRIPT 和 DC 的最终报告)"
        echo
        echo "=================================================="
        echo ">>> 1. 原始电路 (ABC 映射)"
        grep 'WireLoad' "$DUMP_BASE_DIR/ori_synthesis.log"
        echo "--------------------------------------------------"
        echo ">>> 2. 重写后电路 (ABC 映射, 基于*最佳* .v 网表)"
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
# 📏 评估辅助函数 (已更新)
# ==============================================================================

# (新) 评估已映射的 Verilog 文件
extract_delay_from_verilog() {
    local v_file=$1
    local temp_log="${DUMP_BASE_DIR}/temp_metric_v.log"
    
    $ABC_EXE <<EOF > "$temp_log" 2>&1
read_scl ${LIB_FILE};
read -m ${v_file};
topo; stime -p;
EOF
    
    local delay=$(grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1)
    echo "$delay"
}

# (新) 评估未映射的 EQN 文件
extract_delay_from_eqn() {
    local eqn_file=$1
    local temp_log="${DUMP_BASE_DIR}/temp_metric_eqn.log"
    
    # 使用您指定的 EVAL_SCRIPT_FOR_EQN
    $ABC_EXE <<EOF > "$temp_log" 2>&1
read_scl ${LIB_FILE};
read_eqn ${eqn_file};
${EVAL_SCRIPT_FOR_EQN};
stime -p;
EOF
    
    local delay=$(grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1)
    echo "$delay"
}

# (新) 比较函数，只接收延迟值
should_accept_rewrite() {
    local current_delay=$1
    local current_round_num=$2
    
    if [ -z "$current_delay" ]; then
        echo "⚠️ 警告: 无法提取当前延迟,保守地拒绝此次重写" >&2
        return 1  # 拒绝
    fi
    
    # 如果是第一轮,直接接受 (在 main 中已处理, 但这里保留作为安全检查)
    if [ -z "$BEST_DELAY_SO_FAR" ]; then
        BEST_DELAY_SO_FAR="$current_delay"
        BEST_ROUND_SO_FAR=$current_round_num
        echo "   ✅ [Round $current_round_num] 初始化最佳指标: Delay=${BEST_DELAY_SO_FAR}ps"
        return 0  # 接受
    fi
    
    # 比较延迟 (使用bc进行浮点数比较)
    local is_better=$(echo "$current_delay < $BEST_DELAY_SO_FAR" | bc -l)
    
    if [ "$is_better" -eq 1 ]; then
        echo "   ✅ 改进: ${current_delay}ps < ${BEST_DELAY_SO_FAR}ps (改善 $(echo "scale=2; ($BEST_DELAY_SO_FAR - $current_delay) / $BEST_DELAY_SO_FAR * 100" | bc)%)"
        BEST_DELAY_SO_FAR="$current_delay"
        BEST_ROUND_SO_FAR=$current_round_num
        return 0  # 接受
    else
        echo "   ❌ 退化: ${current_delay}ps >= ${BEST_DELAY_SO_FAR}ps (恶化 $(echo "scale=2; ($current_delay - $BEST_DELAY_SO_FAR) / $BEST_DELAY_SO_FAR * 100" | bc)%)"
        return 1  # 拒绝
    fi
}

# ==============================================================================
# 🚀 主执行流程
# ==============================================================================

main() {
    # 0. 解析参数和设置路径
    setup_and_parse_args "$@"
    
    echo "--- 启动 E-Graph 综合流程 for ${BENCHMARK_GROUP}/${BENCHMARK_NAME} ---"

    # 2. 初始综合
    run_initial_synthesis
    
    # 2.1 初始化最佳指标
    # (新) 必须使用与分区评估相同的脚本 (EVAL_SCRIPT_FOR_EQN) 来进行 "同类比较"
    echo "📊 正在计算初始基准 (运行 ${EVAL_SCRIPT_FOR_EQN})..."
    BEST_DELAY_SO_FAR=$(extract_delay_from_eqn "$REWRITE_BASE_EQN_FILE")
    BEST_ROUND_SO_FAR=0
    echo "📊 初始基准 (EVAL_SCRIPT_FOR_EQN): Delay=${BEST_DELAY_SO_FAR}ps"

    # 3. 重写循环
    main_rewrite_loop

    # 4. (新) 从*最佳* .eqn 生成最终的 .v 网表
    echo "🔄 [Step 4] 正在从最佳 .eqn ($REWRITE_BASE_EQN_FILE) 生成最终 Verilog 网表..."
    local best_netlist_v_path="${DUMP_BASE_DIR}/best_rewrite_result.v"
    local temp_v_file="${DUMP_BASE_DIR}/temp_best.v"
    
    # (新) 注意: 这里我们只使用 'st' 来生成网表,
    # 最终的综合在 'run_final_synthesis' 中使用 'FINAL_SYN_SCRIPT' 完成。
    $ABC_EXE <<EOF > "${DUMP_BASE_DIR}/gen_best_verilog.log" 2>&1
read_scl ${LIB_FILE}
read_eqn ${REWRITE_BASE_EQN_FILE}
st
write_verilog ${temp_v_file}
EOF

    # (新) 使用 sed 提取模块名，以处理 '\/' 字符
    local original_module_name=$(sed -n 's/module \([^ ]*\).*/\1/p' "${temp_v_file}" | head -1)
    if [ -z "$original_module_name" ]; then
        echo "❌ 错误: 无法在 ${temp_v_file} 中找到原始模块名 (sed 提取失败)" >&2
        exit 1
    fi
    # (保留) 必须使用 '#' 作为分隔符
    sed "s#module ${original_module_name}#module test#" "${temp_v_file}" > "$best_netlist_v_path"
    
    rm "${temp_v_file}"

    if [ ! -s "$best_netlist_v_path" ]; then
        echo "❌ 错误: 未能从 $REWRITE_BASE_EQN_FILE 生成 Verilog 文件。" >&2
        exit 1
    fi
    
    echo "✅ [Step 4] 最佳 Verilog 已生成: ${best_netlist_v_path}"

    # 4b. 最终 CEC (移至 Verilog 生成后)
    run_final_cec

    # 5. 最终 ABC 并行综合
    run_final_synthesis

    # 6. DC 再综合
    run_dc_resynthesis "$best_netlist_v_path" "$REWRITE_BASE_EQN_FILE"

    # 7. 报告
    report_results
    
    echo "--- 流程执行完毕 ---"
}

# --- 运行主函数 ---
main "$@"