/* * hmetis.h - 手动从 hmetis 1.5.3 手册中提取的头文件
 * 来源: manual.pdf (1998年11月22日)
 *
 * 将此文件放置在 hmetis 库 (libhmetis.a) 所在的同一目录中。
 */

#ifndef _HMETIS_H_
#define _HMETIS_H_

#ifdef __cplusplus
extern "C" {
#endif

/**
 * @brief 使用递归二分法 (recursive bisection) 对超图进行 k-way 划分。
 * 对应于 'hmetis' 可执行程序 [cite: 437]。
 *
 * @param nvtxs     (int) 节点数 (vertices) [cite: 521]。
 * @param nhedges   (int) 超边数 (hyperedges) [cite: 521]。
 * @param vwgts     (int *) 节点权重数组 (大小: nvtxs)。如果为 NULL，则所有节点权重为1 [cite: 525, 527]。
 * @param eptr      (int *) 超边指针数组 (大小: nhedges + 1) [cite: 528, 529]。
 * @param eind      (int *) 超边节点索引数组 (大小: eptr[nhedges]) [cite: 528, 530, 531]。
 * @param hewgts    (int *) 超边权重数组 (大小: nhedges)。如果为 NULL，则所有超边权重为1 [cite: 534, 536]。
 * @param nparts    (int) 期望的分区数 [cite: 537]。
 * @param ubfactor  (int) 不均衡因子。例如 5 表示允许 5% 的不均衡 [cite: 538, 539]。
 * @param options   (int *) 选项数组 (大小: 9)。options[0]=0 表示使用默认值 [cite: 540, 541]。
 * @param part      (int *) [输出] 存储分区结果的数组 (大小: nvtxs)。part[i] 为节点 i 的分区ID [cite: 570, 571]。
 * @param edgecut   (int *) [输出] 最终的超边切割数 (hyperedge cut) [cite: 589]。
 */
void HMETIS_PartRecursive(
    int nvtxs,
    int nhedges,
    int *vwgts,
    int *eptr,
    int *eind,
    int *hewgts,
    int nparts,
    int ubfactor,
    int *options,
    int *part,
    int *edgecut
);


/**
 * @brief 使用直接 K-way 划分算法对超图进行划分。
 * 对应于 'khmetis' 可执行程序 [cite: 437]。
 *
 * @param nvtxs     (int) 节点数 [cite: 592]。
 * @param nhedges   (int) 超边数 [cite: 592]。
 * @param vwgts     (int *) 节点权重数组 (大小: nvtxs)。如果为 NULL，则所有节点权重为1 [cite: 592]。
 * @param eptr      (int *) 超边指针数组 (大小: nhedges + 1) [cite: 592]。
 * @param eind      (int *) 超边节点索引数组 (大小: eptr[nhedges]) [cite: 592]。
 * @param hewgts    (int *) 超边权重数组 (大小: nhedges)。如果为 NULL，则所有超边权重为1 [cite: 592]。
 * @param nparts    (int) 期望的分区数 [cite: 592]。
 * @param ubfactor  (int) 最大负载不均衡因子 (与 HMETIS_PartRecursive 的定义不同) [cite: 594, 595]。
 * @param options   (int *) 选项数组 (大小: 9)。options[0]=0 表示使用默认值 [cite: 596, 597]。
 * @param part      (int *) [输出] 存储分区结果的数组 (大小: nvtxs) [cite: 621]。
 * @param edgecut   (int *) [输出] 最终的 cut size 或 SOED，取决于 options[3] [cite: 624]。
 */
void HMETIS_PartKway(
    int nvtxs,
    int nhedges,
    int *vwgts,
    int *eptr,
    int *eind,
    int *hewgts,
    int nparts,
    int ubfactor,
    int *options,
    int *part,
    int *edgecut
);

#ifdef __cplusplus
}
#endif

#endif /* _HMETIS_H_ */