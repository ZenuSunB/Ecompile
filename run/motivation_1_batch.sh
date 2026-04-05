#!/bin/bash

# -------------------------------------- 库设置 ----------------------------------------
source /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/utils/utils.sh
readonly LIB_VERSION="rvt"   # "rvt" or "fvt"
readonly TARGET_LIB="asap7_${LIB_VERSION}"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly ABC_RS_BIN="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc.rc"   # 启用 resyn2rs / compress2rs
readonly POCONFIG_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/poconfig/"
POST_OPT="compress2rs; compress2rs;"

if [ "${LIB_VERSION}" == "rvt" ]; then
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_RVT_TT_nldm.scl "${LIB_FILE}"
else
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_ALL_TT_nldm.scl "${LIB_FILE}"
fi

# -------------------------------------- 工作区及输入路径设置 ----------------------------------------
CONFIG_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/batch_test/TEMP2.txt"
DUMP_BASE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/E-Syn-2/dump"
COST_TYPE="node_sum_cost"

BASE_WORK_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp_batch"
LAC_SUMMARY_DIR="${BASE_WORK_DIR}/all_lac_info_summary"

random_seed="3407"
ALPHA=${ALPHA:-0.8}
BETA=$(awk -v a="$ALPHA" 'BEGIN{printf "%.6f", 1.0-a}')
ABC_BIN="abc"
MAX_CORES=40

# -------------------------------------- 7 种额外结构扰动 ----------------------------------------
# 格式: "tag|abc_cmd"
# 注意：这里是 7 个额外版本，对应“30 + 7”
PERTURB_SPECS=(
  "pert_resyn2rs|strash; resyn2rs; strash;"
  "pert_compress2rs|strash; compress2rs; strash; "
  "pert_ifK6gC8|strash; if -K 6 -g -C 8; strash;"
  "pert_dc2|strash; dc2; strash;"
  "pert_resyn2|strash;b; rw; rf; b; rw; rwz; b; rfz; rwz; b; strash;"
  "pert_b-rw_l-rf_l-b|strash;b -l; rw -l; rf -l; b -l; strash;"
  "pert_fast|strash; b -l; strash"
)

# 若你后面想把这个也并进来，取消注释即可（那就会变成 30 + 8）
# PERTURB_SPECS+=("pert_b_rw_strash|b; rw; strash")

# -------------------------------------- 准备全局输出 CSV ----------------------------------------
REPORT_CSV="${BASE_WORK_DIR}/structural_bias_motivation_stats.csv"
mkdir -p "${BASE_WORK_DIR}"
mkdir -p "${LAC_SUMMARY_DIR}"

echo "filename,org_before_and,org_before_lev,org_after_and,org_after_lev,als_before_and_mean,als_before_and_std,als_before_lev_mean,als_before_lev_std,als_after_and_mean,als_after_and_std,als_after_lev_mean,als_after_lev_std,score_area_mean(%),score_area_std(%),score_lev_mean(%),score_lev_std(%),score_mix_mean(%),score_mix_std(%)" > "${REPORT_CSV}"

echo "======================================================================"
echo "Starting PARALLEL Motivation Experiment for ALL Configs & Variants"
echo "Base samples: all original topology variants"
echo "Extra samples: first topology + 7 stronger perturbations"
echo "LAC Info will be aggregated in: ${LAC_SUMMARY_DIR}"
echo "Results will be saved to: ${REPORT_CSV}"
echo "======================================================================"

# -------------------------------------- 工具函数 ----------------------------------------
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

wait_for_slot() {
    while (( $(jobs -pr | wc -l) >= MAX_CORES )); do
        sleep 1
    done
}

collect_lac_artifacts() {
    local run_dir="$1"
    local job_name="$2"
    local run_idx="$3"
    local csv_file base_name round_num new_name

    # 兼容旧版 motivation_round_*.csv 和新版 motivation_summary.csv
    while IFS= read -r csv_file; do
        [ -f "${csv_file}" ] || continue
        base_name=$(basename "${csv_file}")

        if [[ "${base_name}" == "motivation_summary.csv" ]]; then
            new_name="${job_name}_run${run_idx}_motivation_summary.csv"
            cp "${csv_file}" "${LAC_SUMMARY_DIR}/${new_name}"
        elif [[ "${base_name}" =~ ^motivation_round_[0-9]+\.csv$ ]]; then
            round_num=$(echo "${base_name}" | grep -oP '[0-9]+')
            new_name="${job_name}_run${run_idx}_round_${round_num}.csv"
            cp "${csv_file}" "${LAC_SUMMARY_DIR}/${new_name}"
        fi
    done < <(find "${run_dir}" -maxdepth 3 -type f \( -name "motivation_summary.csv" -o -name "motivation_round_*.csv" \))
}

