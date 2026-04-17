# -*- coding: utf-8 -*-

import os

ckts = [
'adder',
'arbiter',
'bar',
'cavlc',
'ctrl',
'dec',
'div',
'i2c',
'int2float',
'log2',
'max',
'mem',
'multiplier',
'priority',
'router',
'sin',
'sqrt',
'square',
'voter'
]

for ckt in ckts:
    # cmd = 'sis -x -c \"read_library data/genlib/mcnc.genlib; read_blif mapped/' + ckt + '_back.blif; print_map_stats; print_delay -a -p 1\" | grep -e \"Area\" -e \"arrival\"'
    # cmd = 'sis -x -c \"read_library data/genlib/mcnc.genlib; read_blif mapped/' + ckt + '_small_delay.blif; print_map_stats; print_delay -a -p 1\" | grep -e \"Area\" -e \"arrival\"'
    # cmd = 'sis -x -c \"read_library data/genlib/mcnc.genlib; read_blif data/epfl/' + ckt + '_gate.blif; print_map_stats; print_delay -a -p 1\" | grep -e \"Area\" -e \"arrival\"'
    # cmd = 'sis -x -c \"read_blif ' + ckt + '_gate_sop.blif; write_blif ' + ckt + '.blif\"'
    cmd = '/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/ANS-VECBEE/ans-vecbee.out -f data/epfl/' + ckt + '.blif -g  /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7sc7p5t_RVT_TT_nldm.genlib -e 0.05 -n 10000 > log/' + ckt + '.log &'
    print(cmd)
    # os.system(cmd)
