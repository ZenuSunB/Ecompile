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

- Egraph节点成本建模 ------ 建模误差高，效果有限，线性成本函数难以反映综合复杂性

- 为什么在提取时，在Eclass中对相等成本Enode进行更新时，造成性能下降

- E-tailor
- 重写算法在时间和效率之间存在权衡困境：无限制的规则匹配耗时并产生大量低质解，为后续实现高效的提取算法形成了挑战 -------------> E-tailor 基于choice-network开始改写
- 提取算法存在提取次优问题，在改写中挖掘出的丰富等价类中潜在的高质量解被启发式提取算法丢弃，造成最后综合结果PPA的次优 -------------> Beam-extraction 为每个E-Class保留多个E-node，导出choice-network进行改写



- 先实现external input don't care



cp /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/ori.eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/als.eqn

for iter in {1..10}; do
    echo "Iteration: ${iter}"
    abc -c "sasimi_baseline_sat -m 3 -v -R 8196 -k 100 \
            -p /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/counterexamples.pat \
            -g /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/ori.eqn \
            -o /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/als.eqn \
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/als.eqn \
            /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/saturated.txt;"
    abc -c "read_scl /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/asap7_clean.scl; \
            read_eqn /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works_temp/ISCAS85/c1355/0/als.eqn; \
            strash; \
            ps; \
            if -K 6 -g -C 8; \
            dch; map; topo; buffer; upsize; dnsize; stime;"
done