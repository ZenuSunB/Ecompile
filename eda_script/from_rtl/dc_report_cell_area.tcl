proc assert condition {
    if {![uplevel 1 expr $condition]} {
        return -code error "assertion failed: $condition"
    }
}

proc dict2json {dictToEncode} {
    ::json::write object {*}[dict map {k v} $dictToEncode {
        set v [::json::write string $v]
    }]
}

proc collection_to_list {collection} {
    set result_list ""
    foreach_in_collection item $collection {
        lappend result_list [get_object_name $item]
    }
    return $result_list
}

proc generate_timing_json {output_file} {
    # Get all register output and data pins
    set all_register_D [all_registers -data_pins]
    set all_register_CK [all_registers -clock_pins]

    set all_endpoints_timing_dict [dict create]
    set worst_path_info [dict create]
    set max_arrival [expr 0.0]

    # Iterate through all data pins to find the worst path to each one
    foreach_in_collection target_data_pin $all_register_D {
        set target_end_path [get_timing_paths -from $all_register_CK -to $target_data_pin -delay_type max -max_paths 1]

        if {[sizeof_collection $target_end_path] == 0} {
            puts "Warning: No timing path found for data pin: [get_object_name $target_data_pin]. Skipping."
            continue
        }

        # Get path attributes
        set start_point_name [get_object_name [get_attribute $target_end_path startpoint]]
        set end_point_name [get_object_name [get_attribute $target_end_path endpoint]]

        set start_point_clock_name [get_object_name [get_attribute $target_end_path startpoint_clock]]
        set end_point_clock_name [get_object_name [get_attribute $target_end_path endpoint_clock]]

        set path_arrival [get_attribute $target_end_path arrival]
        set path_slack [get_attribute $target_end_path slack]
        set path_required [get_attribute $target_end_path required]

        # Store data for the current endpoint
        set endpoint_data [list $path_arrival $path_required $path_slack $start_point_clock_name $end_point_clock_name]
        dict set all_endpoints_timing_dict $end_point_name $endpoint_data

        # Check if this path is the new worst path
        if {$path_arrival > $max_arrival} {
            set max_arrival $path_arrival
            dict set worst_path_info "startpoint" $start_point_name
            dict set worst_path_info "endpoint" $end_point_name
            dict set worst_path_info "slack_ps" $path_slack
            dict set worst_path_info "arrival_ps" $path_arrival
            dict set worst_path_info "required_ps" $path_required
        }
    }
    dict set worst_path_info "total_cells"  [ llength [ get_attr [get_cells] full_name ] ]
    dict set worst_path_info "total_dffs" [sizeof_collection [all_registers]]
    dict set worst_path_info "total_inputs" [sizeof_collection [all_inputs]]
    dict set worst_path_info "total_outputs" [sizeof_collection [all_outputs]]

    # --- 计算最小时钟周期和 Fmax ---
    # Since the time unit is ps, all path-related values are in ps.
    # We will convert the final values to ns and MHz for better readability.
    if {[dict exists $worst_path_info "required_ps"] && [dict exists $worst_path_info "slack_ps"]} {
        set required_time_ps [dict get $worst_path_info "required_ps"]
        set slack_time_ps [dict get $worst_path_info "slack_ps"]
        set min_clock_period_ps [expr {$required_time_ps - $slack_time_ps}]
        dict set worst_path_info "min_clock_period_ps" $min_clock_period_ps
        set min_clock_period_ns [expr {$min_clock_period_ps / 1000.0}]
        dict set worst_path_info "min_clock_period_ns" $min_clock_period_ns
        if {$min_clock_period_ps > 0} {
            set fmax_mhz [expr {1.0e6 / $min_clock_period_ps}]
            dict set worst_path_info "fmax_mhz" $fmax_mhz
        } else {
            dict set worst_path_info "fmax_mhz" "inf"
            puts "Warning: Minimum clock period is not positive. Fmax is infinite or invalid."
        }
    }

    set json_output [dict2json $all_endpoints_timing_dict]
    set fp [open "$output_file/all_endpoints_arrival_time.json" w]
    puts $fp $json_output
    close $fp

    # Write the worst_path_info JSON file, now with ps, ns, and MHz units
    set json_output [dict2json $worst_path_info]
    set fp [open "$output_file/worst_path_info.json" w]
    puts $fp $json_output
    close $fp

    # If the process is successful, return 0.
    return 1
}

