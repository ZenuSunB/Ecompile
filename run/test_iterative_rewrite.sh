readonly OLD_SCRIPT="if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;"  
readonly LIB_FILE="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl"


abc -c "read_scl ${LIB_FILE};read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/EPFL/multiplier.eqn; strash; if -K 6 -g -C 8; st; dch; map;st; dch; map;st; dch; map; strash; write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn"

RUST_BACKTRACE=1 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite --input /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn  --saturate-times 30 --work-dir /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite --topo-method depth_width --extract-mode faster-bottom-up --profile 

abc -c "read_scl ${LIB_FILE}; read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/best.v; stime; ps"

abc -c "cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ori.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/best.eqn"

