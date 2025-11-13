###############################
# Reading SC Schema
###############################

source ./sc_manifest.tcl

##############################
# Schema Adapter
###############################

set sc_tool opensta
set sc_step [sc_cfg_get arg step]
set sc_index [sc_cfg_get arg index]
set sc_flow [sc_cfg_get option flow]
set sc_task [sc_cfg_get flowgraph $sc_flow $sc_step $sc_index task]

set sc_refdir [sc_cfg_tool_task_get refdir]

# Design
set sc_design [sc_top]

# APR Parameters
set sc_targetlibs [sc_get_asic_libraries logic]
set sc_mainlib [lindex $sc_targetlibs 0]
set sc_delaymodel [sc_cfg_get asic delaymodel]
set sc_timing_mode [lindex [sc_cfg_tool_task_get var timing_mode] 0]
set sc_scenarios []
foreach corner [dict keys [sc_cfg_get constraint timing]] {
    if { [sc_cfg_get constraint timing $corner mode] == $sc_timing_mode } {
        lappend sc_scenarios $corner
    }
}

###############################
# Optional
###############################

# MACROS
set sc_macrolibs [sc_get_asic_libraries macro]

###############################
# Source helper functions
###############################

source "$sc_refdir/sc_procs.tcl"

###############################
# Read Files
###############################

# Read Liberty
puts "Defining timing corners: $sc_scenarios"
define_corners {*}$sc_scenarios
foreach lib "$sc_targetlibs $sc_macrolibs" {
    #Liberty
    foreach corner $sc_scenarios {
        foreach libcorner [sc_cfg_get constraint timing $corner libcorner] {
            if { [sc_cfg_exists library $lib output $libcorner $sc_delaymodel] } {
                foreach lib_file [sc_cfg_get library $lib output $libcorner $sc_delaymodel] {
                    puts "Reading liberty file for ${corner} ($libcorner): ${lib_file}"
                    read_liberty -corner $corner $lib_file
                }
                break
            }
        }
    }
}

# Read Verilog
if { [file exists "inputs/${sc_design}.vg"] } {
    puts "Reading netlist verilog: inputs/${sc_design}.vg"
    read_verilog "inputs/${sc_design}.vg"
} else {
    foreach netlist [sc_cfg_get input netlist verilog] {
        puts "Reading netlist verilog: ${netlist}"
        read_verilog $netlist
    }
}
link_design $sc_design

# Read SDC (in order of priority)
# TODO: add logic for reading from ['constraint', ...] once we support MCMM
if { [file exists "inputs/${sc_design}.sdc"] } {
    # get from previous step
    puts "Reading SDC: inputs/${sc_design}.sdc"
    read_sdc "inputs/${sc_design}.sdc"
} elseif { [sc_cfg_exists input constraint sdc] } {
    foreach sdc [sc_cfg_get input constraint sdc] {
        # read step constraint if exists
        puts "Reading SDC: ${sdc}"
        read_sdc $sdc
    }

    set sdc_files []
    foreach corner $sc_scenarios {
        foreach sdc [sc_cfg_get constraint timing $corner file] {
            if { [lsearch -exact $sdc_files $sdc] == -1 } {
                # read step constraint if exists
                puts "Reading mode (${sc_timing_mode}) SDC: ${sdc}"
                lappend sdc_files $sdc
                read_sdc $sdc
            }
        }
    }
} else {
    # fall back on default auto generated constraints file
    set sdc "[sc_cfg_tool_task_get file opensta_generic_sdc]"
    puts "Reading SDC: ${sdc}"
    puts "Warning: Defaulting back to default SDC"
    read_sdc "${sdc}"
}

# Create path groups
if { [llength [sta::path_group_names]] == 0 } {
    sc_path_group -name in2out -from [all_inputs -no_clocks] -to [all_outputs]

    if {
        [llength [all_clocks]] == 1 ||
        [lindex [sc_cfg_tool_task_get var unique_path_groups_per_clock] 0] == "false"
    } {
        sc_path_group -name in2reg -from [all_inputs -no_clocks] -to [all_registers]
        sc_path_group -name reg2reg -from [all_registers] -to [all_registers]
        sc_path_group -name reg2out -from [all_registers] -to [all_outputs]
    } else {
        foreach clock [all_clocks] {
            set clk_name [get_property $clock name]
            sc_path_group -name in2reg.${clk_name} \
                -from [all_inputs -no_clocks] \
                -to [all_registers -clock $clock]
            sc_path_group -name reg2reg.${clk_name} \
                -from [all_registers -clock $clock] \
                -to [all_registers -clock $clock]
            sc_path_group -name reg2out.${clk_name} \
                -from [all_registers -clock $clock] \
                -to [all_outputs]
        }
    }
}

