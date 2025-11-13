global auto_path
lappend auto_path /usr/local/lib/tcllib1.20
source /data1/home/sunbin/workspace/constrain_sensor/script/utils/utils.tcl
package require json::write
# /* -------------------------------------------------------------------------- */
# /*                                    加载工艺库                               */
# /* -------------------------------------------------------------------------- */
set_app_var search_path [list \
    . \
    /data1/home/sunbin/workspace/constrain_sensor/baseline2/pdk_data \
    /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t \
]
set_app_var target_library [list \
    asap7sc7p5t_OA_RVT_TT_nldm_211120.db \
    asap7sc7p5t_INVBUF_RVT_TT_nldm_211120.db \
    asap7sc7p5t_SEQ_RVT_TT_nldm_220123.db \
    asap7sc7p5t_SIMPLE_RVT_TT_nldm_211120.db \
    asap7sc7p5t_AO_RVT_TT_nldm_211120.db \
]
set_app_var link_library [list \
    NangateOpenCellLibrary.db \
    asap7sc7p5t_OA_RVT_TT_nldm_211120.db \
    asap7sc7p5t_INVBUF_RVT_TT_nldm_211120.db \
    asap7sc7p5t_SEQ_RVT_TT_nldm_220123.db \
    asap7sc7p5t_SIMPLE_RVT_TT_nldm_211120.db \
    asap7sc7p5t_AO_RVT_TT_nldm_211120.db \
]
# /* -------------------------------------------------------------------------- */
# /*                                   读取sog网表                               */
# /* -------------------------------------------------------------------------- */
set_host_options -max_cores 4
set_app_var verilogout_no_tri true
analyze -f verilog $rtl_list
elaborate $top_module
link
set log_content ""
set clk_ratio_list [list base 1.0 0.8 0.5 0.2]
# write -hierarchy -format verilog -output "$dump_dir/$top_module.sogvg"
# all_outputs
# /* -------------------------------------------------------------------------- */
# /*                           设置基础约束                                      */
# /* -------------------------------------------------------------------------- */
if { [info exists clks] && [llength $clks] > 0 } {
    # 初始化时钟计数器
    set i 0
    # 遍历 clks 列表并创建时钟
    foreach clk_port $clks {
        set clock_name "clk$i"
        create_clock -name $clock_name -period 0.0 $clk_port
        incr i
    }
} else {
    puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
}
set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
set_load 2.308 [get_ports -filter {direction == out}]
# /* -------------------------------------------------------------------------- */
# /*                           插入观察点                                        */
# /* -------------------------------------------------------------------------- */
# insert_ob $ob_file_path
insert_ob_random 5 0.5
# all_outputs
write -hierarchy -format verilog -output "$dump_dir/$top_module.moreobsogvg"
# /* -------------------------------------------------------------------------- */
# /*                               综合                                         */
# /* -------------------------------------------------------------------------- */
foreach clk_ratio $clk_ratio_list {
    set dump_dir_ratio "${dump_dir}/moreob_clk_ratio_${clk_ratio}"
    file mkdir $dump_dir_ratio
    set log [compile_in $clk_ratio $clk_period $dump_dir_ratio $clks $top_module 1]
    set log_content "$log_content\n$log"
    set fp [open "$dump_dir/moreob_compile.log" w]
    puts $fp $log_content
    close $fp
}
exit