prepare_job_inputs() {
    local ori_eqn="$1"
    local work_dir="$2"
    local target_dir="$3"
    local target_eqn="$4"
    local perturb_cmd="$5"
    local po_cfg="${POCONFIG_DIR}/${target_dir}/${target_eqn%.eqn}.poconfig"
    local prep_cmd

    mkdir -p "${work_dir}"
    rm -rf "${work_dir:?}"/*
    cp "${ABC_RS_BIN}" "${work_dir}/abc.rc"

    prep_cmd="read_scl ${LIB_FILE}; \
read_eqn ${ori_eqn}; \
cleanup -v; \
short_names -p ${po_cfg} -o ${work_dir}/after_shortnames.poconfig; \
write_eqn ${work_dir}/ori.eqn;"

    if [[ -n "${perturb_cmd}" ]]; then
        prep_cmd="${prep_cmd} ${perturb_cmd};"
    fi

    prep_cmd="${prep_cmd} write_eqn ${work_dir}/als_init.eqn;"

    (
        cd "${work_dir}" || exit 1
        "${ABC_BIN}" -c "${prep_cmd}"
    ) > "${work_dir}/prep.log" 2>&1
}

run_one_job() {
    local ori_eqn="$1"
    local target_dir="$2"
    local target_eqn="$3"
    local error_mode="$4"
    local max_error_dist="$5"
    local max_ham_dist="$6"
    local test_times="$7"
    local variant_tag="$8"
    local perturb_cmd="$9"

    local filename base_name constraint_str job_name work_dir local_results
    local current_seed run_dir local_last_update local_best_area
    local run_idx iter log_file and_count lev_count adp
    local org_before_and org_before_lev org_after_and org_after_lev
    local als_before_and als_before_lev als_after_and als_after_lev
    local csv_line

    filename=$(basename -- "${ori_eqn}")
    base_name="${filename%.eqn}"
    constraint_str="${error_mode}_E${max_error_dist}_H${max_ham_dist}"

    if [[ "${variant_tag}" == "base" ]]; then
        job_name="${target_eqn%.eqn}_${constraint_str}_${base_name}"
    else
        job_name="${target_eqn%.eqn}_${constraint_str}_${base_name}__${variant_tag}"
    fi

    work_dir="${BASE_WORK_DIR}/${job_name}"

    echo "   -> [Start Job] ${job_name}"

    prepare_job_inputs "${ori_eqn}" "${work_dir}" "${target_dir}" "${target_eqn}" "${perturb_cmd}"

    if [[ ! -f "${work_dir}/als_init.eqn" || ! -f "${work_dir}/ori.eqn" ]]; then
        echo "   -> [WARNING] Prep failed for ${job_name}, skip."
        return
    fi

    local_results="${work_dir}/all_runs.csv"
    > "${local_results}"

    for run_idx in $(seq 1 "${test_times}"); do
        current_seed=$(( random_seed + run_idx - 1 ))
        run_dir="${work_dir}/run_${run_idx}"
        mkdir -p "${run_dir}"

        cp "${work_dir}/als_init.eqn" "${run_dir}/als.eqn"
        cp "${work_dir}/ori.eqn" "${run_dir}/ori.eqn"
        cp "${work_dir}/after_shortnames.poconfig" "${run_dir}/after_shortnames.poconfig"
        cp "${ABC_RS_BIN}" "${run_dir}/abc.rc"

        (
            cd "${run_dir}" || exit 1

            local_last_update=0
            local_best_area=""
            echo "ALS Opt Trace:" >> "${work_dir}/run${run_idx}_trace.log"

            for iter in {1..500}; do
                log_file="${run_dir}/iter_${iter}.log"

                if [ "${error_mode}" == "error" ]; then
                    "${ABC_BIN}" -c "sasimi_baseline_sat -r ${iter} -s ${current_seed} -E -M ${max_error_dist} -t 0 -W 1 -T 1 -v -R 1024 -k 100 -A 0 -p ${run_dir}/counterexamples.pat -B ${run_dir}/blacklist.txt -g ${run_dir}/ori.eqn -o ${run_dir}/als.eqn -P ${run_dir}/after_shortnames.poconfig ${run_dir}/als.eqn ${run_dir}/saturated.txt;" > "${log_file}" 2>&1
                else
                    "${ABC_BIN}" -c "sasimi_baseline_sat -r ${iter} -s ${current_seed} -m ${max_ham_dist} -t 0 -W 1 -T 1 -v -R 1024 -k 100 -A 0 -p ${run_dir}/counterexamples.pat -B ${run_dir}/blacklist.txt -g ${run_dir}/ori.eqn -o ${run_dir}/als.eqn ${run_dir}/als.eqn ${run_dir}/saturated.txt;" > "${log_file}" 2>&1
                fi

                "${ABC_BIN}" -c "read_eqn ${run_dir}/als.eqn; strash; print_stats;" >> "${log_file}" 2>&1

                and_count=$(grep -oP "and =\s*\K\d+" "${log_file}" | tail -n 1)
                lev_count=$(grep -oP "lev =\s*\K\d+" "${log_file}" | tail -n 1)

                if [ -n "${and_count}" ] && [ -n "${lev_count}" ]; then
                    adp=$(echo "${and_count} * ${lev_count}" | bc)
                    echo "iter ${iter} : ${adp}, and=${and_count}, lev=${lev_count}, last_update=${local_last_update}" >> "${work_dir}/run${run_idx}_trace.log"

                    if [ -z "${local_best_area}" ] || [ "${and_count}" -lt "${local_best_area}" ]; then
                        local_best_area="${and_count}"
                        local_last_update=0
                    else
                        local_last_update=$((local_last_update + 1))
                    fi
                else
                    local_last_update=$((local_last_update + 1))
                fi

                if [ ${local_last_update} -ge 3 ]; then
                    echo "Early stopping triggered at iter ${iter}" >> "${work_dir}/run${run_idx}_trace.log"
                    break
                fi
            done
        )

        collect_lac_artifacts "${run_dir}" "${job_name}" "${run_idx}"

        read -r org_before_and org_before_lev < <(run_abc_and_parse_last_stats "${run_dir}/ori.eqn" "strash; print_stats")
        read -r org_after_and org_after_lev   < <(run_abc_and_parse_last_stats "${run_dir}/ori.eqn" "strash; ${POST_OPT}; strash; print_stats")
        read -r als_before_and als_before_lev < <(run_abc_and_parse_last_stats "${run_dir}/als.eqn" "strash; print_stats")
        read -r als_after_and als_after_lev   < <(run_abc_and_parse_last_stats "${run_dir}/als.eqn" "strash; ${POST_OPT}; strash; print_stats")

        echo "Final ALS Before Post-Opt Stats: and=${als_before_and}, lev=${als_before_lev}" >> "${work_dir}/run${run_idx}_trace.log"
        echo "Final ALS After  Post-Opt Stats: and=${als_after_and}, lev=${als_after_lev}"   >> "${work_dir}/run${run_idx}_trace.log"

        if [[ "${org_before_and}" == "PARSE_ERROR" || "${als_after_and}" == "PARSE_ERROR" ]]; then
            echo "    -> [WARNING] Parsing failed for Run ${run_idx} of ${job_name}. Skipping."
            continue
        fi

        csv_line=$(awk \
            -v oba="${org_before_and}"  -v obl="${org_before_lev}" \
            -v ooa="${org_after_and}"   -v ool="${org_after_lev}" \
            -v aba="${als_before_and}"  -v abl="${als_before_lev}" \
            -v aaa="${als_after_and}"   -v aal="${als_after_lev}" \
            -v alpha="${ALPHA}"         -v beta="${BETA}" '
        BEGIN {
            eps = 1e-12;
            score_area = ((ooa - aaa) / (ooa + eps)) * 100;
            score_lev  = ((ool - aal) / (ool + eps)) * 100;
            score_mix  = alpha * score_area + beta * score_lev;
            printf("%d,%d,%d,%d,%d,%d,%d,%d,%.6f,%.6f,%.6f\n",
                   oba, obl, ooa, ool, aba, abl, aaa, aal, score_area, score_lev, score_mix);
        }')

        echo "${csv_line}" >> "${local_results}"
    done

    awk -v fname="${job_name}" -F',' '
    {
        for (i = 1; i <= NF; i++) {
            sum[i] += $i
            sum_sq[i] += ($i * $i)
        }
    }
    END {
        n = NR
        if (n == 0) {
            print fname",ERROR"
            exit 1
        }
        for (i = 1; i <= NF; i++) {
            mean[i] = sum[i] / n
            if (n > 1) {
                var_val = (sum_sq[i] - (sum[i] * sum[i] / n)) / (n - 1)
                std[i] = sqrt(var_val)
            } else {
                std[i] = 0
            }
        }

        printf "%s", fname
        for (i = 1; i <= 4; i++) printf ",%d", mean[i]
        for (i = 5; i <= 8; i++) printf ",%.2f,%.2f", mean[i], std[i]
        for (i = 9; i <= 11; i++) printf ",%.4f,%.4f", mean[i], std[i]
        printf "\n"
    }' "${local_results}" > "${work_dir}/result_row.csv"

    echo "   -> [Done Job] ${job_name} (Stats & LAC Saved)."
}

launch_job() {
    run_one_job "$@" &
    wait_for_slot
}

# -------------------------------------- 主循环 ----------------------------------------
while read -r target_dir target_eqn error_mode max_error_dist max_ham_dist node_limit_ratio test_times; do
    [[ "${target_dir}" =~ ^#.*$ ]] && continue
    [[ -z "${target_dir}" ]] && continue

    echo ">>> Scanning Configurations for: ${target_dir} / ${target_eqn} (Mode: ${error_mode}, ED: ${max_error_dist}, HD: ${max_ham_dist})"

    INPUT_DIR="${DUMP_BASE_DIR}/${target_dir}/${target_eqn}/${COST_TYPE}/optgraph2eqn"
    if [ ! -d "${INPUT_DIR}" ]; then
        echo "   [WARNING] Directory not found: ${INPUT_DIR}. Skipping..."
        continue
    fi

    mapfile -t EQN_LIST < <(find "${INPUT_DIR}" -maxdepth 1 -type f -name "*.eqn" | sort)
    if (( ${#EQN_LIST[@]} == 0 )); then
        echo "   [WARNING] No .eqn found in ${INPUT_DIR}. Skipping..."
        continue
    fi


    # 1) 取本批第一个结构，额外生成 7 个更强扰动版本
    seed_eqn="${EQN_LIST[0]}"
    echo "   -> Adding 7 perturbations from seed topology: $(basename "${seed_eqn}")"

    for spec in "${PERTURB_SPECS[@]}"; do
        IFS='|' read -r variant_tag perturb_cmd <<< "${spec}"
        launch_job \
            "${seed_eqn}" \
            "${target_dir}" \
            "${target_eqn}" \
            "${error_mode}" \
            "${max_error_dist}" \
            "${max_ham_dist}" \
            "${test_times}" \
            "${variant_tag}" \
            "${perturb_cmd}"
    done


    # 2) 原来的全部结构样本照常跑
    for ori_eqn in "${EQN_LIST[@]}"; do
        launch_job \
            "${ori_eqn}" \
            "${target_dir}" \
            "${target_eqn}" \
            "${error_mode}" \
            "${max_error_dist}" \
            "${max_ham_dist}" \
            "${test_times}" \
            "base" \
            ""
    done

done < "${CONFIG_FILE}"

# -------------------------------------- 汇总 ----------------------------------------
echo "Waiting for all background jobs to finish..."
wait

echo "All jobs finished! Merging data..."

find "${BASE_WORK_DIR}" -mindepth 2 -maxdepth 2 -type f -name "result_row.csv" | sort | while read -r f; do
    cat "${f}" >> "${REPORT_CSV}"
done

echo "======================================================================"
echo "Parallel execution complete!"
echo "Final Structural Metrics CSV saved at: ${REPORT_CSV}"
echo "LAC info files aggregated in: ${LAC_SUMMARY_DIR}"