#!/bin/bash

# -------------------------------------- 库设置 ----------------------------------------
source /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/utils/utils.sh
readonly LIB_VERSION="rvt" # "rvt" or "fvt"
readonly TARGET_LIB="asap7_${LIB_VERSION}"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly POCONFIG_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/poconfig/"

if [ "${LIB_VERSION}" == "rvt" ]; then
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_RVT_TT_nldm.scl ${LIB_FILE}
else
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_ALL_TT_nldm.scl ${LIB_FILE}
fi

# -------------------------------------- 工作区、数据设置 ----------------------------------------
DATAFOLD="converted_circuit_strash"
target_dir="ISCAS85" 
target_eqn="c5315.eqn"
target="${target_dir}/${target_eqn}"
ori_eqn="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}"

BASE_WORK_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/${target_dir}/${target_eqn%.eqn}/motivation_batch"
mkdir -p "${BASE_WORK_DIR}"

# 近似综合参数
base_random_seed=3407
max_ham_dist=24
max_error_dist="9"
error_mode="ham" 
ABC_BIN="abc"

# 【并行配置】最大并发进程数
MAX_CORES=20

# -------------------------------------- 4种配置定义 ----------------------------------------
# 使用数组定义 4 种算子及其简称（简称用于写入 CSV 作为标签）
# CONFIG_NAMES=(
#     "strash_only"
#     "if_comp_fraig_strash"
#     "double_if_strash"
#     "double_comp_strash"
# )
# CONFIG_CMDS=(
#     "strash"
#     "if -K 6 -g -C 8; compress2rs; compress2rs; fraig; strash"
#     "if -K 6 -g -C 8; if -K 6 -g -C 8; strash"
#     "compress2rs; compress2rs; strash"
# )
CONFIG_NAMES=(
    "double_if_strash"
    "double_comp_strash"
)
CONFIG_CMDS=(
    "if -K 6 -g -C 8; if -K 6 -g -C 8; strash"
    "compress2rs; compress2rs; strash"
)
POST_OPT="compress2rs; compress2rs; compress2rs; compress2rs; compress2rs; compress2rs; compress2rs; compress2rs; compress2rs; compress2rs;"
# -------------------------------------- 准备输出 CSV ----------------------------------------
SUMMARY_CSV="${BASE_WORK_DIR}/motivation_summary.csv"
TRACE_CSV="${BASE_WORK_DIR}/motivation_iteration_trace.csv"

# 写入表头
echo "config,seed,org_before_and,org_before_lev,org_after_and,org_after_lev,als_before_and,als_before_lev,als_after_and,als_after_lev" > "${SUMMARY_CSV}"
echo "config,seed,iteration,and_count,lev_count,adp" > "${TRACE_CSV}"

echo "======================================================================"
echo "Starting PARALLEL Motivation Batch Experiment"
echo "Configs: 4 | Seeds per Config: 10 | Total Jobs: 40"
echo "Summary output: ${SUMMARY_CSV}"
echo "Trace output:   ${TRACE_CSV}"
echo "======================================================================"

# -------------------------------------- 解析函数 ----------------------------------------
run_abc_and_parse_last_stats() {
    local eqn_file="$1"
    local abc_cmd="$2"
    local out

    out=$("${ABC_BIN}" -c "read_eqn ${eqn_file}; ${abc_cmd};" 2>/dev/null)

    printf "%s\n" "$out" | awk '
    {
        for (i = 1; i <= NF - 2; i++) {
            if ($i == "and" && $(i+1) == "=") and_val = $(i+2);
            if ($i == "lev" && $(i+1) == "=") lev_val = $(i+2);
        }
    }
    END {
        if (and_val == "" || lev_val == "") {
            print "PARSE_ERROR PARSE_ERROR"; 
            exit 1;
        }
        print and_val, lev_val;
    }'
}

