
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
target_dir="ISCAS85" # benchmark选择 
target_eqn="c7552.eqn"
target="${target_dir}/${target_eqn}"
work_dir="${work_dir}/${target_dir}/${target_eqn%.eqn}/als_baseline"

mkdir -p ${work_dir}
rm -rf ${work_dir}/*
# 近似综合参数
max_ham_dist=21
max_error_dist="0xFFFFF"

# -------------------------------------- 复制数据 ----------------------------------------
ori_eqn="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}"
abc -c "read_scl ${LIB_FILE}; \
        read_eqn ${ori_eqn}; \
        &get -n; \
        &st; &nf; &put; \
        cleanup_mapped -v; \
        short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
        write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/als.eqn; print_stats;"

for iter in {1..20}; do
        echo "Iteration: ${iter}"
        abc -c "sasimi_baseline_sat -m ${max_ham_dist} -v -R 8196 -k 100 \
                -p ${work_dir}/counterexamples.pat \
                -g ${work_dir}/ori.eqn \
                -o ${work_dir}/als.eqn \
                ${work_dir}/als.eqn \
                ${work_dir}/saturated.txt;"
        abc -c "read_scl ${LIB_FILE}; \
                read_eqn ${work_dir}/als.eqn; \
                strash; \
                ps; \
                if -K 6 -g -C 8; \
                if -K 6 -g -C 8; \
                dch; map; topo; buffer; upsize; dnsize; stime;"

        abc -c "read_eqn ${work_dir}/als.eqn; st; write_eqn ${work_dir}/best4cec.eqn;"
                
done

abc -c "read_eqn ${work_dir}/als.eqn; st; write_eqn ${work_dir}/best4cec.eqn;"
        
# ==================== 最大汉明距离搜索与误差仿真 ====================
# 1. 准备路径变量
ori_eqn="${work_dir}/ori.eqn"
best_eqn="${work_dir}/best4cec.eqn"
miter_blif="${work_dir}/miter_hd.blif"
test_pat="${work_dir}/max_hd_counterexample.pat" # 最终反例文件

# 2. 获取 PO 数量作为搜索上限 (默认 256)
po_count=$(abc -c "read_eqn ${ori_eqn}; print_stats" | grep "o/o =" | awk '{print $5}')
[ -z "$po_count" ] && po_count=256

# 3. 调用二分搜索函数
# 函数会自动把导致最大误差的 pattern 保存到 $test_pat
find_max_hd "$ori_eqn" "$best_eqn" "$miter_blif" "$test_pat" "$po_count"
MAX_HD=$?

echo "------------------------------------------------------------"
echo "Approximate Max Hamming Distance: $MAX_HD"
echo "Counterexample saved to: $test_pat"
echo "------------------------------------------------------------"
# 4. 只有当发现误差 (MaxHD > 0) 时才进行 VECBEE 仿真
if [ $MAX_HD -gt 0 ]; then
    abc -c "read_eqn ${best_eqn}; write_blif ${work_dir}/als2.blif" > /dev/null
    abc -c "read_eqn ${ori_eqn}; write_blif ${work_dir}/ori.blif" > /dev/null
    echo "Running VECBEE simulation with the worst-case pattern..."
    # 调用仿真工具，传入刚才二分搜索得到的 test_pat
    docker exec als_min_container bash -c "/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics \
        ${work_dir}/ori.blif \
        ${work_dir}/als2.blif \
        1000000 \
        -pat ${test_pat} \
        ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig"
else
    echo "Circuits are strictly equivalent (Max HD = 0). Skipping simulation."
fi

