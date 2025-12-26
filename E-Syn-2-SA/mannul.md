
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

