#!/usr/bin/env bash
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
readonly DUMP_BASE_DIR="${BASE_DIR}/tmp/timing_rewrite"
readonly DC_WORK_BASE_DIR="${BASE_DIR}/tmp/timing_rewrite_result"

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

    sub_eqns_dir=${DUMP_BASE_DIR}/subgraph
    mkdir -p ${sub_eqns_dir}

    $ABC_EXE -c "read_scl ${LIB_FILE}; read_eqn $TARGET_EQN_FILE; $OLD_SCRIPT; stime; write ${DUMP_BASE_DIR}/${DEFAULT_BENCHMARK_NAME}.vg; extract_critical_partition -W 5 -D 2 -o ${sub_eqns_dir} -v"


    sub_eqn_file="$sub_eqns_dir/subgraph_0.eqn"
    sub_opt_eqn_file=$sub_eqns_dir/opt_subgraph_0.eqn
    $ABC_EXE -c "read_eqn ${sub_eqn_file}; st; resyn2; resyn2; resyn2; resyn2; st; write_eqn ${sub_opt_eqn_file}"
    cp -f $sub_opt_eqn_file $sub_eqn_file


    sub_eqn_file="$sub_eqns_dir/subgraph_1.eqn"
    sub_opt_eqn_file=$sub_eqns_dir/opt_subgraph_1.eqn
    $ABC_EXE -c "read_eqn ${sub_eqn_file}; st; resyn2; resyn2; resyn2; resyn2; st; write_eqn ${sub_opt_eqn_file}"
    cp -f $sub_opt_eqn_file $sub_eqn_file

    # for (( i=0; i<2; i++ )); do
    #     (
    #     sub_eqn_file="$sub_eqns_dir/subgraph_${i}.eqn"
    #     sub_opt_eqn_file=$sub_eqns_dir/opt_subgraph_${i}.eqn
    #     $ABC_EXE -c "read_eqn ${sub_eqn_file}; st; resyn2; resyn2; resyn2; resyn2; st; write_eqn ${sub_opt_eqn_file}"
    #     cp -f $sub_opt_eqn_file $sub_eqn_file
    #     ) &
    # done
    # wait

    $ABC_EXE -c "read_hmetis_eqns 2 $sub_eqns_dir; st; write_eqn $DUMP_BASE_DIR/rewrite.eqn; ";  


    $ABC_EXE -c "cec $DUMP_BASE_DIR/rewrite.eqn  $TARGET_EQN_FILE"
}


setup_and_parse_args "$@"

