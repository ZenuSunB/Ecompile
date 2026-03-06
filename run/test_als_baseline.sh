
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
max_error_dist="58000000"

# -------------------------------------- 复制数据 ----------------------------------------
ori_eqn="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}"
abc -c "read_scl ${LIB_FILE}; \
        read_eqn ${ori_eqn}; \
        &get -n; \
        &st; &nf; &put; \
        cleanup_mapped -v; \
        short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
        write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als.eqn; print_stats;"

for iter in {1..100}; do
        echo "Iteration: ${iter}"
        abc -c "sasimi_baseline_sat \
                -m ${max_ham_dist} \
                -e ${max_error_dist} \
                -v -R 256 -k 100 \
                -p ${work_dir}/counterexamples.pat \
                -g ${work_dir}/ori.eqn \
                -o ${work_dir}/als.eqn \
                -P ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig \
                ${work_dir}/als.eqn \
                ${work_dir}/saturated.txt;"
        abc -c "read_eqn ${work_dir}/als.eqn; strash; ps"
done

abc -c "read_scl ${LIB_FILE}; \
        read_eqn ${work_dir}/als.eqn; \
        strash; \
        ps; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime; strash; \
        if -K 6 -g -C 8; strash; dch; map; topo; buffer; upsize; dnsize; stime;"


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
