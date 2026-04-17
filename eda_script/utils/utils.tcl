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

proc generate_timing_json_batch_ob {output_file} {
    set all_endpoints_timing_dict [dict create]
    set worst_path_info [dict create]
    set max_arrival [expr 0.0]
    set all_register_D [all_registers -data_pins]
    set all_register_D_list [collection_to_list $all_register_D]
    set all_register_CK [all_registers -clock_pins]
    set all_output_port [all_outputs]
    set all_output_port_list [collection_to_list $all_output_port]
    set all_output_port_dict [dict create]
    foreach_in_collection item $all_output_port {
        dict set all_output_port_dict [get_object_name $item] 1
    }
    # 设置批次大小，可以根据你的设计规模和内存情况进行调整
    set batch_size 1600
    # 把all_output_port_list 和 all_register_D_list 拼接起来
    set all_endpoints_list [concat $all_output_port_list $all_register_D_list]
    set total_endpoints [llength $all_endpoints_list]
    set current_index 0
    
    puts "Total endpoints to process: $total_endpoints"

    while {$current_index < $total_endpoints} {
        set timing_start [clock seconds]
        # 获取当前批次的终点
        set end_index [expr {$current_index + $batch_size}]
        if {$end_index > $total_endpoints} {
            set end_index $total_endpoints
        }

        set current_batch_endpoints [lrange $all_endpoints_list $current_index [expr {$end_index-1}] ]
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
            set is_output_port [dict exists $all_output_port_dict $end_point_name]
            if {$path_arrival > $max_arrival && $is_output_port == 0} {
                set max_arrival $path_arrival
                dict set worst_path_info "startpoint" [get_object_name [get_attribute $path startpoint]]
                dict set worst_path_info "endpoint" $end_point_name
                dict set worst_path_info "slack_ps" $path_slack
                dict set worst_path_info "arrival_ps" $path_arrival
                dict set worst_path_info "required_ps" $path_required
            }
        }
        set timing_end [clock seconds]
        puts "Timing for batch $current_index to [expr {$end_index-1}] took [expr {$timing_end - $timing_start}] seconds."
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

proc get_area {} {
    redirect -var rpt_tmp "report_area -nosplit"
    if {[regexp {Total cell area:\s+([0-9.]+)\s+Total area:.*?} $rpt_tmp content area]} {
        set area $area
    }
    return $area
}

proc get_qor_mesg {} {
    redirect -var rpt_tmp "report_qor -nosplit"
    set in2reg_wat nan
    set reg2out_wat nan
    set in2out_wat nan
    set reg2reg_wat nan

    set in2reg_wns nan
    set reg2out_wns nan
    set in2out_wns nan
    set reg2reg_wns nan

    set in2reg_tns nan
    set reg2out_tns nan
    set in2out_tns nan
    set reg2reg_tns nan
    
    set cpu_runtime nan
    set wns nan
    set tns nan
    if {[regexp {Timing Path Group 'in2reg_paths'.*?-----------------------------------.*?Critical Path Length:\s*([0-9.]+).*?Critical Path Slack:\s*(-*[0-9.]+).*?Total Negative Slack:\s*(-*[0-9.]+).*?No} $rpt_tmp content wat wns tns]} {
        set in2reg_wat $wat
        set in2reg_wns $wns
        set in2reg_tns $tns
    }
    if {[regexp {Timing Path Group 'reg2out_paths'.*?-----------------------------------.*?Critical Path Length:\s*([0-9.]+).*?Critical Path Slack:\s*(-*[0-9.]+).*?Total Negative Slack:\s*(-*[0-9.]+).*?No} $rpt_tmp content wat wns tns]} {
        set reg2out_wat $wat
        set reg2out_wns $wns
        set reg2out_tns $tns
    }
    if {[regexp {Timing Path Group 'in2out_paths'.*?-----------------------------------.*?Critical Path Length:\s*([0-9.]+).*?Critical Path Slack:\s*(-*[0-9.]+).*?Total Negative Slack:\s*(-*[0-9.]+).*?No} $rpt_tmp content wat wns tns]} {
        set in2out_wat $wat
        set in2out_wns $wns
        set in2out_tns $tns
    }
    if {[regexp {Timing Path Group 'reg2reg_paths'.*?-----------------------------------.*?Critical Path Length:\s*([0-9.]+).*?Critical Path Slack:\s*(-*[0-9.]+).*?Total Negative Slack:\s*(-*[0-9.]+).*?No} $rpt_tmp content wat wns tns]} {
        set reg2reg_wat $wat
        set reg2reg_wns $wns
        set reg2reg_tns $tns
    }
    if {[regexp {Overall Compile Time:\s*([0-9.]+).*?Overall} $rpt_tmp content cpu_time]} {
        set cpu_runtime $cpu_time
    }
    if {[regexp {Design  WNS:\s*([0-9.]+)\s*TNS:\s*([0-9.]+)\s*Number} $rpt_tmp content wns tns]} {
        set wns $wns
        set tns $tns
    }
    puts $rpt_tmp
    return [list $in2reg_wat $reg2out_wat $in2out_wat $reg2reg_wat $in2reg_wns $reg2out_wns $in2out_wns $reg2reg_wns $in2reg_tns $reg2out_tns $in2out_tns $reg2reg_tns $cpu_runtime $wns $tns]
}

proc get_min_clk_period {current_clk_period} {
    # report_timing -delay_type max -max_paths 1 -nworst 1
    set target_end_path [get_timing_paths -delay_type max -max_paths 1]
    set path_arrival 0.0
    set path_slack 0.0
    set path_required 0.0
    set min_clk_period 0.0
    if {[sizeof_collection $target_end_path] > 1} {
        foreach_in_collection path $target_end_path {
            set tmp_path_slack [get_attribute $path slack]
            set tmp_path_arrival [get_attribute $path arrival]
            set tmp_path_required [get_attribute $path required]
            set tmp_lib_setup_time [expr {$current_clk_period - $tmp_path_required}]
            set tmp_min_clk_period [expr {$tmp_lib_setup_time + $tmp_path_arrival}]
            if {$tmp_min_clk_period > $min_clk_period} {
                set min_clk_period $tmp_min_clk_period
                set path_slack $tmp_path_slack
            }
        }
    } else {
        set path_arrival [get_attribute $target_end_path arrival]
        set path_slack [get_attribute $target_end_path slack]
        set path_required [get_attribute $target_end_path required]
        set lib_setup_time [expr {$current_clk_period - $path_required}]
        set min_clk_period [expr {$lib_setup_time + $path_arrival}]
    }
    return [list $path_arrival $lib_setup_time $path_slack]
}

proc get_min_clk_period_ob {current_clk_period} {
    # report_timing -delay_type max -max_paths 1 -nworst 1
    set target_end_path [get_timing_paths -delay_type max -to [all_registers -data_pins] -max_paths 1]
    set path_arrival 0.0
    set path_slack 0.0
    set path_required 0.0
    set min_clk_period 0.0
    set lib_setup_time 0.0
    if {[sizeof_collection $target_end_path] > 1} {
        foreach_in_collection path $target_end_path {
            set tmp_path_slack [get_attribute $path slack]
            set tmp_path_arrival [get_attribute $path arrival]
            set tmp_path_required [get_attribute $path required]
            set tmp_lib_setup_time [expr {$current_clk_period - $tmp_path_required}]
            set tmp_min_clk_period [expr {$tmp_lib_setup_time + $tmp_path_arrival}]
            if {$tmp_min_clk_period > $min_clk_period} {
                set path_arrival $tmp_path_arrival
                set path_slack $tmp_path_slack
                set path_required $tmp_path_required
                set lib_setup_time $tmp_lib_setup_time
                set min_clk_period $tmp_min_clk_period
            }
        }
    } else {
        set path_arrival [get_attribute $target_end_path arrival]
        set path_slack [get_attribute $target_end_path slack]
        set path_required [get_attribute $target_end_path required]
        set lib_setup_time [expr {$current_clk_period - $path_required}]
        set min_clk_period [expr {$lib_setup_time + $path_arrival}]
    }
    return [list $path_arrival $lib_setup_time $path_slack]
}

proc get_timing_cells {} {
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
    return $all_cell_in_timing_path_colleciton
}

proc K {x y} {set x}

proc iota n {
    for {set i 0} {$i < $n} {incr i} {
        lappend retval $i
    }
    return $retval
}

proc random_shuffle {target_list} {
    set n [llength $target_list]
    set slist [list ]
    while {$n>0} {
        set j [expr {int(rand() * $n)}]
        lappend slist [lindex $target_list $j]
        set target_list [lreplace [K $target_list [set list {}]] $j $j]
        incr n -1
    }
    return $slist
}

proc insert_ob_random {num_setting1 num_setting2} {
    # /* --------------------------------- 随机生成ob点 -------------------------------- */
    set ob_content_list [list]
    # ----收集所有timingpath上的output pin， 例如_73268_/ZN
    set all_cell_in_timing_path_colleciton [get_timing_cells]
    set all_output_pin_related_net_list [list]
    dict for {cell_name value} $all_cell_in_timing_path_colleciton {
        set is_sequential [get_attribute [get_cells $cell_name] is_sequential]
        if {$is_sequential} {
            continue 
        }
        set output_pins_collection [get_pins -of_objects $cell_name -filter {direction == out}]
        foreach_in_collection output_pin $output_pins_collection {
            set worst_slack [get_attribute $output_pin worst_slack]
            if {$worst_slack == ""} {
                continue
            }
            set related_nets [get_nets -of_objects $output_pin]
            foreach_in_collection related_net $related_nets {
                lappend all_output_pin_related_net_list [get_object_name $related_net]
            }
        }
    }
    # 对all_output_pin_related_net_list进行随机排序并只取前num_to_select个数据
    # puts "All output pin related nets ( before ): $all_output_pin_related_net_list"
    set all_output_pin_related_net_list [random_shuffle $all_output_pin_related_net_list]
    # puts "All output pin related nets (shuffled): $all_output_pin_related_net_list"
    set total_dffs_num [sizeof_collection [get_cells -filter {is_sequential == true}]]
    set total_wire_num [llength $all_output_pin_related_net_list]
    puts "Total DFFs: $total_dffs_num"
    # num_setting1 = 20, num_setting2 = 2
    # num_setting1 = 5, num_setting2 = 0.5
    set num_to_select [expr {min(int($total_wire_num/$num_setting1), int($total_dffs_num/$num_setting2))}]
    puts "Selected DFFs: $num_to_select"
    set end_index [expr {max(0, $num_to_select-1)}]
    set selected_output_pin_related_net_list [lrange $all_output_pin_related_net_list 0 $end_index]
    # puts "Selected output pin related nets: $selected_output_pin_related_net_list"
    # /* --------------------------------- 创建po并连接 -------------------------------- */
    set counter 0
    foreach ob_wire $selected_output_pin_related_net_list {
        set new_po_port_name "ob${counter}_${ob_wire}"
        incr counter
        create_port -direction "out" $new_po_port_name
        connect_net $ob_wire [get_ports $new_po_port_name]
        puts "      Inserted output port: $new_po_port_name, connected to: $ob_wire"
    }
}

proc insert_ob {ob_file_path} {
    set ob_file [open $ob_file_path r]
    set ob_content [read $ob_file]
    close $ob_file
    # 将ob_content中的{_042_ _035_ _039_}字符串转换为tcl的list
    set ob_content_list [split $ob_content " "]
    set counter 0
    foreach ob_wire $ob_content_list {
        set new_po_port_name "ob${counter}_${ob_wire}"
        incr counter
        create_port -direction "out" $new_po_port_name
        connect_net $ob_wire [get_ports $new_po_port_name]
        puts "Inserted output port: $new_po_port_name, connected to: $ob_wire"
    }
}

proc reset_ob {ob_file_path} {
    set ob_file [open $ob_file_path r]
    set ob_content [read $ob_file]
    close $ob_file
    # 将ob_content中的{_042_ _035_ _039_}字符串转换为tcl的list
    set ob_content_list [split $ob_content " "]
    set counter 0
    foreach ob_wire $ob_content_list {
        set new_po_port_name "ob${counter}_${ob_wire}"
        incr counter
        disconnect_net $ob_wire [get_ports $new_po_port_name]
        remove_port $new_po_port_name
        puts "Reset output port: $new_po_port_name, connected to: $ob_wire"
    }
}

proc compile_in {clk_ratio base_clk_period dump_dir_ratio clks top_module is_report_ob_at} {
    puts "Compiling with clock ratio: $clk_ratio"
    reset_design
    # /* -------------------------------------------------------------------------- */
    # /*                              设置svf和vsdc文件路径                           */
    # /* -------------------------------------------------------------------------- */
    set_svf $dump_dir_ratio/$top_module.svf
    set_vsdc $dump_dir_ratio/$top_module.vsdc
    # /* -------------------------------------------------------------------------- */
    # /*                          如果首次综合，设置时钟周期为10000000                 */
    # /* -------------------------------------------------------------------------- */
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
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
    # /* -------------------------------------------------------------------------- */
    # /*                           设置基础约束                                      */
    # /* -------------------------------------------------------------------------- */
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    # /* -------------------------------------------------------------------------- */
    # /*                            进行综合                                         */
    # /* -------------------------------------------------------------------------- */
    compile -exact_map -ungroup_all 
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的结果                                   */
    # /* -------------------------------------------------------------------------- */
    # -----------output delay, 这里仅仅为时序分析ob用，不希望reg2out path成为综合优化的对象
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    if { $is_report_ob_at==1 } {
        generate_timing_json_batch_ob "$dump_dir_ratio"
    } else {
        generate_timing_json_batch "$dump_dir_ratio"
    }
    set_svf off
    return "Compiling with clock ratio: $clk_ratio, clk_period: $clk_period, real_clk_period: \[[get_min_clk_period_ob $clk_period]\]"
}

proc compile_in_naivegroup {clk_ratio dump_dir_ratio clks top_module is_report_ob_at increment_num} {
    puts "Compiling with clock ratio: $clk_ratio"
    global base_clk_period
    reset_design
    # /* -------------------------------------------------------------------------- */
    # /*                              设置svf和vsdc文件路径                           */
    # /* -------------------------------------------------------------------------- */
    set_svf $dump_dir_ratio/$top_module.svf
    set_vsdc $dump_dir_ratio/$top_module.vsdc
    # /* -------------------------------------------------------------------------- */
    # /*                          如果首次综合，设置时钟周期为10000000                 */
    # /* -------------------------------------------------------------------------- */
    # set_max_area 0.0
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i"
            create_clock -name $clock_name -period $clk_period $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
        report_clocks
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    # /* -------------------------------------------------------------------------- */
    # /*                           设置基础约束                                      */
    # /* -------------------------------------------------------------------------- */
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_registers] -to [all_registers] -name reg2reg_paths
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
    # /* -------------------------------------------------------------------------- */
    # /*                            进行综合                                         */
    # /* -------------------------------------------------------------------------- */
    set total_runtime 0.0
    compile -ungroup_all -map_effort high
    set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    for {set i 0} {$i < $increment_num} {incr i} {
        compile -incremental -map_effort high
        set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的网表和endpoint的信息                    */
    # /* -------------------------------------------------------------------------- */
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    check_timing
    if { $is_report_ob_at==1 } {
        generate_timing_json_batch_ob "$dump_dir_ratio"
    } else {
        generate_timing_json_batch "$dump_dir_ratio"
    }
    set_svf off
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的qor                                    */
    # /* -------------------------------------------------------------------------- */
    set area_used [get_area]
    set qor_mesg [get_qor_mesg]
    set real_clk_period [get_min_clk_period_ob $clk_period]
    # /* -------------------------------------------------------------------------- */
    # /*                          如果是首次综合则保存为base_clk                      */
    # /* -------------------------------------------------------------------------- */
    if { $clk_ratio == "base" } {
        set real_clk_period [get_min_clk_period_ob $clk_period]
        set base_clk_period [expr {[lindex $real_clk_period 0] + [lindex $real_clk_period 1]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的ground qor                             */
    # /* -------------------------------------------------------------------------- */
    remove_clock -all
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i"
            create_clock -name $clock_name -period 0 $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_registers] -to [all_registers] -name reg2reg_paths
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
    set ground_qor_mesg [get_qor_mesg]
    # /* -------------------------------------------------------------------------- */
    # return "clk_ratio: $clk_ratio, clk_period: $clk_period, \n    real_clk_period: \[$real_clk_period\], \n        in2reg: \[[lindex $qor_mesg 0], [lindex $qor_mesg 4], [lindex $qor_mesg 8]\], \n        reg2out: \[[lindex $qor_mesg 1], [lindex $qor_mesg 5], [lindex $qor_mesg 9]\], \n        in2out: \[[lindex $qor_mesg 2], [lindex $qor_mesg 6], [lindex $qor_mesg 10]\], \n        reg2reg: \[[lindex $qor_mesg 3], [lindex $qor_mesg 7], [lindex $qor_mesg 11]\], \n        wns: \[[lindex $qor_mesg 13]\], tns: \[[lindex $qor_mesg 14]\], \n    ground:\n        wns: \[[lindex $ground_qor_mesg 13]\], tns: \[[lindex $ground_qor_mesg 14]\],\n    cpu_runtime: \[[lindex $qor_mesg 12]\], area: $area_used"
    return "clk_ratio: $clk_ratio, clk_period: $clk_period, \n    real_clk_period: \[$real_clk_period\], \n        in2reg: \[[lindex $qor_mesg 0], [lindex $qor_mesg 4], [lindex $qor_mesg 8]\], \n        reg2out: \[[lindex $qor_mesg 1], [lindex $qor_mesg 5], [lindex $qor_mesg 9]\], \n        in2out: \[[lindex $qor_mesg 2], [lindex $qor_mesg 6], [lindex $qor_mesg 10]\], \n        reg2reg: \[[lindex $qor_mesg 3], [lindex $qor_mesg 7], [lindex $qor_mesg 11]\], \n        wns: \[[lindex $qor_mesg 13]\], tns: \[[lindex $qor_mesg 14]\], \n    ground:\n        wns: \[[lindex $ground_qor_mesg 13]\], tns: \[[lindex $ground_qor_mesg 14]\],\n    cpu_runtime: \[$total_runtime\], area: $area_used"

    
}

proc create_smart_group {ratio_start ratio_end endpoint_importance weight group_name} {
    set total_endpoints [llength $endpoint_importance]
    set smartgroup_list [list]
    set start_smartgroup_endpoints [expr {int($total_endpoints * $ratio_start)}]
    set end_smartgroup_endpoints [expr {int($total_endpoints * $ratio_end)}]
    set num_smartgroup_endpoints [expr {$end_smartgroup_endpoints - $start_smartgroup_endpoints}]
    if { $num_smartgroup_endpoints < 1 } {
        set num_smartgroup_endpoints 1
    }
    set smartgroup_endpoints [lrange $endpoint_importance $start_smartgroup_endpoints [expr {$end_smartgroup_endpoints - 1}] ]
    foreach endpoint $smartgroup_endpoints {
        set smartgroup_list [lappend smartgroup_list [lindex $endpoint 0]]
    }
    puts "${group_name}: [llength $smartgroup_list]"
    group_path -from [all_registers] -to $smartgroup_list -name $group_name -weight $weight
}

proc create_random_group {group_num} {
    # /* --------------------------------- 随机生成ob点 -------------------------------- */
    set all_dff_data_pin_collection [all_registers -data_pins]
    set all_dff_data_pin_list [collection_to_list $all_dff_data_pin_collection]
    # 对all_dff_data_pin_list进行随机排序
    set all_dff_data_pin_list [random_shuffle $all_dff_data_pin_list]
    # 按group_num均分all_dff_data_pin_list，并创建相应的组
    set total_dff_num [llength $all_dff_data_pin_list]
    set group_size [expr {int($total_dff_num / $group_num)}]
    for {set i 0} {$i < $group_num} {incr i} {
        set start_index [expr {$i * $group_size}]
        if { $i == $group_num - 1 } {
            set end_index [expr {$total_dff_num - 1}]
        } else {
            set end_index [expr {($i + 1) * $group_size - 1}]
        }
        set group_dff_list [lrange $all_dff_data_pin_list $start_index $end_index]
        set group_name "random_group_$i"
        puts "$group_name: [llength $group_dff_list]"
        group_path -from [all_registers] -to $group_dff_list -name $group_name -weight 1
    }
}

proc reset_default_constrains {clks clk_period} {
    remove_clock -all
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i"
            create_clock -name $clock_name -period $clk_period $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_registers] -to [all_registers] -name reg2reg_paths
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
}

proc compile_in_smartgroup {clk_ratio dump_dir_ratio clks top_module is_report_ob_at smartgroup_file increment_num} {
    puts "Compiling with clock ratio: $clk_ratio"
    global base_clk_period
    reset_design
    # /* -------------------------------------------------------------------------- */
    # /*                              设置svf和vsdc文件路径                           */
    # /* -------------------------------------------------------------------------- */
    set_svf $dump_dir_ratio/$top_module.svf
    set_vsdc $dump_dir_ratio/$top_module.vsdc
    # /* -------------------------------------------------------------------------- */
    # /*                          如果首次综合，设置时钟周期为10000000                 */
    # /* -------------------------------------------------------------------------- */
    # set_max_area 0.0
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i"
            create_clock -name $clock_name -period $clk_period $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
        report_clocks
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    # /* -------------------------------------------------------------------------- */
    # /*  设置smartgroup,把以endpoint_importance中前                                 */
    # /*  5%的endpoint的为终点的path归为一组smartgroup0,并设置weight为 10              */
    # /*  5%-40%的endpoint的为终点的path归为一组smartgroup1,并设置weight为 5           */
    # /*  40%-70%的endpoint的为终点的path归为一组smartgroup2,并设置weight为 5          */
    # /*  70%-100%的endpoint的为终点的path归为一组smartgroup3,并设置weight为 5        */
    # /* -------------------------------------------------------------------------- */
    set endpoint_importance [read_endpoints_from_file $smartgroup_file]
    create_smart_group 0.00 0.05 $endpoint_importance 5  "smartgroup0"
    create_smart_group 0.05 0.40 $endpoint_importance 2  "smartgroup1"
    create_smart_group 0.40 0.70 $endpoint_importance 0.00  "smartgroup2"
    create_smart_group 0.70 1.00 $endpoint_importance 0.00  "smartgroup3"
    # /* -------------------------------------------------------------------------- */
    # /*                           设置基础约束                                      */
    # /* -------------------------------------------------------------------------- */
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
    # /* -------------------------------------------------------------------------- */
    # /*                            进行综合                                         */
    # /* -------------------------------------------------------------------------- */
    set total_runtime 0.0
    compile -ungroup_all -map_effort high
    set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    for {set i 0} {$i < $increment_num} {incr i} {
        compile -incremental -map_effort high
        set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                    保存综合的网表和endpoint的信息                            */
    # /* -------------------------------------------------------------------------- */
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    check_timing
    if { $is_report_ob_at==1 } {
        generate_timing_json_batch_ob "$dump_dir_ratio"
    } else {
        generate_timing_json_batch "$dump_dir_ratio"
    }
    set_svf off
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的qor                                    */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks $clk_period
    set ground_qor_mesg [get_qor_mesg]
    set area_used [get_area]
    set qor_mesg [get_qor_mesg]
    set real_clk_period [get_min_clk_period_ob $clk_period]
    # /* -------------------------------------------------------------------------- */
    # /*                          如果是首次综合则保存为base_clk                      */
    # /* -------------------------------------------------------------------------- */
    if { [string equal $clk_ratio "base"] && ($base_clk_period <= 0) } {
        set real_clk_period [get_min_clk_period_ob $clk_period]
        set base_clk_period [expr {[lindex $real_clk_period 0] + [lindex $real_clk_period 1]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的ground qor                             */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks 0.0
    set ground_qor_mesg [get_qor_mesg]
    # /* -------------------------------------------------------------------------- */
    return "clk_ratio: $clk_ratio, clk_period: $clk_period, \n    real_clk_period: \[$real_clk_period\], \n        in2reg: \[[lindex $qor_mesg 0], [lindex $qor_mesg 4], [lindex $qor_mesg 8]\], \n        reg2out: \[[lindex $qor_mesg 1], [lindex $qor_mesg 5], [lindex $qor_mesg 9]\], \n        in2out: \[[lindex $qor_mesg 2], [lindex $qor_mesg 6], [lindex $qor_mesg 10]\], \n        reg2reg: \[[lindex $qor_mesg 3], [lindex $qor_mesg 7], [lindex $qor_mesg 11]\], \n        wns: \[[lindex $qor_mesg 13]\], tns: \[[lindex $qor_mesg 14]\], \n    ground:\n        wns: \[[lindex $ground_qor_mesg 13]\], tns: \[[lindex $ground_qor_mesg 14]\],\n    cpu_runtime: \[$total_runtime\], area: $area_used"
}

proc compile_in_autogroup {clk_ratio dump_dir_ratio clks top_module is_report_ob_at autogroup_dir increment_num} {
    puts "Compiling with clock ratio: $clk_ratio"
    global base_clk_period
    reset_design
    # /* -------------------------------------------------------------------------- */
    # /*                              设置svf和vsdc文件路径                           */
    # /* -------------------------------------------------------------------------- */
    set_svf $dump_dir_ratio/$top_module.svf
    set_vsdc $dump_dir_ratio/$top_module.vsdc
    # /* -------------------------------------------------------------------------- */
    # /*                          如果首次综合，设置时钟周期为10000000                 */
    # /* -------------------------------------------------------------------------- */
    # set_max_area 0.0
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i" 
            create_clock -name $clock_name -period $clk_period $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
        report_clocks
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    # /* -------------------------------------------------------------------------- */
    # /*                                      autogroup                             */
    # /* -------------------------------------------------------------------------- */
    # 从 ${autogroup_dir}/* 读取所有以.json结尾的文件，根据文件数量创建若干个group
    set json_files [glob -directory $autogroup_dir -tails "*.json"]
    if { [llength $json_files] == 0 } {
        error "No JSON files found in directory: $autogroup_dir"
    }
    puts "Found JSON files: $json_files"
    # 依次读取每个json文件，创建group，group名称为autogroup0, autogroup1, ...
    set counter 0
    foreach json_file $json_files {
        # 这里的json_file现在只包含文件名，你需要重新构建完整路径
        set full_path_file [file join $autogroup_dir $json_file]
        puts "Processing file: $full_path_file"
        set endpoint_importance [read_endpoints_from_file "$full_path_file"]
        create_smart_group 0.00 1.00 $endpoint_importance 1 "autogroup_${counter}"
        incr counter
    }
    # /* -------------------------------------------------------------------------- */
    # /*                           设置基础约束                                      */
    # /* -------------------------------------------------------------------------- */
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
    # /* -------------------------------------------------------------------------- */
    # /*                            进行综合                                         */
    # /* -------------------------------------------------------------------------- */
    set total_runtime 0.0
    compile -ungroup_all -map_effort high
    set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    for {set i 0} {$i < $increment_num} {incr i} {
        compile -incremental -map_effort high
        set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                    保存综合的网表和endpoint的信息                            */
    # /* -------------------------------------------------------------------------- */
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    check_timing
    if { $is_report_ob_at==1 } {
        generate_timing_json_batch_ob "$dump_dir_ratio"
    } else {
        generate_timing_json_batch "$dump_dir_ratio"
    }
    set_svf off
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的qor                                    */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks $clk_period
    set ground_qor_mesg [get_qor_mesg]
    set area_used [get_area]
    set qor_mesg [get_qor_mesg]
    set real_clk_period [get_min_clk_period_ob $clk_period]
    # /* -------------------------------------------------------------------------- */
    # /*                          如果是首次综合则保存为base_clk                      */
    # /* -------------------------------------------------------------------------- */
    if { [string equal $clk_ratio "base"] && ($base_clk_period <= 0) } {
        set real_clk_period [get_min_clk_period_ob $clk_period]
        set base_clk_period [expr {[lindex $real_clk_period 0] + [lindex $real_clk_period 1]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的ground qor                             */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks 0.0
    set ground_qor_mesg [get_qor_mesg]
    # /* -------------------------------------------------------------------------- */
    return "clk_ratio: $clk_ratio, clk_period: $clk_period, \n    real_clk_period: \[$real_clk_period\], \n        in2reg: \[[lindex $qor_mesg 0], [lindex $qor_mesg 4], [lindex $qor_mesg 8]\], \n        reg2out: \[[lindex $qor_mesg 1], [lindex $qor_mesg 5], [lindex $qor_mesg 9]\], \n        in2out: \[[lindex $qor_mesg 2], [lindex $qor_mesg 6], [lindex $qor_mesg 10]\], \n        reg2reg: \[[lindex $qor_mesg 3], [lindex $qor_mesg 7], [lindex $qor_mesg 11]\], \n        wns: \[[lindex $qor_mesg 13]\], tns: \[[lindex $qor_mesg 14]\], \n    ground:\n        wns: \[[lindex $ground_qor_mesg 13]\], tns: \[[lindex $ground_qor_mesg 14]\],\n    cpu_runtime: \[$total_runtime\], area: $area_used"
}

proc compile_in_autoweight {clk_ratio dump_dir_ratio clks top_module is_report_ob_at autogroup_dir increment_num} {
    puts "Compiling with clock ratio: $clk_ratio"
    global base_clk_period
    reset_design
    # /* -------------------------------------------------------------------------- */
    # /*                              设置svf和vsdc文件路径                           */
    # /* -------------------------------------------------------------------------- */
    set_svf $dump_dir_ratio/$top_module.svf
    set_vsdc $dump_dir_ratio/$top_module.vsdc
    # /* -------------------------------------------------------------------------- */
    # /*                          如果首次综合，设置时钟周期为10000000                 */
    # /* -------------------------------------------------------------------------- */
    # set_max_area 0.0
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i" 
            create_clock -name $clock_name -period $clk_period $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
        report_clocks
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    # /* -------------------------------------------------------------------------- */
    # /*                                      autoweight                            */
    # /* -------------------------------------------------------------------------- */
    # 从 ${autogroup_dir}/* 读取所有以.json结尾的文件，根据文件数量创建若干个group
    set json_files [glob -directory $autogroup_dir -tails "*.json"]
    if { [llength $json_files] == 0 } {
        error "No JSON files found in directory: $autogroup_dir"
    }
    # 对json_files进行排序，确保按group_0, group_1, group_2的顺序处理
    set json_files [lsort $json_files]
    puts "Found JSON files: $json_files"
    # 依次读取每个json文件，创建group，group名称为autogroup0, autogroup1, ...
    set counter 0
    set weights_list {5 3 2 1 0.00 0.00}
    foreach json_file $json_files {
        # 这里的json_file现在只包含文件名，你需要重新构建完整路径
        set full_path_file [file join $autogroup_dir $json_file]
        puts "Processing file: $full_path_file"
        set endpoint_importance [read_endpoints_from_file "$full_path_file"]
        create_smart_group 0.00 1.00 $endpoint_importance [lindex $weights_list $counter] "autoweight_${counter}"
        incr counter
    }
    # /* -------------------------------------------------------------------------- */
    # /*                           设置基础约束                                      */
    # /* -------------------------------------------------------------------------- */
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
    # /* -------------------------------------------------------------------------- */
    # /*                            进行综合                                         */
    # /* -------------------------------------------------------------------------- */
    set total_runtime 0.0
    compile -ungroup_all -map_effort high
    set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    for {set i 0} {$i < $increment_num} {incr i} {
        compile -incremental -map_effort high
        set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                    保存综合的网表和endpoint的信息                            */
    # /* -------------------------------------------------------------------------- */
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    check_timing
    if { $is_report_ob_at==1 } {
        generate_timing_json_batch_ob "$dump_dir_ratio"
    } else {
        generate_timing_json_batch "$dump_dir_ratio"
    }
    set_svf off
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的qor                                    */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks $clk_period
    set ground_qor_mesg [get_qor_mesg]
    set area_used [get_area]
    set qor_mesg [get_qor_mesg]
    set real_clk_period [get_min_clk_period_ob $clk_period]
    # /* -------------------------------------------------------------------------- */
    # /*                          如果是首次综合则保存为base_clk                      */
    # /* -------------------------------------------------------------------------- */
    if { [string equal $clk_ratio "base"] && ($base_clk_period <= 0) } {
        set real_clk_period [get_min_clk_period_ob $clk_period]
        set base_clk_period [expr {[lindex $real_clk_period 0] + [lindex $real_clk_period 1]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的ground qor                             */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks 0.0
    set ground_qor_mesg [get_qor_mesg]
    # /* -------------------------------------------------------------------------- */
    return "clk_ratio: $clk_ratio, clk_period: $clk_period, \n    real_clk_period: \[$real_clk_period\], \n        in2reg: \[[lindex $qor_mesg 0], [lindex $qor_mesg 4], [lindex $qor_mesg 8]\], \n        reg2out: \[[lindex $qor_mesg 1], [lindex $qor_mesg 5], [lindex $qor_mesg 9]\], \n        in2out: \[[lindex $qor_mesg 2], [lindex $qor_mesg 6], [lindex $qor_mesg 10]\], \n        reg2reg: \[[lindex $qor_mesg 3], [lindex $qor_mesg 7], [lindex $qor_mesg 11]\], \n        wns: \[[lindex $qor_mesg 13]\], tns: \[[lindex $qor_mesg 14]\], \n    ground:\n        wns: \[[lindex $ground_qor_mesg 13]\], tns: \[[lindex $ground_qor_mesg 14]\],\n    cpu_runtime: \[$total_runtime\], area: $area_used"
}

proc compile_in_randomgroup {clk_ratio dump_dir_ratio clks top_module is_report_ob_at group_num increment_num} {
    puts "Compiling with clock ratio: $clk_ratio"
    global base_clk_period
    reset_design
    # /* -------------------------------------------------------------------------- */
    # /*                              设置svf和vsdc文件路径                           */
    # /* -------------------------------------------------------------------------- */
    set_svf $dump_dir_ratio/$top_module.svf
    set_vsdc $dump_dir_ratio/$top_module.vsdc
    # /* -------------------------------------------------------------------------- */
    # /*                          如果首次综合，设置时钟周期为10000000                 */
    # /* -------------------------------------------------------------------------- */
    # set_max_area 0.0
    set clk_period 10000000.0
    if { $clk_ratio != "base" } {
        set clk_period [expr {$base_clk_period * $clk_ratio}]
    }
    if { [info exists clks] && [llength $clks] > 0 } {
        # 初始化时钟计数器
        set i 0
        # 遍历 clks 列表并创建时钟
        foreach clk_port $clks {
            set clock_name "clk$i" 
            create_clock -name $clock_name -period $clk_period $clk_port
            set_dont_touch_network [get_clocks $clock_name]
            set_drive 0 $clk_port
            incr i
        }
        report_clocks
    } else {
        puts "Warning: Clock definition skipped. Either 'clks' list is empty/undefined or 'base_clk_period' is undefined."
    }
    # /* -------------------------------------------------------------------------- */
    # /*                                    randomgroup                             */
    # /* -------------------------------------------------------------------------- */
    create_random_group $group_num
    # /* -------------------------------------------------------------------------- */
    # /*                           设置基础约束                                      */
    # /* -------------------------------------------------------------------------- */
    set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]
    set_load 2.308 [get_ports -filter {direction == out}]
    set_output_delay 0.0 [get_ports -filter {direction == out}] -clock [all_clocks]
    set_input_delay 0.0 [get_ports -filter {direction == in}] -clock [all_clocks]
    group_path -from [all_inputs] -to [all_registers] -name in2reg_paths
    group_path -from [all_inputs] -to [all_outputs] -name in2out_paths
    group_path -from [all_registers] -to [all_outputs] -name reg2out_paths
    # /* -------------------------------------------------------------------------- */
    # /*                            进行综合                                         */
    # /* -------------------------------------------------------------------------- */
    set total_runtime 0.0
    compile -ungroup_all -map_effort high
    set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    for {set i 0} {$i < $increment_num} {incr i} {
        compile -incremental -map_effort high
        set total_runtime [expr {$total_runtime + [lindex [get_qor_mesg] 12]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                    保存综合的网表和endpoint的信息                            */
    # /* -------------------------------------------------------------------------- */
    write -hierarchy -format verilog -output "$dump_dir_ratio/$top_module.vg"
    check_timing
    if { $is_report_ob_at==1 } {
        generate_timing_json_batch_ob "$dump_dir_ratio"
    } else {
        generate_timing_json_batch "$dump_dir_ratio"
    }
    set_svf off
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的qor                                    */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks $clk_period
    set ground_qor_mesg [get_qor_mesg]
    set area_used [get_area]
    set qor_mesg [get_qor_mesg]
    set real_clk_period [get_min_clk_period_ob $clk_period]
    # /* -------------------------------------------------------------------------- */
    # /*                          如果是首次综合则保存为base_clk                      */
    # /* -------------------------------------------------------------------------- */
    if { [string equal $clk_ratio "base"] && ($base_clk_period <= 0) } {
        set real_clk_period [get_min_clk_period_ob $clk_period]
        set base_clk_period [expr {[lindex $real_clk_period 0] + [lindex $real_clk_period 1]}]
    }
    # /* -------------------------------------------------------------------------- */
    # /*                            保存综合的ground qor                             */
    # /* -------------------------------------------------------------------------- */
    reset_default_constrains $clks 0.0
    set ground_qor_mesg [get_qor_mesg]
    # /* -------------------------------------------------------------------------- */
    return "clk_ratio: $clk_ratio, clk_period: $clk_period, \n    real_clk_period: \[$real_clk_period\], \n        in2reg: \[[lindex $qor_mesg 0], [lindex $qor_mesg 4], [lindex $qor_mesg 8]\], \n        reg2out: \[[lindex $qor_mesg 1], [lindex $qor_mesg 5], [lindex $qor_mesg 9]\], \n        in2out: \[[lindex $qor_mesg 2], [lindex $qor_mesg 6], [lindex $qor_mesg 10]\], \n        reg2reg: \[[lindex $qor_mesg 3], [lindex $qor_mesg 7], [lindex $qor_mesg 11]\], \n        wns: \[[lindex $qor_mesg 13]\], tns: \[[lindex $qor_mesg 14]\], \n    ground:\n        wns: \[[lindex $ground_qor_mesg 13]\], tns: \[[lindex $ground_qor_mesg 14]\],\n    cpu_runtime: \[$total_runtime\], area: $area_used"
}

proc read_endpoints_from_file {file_path} {
    # 检查文件是否存在
    if {![file exists $file_path]} {
        error "File not found: $file_path"
    }

    # 读取文件内容
    set file_id [open $file_path r]
    set content [read $file_id]
    close $file_id

    # 移除首尾的大括号和所有空白字符
    set content [string trim $content "{} \n\t"]

    set endpoint_list {}

    # 使用正则表达式匹配所有的 "key" : "value" 对
    set pattern {(?s)"(.*?)"\s*:\s*"(.*?)"}
    set matches [regexp -all -inline -expanded -- $pattern $content]

    # 遍历每个匹配的键值对
    foreach {match key value_str} $matches {
        # 将值字符串分割成一个列表
        set value_list [split $value_str " "]
        
        # 将键和值列表作为子列表添加到主列表中
        lappend endpoint_list [list $key $value_list]
    }

    # 按值列表的第一个元素（value[0]）进行降序排序
    # -real 确保按浮点数排序
    # -index {1 0} 排序依据是子列表的第2个元素（索引1）的第1个元素（索引0）
    # -decreasing 使排序结果为降序（从大到小）
    set sorted_list [lsort -real -index {1 0} -decreasing $endpoint_list]
    
    return $sorted_list
}

proc generate_kpath_timing_json_batch {output_file k} {
    set all_endpoints_kpath_timing_dict [dict create]
    set endpoint2found_path_num [dict create]

    set all_register_D [all_registers -data_pins]
    set all_register_D_list [collection_to_list $all_register_D]
    set all_register_CK [all_registers -clock_pins]

    #第一次先保证每个endpoint都有一条路径
    for {set i 0} {$i < [llength $all_register_D_list]} {incr i} {
        set end_point [lindex $all_register_D_list $i]
        set all_paths [get_timing_paths -from $all_register_CK -to $end_point -nworst $k -delay_type max -max_paths $k]
        if {[sizeof_collection $all_paths] == 0} {
            puts "WARNING: No timing path found for endpoint: $end_point in the first pass."
        }
        puts "Get all_paths [sizeof_collection $all_paths] for endpoint: $end_point in the first pass."
        foreach_in_collection path $all_paths {
            set end_point_pin [get_attribute $path endpoint]
            set end_point_name [get_object_name $end_point_pin]
            set start_point_name [get_object_name [get_attribute $path startpoint]]
            set path_idx 0
            # 检查end_point_name是否在endpoint2found_path_num中
            if {[dict exists $endpoint2found_path_num $end_point_name]} {
                set found_path_num [dict get $endpoint2found_path_num $end_point_name]
                set path_idx $found_path_num
                if {$found_path_num >= $k} {
                    continue
                } else {
                    dict set endpoint2found_path_num $end_point_name [expr {$found_path_num + 1}]
                }
            } else {
                dict set endpoint2found_path_num $end_point_name 1
            }
            # 收集路径数据：end_arrival、path_required、path_slack、start_point_name、path_total_MF_transition、path_total_MR_transition、path_total_capacitance、path_visited
            set points [get_attribute $path points]

            set path_arrival [get_attribute $path arrival]
            set path_required [get_attribute $path required]
            set path_slack [get_attribute $path slack]

            set path_mesg [collect_path_mesg $path]
            set path_total_MF_transition [lindex $path_mesg 0]
            set path_total_MR_transition [lindex $path_mesg 1]
            set path_total_capacitance [lindex $path_mesg 2]
            set path_visited [lindex $path_mesg 3]

            set endpoint_data [list $path_arrival $path_required $path_slack $start_point_name $path_total_MF_transition $path_total_MR_transition $path_total_capacitance $path_visited]

            # 存储或更新当前终点的最差路径信息
            dict set all_endpoints_kpath_timing_dict $end_point_name##path$path_idx $endpoint_data
        }
    }

    # # 设置批次大小，可以根据你的设计规模和内存情况进行调整
    # set batch_size 800
    # set total_endpoints [sizeof_collection $all_register_D]
    # set current_index 0
    # puts "Total endpoints to process: $total_endpoints"
    # while {$current_index < $total_endpoints} {
    #     # 获取当前批次的终点
    #     set end_index [expr {$current_index + $batch_size}]
    #     if {$end_index > $total_endpoints} {
    #         set end_index $total_endpoints
    #     }

    #     set current_batch_endpoints [lrange $all_register_D_list $current_index [expr {$end_index-1}] ]
    #     puts "Processing endpoints $current_index to [expr {$end_index-1}]..."

    #     # 一次性获取当前批次所有终点的最差路径，最多20条路径
    #     set current_paths [get_timing_paths -from $all_register_CK -to $current_batch_endpoints -nworst $k -delay_type max -max_paths [expr { [llength $current_batch_endpoints]*20} ] ]
    #     puts "Get current_paths [sizeof_collection $current_paths]..."

    #     # --- 新增的检查逻辑开始 ---
    #     # 获取所有找到的路径的终点，并放入一个哈希表或列表中以便快速查找
    #     set found_path_endpoints [dict create]
    #     foreach_in_collection path $current_paths {
    #         set end_point_pin [get_attribute $path endpoint]
    #         dict set found_path_endpoints [get_object_name $end_point_pin] 1
    #     }

    #     # 遍历原始批次终点，检查是否都有对应的路径
    #     foreach target_pin_name $current_batch_endpoints {
    #         if {![dict exists $found_path_endpoints $target_pin_name]} {
    #             puts "WARNING: No timing path found for endpoint: $target_pin_name in this batch."
    #         }
    #     }
    #     # --- 新增的检查逻辑结束 ---

    #     # 遍历路径集合，更新状态
    #     foreach_in_collection path $current_paths {
    #         set end_point_pin [get_attribute $path endpoint]
    #         set end_point_name [get_object_name $end_point_pin]
    #         set start_point_name [get_object_name [get_attribute $path startpoint]]

    #         set path_idx 0
    #         # 检查end_point_name是否在endpoint2found_path_num中
    #         if {[dict exists $endpoint2found_path_num $end_point_name]} {
    #             set found_path_num [dict get $endpoint2found_path_num $end_point_name]
    #             set path_idx $found_path_num
    #             if {$found_path_num >= $k} {
    #                 continue
    #             } else {
    #                 dict set endpoint2found_path_num $end_point_name [expr {$found_path_num + 1}]
    #             }
    #         } else {
    #             dict set endpoint2found_path_num $end_point_name 1
    #         }
    #         # 收集路径数据：end_arrival、path_required、path_slack、start_point_name、path_total_MF_transition、path_total_MR_transition、path_total_capacitance、path_visited
    #         set points [get_attribute $path points]

    #         set path_arrival [get_attribute $path arrival]
    #         set path_required [get_attribute $path required]
    #         set path_slack [get_attribute $path slack]

    #         set path_mesg [collect_path_mesg $path]
    #         set path_total_MF_transition [lindex $path_mesg 0]
    #         set path_total_MR_transition [lindex $path_mesg 1]
    #         set path_total_capacitance [lindex $path_mesg 2]
    #         set path_visited [lindex $path_mesg 3]

    #         set endpoint_data [list $path_arrival $path_required $path_slack $start_point_name $path_total_MF_transition $path_total_MR_transition $path_total_capacitance $path_visited]

    #         # 存储或更新当前终点的最差路径信息
    #         dict set all_endpoints_kpath_timing_dict $end_point_name##path$path_idx $endpoint_data
    #     }
    #     set current_index $end_index
    # }
    # 存储all_endpoints_kpath_timing_dict之前，进行排序，先对##前按字典序，再多##后的数字进行排序
    set sorted_keys [lsort [dict keys $all_endpoints_kpath_timing_dict]]
    set sorted_dict [dict create]
    foreach key $sorted_keys {
        dict set sorted_dict $key [dict get $all_endpoints_kpath_timing_dict $key]
    }
    set all_endpoints_kpath_timing_dict $sorted_dict
    set json_output [dict2json $all_endpoints_kpath_timing_dict]
    set fp [open "$output_file/all_endpoints_kpath_timing_dict.json" w]
    puts $fp $json_output
    close $fp

    return 1
}

proc collect_path_mesg {target_path} {
    set points [get_attribute $target_path points]
    set path_total_MF_transition 0.0
    set path_total_MR_transition 0.0
    set path_total_capacitance 0.0
    set path_visited [list ]
    foreach_in_collection point $points {
        set related_pin [get_attribute $point object]
        set related_pin_name [get_object_name $related_pin]
        set direction [get_attribute $related_pin direction]
        if {$direction != "in"} {
            set path_visited [lappend path_visited [get_attribute $related_pin full_name]]
            continue
        }
        set path_total_MF_transition [expr {$path_total_MF_transition + [get_attribute $related_pin driver_fall_transition_max]}]
        set path_total_MR_transition [expr {$path_total_MR_transition + [get_attribute $related_pin driver_rise_transition_max]}]
        set path_total_capacitance [expr {$path_total_capacitance + [get_attribute $related_pin pin_capacitance_max]}]
    }
    return [list $path_total_MF_transition $path_total_MR_transition $path_total_capacitance $path_visited]
}