puts "Timing path groups: [sta::path_group_names]"

###############################

foreach corner $sc_scenarios {
    set pex_corner [sc_cfg_get constraint timing $corner pexcorner]

    set spef_file "inputs/${sc_design}.${pex_corner}.spef"
    if { [file exists $spef_file] } {
        puts "Reading SPEF ($corner): $spef_file"
        read_spef -corner $corner $spef_file
    }
}

foreach corner $sc_scenarios {
    set pex_corner [sc_cfg_get constraint timing $corner pexcorner]

    set input_sdf_file "inputs/${sc_design}.${pex_corner}.sdf"
    if { [file exists $input_sdf_file] } {
        puts "Reading SDF ($corner): $input_sdf_file"
        read_sdf -corner $corner $input_sdf_file
    }
}


# Usage: report_timing_paths <args>
# Example: report_timing_paths -from * -to * -group_path_count 2 -sort_by_slack 
proc report_timing_paths {args} {
    set path_ends [sta::find_timing_paths_cmd "find_timing_paths" args]
    set pathno 1
    foreach path_end $path_ends {
        set start_clock [get_property [get_property $path_end startpoint_clock] full_name]
        set start_point [get_property [get_property $path_end startpoint] full_name]
        set end_point [get_property [get_property $path_end endpoint] full_name]
        set end_clock [get_property [get_property $path_end endpoint_clock] full_name]
        set slack [get_property $path_end slack]
        puts "Path ${pathno} : "
        puts " [format "%-80s" $start_point], ${start_clock}"
        set points [get_property $path_end points]
        foreach point $points {
            set arrival [get_property $point arrival]
            set pin [get_property [get_property $point pin] full_name]
            set cslack [get_property $point slack]
            puts " [format "%-80s" $pin], $arrival"
        }
        puts " [format "%-80s" $end_point], ${end_clock}, [format "%.3f" $slack]"
        incr pathno
        puts ""
    }
}


proc dict2json {dictToEncode} {
    ::json::write object {*}[dict map {k v} $dictToEncode {
        set v [::json::write string $v]
    }]

}

proc get_input_target_lib_pin {related_pin} {
    set related_cell [get_cells -of_objects $related_pin]
    set related_lib_cell [get_lib_cells -of_objects $related_cell]
    set related_lib_pins [get_lib_pins -filter "direction==input" -of_objects $related_lib_cell]
    foreach related_lib_pin $related_lib_pins {
        if { [get_property $related_lib_pin name] == [get_property $related_pin name] } {
            return $related_lib_pin
        }
    }
    return [lindex $related_lib_pins 0]
}

proc get_output_target_lib_pin {related_pin} {
    set related_cell [get_cells -of_objects $related_pin]
    set related_lib_cell [get_lib_cells -of_objects $related_cell]
    set related_lib_pins [get_lib_pins -filter "direction==output" -of_objects $related_lib_cell]
    foreach related_lib_pin $related_lib_pins {
        puts [get_property $related_lib_pin name]
        puts [get_property $related_pin name]
        if { [get_property $related_lib_pin name] == [get_property $related_pin name] } {
            return $related_lib_pin
        }
    }
    return [lindex $related_lib_pins 0]
}

proc collection_to_list {collection} {
    set result_list ""
    foreach_in_collection item $collection {
        lappend result_list [get_object_name $item]
    }
    return $result_list
}

