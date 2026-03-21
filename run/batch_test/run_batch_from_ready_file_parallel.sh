#!/bin/bash
set -euo pipefail

READY_FILE="${1:-ready_to_run.txt}"
RUN_ONE_SCRIPT="${2:-./run_one_case.sh}"
MAX_JOBS="${3:-4}"

OUT_ROOT="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_runs"
SUMMARY_CSV="${OUT_ROOT}/batch_summary.csv"

mkdir -p "${OUT_ROOT}"

if [ ! -f "${READY_FILE}" ]; then
    echo "ERROR: ready file not found: ${READY_FILE}"
    exit 1
fi

if [ ! -x "${RUN_ONE_SCRIPT}" ]; then
    echo "ERROR: run script not executable: ${RUN_ONE_SCRIPT}"
    exit 1
fi

if ! [[ "${MAX_JOBS}" =~ ^[0-9]+$ ]] || [ "${MAX_JOBS}" -le 0 ]; then
    echo "ERROR: MAX_JOBS must be a positive integer, got: ${MAX_JOBS}"
    exit 1
fi

# 转换持续时间到秒
duration_to_sec() {
    local s="$1"
    python3 - <<PY
s = """$s""".strip()
if not s or s == "N/A":
    print("")
elif s.endswith("ns"):
    print(float(s[:-2]) / 1e9)
elif s.endswith("ms"):
    print(float(s[:-2]) / 1e3)
elif s.endswith("s"):
    print(float(s[:-1]))
else:
    try:
        print(float(s))
    except:
        print("")
PY
}

# 初始化 CSV 表头
if [ ! -f "${SUMMARY_CSV}" ]; then
    cat > "${SUMMARY_CSV}" <<EOF
target_dir,target_eqn,error_mode,max_error_dist,max_ham_dist,node_limit_ratio,test_idx,status,log_file,work_dir,real_cost_before_traditional_opt,post_syn_area,post_syn_delay_ps,post_syn_cells,post_syn_combined_qor,error_rate,mean_hd,max_hd,mean_ed,max_ed,io_init_raw,io_init_sec,cost_model_raw,cost_model_sec,rewrite_raw,rewrite_sec,serialize_raw,serialize_sec,extract_raw,extract_sec,synthesis_raw,synthesis_sec,rebuild_raw,rebuild_sec,semantic_check_raw,semantic_check_sec,total_runtime_raw,total_runtime_sec
EOF
fi

