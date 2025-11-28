global auto_path

# /* -------------------------------------------------------------------------- */
# /*                                    加载工艺库                               */
# /* -------------------------------------------------------------------------- */
set_app_var search_path [list \
    . \
    /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/pdk \
    /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/pdk/asap7sc7p5t \
]

set_app_var target_library [list \
    asap7_clean.db
]
set_app_var link_library [list \
    asap7_clean.db
]
set_dont_use asap7sc7p5t_22b_AO_RVT_SS_170906/FAx1_ASAP7_75t_R
set_dont_use asap7sc7p5t_22b_AO_RVT_SS_170906/HAxp5_ASAP7_75t_R


# /* -------------------------------------------------------------------------- */
# /*                                   读取sog网表                               */
# /* -------------------------------------------------------------------------- */
set_host_options -max_cores 1
set_app_var verilogout_no_tri true
analyze -f verilog $rtl_list
elaborate $top_module
link

# 设置优化目标为时序
set_max_delay 0 -from [all_inputs] -to [all_outputs]

compile
write -hierarchy -format verilog -output $dump_netlist_path
exit