proc generate_timing_json {output_file} {
    set all_endpoints_timing_dict [dict create]
    set all_end_path [find_timing_paths -path_delay max -from [all_registers] -to [all_registers] -endpoint_path_count 1 -sort_by_slack -group_path_count [llength [all_registers]]]

    set all_register_D_list [all_registers -data_pins]
    set found_path_endpoints [dict create]

    foreach path_end $all_end_path {
        # set path_end [lindex $all_end_path 8]
        set points [get_property $path_end points]
        set path_total_MF_transition 0.0
        set path_total_MR_transition 0.0
        set path_total_capacitance 0.0
        set path_visited [list ]
        foreach point $points {
            set related_pin [get_property $point pin]
            set is_input_pin [get_property $related_pin direction]
            if { $is_input_pin != "input" } {
                set path_visited [lappend path_visited [get_property $related_pin full_name]]
                continue
            } 
            set target_lib_pin [get_input_target_lib_pin $related_pin]
            set path_total_MF_transition [expr {$path_total_MF_transition + [get_property $related_pin slew_max_fall]}]
            set path_total_MR_transition [expr {$path_total_MR_transition + [get_property $related_pin slew_max_rise]}]
            set path_total_capacitance [expr {$path_total_capacitance + [get_property $target_lib_pin capacitance]}]
        }
        set start_point [lindex $points 0]
        set start_point_name [get_property [get_property $start_point pin] full_name]

        set end_point [lindex $points end]
        set end_point_name [get_property [get_property $end_point pin] full_name]

        set path_slack [get_property $path_end slack]
        set end_arrival [get_property $end_point arrival]
        set path_required [expr {$end_arrival + $path_slack}]

        # Create a dictionary for this specific endpoint's data
        set endpoint_data [list $end_arrival $path_required $path_slack $start_point_name $path_total_MF_transition $path_total_MR_transition $path_total_capacitance $path_visited]

        # Add this endpoint's data dictionary to the main dictionary, using the endpoint name as key
        dict set all_endpoints_timing_dict $end_point_name $endpoint_data
        dict set found_path_endpoints $end_point_name 1
    }

    set json_output [dict2json $all_endpoints_timing_dict]
    # Write the JSON string to the output file
    set fp [open $output_file w]
    puts $fp $json_output
    close $fp
    foreach target_pin $all_register_D_list {
        set target_pin_name [get_property $target_pin full_name]
        if {![dict exists $found_path_endpoints $target_pin_name]} {
            puts "WARNING: No timing path found for endpoint: $target_pin_name."
        } else {
            # puts "INFO: Timing path found for endpoint: $target_pin_name."
        }
    }
    return 0 ;# Return 0 for success
}

