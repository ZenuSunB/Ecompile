
#!/bin/bash
# -------------------------------------- 库设置 ----------------------------------------
source /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/utils/utils.sh
readonly LIB_VERSION="rvt" # "rvt" or "fvt"
readonly TARGET_LIB="asap7_${LIB_VERSION}"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly CACHE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/${TARGET_LIB}"
readonly POCONFIG_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/poconfig/"
POST_OPT="compress2rs; compress2rs; compress2rs;"
if [ "${LIB_VERSION}" == "rvt" ]; then
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_RVT_TT_nldm.scl ${LIB_FILE}
else
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_ALL_TT_nldm.scl ${LIB_FILE}
fi
# -------------------------------------- 工作区、数据和测试算法设置 ----------------------------------------
work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp"
DATAFOLD="converted_circuit_strash"
target_dir="ISCAS85" # benchmark选择 
random_seed="3407"
target_eqn="c7552.eqn"
target="${target_dir}/${target_eqn}"
work_dir="${work_dir}/${target_dir}/${target_eqn%.eqn}/als_baseline"

mkdir -p ${work_dir} 
rm -rf ${work_dir}/*
# 近似综合参数
max_ham_dist=21
max_error_dist="9"
error_mode="ham" # "ham" or "error"
# 4 种传统优化算子
reshape_str="strash"
# reshape_str="if -K 6 -g -C 8; compress2rs; compress2rs; fraig; strash"
# reshape_str="if -K 6 -g -C 8; if -K 6 -g -C 8; strash"
# reshape_str="compress2rs; compress2rs; compress2rs; strash"
# -------------------------------------- 复制数据 ----------------------------------------
ori_eqn="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}"
# abc -c "read_scl ${LIB_FILE}; \
#         read_eqn ${ori_eqn}; \
#         cleanup -v; \
#         short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
#         write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als.eqn; print_stats; map; write ${work_dir}/best.v;"

abc -c "read_scl ${LIB_FILE}; \
        read_eqn ${ori_eqn}; \
        cleanup -v; \
        short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
        ${reshape_str}; \
        write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als.eqn; print_stats; map; write ${work_dir}/best.v;"

last_update=0
best_adp=""
for iter in {1..500}; do
    echo "Iteration: ${iter}"
    log_file="${work_dir}/iter_${iter}.log"

    if [ "${error_mode}" == "error" ]; then
        abc -c "sasimi_baseline_sat \
                -s ${random_seed} \
                -E \
                -M ${max_error_dist} \
                -t 1 \
                -W 2 \
                -T 1 \
                -v -R 1024 -k 100 -A 5 \
                -p ${work_dir}/counterexamples.pat \
                -B ${work_dir}/blacklist.txt \
                -g ${work_dir}/ori.eqn \
                -o ${work_dir}/als.eqn \
                -P ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig \
                ${work_dir}/als.eqn \
                ${work_dir}/saturated.txt;" > "${log_file}" 2>&1
    else
        abc -c "sasimi_baseline_sat \
                -s ${random_seed} \
                -m ${max_ham_dist} \
                -t 1 \
                -W 2 \
                -T 1 \
                -v -R 1024 -k 100 -A 5 \
                -p ${work_dir}/counterexamples.pat \
                -B ${work_dir}/blacklist.txt \
                -g ${work_dir}/ori.eqn \
                -o ${work_dir}/als.eqn \
                ${work_dir}/als.eqn \
                ${work_dir}/saturated.txt;" > "${log_file}" 2>&1
    fi

    abc -c "read_eqn ${work_dir}/als.eqn; strash; ps;" >> "${log_file}" 2>&1

    and_count=$(grep -oP "and =\s*\K\d+" "${log_file}" | tail -n 1)
    lev_count=$(grep -oP "lev =\s*\K\d+" "${log_file}" | tail -n 1)

    abc -c "read_eqn ${work_dir}/als.eqn; ${reshape_str}; write ${work_dir}/als.eqn;" >> "${log_file}" 2>&1


    if [ -n "${and_count}" ] && [ -n "${lev_count}" ]; then
        adp=$(echo "${and_count} * ${lev_count}" | bc)
        echo "and_count: ${and_count}, lev_count: ${lev_count}, adp: ${adp}"

        if [ -z "${best_adp}" ] || [ "${adp}" -lt "${best_adp}" ]; then
            best_adp="${adp}"
            last_update=0
        else
            last_update=$((last_update + 1))
        fi
    else
        echo "Failed to extract and_count / lev_count from ${log_file}"
        last_update=$((last_update + 1))
    fi

    if grep -q "Final Valid Candidates (SAT Verified): 0 / 0" "${log_file}"; then
        echo "No valid candidates found in iteration ${iter}."
        break
    fi

    # if [ ${last_update} -ge 3 ]; then
    #     echo "No ADP improvement for 3 consecutive iterations, stopping early."
    #     break
    # fi
done

# area / level 的权重
ALPHA=${ALPHA:-0.8}   # 0.8 表示更偏向 area
BETA=$(awk -v a="$ALPHA" 'BEGIN{printf "%.6f", 1.0-a}')

ABC_BIN="abc"
ORI_EQN="${work_dir}/ori.eqn"
ALS_EQN="${work_dir}/als.eqn"

run_abc_and_parse_last_stats() {
    local eqn_file="$1"
    local abc_cmd="$2"
    local out

    out=$("${ABC_BIN}" -c "read_eqn ${eqn_file}; ${abc_cmd};" 2>/dev/null)

    # 修复：使用更兼容的 awk 语法，遍历列来寻找 "and" "=" "数值" 组合
    printf "%s\n" "$out" | awk '
    {
        for (i = 1; i <= NF - 2; i++) {
            if ($i == "and" && $(i+1) == "=") {
                and_val = $(i+2);
            }
            if ($i == "lev" && $(i+1) == "=") {
                lev_val = $(i+2);
            }
        }
    }
    END {
        if (and_val == "" || lev_val == "") {
            # 避免返回空值导致后续的计算发生除零或全零错误
            print "PARSE_ERROR PARSE_ERROR"; 
            exit 1;
        }
        print and_val, lev_val;
    }'
}

# 1) 原始网表，不做 post-opt
read -r org_before_and org_before_lev < <(
    run_abc_and_parse_last_stats "${ORI_EQN}" "strash; ps"
)

# 2) 原始网表，做 matched exact cleanup
read -r org_after_and org_after_lev < <(
    run_abc_and_parse_last_stats "${ORI_EQN}" "strash; ${POST_OPT}; strash; ps"
)

# 3) ALS 输出，不做 post-opt
read -r als_before_and als_before_lev < <(
    run_abc_and_parse_last_stats "${ALS_EQN}" "strash; ps"
)

# 4) ALS 输出，再做相同 post-opt
read -r als_after_and als_after_lev < <(
    run_abc_and_parse_last_stats "${ALS_EQN}" "strash; ${POST_OPT} strash; ps"
)

# 如果出现解析错误，提前拦截
if [[ "$org_before_and" == "PARSE_ERROR" || "$als_after_and" == "PARSE_ERROR" ]]; then
    echo "Error: Failed to parse ABC output. Please check ABC execution and output format."
    exit 1
fi

# 计算评分和诊断指标
awk \
    -v oba="${org_before_and}"  -v obl="${org_before_lev}" \
    -v ooa="${org_after_and}"   -v ool="${org_after_lev}" \
    -v aba="${als_before_and}"  -v abl="${als_before_lev}" \
    -v aaa="${als_after_and}"   -v aal="${als_after_lev}" \
    -v alpha="${ALPHA}"         -v beta="${BETA}" '
BEGIN {
    eps = 1e-12;

    # -----------------------------
    # 核心结构评分：近似相对 exact baseline 的额外收益
    # -----------------------------
    score_area = (ooa - aaa) / (ooa + eps);
    score_lev  = (ool - aal) / (ool + eps);
    score_mix  = alpha * score_area + beta * score_lev;

    # -----------------------------
    # 辅助诊断 1：exact cleanup 本身去掉了多少
    # 用来判断“是不是只是冗余很多”
    # -----------------------------
    exact_cleanup_area = (oba - ooa) / (oba + eps);
    exact_cleanup_lev  = (obl - ool) / (obl + eps);

    # -----------------------------
    # 辅助诊断 2：ALS 后 post-opt 还能再释放多少
    # 说明 ALS 是否打开了新的可优化结构
    # -----------------------------
    als_postopt_area = (aba - aaa) / (aba + eps);
    als_postopt_lev  = (abl - aal) / (abl + eps);

    # -----------------------------
    # 辅助诊断 3：从 org_before 到 als_after 的总收益
    # -----------------------------
    total_area_gain = (oba - aaa) / (oba + eps);
    total_lev_gain  = (obl - aal) / (obl + eps);

    printf("========== Raw Stats ==========\n");
    printf("org_before_opt : and=%d lev=%d\n", oba, obl);
    printf("org_after_opt  : and=%d lev=%d\n", ooa, ool);
    printf("als_before_opt : and=%d lev=%d\n", aba, abl);
    printf("als_after_opt  : and=%d lev=%d\n", aaa, aal);

    printf("\n========== Core Structural Scores ==========\n");
    printf("score_area = %.6f\n", score_area);
    printf("score_lev  = %.6f\n", score_lev);
    printf("score_mix  = %.6f   (alpha=%.2f, beta=%.2f)\n", score_mix, alpha, beta);

    printf("\n========== Diagnostics ==========\n");
    printf("exact_cleanup_area = %.6f\n", exact_cleanup_area);
    printf("exact_cleanup_lev  = %.6f\n", exact_cleanup_lev);
    printf("als_postopt_area   = %.6f\n", als_postopt_area);
    printf("als_postopt_lev    = %.6f\n", als_postopt_lev);
    printf("total_area_gain    = %.6f\n", total_area_gain);
    printf("total_lev_gain     = %.6f\n", total_lev_gain);

    printf("\n========== CSV ==========\n");
    printf("org_before_and,org_before_lev,org_after_and,org_after_lev,als_before_and,als_before_lev,als_after_and,als_after_lev,score_area,score_lev,score_mix\n");
    printf("%d,%d,%d,%d,%d,%d,%d,%d,%.6f,%.6f,%.6f\n",
           oba,obl,ooa,ool,aba,abl,aaa,aal,score_area,score_lev,score_mix);
}'
# run_post_optimization_and_eval_with_abc "${work_dir}" "${LIB_FILE}"

run_post_optimization_and_eval_with_dc \
    "${work_dir}" \
    "${LIB_FILE}" \
    "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/script/from_sog/dc_resyn_iccad.tcl" \
    "dc_data1" \
    "als.eqn"

abc -c "read_eqn ${work_dir}/als.eqn; st; write_eqn ${work_dir}/best4cec.eqn;"
        
# ==================== 最大汉明距离 / 最大误差距离 搜索与误差仿真 ====================
run_hd_ed_search_and_sim \
  "${work_dir}/ori.eqn" \
  "${work_dir}/best4cec.eqn" \
  "${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig" \
  "${work_dir}" \
  "${max_error_dist}" \
  100000 \
  als_min_container \
  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics
