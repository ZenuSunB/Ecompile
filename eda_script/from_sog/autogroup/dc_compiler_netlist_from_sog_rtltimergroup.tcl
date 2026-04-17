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
set increment_num 0
if {$increment_num == 0} {
    set increment_postfix ""
} else {
    set increment_postfix "_incr${increment_num}"
}
set_host_options -max_cores 4
set_app_var verilogout_no_tri true
analyze -f verilog $rtl_list
elaborate $top_module
link
write -hierarchy -format verilog -output "$dump_dir/$top_module.sogvg"
set log_content ""
set clk_ratio_list [list base 1.0 0.9 0.8 0.7 0.6 0.5 0.4 0.3 0.2 0.1 0.0]
# /* -------------------------------------------------------------------------- */
# /*           从naivegroup读取base_clk_period                                   */
# /* -------------------------------------------------------------------------- */
set base_clk_period 0.0
set pattern {clk_ratio: base, clk_period:.*?\n\s+real_clk_period: \[(\d+\.\d+)\s+(\d+\.\d+)}
set base_clk_file "$dump_dir/naivegroup.log"
if {![file exists $base_clk_file]} {
    puts "Error: File $base_clk_file does not exist."
    return 1
}
set file_content [open $base_clk_file r]
set content [read $file_content]
close $file_content
if {[regexp $pattern $content full_match num1 num2]} {
    set base_clk_period [expr {$num1 + $num2}]
    puts "Successfully extracted base_clk_period: $base_clk_period"
} else {
    puts "Error: Could not find the required pattern in the file."
}
# /* -------------------------------------------------------------------------- */
# /*                       遍历所有clk_ratio,进行综合                             */
# /* -------------------------------------------------------------------------- */
foreach clk_ratio $clk_ratio_list {
    # /* -------------------------------------------------------------------------- */
    # /*                          设置dump路径                                       */
    # /* -------------------------------------------------------------------------- */
    set dump_dir_ratio "${dump_dir}/rtltimergroup${increment_postfix}/rtltimergroup${increment_postfix}_clk_ratio_${clk_ratio}"
    file mkdir $dump_dir_ratio
    # /* -------------------------------------------------------------------------- */
    # /*           先设置rtltimergroup文件路径为naivegroup的综合结果                     */
    # /* -------------------------------------------------------------------------- */
    set rtltimergroup_file "$dump_dir/naivegroup/naivegroup_clk_ratio_0.0/all_endpoints_arrival_time.json"
    # /* -------------------------------------------------------------------------- */
    # /*                               综合                                         */
    # /* -------------------------------------------------------------------------- */
    set log [compile_in_smartgroup $clk_ratio $dump_dir_ratio $clks $top_module 1 $rtltimergroup_file $increment_num]
    # /* -------------------------------------------------------------------------- */
    # /*                          dump日志                                          */
    # /* -------------------------------------------------------------------------- */
    set log_content "$log_content\n$log"
    set fp [open "$dump_dir/rtltimergroup${increment_postfix}.log" w]
    puts $fp $log_content
    close $fp
}
exit


