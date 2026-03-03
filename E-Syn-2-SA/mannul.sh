
target="adder"

command="read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl; \
        read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/best.v; \
        buffer; upsize; dnsize; \
        echo ===========================================ori_full_stime begin======================================================; \
        topo; stime -p; \
        write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/best.v; \
        echo ===========================================ori_full_stime endin======================================================; \
        extract_slow_window_netlist -v -W 500 -D 6 -o /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs; \
        read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.v; \
        echo ===========================================ori_sub_stime begin======================================================; \
        topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.csv -p; \
        write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.ori_sub_stime.v; \
        echo ===========================================ori_sub_stime endin======================================================; \
        topo; stime; \
        st; read_constr -n /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.cons; \
        dch; map; \
        topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.csv; \
        topo; stime; \
        buffer; upsize; dnsize; \
        echo ===========================================rewrite_sub_stime begin======================================================; \
        topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.csv -p; \
        write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.rewrite_sub_stime.v; \
        echo ===========================================rewrite_sub_stime endin======================================================; \
        topo; stime; \
        echo ===========================================merge_stime begin======================================================; \
        read_merged_netlists /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.rewrite_sub_stime.v /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_1.v; \
        topo; stime -p; \
        write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/merged.v; \
        echo ===========================================merge_stime endin======================================================; \
        read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.rewrite_sub_stime.v; \
        unbuffer; buffer; upsize -p /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.csv; dnsize -p /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.csv; \
        echo ===========================================rewrite_V2_sub_stime begin======================================================; \
        topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.csv; \
        write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.rewrite_sub_V2_stime.v; \
        echo ===========================================rewrite_V2_sub_stime endin======================================================; \
        topo; stime; \
        echo ===========================================merge_V2_stime begin======================================================; \
        read_merged_netlists /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_0.rewrite_sub_V2_stime.v /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/subgraphs/subgraph_1.v; \
        topo; stime -p; \
        write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/${target}/merged_V2.v; \
        echo ===========================================merge_V2_stime endin======================================================; \
        echo ===========================================final_stime begin======================================================; \
        "

abc -c "$command" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/mannul.ans


# Worst delay increment cell: n450 (delay increment = 41.30 ps, score = 82.81)
#   Arrival Time: 58.07 ps
#   Departure Time: 243.68 ps


# Worst delay increment cell: n499 (delay increment = 27.06 ps, score = 50.32)
#   Arrival Time: 48.66 ps
#   Departure Time: 238.39 ps



read_library /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean_S50G20.genlib
read_super /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean_S50G20.super
read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.eqn
strash; read_constr -n /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.cons; dch; map
write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/test_tset.v
read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/test_tset.v
topo; buffer; 
upsize -p /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.csv; 
dnsize -p /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.csv
stime; 
stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.csv; 

super -T 300 -I 5 -L 2 -N 200000 -D 150 -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean_S50G20.genlib




read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/asap7/EPFL_adder.eqn
st; dch; map -D 0.0


read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/asap7/EPFL_multiplier.eqn; st; fraig_store
if -K 6 -g -C 8; st; fraig_store
resyn2; fraig_store

fraig_restore
print_stats

write_choice_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/asap7/EPFL_multiplier_ch.eqn

cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/asap7/EPFL_multiplier.eqn

write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/asap7/EPFL_multiplier_ch.eqn