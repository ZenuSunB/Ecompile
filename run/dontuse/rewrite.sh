abc_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
hmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/hmetis"
shmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/shmetis"
lib_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
rewrite_she="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/run_sa.sh"

saturate_times_limit=10
parallel_ann_num=32
rewrite_mode="delay"
extract_mode="random-sim-ann-based-faster-bottom-up-fast-par" # faster-bottom-up random-sim-ann-based-faster-bottom-up-fast-par



# rewrite_configs=("${saturate_times_limit}\n${rewrite_mode}\n${extract_mode}\n${parallel_ann_num}\n0.8\n" 
#                  "${saturate_times_limit}\n${rewrite_mode}\n${extract_mode}\n32\n0.8\n" 
#                  "${saturate_times_limit}\n${rewrite_mode}\n${extract_mode}\n${parallel_ann_num}\n0.8\n"
#                  "${saturate_times_limit}\n${rewrite_mode}\n${extract_mode}\n32\n0.8\n")
# num_partitions_list=(5 1 5 1)
# num_ann_iters_list=(20 4 20 10)

rewrite_configs=("${saturate_times_limit}\n${rewrite_mode}\n${extract_mode}\n32\n0.8\n")
num_partitions_list=(1 1 1)
num_ann_iters_list=(6 6 6)

# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/test.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS89/s38584.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/adder.eqn"
# /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/arbiter.eqn
# /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/div.eqn
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/sin.eqn"
target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/adder.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ITC99/b18.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/multiplier.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/mem_ctrl.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/log2.eqn"


dump_base_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis"

num_ori_eqn_lines=$(wc -l < $target_eqn_file)

