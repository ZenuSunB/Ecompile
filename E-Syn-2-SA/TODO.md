# TODO
- 为什么饱和有时候search time过长，并且是几何式时间增长 
- 尝试引导式饱和
- 将子图改写和egg深度集成，避免I/O开销
- 萃取算法的改进方法
- Abc_SclAddSharedFanouts的重要性
- 大图例如hyp上，timing优化出现delay-base远优于slack-base方法 ------- 出现buffer菊花链
- 宽松时序裕量子图提取和面向面积优化的改写方法


- 为什么子图改写优于全图改写 ----- 为什么时序更好:
                                    1) 全图最大表达式深度和关键路径表达式深度存在不匹配,对全图进行改写错过关键路径; 
                                    2) 饱和阶段规则管理器对"规则匹配泛滥"进行限制以优化性能,造成了全图改写时优化空间缩小,错过优质解
                                 为什么面积更好:
                                    1) 全图对整个电路进行深度上的压缩,造成了非关键路径上的表达式增加了面积; 

- 为什么迭代式子图改写会在关键路径上改写出巨量扇出 ------ 没进行unbuffer

- Egraph节点成本建模

/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl
read -m /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/cache/EPFL_hyp.v
topo
write_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test/test.eqn
stime
sample_critical_paths_with_anchors -N 5 -A 2 -v /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test
cec /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test/test.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/test/pure_sop_network.eqn