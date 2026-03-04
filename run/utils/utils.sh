
print_synthesis_report() {
    # 1. 接收参数
    local target_dir="$1"
    local target_eqn="$2"
    local mode="$3"
    local csv_file="${4}"
    # 2. 检查 CSV 文件是否存在
    if [ ! -f "$csv_file" ]; then
        echo "Error: CSV file not found: $csv_file" >&2
        return 1
    fi

    # 3. 定义颜色变量
    local COLOR_AREA="\033[36m"   # Cyan
    local COLOR_DELAY="\033[35m"  # Purple
    local COLOR_RESET="\033[0m"
    # 4. 执行逻辑
    (echo "circuit,tool,mode,area,delay,depth,gates,status,runtime_sec,timestamp"; \
     grep "${target_dir}_${target_eqn%.eqn},.*,${mode}," "${csv_file}") | \
    awk -F, -v ca="${COLOR_AREA}" -v cd="${COLOR_DELAY}" -v cr="${COLOR_RESET}" '
    {
        if (NR == 1) {
            print ""
            print "----------------------------------------------------------------------------------------------------------------------------------"
            printf "%-25s %-20s %-8s %-12s %-12s %-6s %-8s %-10s %-10s %s\n", \
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10
            print "----------------------------------------------------------------------------------------------------------------------------------"
        } 
        else {
            printf "%-25s %-20s %-8s ", $1, $2, $3
            printf "%s%-12s%s ", ca, $4, cr
            printf "%s%-12s%s ", cd, $5, cr
            printf "%-6s %-8s %-10s %-10s %s\n", $6, $7, $8, $9, $10
        }
    }'
}

# -------------------------------------- Binary Search: Max Hamming Distance ----------------------------------------
# 输出：stdout 打印最大 HD（整数）
# 副作用：保存导致当前最大 HD 的反例到 final_pat（SAT 时覆盖）
find_max_hd() {
    local ori="$1"        # 原电路 EQN
    local approx="$2"     # 近似电路 EQN
    local miter="$3"      # Miter BLIF 输出路径
    local final_pat="$4"  # 最终保留的 Pattern 路径
    local max_limit="$5"  # 搜索上限（通常 PO 数）

    local low=0
    local high="$max_limit"
    local max_hd=0
    local temp_pat="${final_pat}.tmp"
    local temp_log="${final_pat}.log"

    echo ">> Starting Binary Search for Max HD (Range: 0 - ${high})..." >&2

    rm -f "$temp_pat" "$temp_log"

    while (( low <= high )); do
        local mid=$(( (low + high) / 2 ))

        # 检查是否存在 HD > mid
        abc -c "hamming_distance_check -e ${mid} -o ${temp_pat} -d ${miter} ${ori} ${approx}" > "$temp_log" 2>&1

        if grep -q "Result: SAT!" "$temp_log"; then
            # 发现 HD > mid => MaxHD >= mid+1
            low=$(( mid + 1 ))
            max_hd=$(( mid + 1 ))

            # 保存这个反例
            if [[ -f "$temp_pat" ]]; then
                mv "$temp_pat" "$final_pat"
            fi
            echo -e "   [SAT]   check > $mid passed. Current MaxHD >= $max_hd" >&2
        else
            # 未发现 HD > mid => MaxHD <= mid
            high=$(( mid - 1 ))
            echo -e "   [UNSAT] check > $mid failed." >&2
        fi
    done
    # test
    rm -f "$temp_log" "$temp_pat"

    # ✅ stdout 只输出结果，方便捕获
    echo "$max_hd"
}

