#include "libkahypar_wrapper.h"  
#include <stdlib.h>  
  
//   KAHYPAR_API kahypar_hypergraph_t* kahypar_create_hypergraph(const kahypar_partition_id_t num_blocks,
//                                                             const kahypar_hypernode_id_t num_vertices,
//                                                             const kahypar_hyperedge_id_t num_hyperedges,
//                                                             const size_t* hyperedge_indices,
//                                                             const kahypar_hyperedge_id_t* hyperedges,
//                                                             const kahypar_hyperedge_weight_t* hyperedge_weights,
//                                                             const kahypar_hypernode_weight_t* vertex_weights);

// KAHYPAR_API void kahypar_set_fixed_vertices(kahypar_hypergraph_t* hypergraph,
//                                             const kahypar_partition_id_t* fixed_vertex_blocks);

// KAHYPAR_API void kahypar_partition_hypergraph(kahypar_hypergraph_t* kahypar_hypergraph,
//                                               const kahypar_partition_id_t num_blocks,
//                                               const double epsilon,
//                                               kahypar_hyperedge_weight_t* objective,
//                                               kahypar_context_t* kahypar_context,
//                                               kahypar_partition_id_t* partition);

// KAHYPAR_API kahypar_hyperedge_weight_t kahypar_cut_objective(const kahypar_hypergraph_t* kahypar_hypergraph);

void KAHYPAR_PartRecursive(int nvtxs, int nhedges, int *vwgts, 
                           size_t *eptr, int *eind, int *hewgts, 
                           int nparts, int nbfactor, int *options, 
                           int *part, int *edgecnt) {
    
    // 1.a. 创建并配置 KaHyPar 上下文
    kahypar_context_t* context = kahypar_context_new();
    kahypar_configure_context_from_file(context, "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/third/kahypar-master/config/cut_kKaHyPar_sea20.ini");
    
    kahypar_partition_id_t* fixed_vertices = NULL; 

    // 2. 创建超图
    kahypar_hypergraph_t* hypergraph = kahypar_create_hypergraph(
        nparts,
        nvtxs,
        nhedges,
        eptr, // 假设 eptr 已经是正确的 size_t*
        (kahypar_hyperedge_id_t*)eind,
        (kahypar_hyperedge_weight_t*)hewgts,
        (kahypar_hypernode_weight_t*)vwgts
    );
    
    // 3. 处理固定顶点
    if (options[0] == 1 && part != NULL && options[6] == 1) { // 检查 options[6]
        
        // 这里是分配内存，而不是声明
        fixed_vertices = (kahypar_partition_id_t*)malloc(nvtxs * sizeof(kahypar_partition_id_t));
        
        for (int i = 0; i < nvtxs; i++) {
            // part[i] 包含初始划分：关键节点在分区0，其他在分区1
            fixed_vertices[i] = part[i]; // 固定到指定分区
        }
        
        kahypar_set_fixed_vertices(hypergraph, fixed_vertices);
    }
    
    // 4. 执行划分
    kahypar_hyperedge_weight_t objective = 0;
    double epsilon = nbfactor / 100.0;
    
    kahypar_partition_hypergraph(
        hypergraph,
        nparts,
        epsilon,
        &objective,
        context,
        part
    );
    
    // 5. 获取 cut 值
    *edgecnt = kahypar_cut_objective(hypergraph);
    
    // 6. 清理资源
    if (fixed_vertices) {
        free(fixed_vertices);
    }
    kahypar_hypergraph_free(hypergraph);
    kahypar_context_free(context);
}