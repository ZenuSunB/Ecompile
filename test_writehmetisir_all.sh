#!/bin/bash

# --- 1. 配置 ---
# (请确保所有路径都是正确的)

# 可执行文件路径
abc_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
shmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/shmetis"
# hmetis_exe 未在你的脚本中使用，但保留在此
# hmetis_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/hmetis-1.5-linux/hmetis"

# 目录路径
source_circuit_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/"
# 使用一个新的临时目录，避免和你手动的 tmp 目录冲突
main_dump_base="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/hmetis_test_suite"
failure_archive_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/back"

# --- 2. 测试参数 ---

min_partition_size=100
start_partitions=2
end_partitions=400

# !! 在此设置你希望的并行作业数量
NUM_PARALLEL_JOBS=32

# --- 3. 设置环境 ---
mkdir -p $main_dump_base
mkdir -p $failure_archive_dir

# 主日志文件
master_log_file="${failure_archive_dir}/test_summary.log"
echo "--- 启动集成测试: $(date) ---" > $master_log_file
echo "并行作业数: $NUM_PARALLEL_JOBS" >> $master_log_file
echo "测试分区范围: $start_partitions 到 $end_partitions" >> $master_log_file
echo "失败归档目录: $failure_archive_dir" >> $master_log_file
echo "------------------------------------------------" >> $master_log_file


# --- 4. 核心测试函数 ---
# 此函数将为“一个电路”和“一个分区号”执行一次完整的测试
# 它被设计为可由 xargs 并行调用
run_single_test() {
    local target_eqn_file=$1
    local base_num_partitions=$2

    # 从环境变量中继承配置
    local abc_exe_path=$abc_exe
    local shmetis_exe_path=$shmetis_exe
    local dump_base_root=$main_dump_base
    local fail_dir=$failure_archive_dir
    local min_part_size=$min_partition_size

    # 为此特定测试创建一个唯一的临时目录
    local circuit_name=$(basename $target_eqn_file .eqn)
    # $$ 是当前进程ID，确保并行执行时目录唯一
    local test_id="${circuit_name}_p${base_num_partitions}_pid$$"
    local dump_base_dir="$dump_base_root/$test_id"
    
    # --- !! 修正点 !! ---
    # 移除 local test_status=1
    # 设置新的 trap，它检查函数的退出状态码 $?
    # $dump_base_dir 会在设置时被立即替换为其实际路径
    # \$? 会在 trap 执行时才被评估
    trap "exit_status=\$?; [ \$exit_status -eq 0 ] && rm -rf $dump_base_dir" EXIT
    # -------------------

    # --- 步骤 0: 计算实际分区数 (来自你的原始脚本) ---
    local num_ori_eqn_lines=$(wc -l < $target_eqn_file)
    local min_num_partitions=$(( num_ori_eqn_lines / min_part_size ))

    if [ $min_num_partitions -lt 2 ]; then
        min_num_partitions=2
    fi

    local num_partitions=$base_num_partitions
    if [ $min_num_partitions -lt $num_partitions ]; then
        num_partitions=$min_num_partitions
    fi

    # 如果计算出的分区数 < 2 (例如，电路太小)，则跳过
    if [ $num_partitions -lt 2 ]; then
         echo "[SKIP] $circuit_name (请求p=$base_num_partitions): 电路太小。 (计算p=$num_partitions)"
         return 0 # 退出状态码 0 (成功)，trap 会清理
    fi

    # --- 步骤 1: 清理并创建目录 ---
    mkdir -p $dump_base_dir/sub_eqns

    # --- 步骤 2-5: 执行ABC和hmetis (所有输出重定向到日志) ---
    
    # 步骤 2: 生成超图
    $abc_exe_path -c "read_eqn $target_eqn_file; st; write_eqn $dump_base_dir/ori.eqn; write_hmetis_ir $dump_base_dir/ori.hgr; " &> "$dump_base_dir/log_abc_step2.txt"

    # 步骤 3: 运行hmetis
    $shmetis_exe_path $dump_base_dir/ori.hgr $num_partitions 5 &> "$dump_base_dir/log_hmetis_step3.txt"

    # 步骤 4: 根据划分生成子电路
    $abc_exe_path -c "read_eqn $target_eqn_file; st; read_hmetis_part $dump_base_dir/ori.hgr.part.$num_partitions $dump_base_dir/sub_eqns; " &> "$dump_base_dir/log_abc_step4.txt"

    # 步骤 4.1: 根据优化子电路
    for (( i=0; i<$num_partitions; i++ )); do
        sub_eqn_file="$dump_base_dir/sub_eqns/subgraph_${i}.eqn"
        sub_opt_eqn_file="$dump_base_dir/sub_eqns/subgraph_${i}_opt.eqn"
        # $abc_exe -c "read_eqn $sub_eqn_file; st; balance; rewrite; write_eqn $sub_opt_eqn_file;" 
        # $abc_exe -c "read_eqn $sub_eqn_file; st; rewrite; resub; write_eqn $sub_eqn_file;" 
        $abc_exe -c "read_eqn $sub_eqn_file; resyn2; write_eqn $sub_opt_eqn_file;" &> "$dump_base_dir/log_abc_step4.1_${i}.txt" 
        # $abc_exe -c "read_eqn $sub_eqn_file; st; resub; write_eqn $sub_eqn_file;" 
        mv $sub_opt_eqn_file $sub_eqn_file
    done

    # 步骤 5: 合并子电路
    $abc_exe_path -c "read_hmetis_eqns $num_partitions $dump_base_dir/sub_eqns; st ; write_eqn $dump_base_dir/ori_rewritten.eqn; " &> "$dump_base_dir/log_abc_step5.txt"

    # --- 步骤 6: 等价性验证 (关键步骤) ---
    local cec_log="$dump_base_dir/log_cec_step6.txt"
    $abc_exe_path -c "cec $dump_base_dir/ori.eqn $dump_base_dir/ori_rewritten.eqn" &> $cec_log

    # --- 7. 结果验证 ---
    if grep -q "Networks are equivalent" $cec_log; then
        echo "[PASS] $circuit_name (p=$num_partitions)"
        return 0 # 退出状态码 0 (成功)，trap 会清理
    else
        echo "[FAIL] $circuit_name (p=$num_partitions) - CEC 失败。"
        
        # 失败: 将整个临时目录移动到失败归档区
        local failure_path="$fail_dir/${circuit_name}/p_${num_partitions}"
        mkdir -p $(dirname $failure_path) # 创建父目录
        mv $dump_base_dir $failure_path    # 移动文件夹
        echo "       -> 失败结果已归档到 $failure_path"
        return 1 # 退出状态码 1 (失败)，trap 不会清理
    fi
}