# -------------------------------------- Binary Search: Max Error Distance ----------------------------------------
# 输出：stdout 打印最大 ED（整数）
# 参数：
#   config 可选：为空或文件不存在 => 不带 -p 调用 error_distance_check
find_max_ed() {
    local ori="$1"        # 原电路 EQN
    local approx="$2"     # 近似电路 EQN
    local miter="$3"      # Miter BLIF 输出路径
    local final_pat="$4"  # 最终保留的 Pattern 路径
    local config="${5:-}" # PO Config（可选）
    local high="$6"       # 搜索上限（十进制整数）

    local low=0
    local max_ed=0

    local temp_pat="${final_pat}.tmp"
    local temp_log="${final_pat}.log"

    # config 是否可用
    local use_config=0
    if [[ -n "$config" && -f "$config" ]]; then
        use_config=1
    else
        use_config=0
        config=""
    fi

    echo ">> Starting Binary Search for Max ED ..." >&2
    echo ">> Range: 0 to ${high}  (config: ${config:-"(none, fallback weights)"})" >&2

    rm -f "$temp_pat" "$temp_log"

    while (( low <= high )); do
        local mid=$(( (low + high) / 2 ))

        local cmd=""
        if [[ $use_config -eq 1 ]]; then
            cmd="error_distance_check -e ${mid} -o ${temp_pat} -d ${miter} -p ${config} ${ori} ${approx}"
        else
            cmd="error_distance_check -e ${mid} -o ${temp_pat} -d ${miter} ${ori} ${approx}"
        fi

        abc -c "$cmd" > "$temp_log" 2>&1

        if grep -q "Result: SAT!" "$temp_log"; then
            low=$(( mid + 1 ))
            max_ed=$(( mid + 1 ))
            if [[ -f "$temp_pat" ]]; then
                mv "$temp_pat" "$final_pat"
            fi
            echo -e "   [SAT]   check > $mid passed. Current MaxED >= $max_ed" >&2
        else
            high=$(( mid - 1 ))
            echo -e "   [UNSAT] check > $mid failed." >&2
        fi
    done

    rm -f "$temp_log" "$temp_pat"

    # ✅ stdout 输出结果
    echo "$max_ed"
}