proc generate_cell_outputpin_constrains_mesg_batch {output_file} {
    proc process_output_pin_in_path {path cell_output_timing_data_ref} {
        upvar 1 $cell_output_timing_data_ref cell_output_timing_data
        set points [get_property $path points]
        set sub_path_max_rise_transition 0.0
        set sub_path_max_fall_transition 0.0
        set sub_path_total_capacitance 0.0
        # 遍历路径上的每一个点
        foreach point $points {
            set pin [get_property $point pin]
            set pin_full_name [get_property $pin full_name]
            set pin_direction [get_property $pin direction]
            # 检查当前点是否是一个 cell 的输出引脚，并且尚未被处理过
            if {$pin_direction == "output"} {
                # --- 提取信息 ---
                set current_point_arrival [get_property $point arrival]
                set current_point_required [get_property $point required]
                set current_point_slack [get_property $point slack]

                set pin_max_rise_transition [get_property $pin slew_max_rise]
                set pin_max_fall_transition [get_property $pin slew_max_fall]

                # Pin 的负载电容
                set pin_load_capacitance 0.0
                set end_point_nets [get_nets -of_objects $pin]
                foreach net $end_point_nets {
                    set connected_pins [get_fanout -from $net]
                    foreach connected_pin $connected_pins {
                        if { [get_property $connected_pin direction] == "input" } {
                            set connected_lib_pin [get_input_target_lib_pin $connected_pin]
                            set pin_load_capacitance [expr {$pin_load_capacitance + [get_property $connected_lib_pin capacitance]}]
                        }
                    }
                }
                # 计算 pin 在 timing path 中的索引
                set pin_idx_in_timing_path [lsearch -exact $points $point]

                # 增量计算 sub_path_max_rise_transition, sub_path_max_fall_transition和sub_path_total_capacitance
                set sub_path_max_rise_transition [expr {$sub_path_max_rise_transition + $pin_max_rise_transition}]
                set sub_path_max_fall_transition [expr {$sub_path_max_fall_transition + $pin_max_fall_transition}]
                set sub_path_total_capacitance [expr {$sub_path_total_capacitance + $pin_load_capacitance}]

                # 填充数据
                set pin_mesg_data [list $current_point_arrival \
                                        $current_point_required \
                                        $current_point_slack \
                                        $pin_max_rise_transition \
                                        $pin_max_fall_transition \
                                        $pin_load_capacitance \
                                        $pin_idx_in_timing_path \
                                        $sub_path_max_rise_transition \
                                        $sub_path_max_fall_transition \
                                        $sub_path_total_capacitance]

                # 存储数据到主字典
                dict set cell_output_timing_data $pin_full_name $pin_mesg_data
            }
        }

        # For each path, we also need to process the endpoint
        set point [lindex $points end]
        set pin [get_property $point pin]
        set pin_full_name [get_property $pin full_name]
        # --- 提取信息 ---
        set current_point_arrival [get_property $point arrival]
        set current_point_required [get_property $point required]
        set current_point_slack [get_property $point slack]
        # Pin 的最大上升/下降沿 (slew)
        set pin_max_rise_transition [get_property $pin slew_max_rise]
        set pin_max_fall_transition [get_property $pin slew_max_fall]
        # Pin 的负载电容
        set connected_lib_pin [get_input_target_lib_pin $pin]
        set pin_load_capacitance [get_property $connected_lib_pin capacitance]
        # 计算 pin 在 timing path 中的索引
        set pin_idx_in_timing_path [lsearch -exact $points $point]
        # 填充数据
        set pin_mesg_data [list $current_point_arrival \
                                $current_point_required \
                                $current_point_slack \
                                $pin_max_rise_transition \
                                $pin_max_fall_transition \
                                $pin_load_capacitance \
                                $pin_idx_in_timing_path \
                                $sub_path_max_rise_transition \
                                $sub_path_max_fall_transition \
                                $sub_path_total_capacitance]
        # 存储数据到主字典
        dict set cell_output_timing_data $pin_full_name $pin_mesg_data

    }

    set batch_size 100 ;# 根据设计规模调整
    set current_index 0
    # set target_pins [get_pins -filter "direction==output"]
    set target_pins [all_registers -data_pins]
    set total_endpoints [llength $target_pins]
    set cell_output_timing_data [dict create]

    puts "Total endpoints to process: $total_endpoints"

    while {$current_index < $total_endpoints} {
        # 获取当前批次的终点
        set end_index [expr {$current_index + $batch_size}]
            if {$end_index > $total_endpoints} {
            set end_index $total_endpoints
        }
        set current_batch_pins [lrange $target_pins $current_index [expr {$end_index-1}] ]
        puts "INFO: Processing endpoints $current_index to [expr {$end_index-1}]..."

        # **关键优化点：使用一次 find_timing_paths 调用处理整个批次**
        set found_paths [find_timing_paths -path_delay max -from [all_registers] -to $current_batch_pins -endpoint_path_count 1 -sort_by_slack -group_path_count [llength $current_batch_pins]]
        puts "INFO: Found [llength $found_paths] paths in this batch."

        set found_path_endpoints [dict create]
        foreach path $found_paths {
            set end_point_pin [get_property $path endpoint]
            dict set found_path_endpoints [get_property $end_point_pin full_name] 1

            process_output_pin_in_path $path cell_output_timing_data
        }

        # 遍历原始批次终点，检查是否都有对应的路径
        foreach target_pin_obj $current_batch_pins {
            set target_pin_name [get_property $target_pin_obj full_name]
            if {![dict exists $found_path_endpoints $target_pin_name]} {
                puts "WARNING: No timing path found for endpoint: $target_pin_name in this batch."
            }
        }
        set current_index $end_index
    }

    set json_output [dict2json $cell_output_timing_data]
    set fp [open $output_file w]
    puts $fp $json_output
    close $fp

    puts "INFO: Successfully generated cell output pin timing report to $output_file"
    return 0
}

