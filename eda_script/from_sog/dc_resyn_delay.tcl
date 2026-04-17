global auto_path

# /* -------------------------------------------------------------------------- */
# /* 加载工艺库                                 */
# /* -------------------------------------------------------------------------- */
set PDK_PATH "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/pdk/asap7sc7p5t_full"
set_app_var search_path [list . ${PDK_PATH}]
set my_db_files [glob ${PDK_PATH}/*_RVT_*.db]
if {[llength $my_db_files] == 0} {
    echo "Error: No RVT db files found in $PDK_PATH"
} else {
    echo "Loading RVT libraries: $my_db_files"
}

set_app_var target_library $my_db_files
set_app_var link_library [concat "*" $my_db_files]

# /* -------------------------------------------------------------------------- */
# /* 设置 Dont Use                                */
# /* -------------------------------------------------------------------------- */
# set_dont_use asap7sc7p5t_SIMPLE_LVT_TT_nldm/FAx1_ASAP7_75t_L
# set_dont_use asap7sc7p5t_SIMPLE_LVT_TT_nldm/HAxp5_ASAP7_75t_L
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/FAx1_ASAP7_75t_R
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/HAxp5_ASAP7_75t_R
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/TIELOx1_ASAP7_75t_R
# set_dont_use asap7sc7p5t_SIMPLE_SLVT_TT_nldm/FAx1_ASAP7_75t_SL
# set_dont_use asap7sc7p5t_SIMPLE_SLVT_TT_nldm/HAxp5_ASAP7_75t_SL

# /* -------------------------------------------------------------------------- */
# /*                                   读取sog网表                               */
# /* -------------------------------------------------------------------------- */
set_host_options -max_cores 1
set_app_var verilogout_no_tri true
analyze -f verilog $rtl_list
elaborate $top_module
link

# 设置优化目标为时序
set_max_delay 0 -from [all_inputs] -to [all_outputs]

compile
write -hierarchy -format verilog -output $dump_netlist_path
exit
