yosys> read_liberty -overwrite -setattr liberty_cell -lib /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_AO_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -unit_delay -wb -ignore_miss_func -ignore_buses /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_AO_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -lib /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_INVBUF_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -unit_delay -wb -ignore_miss_func -ignore_buses /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_INVBUF_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -lib /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_OA_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -unit_delay -wb -ignore_miss_func -ignore_buses /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_OA_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -lib /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SEQ_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -unit_delay -wb -ignore_miss_func -ignore_buses /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SEQ_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -lib /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SIMPLE_RVT_TT_nldm.lib
yosys> read_liberty -overwrite -setattr liberty_cell -unit_delay -wb -ignore_miss_func -ignore_buses /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SIMPLE_RVT_TT_nldm.lib
yosys> read_verilog -noblackbox -sv inputs/b01.v
yosys> chparam -list b01
yosys> hierarchy -top b01
yosys> scratchpad -set flatten.separator /
yosys> synth -flatten -extra-map /root/.venv/lib/python3.8/site-packages/siliconcompiler/tools/yosys/techmaps/lcu_kogge_stone.v -top b01 -run begin:fine
yosys> hierarchy -check -top b01
yosys> proc
yosys> proc_clean
yosys> proc_rmdead
yosys> proc_prune
yosys> proc_init
yosys> proc_arst
yosys> proc_rom
yosys> proc_mux
yosys> proc_dlatch
yosys> proc_dff
yosys> proc_memwr
yosys> proc_clean
yosys> opt_expr -keepdc
yosys> flatten
yosys> opt_expr
yosys> opt_clean
yosys> check
yosys> opt -nodffe -nosdff
yosys> opt_expr
yosys> opt_merge -nomux
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff -nodffe -nosdff
yosys> opt_clean
yosys> opt_expr
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff -nodffe -nosdff
yosys> opt_clean
yosys> opt_expr
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff -nodffe -nosdff
yosys> opt_clean
yosys> opt_expr
yosys> fsm
yosys> fsm_detect
yosys> fsm_extract
yosys> fsm_opt
yosys> opt_clean
yosys> fsm_opt
yosys> fsm_recode
yosys> fsm_info
yosys> fsm_map
yosys> opt
yosys> opt_expr
yosys> opt_merge -nomux
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean
yosys> opt_expr
yosys> wreduce
yosys> peepopt
yosys> opt_clean
yosys> alumacc
yosys> share
yosys> opt
yosys> opt_expr
yosys> opt_merge -nomux
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean
yosys> opt_expr
yosys> memory -nomap
yosys> opt_mem
yosys> opt_mem_priority
yosys> opt_mem_feedback
yosys> memory_bmux2rom
yosys> memory_dff
yosys> opt_clean
yosys> memory_share
yosys> opt_mem_widen
yosys> opt_clean
yosys> memory_collect
yosys> opt_clean
yosys> synth -flatten -extra-map /root/.venv/lib/python3.8/site-packages/siliconcompiler/tools/yosys/techmaps/lcu_kogge_stone.v -top b01 -run fine:check
yosys> opt -fast -full
yosys> opt_expr -full
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean
yosys> memory_map
yosys> opt -full
yosys> opt_expr -full
yosys> opt_merge -nomux
yosys> opt_muxtree
yosys> opt_reduce -full
yosys> opt_merge
yosys> opt_share
yosys> opt_dff
yosys> opt_clean
yosys> opt_expr -full
yosys> opt_muxtree
yosys> opt_reduce -full
yosys> opt_merge
yosys> opt_share
yosys> opt_dff
yosys> opt_clean
yosys> opt_expr -full
yosys> opt_muxtree
yosys> opt_reduce -full
yosys> opt_merge
yosys> opt_share
yosys> opt_dff
yosys> opt_clean
yosys> opt_expr -full
yosys> techmap -map +/techmap.v -map /root/.venv/lib/python3.8/site-packages/siliconcompiler/tools/yosys/techmaps/lcu_kogge_stone.v
yosys> opt -fast
yosys> opt_expr
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean
yosys> abc -fast
yosys> opt -fast
yosys> opt_expr
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean
yosys> delete */t:$print
yosys> chformal -remove
yosys> hierarchy -top b01
yosys> opt -purge
yosys> opt_expr
yosys> opt_merge -nomux
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean -purge
yosys> opt_expr
yosys> extract_fa
yosys> techmap -map /root/.sc/cache/lambdapdk-v0.1.55/lambdapdk/asap7/libs/asap7sc7p5t_rvt/techmap/yosys/cells_adders.v
yosys> techmap
yosys> opt -fast -purge
yosys> opt_expr
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean -purge
yosys> techmap -map /root/.sc/cache/lambdapdk-v0.1.55/lambdapdk/asap7/libs/asap7sc7p5t_rvt/techmap/yosys/cells_latch.v
yosys> techmap
yosys> opt -fast -purge
yosys> opt_expr
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean -purge
yosys> rename -wire
yosys> dfflibmap -dont_use *x1p*_ASAP7* -dont_use *xp*_ASAP7* -dont_use SDF* -dont_use ICG* -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_AO_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_INVBUF_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_OA_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SEQ_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SIMPLE_RVT_TT_nldm.lib
yosys> dfflegalize -cell $_DFF_N_ 01 -cell $_DFF_P_ 01 -cell $_DFFSR_PNN_ 01 t:$_DFF* t:$_SDFF*
yosys> techmap
yosys> opt -purge
yosys> opt_expr
yosys> opt_merge -nomux
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean -purge
yosys> opt_expr
yosys> opt_muxtree
yosys> opt_reduce
yosys> opt_merge
yosys> opt_dff
yosys> opt_clean -purge
yosys> opt_expr
yosys> abc -D 140 -constr /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_abc.constraints -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_AO_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_INVBUF_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_OA_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SEQ_RVT_TT_nldm.lib -liberty /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/tight_build_final/b01/job0/syn/0/inputs/sc_logic_asap7sc7p5t_rvt_asap7sc7p5t_SIMPLE_RVT_TT_nldm.lib -dont_use *x1p*_ASAP7* -dont_use *xp*_ASAP7* -dont_use SDF* -dont_use ICG*
yosys> clean -purge
yosys> setundef -zero
yosys> splitnets
yosys> clean -purge
yosys> hilomap -singleton -locell TIELOx1_ASAP7_75t_R L -hicell TIEHIx1_ASAP7_75t_R H
yosys> insbuf -buf BUFx2_ASAP7_75t_R A Y
yosys> clean -purge
yosys> echo off
yosys> write_verilog -noexpr -nohex -nodec outputs/b01.vg
yosys> clean_zerowidth
yosys> write_json outputs/b01.netlist.json