proc generate_base_report {} {
    set opensta_top_n_paths [lindex [sc_cfg_tool_task_get var top_n_paths] 0]

    set fields "{capacitance slew input_pins hierarcial_pins net fanout}"
    set PREFIX "SC_METRIC:"

    puts "$PREFIX timeunit"
    puts [sta::unit_scale_abbreviation time]

    puts "$PREFIX report_checks -path_delay max"
    report_checks -fields $fields -path_delay max -format full_clock_expanded \
        > reports/setup.rpt
    sc_display_report reports/setup.rpt
    report_checks -path_delay max -group_count $opensta_top_n_paths \
        > reports/setup.topN.rpt

    puts "$PREFIX setupslack"
    report_worst_slack -max > reports/worst_slack.setup.rpt
    sc_display_report reports/worst_slack.setup.rpt

    puts "$PREFIX setuppaths"
    puts [sta::endpoint_violation_count max]

    puts "$PREFIX setuptns"
    report_tns > reports/total_negative_slack.rpt
    sc_display_report reports/total_negative_slack.rpt

    puts "$PREFIX report_checks -path_delay min"
    report_checks -fields $fields -path_delay min -format full_clock_expanded \
        > reports/hold.rpt
    sc_display_report reports/hold.rpt
    report_checks -path_delay min -group_count $opensta_top_n_paths \
        > reports/hold.topN.rpt

    puts "$PREFIX holdslack"
    report_worst_slack -min > reports/worst_slack.hold.rpt
    sc_display_report reports/worst_slack.hold.rpt

    puts "$PREFIX holdpaths"
    puts [sta::endpoint_violation_count max]

    puts "$PREFIX holdtns"
    puts "tns [sta::time_sta_ui [sta::total_negative_slack_cmd min]]"

    report_checks -fields $fields -unconstrained -format full_clock_expanded \
        > reports/unconstrained.rpt
    sc_display_report reports/unconstrained.rpt
    report_checks -unconstrained -group_count $opensta_top_n_paths \
        > reports/unconstrained.topN.rpt

    if { [llength [all_clocks]] > 0 } {
        puts "$PREFIX setupskew"
        report_clock_skew -setup -digits 4 > reports/skew.setup.rpt
        sc_display_report reports/skew.setup.rpt
        puts "$PREFIX holdskew"
        report_clock_skew -hold -digits 4 > reports/skew.hold.rpt
        sc_display_report reports/skew.hold.rpt
    }

    puts "$PREFIX drvs"
    report_check_types -max_slew -max_capacitance -max_fanout -violators -no_line_splits \
        > reports/drv_violators.rpt
    sc_display_report reports/drv_violators.rpt

    # Model on: https://github.com/The-OpenROAD-Project/OpenSTA/blob/f913c3ddbb3e7b4364ed4437c65ac78c4da9174b/tcl/Search.tcl#L1078
    set fmax_metric 0
    foreach clk [sta::sort_by_name [all_clocks]] {
        puts "$PREFIX fmax"
        set clk_name [get_name $clk]
        set min_period [sta::find_clk_min_period $clk 1]
        if { $min_period == 0.0 } {
            continue
        }
        set fmax [expr { 1.0 / $min_period }]
        puts "$clk_name fmax = [format %.2f [expr { $fmax / 1e6 }]] MHz"
        set fmax_metric [expr { max($fmax_metric, $fmax) }]
    }
    if { $fmax_metric > 0 } {
        puts "fmax = [format %.2f [expr { $fmax_metric / 1e6 }]] MHz"
    }

    # get logic depth of design
    puts "$PREFIX logicdepth"
    puts [sc_count_logic_depth]

    puts "$PREFIX power"
    foreach corner [sta::corners] {
        set corner_name [$corner name]
        puts "Power for corner: $corner_name"
        report_power -corner $corner_name > reports/power.${corner_name}.rpt
        sc_display_report reports/power.${corner_name}.rpt
    }

    puts "$PREFIX cells"
    puts [llength [get_cells *]]

    puts "$PREFIX cellarea"
    puts [sc_design_area]

    # get number of nets in design
    puts "$PREFIX nets"
    puts [llength [get_nets *]]

    # get number of registers
    puts "$PREFIX registers"
    puts [llength [all_registers]]

    # get number of buffers
    set bufs 0
    set invs 0
    foreach inst [get_cells -hierarchical *] {
        set cell [$inst cell]
        if { $cell == "NULL" } {
            continue
        }
        set liberty_cell [$cell liberty_cell]
        if { $liberty_cell == "NULL" } {
            continue
        }
        if { [$liberty_cell is_buffer] } {
            incr bufs
        } elseif { [$liberty_cell is_inverter] } {
            incr invs
        }
    }
    puts "$PREFIX buffers"
    puts $bufs
    puts "$PREFIX inverters"
    puts $invs

    puts "$PREFIX pins"
    puts [llength [get_ports *]]

    # get number of unconstrained endpoints
    with_output_to_variable endpoints {check_setup -unconstrained_endpoints}
    set unconstrained_endpoints [regexp -all -inline {[0-9]+} $endpoints]
    if { $unconstrained_endpoints == "" } {
        set unconstrained_endpoints 0
    }
    puts "$PREFIX unconstrained"
    puts $unconstrained_endpoints
}

global auto_path
lappend auto_path /usr/share/tcltk/tcllib1.20
package require json::write
generate_timing_json "reports/all_endpoints_arrival_time.json"
# generate_cell_outputpin_constrains_mesg_batch "reports/cell_output_pin_timing.json"
generate_base_report