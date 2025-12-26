readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly CACHE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache"
EXTRACTIONS=("fastest-greedy-delay" "fastest-greedy-slewdelay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
DATAFOLD="converted_circuit_strash"
work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works"
is_use_cache="true"
# benchmark选择
target_dir="EPFL"
target_eqn="adder.eqn"
target="${target_dir}/${target_eqn}"
work_dir="${work_dir}/${target_dir}/${target_eqn%.eqn}"
mkdir -p ${work_dir}
# 提取模式和提取器
mode="delay"
extraction_mode=${EXTRACTIONS[0]}
# baseline选择 0: Ecompile  1: Ecompile_baseline  2: E-morphic
is_baseline=0
is_if_baseline="true"
# 迭代次数
iterations=20
# 子图划分参数
subgraph_w=2
subgraph_d=5
subgraph_m=100000
subgraph_f=300
# 改写参数
saturate_times=60
node_limit_ratio=20
is_use_subgraph="true"
last_global_opt="false"
merge_opt_efforts=1
# 模拟退火参数
parallel_ann_num=32
ann_iterations=4
delay_weight=0.1
# 采用RVT还是RVT/LVT/SVT
is_rvt="true"
if [ "${is_rvt}" == "true" ]; then
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7_clean.scl.rvt ${LIB_FILE}
else
  cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7_merged_TT_scaled.scl.all ${LIB_FILE}
fi
# hyp
# WireLoad = "none"  Gates = 257105 ( 14.0 %)   Cap =  1.0 ff ( 14.6 %)   Area =   369532.56 ( 61.3 %)   Delay = 74050.77 ps  (  2.1 %)   Effort =     2.27
# WireLoad = "none"  Gates = 259172 ( 14.0 %)   Cap =  1.0 ff ( 14.6 %)   Area =   372530.91 ( 61.4 %)   Delay = 75153.41 ps  (  2.8 %)   Effort =     2.27
# WireLoad = "none"  Gates = 193684 ( 19.6 %)   Cap =  0.9 ff ( 14.6 %)   Area =   263968.22 ( 53.5 %)   Delay =131101.53 ps  (  3.9 %)   Effort =     2.21
# WireLoad = "none"  Gates = 185773 ( 18.5 %)   Cap =  1.0 ff ( 15.7 %)   Area =   261455.09 ( 53.0 %)   Delay =138402.70 ps  (  4.1 %)   Effort =     2.22
# WireLoad = "none"  Gates = 145335 (  8.5 %)   Cap =  1.2 ff ( 18.4 %)   Area =   232322.16 ( 54.1 %)   Delay =194326.42 ps  (  6.4 %)   Effort =     2.28
# WireLoad = "none"  Gates = 170842 ( 15.7 %)   Cap =  1.0 ff ( 15.9 %)   Area =   249043.89 ( 53.8 %)   Delay =154466.17 ps  (  4.7 %)   Effort =     2.25

# multiplier
# WireLoad = "none"  Gates =  14324 ( 11.2 %)   Cap =  1.1 ff ( 13.8 %)   Area =    21951.65 ( 61.5 %)   Delay =  1992.00 ps  ( 10.3 %)   Effort =     2.77
# WireLoad = "none"  Gates =  14064 ( 10.9 %)   Cap =  1.1 ff ( 14.2 %)   Area =    21733.76 ( 60.4 %)   Delay =  2192.92 ps  ( 10.0 %)   Effort =     2.77

# Sha256_comb
# WireLoad = "none"  Gates =  10776 (  8.5 %)   Cap =  0.8 ff (  5.9 %)   Area =    13733.89 ( 83.6 %)   Delay =  1334.45 ps  (  7.3 %)   Effort =     2.32   

# VexRiscv_secure_comb
# WireLoad = "none"  Gates = 178367 ( 30.8 %)   Cap =  0.6 ff ( 10.0 %)   Area =   228165.11 ( 78.2 %)   Delay =   882.48 ps  (  0.8 %)   Effort =     2.73            
# merged_netlist                : i/o =74442/74445  lat =    0  nd =178367  edge = 526056  area =228131.43  delay =45.00  lev = 45
# WireLoad = "none"  Gates = 176411 ( 31.0 %)   Cap =  0.6 ff ( 10.0 %)   Area =   228111.22 ( 78.6 %)   Delay =   861.84 ps  (  0.6 %)   Effort =     2.77            
# merged_netlist                : i/o =74442/74445  lat =    0  nd =176411  edge = 525535  area =228058.63  delay =32.00  lev = 32


# 清理工作区
rm -rf ${work_dir}/*
if [ "${mode}" == "delay" ]; then
    command="read_scl ${LIB_FILE}; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
            &get -n; \
            &st; \
            &if -K 6 -g -C 8; &st; \
            &dch; &nf; &st; \
            &dch; &nf; &st; \
            &dch; &nf; \
            &put; \
            cleanup_mapped -v; \
            short_names; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"
    rewrite_mode="node_depth_cost"
else
    # Version 0: map
    # command="read_scl ${LIB_FILE}; \
    #         read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
    #         st; \
    #         if -K 6 -g -C 8; st; \
    #         compress2rs; \
    #         compress2rs; \
    #         dchoice; map -a; strash; \
    #         dchoice; map -a; mfs; strash; \
    #         dchoice; map -a; \
    #         cleanup_mapped -v; \
    #         short_names; \
    #         write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"

    # Version 1: &nf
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
            short_names; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"

    rewrite_mode="node_sum_cost"
fi
# 先从$CACHE_DIR查看是否有${target_dir}_${target_eqn%.eqn}.v和${target_dir}_${target_eqn%.eqn}.eqn，有的话直接复制到work_dir下面
if [ -f ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v ] && [ -f ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ] && [ "$is_use_cache" == "true" ]; then
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v ${work_dir}/best.v
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ${work_dir}/ori.eqn
else
    abc -c "$command" 
    # 将best.v和ori.eqn以${target_dir}_${target_eqn}命名复制到readonly下面，方便后续批量脚本收集结果
    cp ${work_dir}/best.v ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v
    cp ${work_dir}/ori.eqn ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn
fi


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
            --input ${work_dir}/ori.eqn  \
            --work-dir ${work_dir} \
            --ref-eqn ${work_dir}/ref.eqn \
            --rewrite-mode $rewrite_mode \
            --extract-mode $extraction_mode \
            --saturate-times $saturate_times \
            --outer-iterations $iterations \
            --node-limit-ratio $node_limit_ratio \
            --use-subgraph $is_use_subgraph \
            --subgraph-w $subgraph_w \
            --subgraph-d $subgraph_d \
            --subgraph-m $subgraph_m \
            --subgraph-f $subgraph_f \
            --last-global-opt $last_global_opt \
            --merge-opt-efforts $merge_opt_efforts \
            --baseline \
            --temp-flag
        else
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
                --input ${work_dir}/ori.eqn  \
                --work-dir ${work_dir} \
                --ref-eqn ${work_dir}/ref.eqn \
                --rewrite-mode $rewrite_mode \
                --extract-mode $extraction_mode \
                --saturate-times $saturate_times \
                --outer-iterations $iterations \
                --node-limit-ratio $node_limit_ratio \
                --use-subgraph $is_use_subgraph \
                --subgraph-w $subgraph_w \
                --subgraph-d $subgraph_d \
                --subgraph-m $subgraph_m \
                --subgraph-f $subgraph_f \
                --last-global-opt $last_global_opt \
                --merge-opt-efforts $merge_opt_efforts \
                --baseline
    fi
fi

# Ecompile
if [ ${is_baseline} -eq 0 ]; then
/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
        --input ${work_dir}/ori.eqn  \
        --work-dir ${work_dir} \
        --ref-eqn ${work_dir}/ref.eqn \
        --rewrite-mode $rewrite_mode \
        --extract-mode $extraction_mode \
        --saturate-times $saturate_times \
        --outer-iterations $iterations \
        --node-limit-ratio $node_limit_ratio \
        --use-subgraph $is_use_subgraph \
        --subgraph-w $subgraph_w \
        --subgraph-d $subgraph_d \
        --subgraph-m $subgraph_m \
        --subgraph-f $subgraph_f \
        --last-global-opt $last_global_opt \
        --merge-opt-efforts $merge_opt_efforts \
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

echo "${work_dir}/stime.log"
# 从ALL_RESULTS_CSV文件中提取${target_dir}_${target_eqn}（注意target_eqn中的.eqn删除）所在的行输出出来，
# 注意输出行也得包括mode关键字。提取出来后，按","分割，并打印标题行，标题行为：circuit,tool,mode,area,delay,depth,gates,status,runtime_sec,timestamp
ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis/synthesis_results.csv"
COLOR_AREA="\033[36m"   # Cyan
COLOR_DELAY="\033[35m"  # Purple
COLOR_RESET="\033[0m"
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
        printf "%-25s %-20s %-8s %-12s %-12s %-6s %-8s %-10s %-10s %s\n", \
        $1, $2, $3, $4, $5, $6, $7, $8, $9, $10
        
        # 打印一条分隔线 (可选)
        print "----------------------------------------------------------------------------------------------------------------------------------"
    } 
    # 数据行处理
    else {
        # 打印前3列
        printf "%-25s %-20s %-8s ", $1, $2, $3
        
        # 打印 Area (带颜色)，注意格式：%s(颜色)%-12s(数值占位)%s(重置)
        # 这样 Area 这一列的数值和后面的空格都会被染上颜色，看起来像一个色块
        printf "%s%-12s%s ", ca, $4, cr
        
        # 打印 Delay (带颜色)
        printf "%s%-12s%s ", cd, $5, cr
        
        # 打印剩余列
        printf "%-6s %-8s %-10s %-10s %s\n", $6, $7, $8, $9, $10
    }
}'
