abc_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS85/c432.eqn"
rewrite_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/kcut/rewrite.eqn"
dump_base_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/kcut"
k=10
# usage: write_kcut_subgraph [-K <num>] [-h] <output_dir>
#                  extracts k-feasible cut subcircuits and exports to EQN
#         -K <num> : k value for k-feasible cuts (default = 4)
#         -h       : print the command usage
#         output_dir: directory to write subcircuit files

$abc_exe -c "read_eqn $target_eqn_file; st; write_eqn $dump_base_dir/ori.eqn; write_kcut_subgraph -K $k $dump_base_dir;";

# $abc_exe -c "cec $dump_base_dir/ori.eqn $rewrite_eqn_file";