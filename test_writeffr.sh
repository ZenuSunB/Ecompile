abc_exe="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/abc"
target_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS85/c432.eqn"
rewrite_eqn_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ffr/rewrite.eqn"
dump_base_dir="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/ffr"
ffr_root_id=175

$abc_exe -c "read_eqn $target_eqn_file; st; write_eqn $dump_base_dir/ori.eqn; replace_with_eqn $dump_base_dir/${ffr_root_id}.eqn $dump_base_dir/${ffr_root_id}_interface.json; write_eqn $rewrite_eqn_file";

$abc_exe -c "cec $dump_base_dir/ori.eqn $rewrite_eqn_file";