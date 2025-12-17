target_suite=("EPFL")
target_eqn=("multiplier")
target_algo=("0" "1" "2")
# 并行执行，并将每个进程的日志写入/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/sc_works/log/
for suite in "${target_suite[@]}"; do
    for eqn in "${target_eqn[@]}"; do
        for algo in "${target_algo[@]}"; do
            python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/sc_works/run_sc.py $suite $eqn $algo > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/sc_works/log/log_${suite}_${eqn}_algo${algo}.txt 2>&1 &
        done
    done
done
wait