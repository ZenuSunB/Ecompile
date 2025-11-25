readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"  
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"
target="EPFL/square.eqn"

# abc -c "read_scl ${LIB_FILE};read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/${target}; strash; if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize; stime; ps; st; write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn;"

abc -c "read_scl ${LIB_FILE};read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/${target}; st; dch; map; st; write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn;"

abc -c "read_scl ${LIB_FILE};read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/${target}; strash; if -K 6 -g -C 8; st; dch; map;st; dch; map; st; dch; map; st; write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn; st; dch; map; topo; upsize; dnsize; stime; ps;"

# abc -c "read_scl ${LIB_FILE};read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/${target}; st; write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn; st; dch; map; topo; upsize; dnsize; stime; ps;"

# cp /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn

/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite --input /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn  --saturate-times 50 --work-dir /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite --topo-method depth_width --extract-mode fastest-greedy-delay --outer-iterations 10 --ref-eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ref.eqn --node-limit-ratio 5

# fastest-greedy-delay faster-bottom-up random-sim-ann-based-faster-bottom-up-fast-par
abc -c "read_scl ${LIB_FILE}; read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/best.v; stime; ps"

abc -c "cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/best.eqn"
