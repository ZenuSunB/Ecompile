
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

# ==================== timeout helper ====================
# 用法：
#   run_with_timeout 60 abc -c "..."
#   run_with_timeout 60 docker exec ...
#
# 返回值：
#   0   正常结束
#   124 超时（与 GNU timeout 保持一致）
#   其他 命令本身返回码
run_with_timeout() {
    local timeout_sec="$1"
    shift

    # 优先使用 GNU timeout
    if command -v timeout >/dev/null 2>&1; then
        timeout --kill-after=5s "${timeout_sec}s" "$@"
        return $?
    fi

    # fallback：系统没有 timeout 时，用后台监控实现
    "$@" &
    local cmd_pid=$!

    (
        sleep "$timeout_sec"
        if kill -0 "$cmd_pid" 2>/dev/null; then
            echo "[TIMEOUT] Command exceeded ${timeout_sec}s, killing pid=${cmd_pid}" >&2
            kill -TERM "$cmd_pid" 2>/dev/null
            sleep 5
            kill -KILL "$cmd_pid" 2>/dev/null
        fi
    ) &
    local watchdog_pid=$!

    wait "$cmd_pid"
    local rc=$?

    kill -KILL "$watchdog_pid" 2>/dev/null || true
    wait "$watchdog_pid" 2>/dev/null || true

    # 尽量兼容 timeout 的返回码语义
    if [[ $rc -eq 143 || $rc -eq 137 ]]; then
        return 124
    fi
    return $rc
}

