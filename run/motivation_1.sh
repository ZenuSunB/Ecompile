#!/bin/bash

# -------------------------------------- 库设置 ----------------------------------------
source /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/utils/utils.sh
readonly LIB_VERSION="rvt" # "rvt" or "fvt"
readonly TARGET_LIB="asap7_${LIB_VERSION}"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly CACHE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/${TARGET_LIB}"
readonly POCONFIG_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/poconfig/"
POST_OPT="compress2rs; compress2rs;"

if [ "${LIB_VERSION}" == "rvt" ]; then
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_RVT_TT_nldm.scl ${LIB_FILE}
else
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_ALL_TT_nldm.scl ${LIB_FILE}
fi

# -------------------------------------- 工作区、数据和测试算法设置 ----------------------------------------
INPUT_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/E-Syn-2/dump/ISCAS85/c7552.eqn/area/optgraph2eqn"
BASE_WORK_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c7552_motivation"

target_dir="ISCAS85" 
target_eqn="c880.eqn"
random_seed="3407"
max_ham_dist=10
max_error_dist="9"
error_mode="ham" 
ALPHA=${ALPHA:-0.8}
BETA=$(awk -v a="$ALPHA" 'BEGIN{printf "%.6f", 1.0-a}')
ABC_BIN="abc"

# 【并行配置】最大并发进程数
MAX_CORES=10  

# -------------------------------------- 准备全局输出 CSV ----------------------------------------
REPORT_CSV="${BASE_WORK_DIR}/structural_bias_motivation_stats.csv"
mkdir -p "${BASE_WORK_DIR}"

# 【改动 1】更改表头，标识 std(标准差) 以及百分比 (%)
echo "filename,org_before_and,org_before_lev,org_after_and,org_after_lev,als_before_and_mean,als_before_and_std,als_before_lev_mean,als_before_lev_std,als_after_and_mean,als_after_and_std,als_after_lev_mean,als_after_lev_std,score_area_mean(%),score_area_std(%),score_lev_mean(%),score_lev_std(%),score_mix_mean(%),score_mix_std(%)" > "${REPORT_CSV}"

echo "======================================================================"
echo "Starting PARALLEL Motivation Experiment with Multiple Runs"
echo "Metrics displayed as Percentages (%) with Standard Deviation (std)"
echo "Results will be saved to: ${REPORT_CSV}"
echo "======================================================================"

# -------------------------------------- 核心解析函数 ----------------------------------------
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

