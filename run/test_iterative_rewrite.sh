readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"  
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
EXTRACTIONS=("fastest-greedy-delay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
target_dir="EPFL"
target_eqn="sqrt.eqn"
target="${target_dir}/${target_eqn}"
mode="delay"
extraction_mode=${EXTRACTIONS[0]}
# delay-oriented synthesis flow
readonly ABC_DELAY_SCRIPT="strash; \
                     if -K 6 -g -C 8; strash; \
                     dchoice; map; strash; \
                     dchoice; map; strash; \
                     dchoice; map; strash;"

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
                          dchoice; map -a; mfs; strash;"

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

abc -c "read_scl ${LIB_FILE};read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/${target}; \
        strash; \
        ${ABC_SCRIPT} \
        st; \
        write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn; \
        st; \
        ${ABC_EVAL}"


# cp /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn

# E-morphic
# /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
#         --input /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn  \
#         --work-dir /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works \
#         --ref-eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn \
#         --extract-mode random-sim-ann-based-faster-bottom-up-fast-par \
#         --rewrite-mode $rewrite_mode \
#         --saturate-times 100 \
#         --ann-iterations 10 \
#         --outer-iterations 1 \
#         --node-limit-ratio 50

# Ecompile
/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
        --input /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn  \
        --work-dir /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works \
        --ref-eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn \
        --rewrite-mode $rewrite_mode \
        --extract-mode $extraction_mode \
        --saturate-times 200 \
        --ann-iterations 2 \
        --outer-iterations 10 \
        --node-limit-ratio 40

abc -c "read_scl ${LIB_FILE}; read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/best.v; stime; ps"

abc -c "cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/best.eqn"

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