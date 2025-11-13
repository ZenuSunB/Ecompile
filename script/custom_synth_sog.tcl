###############################
# Reading SC Schema
###############################

source ./sc_manifest.tcl

yosys echo on

###############################
# Schema Adapter
###############################

set sc_tool yosys
set sc_step [sc_cfg_get arg step]
set sc_index [sc_cfg_get arg index]
set sc_flow [sc_cfg_get option flow]
set sc_task [sc_cfg_get flowgraph $sc_flow $sc_step $sc_index task]
set sc_refdir [sc_cfg_tool_task_get refdir]

####################
# DESIGNER's CHOICE
####################

set sc_design [sc_top]
set sc_flow [sc_cfg_get option flow]
set sc_optmode [sc_cfg_get option optmode]
set sc_pdk [sc_cfg_get option pdk]

########################################################
# Helper function
########################################################

source "$sc_refdir/procs.tcl"

####################
# DESIGNER's CHOICE
####################

set sc_logiclibs [sc_get_asic_libraries logic]
set sc_macrolibs [sc_get_asic_libraries macro]

# set sc_libraries [sc_cfg_tool_task_get {file} synthesis_libraries]
set sc_libraries [list "/data1/home/sunbin/workspace/constrain_sensor/pdk_data/nangate45_SOG.lib"]

if { [sc_cfg_tool_task_exists {file} synthesis_libraries_macros] } {
    set sc_macro_libraries \
        [sc_cfg_tool_task_get {file} synthesis_libraries_macros]
} else {
    set sc_macro_libraries []
}
set sc_mainlib [lindex $sc_logiclibs 0]

set sc_blackboxes []
foreach lib $sc_macrolibs {
    if { [sc_cfg_exists library $lib output blackbox verilog] } {
        foreach lib_f [sc_cfg_get library $lib output blackbox verilog] {
            lappend sc_blackboxes $lib_f
        }
    }
}
########################################################
# Read Libraries
########################################################

foreach lib_file "$sc_libraries $sc_macro_libraries" {
    yosys read_liberty -overwrite -setattr liberty_cell -lib $lib_file
    yosys read_liberty -overwrite -setattr liberty_cell \
        -unit_delay -wb -ignore_miss_func -ignore_buses $lib_file
}
foreach bb_file $sc_blackboxes {
    yosys log "Reading blackbox model file: $bb_file"
    yosys read_verilog -setattr blackbox -sv $bb_file
}

# Before working on the design, we mask out any module supplied via
# `blackbox_modules`. This allows synthesis of parts of the design without having
# to modify the input RTL.
if { [sc_cfg_tool_task_exists var blackbox_modules] } {
    foreach bb [sc_cfg_tool_task_get var blackbox_modules] {
        foreach module [get_modules $bb] {
            yosys log "Blackboxing module: $module"
            yosys blackbox $module
        }
    }
}

########################################################
# Design Inputs
########################################################

set input_verilog "inputs/$sc_design.v"
if { ![file exists $input_verilog] } {
    set input_verilog "inputs/$sc_design.sv"
    if { ![file exists $input_verilog] } {
        set input_verilog []
        if { [sc_cfg_exists input rtl systemverilog] } {
            lappend input_verilog {*}[sc_cfg_get input rtl systemverilog]
        }
        if { [sc_cfg_exists input rtl verilog] } {
            lappend input_verilog {*}[sc_cfg_get input rtl verilog]
        }
    }
}

if { [lindex [sc_cfg_tool_task_get var use_slang] 0] == "true" && [sc_load_plugin slang] } {
    # This needs some reordering of loaded to ensure blackboxes are handled
    # before this
    set slang_params []
    if { [sc_cfg_exists option param] } {
        dict for {key value} [sc_cfg_get option param] {
            lappend slang_params -G "${key}=${value}"
        }
    }
    yosys read_slang \
        -D SYNTHESIS \
        --keep-hierarchy \
        --ignore-assertions \
        --allow-use-before-declare \
        --top $sc_design \
        {*}$slang_params \
        {*}$input_verilog
    yosys setattr -unset init
} else {
    # Use -noblackbox to correctly interpret empty modules as empty,
    # actual black boxes are read in later
    # https://github.com/YosysHQ/yosys/issues/1468
    yosys read_verilog -noblackbox -sv {*}$input_verilog

    ########################################################
    # Override top level parameters
    ########################################################

    sc_apply_params
}