# -------------------------------------- Binary Search: Max Hamming Distance ----------------------------------------
# 输出：stdout 打印最大 HD（整数）
# 副作用：保存导致当前最大 HD 的反例到 final_pat（SAT 时覆盖）
find_max_hd() {
    local ori="$1"
    local approx="$2"
    local miter="$3"
    local final_pat="$4"
    local max_limit="$5"

    local low=0
    local high="$max_limit"
    local max_hd=0
    local temp_pat="${final_pat}.tmp"
    local temp_log="${final_pat}.log"

    local timeout_sec=60

    echo ">> Starting Binary Search for Max HD (Range: 0 - ${high})..." >&2

    rm -f "$temp_pat" "$temp_log"

    while (( low <= high )); do
        local mid=$(( (low + high) / 2 ))

        # 检查是否存在 HD > mid
        run_with_timeout "$timeout_sec" \
            ${ABC_PATH} -c "hamming_distance_check -e ${mid} -o ${temp_pat} -d ${miter} ${ori} ${approx}" \
            > "$temp_log" 2>&1
        local rc=$?

        if [[ $rc -eq 124 ]]; then
            echo "[find_max_hd] Timeout: abc exceeded ${timeout_sec}s, abort." >&2
            rm -f "$temp_log" "$temp_pat"
            return 124
        elif [[ $rc -ne 0 ]]; then
            echo "[find_max_hd] Error: abc failed with rc=${rc}" >&2
            rm -f "$temp_log" "$temp_pat"
            return "$rc"
        fi

        if grep -q "Result: SAT!" "$temp_log"; then
            low=$(( mid + 1 ))
            max_hd=$(( mid + 1 ))

            if [[ -f "$temp_pat" ]]; then
                mv "$temp_pat" "$final_pat"
            fi
            echo -e "   [SAT]   check > $mid passed. Current MaxHD >= $max_hd" >&2
        else
            high=$(( mid - 1 ))
            echo -e "   [UNSAT] check > $mid failed." >&2
        fi
    done

    rm -f "$temp_log" "$temp_pat"
    echo "$max_hd"
}
# -------------------------------------- Binary Search: Max Error Distance ----------------------------------------
# 输出：stdout 打印最大 ED（整数）
# 参数：
#   config 可选：为空或文件不存在 => 不带 -p 调用 error_distance_check
find_max_ed() {
    local ori="$1"
    local approx="$2"
    local miter="$3"
    local final_pat="$4"
    local config="${5:-}"
    local high="$6"

    local low=0
    local max_ed=0

    local temp_pat="${final_pat}.tmp"
    local temp_log="${final_pat}.log"
    local timeout_sec=60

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

        run_with_timeout "$timeout_sec" ${ABC_PATH} -c "$cmd" > "$temp_log" 2>&1
        local rc=$?

        if [[ $rc -eq 124 ]]; then
            echo "[find_max_ed] Timeout: abc exceeded ${timeout_sec}s, abort." >&2
            rm -f "$temp_log" "$temp_pat"
            return 124
        elif [[ $rc -ne 0 ]]; then
            echo "[find_max_ed] Error: abc failed with rc=${rc}" >&2
            rm -f "$temp_log" "$temp_pat"
            return "$rc"
        fi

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
  local po_config="$3"
  local outdir="$4"
  local max_error_dist_str="$5"

  local vecbee_samples="${6:-100000}"
  local docker_container="${7:-als_min_container}"
  local calc_bin="${8:-${ALS_ROOT:-/data1/home/sunbin/workspace/E-Graph-Syn/ALS}/VECBEE/SASIMI-VECBEE/calc_error_metrics}"

  local timeout_sec=60

  if [[ -z "$ori_in" || -z "$als_in" || -z "$outdir" || -z "$max_error_dist_str" ]]; then
    echo "[run_hd_ed_search_and_sim] Error: missing required args." >&2
    echo "Usage: run_hd_ed_search_and_sim <ori.(eqn|blif)> <als.(eqn|blif)> [po_config] <outdir> <max_error_dist>" >&2
    return 2
  fi

  mkdir -p "$outdir" || return 2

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
    run_with_timeout "$timeout_sec" ${ABC_PATH} -c "read_blif ${ori_blif}; write_eqn ${ori_eqn}" > /dev/null
    local rc=$?
    [[ $rc -eq 124 ]] && echo "[run_hd_ed_search_and_sim] Timeout converting ori blif->eqn" >&2 && return 124
    [[ $rc -ne 0 ]] && return 3
  else
    echo "[run_hd_ed_search_and_sim] Error: ori must be .eqn or .blif: $ori_in" >&2
    return 2
  fi

  if [[ "$als_ext" == "eqn" ]]; then
    als_eqn="$als_in"
  elif [[ "$als_ext" == "blif" ]]; then
    als_blif="$als_in"
    als_eqn="${outdir}/als_for_search.eqn"
    run_with_timeout "$timeout_sec" ${ABC_PATH} -c "read_blif ${als_blif}; write_eqn ${als_eqn}" > /dev/null
    local rc=$?
    [[ $rc -eq 124 ]] && echo "[run_hd_ed_search_and_sim] Timeout converting als blif->eqn" >&2 && return 124
    [[ $rc -ne 0 ]] && return 3
  else
    echo "[run_hd_ed_search_and_sim] Error: als must be .eqn or .blif: $als_in" >&2
    return 2
  fi

  # ---- ensure BLIF for simulation ----
  if [[ -z "$ori_blif" ]]; then
    ori_blif="${outdir}/ori.blif"
    run_with_timeout "$timeout_sec" ${ABC_PATH} -c "read_eqn ${ori_eqn}; write_blif ${ori_blif}" > /dev/null
    local rc=$?
    [[ $rc -eq 124 ]] && echo "[run_hd_ed_search_and_sim] Timeout converting ori eqn->blif" >&2 && return 124
    [[ $rc -ne 0 ]] && return 3
  fi
  if [[ -z "$als_blif" ]]; then
    als_blif="${outdir}/als.blif"
    run_with_timeout "$timeout_sec" ${ABC_PATH} -c "read_eqn ${als_eqn}; write_blif ${als_blif}" > /dev/null
    local rc=$?
    [[ $rc -eq 124 ]] && echo "[run_hd_ed_search_and_sim] Timeout converting als eqn->blif" >&2 && return 124
    [[ $rc -ne 0 ]] && return 3
  fi

  local miter_hd_blif="${outdir}/miter_hd.blif"
  local miter_ed_blif="${outdir}/miter_ed.blif"
  local test_pat_hd="${outdir}/max_hd_counterexample.pat"
  local test_pat_ed="${outdir}/max_ed_counterexample.pat"
  local merged_pat="${outdir}/max_hd_ed_merged.pat"

  rm -f "$test_pat_hd" "$test_pat_ed" "$merged_pat"

  # ---- 1) PO count upper bound for HD ----
  local po_count
  po_count=$(run_with_timeout "$timeout_sec" ${ABC_PATH} -c "read_eqn ${ori_eqn}; print_stats" | grep "i/o =" | awk '{print $5}')
  local rc=$?
  [[ $rc -eq 124 ]] && echo "[run_hd_ed_search_and_sim] Timeout when reading PO count" >&2 && return 124
  [[ -z "$po_count" ]] && po_count=256

  # ---- 2) Max HD ----
  local MAX_HD
  MAX_HD="$(find_max_hd "$ori_eqn" "$als_eqn" "$miter_hd_blif" "$test_pat_hd" "$po_count")"
  local rc_hd=$?
  [[ $rc_hd -eq 124 ]] && echo "[run_hd_ed_search_and_sim] find_max_hd timeout" >&2 && return 124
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
  local rc_ed=$?
  [[ $rc_ed -eq 124 ]] && echo "[run_hd_ed_search_and_sim] find_max_ed timeout" >&2 && return 124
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

    # if [[ $use_config -eq 1 ]]; then
    #   run_with_timeout "$timeout_sec" docker exec "${docker_container}" bash -c "\"${calc_bin}\" \
    #     \"${ori_blif}\" \
    #     \"${als_blif}\" \
    #     \"${vecbee_samples}\" \
    #     -pat \"${merged_pat}\" \
    #     \"${po_config}\""
    #   local rc=$?
    # else
    #   run_with_timeout "$timeout_sec" docker exec "${docker_container}" bash -c "\"${calc_bin}\" \
    #     \"${ori_blif}\" \
    #     \"${als_blif}\" \
    #     \"${vecbee_samples}\" \
    #     -pat \"${merged_pat}\""
    #   local rc=$?
    # fi

    if [[ $use_config -eq 1 ]]; then
      run_with_timeout "$timeout_sec" "${calc_bin}" "${ori_blif}" "${als_blif}" "${vecbee_samples}" -pat "${merged_pat}" "${po_config}"
      local rc=$?
    else
      run_with_timeout "$timeout_sec" "${calc_bin}" "${ori_blif}" "${als_blif}" "${vecbee_samples}" -pat "${merged_pat}"
      local rc=$?
    fi


    [[ $rc -eq 124 ]] && echo "[run_hd_ed_search_and_sim] Timeout during VECBEE simulation" >&2 && return 124
    [[ $rc -ne 0 ]] && return "$rc"
  else
    echo "No valid counterexamples found (or merged pattern is empty). Skipping simulation."
  fi

  export MAX_HD MAX_ED
  export MERGED_PAT="$merged_pat" HD_PAT="$test_pat_hd" ED_PAT="$test_pat_ed"
  export ORI_BLIF="$ori_blif" ALS_BLIF="$als_blif"
  export ORI_EQN="$ori_eqn" ALS_EQN="$als_eqn"
}
# 返回综合网表的路径
run_post_optimization_and_eval_with_dc() {
    local work_dir="$1"
    local lib_file="$2"
    local dc_tcl="$3"
    local dc_container="$4"
    local als_eqn_file_name="$5"

    local dc_work_dir="${work_dir}/dc_post_opt"
    local dc_input_blif="${dc_work_dir}/als_for_dc.blif"
    local dc_rename_input_v="${dc_work_dir}/als_for_dc.v"
    local dc_output_v="${dc_work_dir}/../best.v"
    local dc_log="${dc_work_dir}/dc.log"
    local dc_qor_log="${dc_work_dir}/dc_qor.log"


    mkdir -p "${dc_work_dir}"

    # eqn -> blif
    ${ABC_PATH} -c "
        read_eqn ${work_dir}/${als_eqn_file_name};
        strash;
        write_blif ${dc_input_blif};
    " > "${dc_work_dir}/prep_dc_input.log" 2>&1 || return 1

    [ -f "${dc_input_blif}" ] || {
        echo "ERROR: failed to generate ${dc_input_blif}"
        return 1
    }

    # blif -> dc-readable verilog
    yosys -p "
        read_blif ${dc_input_blif};
        rename -top top;
        techmap;
        simplemap;
        opt_clean;
        write_verilog -noattr ${dc_rename_input_v};
    " > "${dc_work_dir}/rename_top.log" 2>&1 || return 1

    [ -f "${dc_rename_input_v}" ] || {
        echo "ERROR: failed to generate ${dc_rename_input_v}"
        return 1
    }

    echo ""
    echo "Running DC with command:"
    echo "docker exec \\"
    echo "    -e rtl_list=\"${dc_rename_input_v}\" \\"
    echo "    -e top_module=\"top\" \\"
    echo "    -e dump_netlist_path=\"${dc_output_v}\" \\"
    echo "    -e dump_qor_path=\"${dc_qor_log}\" \\"
    echo "    ${dc_container} \\"
    echo "    dc_shell -f ${dc_tcl} > ${dc_log} 2>&1"

    docker exec \
        -e rtl_list="${dc_rename_input_v}" \
        -e top_module="top" \
        -e dump_netlist_path="${dc_output_v}" \
        -e dump_qor_path="${dc_qor_log}" \
        "${dc_container}" \
        dc_shell -f "${dc_tcl}" > "${dc_log}" 2>&1 || return 1

    [ -f "${dc_output_v}" ] || {
        echo "ERROR: DC output not found: ${dc_output_v}"
        return 1
    }

    # 从dc_qor_log中捕获  Design  WNS: 198.69  TNS: 6580.46  Number of Violating Paths: 62 所在行（只捕获第一次出现的），并以绿色打印在终端
    # 从dc_qor_log中捕获   Design Area:             133.159140
    # 从dc_qor_log中捕获  Combinational Cell Count:       274
    local qor_summary
    qor_timing=$(grep -E "Design\s+WNS:\s+[-+]?[0-9]*\.?[0-9]+.*TNS:\s+[-+]?[0-9]*\.?[0-9]+.*Number of Violating Paths:\s+[0-9]+" "${dc_qor_log}" | head -n 1)
    qor_area=$(grep -E "Design Area:\s+[-+]?[0-9]*\.?[0-9]+" "${dc_qor_log}" | head -n 1)
    qor_cell_count=$(grep -E "Combinational Cell Count:\s+[0-9]+" "${dc_qor_log}" | head -n 1)
    if [[ -n "${qor_timing}" ]]; then
        echo -e "\033[32mDC Timing QoR: ${qor_timing}\033[0m"
    else
        echo "DC Timing QoR: Not found in ${dc_qor_log}"
    fi
    if [[ -n "${qor_area}" ]]; then
        echo -e "\033[32mDC Area QoR: ${qor_area}\033[0m"
    else
        echo "DC Area QoR: Not found in ${dc_qor_log}"
    fi
    if [[ -n "${qor_cell_count}" ]]; then
        echo -e "\033[32mDC Cell Count: ${qor_cell_count}\033[0m"
    else
        echo "DC Cell Count: Not found in ${dc_qor_log}"
    fi
    # 计算qor_area*qor_timing（提取数字部分，去掉单位），并以绿色打印在终端
    if [[ -n "${qor_timing}" && -n "${qor_area}" ]]; then
        local wns=$(echo "${qor_timing}" | grep -oE "WNS:\s+[-+]?[0-9]*\.?[0-9]+" | grep -oE "[-+]?[0-9]*\.?[0-9]+")
        local area=$(echo "${qor_area}" | grep -oE "[-+]?[0-9]*\.?[0-9]+")
        if [[ -n "${wns}" && -n "${area}" ]]; then
            local combined_metric=$(echo "${wns} * ${area}" | bc -l)
            echo -e "\033[32mCombined QoR (Area * WNS): ${combined_metric}\033[0m"
        else
            echo "Failed to extract numeric values for WNS or Area to compute combined metric."
        fi
    fi
    echo "DC post optimization finished."
    echo "DC log      : ${dc_log}"
}


