#!/bin/bash
# -------------------------------------- Project Root Directory Settings ----------------------------------------
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/" && pwd)"

# -------------------------------------- External Tool Path Settings ----------------------------------------
export PROJECT_ROOT
export ALS_ROOT="${ALS_ROOT:-${PROJECT_ROOT}/baseline}"
CALC_ERROR_METRICS="${ALS_ROOT}/VECBEE/SASIMI-VECBEE/calc_error_metrics"
export ABC_PATH="${PROJECT_ROOT}/abc/abc"
# -------------------------------------- Library Settings ----------------------------------------
source "$PROJECT_ROOT/run/utils/utils.sh"
export ABC_SCL_PATH="${PROJECT_ROOT}/abc/asap7_clean.scl"
readonly LIB_FILE="$ABC_SCL_PATH"
readonly POCONFIG_DIR="$PROJECT_ROOT/poconfig/"
cp "$PROJECT_ROOT/pdk/asap7sc7p5t_RVT_TT_nldm.scl" ${ABC_SCL_PATH}

# -------------------------------------- 1. Workspace and Benchmark Settings ----------------------------------------
POST_OPT="compress2rs; compress2rs;"
DATAFOLD="test_benchmark"
target_dir="ISCAS85" # Benchmark selection
target_eqn="c5315.eqn"
target="${target_dir}/${target_eqn}"
work_dir="$PROJECT_ROOT/tmp/iterative_rewrite/works_temp/${target_dir}/${target_eqn%.eqn}/0"
mkdir -p ${work_dir}
rm -rf ${work_dir}/*

# -------------------------------------- 2. Core Algorithmic Parameters ----------------------------------------
# --- 2.1 E-Graph Parameters ---
# Saturation
saturate_times=120
node_limit_ratio=10
is_semantic_eq_check="true"
# Extraction
parallel_ann_num=8
ann_iterations=6

# --- 2.2 Approximate Logic Synthesis (ALS) Parameters ---
random_seed=1413144141
error_bound_length=1
n_topk=100
min_acc=0
max_ham_dist=12
max_error_dist="7600"
error_mode="ham" # "ham" or "error"
lac_mode=1 # 0: const-lac; 1: sasimi-lac; 2: const-lac first then sasimi-lac
n_works=2
n_patterns=1024
n_satsolver_works=1
n_alsround_perrewrite=5

# -------------------------------------- 3. Secondary/Deprecated Parameters ----------------------------------------
EXTRACTIONS=("fastest-greedy-delay" "fastest-greedy-slewdelay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
extraction_mode=${EXTRACTIONS[0]}
${ABC_PATH} -c "read_scl ${LIB_FILE}; \
        read_eqn $PROJECT_ROOT/${DATAFOLD}/${target}; \
        cleanup -v; \
        short_names -p ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig -o ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig; \
        write_eqn ${work_dir}/ori.eqn; write_eqn ${work_dir}/best.eqn; print_stats; map -a; write ${work_dir}/best.v;"


common_args="--input ${work_dir}/ori.eqn  \
            --work-dir ${work_dir} \
            --ref-eqn ${work_dir}/ref.eqn \
            --rewrite-mode aigADP \
            --extract-mode $extraction_mode \
            --saturate-times $saturate_times \
            --outer-iterations 100 \
            --node-limit-ratio $node_limit_ratio \
            --use-subgraph false \
            --subgraph-is-use-departure false \
            --last-global-opt false \
            --merge-opt-efforts 2 \
            --subgraph-mode-shift-ratio 0.0 \
            --mode-str 100f \
            --is-semantic-eq-check $is_semantic_eq_check \
            --poconfig ${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig \
            --error-mode $error_mode \
            --max-ham-dist $max_ham_dist \
            --max-error-dist $max_error_dist \
            --lac-mode $lac_mode \
            --n-works $n_works \
            --n-satsolver-works $n_satsolver_works \
            --n-patterns $n_patterns \
            --is-function-reduce false \
            --n-topk $n_topk \
            --min-acc $min_acc \
            --random-seed $random_seed \
            --n-alsround-perrewrite ${n_alsround_perrewrite} \
            --error-bound-length ${error_bound_length}"

$PROJECT_ROOT/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
    $common_args \
    --parallel-ann-num $parallel_ann_num \
    --ann-iterations $ann_iterations

${ABC_PATH} -c "read_eqn ${work_dir}/ori.eqn; strash; ps;"
${ABC_PATH} -c "read_eqn ${work_dir}/best.eqn; strash; ps; ${POST_OPT} strash; ps; write_eqn ${work_dir}/best.eqn;"

run_post_optimization_and_eval_with_abc \
    "${work_dir}" \
    "${LIB_FILE}" \
    "" \
    "" \
    "best.eqn"

${ABC_PATH} -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; \
        topo; stime; ps; \
        st; write_eqn ${work_dir}/best4cec.eqn;"

${ABC_PATH} -c "read_eqn ${work_dir}/ori.eqn; miter ${work_dir}/best4cec.eqn; &get; &cec -m"

${ABC_PATH} -c "read_scl ${LIB_FILE}; read -m ${work_dir}/best.v; \
        topo; stime -p;" > ${work_dir}/stime.log

yosys -p "read_verilog ${work_dir}/best.v; rename -top merged_netlist; write_verilog -noattr -noexpr -nohex -nodec ${work_dir}/best_rename.v; " > /dev/null 

run_hd_ed_search_and_sim \
  "${work_dir}/ori.eqn" \
  "${work_dir}/best4cec.eqn" \
  "${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.after_shortnames.poconfig" \
  "${work_dir}" \
  "${max_error_dist}" \
  100000 \
  als_min_container \
  "$CALC_ERROR_METRICS"
