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
cache_mode="2" # 0: 不使用 1：使用 2：原始eqn
target_dir="ISCAS85" # benchmark选择 
target_eqn="c7552.eqn"
target="${target_dir}/${target_eqn}"
work_dir="${work_dir}/${target_dir}/${target_eqn%.eqn}"

is_baseline=0 # baseline选择 0: Ecompile;  1: Ecompile_baseline;  2: E-morphic
is_if_baseline="true"
work_dir="${work_dir}/${is_baseline}"

if [ ${is_baseline} -eq 1 ]; then
    if [ "${is_if_baseline}" == "true" ]; then
        work_dir="${work_dir}_if"
    else
        work_dir="${work_dir}_resyn2"
    fi
fi
mkdir -p ${work_dir}
rm -rf ${work_dir}/*

# -------------------------------------- 算法参数设置 ----------------------------------------
# 提取模式和提取器
mode_str="20f;10iff"
echo "Mode String: ${mode_str}"
mode="delay"
EXTRACTIONS=("fastest-greedy-delay" "fastest-greedy-slewdelay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
extraction_mode=${EXTRACTIONS[0]}
# 迭代次数
iterations=20
# 子图划分参数
subgraph_w=2
subgraph_d=5
subgraph_m=100000
subgraph_is_use_departure="false"
subgraph_f=300
subgraph_mode_shift_ratio=0.5
# 改写参数
saturate_times=0
node_limit_ratio=0
is_use_subgraph="false"
last_global_opt="false"
merge_opt_efforts=1
is_semantic_eq_check="true"
# 模拟退火参数
parallel_ann_num=32
ann_iterations=20
delay_weight=0.1
# 近似综合参数
max_ham_dist=21
max_error_dist="0xFFFFF"
error_mode="ham" # "ham" or "error"

if [ "${mode}" == "delay" ]; then
    command="read_scl ${LIB_FILE}; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
            &get -n; \
            &st; \
            &if -K 6 -g -C 8; &st \
            &dch; &nf; &st; \
            &dch; &nf; &st; \
            &dch; &nf; \
            &put; \
            cleanup_mapped -v; \
            short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/best.eqn; print_stats;"
    rewrite_mode="node_depth_cost"
else
    command="read_scl ${LIB_FILE}; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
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
            short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/best.eqn; print_stats;"
    rewrite_mode="node_sum_cost"
fi
echo ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig 

# 先从$CACHE_DIR查看是否有${target_dir}_${target_eqn%.eqn}.v和${target_dir}_${target_eqn%.eqn}.eqn，有的话直接复制到work_dir下面
if [ -f ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v ] && [ -f ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ] && [ "$cache_mode" == "1" ]; then
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v ${work_dir}/best.v
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ${work_dir}/best.eqn
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ${work_dir}/ori.eqn
elif [ "$cache_mode" == "2" ]; then
    abc -c "read_scl ${LIB_FILE}; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
            &get -n; \
            &st; &nf; &put; \
            cleanup_mapped -v; \
            short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/best.eqn; print_stats;"
else
    abc -c "$command" 
    # 将best.v和ori.eqn以${target_dir}_${target_eqn}命名复制到readonly下面，方便后续批量脚本收集结果
    cp ${work_dir}/best.v ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v
    cp ${work_dir}/ori.eqn ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn
fi

common_args="--input ${work_dir}/ori.eqn  \
            --work-dir ${work_dir} \
            --ref-eqn ${work_dir}/ref.eqn \
            --rewrite-mode aigADP \
            --extract-mode $extraction_mode \
            --saturate-times $saturate_times \
            --outer-iterations $iterations \
            --node-limit-ratio $node_limit_ratio \
            --use-subgraph $is_use_subgraph \
            --subgraph-w $subgraph_w \
            --subgraph-d $subgraph_d \
            --subgraph-m $subgraph_m \
            --subgraph-is-use-departure $subgraph_is_use_departure \
            --subgraph-f $subgraph_f \
            --last-global-opt $last_global_opt \
            --merge-opt-efforts $merge_opt_efforts \
            --subgraph-mode-shift-ratio $subgraph_mode_shift_ratio \
            --mode-str $mode_str \
            --is-semantic-eq-check $is_semantic_eq_check \
            --poconfig ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig \
            --max-ham-dist $max_ham_dist \
            --max-error-dist $max_error_dist"

# E-morphic
if [ ${is_baseline} -eq 2 ]; then
/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
        --input ${work_dir}/ori.eqn  \
        --work-dir ${work_dir} \
        --ref-eqn ${work_dir}/ref.eqn \
        --extract-mode random-sim-ann-based-faster-bottom-up-fast-par \
        --rewrite-mode $rewrite_mode \
        --saturate-times $saturate_times \
        --ann-iterations $iterations \
        --outer-iterations 1 \
        --node-limit-ratio $node_limit_ratio
fi

# Ecompile_baseline
if [ ${is_baseline} -eq 1 ]; then
    if [ "${is_if_baseline}" == "true" ]; then
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
            $common_args \
            --baseline \
            --temp-flag
        else
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
            $common_args \
            --baseline
    fi
fi

# Ecompile
if [ ${is_baseline} -eq 0 ]; then
    /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
        $common_args \
        --parallel-ann-num $parallel_ann_num \
        --ann-iterations $ann_iterations \
        --delay-weight $delay_weight
fi

abc -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; \
        topo; stime; ps; \
        st; write_eqn ${work_dir}/best4cec.eqn;"

abc -c "read_eqn ${work_dir}/ori.eqn; miter ${work_dir}/best4cec.eqn; &get; &cec -m"

abc -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; \
        topo; stime -p;" > ${work_dir}/stime.log

yosys -p "read_verilog ${work_dir}/best.v; rename -top merged_netlist; write_verilog -noattr -noexpr -nohex -nodec ${work_dir}/best_rename.v; " > /dev/null 

echo "${work_dir}/stime.log"

ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis_${LIB_VERSION}/synthesis_results.csv"
print_synthesis_report "${target_dir}" "${target_eqn}" "${mode}" "${ALL_RESULTS_CSV}"
ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis_${LIB_VERSION}_dc_ultra/synthesis_results.csv"
print_synthesis_report "${target_dir}" "${target_eqn}" "${mode}" "${ALL_RESULTS_CSV}"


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

# # ==================== 最大误差距离搜索与误差仿真 ====================
# # 1. 准备路径变量
# ori_eqn="${work_dir}/ori.eqn"
# best_eqn="${work_dir}/best4cec.eqn"
# miter_blif="${work_dir}/miter_ed.blif" # 注意这里用了不同的 miter 文件名
# test_pat="${work_dir}/max_ed_counterexample.pat"
# config_file="${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig"

# # 2. 确定搜索上限
# # 用户指定: 0xFFFF * 16
# # Bash 原生支持十六进制运算，结果会自动转为十进制整数
# # 0xFFFF = 65535, * 16 = 1,048,560
# search_limit=$(( 0xFFFF * 16 ))
# echo "Setting Search Upper Limit: 0xFFFF * 16 = ${search_limit}"

# # 3. 调用二分搜索函数
# # 使用 $() 捕获 stdout 的输出作为 MAX_ED 的值
# MAX_ED_STR=$(find_max_ed "$ori_eqn" "$best_eqn" "$miter_blif" "$test_pat" "$config_file" "$search_limit")
# echo "------------------------------------------------------------"
# echo "Approximate Max Error Distance: $MAX_ED_STR"
# echo "Counterexample saved to: $test_pat"
# echo "------------------------------------------------------------"
# # 4. 只有当发现误差 (MaxED > 0) 时才进行 VECBEE 仿真
# if [ "$MAX_ED_STR" != "0" ]; then
#     # 转换格式供仿真器使用
#     abc -c "read_eqn ${best_eqn}; write_blif ${work_dir}/als2.blif" > /dev/null
#     abc -c "read_eqn ${ori_eqn}; write_blif ${work_dir}/ori.blif" > /dev/null
    
#     echo "Running VECBEE simulation with the worst-case pattern..."
    
#     # 调用仿真工具
#     docker exec als_min_container bash -c "/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics \
#         ${work_dir}/ori.blif \
#         ${work_dir}/als2.blif \
#         1000000 \
#         -pat ${test_pat} \
#         ${config_file}"
# else
#     echo "Circuits are strictly equivalent (Max ED = 0). Skipping simulation."
# fi