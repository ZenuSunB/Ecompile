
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

# -------------------------------------- 二分搜索最大汉明距离 ----------------------------------------
find_max_hd() {
    local ori="$1"      # 原电路 EQN
    local approx="$2"   # 近似电路 EQN
    local miter="$3"    # Miter BLIF 输出路径
    local final_pat="$4" # 最终保留的 Pattern 路径
    local max_limit="$5" # 搜索上限 (PO数量)

    local low=0
    local high=$max_limit
    local max_hd=0
    local temp_pat="${final_pat}.tmp" # 临时 Pattern 文件
    local temp_log="${final_pat}.log"

    echo ">> Starting Binary Search for Max HD (Range: 0 - ${high})..."

    while [ $low -le $high ]; do
        local mid=$(( (low + high) / 2 ))
        
        # 检查是否存在 HD > mid
        # 注意：输出到 temp_pat，只有 SAT 时我们才把它覆盖到 final_pat
        abc -c "hamming_distance_check -e ${mid} -o ${temp_pat} -d ${miter} ${ori} ${approx}" > "$temp_log" 2>&1
        if grep -q "Result: SAT!" "$temp_log"; then
            # 发现 HD > mid (即至少为 mid+1)
            # 1. 更新下界，尝试找更大的
            low=$((mid + 1))
            max_hd=$((mid + 1))
            
            # 2. 【关键】保存这个反例！因为它导致了目前已知的最大误差
            mv "$temp_pat" "$final_pat"
            echo -e "   [SAT]   check > $mid passed. Current MaxHD >= $max_hd"
        else
            # 没发现 HD > mid (即最大只到 mid)
            # 更新上界
            high=$((mid - 1))
            echo -e "   [UNSAT] check > $mid failed."
        fi
    done
    
    rm -f "$temp_log" "$temp_pat"
    return $max_hd
}
# -------------------------------------- 二分搜索最大误差距离 ----------------------------------------
find_max_ed() {
    local ori="$1"       # 原电路 EQN
    local approx="$2"    # 近似电路 EQN
    local miter="$3"     # Miter BLIF 输出路径
    local final_pat="$4" # 最终保留的 Pattern 路径
    local config="$5"    # PO Config 文件路径 (-p)
    local high="$6"      # 搜索上限 (必须是整数)

    local low=0
    local max_ed=0
    
    local temp_pat="${final_pat}.tmp"
    local temp_log="${final_pat}.log"

    # 将日志输出到 stderr (>&2)，这样 stdout 只输出最终结果
    echo ">> Starting Binary Search for Max ED (Native Bash)..." >&2
    echo ">> Range: 0 to ${high}" >&2

    while (( low <= high )); do
        # Bash 原生除法 (整数)
        local mid=$(( (low + high) / 2 ))
        
        # 构造 ABC 命令
        local cmd="error_distance_check -e ${mid} -o ${temp_pat} -d ${miter} -p ${config} ${ori} ${approx}"
        
        # 执行命令，日志重定向到 temp_log
        abc -c "$cmd" > "$temp_log" 2>&1

        if grep -q "Result: SAT!" "$temp_log"; then
            # [SAT] 发现 ED > mid，说明 MaxED 至少是 mid + 1
            # 更新 low
            low=$(( mid + 1 ))
            
            # 更新当前已知的最大值
            max_ed=$(( mid + 1 ))
            
            # 保存反例
            mv "$temp_pat" "$final_pat"
            echo -e "   [SAT]   check > $mid passed. Current MaxED >= $max_ed" >&2
        else
            # [UNSAT] 没发现 ED > mid
            # 更新 high
            high=$(( mid - 1 ))
            echo -e "   [UNSAT] check > $mid failed." >&2
        fi
    done
    
    rm -f "$temp_log" "$temp_pat"
    
    # 最后只输出一个数字到 stdout，方便调用者捕获
    echo "$max_ed"
}

