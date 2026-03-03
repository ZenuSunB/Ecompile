#!/bin/bash
# -------------------------------------- 库设置 ----------------------------------------
readonly LIB_VERSION="rvt" # "rvt" or "fvt"
readonly TARGET_LIB="nan45_${LIB_VERSION}"
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
readonly CACHE_DIR="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/${TARGET_LIB}"
cp -r /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/nan45_TT.scl ${LIB_FILE}

# -------------------------------------- 工作区、数据和测试算法设置 ----------------------------------------
work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp"
DATAFOLD="converted_circuit_strash"
cache_mode="2" # 0: 不使用 1：使用 2：原始eqn
target_dir="EPFL" # benchmark选择 
target_eqn="int2float.eqn"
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

# -------------------------------------- 算法参数设置 ----------------------------------------
# 提取模式和提取器
mode_str="10iff"
mode="delay"
EXTRACTIONS=("fastest-greedy-delay" "fastest-greedy-slewdelay" "faster-bottom-up" "random-sim-ann-based-faster-bottom-up-fast-par")
extraction_mode=${EXTRACTIONS[0]}
# 迭代次数
iterations=20
# 子图划分参数
subgraph_w=2
subgraph_d=5
subgraph_m=100000
subgraph_is_use_departure="false"
subgraph_f=300
subgraph_mode_shift_ratio=0.5
# 改写参数
saturate_times=60
node_limit_ratio=10
is_use_subgraph="false"
last_global_opt="false"
merge_opt_efforts=1
is_semantic_eq_check="false"
# 模拟退火参数
parallel_ann_num=32
ann_iterations=20
delay_weight=0.1

# adder
# WireLoad = "none"  Gates =   1944 ( 19.4 %)   Cap =  1.1 ff ( 18.9 %)   Area =      138.35 ( 49.1 %)   Delay =   180.38 ps  ( 28.6 %)   Effort =     1.66   Cells =     1944 
#                    Gates =   2416 ( 19.3 %)   Cap =  1.1 ff ( 19.8 %)   Area =      167.16 ( 43.9 %)   Delay =   176.72 ps  ( 31.3 %)   Effort =     1.73   Cells =     2416   
# WireLoad = "none"  Gates =   1496 ( 18.4 %)   Cap =  1.1 ff ( 23.1 %)   Area =      112.06 ( 41.6 %)   Delay =   182.29 ps  ( 29.1 %)   Effort =     1.77   Cells =     1496  
# WireLoad = "none"  Gates =   1113 ( 18.2 %)   Cap =  1.0 ff ( 16.9 %)   Area =       84.77 ( 64.3 %)   Delay =   298.34 ps  ( 13.2 %)   Effort =     1.75   Cells =     1113    

# multiplier
# WireLoad = "none"  Gates =  19786 ( 13.7 %)   Cap =  1.4 ff ( 19.4 %)   Area =     1675.23 ( 43.7 %)   Delay =  1331.99 ps  ( 18.6 %)   Effort =     2.54   Cells =    19786 
# WireLoad = "none"  Gates =  21201 ( 15.4 %)   Cap =  1.4 ff ( 18.1 %)   Area =     1750.61 ( 45.4 %)   Delay =  1395.89 ps  ( 20.0 %)   Effort =     2.54   Cells =    21201
# WireLoad = "none"  Gates =  16355 ( 12.8 %)   Cap =  1.6 ff ( 20.6 %)   Area =     1476.91 ( 43.1 %)   Delay =  1405.83 ps  ( 20.4 %)   Effort =     2.69   Cells =    16355 

# sin
# WireLoad = "none"  Gates =   6151 ( 20.7 %)   Cap =  1.3 ff ( 19.5 %)   Area =      451.02 ( 36.1 %)   Delay =  1422.77 ps  ( 19.6 %)   Effort =     2.47 
# WireLoad = "none"  Gates =   4888 ( 13.8 %)   Cap =  1.5 ff ( 19.8 %)   Area =      407.28 ( 42.9 %)   Delay =  1507.35 ps  ( 20.8 %)   Effort =     2.98 
# WireLoad = "none"  Gates =   3870 ( 12.9 %)   Cap =  1.5 ff ( 21.9 %)   Area =      330.03 ( 39.2 %)   Delay =  1485.59 ps  ( 13.7 %)   Effort =     2.98 