# ==================== Max HD/ED search + merged-pattern simulation ====================
# Usage:
#   run_hd_ed_search_and_sim <ori.(eqn|blif)> <als.(eqn|blif)> [po_config] <outdir> <max_error_dist> [vecbee_samples] [docker_container] [calc_bin]
#
# Notes:
#   - po_config 可选：不存在则 ED 使用 ABC fallback（valid PO 字典序权重），calc_error_metrics 也不传 config。
#   - max_error_dist 支持 "0xFFFF" 或 "65535"
run_hd_ed_search_and_sim() {
  local ori_in="$1"
  local als_in="$2"
  local po_config="$3"           # 可选：可传空串
  local outdir="$4"
  local max_error_dist_str="$5"

  local vecbee_samples="${6:-100000}"
  local docker_container="${7:-als_min_container}"
  local calc_bin="${8:-/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics}"

  # ✅ po_config 不再强制要求非空
  if [[ -z "$ori_in" || -z "$als_in" || -z "$outdir" || -z "$max_error_dist_str" ]]; then
    echo "[run_hd_ed_search_and_sim] Error: missing required args." >&2
    echo "Usage: run_hd_ed_search_and_sim <ori.(eqn|blif)> <als.(eqn|blif)> [po_config] <outdir> <max_error_dist>" >&2
    return 2
  fi

  mkdir -p "$outdir" || return 2

  # config 是否存在
  local use_config=0
  if [[ -n "${po_config:-}" && -f "$po_config" ]]; then
    use_config=1
  else
    use_config=0
    po_config=""
  fi

  local ori_ext="${ori_in##*.}"
  local als_ext="${als_in##*.}"

  local ori_eqn="" als_eqn=""
  local ori_blif="" als_blif=""

  # ---- ensure EQN for search ----
  if [[ "$ori_ext" == "eqn" ]]; then
    ori_eqn="$ori_in"
  elif [[ "$ori_ext" == "blif" ]]; then
    ori_blif="$ori_in"
    ori_eqn="${outdir}/ori_for_search.eqn"
    abc -c "read_blif ${ori_blif}; write_eqn ${ori_eqn}" > /dev/null || return 3
  else
    echo "[run_hd_ed_search_and_sim] Error: ori must be .eqn or .blif: $ori_in" >&2
    return 2
  fi

  if [[ "$als_ext" == "eqn" ]]; then
    als_eqn="$als_in"
  elif [[ "$als_ext" == "blif" ]]; then
    als_blif="$als_in"
    als_eqn="${outdir}/als_for_search.eqn"
    abc -c "read_blif ${als_blif}; write_eqn ${als_eqn}" > /dev/null || return 3
  else
    echo "[run_hd_ed_search_and_sim] Error: als must be .eqn or .blif: $als_in" >&2
    return 2
  fi

  # ---- ensure BLIF for simulation ----
  if [[ -z "$ori_blif" ]]; then
    ori_blif="${outdir}/ori.blif"
    abc -c "read_eqn ${ori_eqn}; write_blif ${ori_blif}" > /dev/null || return 3
  fi
  if [[ -z "$als_blif" ]]; then
    als_blif="${outdir}/als.blif"
    abc -c "read_eqn ${als_eqn}; write_blif ${als_blif}" > /dev/null || return 3
  fi

  # ---- outputs ----
  local miter_hd_blif="${outdir}/miter_hd.blif"
  local miter_ed_blif="${outdir}/miter_ed.blif"
  local test_pat_hd="${outdir}/max_hd_counterexample.pat"
  local test_pat_ed="${outdir}/max_ed_counterexample.pat"
  local merged_pat="${outdir}/max_hd_ed_merged.pat"

  rm -f "$test_pat_hd" "$test_pat_ed" "$merged_pat"

  # ---- 1) PO count upper bound for HD ----
  local po_count
  po_count=$(abc -c "read_eqn ${ori_eqn}; print_stats" | grep "i/o =" | awk '{print $5}')
  [[ -z "$po_count" ]] && po_count=256

  # ---- 2) Max HD ----
  local MAX_HD
  MAX_HD="$(find_max_hd "$ori_eqn" "$als_eqn" "$miter_hd_blif" "$test_pat_hd" "$po_count")"
  [[ -z "$MAX_HD" ]] && MAX_HD=0

  # ---- 3) Max ED ----
  local ed_search_high
  if [[ "$max_error_dist_str" =~ ^0[xX][0-9a-fA-F]+$ ]]; then
    ed_search_high=$((max_error_dist_str))
  elif [[ "$max_error_dist_str" =~ ^[0-9]+$ ]]; then
    ed_search_high="$max_error_dist_str"
  else
    echo "[run_hd_ed_search_and_sim] Error: max_error_dist must be decimal or 0xHEX, got: $max_error_dist_str" >&2
    return 2
  fi

  local MAX_ED
  MAX_ED="$(find_max_ed "$ori_eqn" "$als_eqn" "$miter_ed_blif" "$test_pat_ed" "${po_config}" "$ed_search_high")"
  [[ -z "$MAX_ED" ]] && MAX_ED=0

  echo "------------------------------------------------------------"
  echo "Approximate Max Hamming Distance: ${MAX_HD}"
  echo "HD Counterexample saved to: ${test_pat_hd}"
  echo "Approximate Max Error Distance: ${MAX_ED}"
  echo "ED Counterexample saved to: ${test_pat_ed}"
  echo "------------------------------------------------------------"

  # ---- 4) merge patterns ----
  if [[ -s "${test_pat_hd}" && -s "${test_pat_ed}" ]]; then
    cat "${test_pat_hd}" "${test_pat_ed}" | awk 'NF && !seen[$0]++' > "${merged_pat}"
  elif [[ -s "${test_pat_hd}" ]]; then
    cp "${test_pat_hd}" "${merged_pat}"
  elif [[ -s "${test_pat_ed}" ]]; then
    cp "${test_pat_ed}" "${merged_pat}"
  fi

  # ---- 5) run vecbee sim ----
  if { [[ "${MAX_HD}" -gt 0 ]] || [[ "${MAX_ED}" -gt 0 ]]; } && [[ -s "${merged_pat}" ]]; then
    echo "Running VECBEE simulation with merged HD+ED worst-case patterns..."
    echo "Merged pattern file: ${merged_pat}"

    if [[ $use_config -eq 1 ]]; then
      docker exec "${docker_container}" bash -c "\"${calc_bin}\" \
        \"${ori_blif}\" \
        \"${als_blif}\" \
        \"${vecbee_samples}\" \
        -pat \"${merged_pat}\" \
        \"${po_config}\""
    else
      docker exec "${docker_container}" bash -c "\"${calc_bin}\" \
        \"${ori_blif}\" \
        \"${als_blif}\" \
        \"${vecbee_samples}\" \
        -pat \"${merged_pat}\""
    fi
  else
    echo "No valid counterexamples found (or merged pattern is empty). Skipping simulation."
  fi

  # ---- export for caller ----
  export MAX_HD MAX_ED
  export MERGED_PAT="$merged_pat" HD_PAT="$test_pat_hd" ED_PAT="$test_pat_ed"
  export ORI_BLIF="$ori_blif" ALS_BLIF="$als_blif"
  export ORI_EQN="$ori_eqn" ALS_EQN="$als_eqn"
}