proc generate_timing_json_batch {output_file} {
    set all_endpoints_timing_dict [dict create]
    set worst_path_info [dict create]
    set max_arrival [expr 0.0]
    set all_register_D [all_registers -data_pins]
    set all_register_D_list [collection_to_list $all_register_D]
    set all_register_CK [all_registers -clock_pins]

 
    # 设置批次大小，可以根据你的设计规模和内存情况进行调整
    set batch_size 800
    set total_endpoints [sizeof_collection $all_register_D]
    set current_index 0
    
    puts "Total endpoints to process: $total_endpoints"

    while {$current_index < $total_endpoints} {
        # 获取当前批次的终点
        set end_index [expr {$current_index + $batch_size}]
        if {$end_index > $total_endpoints} {
            set end_index $total_endpoints
        }

        set current_batch_endpoints [lrange $all_register_D_list $current_index [expr {$end_index-1}] ]
        puts "Processing endpoints $current_index to [expr {$end_index-1}]..."

        # 一次性获取当前批次所有终点的最差路径
        set current_paths [get_timing_paths -from $all_register_CK -to $current_batch_endpoints -nworst 1 -delay_type max -max_paths [llength $current_batch_endpoints]]
        puts "Get current_paths [sizeof_collection $current_paths]..."

        # --- 新增的检查逻辑开始 ---
        # 获取所有找到的路径的终点，并放入一个哈希表或列表中以便快速查找
        set found_path_endpoints [dict create]
        foreach_in_collection path $current_paths {
            set end_point_pin [get_attribute $path endpoint]
            # set end_point_pin_name [get_object_name $end_point_pin]
            # puts $end_point_pin_name
            dict set found_path_endpoints [get_object_name $end_point_pin] 1
        }

        # 遍历原始批次终点，检查是否都有对应的路径
        foreach target_pin_name $current_batch_endpoints {
            if {![dict exists $found_path_endpoints $target_pin_name]} {
                puts "WARNING: No timing path found for endpoint: $target_pin_name in this batch."
            }
        }
        # --- 新增的检查逻辑结束 ---

        # 遍历路径集合，更新状态
        foreach_in_collection path $current_paths {
            set end_point_pin [get_attribute $path endpoint]
            set end_point_name [get_object_name $end_point_pin]

            set start_point_clock_name [get_object_name [get_attribute $path startpoint_clock]]
            set end_point_clock_name [get_object_name [get_attribute $path endpoint_clock]]

            set path_arrival [get_attribute $path arrival]
            set path_required [get_attribute $path required]
            set path_slack [get_attribute $path slack]

            # 存储或更新当前终点的最差路径信息
            dict set all_endpoints_timing_dict $end_point_name [list $path_arrival $path_required $path_slack $start_point_clock_name $end_point_clock_name]

            # 检查是否为全局最差路径
            if {$path_arrival > $max_arrival} {
                set max_arrival $path_arrival
                dict set worst_path_info "startpoint" [get_object_name [get_attribute $path startpoint]]
                dict set worst_path_info "endpoint" $end_point_name
                dict set worst_path_info "slack_ps" $path_slack
                dict set worst_path_info "arrival_ps" $path_arrival
                dict set worst_path_info "required_ps" $path_required
            }
        }
        set current_index $end_index
    }
    
    dict set worst_path_info "total_cells" [ llength [ get_attr [get_cells] full_name ] ]
    dict set worst_path_info "total_dffs" [sizeof_collection [all_registers]]
    dict set worst_path_info "total_inputs" [sizeof_collection [all_inputs]]
    dict set worst_path_info "total_outputs" [sizeof_collection [all_outputs]]
    
    if {[dict exists $worst_path_info "required_ps"] && [dict exists $worst_path_info "slack_ps"]} {
        set required_time_ps [dict get $worst_path_info "required_ps"]
        set slack_time_ps [dict get $worst_path_info "slack_ps"]
        set min_clock_period_ps [expr {$required_time_ps - $slack_time_ps}]
        dict set worst_path_info "min_clock_period_ps" $min_clock_period_ps
        set min_clock_period_ns [expr {$min_clock_period_ps / 1000.0}]
        dict set worst_path_info "min_clock_period_ns" $min_clock_period_ns
        if {$min_clock_period_ps > 0} {
            set fmax_mhz [expr {1.0e6 / $min_clock_period_ps}]
            dict set worst_path_info "fmax_mhz" $fmax_mhz
        } else {
            dict set worst_path_info "fmax_mhz" "inf"
            puts "Warning: Minimum clock period is not positive. Fmax is infinite or invalid."
         }
    }

    set json_output [dict2json $all_endpoints_timing_dict]
    set fp [open "$output_file/all_endpoints_arrival_time.json" w]
    puts $fp $json_output
    close $fp

    set json_output [dict2json $worst_path_info]
    set fp [open "$output_file/worst_path_info.json" w]
    puts $fp $json_output
    close $fp

    return 1
}