# div
# WireLoad = "none"  Gates =  34430 ( 16.8 %)   Cap =  1.6 ff ( 26.2 %)   Area =     2949.85 ( 32.9 %)   Delay = 12826.87 ps  ( 24.6 %)   Effort =     2.42   Cells =    34430
# WireLoad = "none"  Gates =  31967 ( 14.2 %)   Cap =  1.6 ff ( 25.3 %)   Area =     2766.60 ( 35.0 %)   Delay = 12891.77 ps  ( 25.1 %)   Effort =     2.53   Cells =    31967            
# WireLoad = "none"  Gates =  25405 ( 15.2 %)   Cap =  1.4 ff ( 21.4 %)   Area =     2063.55 ( 36.6 %)   Delay = 14585.93 ps  ( 20.5 %)   Effort =     2.47   Cells =    25405 

# 2.FPU.clock.129591_1543.eqn
# WireLoad = "none"  Gates =  99448 ( 13.6 %)   Cap =  1.4 ff ( 12.6 %)   Area =     7832.36 ( 58.8 %)   Delay =  4044.88 ps  (  5.4 %)   Effort =     2.85   Cells =    99448 
# WireLoad = "none"  Gates = 108120 ( 12.8 %)   Cap =  1.5 ff ( 13.5 %)   Area =     8602.96 ( 57.0 %)   Delay =  4120.51 ps  (  5.2 %)   Effort =     2.92   Cells =   108120 


if [ "${mode}" == "delay" ]; then
    command="read_scl ${LIB_FILE}; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
            &get -n; \
            &st; \
            &if -K 6 -g -C 8; &st \
            &dch; &nf; &st; \
            &dch; &nf; &st; \
            &dch; &nf; \
            &put; \
            cleanup_mapped -v; \
            short_names; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"
    rewrite_mode="node_depth_cost"
else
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
if [ -f ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v ] && [ -f ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ] && [ "$cache_mode" == "1" ]; then
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v ${work_dir}/best.v
    cp ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn ${work_dir}/ori.eqn
elif [ "$cache_mode" == "2" ]; then
    abc -c "read_scl ${LIB_FILE}; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/${DATAFOLD}/${target}; \
            &get -n; \
            &st; &nf; &put; \
            cleanup_mapped -v; \
            short_names; \
            write ${work_dir}/best.v; st; write_eqn ${work_dir}/ori.eqn; print_stats;"
else
    abc -c "$command" 
    # 将best.v和ori.eqn以${target_dir}_${target_eqn}命名复制到readonly下面，方便后续批量脚本收集结果
    cp ${work_dir}/best.v ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.v
    cp ${work_dir}/ori.eqn ${CACHE_DIR}/${target_dir}_${target_eqn%.eqn}.eqn
fi

common_args="--input ${work_dir}/ori.eqn  \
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
            --subgraph-is-use-departure $subgraph_is_use_departure \
            --subgraph-f $subgraph_f \
            --last-global-opt $last_global_opt \
            --merge-opt-efforts $merge_opt_efforts \
            --subgraph-mode-shift-ratio $subgraph_mode_shift_ratio \
            --mode-str $mode_str \
            --is-semantic-eq-check $is_semantic_eq_check"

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
            $common_args \
            --baseline \
            --temp-flag
        else
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
            $common_args \
            --baseline
    fi
fi

# Ecompile
if [ ${is_baseline} -eq 0 ]; then
    /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite \
        $common_args \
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

yosys -p "read_verilog ${work_dir}/best.v; rename -top merged_netlist; write_verilog -noattr -noexpr -nohex -nodec ${work_dir}/best_rename.v; " > /dev/null 

echo "${work_dir}/stime.log"
# 从ALL_RESULTS_CSV文件中提取${target_dir}_${target_eqn}（注意target_eqn中的.eqn删除）所在的行输出出来，
# 注意输出行也得包括mode关键字。提取出来后，按","分割，并打印标题行，标题行为：circuit,tool,mode,area,delay,depth,gates,status,runtime_sec,timestamp
ALL_RESULTS_CSV="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/batch_synthesis_${LIB_VERSION}/synthesis_results.csv"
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
