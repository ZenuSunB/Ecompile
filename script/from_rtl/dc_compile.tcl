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

set_flatten true -effort high
ungroup -all -flatten

#--------------------SDC define begin--------------------
set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
set_load 2.308 [get_ports -filter {direction == out}]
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

if { [info exists is_compile_ultra] && $is_compile_ultra == 1 } {
    puts "compile_ultra"
    compile_ultra -timing_high_effort_script
} else {
    puts "compile"
    compile -ungroup_all
}

change_names -rules verilog -hier
write -hierarchy -format verilog -output "$dump_dir/$top_module.vg"

generate_timing_json_batch "$dump_dir"
report_area -nosplit >  "$dump_dir/area.rpts"
exit