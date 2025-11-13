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
set_host_options -max_cores 2
set_app_var verilogout_no_tri true
analyze -f verilog $rtl_list
elaborate $top_module
link
# /* -------------------------------------------------------------------------- */
# /*                                   设置基础约束                              */
# /* -------------------------------------------------------------------------- */
set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
set_load 2.308 [get_ports -filter {direction == out}]

# /* -------------------------------------------------------------------------- */
# /*                          首次综合，目标最好时序，设置时钟周期为0              */
# /* -------------------------------------------------------------------------- */
#  综合3遍，获得最大的面积：
set base_area 0.0
set base_clk_period 0.0
for { set r 0 } { $r < 3 } { incr r } {
    reset_design
    set_max_area 10000000.0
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
    compile -map_effort high -area_effort high -power_effort none -ungroup_all
    set current_base_area [get_area]
    if {$current_base_area > $base_area} {
        set base_area $current_base_area
        set tmp [get_min_clk_period $base_clk_period]
        set base_clk_period [expr {[lindex $tmp 0] + [lindex $tmp 1]}]
    }
}

set pareto_frontiers [dict create]
set area_ratio_list [list 1.20 1.10 1.00 0.98 0.96 0.94 0.92 0.90 0.88 0.86 0.84 0.82 0.80 0.78 0.76 0.74 0.72 0.70]
# set area_ratio_list [list 1.00 0.96 0.92 0.88 0.84 0.80 0.76 0.72]
set log_contents ""
proc is_pass_check {current_area target_area current_worst_slack} {
    set is_pass 1
    if { $current_area > $target_area } {
        puts "          (Faild) Area exceeds target, slack [expr {$target_area - $current_area}]"
        set is_pass 0
    }

    if { $current_worst_slack < 0 } {
        puts "          (Faild) Clock period exceeds target, slack : $current_worst_slack"
        set is_pass 0
    }
    return $is_pass
}
set total_counter 0
set max_fail_times 3
# -------------------------------------------------- 遍历area_ratio_list，针对每个面积收缩率寻找帕累托前沿
foreach area_ratio $area_ratio_list {
    set target_area [expr {$base_area * $area_ratio}]
    set dump_dir_ratio "${dump_dir}/area_${area_ratio}"
    file mkdir $dump_dir_ratio
    puts "Target area for ratio $area_ratio: $target_area"
    set log_contents "$log_contents\nTarget area for ratio $area_ratio: $target_area"
    # -------------------------------------------------- 二分搜索上下界
    if {[dict size $pareto_frontiers] > 0} {
        set low [expr {[lindex [dict get $pareto_frontiers [lindex $area_ratio_list [expr {$total_counter - 1}]]] 3] - 0.0}]
    } else {
        set low [expr {0.8 * $base_clk_period}]
    }
    set high [expr {1.5 * (1.0 + 0.05 * $total_counter) * $base_clk_period}]
    set real_clk_period 10000000.0
    set real_area 0.0
    set counter 0
    # -------------------------------------------------- 二分查找帕累托前沿
    while { [expr {$high - $low > 0.1}] } {
        reset_design
        set_max_area $target_area
        set mid [expr {($low + $high) / 2}]
        puts "      ($counter) Trying clock period: $mid"
        set log_contents "$log_contents\n      ($counter) Trying clock period: $mid"
        # -------------------------------------------------- 设置目标时钟频率
        if { [info exists clks] && [llength $clks] > 0 && [info exists mid] } {
            set i 0
            foreach clk_port $clks {
                set clock_name "clk$i"
                create_clock -name $clock_name -period $mid $clk_port
                incr i
            }
        } else {
            puts "      Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
        }
        # -------------------------------------------------- 综合
        compile -map_effort high -area_effort high -power_effort none -ungroup_all
        # -------------------------------------------------- 更新上下界
        set tmp [get_min_clk_period $mid]
        set current_min_clk_period [expr {[lindex $tmp 0] + [lindex $tmp 1]}]
        set current_worst_slack [lindex $tmp 1]
        set current_area [get_area]
        set is_pass [is_pass_check $current_area $target_area $current_worst_slack]
        # ---------------------------------------------------- increnmental 综合
        # if { $is_pass == 0 && [expr {$current_worst_slack > -5.0}] && [expr {$high - $low < 10}]} {
        #     for { set i 0 } { $i < 3 } { incr i } {
        #         compile -map_effort high -area_effort high -power_effort none -ungroup_all
        #         set tmp [get_min_clk_period $mid]
        #         set current_min_clk_period [expr {[lindex $tmp 0] + [lindex $tmp 1]}]
        #         set current_worst_slack [lindex $tmp 1]
        #         set current_area [get_area]
        #         set is_pass [is_pass_check $current_area $target_area $current_worst_slack]
        #         if { $is_pass == 1 } {
        #             break
        #         }
        #     }
        # }
        puts "      ($counter) Search Range: \[$low, $high\]"
        set log_contents "$log_contents\n      ($counter) Search Range: \[$low, $high\]"
        if { $is_pass == 1 } {
            if {$current_min_clk_period < $real_clk_period} {
                # -------------------------------------------------- 保存帕累托前沿网表数据
                set real_clk_period $current_min_clk_period
                set real_area $current_area
                write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
                generate_timing_json_batch "$dump_dir_ratio"
                report_area -nosplit > "$dump_dir_ratio/area.rpts"
                puts "      ($counter) New pareto frontier found: \[$real_area, $real_clk_period, $current_worst_slack\], target: \[$target_area, $mid\]"
                set log_contents "$log_contents\n      ($counter) New pareto frontier found: \[$real_area, $real_clk_period, $current_worst_slack\], target: \[$target_area, $mid\]"
            }
            if {[expr {$mid > $current_min_clk_period}]} {
                set high $current_min_clk_period
            } else {
                set high $mid
            }
        } else {
            set low $mid
            puts "      ($counter) Try failed: \[$current_area, $current_min_clk_period, $current_worst_slack\], target: \[$target_area, $mid\]"
            set log_contents "$log_contents\n      ($counter) Try failed: \[$current_area, $current_min_clk_period, $current_worst_slack\], target: \[$target_area, $mid\]"
        }
        incr counter
    }
    if {$real_area != 0.0 } {
        set max_fail_times 3
        puts "Area ratio $area_ratio, Area target $target_area, Real area $real_area, Real clock period $real_clk_period"
        set log_contents "$log_contents\nArea ratio $area_ratio, Area target $target_area, Real area $real_area, Real clock period $real_clk_period"
        set pareto_frontier_data [list $area_ratio $target_area $real_area $real_clk_period]

    } else {
        set max_fail_times [expr {$max_fail_times - 1}]
        puts "No valid solution found for area ratio $area_ratio with target area $target_area"
        set log_contents "$log_contents\nNo valid solution found for area ratio $area_ratio with target area $target_area"
        set pareto_frontier_data [dict get $pareto_frontiers [lindex $area_ratio_list [expr {$total_counter - 1}]]]
    }
    incr total_counter
    dict set pareto_frontiers $area_ratio $pareto_frontier_data
    set json_output [dict2json $pareto_frontiers]
    set fp [open "$dump_dir/pareto_frontiers.json" w]
    puts $fp $json_output
    close $fp

    if {$max_fail_times == 0} {
        puts "Max fail times reached, stopping optimization."
        set log_contents "$log_contents\nMax fail times reached, stopping optimization."
        set fp [open "$dump_dir/pareto.log" w]
        puts $fp $log_contents
        close $fp
        break
    }
    set fp [open "$dump_dir/pareto.log" w]
    puts $fp $log_contents
    close $fp
}
exit