# 导出函数和变量，以便 xargs 启动的新 shell 实例可以访问它们
export -f run_single_test
export abc_exe shmetis_exe main_dump_base failure_archive_dir min_partition_size

# --- 5. 主执行循环 ---
echo "正在从 $source_circuit_dir 查找所有 *.eqn 文件..."
echo "开始并行测试... (日志将输出到 $master_log_file)"

# 1. find: 递归查找所有 .eqn 文件，并用 \0 分隔 (处理带空格的文件名)
# 2. while read: 逐个读取文件
# 3. for p in ...: 为每个文件生成 2-50 的分区号
# 4. printf: 将 "文件路径" 和 "分区号" 作为一对，用 \0 分隔
# 5. xargs -0 -n 2 -P: 
#    -0 (读取 \0 分隔的输入)
#    -n 2 (每次取 2 个参数)
#    -P $NUM_PARALLEL_JOBS (并行运行)
# 6. bash -c '...': 启动一个新 bash shell 来执行我们导出的函数

find "$source_circuit_dir" -name "*.eqn" -print0 | while IFS= read -r -d '' circuit_file; do
    for p in $(seq $start_partitions $end_partitions); do
        printf "%s\0%s\0" "$circuit_file" "$p"
    done
done | xargs -0 -n 2 -P $NUM_PARALLEL_JOBS bash -c 'run_single_test "$@"' _ >> $master_log_file 2>&1

# --- 6. 总结 ---
echo "------------------------------------------------" >> $master_log_file
echo "--- 测试运行完成: $(date) ---" >> $master_log_file
echo "--- 测试运行完成 ---"
echo "摘要日志已写入 $master_log_file"

fail_count=$(grep -c "\[FAIL\]" $master_log_file)
pass_count=$(grep -c "\[PASS\]" $master_log_file)
skip_count=$(grep -c "\[SKIP\]" $master_log_file)

echo "--- 总结 ---"
echo "通过: $pass_count"
echo "跳过: $skip_count"
echo "失败: $fail_count"

if [ $fail_count -gt 0 ]; then
    echo "测试失败。请检查 $failure_archive_dir 目录下的失败归档。"
    # 如果所有测试都通过（且没有跳过），清理临时工作目录
    if [ $pass_count -gt 0 ] && [ $skip_count -eq 0 ]; then
         rm -rf $main_dump_base
    fi
    exit 1
else
    echo "所有测试均通过。"
    # 清理临时工作目录
    rm -rf $main_dump_base
    exit 0
fi