extract_metrics() {
    local log_file="$1"
    local tmpfile clean_log
    tmpfile=$(mktemp)
    clean_log=$(mktemp)

    sed -r 's/\x1B\[[0-9;]*[mK]//g' "${log_file}" > "${clean_log}"

    awk '
    BEGIN{
        flow_done=0
    }

    /✅ 迭代式重写-提取流程完成/ {
        flow_done=1
    }

    />> \[信息\] 真实成本:/ {
        line=$0
        sub(/^.*真实成本: /, "", line)
        sub(/[^0-9.\-].*$/, "", line)
        print "real_cost_before_traditional_opt=" line
    }

    /Error Rate \(ER\):/ {
        line=$0
        sub(/^.*Error Rate \(ER\):[[:space:]]*/, "", line)
        sub(/%/, "", line)
        print "error_rate=" line
    }

    /Mean Hamming Distance:/ {
        line=$0
        sub(/^.*Mean Hamming Distance:[[:space:]]*/, "", line)
        print "mean_hd=" line
    }

    /Max Hamming Distance:/ {
        line=$0
        sub(/^.*Max Hamming Distance:[[:space:]]*/, "", line)
        print "max_hd=" line
    }

    /Mean Error Distance:/ {
        line=$0
        sub(/^.*Mean Error Distance:[[:space:]]*/, "", line)
        print "mean_ed=" line
    }

    /Max Error Distance:/ {
        line=$0
        sub(/^.*Max Error Distance:[[:space:]]*/, "", line)
        print "max_ed=" line
    }

    /IO & 初始化/ {
        line=$0
        sub(/^.*IO & 初始化[[:space:]]*\|[[:space:]]*/, "", line)
        print "io_init_raw=" line
    }

    /成本模型 \(Cost Model\)/ {
        line=$0
        sub(/^.*成本模型 \(Cost Model\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "cost_model_raw=" line
    }

    /逻辑重写 \(Rewrite\)/ {
        line=$0
        sub(/^.*逻辑重写 \(Rewrite\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "rewrite_raw=" line
    }

    /序列化 \(Serialize\)/ {
        line=$0
        sub(/^.*序列化 \(Serialize\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "serialize_raw=" line
    }

    /提取求解 \(Extract\)/ {
        line=$0
        sub(/^.*提取求解 \(Extract\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "extract_raw=" line
    }

    /综合 \(Synthesis\)/ {
        line=$0
        sub(/^.*综合 \(Synthesis\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "synthesis_raw=" line
    }

    /图重建 \(Rebuild\)/ {
        line=$0
        sub(/^.*图重建 \(Rebuild\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "rebuild_raw=" line
    }

    /语义等价检查 \(Semantic Check\)/ {
        line=$0
        sub(/^.*语义等价检查 \(Semantic Check\)[[:space:]]*\|[[:space:]]*/, "", line)
        print "semantic_check_raw=" line
    }

    /总运行时间/ {
        line=$0
        sub(/^.*总运行时间[[:space:]]*\|[[:space:]]*/, "", line)
        print "total_runtime_raw=" line
    }

    /DC Timing QoR:/ {
        line=$0
        if (match(line, /WNS:[[:space:]]*[-+]?[0-9]*\.?[0-9]+/)) {
            val = substr(line, RSTART, RLENGTH)
            sub(/^WNS:[[:space:]]*/, "", val)
            print "post_syn_delay_ps=" val
        }
    }

    /DC Area QoR:/ {
        line=$0
        if (match(line, /Design Area:[[:space:]]*[-+]?[0-9]*\.?[0-9]+/)) {
            val = substr(line, RSTART, RLENGTH)
            sub(/^Design Area:[[:space:]]*/, "", val)
            print "post_syn_area=" val
        }
    }

    /DC Cell Count:/ {
        line=$0
        if (match(line, /Combinational Cell Count:[[:space:]]*[0-9]+/)) {
            val = substr(line, RSTART, RLENGTH)
            sub(/^Combinational Cell Count:[[:space:]]*/, "", val)
            print "post_syn_cells=" val
        }
    }

    /Combined QoR \(Area \* WNS\):/ {
        line=$0
        sub(/^.*Combined QoR \(Area \* WNS\):[[:space:]]*/, "", line)
        sub(/[[:space:]].*$/, "", line)
        print "post_syn_combined_qor=" line
    }
    ' "${clean_log}" > "${tmpfile}"

    source "${tmpfile}" || true
    rm -f "${tmpfile}" "${clean_log}"

    echo "${real_cost_before_traditional_opt:-},${post_syn_area:-},${post_syn_delay_ps:-},${post_syn_cells:-},${post_syn_combined_qor:-},${error_rate:-},${mean_hd:-},${max_hd:-},${mean_ed:-},${max_ed:-},${io_init_raw:-},${cost_model_raw:-},${rewrite_raw:-},${serialize_raw:-},${extract_raw:-},${synthesis_raw:-},${rebuild_raw:-},${semantic_check_raw:-},${total_runtime_raw:-}"
}

append_csv_line() {
    local line="$1"
    (
        flock -x 200
        echo "${line}" >> "${SUMMARY_CSV}"
    ) 200>"${SUMMARY_CSV}.lock"
}

run_one_job() {
    local target_dir="$1"
    local target_eqn="$2"
    local error_mode="$3"
    local max_error_dist="$4"
    local max_ham_dist="$5"
    local node_limit_ratio="$6"
    local t="$7"

    local tag log_file status parsed
    local real_cost post_syn_area post_syn_delay_ps post_syn_cells post_syn_combined_qor
    local error_rate mean_hd max_hd mean_ed max_ed
    local io_init_raw cost_model_raw rewrite_raw serialize_raw extract_raw synthesis_raw rebuild_raw semantic_check_raw total_runtime_raw
    local io_init_sec cost_model_sec rewrite_sec serialize_sec extract_sec synthesis_sec rebuild_sec semantic_check_sec total_runtime_sec
    local work_dir csv_line

    tag="${target_dir}_${target_eqn%.eqn}_${error_mode}_ed${max_error_dist}_hd${max_ham_dist}_nlr${node_limit_ratio}_run${t}"
    log_file="${OUT_ROOT}/${tag}.log"

    {
        echo "============================================================"
        echo "[RUN] ${tag}"
        echo "============================================================"
    } >&2

    status="success"

    if ! "${RUN_ONE_SCRIPT}" \
        "${target_dir}" \
        "${target_eqn}" \
        "${error_mode}" \
        "${max_error_dist}" \
        "${max_ham_dist}" \
        "${node_limit_ratio}" \
        "${t}" \
        > "${log_file}" 2>&1; then
        status="failed"
        echo "[WARN] run failed: ${tag}" >&2
    fi

    parsed="$(extract_metrics "${log_file}")"

    IFS=',' read -r real_cost post_syn_area post_syn_delay_ps post_syn_cells post_syn_combined_qor \
        error_rate mean_hd max_hd mean_ed max_ed \
        io_init_raw cost_model_raw rewrite_raw serialize_raw extract_raw synthesis_raw rebuild_raw semantic_check_raw total_runtime_raw \
        <<< "${parsed}"

    io_init_sec="$(duration_to_sec "${io_init_raw:-}")"
    cost_model_sec="$(duration_to_sec "${cost_model_raw:-}")"
    rewrite_sec="$(duration_to_sec "${rewrite_raw:-}")"
    serialize_sec="$(duration_to_sec "${serialize_raw:-}")"
    extract_sec="$(duration_to_sec "${extract_raw:-}")"
    synthesis_sec="$(duration_to_sec "${synthesis_raw:-}")"
    rebuild_sec="$(duration_to_sec "${rebuild_raw:-}")"
    semantic_check_sec="$(duration_to_sec "${semantic_check_raw:-}")"
    total_runtime_sec="$(duration_to_sec "${total_runtime_raw:-}")"

    work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/${target_dir}/${target_eqn%.eqn}/0/run_${t}"

    csv_line="${target_dir},${target_eqn},${error_mode},${max_error_dist},${max_ham_dist},${node_limit_ratio},${t},${status},${log_file},${work_dir},${real_cost:-},${post_syn_area:-},${post_syn_delay_ps:-},${post_syn_cells:-},${post_syn_combined_qor:-},${error_rate:-},${mean_hd:-},${max_hd:-},${mean_ed:-},${max_ed:-},${io_init_raw:-},${io_init_sec:-},${cost_model_raw:-},${cost_model_sec:-},${rewrite_raw:-},${rewrite_sec:-},${serialize_raw:-},${serialize_sec:-},${extract_raw:-},${extract_sec:-},${synthesis_raw:-},${synthesis_sec:-},${rebuild_raw:-},${rebuild_sec:-},${semantic_check_raw:-},${semantic_check_sec:-},${total_runtime_raw:-},${total_runtime_sec:-}"

    append_csv_line "${csv_line}"

    {
        echo "[DONE] ${tag}"
        echo "       log : ${log_file}"
        echo "       csv : ${SUMMARY_CSV}"
    } >&2
}

wait_for_slot() {
    while true; do
        local running
        running="$(jobs -pr | wc -l | tr -d ' ')"
        if [ "${running}" -lt "${MAX_JOBS}" ]; then
            break
        fi
        sleep 1
    done
}

line_no=0
while IFS= read -r line || [ -n "$line" ]; do
    line_no=$((line_no + 1))

    line="$(echo "$line" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')"

    [ -z "$line" ] && continue
    [[ "$line" =~ ^# ]] && continue

    read -r target_dir target_eqn error_mode max_error_dist max_ham_dist node_limit_ratio test_times <<< "$line"

    if [ -z "${target_dir:-}" ] || [ -z "${target_eqn:-}" ] || [ -z "${error_mode:-}" ] || \
       [ -z "${max_error_dist:-}" ] || [ -z "${max_ham_dist:-}" ] || \
       [ -z "${node_limit_ratio:-}" ] || [ -z "${test_times:-}" ]; then
        echo "WARN: line ${line_no} format invalid, skipped: ${line}" >&2
        continue
    fi

    for ((t=1; t<=test_times; t++)); do
        wait_for_slot
        run_one_job \
            "${target_dir}" \
            "${target_eqn}" \
            "${error_mode}" \
            "${max_error_dist}" \
            "${max_ham_dist}" \
            "${node_limit_ratio}" \
            "${t}" &
    done

done < "${READY_FILE}"

wait

echo
echo "All batch runs completed."
echo "Summary CSV: ${SUMMARY_CSV}"