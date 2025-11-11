abc_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
hmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/hmetis"
shmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/shmetis"
lib_file="/data1/home/sunbin/workspace/E-Graph-Syn/E-Syn-2/asap7_clean.lib"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/test.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS89/s38584.eqn"
# target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ITC99/b18.eqn"
target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/multiplier.eqn"
rewrite_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis/rewrite.eqn"
dump_base_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis"

num_partitions=50
min_partition_size=100

# # Step 0: 获得target_eqn_file文件的行数, 将num_partitions设置为指定值和行数/min_partition_size中的较小值
num_ori_eqn_lines=$(wc -l < $target_eqn_file)
min_num_partitions=$(( num_ori_eqn_lines / min_partition_size ))
if [ $min_num_partitions -lt 2 ]; then
    min_num_partitions=2
fi
if [ $min_num_partitions -lt $num_partitions ]; then
    num_partitions=$min_num_partitions
fi
echo "Set number of partitions to $num_partitions"

# Step 1: 清理并创建必要的目录
rm -rf $dump_base_dir/*
mkdir -p $dump_base_dir/sub_eqns

# Step 2: 生成超图文件
$abc_exe -c "read_eqn $target_eqn_file; st; write_eqn $dump_base_dir/ori.eqn;";
$abc_exe -c "read_eqn $dump_base_dir/ori.eqn; st; write_eqn $dump_base_dir/ori.eqn; write_hmetis_ir $dump_base_dir/ori.hgr; ";

# Step 3: 运行hmetis进行划分
$shmetis_exe $dump_base_dir/ori.hgr $num_partitions 5

# Step 4: 根据划分结果生成子电路eqn文件
$abc_exe -c "read_eqn $dump_base_dir/ori.eqn; st; read_hmetis_part $dump_base_dir/ori.hgr.part.$num_partitions $dump_base_dir/sub_eqns; ";

# Step 4.1: 读取每个子电路，并使用EGG进行改写，再覆盖原eqn文件
# 并行进行优化
for (( i=0; i<$num_partitions; i++ )); do
    (
    sub_eqn_file="$dump_base_dir/sub_eqns/subgraph_${i}.eqn"
    sub_opt_eqn_file="$dump_base_dir/sub_eqns/subgraph_${i}_opt.eqn"
    # TODO
    $abc_exe -c "read_eqn $sub_eqn_file; resyn2; write_eqn $sub_opt_eqn_file;"
    mv $sub_opt_eqn_file $sub_eqn_file
    ) &
done
wait

# Step 5: 合并子电路eqn文件生成重写后的eqn文件
$abc_exe -c "read_hmetis_eqns $num_partitions $dump_base_dir/sub_eqns; st; write_eqn $dump_base_dir/ori_rewritten.eqn; ";  

# Step 6: 进行等价性验证
$abc_exe -c "cec $dump_base_dir/ori.eqn $dump_base_dir/ori_rewritten.eqn";

# Step 7: 进行优化和技术映射（包含改写前、改写后，采用统一的优化方法）
# TODO



