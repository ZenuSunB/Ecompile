abc_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
hmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/hmetis"
shmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/shmetis"
lib_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
rewrite_she="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/run_sa.sh"
# rewrite_config="50\ndelay\nrandom-sim-ann-based-faster-bottom-up-fast-par\n10\n0.8\n"
# rewrite_config="10\ndelay\nfaster-bottom-up\n10\n0.5\n"

rewrite_configs=("100\ndelay\nrandom-sim-ann-based-faster-bottom-up-fast-par\n40\n0.5\n" 
                 "50\ndelay\nrandom-sim-ann-based-faster-bottom-up-fast-par\n30\n0.6\n" 
                 "10\ndelay\nrandom-sim-ann-based-faster-bottom-up-fast-par\n20\n0.8\n")
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/test.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS89/s38584.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/adder.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/sin.eqn"
target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/adder.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ITC99/b18.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/multiplier.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/mem_ctrl.eqn"

dump_base_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis"

num_partitions_list=(10 5 1)
# num_partitions_list=(2 1)
# num_partitions_list=(1)
mkdir -p $dump_base_dir/sub_eqns
num_ori_eqn_lines=$(wc -l < $target_eqn_file)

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

for np in "${num_partitions_list[@]}"; do
    num_partitions=$np
    min_partition_size=50
    echo "================== Start rewrite with $num_partitions partitions =================="
    rewrite_config=${rewrite_configs[$((RANDOM % ${#rewrite_configs[@]}))]}
    echo -e "Using rewrite config:\n$rewrite_config"
    if [ $num_partitions -eq 1 ]; then
        # Step 1: 清理目录
        rm -rf $dump_base_dir/rewrite
        rm -rf $dump_base_dir/sub_eqns
        rm -rf $dump_base_dir/rewrite.hgr*
        # 直接进行改写
        rewrite_work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis/rewrite/full_circuit"
        opt_eqn_file=$rewrite_work_dir/extraction-gym/best_sa_result.eqn
        log_file="$rewrite_work_dir/rewrite_log_full.txt"  

        rm -rf $rewrite_work_dir
        mkdir -p $rewrite_work_dir
        echo -e "$rewrite_config" | bash  $rewrite_she $rewrite_work_dir $dump_base_dir/rewrite.eqn

        # 使用改写后的电路覆盖原电路
        mv $opt_eqn_file $dump_base_dir/rewrite.eqn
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
        rm -rf $dump_base_dir/rewrite
        rm -rf $dump_base_dir/sub_eqns
        rm -rf $dump_base_dir/rewrite.hgr*
        mkdir -p $dump_base_dir/sub_eqns
        # Step 2: 生成超图文件
        $abc_exe -c "read_eqn $dump_base_dir/rewrite.eqn; st; write_hmetis_ir $dump_base_dir/rewrite.hgr;";

        # Step 3: 运行hmetis进行划分
        $shmetis_exe $dump_base_dir/rewrite.hgr $num_partitions 5

        # Step 4: 根据划分结果生成子电路eqn文件
        $abc_exe -c "read_eqn $dump_base_dir/rewrite.eqn; st; read_hmetis_part $dump_base_dir/rewrite.hgr.part.$num_partitions $dump_base_dir/sub_eqns; ";

        # Step 4.1: 读取每个子电路，并使用EGG进行改写，再覆盖原eqn文件
        # 并行进行优化, 并将每个日志写入到对应的子目录中
        for (( i=0; i<$num_partitions; i++ )); do
            (
            sub_eqn_file="$dump_base_dir/sub_eqns/subgraph_${i}.eqn"
            rewrite_work_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis/rewrite/subgraph_${i}"
            sub_opt_eqn_file=$rewrite_work_dir/extraction-gym/best_sa_result.eqn
            log_file="$rewrite_work_dir/rewrite_log_${i}.txt"  

            rm -rf $rewrite_work_dir
            mkdir -p $rewrite_work_dir
            echo -e "$rewrite_config" | bash  $rewrite_she $rewrite_work_dir $sub_eqn_file > $log_file 2>&1
            mv $sub_opt_eqn_file $sub_eqn_file
            ) &
        done
        wait

        # Step 5: 合并子电路eqn文件生成重写后的eqn文件
        $abc_exe -c "read_hmetis_eqns $num_partitions $dump_base_dir/sub_eqns; st; write_eqn $dump_base_dir/rewrite_.eqn; ";  

        # Step 6: 使用rewrite_.eqn覆盖rewrite.eqn, 为下一轮改写做准备
        mv $dump_base_dir/rewrite_.eqn $dump_base_dir/rewrite.eqn

        # Step 7: 进行等价性验证
        # $abc_exe -c "cec $dump_base_dir/rewrite.eqn $dump_base_dir/ori.eqn";
    fi

    echo "================== Finish rewrite with $num_partitions partitions =================="
done


# Step 6: 进行等价性验证
$abc_exe -c "cec $dump_base_dir/rewrite.eqn $dump_base_dir/ori.eqn";

# Step 7: 进行优化和技术映射（包含改写前、改写后，采用统一的优化方法），
$abc_exe -c "read_scl ${lib_file}; 
             read_eqn $target_eqn_file; 
             if -K 6 -g -C 8;
             st;dch;map; 
             st;dch;map;
             st;dch;map;
             st;dch;map;
             topo; upsize; dnsize; stime;";

$abc_exe -c "read_scl ${lib_file}; 
             read_eqn $dump_base_dir/rewrite.eqn; 
             st;dch;map;
             topo; upsize; dnsize; stime;";
