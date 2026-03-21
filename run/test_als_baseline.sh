
#!/bin/bash
# -------------------------------------- 库设置 ----------------------------------------
source /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/utils/utils.sh
readonly LIB_VERSION="rvt" # "rvt" or "fvt"
readonly TARGET_LIB="asap7_${LIB_VERSION}"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly CACHE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/${TARGET_LIB}"
readonly POCONFIG_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/poconfig/"
if [ "${LIB_VERSION}" == "rvt" ]; then
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_RVT_TT_nldm.scl ${LIB_FILE}
else
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_ALL_TT_nldm.scl ${LIB_FILE}
fi
# -------------------------------------- 工作区、数据和测试算法设置 ----------------------------------------
work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp"
DATAFOLD="converted_circuit_strash"
target_dir="EPFL" # benchmark选择 
target_eqn="adder.eqn"
target="${target_dir}/${target_eqn}"
work_dir="${work_dir}/${target_dir}/${target_eqn%.eqn}/als_baseline"

mkdir -p ${work_dir}
rm -rf ${work_dir}/*
# 近似综合参数
max_ham_dist=21
max_error_dist="7600"
error_mode="error" # "ham" or "error"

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
        write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als.eqn; print_stats; map; write ${work_dir}/best.v;"

last_update=0
best_adp=""
for iter in {1..100}; do
    echo "Iteration: ${iter}"
    log_file="${work_dir}/iter_${iter}.log"

    if [ "${error_mode}" == "error" ]; then
        abc -c "sasimi_baseline_sat \
                -m ${max_ham_dist} \
                -e ${max_error_dist} \
                -v -R 1024 -k 100 \
                -p ${work_dir}/counterexamples.pat \
                -g ${work_dir}/ori.eqn \
                -o ${work_dir}/als.eqn \
                -P ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig \
                ${work_dir}/als.eqn \
                ${work_dir}/saturated.txt;" > "${log_file}" 2>&1
    else
        abc -c "sasimi_baseline_sat \
                -m ${max_ham_dist} \
                -v -R 1024 -k 100 \
                -p ${work_dir}/counterexamples.pat \
                -g ${work_dir}/ori.eqn \
                -o ${work_dir}/als.eqn \
                ${work_dir}/als.eqn \
                ${work_dir}/saturated.txt;" > "${log_file}" 2>&1
    fi

    abc -c "read_eqn ${work_dir}/als.eqn; strash; ps;" >> "${log_file}" 2>&1

    and_count=$(grep -oP "and =\s*\K\d+" "${log_file}" | tail -n 1)
    lev_count=$(grep -oP "lev =\s*\K\d+" "${log_file}" | tail -n 1)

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

    if grep -q "Final Valid Candidates (SAT Verified): 0" "${log_file}"; then
        echo "No valid candidates found in iteration ${iter}."
    fi

    if [ ${last_update} -ge 5 ]; then
        echo "No ADP improvement for 5 consecutive iterations, stopping early."
        break
    fi
done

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
