#!/bin/bash

# ================= Configuration =================
# 路径定义
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly ROOT_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile"
readonly CACHE_DIR="${ROOT_DIR}/tmp/iterative_rewrite/cache"
readonly SEARCH_ROOT="${ROOT_DIR}/converted_circuit_strash"

# 独立的工作区基础路径
readonly WORK_DIR_BASE="${ROOT_DIR}/tmp/iterative_rewrite/all_results/iterative_rewrite3/batch_works"

# 结果输出目录
readonly RESULT_BASE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/all_results/iterative_rewrite3/result"
readonly LOG_DIR="${RESULT_BASE_DIR}/logs"
readonly FINAL_OUTPUT_CSV="${RESULT_BASE_DIR}/rewrite_results.csv"

# 历史基准数据源
readonly ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis/synthesis_results.csv"

# [新增] 重跑列表文件
readonly RERUN_LIST=""

# 算法参数
EXTRACTIONS=("fastest-greedy-delay" "fastest-greedy-slewdelay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
mode="delay"
extraction_mode=${EXTRACTIONS[0]}
is_baseline=0
iterations=20
# 子图划分参数
subgraph_w=2
subgraph_d=5
subgraph_m=100000
subgraph_f=300
# 改写参数
saturate_times=60
node_limit_ratio=20
is_use_subgraph="true"
last_global_opt="true"
merge_opt_efforts=1
# 模拟退火参数
parallel_ann_num=32
ann_iterations=4
delay_weight=0.1


# 确保目录存在
mkdir -p "${CACHE_DIR}"
mkdir -p "${LOG_DIR}"
mkdir -p "$(dirname "${FINAL_OUTPUT_CSV}")"

# 初始化结果文件头
if [ ! -f "${FINAL_OUTPUT_CSV}" ]; then
    echo "circuit,tool,mode,area,delay,depth,gates,status,runtime_sec,timestamp" > "${FINAL_OUTPUT_CSV}"
fi

# ==============================================================================
# 工具函数：从 execution.log 中解析 ABC 的 print_stats 输出
# ==============================================================================
extract_metrics_from_log() {
    local log_file=$1
    if [ ! -f "$log_file" ]; then echo "NA NA NA NA"; return; fi

    # 提取 Area, Delay, Gates (取最后一次出现的 WireLoad 行)
    local map_line=$(grep 'WireLoad' "$log_file" | tail -n 1)
    local area=$(echo "$map_line" | grep -oP 'Area\s*=\s*\K[0-9.]+' | head -1)
    local delay=$(echo "$map_line" | grep -oP 'Delay\s*=\s*\K[0-9.]+' | head -1)
    local gates=$(echo "$map_line" | grep -oP 'Gates\s*=\s*\K[0-9]+' | head -1)

    # 提取 Level
    local ps_line=$(grep 'lev\s*=' "$log_file" | tail -n 1)
    local lev=$(echo "$ps_line" | grep -oP 'lev\s*=\s*\K[0-9]+' | head -1)

    echo "${area:-NA} ${delay:-NA} ${lev:-NA} ${gates:-NA}"
}

# ================= Main Loop =================

echo "Starting batch processing..."
echo "Searching in: ${SEARCH_ROOT}"
echo "Logs -> ${LOG_DIR}"
echo "Results -> ${FINAL_OUTPUT_CSV}"

# [新增] 判断输入源
if [ -f "${RERUN_LIST}" ]; then
    echo "检测到重跑列表，仅运行失败案例..."
    input_source="cat ${RERUN_LIST}"       # 读取文件内容
    is_rerun_mode=1
else
    echo "全量扫描模式..."
    input_source="find ${SEARCH_ROOT} -type f -name *.eqn | sort" # 原来的逻辑
    is_rerun_mode=0
fi

# 递归查找所有 .eqn 文件
eval "$input_source" | while read line_item; do
    
    # [新增] 路径处理逻辑
    if [ "${is_rerun_mode}" -eq 1 ]; then
        # 如果是重跑模式，line_item 是相对路径，需要拼接 SEARCH_ROOT
        full_path="${SEARCH_ROOT}/${line_item}"
    else
        # 如果是全量模式，line_item 已经是绝对路径了
        full_path="${line_item}"
    fi
    
    # --- 1. 解析路径与环境准备 ---
    filename=$(basename "${full_path}")
    parent_dir=$(dirname "${full_path}")
    target_dir=$(basename "${parent_dir}")
    
    target_eqn="${filename}"
    circuit_name="${target_dir}_${target_eqn%.eqn}" 
    
    work_dir="${WORK_DIR_BASE}/${target_dir}/${filename%.eqn}"
    mkdir -p "${work_dir}"
    
    log_file="${LOG_DIR}/${circuit_name}.log"
    
    echo "----------------------------------------------------------------"
    echo "Processing: [${target_dir}] ${target_eqn}"
    
    # [新增] 计时开始 (纳秒级时间戳)
    start_ts=$(date +%s.%N)

    # ==============================================================================
    # 开始执行任务 (重定向输出到日志)
    # ==============================================================================
    {
        echo "=== Job Started: $(date) ==="
        echo "Circuit: ${full_path}"
        echo "Mode: ${mode}, Baseline: ${is_baseline}"
        echo ""

        # --- 2. 准备 ABC 命令 ---
        echo "[Init] Cleaning work directory..."
        rm -rf ${work_dir}/*
        
        if [ "${mode}" == "delay" ]; then
            command="read_scl ${LIB_FILE}; \
                    read_eqn ${full_path}; \
                    &get -n; \
                    &st; \
                    &if -K 6 -g -C 8; &st; \
                    &dch; &nf; &st; \
                    &dch; &nf; &st; \
                    &dch; &nf; \
                    &put; \
                    cleanup_mapped -v; \
                    short_names; \
                    write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"
            rewrite_mode="node_depth_cost"
        else
            command="read_scl ${LIB_FILE}; \
                    read_eqn ${full_path}; \
                    st; \
                    if -K 6 -g -C 8; st; \
                    compress2rs; \
                    compress2rs; \
                    &get -n; &st; \
                    &dch; &nf -a; &st; \
                    &dch; &nf -a; &st; \
                    &dch; &nf -a; \
                    &put; \
                    cleanup_mapped -v; \
                    short_names; \
                    write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"
            rewrite_mode="node_sum_cost"
        fi

        # --- 3. 生成或获取缓存 ---
        cache_v="${CACHE_DIR}/${circuit_name}.v"
        cache_eqn="${CACHE_DIR}/${circuit_name}.eqn"

        if [ -f "${cache_v}" ] && [ -f "${cache_eqn}" ]; then
            echo "[Step 1] Using cached baseline files."
            cp "${cache_v}" "${work_dir}/best.v"
            cp "${cache_eqn}" "${work_dir}/ori.eqn"
        else
            echo "[Step 1] Running ABC to generate baseline..."
            abc -c "$command"
            cp "${work_dir}/best.v" "${cache_v}"
            cp "${work_dir}/ori.eqn" "${cache_eqn}"
        fi

        # --- 4. 执行 Iterative Rewrite ---
        COMMON_ARGS="--input ${work_dir}/ori.eqn \
                     --work-dir ${work_dir} \
                     --ref-eqn ${work_dir}/ref.eqn \
                     --rewrite-mode ${rewrite_mode} \
                     --saturate-times 80 \
                     --node-limit-ratio 20"

        echo "[Step 2] Running iterative-rewrite tool..."
        
      
        if [ ${is_baseline} -eq 2 ]; then
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
                ${COMMON_ARGS} \
                --extract-mode random-sim-ann-based-faster-bottom-up-fast-par \
                --ann-iterations ${iterations} \
                --outer-iterations 1
                
        elif [ ${is_baseline} -eq 1 ]; then
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
                ${COMMON_ARGS} \
                --extract-mode ${extraction_mode} \
                --outer-iterations ${iterations} \
                --use-subgraph true \
                --last-global-opt true \
                --subgraph-w ${subgraph_w} \
                --subgraph-d ${subgraph_d} \
                --subgraph-m ${subgraph_m} \
                --subgraph-f ${subgraph_f} \
                --baseline

        elif [ ${is_baseline} -eq 0 ]; then
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
                ${COMMON_ARGS} \
                --extract-mode ${extraction_mode} \
                --outer-iterations ${iterations} \
                --use-subgraph true \
                --last-global-opt true \
                --subgraph-w ${subgraph_w} \
                --subgraph-d ${subgraph_d} \
                --subgraph-m ${subgraph_m} \
                --subgraph-f ${subgraph_f}
        fi

        # --- 5. 后处理与验证 ---
        echo "[Step 3] Running CEC Verification..."
        abc -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; topo; stime; ps; st; write_eqn ${work_dir}/best4cec.eqn;"
        abc -c "read_eqn ${work_dir}/ori.eqn; miter ${work_dir}/best4cec.eqn; &get; &cec -m"

        echo "=== Job Finished: $(date) ==="

    } > "${log_file}" 2>&1
    
    # [新增] 计时结束与计算
    end_ts=$(date +%s.%N)
    # 使用 bc 计算浮点差值，如果没有 bc 则回退到整数
    if command -v bc >/dev/null 2>&1; then
        runtime=$(echo "$end_ts - $start_ts" | bc -l)
        # 格式化保留2位小数
        runtime=$(printf "%.2f" "$runtime")
    else
        runtime=$(( ${end_ts%.*} - ${start_ts%.*} ))
    fi

    # --- 6. 检查结果 (CEC Status) ---
    if grep -q "Networks are equivalent" "${log_file}"; then
        cec_status_simple="success"
        cec_display="\033[32mPASS\033[0m"
    else
        cec_status_simple="failed"
        cec_display="\033[31mFAIL\033[0m"
    fi
    echo -e "  -> Status: ${cec_display} (Log: ${log_file})"

    # --- 7. 提取结果并写入汇总 ---
    read -r m_area m_delay m_depth m_gates <<< $(extract_metrics_from_log "${log_file}")
    
    if [ "${m_area}" != "NA" ]; then
        current_time=$(date '+%Y-%m-%d %H:%M:%S')
        tool_name="ITR_${mode}"
        
        # [修改] 使用计算出的 ${runtime} 替换 unknown
        final_csv_line="${circuit_name},${tool_name},${mode},${m_area},${m_delay},${m_depth},${m_gates},${cec_status_simple},${runtime},${current_time}"
        
        echo "${final_csv_line}" >> "${FINAL_OUTPUT_CSV}"
        
        echo -e "  -> \033[1mResult Analysis (Current vs History):\033[0m"
        (
            if [ -f "${ALL_RESULTS_CSV}" ]; then
                grep "${circuit_name},.*,${mode}," "${ALL_RESULTS_CSV}" | tail -n 5
            fi
            echo "CURRENT_RUN_MARKER,${final_csv_line}"
        ) | \
        awk -F, '
        BEGIN {
            printf "     %-25s %-12s %-12s %-8s %-10s %s\n", "Tool", "Area", "Delay", "Gates", "Runtime", "Time"
            print "     ------------------------------------------------------------------------------------------------"
        }
        {
            is_current = 0
            if ($1 == "CURRENT_RUN_MARKER") {
                is_current = 1
                for (i=1; i<NF; i++) $i=$(i+1)
                NF-- 
            }

            tool = $2
            area = $4
            delay = $5
            gates = $7
            runtime = $9
            timestamp = $10 " " $11

            if (is_current) {
                c_tool = "\033[1;33m" 
                c_val  = "\033[1;32m" 
                c_rst  = "\033[0m"
                printf "     %s%-25s%s %s%-12s%s %s%-12s%s %s%-8s%s %-10s %s  <-- YOURS\n", \
                    c_tool, tool, c_rst, \
                    c_val, area, c_rst, \
                    c_val, delay, c_rst, \
                    c_val, gates, c_rst, \
                    runtime, timestamp
            } else {
                printf "     %-25s %-12s %-12s %-8s %-10s %s\n", \
                    tool, area, delay, gates, runtime, timestamp
            }
        }'
    else
        echo -e "  -> \033[31mError: Failed to extract metrics from log.\033[0m"
    fi
    echo "" 

done

echo "----------------------------------------------------------------"
echo "All tasks completed."
echo "Summary saved to: ${FINAL_OUTPUT_CSV}"