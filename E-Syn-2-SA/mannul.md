
/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/EPFL_multiplier.v
topo
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test/test.eqn
stime
sample_critical_paths_with_anchors -N 10 -A 10 -v /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test
cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test/test.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test/pure_sop_network.eqn


/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/EPFL_multiplier.v
topo
write_sop_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/test_work/sop.eqn
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/test_work/eqn.eqn
cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/test_work/sop.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/test_work/eqn.eqn


multiplier
div

/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl

read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/best.v
topo; stime -p; 
extract_slow_window_netlist -v -W 500 -D 8 -o /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs 

read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.v
topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.csv
topo; stime

st; read_constr -n /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.cons

map;
topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.csv
topo; stime

buffer; upsize; dnsize;
topo; stime -s /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.csv  -p
topo; stime
write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.v

read_merged_netlists /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_0.v /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/subgraphs/subgraph_1.v
topo; stime -p


topo; unbuffer; buffer; upsize; dnsize; stime


&get -n; &dch; &nf; &put; 