####################
# Helper functions
####################
proc preserve_modules { } {
    global sc_cfg
    global sc_tool
    global sc_task

    if { [sc_cfg_tool_task_exists var preserve_modules] } {
        foreach pmodule [sc_cfg_tool_task_get var preserve_modules] {
            foreach module [get_modules $pmodule] {
                yosys log "Preserving module hierarchy: $module"
                yosys select -module $module
                yosys setattr -mod -set keep_hierarchy 1
                yosys select -clear
            }
        }
    }
}

proc get_modules { { find "*" } } {
    yosys echo off
    set modules_ls [yosys tee -q -s result.string ls]
    yosys echo on
    # Grab only the modules and not the header and footer
    set modules [list]
    foreach module [lrange [split $modules_ls \n] 2 end-1] {
        set module [string trim $module]
        if { [string length $module] == 0 } {
            continue
        }
        lappend modules $module
    }
    set modules [lsearch -all -inline $modules $find]
    if { [llength $modules] == 0 } {
        yosys log "Warning: Unable to find modules matching: $find"
    }
    return [lsort $modules]
}

proc sc_annotate_gate_cost_equivalent { } {
    yosys cellmatch -derive_luts =A:liberty_cell
    # find a reference nand2 gate
    set found_cell ""
    set found_cell_area ""
    # iterate over all cells with a nand2 signature
    yosys echo off
    set nand2_cells [yosys tee -q -s result.string select -list-mod =*/a:lut=4'b0111 %m]
    yosys echo on
    foreach cell $nand2_cells {
        if { ![rtlil::has_attr -mod $cell area] } {
            puts "WARNING: Cell $cell missing area information"
            continue
        }
        set area [rtlil::get_attr -string -mod $cell area]
        if { $found_cell == "" || $area < $found_cell_area } {
            set found_cell $cell
            set found_cell_area $area
        }
    }
    if { $found_cell == "" } {
        set found_cell_area 1
        puts "WARNING: reference nand2 cell not found, using $found_cell_area as area"
    } else {
        puts "Using nand2 reference cell ($found_cell) with area: $found_cell_area"
    }

    # convert the area on all Liberty cells to a gate number equivalent
    yosys echo off
    set cells [yosys tee -q -s result.string select -list-mod =A:area =A:liberty_cell %i]
    yosys echo on
    foreach cell $cells {
        set area [rtlil::get_attr -mod -string $cell area]
        set gate_eq [expr { int(max(1, ceil($area / $found_cell_area))) }]
        puts "Setting gate_cost_equivalent for $cell as $gate_eq"
        rtlil::set_attr -mod -uint $cell gate_cost_equivalent $gate_eq
    }
}

#########################
# Schema helper functions
#########################

proc sc_has_tie_cell { type } {
    upvar sc_cfg sc_cfg
    upvar sc_mainlib sc_mainlib
    upvar sc_tool sc_tool

    return [expr {
        [sc_cfg_exists library $sc_mainlib option {var} yosys_tie${type}_cell] &&
        [sc_cfg_exists library $sc_mainlib option {var} yosys_tie${type}_port]
    }]
}

proc sc_get_tie_cell { type } {
    upvar sc_cfg sc_cfg
    upvar sc_mainlib sc_mainlib
    upvar sc_tool sc_tool

    set cell \
        [lindex [sc_cfg_get library $sc_mainlib option {var} yosys_tie${type}_cell] 0]
    set port \
        [lindex [sc_cfg_get library $sc_mainlib option {var} yosys_tie${type}_port] 0]

    return "$cell $port"
}

proc has_buffer_cell { } {
    upvar sc_cfg sc_cfg
    upvar sc_mainlib sc_mainlib
    upvar sc_tool sc_tool

    return [expr {
        [sc_cfg_exists library $sc_mainlib option {var} yosys_buffer_cell] &&
        [sc_cfg_exists library $sc_mainlib option {var} yosys_buffer_input] &&
        [sc_cfg_exists library $sc_mainlib option {var} yosys_buffer_output]
    }]
}

proc get_buffer_cell { } {
    upvar sc_cfg sc_cfg
    upvar sc_mainlib sc_mainlib
    upvar sc_tool sc_tool

    set cell [lindex [sc_cfg_get library $sc_mainlib option {var} yosys_buffer_cell] 0]
    set in [lindex [sc_cfg_get library $sc_mainlib option {var} yosys_buffer_input] 0]
    set out [lindex [sc_cfg_get library $sc_mainlib option {var} yosys_buffer_output] 0]

    return "$cell $in $out"
}

########################################################
# Synthesis
########################################################

# Although the `synth` command also runs `hierarchy`, we run it here without the
# `-check` flag first in order to resolve parameters before looking for missing
# modules. This works around the fact that Surelog doesn't pickle modules that
# are instantiated inside generate blocks that will get eliminated. This seems
# to give us the same behavior as passing the `-defer` flag to read_verilog, but
# `-defer` gave us different post-synth results on one of our test cases (while
# this appears to result in no differences). Note this must be called after the
# read_liberty calls for it to not affect synthesis results.
yosys hierarchy -top $sc_design

# Specify hierarchy separator
# modified 
yosys scratchpad -set flatten.separator _

# Start synthesis
yosys synth -flatten -top $sc_design
yosys proc
yosys opt

yosys delete {*/t:$print}
yosys chformal -remove

########################################################
# Technology Mapping
########################################################
yosys rename -wire t:$*DFF*

set dfflibmap_dont_use []
foreach lib "$sc_logiclibs $sc_macrolibs" {
    foreach cell [sc_cfg_get library $lib asic cells dontuse] {
        lappend dfflibmap_dont_use -dont_use $cell
    }
}
set dfflibmap_liberty []
foreach lib_file "$sc_libraries $sc_macro_libraries" {
    lappend dfflibmap_liberty "-liberty" $lib_file
}

yosys dfflibmap {*}$dfflibmap_dont_use {*}$dfflibmap_liberty


source "$sc_refdir/syn_strategies.tcl"

set script ""
set sc_strategy [sc_cfg_tool_task_get var strategy]
if { [string length $sc_strategy] == 0 } {
    # Do nothing
} elseif { [dict exists $syn_strategies $sc_strategy] } {
    set script [dict get $syn_strategies $sc_strategy]
} elseif { [string match "+*" $sc_strategy] } {
    # ABC script passthrough
    set script $sc_strategy
} else {
    yosys log "Warning: no such synthesis strategy $sc_strategy"
}

set abc_args []
if { $script != "" } {
    lappend abc_args "-script" $script
}
foreach lib_file $sc_libraries {
    lappend abc_args "-liberty" $lib_file
}
set abc_dont_use []
foreach lib "$sc_logiclibs $sc_macrolibs" {
    foreach group "dontuse hold clkbuf clkgate clklogic" {
        foreach cell [sc_cfg_get library $lib asic cells $group] {
            lappend abc_dont_use -dont_use $cell
        }
    }
}

set fp [open "reports/abc.commands" w]
puts $fp "yosys abc {*}$abc_args {*}$abc_dont_use"
close $fp

yosys abc {*}$abc_args {*}$abc_dont_use
# yosys opt
yosys clean
########################################################
# Cleanup
########################################################
yosys setundef -zero
yosys splitnets
yosys clean -purge
set stat_libs []
foreach lib_file "$sc_libraries $sc_macro_libraries" {
    lappend stat_libs "-liberty" $lib_file
}

# turn off echo to prevent the stat command from showing up in the json file
yosys echo off
yosys tee -o ./reports/stat.json stat -json -top $sc_design {*}$stat_libs
yosys echo on
########################################################
# Write Netlist
########################################################
yosys write_verilog -noattr -noexpr -nohex -nodec -nostr -simple-lhs "outputs/${sc_design}.vg"
yosys write_json "outputs/${sc_design}.netlist.json"
