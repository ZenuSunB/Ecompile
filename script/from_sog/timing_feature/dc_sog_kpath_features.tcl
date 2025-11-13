global auto_path
lappend auto_path /usr/local/lib/tcllib1.20
source /data1/home/sunbin/workspace/constrain_sensor/script/utils/utils.tcl
package require json::write

set_app_var search_path [list \
    . \
    /data1/home/sunbin/workspace/constrain_sensor/baseline2/pdk_data \
    /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t \
]

set_app_var target_library [list \
    NangateOpenCellLibrary.db
]

set_app_var link_library [list \
    NangateOpenCellLibrary.db \
    asap7sc7p5t_OA_RVT_TT_nldm_211120.db \
    asap7sc7p5t_INVBUF_RVT_TT_nldm_211120.db \
    asap7sc7p5t_SEQ_RVT_TT_nldm_220123.db \
    asap7sc7p5t_SIMPLE_RVT_TT_nldm_211120.db \
    asap7sc7p5t_AO_RVT_TT_nldm_211120.db \
]

set_host_options -max_cores 16
set_app_var verilogout_no_tri true

analyze -f verilog $rtl_list
elaborate $top_module
link
set base_clk_period $clk_period
set dump_dir "${dump_dir}/${top_module}/job0/timing/0/reports/"
#--------------------SDC define begin--------------------
set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
set_load 2.308 [get_ports -filter {direction == out}]
# /* -------------------------------------------------------------------------- */
# /*                          如果首次综合，设置时钟周期为10000000                 */
# /* -------------------------------------------------------------------------- */
set clk_period 10000.0
if { [info exists clks] && [llength $clks] > 0 } {
    # 初始化时钟计数器
    set i 0
    # 遍历 clks 列表并创建时钟
    foreach clk_port $clks {
        set clock_name "clk$i"
        create_clock -name $clock_name -period $clk_period $clk_port
        incr i
    }
} else {
    puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
}
#--------------------SDC define endin--------------------
generate_kpath_timing_json_batch "$dump_dir" 20
exit