 abc -c "read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl;read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/best.v;topo;stime -p" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/stime.log




read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/back/batch_synthesis/temp/EPFL_adder_abc_delay/output.v
write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test1.v
topo; 
unbuffer -i -v; buffer -S 20 -p;  buffer -S 20 -b -p -v; 
write /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test2.v
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test1.v
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test1.eqn
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test2.v
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test2.eqn
cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test1.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test2.eqn



cec失败


read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read_genlib /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.genlib
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/back/batch_synthesis/temp/EPFL_adder_abc_delay/output.v
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test1.eqn
topo
unbuffer -i 
buffer -b
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test2.eqn
cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test1.eqn write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test2.eqn