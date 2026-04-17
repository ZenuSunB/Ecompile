global auto_path

# --------------------------------------------------------------------------
# 读取外部传入参数
# --------------------------------------------------------------------------
set rtl_list         $::env(rtl_list)
set top_module       $::env(top_module)
set dump_netlist_path $::env(dump_netlist_path)
set dump_qor_path     $::env(dump_qor_path)

# --------------------------------------------------------------------------
# 加载工艺库
# --------------------------------------------------------------------------
set PDK_PATH "$::env(PDK_PATH)"
if {![info exists ::env(PDK_PATH)]} {
    set PDK_PATH "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/pdk/asap7sc7p5t_full"
}
set_app_var search_path [list . $PDK_PATH]

set my_db_files [glob $PDK_PATH/*_RVT_*.db]
if {[llength $my_db_files] == 0} {
    echo "Error: No RVT db files found in $PDK_PATH"
    exit
} else {
    echo "Loading RVT libraries: $my_db_files"
}

set_app_var target_library $my_db_files
set_app_var link_library [concat "*" $my_db_files]

# --------------------------------------------------------------------------
# Dont use
# --------------------------------------------------------------------------
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/FAx1_ASAP7_75t_R
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/HAxp5_ASAP7_75t_R
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/TIEHIx1_ASAP7_75t_R
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm/TIELOx1_ASAP7_75t_R

# --------------------------------------------------------------------------
# 读设计
# --------------------------------------------------------------------------
set_host_options -max_cores 1
set_app_var verilogout_no_tri true

analyze -f verilog $rtl_list
elaborate $top_module
link
uniquify

# 组合逻辑 delay 优化目标
# set_max_delay 0 -from [all_inputs] -to [all_outputs]
set_max_area 0.0
set_input_delay 0 [all_inputs]
set_output_delay 0 [all_outputs]
set_load 0 [all_outputs]
# --------------------------------------------------------------------------
# 编译优化
# --------------------------------------------------------------------------
compile

# --------------------------------------------------------------------------
# 报告
# --------------------------------------------------------------------------
set_max_delay 0 -from [all_inputs] -to [all_outputs]
report_qor > $dump_qor_path
# --------------------------------------------------------------------------
# 导出结果
# --------------------------------------------------------------------------
write -hierarchy -format verilog -output $dump_netlist_path
exit