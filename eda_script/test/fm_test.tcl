# set verification_auto_session on
set verification_failing_point_limit 100000
guide
setup
# set_host_options -max_cores 16
#step_2a:Read Reference Design
read_db -r /data1/home/sunbin/workspace/constrain_sensor/baseline2/pdk_data/NangateOpenCellLibrary.db
read_verilog -r /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test0/output/itc99_base_sc_sog/15.b17.clock/b17/job0/syn/0/outputs/b17.vg
set_top r:/WORK/b17
#step_2b:Read Implementation Design
read_db -i /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t/asap7sc7p5t_OA_RVT_TT_nldm_211120.db
read_db -i /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t/asap7sc7p5t_SEQ_RVT_TT_nldm_220123.db
read_db -i /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t/asap7sc7p5t_INVBUF_RVT_TT_nldm_211120.db
read_db -i /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t/asap7sc7p5t_SIMPLE_RVT_TT_nldm_211120.db
read_db -i /data1/home/sunbin/workspace/constrain_sensor/pdk/asap7sc7p5t/asap7sc7p5t_AO_RVT_TT_nldm_211120.db
read_verilog -i /data1/home/sunbin/workspace/constrain_sensor/pre_experiments/test2/output/itc99_tight_netlist/15.b17.clock/clk_ratio_1.0/b17.vg
set_top i:/WORK/b17
#step_3:set up

 
#step_4 & 5:Match and verify
match
report_matched > /data1/home/sunbin/workspace/constrain_sensor/script/tmp/matched.rpt
report_unmatched > /data1/home/sunbin/workspace/constrain_sensor/script/tmp/unmatched.rpt
report_black_boxes > /data1/home/sunbin/workspace/constrain_sensor/script/tmp/black_box
 
verify
report_failing > /data1/home/sunbin/workspace/constrain_sensor/script/tmp/failing.rpt
save_session ./formal -replace  

# /usr/synopsys/fm-K-2015.06-SP4/bin/fm_shell -f