# -------------------------------------- 并行遍历所有的 EQN 文件 ----------------------------------------
for ori_eqn in "${INPUT_DIR}"/*.eqn; do
    
    filename=$(basename -- "${ori_eqn}")
    work_dir="${BASE_WORK_DIR}/${filename%.eqn}"
    
    (
        echo ">>> [Start] Processing: ${filename}"
        
        mkdir -p "${work_dir}"
        rm -rf "${work_dir}"/*

        # 1. 预处理提取初始结构
        abc -c "read_scl ${LIB_FILE}; \
                read_eqn ${ori_eqn}; \
                cleanup -v; \
                short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
                write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als_init.eqn;" > "${work_dir}/prep.log" 2>&1

        local_results="${work_dir}/all_runs.csv"
        > "${local_results}" # 清空该文件

        # ------------------ 跑 3 遍实验 ------------------
        for run_idx in 1 2 3; do
            current_seed=$(( random_seed + run_idx - 1 ))
            cp "${work_dir}/als_init.eqn" "${work_dir}/als.eqn"

            # 2. 迭代近似综合 (ALS)
            local_last_update=0
            local_best_adp=""
            for iter in {1..100}; do
                log_file="${work_dir}/run${run_idx}_iter_${iter}.log"

                if [ "${error_mode}" == "error" ]; then
                    abc -c "sasimi_baseline_sat -s ${current_seed} -E -M ${max_error_dist} -t 1 -W 2 -T 1 -v -R 1024 -k 100 -p ${work_dir}/counterexamples_r${run_idx}.pat -B ${work_dir}/blacklist_r${run_idx}.txt -g ${work_dir}/ori.eqn -o ${work_dir}/als.eqn -P ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig ${work_dir}/als.eqn ${work_dir}/saturated_r${run_idx}.txt;" > "${log_file}" 2>&1
                else
                    abc -c "sasimi_baseline_sat -s ${current_seed} -m ${max_ham_dist} -t 1 -W 2 -T 1 -v -R 1024 -k 100 -p ${work_dir}/counterexamples_r${run_idx}.pat -B ${work_dir}/blacklist_r${run_idx}.txt -g ${work_dir}/ori.eqn -o ${work_dir}/als.eqn ${work_dir}/als.eqn ${work_dir}/saturated_r${run_idx}.txt;" > "${log_file}" 2>&1
                fi

                abc -c "read_eqn ${work_dir}/als.eqn; strash; ps;" >> "${log_file}" 2>&1

                and_count=$(grep -oP "and =\s*\K\d+" "${log_file}" | tail -n 1)
                lev_count=$(grep -oP "lev =\s*\K\d+" "${log_file}" | tail -n 1)

                if [ -n "${and_count}" ] && [ -n "${lev_count}" ]; then
                    adp=$(echo "${and_count} * ${lev_count}" | bc)
                    if [ -z "${local_best_adp}" ] || [ "${adp}" -lt "${local_best_adp}" ]; then
                        local_best_adp="${adp}"
                        local_last_update=0
                    else
                        local_last_update=$((local_last_update + 1))
                    fi
                else
                    local_last_update=$((local_last_update + 1))
                fi

                if [ ${local_last_update} -ge 3 ]; then
                    break 
                fi
            done

            # 3. 收集该遍的指标数据
            read -r org_before_and org_before_lev < <(run_abc_and_parse_last_stats "${work_dir}/ori.eqn" "strash; ps")
            read -r org_after_and org_after_lev < <(run_abc_and_parse_last_stats "${work_dir}/ori.eqn" "strash; ${POST_OPT}; strash; ps")
            read -r als_before_and als_before_lev < <(run_abc_and_parse_last_stats "${work_dir}/als.eqn" "strash; ps")
            read -r als_after_and als_after_lev < <(run_abc_and_parse_last_stats "${work_dir}/als.eqn" "strash; ${POST_OPT}; strash; ps")

            if [[ "$org_before_and" == "PARSE_ERROR" || "$als_after_and" == "PARSE_ERROR" ]]; then
                echo "    -> [WARNING] Parsing failed for Run ${run_idx} of ${filename}. Skipping this run."
                continue
            fi

            # 【改动 2】计算得分，并在这里直接乘以 100，转为百分比数值
            csv_line=$(awk \
                -v oba="${org_before_and}"  -v obl="${org_before_lev}" \
                -v ooa="${org_after_and}"   -v ool="${org_after_lev}" \
                -v aba="${als_before_and}"  -v abl="${als_before_lev}" \
                -v aaa="${als_after_and}"   -v aal="${als_after_lev}" \
                -v alpha="${ALPHA}"         -v beta="${BETA}" '
            BEGIN {
                eps = 1e-12;
                # 这里乘 100，把类似 0.6212 转为 62.12 (%)
                score_area = ((ooa - aaa) / (ooa + eps)) * 100;
                score_lev  = ((ool - aal) / (ool + eps)) * 100;
                score_mix  = alpha * score_area + beta * score_lev;
                
                printf("%d,%d,%d,%d,%d,%d,%d,%d,%.6f,%.6f,%.6f\n",
                       oba, obl, ooa, ool, aba, abl, aaa, aal, score_area, score_lev, score_mix);
            }')
            
            echo "${csv_line}" >> "${local_results}"
        done
        # --------------------------------------------------

        # 【改动 3】使用 awk 计算均值和标准差
        awk -v fname="${filename}" -F',' '
        {
            for(i=1; i<=NF; i++) {
                sum[i] += $i
                sum_sq[i] += ($i * $i)
            }
        }
        END {
            n = NR
            if (n == 0) {
                print fname",ERROR" > "'"${work_dir}/result_row.csv"'"
                exit 1
            }
            for(i=1; i<=NF; i++) {
                mean[i] = sum[i] / n
                if (n > 1) {
                    var_val = (sum_sq[i] - (sum[i] * sum[i] / n)) / (n - 1)
                    # 开根号转为标准差
                    std[i] = sqrt(var_val)
                } else {
                    std[i] = 0
                }
            }
            
            # 格式化输出最终行
            printf "%s", fname
            # 1-4 前置确定的面积/级数指标 (打印均值即可)
            for(i=1; i<=4; i++) printf ",%d", mean[i]
            
            # 5-8 综合后可变的面积/级数指标 (打印均值和标准差)
            for(i=5; i<=8; i++) printf ",%.2f,%.2f", mean[i], std[i]
            
            # 9-11 最终得分百分比 (打印均值和标准差，保留4位小数足够)
            for(i=9; i<=11; i++) printf ",%.4f,%.4f", mean[i], std[i]
            
            printf "\n"
        }' "${local_results}" > "${work_dir}/result_row.csv"

        echo "    -> [Done] ${filename} completed (3 Runs Mean/Std Calc)."

    ) & # 子进程结束符

    # 并发数量控制逻辑
    while (( $(jobs -p | wc -l) >= MAX_CORES )); do
        sleep 1
    done

done

# 等待所有后台进程完全执行完毕
echo "Waiting for all background jobs to finish..."
wait

echo "All jobs finished! Merging data..."

cat "${BASE_WORK_DIR}"/*/result_row.csv >> "${REPORT_CSV}"

echo "======================================================================"
echo "Parallel execution complete. Final CSV saved at:"
echo "${REPORT_CSV}"