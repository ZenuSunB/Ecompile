global auto_path
lappend auto_path /usr/local/lib/tcllib1.20
source /data1/home/sunbin/workspace/constrain_sensor/script/utils/utils.tcl
package require json::write

set_app_var search_path [list \
    . \
    /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t \
]

set_app_var target_library [list \
    asap7sc7p5t_OA_RVT_TT_nldm_211120.db \
    asap7sc7p5t_INVBUF_RVT_TT_nldm_211120.db \
    asap7sc7p5t_SEQ_RVT_TT_nldm_220123.db \
    asap7sc7p5t_SIMPLE_RVT_TT_nldm_211120.db \
    asap7sc7p5t_AO_RVT_TT_nldm_211120.db \
]

set_app_var link_library $target_library; 
set_dont_use asap7sc7p5t_SIMPLE_RVT_TT_nldm_211120/*x1p*; 
set_dont_use asap7sc7p5t_OA_RVT_TT_nldm_211120/*xp*_ASAP7*; 
set_dont_use asap7sc7p5t_INVBUF_RVT_TT_nldm_211120/*xp*_ASAP7*; 
set_dont_use asap7sc7p5t_AO_RVT_TT_nldm_211120/*xp*_ASAP7*; 
set_dont_use asap7sc7p5t_SEQ_RVT_TT_nldm_220123/SDF*; 
set_dont_use asap7sc7p5t_SEQ_RVT_TT_nldm_220123/ICG*; 

set_host_options -max_cores 16
set_app_var verilogout_no_tri true

analyze -f verilog $rtl_list
elaborate $top_module
link

set base_clk_period_file_path "$dump_dir/clk_ratio_base/worst_path_info.json"
set base_clk_period -1.0
set clk_ratio_list [list base 1.0 0.8 0.5 0.2]
# /* -------------------------------------------------------------------------- */
# /*                               综合                                         */
# /* -------------------------------------------------------------------------- */
foreach clk_ratio $clk_ratio_list {
    set dump_dir_ratio "${dump_dir}/clk_ratio_${clk_ratio}"
    if { ![file isdirectory $dump_dir_ratio] } {
        file mkdir $dump_dir_ratio
    }
    reset_design
    set_flatten true -effort high
    ungroup -all -flatten
    #--------------------SDC define begin--------------------
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        # 从 base_clk_period_file_path 读取 base_clk_period
        # 读取 min_clock_period_ps 作为 base_clk_period
        set file_id [open $base_clk_period_file_path r]
        set file_content [read $file_id]
        close $file_id
        # 使用正则匹配从file_content中提取 "min_clock_period_ps" : "740.0" 中的数值
        # if {[regexp {Total rise capacitance:\s+([0-9.]+) pF.*Total fall capacitance:\s+([0-9.]+) pF} $rpt_tmp match riseCap fallCap]}
        if {[regexp {\"min_clock_period_ps\"\s*:\s*\"([0-9.]+)\"} $file_content match base_clk_period] } {
            set base_clk_period [expr {$base_clk_period}]
        } else {
            puts "Warning: min_clock_period_ps not found in $base_clk_period_file_path."
            exit
        }
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
    if { [info exists clks] && [llength $clks] > 0 && [info exists clk_period] } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i"
            create_clock -name $clock_name -period $clk_period $clk_port
            incr i
        }
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'clk_period' is undefined."
    }
    report_clocks
    #--------------------SDC define endin--------------------
    compile -ungroup_all
    change_names -rules verilog -hier
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    generate_timing_json_batch "$dump_dir_ratio"
}
exit