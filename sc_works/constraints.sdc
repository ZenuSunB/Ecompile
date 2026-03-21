# 组合电路约束文件 - PI 到 PO 延迟为 0  
  
# 驱动单元  
set_driving_cell -lib_cell BUFx2_ASAP7_75t_R [get_ports -filter {direction == in}]  
  
# 输出负载  
set_load 2.308 [get_ports -filter {direction == out}]  
  
# 最大延迟约束 - 所有输入到输出路径  
set_max_delay 0 -from [all_inputs] -to [all_outputs]

# 最大面积约束
set_max_area 0 