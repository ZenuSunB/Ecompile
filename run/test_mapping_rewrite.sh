readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"  
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
EXTRACTIONS=("fastest-greedy-delay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/test_mapping_rewrite/works"
target_dir="EPFL"
target_eqn="arbiter.eqn"
target="${target_dir}/${target_eqn}"
mode="delay"
extraction_mode=${EXTRACTIONS[0]}
# delay-oriented synthesis flow
readonly ABC_DELAY_SCRIPT="strash; \
                     if -K 6 -g -C 8; strash; \
                     dchoice; map; strash; \
                     dchoice; map; strash; \
                     dchoice; map;"

# area-oriented synthesis flow
readonly ABC_AREA_SCRIPT="strash; \
                          if -K 6 -g -C 8; strash; \
                          dchoice; map -a; strash; \
                          fraig_store; \
                          balance; resub; rewrite; \
                          refactor; \
                          balance; resub; rewrite; \
                          fraig_store; \
                          dchoice; map -a; strash; \
                          dchoice; map -a; mfs;"


extract_metric_from_verilog() {  
    local abc_cmd=$1  
    local metric_type=$2  
    local temp_log="/tmp/abc_metric_log.txt"
    abc -c "${abc_cmd}" > "$temp_log" 2>&1
    area_metric=$(grep -oP 'Area\s*=\s*\K[0-9.]+' "$temp_log" | head -1)
    delay_metric=$(grep -oP 'Delay\s*=\s*\K[0-9.]+' "$temp_log" | head -1)
    if [ "${metric_type}" == "delay" ]; then
        echo "$delay_metric $area_metric"
    else
        echo "$area_metric $delay_metric"
    fi
}

if [ "${mode}" == "delay" ]; then
    ABC_SCRIPT=${ABC_DELAY_SCRIPT}
    ABC_EVAL="dchoice; map; \
              topo; buffer; upsize; dnsize; stime; print_stats;"
    rewrite_mode="node_depth_cost"
else
    ABC_SCRIPT=${ABC_AREA_SCRIPT}
    ABC_EVAL="dchoice; map -a; \
              topo; upsize; dnsize; stime; print_stats;"
    rewrite_mode="node_sum_cost"
fi

abc -c "read_scl ${LIB_FILE}; read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/${target}; \
        strash; \
        ${ABC_SCRIPT} \
        write ${work_dir}/best.v; \
        st; \
        write_eqn ${work_dir}/ori.eqn; \
        st; \
        ${ABC_EVAL}"

first_best_metric=999999999
second_best_metric=999999999
for i in {0..9}
do
    # split best.v into subgraph_0.v(critical) and subgraph_1.v(non-critical)
    abc -c "read_scl ${LIB_FILE}; \
            read -m ${work_dir}/best.v; \
            topo; \
            extract_critical_partition_netlist -W 5 -D 5 -o ${work_dir};" > /dev/null

    # translate subgraph_0.v into eqn
    abc -c "read_scl ${LIB_FILE}; \
            read -m ${work_dir}/subgraph_0.v; \
            strash; \
            write_eqn ${work_dir}/subgraph_0.eqn;" > /dev/null
            
    # rewrite subgraph_0.eqn
    /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
            --input ${work_dir}/subgraph_0.eqn  \
            --work-dir ${work_dir}/subgraph_0_works \
            --ref-eqn ${work_dir}/subgraph_0.eqn \
            --rewrite-mode $rewrite_mode \
            --extract-mode $extraction_mode \
            --saturate-times 20 \
            --ann-iterations 2 \
            --outer-iterations 1 \
            --node-limit-ratio 4
            
    # merge rewritten subgraph_0.eqn and subgraph_1.v back to best.v, update first_best_metric depending on the evaluation result
    abc_cmd="read_scl ${LIB_FILE}; \
            read_merged_netlists ${work_dir}/subgraph_0_works/best.v ${work_dir}/subgraph_1.v; \
            topo; \
            buffer; upsize; dnsize; \
            stime; 
            write ${work_dir}/merged.v;"

    new_metric=$(extract_metric_from_verilog "${abc_cmd}" "${mode}")
    new_first_metric=$(echo $new_metric | awk '{print $1}')
    new_second_metric=$(echo $new_metric | awk '{print $2}')
    if [ "$i" -eq 0 ] || [ "$(echo "$new_first_metric < $first_best_metric" | bc)" -eq 1 ]; then
        echo -e "\033[32mIteration $((i+1)): \Improved\033[0m ($first_best_metric -> $new_first_metric), second metric: $new_second_metric"
        first_best_metric=$new_first_metric
        second_best_metric=$new_second_metric
        cp ${work_dir}/merged.v ${work_dir}/best.v
    else
        echo -e "\033[31mIteration $((i+1)): No Improvement\033[0m ($new_first_metric >= $first_best_metric). Keep old best."
    fi
    
    # cec check
    # abc -c "read_scl ${LIB_FILE}; \
    #         read -m ${work_dir}/merged.v; \
    #         strash; \
    #         write_eqn ${work_dir}/merged.eqn;
    #         cec ${work_dir}/ori.eqn ${work_dir}/merged.eqn;"
done

# 以彩色输出当前迭代的评估指标
echo -e "\033[32mFinal best ${mode} after mapping+rewriting = ${first_best_metric}, second metric = ${second_best_metric}\033[0m"

# 从ALL_RESULTS_CSV文件中提取${target_dir}_${target_eqn}（注意target_eqn中的.eqn删除）所在的行输出出来，
# 注意输出行也得包括mode关键字。提取出来后，按","分割，并打印标题行，标题行为：circuit,tool,mode,area,delay,depth,gates,status,runtime_sec,timestamp
ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis/synthesis_results.csv"
COLOR_AREA="\033[36m"   # Cyan
COLOR_DELAY="\033[35m"  # Purple
COLOR_RESET="\033[0m"
ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis/synthesis_results.csv"
(echo "circuit,tool,mode,area,delay,depth,gates,status,runtime_sec,timestamp"; \
 grep "${target_dir}_${target_eqn%.eqn},.*,${mode}," "${ALL_RESULTS_CSV}") | \
awk -F, -v ca="${COLOR_AREA}" -v cd="${COLOR_DELAY}" -v cr="${COLOR_RESET}" '
{
    # 定义每一列的宽度格式
    # %-35s 表示左对齐，占用35个字符宽度
    # %-10s 表示左对齐，占用10个字符宽度
    # ...
    
    # 标题行处理 (NR==1)
    if (NR == 1) {
        printf "%-35s %-10s %-8s %-12s %-12s %-6s %-8s %-10s %-10s %s\n", \
        $1, $2, $3, $4, $5, $6, $7, $8, $9, $10
        
        # 打印一条分隔线 (可选)
        print "----------------------------------------------------------------------------------------------------------------------------------"
    } 
    # 数据行处理
    else {
        # 打印前3列
        printf "%-35s %-10s %-8s ", $1, $2, $3
        
        # 打印 Area (带颜色)，注意格式：%s(颜色)%-12s(数值占位)%s(重置)
        # 这样 Area 这一列的数值和后面的空格都会被染上颜色，看起来像一个色块
        printf "%s%-12s%s ", ca, $4, cr
        
        # 打印 Delay (带颜色)
        printf "%s%-12s%s ", cd, $5, cr
        
        # 打印剩余列
        printf "%-6s %-8s %-10s %-10s %s\n", $6, $7, $8, $9, $10
    }
}'