proc my_collection_intersection {collection1 collection2} {
    set result_collection [dict create]
    dict for {key value} $collection1 {
        if {[dict exists $collection2 $key]} {
            dict set result_collection $key 1
        }
    }
    return $result_collection
}

proc generate_cell_outputpin_constrains_mesg {output_file} {
    set all_reg_data_pin [all_registers -data_pins]
    set all_reg_ck_pin [all_registers -clock_pins]

    set all_cell_end_in_reg_colleciton [all_fanin -to $all_reg_data_pin -only_cells]
    set all_cell_end_in_reg_dict [dict create]
    foreach_in_collection item $all_cell_end_in_reg_colleciton {
        dict set all_cell_end_in_reg_dict [get_object_name $item] 1
    }
    set all_cell_start_from_reg_colleciton [all_fanout -from $all_reg_ck_pin -only_cells]
    set all_cell_start_from_reg_dict [dict create]
    foreach_in_collection item $all_cell_start_from_reg_colleciton {
        dict set all_cell_start_from_reg_dict [get_object_name $item] 1
    }

    set all_cell_in_timing_path_colleciton [my_collection_intersection $all_cell_end_in_reg_dict $all_cell_start_from_reg_dict]
    set total_cells_num [dict size $all_cell_in_timing_path_colleciton]
    set all_output_pin_timing_dict [dict create]

    dict for {cell_name value} $all_cell_in_timing_path_colleciton {
        set output_pins_collection [get_pins -of_objects $cell_name -filter {direction == out}]
        foreach_in_collection output_pin $output_pins_collection {
            set worst_slack [get_attribute $output_pin worst_slack]
            if {$worst_slack == ""} {
                continue
            }
            set output_pin_name [get_object_name $output_pin]
            set timing_path [get_timing_paths -from $all_reg_ck_pin -to $output_pin -delay_type max -nworst 1 -max_paths 1]
            set points_collection [get_attribute $timing_path points]
            foreach_in_collection point $points_collection {
                set related_pin [get_attribute $point object]
                set direction [get_attribute $related_pin direction]
                if {$direction != "out"} {
                    continue
                }
                set related_pin_name [get_object_name $related_pin]
                if {[expr {$related_pin_name == $output_pin_name}]} {
                    set point_arrival [get_attribute $point arrival]
                    set point_required [get_attribute $point required]
                    set point_slack [get_attribute $point slack]
                    set point_delay [get_attribute $point delay]
                    dict set all_output_pin_timing_dict $related_pin_name [list $worst_slack $point_arrival $point_required $point_delay ]
                }
            }
        }
    }

    foreach_in_collection data_pin $all_reg_data_pin {
        set worst_slack [get_attribute $data_pin worst_slack]
        if {$worst_slack == ""} {
            continue
        }
        set data_pin_name [get_object_name $data_pin]
        set timing_path [get_timing_paths -from $all_reg_ck_pin -to $data_pin -delay_type max -nworst 1 -max_paths 1]
        set points_collection [get_attribute $timing_path points]
        foreach_in_collection point $points_collection {
            set related_pin [get_attribute $point object]
            set related_pin_name [get_object_name $related_pin]
            if {[expr {$related_pin_name == $data_pin_name}]} {
                set point_arrival [get_attribute $point arrival]
                set point_required [get_attribute $point required]
                set point_slack [get_attribute $point slack]
                set point_delay [get_attribute $point delay]
                dict set all_output_pin_timing_dict $related_pin_name [list $worst_slack $point_arrival $point_required $point_delay ]
            }
        }
    }

    set json_output [dict2json $all_output_pin_timing_dict]
    set fp [open "$output_file/cell_outputpin_constrains_mesg.json" w]
    puts $fp $json_output
    close $fp
}

