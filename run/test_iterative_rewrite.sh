#!/bin/bash
# -------------------------------------- Project Root Directory Settings ----------------------------------------
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
export PROJECT_ROOT

# -------------------------------------- External Tool Path Settings ----------------------------------------
export ALS_ROOT="${ALS_ROOT:-${PROJECT_ROOT}/baseline}"
CALC_ERROR_METRICS="${ALS_ROOT}/VECBEE/SASIMI-VECBEE/calc_error_metrics"

# -------------------------------------- Library Settings ----------------------------------------
source "$PROJECT_ROOT/run/utils/utils.sh"
readonly LIB_VERSION="rvt" # "rvt" or "fvt"
readonly TARGET_LIB="asap7_${LIB_VERSION}"
readonly LIB_FILE="$PROJECT_ROOT/abc/asap7_clean.scl"
readonly CACHE_DIR="$PROJECT_ROOT/tmp/iterative_rewrite/cache/${TARGET_LIB}"
readonly POCONFIG_DIR="$PROJECT_ROOT/poconfig/"
POST_OPT="compress2rs; compress2rs;"
if [ "${LIB_VERSION}" == "rvt" ]; then
  cp -r "$PROJECT_ROOT/pdk/asap7sc7p5t_RVT_TT_nldm.scl" ${LIB_FILE}
else
  cp -r "$PROJECT_ROOT/pdk/asap7sc7p5t_ALL_TT_nldm.scl" ${LIB_FILE}
fi

# -------------------------------------- Workspace, Data and Test Algorithm Settings ----------------------------------------
work_dir="$PROJECT_ROOT/tmp/iterative_rewrite/works_temp"
DATAFOLD="test_benchmark"
cache_mode="2" # 0: 不使用 1：使用 2：原始eqn
target_dir="EPFL" # benchmark选择 
target_eqn="adder.eqn"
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

# -------------------------------------- Algorithm Parameter Settings ----------------------------------------
# Extraction mode and extractor
mode_str="100f"
echo "Mode String: ${mode_str}"
mode="delay"
EXTRACTIONS=("fastest-greedy-delay" "fastest-greedy-slewdelay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
extraction_mode=${EXTRACTIONS[0]}
# Number of iterations
iterations=20
# Subgraph partitioning parameters
subgraph_w=2
subgraph_d=5
subgraph_m=100000
subgraph_is_use_departure="false"
subgraph_f=300
subgraph_mode_shift_ratio=0.5
# Rewrite parameters
saturate_times=120
node_limit_ratio=10
is_use_subgraph="false"
last_global_opt="false"
merge_opt_efforts=2
is_semantic_eq_check="false"
# Simulated annealing parameters
parallel_ann_num=8
ann_iterations=6
delay_weight=0.1
# Approximate synthesis parameters
n_topk=100
min_acc=0
max_ham_dist=0
max_error_dist="7600"
error_mode="error" # "ham" or "error"
lac_mode=0 # 0: const-lac; 1: sasimi-lac; 2: const-lac first then sasimi-lac
is_function_reduce="false"
n_works=1
n_patterns=1025
n_satsolver_works=1
random_seed=1413144141
n_alsround_perrewrite=10000
error_bound_length=1

if [ "${mode}" == "delay" ]; then
    command="read_scl ${LIB_FILE}; \
            read_eqn $PROJECT_ROOT/${DATAFOLD}/${target}; \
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
            read_eqn $PROJECT_ROOT/${DATAFOLD}/${target}; \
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
    # abc -c "read_scl ${LIB_FILE}; \
    #         read_eqn $PROJECT_ROOT/${DATAFOLD}/${target}; \
    #         &get -n; \
    #         &st; &nf; &put; \
    #         cleanup_mapped -v; \
    #         short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
    #         write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/best.eqn; print_stats;"
    abc -c "read_scl ${LIB_FILE}; \
            read_eqn $PROJECT_ROOT/${DATAFOLD}/${target}; \
            cleanup -v; \
            short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
            write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/best.eqn; print_stats; map -a; write ${work_dir}/best.v;"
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
            --error-mode $error_mode \
            --max-ham-dist $max_ham_dist \
            --max-error-dist $max_error_dist \
            --lac-mode $lac_mode \
            --n-works $n_works \
            --n-satsolver-works $n_satsolver_works \
            --n-patterns $n_patterns \
            --is-function-reduce $is_function_reduce \
            --n-topk $n_topk \
            --min-acc $min_acc \
            --random-seed $random_seed \
            --n-alsround-perrewrite ${n_alsround_perrewrite} \
            --error-bound-length ${error_bound_length}"
# E-morphic
if [ ${is_baseline} -eq 2 ]; then
$PROJECT_ROOT/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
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
            $PROJECT_ROOT/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
            $common_args \
            --baseline \
            --temp-flag
        else
            $PROJECT_ROOT/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
            $common_args \
            --baseline
    fi
fi

# Ecompile
if [ ${is_baseline} -eq 0 ]; then
    $PROJECT_ROOT/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
        $common_args \
        --parallel-ann-num $parallel_ann_num \
        --ann-iterations $ann_iterations \
        --delay-weight $delay_weight
fi
abc -c "read_eqn ${work_dir}/ori.eqn; strash; ps;"
abc -c "read_eqn ${work_dir}/best.eqn; strash; ps; ${POST_OPT} strash; ps; write_eqn ${work_dir}/best.eqn;"

# ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis_${LIB_VERSION}/synthesis_results.csv"
# print_synthesis_report "${target_dir}" "${target_eqn}" "${mode}" "${ALL_RESULTS_CSV}"
# ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis_${LIB_VERSION}_dc_ultra/synthesis_results.csv"
# print_synthesis_report "${target_dir}" "${target_eqn}" "${mode}" "${ALL_RESULTS_CSV}"

run_post_optimization_and_eval_with_abc \
    "${work_dir}" \
    "${LIB_FILE}" \
    "$PROJECT_ROOT/script/from_sog/dc_resyn_iccad.tcl" \
    "dc_data1" \
    "best.eqn"

abc -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; \
        topo; stime; ps; \
        st; write_eqn ${work_dir}/best4cec.eqn;"

abc -c "read_eqn ${work_dir}/ori.eqn; miter ${work_dir}/best4cec.eqn; &get; &cec -m"

abc -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; \
        topo; stime -p;" > ${work_dir}/stime.log

yosys -p "read_verilog ${work_dir}/best.v; rename -top merged_netlist; write_verilog -noattr -noexpr -nohex -nodec ${work_dir}/best_rename.v; " > /dev/null 

echo "${work_dir}/stime.log"

# ==================== 最大汉明距离 / 最大误差距离 搜索与误差仿真 ====================
run_hd_ed_search_and_sim \
  "${work_dir}/ori.eqn" \
  "${work_dir}/best4cec.eqn" \
  "${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig" \
  "${work_dir}" \
  "${max_error_dist}" \
  100000 \
  als_min_container \
  "$CALC_ERROR_METRICS"