rm -rf $dump_base_dir/*
# 复制初始电路文件到dump目录
$abc_exe -c "read_scl ${lib_file}; 
             read_eqn $target_eqn_file; 
             if -K 6 -g -C 8;
             st;dch;map; 
             st;dch;map;
             st;dch;map;
             st;
             write_eqn $dump_base_dir/rewrite.eqn;";

cp $dump_base_dir/rewrite.eqn $dump_base_dir/ori.eqn
r=0
for np in "${num_partitions_list[@]}"; do
    num_partitions=$np
    min_partition_size=40
    echo "================== Start rewrite with $num_partitions partitions =================="
    # 这里是按顺序取配置,当前执行第几个改写就取第几个配置
    rewrite_config=${rewrite_configs[$r]}
    num_ann_iters=${num_ann_iters_list[$r]}
    ((r++))
    echo -e "Using rewrite config:\n$rewrite_config"
    if [ $num_partitions -eq 1 ]; then
        # 清理目录
        rewrite_work_dir="$dump_base_dir/rewrite_round_$r/subgraph_0/"
        rm -rf $dump_base_dir/rewrite.hgr*
        rm -rf $rewrite_work_dir
        mkdir -p $rewrite_work_dir
        # 直接进行改写
        
        opt_eqn_file=$rewrite_work_dir/extraction-gym/rewrite_result.eqn
        log_file="$rewrite_work_dir/rewrite_log_full.txt"  


        echo -e "$rewrite_config" | bash  $rewrite_she $rewrite_work_dir $dump_base_dir/rewrite.eqn $num_ann_iters

        # 使用改写后的电路覆盖原电路
        cp -f $opt_eqn_file $dump_base_dir/rewrite.eqn
    else
        # # Step 0: 获得target_eqn_file文件的行数, 将num_partitions设置为指定值和行数/min_partition_size中的较小值
        min_num_partitions=$(( num_ori_eqn_lines / min_partition_size ))
        if [ $min_num_partitions -lt 2 ]; then
            min_num_partitions=2
        fi
        if [ $min_num_partitions -lt $num_partitions ]; then
            num_partitions=$min_num_partitions
        fi
        echo "Set number of partitions to $num_partitions"
        # Step 1: 清理目录
        rewrite_work_dir="$dump_base_dir/rewrite_round_$r/"
        sub_eqns_dir="$rewrite_work_dir/sub_eqns/"
        rm -rf $dump_base_dir/rewrite.hgr*
        rm -rf $rewrite_work_dir
        rm -rf $sub_eqns_dir
        mkdir -p $rewrite_work_dir
        mkdir -p $sub_eqns_dir
        # Step 2: 生成超图文件
        $abc_exe -c "read_eqn $dump_base_dir/rewrite.eqn; st; write_hmetis_ir $dump_base_dir/rewrite.hgr;";

        # Step 3: 运行hmetis进行划分
        $shmetis_exe $dump_base_dir/rewrite.hgr $num_partitions 10

        # Step 4: 根据划分结果生成子电路eqn文件
        $abc_exe -c "read_eqn $dump_base_dir/rewrite.eqn; st; read_hmetis_part $dump_base_dir/rewrite.hgr.part.$num_partitions $sub_eqns_dir; ";

        # Step 4.1: 读取每个子电路，并使用EGG进行改写，再覆盖原eqn文件
        # 并行进行优化, 并将每个日志写入到对应的子目录中
        for (( i=0; i<$num_partitions; i++ )); do
            (
            sub_eqn_file="$sub_eqns_dir/subgraph_${i}.eqn"
            sub_rewrite_work_dir="$rewrite_work_dir/subgraph_${i}"
            sub_opt_eqn_file=$sub_rewrite_work_dir/extraction-gym/rewrite_result.eqn
            log_file="$sub_rewrite_work_dir/rewrite_log_${i}.txt"  

            rm -rf $sub_rewrite_work_dir
            mkdir -p $sub_rewrite_work_dir
            echo -e "$rewrite_config" | bash  $rewrite_she $sub_rewrite_work_dir $sub_eqn_file $num_ann_iters > $log_file 2>&1
            cp -f $sub_opt_eqn_file $sub_eqn_file
            ) &
        done
        wait

        # Step 5: 合并子电路eqn文件生成重写后的eqn文件
        $abc_exe -c "read_hmetis_eqns $num_partitions $sub_eqns_dir; st; write_eqn $dump_base_dir/rewrite_.eqn; ";  

        # Step 6: 使用rewrite_.eqn覆盖rewrite.eqn, 为下一轮改写做准备
        mv $dump_base_dir/rewrite_.eqn $dump_base_dir/rewrite.eqn

        # Step 7: 进行等价性验证
        # $abc_exe -c "cec $dump_base_dir/rewrite.eqn $dump_base_dir/ori.eqn";
    fi

    echo "================== Finish rewrite with $num_partitions partitions =================="
done


# Step 6: 进行等价性验证
$abc_exe -c "cec $dump_base_dir/rewrite.eqn $dump_base_dir/ori.eqn";

# Step 7: 进行优化和技术映射（包含改写前、改写后，采用统一的优化方法）
# 并行进行优化, 并将每个日志写入到对应的子目录中
echo "================== 开始最终的并行综合与评估 =================="

# 1. 在后台运行原始电路的综合，并将日志保存到 ori_synthesis.log
echo "正在对原始电路 ($target_eqn_file) 进行综合... 日志将写入 $dump_base_dir/ori_synthesis.log"
(
    $abc_exe -c "read_scl ${lib_file}; 
                 read_eqn $target_eqn_file; 
                 if -K 6 -g -C 8;
                 st;dch;map; 
                 st;dch;map;
                 st;dch;map;
                 st;dch;map;
                 topo; upsize; dnsize; stime;"
) > $dump_base_dir/ori_synthesis.log 2>&1 &

# 2. 在后台运行改写后电路的综合，并将日志保存到 rewrite_synthesis.log
num_partitions_list_len=${#num_partitions_list[@]}
rewrite_netlist="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis/rewrite_round_${num_partitions_list_len}/subgraph_0/extraction-gym/rewrite_result.v"
rewrite_eqn="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis/rewrite_round_${num_partitions_list_len}/subgraph_0/extraction-gym/rewrite_result.eqn"
echo "正在对改写后电路 ($dump_base_dir/rewrite.eqn) 进行综合... 日志将写入 $dump_base_dir/rewrite_synthesis.log"
(
    # $abc_exe -c "read_scl ${lib_file}; 
    #              read_eqn $dump_base_dir/rewrite.eqn; 
    #              st;dch;map; 
    #              topo; upsize; dnsize; stime;"
    $abc_exe -c "read_scl ${lib_file}; 
                 read -m $rewrite_netlist; 
                 topo; stime;"
) > $dump_base_dir/rewrite_synthesis.log 2>&1 &

# 3. 等待上面两个后台任务全部完成
echo "等待并行综合完成..."
wait

echo "================== 并行综合完成 =================="

echo "================== 开始DC再综合 =================="
# 修改rewrite_netlist中的 \/dev/shm/ 为 test, 并存储到：/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/tmp/*（例如：EPFL/multiplier下）
benchmark_prefix=$(basename "$target_eqn_file" .eqn) 
dc_work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/tmp/EPFL/${benchmark_prefix}"
dc_resyn_script="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/script/from_sog/dc_resyn.tcl"
mkdir -p ${dc_work_dir}/
rewrite_netlist_content=$(cat "$rewrite_netlist" | sed 's/\/dev\/shm\//test/g')
echo "$rewrite_netlist_content" > ${dc_work_dir}/rewrite_result.v
cp "$dump_base_dir/rewrite.eqn" ${dc_work_dir}/rewrite_result.eqn

# 调用容器运行dc，对rewrite_netlis进行再综合输出dc网表
dc_netlist_path="${dc_work_dir}/dc_resyn_out.v"
custom_args="set rtl_list ${dc_work_dir}/rewrite_result.v; 
             set dump_netlist_path $dc_netlist_path; 
             set top_module test;"
docker exec dc_data1 bash -c "dc_shell -f ${dc_resyn_script} -x \"${custom_args}\"" > ${dc_work_dir}/dc_resyn.log 2>&1
$abc_exe -c "read_scl ${lib_file}; 
             read -m $dc_netlist_path; 
             topo; stime;
             st; write_eqn ${dc_work_dir}/dc_resyn_out.eqn" > $dump_base_dir/dc_resyn_dc_mapping.log 2>&1

$abc_exe -c "read_scl ${lib_file}; 
             read_eqn ${dc_work_dir}/dc_resyn_out.eqn; 
             st; dch; map; 
             topo; upsize; dnsize; stime;" > $dump_base_dir/dc_resyn_abc_mapping.log 2>&1          
echo "================== DC再综合完成 =================="


# 4. 提取并显示关键结果（例如延时和面积），同时把下面的结果保存到一个总结文件中
summary_file="$dc_work_dir/synthesis_summary.log"
rm -f $summary_file
touch $summary_file
echo "================== 综合结果总结 =================="    | tee $summary_file
echo "原始电路综合结果:"                                      | tee -a $summary_file
grep -E 'Delay|Area' $dump_base_dir/ori_synthesis.log       | tee -a $summary_file
echo "--------------------------------------------------"   | tee -a $summary_file
echo "改写后电路综合结果:"                                    | tee -a $summary_file
grep -E 'Delay|Area' $dump_base_dir/rewrite_synthesis.log   | tee -a $summary_file
echo "--------------------------------------------------"   | tee -a $summary_file
echo "DC再综合电路综合结果:"                                  | tee -a $summary_file
grep -E 'Delay|Area' $dump_base_dir/dc_resyn_dc_mapping.log  | tee -a $summary_file
echo "--------------------------------------------------"    | tee -a $summary_file
echo "DC再综合，abc mapping综合结果:"                         | tee -a $summary_file
grep -E 'Delay|Area' $dump_base_dir/dc_resyn_abc_mapping.log | tee -a $summary_file