proc generate_cell_outputpin_constrains_mesg_batch {output_file} {
    set all_reg_data_pin [all_registers -data_pins]
    set all_reg_ck_pin [all_registers -clock_pins]

    set all_cell_end_in_reg_colleciton [all_fanin -to $all_reg_data_pin -only_cells]
    set all_cell_end_in_reg_dict [dict create]
    foreach_in_collection item $all_cell_end_in_reg_colleciton {
        dict set all_cell_end_in_reg_dict [get_object_name $item] 1
    }
    set all_cell_start_from_reg_colleciton [all_fanout -from $all_reg_ck_pin -only_cells]
    set all_cell_start_from_reg_dict [dict create]
    foreach_in_collection item $all_cell_start_from_reg_colleciton {
        dict set all_cell_start_from_reg_dict [get_object_name $item] 1
    }

    # ----收集所有timingpath上的output pin， 例如_73268_/ZN, P1_InstAddrPointer[0]$_DFFE_PP0P_/Q
    set all_cell_in_timing_path_colleciton [my_collection_intersection $all_cell_end_in_reg_dict $all_cell_start_from_reg_dict]
    set all_output_pin_list [list ]
    dict for {cell_name value} $all_cell_in_timing_path_colleciton {
        set output_pins_collection [get_pins -of_objects $cell_name -filter {direction == out}]
        foreach_in_collection output_pin $output_pins_collection {
            set worst_slack [get_attribute $output_pin worst_slack]
            if {$worst_slack == ""} {
                continue
            }
            lappend all_output_pin_list [get_object_name $output_pin]
        }
    }

    # ----采用批处理来获得每个output pin的timing特征
    set batch_size 3200
    set all_output_pin_timing_dict [dict create]
    set total_output_pins [llength $all_output_pin_list]
    set current_index 0
    puts "Total total_output_pins to process: $total_output_pins"

    while {$current_index < $total_output_pins} {
        # 获取当前批次的终点
        set end_index [expr {$current_index + $batch_size}]
        if {$end_index > $total_output_pins} {
            set end_index $total_output_pins
        }
        puts "Processing output_pin $current_index to [expr {$end_index-1}]..."
        set current_batch_output_pins_dict [dict create]
        # ----从 current_index 到 end_index，收集output pin
        foreach tmp_output_pin_name [lrange $all_output_pin_list $current_index [expr {$end_index-1}]] {
            dict set current_batch_output_pins_dict $tmp_output_pin_name 1
        }
        set iteration_counter 0
        # ----循环获取path，直到所有当前batch的output_pin都生成了timing特征
        while {[dict size $current_batch_output_pins_dict] > 0 } {
            puts "    iteration: $iteration_counter"
            puts "        current batch remains: [dict size $current_batch_output_pins_dict]"
            incr iteration_counter
            # ---创建current_batch_output_pins list，为了get_timing_path
            set current_batch_output_pins [list ]
            foreach tmp_output_pin_name [dict keys $current_batch_output_pins_dict] {
                lappend current_batch_output_pins $tmp_output_pin_name
            }
            # ----对收集到的current_batch_output_pins，找到里面每一个output pin的worst path进行timing特征的收集
            if {[llength $current_batch_output_pins] == 0} {
                puts "        Warning: No output pins found for this batch. Skipping."
                set current_index $end_index
                continue
            }
            puts "        Found [llength $current_batch_output_pins] output pins."
            set current_paths_collection [get_timing_paths -from $all_reg_ck_pin -to $current_batch_output_pins -nworst 1 -delay_type max -max_paths [llength $current_batch_output_pins]]
            if {[sizeof_collection $current_paths_collection] == 0} {
                puts "        Warning: No timing path found for current batch output pins. Skipping."
                set current_index $end_index
                continue
            }
            puts "        Found [sizeof_collection $current_paths_collection] timing paths."
            # ----遍历每个path
            foreach_in_collection path $current_paths_collection {
                set points_collection [get_attribute $path points]
                # ----遍历每个path上每个point
                foreach_in_collection point $points_collection {
                    set related_pin [get_attribute $point object]
                    set related_pin_name [get_object_name $related_pin]
                    set direction [get_attribute $related_pin direction]
                    if {$direction != "out"} {
                        continue
                    }
                    if {[dict exists $current_batch_output_pins_dict $related_pin_name]} {
                        set current_batch_output_pins_dict [dict remove $current_batch_output_pins_dict $related_pin_name]
                    }
                    set worst_slack [get_attribute $related_pin worst_slack]
                    set point_arrival [get_attribute $point arrival]
                    set point_required [get_attribute $point required]
                    set point_delay [get_attribute $point delay]
                    if {[dict exists $all_output_pin_timing_dict $related_pin_name]} {
                        set old_worst_slack [lindex [dict get $all_output_pin_timing_dict $related_pin_name] 0]
                        set old_point_arrival [lindex [dict get $all_output_pin_timing_dict $related_pin_name] 1]
                        set old_point_required [lindex [dict get $all_output_pin_timing_dict $related_pin_name] 2]
                        set old_point_delay [lindex [dict get $all_output_pin_timing_dict $related_pin_name] 3]
                        if {[expr {$point_required > $old_point_required}]} {
                            set worst_slack $old_worst_slack
                            set point_arrival $old_point_arrival
                            set point_required $old_point_required
                            set point_delay $old_point_delay
                        }
                    }
                    dict set all_output_pin_timing_dict $related_pin_name [list $worst_slack $point_arrival $point_required $point_delay ]
                }
            }
        }
        set current_index $end_index
    }

    # ----收集所有寄存器数据输入端口endpoint的timing特征，例如 P1_Address[13]$_DFFE_PP0N_/D
    foreach_in_collection data_pin $all_reg_data_pin {
        set worst_slack [get_attribute $data_pin worst_slack]
        if {$worst_slack == ""} {
            continue
        }
        set data_pin_name [get_object_name $data_pin]
        set timing_path [get_timing_paths -from $all_reg_ck_pin -to $data_pin -delay_type max -nworst 1 -max_paths 1]
        set points_collection [get_attribute $timing_path points]
        foreach_in_collection point $points_collection {
            set related_pin [get_attribute $point object]
            set related_pin_name [get_object_name $related_pin]
            if {[expr {$related_pin_name == $data_pin_name}]} {
                set point_arrival [get_attribute $point arrival]
                set point_required [get_attribute $point required]
                set point_slack [get_attribute $point slack]
                set point_delay [get_attribute $point delay]
                dict set all_output_pin_timing_dict $related_pin_name [list $worst_slack $point_arrival $point_required $point_delay ]
            }
        }
    }

    set json_output [dict2json $all_output_pin_timing_dict]
    set fp [open "$output_file/cell_outputpin_constrains_mesg.json" w]
    puts $fp $json_output
    close $fp
}

global auto_path
lappend auto_path /usr/local/lib/tcllib1.20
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

set_host_options -max_cores 16
set_app_var verilogout_no_tri true

analyze -f verilog $rtl_list
elaborate $top_module
link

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

#--------------------SDC define endin--------------------
set total_cell_num [sizeof_collection [get_cells]]
report_area -nosplit >  "$dump_dir/area.rpts"
exit