# -------------------------------------- 核心嵌套循环 ----------------------------------------
# 外层循环：遍历 4 种配置
for i in "${!CONFIG_NAMES[@]}"; do
    conf_name="${CONFIG_NAMES[$i]}"
    reshape_str="${CONFIG_CMDS[$i]}"

    # 内层循环：遍历 10 个种子
    for run_idx in {1..10}; do
        seed=$(( base_random_seed + run_idx - 1 ))
        
        # 为每个 <配置+种子> 建立隔离工作区
        work_dir="${BASE_WORK_DIR}/${conf_name}_seed${seed}"
        
        (
            echo ">>> [Start] Config: ${conf_name} | Seed: ${seed}"
            
            mkdir -p "${work_dir}"
            rm -rf "${work_dir}"/*

            # 1. 预处理 (注入当前的 reshape_str)
            abc -c "read_scl ${LIB_FILE}; \
                    read_eqn ${ori_eqn}; \
                    cleanup -v; \
                    short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
                    ${reshape_str}; \
                    write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als.eqn;" > "${work_dir}/prep.log" 2>&1

            # 临时存放当前进程的 trace 数据
            local_trace="${work_dir}/local_trace.csv"
            > "${local_trace}"

            # 2. 迭代近似综合 (ALS)
            last_update=0
            best_adp=""
            for iter in {1..200}; do
                log_file="${work_dir}/iter_${iter}.log"

                if [ "${error_mode}" == "error" ]; then
                    abc -c "sasimi_baseline_sat -s ${seed} -E -M ${max_error_dist} -t 1 -W 2 -T 1 -v -R 8196 -k 0 -A 1 -p ${work_dir}/counterexamples.pat -B ${work_dir}/blacklist.txt -g ${work_dir}/ori.eqn -o ${work_dir}/als.eqn -P ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig ${work_dir}/als.eqn ${work_dir}/saturated.txt;" > "${log_file}" 2>&1
                else
                    abc -c "sasimi_baseline_sat -s ${seed} -m ${max_ham_dist} -t 1 -W 2 -T 1 -v -R 8196 -k 0 -A 1 -p ${work_dir}/counterexamples.pat -B ${work_dir}/blacklist.txt -g ${work_dir}/ori.eqn -o ${work_dir}/als.eqn ${work_dir}/als.eqn ${work_dir}/saturated.txt;" > "${log_file}" 2>&1
                fi

                # 获取当前 Iteration 后的 and/lev
                abc -c "read_eqn ${work_dir}/als.eqn; strash; ps;" >> "${log_file}" 2>&1

                and_count=$(grep -oP "and =\s*\K\d+" "${log_file}" | tail -n 1)
                lev_count=$(grep -oP "lev =\s*\K\d+" "${log_file}" | tail -n 1)

                # 将当前迭代数据写入 local_trace
                if [ -n "${and_count}" ] && [ -n "${lev_count}" ]; then
                    adp=$(echo "${and_count} * ${lev_count}" | bc)
                    echo "${conf_name},${seed},${iter},${and_count},${lev_count},${adp}" >> "${local_trace}"

                    if [ -z "${best_adp}" ] || [ "${adp}" -lt "${best_adp}" ]; then
                        best_adp="${adp}"
                        last_update=0
                    else
                        last_update=$((last_update + 1))
                    fi
                else
                    last_update=$((last_update + 1))
                fi

                # 【注意】按照你提供的新脚本，ALS在每次迭代末尾还要执行一次 reshape_str
                # abc -c "read_eqn ${work_dir}/als.eqn; ${reshape_str}; write ${work_dir}/als.eqn;" >> "${log_file}" 2>&1
                abc -c "read_eqn ${work_dir}/als.eqn; write ${work_dir}/als.eqn;" >> "${log_file}" 2>&1

                if grep -q "Final Valid Candidates (SAT Verified): 0" "${log_file}"; then
                    break
                fi
                
                # # 如果你想恢复连续10次无优化停止，取消注释即可
                # if [ ${last_update} -ge 10 ]; then break; fi
            done

            # 3. 收集最终的 4 组对比数据 (根据你的需求，调整了 after_opt 的命令为 compress2rs 三连)
            ORI_EQN_LOCAL="${work_dir}/ori.eqn"
            ALS_EQN_LOCAL="${work_dir}/als.eqn"

            read -r oba obl < <(run_abc_and_parse_last_stats "${ORI_EQN_LOCAL}" "strash; ps")
            read -r ooa ool < <(run_abc_and_parse_last_stats "${ORI_EQN_LOCAL}" "strash; ${POST_OPT}; strash; ps")
            read -r aba abl < <(run_abc_and_parse_last_stats "${ALS_EQN_LOCAL}" "strash; ps")
            read -r aaa aal < <(run_abc_and_parse_last_stats "${ALS_EQN_LOCAL}" "strash; ${POST_OPT}; strash; ps")

            if [[ "$oba" == "PARSE_ERROR" || "$aaa" == "PARSE_ERROR" ]]; then
                echo "${conf_name},${seed},ERROR,ERROR,ERROR,ERROR,ERROR,ERROR,ERROR,ERROR" > "${work_dir}/local_summary.csv"
                echo "    -> [ERROR] Parse failed for ${conf_name} Seed ${seed}"
            else
                echo "${conf_name},${seed},${oba},${obl},${ooa},${ool},${aba},${abl},${aaa},${aal}" > "${work_dir}/local_summary.csv"
                echo "    -> [Done] Config: ${conf_name} | Seed: ${seed} completed."
            fi

        ) & # 子进程结束符

        # 并发控制
        while (( $(jobs -p | wc -l) >= MAX_CORES )); do
            sleep 1
        done

    done
done

# 等待所有后台任务完成
echo "Waiting for all background jobs to finish..."
wait

echo "All jobs finished! Merging data..."

# 合并汇总 CSV 和 轨迹 CSV
cat "${BASE_WORK_DIR}"/*/local_summary.csv >> "${SUMMARY_CSV}"
cat "${BASE_WORK_DIR}"/*/local_trace.csv >> "${TRACE_CSV}"

echo "======================================================================"
echo "Experiment Complete!"
echo "Data ready for analysis:"
echo "1. Summary: ${SUMMARY_CSV}"
echo "2. Traces:  ${TRACE_CSV}"