# 返回综合网表的路径（接口与 run_post_optimization_and_eval_with_dc 保持一致）
run_post_optimization_and_eval_with_abc() {
    local work_dir="$1"
    local lib_file="$2"
    local dc_tcl="$3"        # 仅为兼容旧接口；ABC版本不使用
    local dc_container="$4"  # 仅为兼容旧接口；ABC版本不使用
    local als_eqn_file_name="$5"

    local dc_work_dir="${work_dir}/dc_post_opt"
    local dc_output_v="${dc_work_dir}/../best.v"
    local dc_log="${dc_work_dir}/dc.log"
    local dc_qor_log="${dc_work_dir}/dc_qor.log"

    local als_eqn="${work_dir}/${als_eqn_file_name}"
    local abc_script="${dc_work_dir}/run_abc_post_opt.script"

    mkdir -p "${dc_work_dir}"

    if [ ! -f "${als_eqn}" ]; then
        echo "ERROR: input eqn not found: ${als_eqn}"
        return 1
    fi

    if [ ! -f "${lib_file}" ]; then
        echo "ERROR: lib_file not found: ${lib_file}"
        return 1
    fi

    # 生成 ABC 脚本
    {
        echo "read_scl ${lib_file};"
        echo "read_eqn ${als_eqn};"
        echo "strash;"
        echo "ps;"
        echo "strash; dch; amap; stime;"
        echo "write ${dc_output_v};"
    } > "${abc_script}"

    ${ABC_PATH} -f "${abc_script}" > "${dc_log}" 2>&1 || {
        echo "ERROR: ABC failed. See log: ${dc_log}"
        return 1
    }

    [ -f "${dc_output_v}" ] || {
        echo "ERROR: ABC output not found: ${dc_output_v}"
        return 1
    }

    # 提取最后一次 stime 输出
    # 典型格式：
    # WireLoad = "none"  Gates =    159 ( 81.8 %)   Cap =  0.2 ff (  1.5 %)   Area =        9.05 ( 81.8 %)   Delay =   148.82 ps  (  4.4 %)   Effort =     0.49   Cells =      154
    local stime_line
    stime_line=$(grep -E 'WireLoad = .*Area = .*Delay = .*Cells =' "${dc_log}" | tail -n 1)

    if [[ -z "${stime_line}" ]]; then
        echo "ERROR: failed to extract ABC stime summary from ${dc_log}"
        return 1
    fi

    # 提取数值
    local delay_raw area_raw cells_raw
    delay_raw=$(echo "${stime_line}" | sed -nE 's/.*Delay = *([-+]?[0-9]*\.?[0-9]+).*/\1/p')
    area_raw=$(echo "${stime_line}"  | sed -nE 's/.*Area = *([-+]?[0-9]*\.?[0-9]+).*/\1/p')
    cells_raw=$(echo "${stime_line}" | sed -nE 's/.*Cells = *([0-9]+).*/\1/p')

    if [[ -z "${delay_raw}" || -z "${area_raw}" || -z "${cells_raw}" ]]; then
        echo "ERROR: failed to parse Delay/Area/Cells from ABC stime line."
        echo "Raw stime line: ${stime_line}"
        return 1
    fi

    # 格式化成“伪 DC QoR”
    local wns tns area_fmt cell_count_fmt combined_metric
    wns=$(awk -v x="${delay_raw}" 'BEGIN { printf "%.2f", x }')
    tns="${wns}"
    area_fmt=$(awk -v x="${area_raw}" 'BEGIN { printf "%.6f", x }')
    cell_count_fmt=$(awk -v x="${cells_raw}" 'BEGIN { printf "%d", x }')
    combined_metric=$(awk -v a="${area_raw}" -v d="${delay_raw}" 'BEGIN { printf "%.8f", a * d }')

    # 构造兼容旧 grep 逻辑的 dc_qor.log
    {
        printf "Design  WNS: %s  TNS: %s  Number of Violating Paths: 0\n" "${wns}" "${tns}"
        printf "Design Area:               %s\n" "${area_fmt}"
        printf "Combinational Cell Count:        %s\n" "${cell_count_fmt}"
        printf "Raw ABC stime: %s\n" "${stime_line}"
    } > "${dc_qor_log}"

    # 按原 DC 风格打印
    local qor_timing qor_area qor_cell_count
    qor_timing=$(grep -E "Design\s+WNS:\s+[-+]?[0-9]*\.?[0-9]+.*TNS:\s+[-+]?[0-9]*\.?[0-9]+.*Number of Violating Paths:\s+[0-9]+" "${dc_qor_log}" | head -n 1)
    qor_area=$(grep -E "Design Area:\s+[-+]?[0-9]*\.?[0-9]+" "${dc_qor_log}" | head -n 1)
    qor_cell_count=$(grep -E "Combinational Cell Count:\s+[0-9]+" "${dc_qor_log}" | head -n 1)

    if [[ -n "${qor_timing}" ]]; then
        echo -e "\033[32mDC Timing QoR: ${qor_timing}\033[0m"
    else
        echo "DC Timing QoR: Not found in ${dc_qor_log}"
    fi

    if [[ -n "${qor_area}" ]]; then
        echo -e "\033[32mDC Area QoR: ${qor_area}\033[0m"
    else
        echo "DC Area QoR: Not found in ${dc_qor_log}"
    fi

    if [[ -n "${qor_cell_count}" ]]; then
        echo -e "\033[32mDC Cell Count: ${qor_cell_count}\033[0m"
    else
        echo "DC Cell Count: Not found in ${dc_qor_log}"
    fi

    if [[ -n "${qor_timing}" && -n "${qor_area}" ]]; then
        echo -e "\033[32mCombined QoR (Area * WNS): ${combined_metric}\033[0m"
    else
        echo "Failed to extract numeric values for WNS or Area to compute combined metric."
    fi

    echo "DC post optimization finished."
    echo "DC log      : ${dc_log}"
}