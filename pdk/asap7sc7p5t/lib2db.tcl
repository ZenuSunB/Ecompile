
enable_write_lib_mode
set lib_dir "/data0/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t"
set db_dir "/data0/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t"
set files [split [glob ${lib_dir}/*.lib] " "]

foreach file $files {
        read_lib $file
        set libname [lindex [split [lindex [split $file "/"] [expr [llength [split $file "/"]]-1]] "."] 0]
        write_lib -format verilog -output ${db_dir}/${libname}.v $libname
        remove_design
    }
list_libs
exit

