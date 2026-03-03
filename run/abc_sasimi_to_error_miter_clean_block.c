// ----------------------------------------查找SASIM等价点 begin------------------------------------------
// ===========================================================================
// 1. 数据结构与配置
// ===========================================================================
typedef struct Sasimi_Cand_t_ {
    Abc_Obj_t * pTarg;      // 目标节点 (Pseudo-PO)
    Abc_Obj_t * pSub;       // 替身节点 (Pseudo-PO)
    int         Type;       // 2: BUF (同相), 3: INV (反相)
    int         Gain;       // 面积收益
    int         ErrorVal;   // 误差值 (Hamming Distance)
    double      Score;      // 排序分数
} Sasimi_Cand_t;

typedef struct Sasimi_Params_t_ {
    int    nPatterns;       // 总仿真 Pattern 数 (R + 外部)
    int    nMinGain;        // 最小收益 (-t)
    int    nMinLevelDiff;    // 最小level距离 (-d)
    int    nMaxError;       // 最大允许误差 (-m)
    int    nTopK;           // 保留前 K 个 (-k)
    int * pExtPatterns;    // [新增] 外部 Pattern 数组 (0/1)
    int    nExtPatNum;      // [新增] 外部 Pattern 的行数
    int    nTotalPis;       // Pattern 文件的列宽 (Golden PI 数量)
} Sasimi_Params_t;

typedef struct Sasimi_Odc_t_ {
    int nWords;
    // 存储受影响 PO 的 Flip Error Mask (Sim_Flip ^ Gold)
    Vec_Ptr_t * vFlipMasks; 
    // 存储受影响 PO 的 Base Error Mask (Sim_Base ^ Gold)
    Vec_Ptr_t * vBaseMasks;
} Sasimi_Odc_t;

// ===========================================================================
// 2. 辅助函数：名字与常数检查 (修复 Crash 的关键)
// ===========================================================================
// 在 Strash 网表中，Const1 的 ID 通常为 0，且没有扇入
static int Sasimi_IsStrashConst( Abc_Obj_t * pObj ) {
    return Aig_ObjIsConst1(pObj); // 使用 ABC 内置函数
}

// 判断是否为 Pseudo PO (fc_xxx, rc_xxx)
static int Sasimi_IsPseudoPo( Abc_Obj_t * pObj ) {
    if ( !Abc_ObjIsPo(pObj) ) return 0;
    char * pName = Abc_ObjName(pObj);
    if ( strncmp(pName, "fc_", 3) == 0 ) return 1;
    if ( strncmp(pName, "rc_", 3) == 0 ) return 1;
    return 0;
}

// static int Sasimi_CompareCand( const void * a, const void * b ) {
//     Sasimi_Cand_t * p1 = *(Sasimi_Cand_t **)a;
//     Sasimi_Cand_t * p2 = *(Sasimi_Cand_t **)b;
//     if ( p1->Score < p2->Score ) return 1; 
//     if ( p1->Score > p2->Score ) return -1;
//     return 0;
// }

static int Sasimi_CompareCand( const void * a, const void * b ) {
    // qsort 传入的是指向指针的指针，需要两次解引用
    Sasimi_Cand_t * p1 = *(Sasimi_Cand_t **)a;
    Sasimi_Cand_t * p2 = *(Sasimi_Cand_t **)b;

    // 1. 第一优先级：ErrorVal (越小越好 / 升序)
    if ( p1->ErrorVal < p2->ErrorVal ) return -1; // p1 排在前面
    if ( p1->ErrorVal > p2->ErrorVal ) return 1;  // p2 排在前面

    // 2. 第二优先级：Gain (越大越好 / 降序)
    // 只有当 ErrorVal 相等时才会执行到这里
    if ( p1->Gain > p2->Gain ) return -1; // p1 排在前面
    if ( p1->Gain < p2->Gain ) return 1;  // p2 排在前面

    // 3. 如果 Error 和 Gain 都一样，保持原样 (或者是基于 ID 的确定性排序，可选)
    // 为了保证不同平台运行结果一致，建议加一个基于 ID 的兜底比较：
    // if ( p1->pTarg->Id < p2->pTarg->Id ) return -1;
    // if ( p1->pTarg->Id > p2->pTarg->Id ) return 1;

    return 0;
}

// ===========================================================================
// 2. MFFC (Maximum Fanout Free Cone) 计算 - 针对 "Pseudo-PO" 优化
// ===========================================================================
static int Sasimi_NodeDeref_rec( Abc_Obj_t * pNode, Vec_Ptr_t * vFanoutCounts ) {
    if ( Abc_ObjIsPi(pNode) || Sasimi_IsStrashConst(pNode) ) return 0;
    int counter = 1; 
    Abc_Obj_t * pFanin; int i;
    Abc_ObjForEachFanin( pNode, pFanin, i ) {
        int * pCount = (int *)Vec_PtrEntry( vFanoutCounts, Abc_ObjId(pFanin) );
        (*pCount)--; 
        if ( (*pCount) == 0 ) 
            counter += Sasimi_NodeDeref_rec( pFanin, vFanoutCounts );
    }
    return counter;
}

static void Sasimi_NodeRef_rec( Abc_Obj_t * pNode, Vec_Ptr_t * vFanoutCounts ) {
    if ( Abc_ObjIsPi(pNode) || Sasimi_IsStrashConst(pNode) ) return;
    Abc_Obj_t * pFanin; int i;
    Abc_ObjForEachFanin( pNode, pFanin, i ) {
        int * pCount = (int *)Vec_PtrEntry( vFanoutCounts, Abc_ObjId(pFanin) );
        if ( (*pCount) == 0 ) 
            Sasimi_NodeRef_rec( pFanin, vFanoutCounts );
        (*pCount)++;
    }
}

// 计算 Gain 的入口函数
static int Sasimi_CalculateGain( Abc_Ntk_t * pNtk, Abc_Obj_t * pTarget, Vec_Ptr_t * vFanoutCounts ) {
    int gain = Sasimi_NodeDeref_rec( pTarget, vFanoutCounts );
    Sasimi_NodeRef_rec( pTarget, vFanoutCounts ); 
    return gain;
}

/**
 * 辅助函数：检查一个节点是否为 Border 节点
 * 定义：如果其 fanout 中含有以 "rc_" 开头的 PO，则返回 1
 */
static int Sasimi_IsBorderNode( Abc_Obj_t * pNode ) {
    Abc_Obj_t * pFanout;
    int i;
    // 只有逻辑节点或 PI 才有必要检查其 fanout
    Abc_ObjForEachFanout( pNode, pFanout, i ) {
        if ( Abc_ObjIsPo(pFanout) ) {
            char * pName = Abc_ObjName(pFanout);
            if ( pName && strncmp(pName, "rc_", 3) == 0 ) {
                return 1;
            }
        }
    }
    return 0;
}

/**
 * 递归计算 TFI (Transitive Fanin) 的大小，但在 Border 处停止
 */
static int Sasimi_CalculateCost_rec( Abc_Obj_t * pNode ) {
    Abc_Obj_t * pFanin;
    int i, nNodes = 0;
    // 1. 如果已经访问过，或者是 PI，或者是常量，停止
    if ( Abc_NodeIsTravIdCurrent(pNode) || Abc_ObjIsPi(pNode) || Abc_ObjIsBarBuf(pNode) ) {
        return 0;
    }
    // 2. 标记当前节点已访问
    Abc_NodeSetTravIdCurrent(pNode);
    // 3. 检查是否为 Border 节点
    // 根据要求：如果是 Border 停止回溯，且不计入总数
    if ( Sasimi_IsBorderNode(pNode) ) {
        return 0;
    }
    // 4. 累加当前节点并递归访问输入
    nNodes = 1; 
    Abc_ObjForEachFanin( pNode, pFanin, i ) {
        nNodes += Sasimi_CalculateCost_rec( pFanin );
    }
    return nNodes;
}

/**
 * 接口函数：计算 pSub 的近似代价
 */
static int Sasimi_CalculateCost( Abc_Ntk_t * pNtk, Abc_Obj_t * pSub ) {
    // 初始化遍历 ID，防止重复统计 DAG 中的节点
    Abc_NtkIncrementTravId( pNtk );
    // 从 pSub 开始回溯
    // 注意：如果 pSub 本身就是 Border，按照逻辑会返回 0
    return Sasimi_CalculateCost_rec( pSub );
}

// ===========================================================================
// 3. 仿真
// ===========================================================================
static Vec_Ptr_t * Sasimi_RunRandomSim( Abc_Ntk_t * pNtk, Sasimi_Params_t * pParams, unsigned seed) {
    int nPatterns = pParams->nPatterns;
    int nWords = Abc_BitWordNum( nPatterns );
    Vec_Ptr_t * vSimInfo = Vec_PtrStart( Abc_NtkObjNumMax(pNtk) );
    Abc_Obj_t * pObj; int i, k, w, b;
    srand( seed );
    // 1. PI: 注入 Random 或 External Data
    Abc_NtkForEachPi( pNtk, pObj, i ) {
        unsigned * pSim = ABC_ALLOC( unsigned, nWords );
        Vec_PtrWriteEntry( vSimInfo, Abc_ObjId(pObj), pSim );
        for ( w = 0; w < nWords; w++ ) {
            unsigned randomWord = (unsigned)(rand() ^ (rand() << 16)); 
            pSim[w] = randomWord; 
            if ( pParams->pExtPatterns && i < pParams->nTotalPis ) {
                for ( b = 0; b < 32; b++ ) {
                    int patIdx = w * 32 + b;
                    if ( patIdx >= nPatterns ) break;
                    if ( patIdx < pParams->nExtPatNum ) {
                        int bit = pParams->pExtPatterns[patIdx * pParams->nTotalPis + i];
                        if ( bit ) 
                            pSim[w] |= (1 << b);  // 置 1
                        else 
                            pSim[w] &= ~(1 << b); // 置 0
                    }
                }
            }
        }
    }

    // Const1
    assert(Vec_PtrEntry(vSimInfo, 0) == NULL );
    unsigned * pSim = ABC_ALLOC( unsigned, nWords );
    memset( pSim, 0xFF, sizeof(unsigned) * nWords ); 
    Vec_PtrWriteEntry( vSimInfo, 0, pSim );

    // 2. Logic Nodes (DFS)
    Vec_Ptr_t * vNodes = Abc_NtkDfs( pNtk, 0 );
    Vec_PtrForEachEntry( Abc_Obj_t *, vNodes, pObj, i )
    {
        // 先拿旧指针：如果之前已经为该 Obj 分配过（PI/Const/重复出现），就复用
        unsigned * pSim = (unsigned*)Vec_PtrEntry( vSimInfo, Abc_ObjId(pObj) );
        if ( pSim == NULL ) {
            pSim = ABC_ALLOC( unsigned, nWords );
            Vec_PtrWriteEntry( vSimInfo, Abc_ObjId(pObj), pSim );
        }
        if ( Abc_ObjIsNode(pObj) )
        {
            unsigned * pSim0 = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(Abc_ObjFanin0(pObj)));
            unsigned * pSim1 = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(Abc_ObjFanin1(pObj)));
            int c0 = Abc_ObjFaninC0(pObj);
            int c1 = Abc_ObjFaninC1(pObj);
            // fanin 仿真向量必须存在；否则说明 DFS 顺序/初始化有问题
            assert(pSim0 && pSim1);
            for ( k = 0; k < nWords; k++ )
                pSim[k] = (c0 ? ~pSim0[k] : pSim0[k]) & (c1 ? ~pSim1[k] : pSim1[k]);
        }
    }
    Vec_PtrFree( vNodes );

    // 3. PO (必须分配内存，否则 Mark-Sweep 会崩)
    Abc_NtkForEachPo( pNtk, pObj, i ) {
        unsigned * pSim = ABC_ALLOC( unsigned, nWords );
        Vec_PtrWriteEntry( vSimInfo, Abc_ObjId(pObj), pSim );
        Abc_Obj_t * pDriver = Abc_ObjFanin0(pObj);
        unsigned * pSimDr = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pDriver));
        int c0 = Abc_ObjFaninC0(pObj);
        if ( pSimDr ) {
            for ( k = 0; k < nWords; k++ ) pSim[k] = c0 ? ~pSimDr[k] : pSimDr[k];
        } else {
            memset( pSim, 0, sizeof(unsigned)*nWords );
        }
    }
    return vSimInfo;
}

// ---------------------------------------------------------------------------
// [核心] 全局误差 Mask 计算 (全量记录 + 事件驱动优化版)
// ---------------------------------------------------------------------------
static Sasimi_Odc_t * Sasimi_ComputeGlobalErrorMasks_Full( 
    Abc_Ntk_t * pNtk, 
    Abc_Obj_t * pTarg, 
    Vec_Ptr_t * vSimInfo, 
    int nWords, 
    Vec_Ptr_t * vTopoNodes, 
    Vec_Ptr_t * vGoldPosVals, 
    Vec_Ptr_t * vSortedPosInput 
) {
    int k, i;
    Abc_Obj_t * pObj, * pPo;
    
    // 1. 初始化
    Abc_NtkCleanMarkA( pNtk );
    Sasimi_Odc_t * pOdc = ABC_ALLOC( Sasimi_Odc_t, 1 );
    pOdc->nWords = nWords;
    int nPos = Vec_PtrSize(vSortedPosInput);
    pOdc->vFlipMasks = Vec_PtrAlloc( nPos );
    pOdc->vBaseMasks = Vec_PtrAlloc( nPos );

    // =======================================================================
    // 2. [Step 1] 直接收集 Base Error Masks
    // =======================================================================
    // vSimInfo 此时是纯净的 Base 状态
    Vec_PtrForEachEntry( Abc_Obj_t *, vSortedPosInput, pPo, i ) {
         Abc_Obj_t * pDriver = Abc_ObjFanin0(pPo);
         unsigned * pSimDr_Base = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pDriver));
         unsigned * pGoldPoVal = (unsigned*)Vec_PtrEntry(vGoldPosVals, i); 
         int c0 = Abc_ObjFaninC0(pPo);
         
         unsigned * pBaseMask = ABC_ALLOC( unsigned, nWords );
         for ( k = 0; k < nWords; k++ ) {
             unsigned valBase = c0 ? ~pSimDr_Base[k] : pSimDr_Base[k];
             // Base Error = Current_Sim ^ Gold
             pBaseMask[k] = (valBase ^ pGoldPoVal[k]);
         }
         Vec_PtrPush( pOdc->vBaseMasks, pBaseMask );
    }

    // =======================================================================
    // 3. [Step 2] 故障注入 & 事件驱动传播 (Simulate & Propagate)
    // =======================================================================
    // 辅助向量：记录所有值发生改变的节点，用于后续恢复
    Vec_Ptr_t * vChangedNodes = Vec_PtrAlloc( 100 );
    // 3.1 翻转 Target
    unsigned * pSimT = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pTarg));
    for ( k = 0; k < nWords; k++ ) pSimT[k] = ~pSimT[k];
    // 标记 Target 为“已改变”，并加入记录列表
    pTarg->fMarkA = 1; 
    Vec_PtrPush( vChangedNodes, pTarg );
    // 3.2 拓扑传播 (只计算受影响的部分)
    int startIndex = Abc_ObjIsNode(pTarg) ? pTarg->iTemp + 1 : 0;
    for ( i = startIndex; i < Vec_PtrSize(vTopoNodes); i++ ) {
        pObj = (Abc_Obj_t *)Vec_PtrEntry( vTopoNodes, i );
        if ( Abc_ObjIsNode(pObj) ) {
            Abc_Obj_t * pFanin0 = Abc_ObjFanin0(pObj);
            Abc_Obj_t * pFanin1 = Abc_ObjFanin1(pObj);
            // 事件驱动核心：只有输入变了，才重算自己
            if ( pFanin0->fMarkA || pFanin1->fMarkA ) {
                unsigned * pSim = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pObj));
                unsigned * pSim0 = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pFanin0));
                unsigned * pSim1 = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pFanin1));
                int c0 = Abc_ObjFaninC0(pObj); 
                int c1 = Abc_ObjFaninC1(pObj);
                // 检查值是否真的改变 (Logical Masking Check)
                int fChanged = 0;
                for ( k = 0; k < nWords; k++ ) {
                    unsigned valNew = (c0?~pSim0[k]:pSim0[k]) & (c1?~pSim1[k]:pSim1[k]);
                    if ( pSim[k] != valNew ) {
                        pSim[k] = valNew; // 更新为 Flip 值
                        fChanged = 1;
                    }
                }
                // 只有输出变了，才标记并继续传播
                if ( fChanged ) {
                    pObj->fMarkA = 1;
                    Vec_PtrPush( vChangedNodes, pObj );
                }
            }
        }
    }
    // =======================================================================
    // 4. [Step 3] 收集 Flip Error Masks
    // =======================================================================
    // vSimInfo 此时是 Flip 状态
    Vec_PtrForEachEntry( Abc_Obj_t *, vSortedPosInput, pPo, i ) {
         Abc_Obj_t * pDriver = Abc_ObjFanin0(pPo);
         unsigned * pSimDr_Flip = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pDriver));
         unsigned * pGoldPoVal = (unsigned*)Vec_PtrEntry(vGoldPosVals, i); 
         int c0 = Abc_ObjFaninC0(pPo);
         unsigned * pFlipMask = ABC_ALLOC( unsigned, nWords );
         for ( k = 0; k < nWords; k++ ) {
             unsigned valFlip = c0 ? ~pSimDr_Flip[k] : pSimDr_Flip[k];
             // Flip Error = New_Sim ^ Gold
             pFlipMask[k] = (valFlip ^ pGoldPoVal[k]);
         }
         Vec_PtrPush( pOdc->vFlipMasks, pFlipMask );
    }

    // =======================================================================
    // 5. [Step 4] 恢复现场 (Restore)
    // =======================================================================
    // 我们只需要遍历 vChangedNodes 列表即可，不用遍历全网表，效率极高
    // 5.1 先把 Target 翻转回去 (恢复 Base 值)
    for ( k = 0; k < nWords; k++ ) pSimT[k] = ~pSimT[k];
    // 5.2 按照拓扑顺序恢复其他节点
    // 注意：vChangedNodes 是按拓扑序加入的，所以按顺序重算一定是正确的
    Vec_PtrForEachEntry( Abc_Obj_t *, vChangedNodes, pObj, k ) {
        pObj->fMarkA = 0; // 清除标记
        if ( pObj == pTarg ) continue; // Target 已经手动恢复了
        // 重算以恢复 Base 值
        unsigned * pSim = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(pObj));
        unsigned * pSim0 = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(Abc_ObjFanin0(pObj)));
        unsigned * pSim1 = (unsigned*)Vec_PtrEntry(vSimInfo, Abc_ObjId(Abc_ObjFanin1(pObj)));
        int c0 = Abc_ObjFaninC0(pObj); 
        int c1 = Abc_ObjFaninC1(pObj);
        for ( int w = 0; w < nWords; w++ ) 
            pSim[w] = (c0?~pSim0[w]:pSim0[w]) & (c1?~pSim1[w]:pSim1[w]);
    }
    Vec_PtrFree( vChangedNodes );
    return pOdc;
}


// 辅助函数：释放 ODC 结构体
static void Sasimi_OdcFree( Sasimi_Odc_t * pOdc ) {
    if ( !pOdc ) return;
    void * pMask; int i;
    Vec_PtrForEachEntry( void *, pOdc->vFlipMasks, pMask, i ) {
        ABC_FREE( pMask );
    }
    Vec_PtrForEachEntry( void *, pOdc->vBaseMasks, pMask, i ) {
        ABC_FREE( pMask );
    }
    Vec_PtrFree( pOdc->vBaseMasks );
    Vec_PtrFree( pOdc->vFlipMasks );
    ABC_FREE( pOdc );
}


static int * Sasimi_PrecomputePatternBaseErrors( 
    Abc_Ntk_t * pNtk, 
    Vec_Ptr_t * vSortedPosInput, 
    Vec_Ptr_t * vSimInfo, 
    Vec_Ptr_t * vGoldPosVals, 
    int nWords,
    int nPatterns 
) {
    // 分配数组，大小为 Pattern 总数
    int * pBaseErrors = ABC_ALLOC( int, nPatterns );
    memset( pBaseErrors, 0, sizeof(int) * nPatterns );

    Abc_Obj_t * pPo; 
    int i, w, b;

    // 遍历每一个 Real PO
    Vec_PtrForEachEntry( Abc_Obj_t *, vSortedPosInput, pPo, i ) {
        unsigned * pSimDr = (unsigned*)Vec_PtrEntry( vSimInfo, Abc_ObjId(Abc_ObjFanin0(pPo)) );
        unsigned * pGold = (unsigned*)Vec_PtrEntry( vGoldPosVals, i );
        int c0 = Abc_ObjFaninC0(pPo);

        for ( w = 0; w < nWords; w++ ) {
            unsigned valCurrent = c0 ? ~pSimDr[w] : pSimDr[w];
            unsigned diff = valCurrent ^ pGold[w]; // 当前 Word 的误差位图
            
            if ( diff == 0 ) continue;

            for ( b = 0; b < 32; b++ ) {
                int patIdx = w * 32 + b;
                if ( patIdx >= nPatterns ) break;
                
                // 如果当前 Pattern 下这个 PO 错了，该 Pattern 的基准误差 +1
                if ( (diff >> b) & 1 ) {
                    pBaseErrors[patIdx]++;
                }
            }
        }
    }
    return pBaseErrors;
}

// 辅助函数：递归标记 TFI (Transitive Fanin)
void Sasimi_MarkRealTfi_rec( Abc_Obj_t * pObj ) {
    if ( pObj->fMarkA ) return; // 已经标记过
    pObj->fMarkA = 1;           // 标记为“真实逻辑有效”
    if ( Abc_ObjIsPi(pObj) ) return;
    Abc_Obj_t * pFanin;
    int i;
    Abc_ObjForEachFanin( pObj, pFanin, i ) {
        Sasimi_MarkRealTfi_rec( pFanin );
    }
}

// 辅助函数：主标记函数
void Sasimi_MarkValidLogic( Abc_Ntk_t * pNtk ) {
    Abc_Obj_t * pObj;
    int i;
    // 1. 清除所有标记
    Abc_NtkCleanMarkA( pNtk );
    // 2. 仅从“真实 PO”开始回溯
    Abc_NtkForEachPo( pNtk, pObj, i ) {
        // 关键：在这里过滤掉 Pseudo-PO！
        // 假设你的伪 PO 名字有特征，或者你可以通过 Fanin0 的名字判断
        if ( Sasimi_IsPseudoPo(pObj) ) continue; 
        // 这里的 pObj 是 PO，我们要标记它的驱动 (Fanin0)
        Sasimi_MarkRealTfi_rec( Abc_ObjFanin0(pObj) );
    }
}

// ===========================================================================
// 4. 主逻辑
// ===========================================================================
/**
 * @brief SASIMI 候选等价类查找主函数（本地生成版本）
 * * 该函数执行以下核心步骤：
 * 1. 资源准备：收集 Pseudo-PO，计算 MFFC 扇出计数。
 * 2. 预算控制：根据目标节点数量动态分配每个节点的替换配额。
 * 3. 黄金模型对齐：对 Input 和 Golden 网表的 PO 进行排序和对齐检查。
 * 4. 仿真与 ODC：运行 Golden 仿真提取基准值，计算 Target 的可观测性掩码 (ODC)。
 * 5. 候选筛选：遍历所有可能的替身，计算误差，保留满足条件的结果。
 * * @param pNtk      当前的近似网表 (Target Network)
 * @param pNtkGold  黄金参考网表 (Golden Network,用于真值对比)
 * @param pParams   算法参数 (Pattern数, 误差阈值, TopK 等)
 * @return Vec_Ptr_t* 包含 (Sasimi_Cand_t *) 的候选列表
 */
static Vec_Ptr_t * Abc_NtkSasimiFindCandidates( Abc_Ntk_t * pNtk, Abc_Ntk_t * pNtkGold, Sasimi_Params_t * pParams ) {
    // ===========================================================================
    // 变量声明
    // ===========================================================================
    int nWords, nValidTargets, nMaxLacPerTarget;
    int i, k, w, b, gain, cost, nLocalFound;
    int fComplT, fComplS;
    int level_diff;
    
    // 误差统计变量
    int bestType, bestErr;
    // 指针
    Sasimi_Odc_t * pOdc = NULL;
    unsigned * pSimT = NULL; 
    unsigned * pSimS = NULL;
    unsigned * pSrc = NULL;
    unsigned * pDst = NULL;

    Vec_Ptr_t * vPseudoPos      = NULL;
    Vec_Ptr_t * vFanoutCounts   = NULL;
    Vec_Ptr_t * vSortedPosInput = NULL;
    Vec_Ptr_t * vSortedPosGold  = NULL;
    Vec_Ptr_t * vSimGold        = NULL;
    Vec_Ptr_t * vGoldPosVals    = NULL;
    Vec_Ptr_t * vSimInfo        = NULL;
    Vec_Ptr_t * vTopoNodes      = NULL;
    Vec_Ptr_t * vCands          = NULL;
    
    Abc_Obj_t * pObj, * pPoTarg, * pPoSub, * pPoGold;
    Abc_Obj_t * pTargDriver, * pSubDriver, * pDr;
    
    int * pCounts = NULL;
    void * pData = NULL;

    // 初始化
    Abc_NtkLevel( pNtk );
    nWords = Abc_BitWordNum( pParams->nPatterns );
    nMaxLacPerTarget = 1000;
    nValidTargets = 0;

    // ===========================================================================
    // 1. 收集 Pseudo-PO
    // ===========================================================================
    vPseudoPos = Vec_PtrAlloc( Abc_NtkPoNum(pNtk) );
    Abc_NtkForEachPo( pNtk, pObj, i ) {
        if ( Sasimi_IsPseudoPo(pObj) ) Vec_PtrPush( vPseudoPos, pObj );
    }
    if ( Vec_PtrSize(vPseudoPos) == 0 ) {
        printf("Warning: No Pseudo-POs found.\n");
        Vec_PtrFree( vPseudoPos ); return Vec_PtrAlloc(0);
    }

    // ===========================================================================
    // 2. 预算计算 (Budgeting)
    // ===========================================================================
    Vec_PtrForEachEntry( Abc_Obj_t *, vPseudoPos, pPoTarg, i ) {
        if( Abc_ObjFaninNum(pPoTarg) == 0 ) continue;
        if( strncmp(Abc_ObjName(pPoTarg), "rc", 2) != 0 ) continue;
        nValidTargets++;
    }
    if ( pParams->nTopK > 0 && nValidTargets > 0 ) {
        nMaxLacPerTarget = 10000 / nValidTargets;
        if ( nMaxLacPerTarget < 1 ) nMaxLacPerTarget = 1; 
    }

    // ===========================================================================
    // 3. MFFC 计数
    // ===========================================================================
    Sasimi_MarkValidLogic( pNtk );
    vFanoutCounts = Vec_PtrStart( Abc_NtkObjNumMax(pNtk) ); 
    pCounts = ABC_ALLOC( int, Abc_NtkObjNumMax(pNtk) );
    Abc_NtkForEachObj( pNtk, pObj, i ) {
        int nRealFanouts = 0;
        if ( Abc_ObjFanoutNum(pObj) > 0 ) {
            Abc_Obj_t * pFanout;
            Abc_ObjForEachFanout( pObj, pFanout, k ) {
                if ( Sasimi_IsPseudoPo(pFanout) ) continue; 
                if ( !pFanout->fMarkA ) continue; // 核心修改：忽略幽灵逻辑的引用
                nRealFanouts++;
            }
        }
        pCounts[i] = nRealFanouts; 
        Vec_PtrWriteEntry( vFanoutCounts, i, &(pCounts[i]) );
    }

    // ===========================================================================
    // 4. PO 对齐检查
    // ===========================================================================
    vSortedPosInput = Abc_NtkCollectAndSortValidPos( pNtk );
    vSortedPosGold  = Abc_NtkCollectAndSortValidPos( pNtkGold );
    if ( Vec_PtrSize(vSortedPosInput) != Vec_PtrSize(vSortedPosGold) ) {
        printf("Error: Mismatch in valid PO count (Input: %d, Gold: %d).\n", 
               Vec_PtrSize(vSortedPosInput), Vec_PtrSize(vSortedPosGold));
        Vec_PtrFree(vSortedPosInput); Vec_PtrFree(vSortedPosGold);
        ABC_FREE(pCounts); Vec_PtrFree(vFanoutCounts); Vec_PtrFree(vPseudoPos);
        return Vec_PtrAlloc(0); 
    }
    // debug print vSortedPosInput and vSortedPosGold
    for ( i = 0; i < Vec_PtrSize(vSortedPosInput); i++ ) {
        Abc_Obj_t * pPoIn  = (Abc_Obj_t *)Vec_PtrEntry( vSortedPosInput, i );
        Abc_Obj_t * pPoGo  = (Abc_Obj_t *)Vec_PtrEntry( vSortedPosGold, i );
        if ( strcmp(Abc_ObjName(pPoIn), Abc_ObjName(pPoGo)) != 0 ) {
            Vec_PtrFree(vSortedPosInput); Vec_PtrFree(vSortedPosGold);
            ABC_FREE(pCounts); Vec_PtrFree(vFanoutCounts); Vec_PtrFree(vPseudoPos);
            assert(0); 
        }
    }

    // ===========================================================================
    // 5. 仿真数据准备
    // ===========================================================================
    // 5.1 Golden 仿真
    unsigned seed = (unsigned)time(NULL);
    vSimGold = Sasimi_RunRandomSim( pNtkGold, pParams, seed );
    vGoldPosVals = Vec_PtrAlloc( Vec_PtrSize(vSortedPosGold) );
    Vec_PtrForEachEntry( Abc_Obj_t *, vSortedPosGold, pPoGold, i ) {
        pSrc = (unsigned*)Vec_PtrEntry(vSimGold, Abc_ObjId(pPoGold));
        pDst = ABC_ALLOC( unsigned, nWords );
        memcpy( pDst, pSrc, sizeof(unsigned) * nWords );
        Vec_PtrPush( vGoldPosVals, pDst );
    }
    Vec_PtrForEachEntry( void *, vSimGold, pData, i ) ABC_FREE( pData );
    Vec_PtrFree( vSimGold );
    Vec_PtrFree( vSortedPosGold ); 
    // 5.2 Target 仿真 & 拓扑
    vSimInfo = Sasimi_RunRandomSim( pNtk, pParams , seed);
    vTopoNodes = Abc_NtkDfs( pNtk, 0 ); 
    // for calculate ODC
    Vec_PtrForEachEntry( Abc_Obj_t *, vTopoNodes, pObj, i ) pObj->iTemp = i;

    // 预计算每个 Pattern 的基准误差 (Max Error Mode)
    // pPatternBaseErrors[k] = 第 k 个 Pattern 下原始网表的错误 PO 数量
    int * pPatternBaseErrors = Sasimi_PrecomputePatternBaseErrors( 
        pNtk, vSortedPosInput, vSimInfo, vGoldPosVals, nWords, pParams->nPatterns 
    );

    // ===========================================================================
    // 6. 候选查找 (Double Loop)
    // ===========================================================================
    void * pProgress = NULL;
    pProgress = Extra_ProgressBarStart( stdout, Vec_PtrSize(vPseudoPos) );
    vCands = Vec_PtrAlloc( 1000 );
    Vec_PtrForEachEntry( Abc_Obj_t *, vPseudoPos, pPoTarg, i ) {
        Extra_ProgressBarUpdate( pProgress, i, NULL );
        // --- 6.1 Target 过滤 ---
        if(Abc_ObjFaninNum(pPoTarg) == 0) continue;
        if(strncmp(Abc_ObjName(pPoTarg), "rc", 2) != 0) continue;

        pTargDriver = Abc_ObjFanin0(pPoTarg);
        gain = Sasimi_CalculateGain( pNtk, pTargDriver, vFanoutCounts );
        if ( gain < pParams->nMinGain ) continue;

        // --- 6.2 ODC 计算 ---
        pOdc = Sasimi_ComputeGlobalErrorMasks_Full( 
              pNtk, pTargDriver, vSimInfo, nWords, vTopoNodes, vGoldPosVals, vSortedPosInput 
        );
        
        // --- 6.3 遍历 Substitute ---
        nLocalFound = 0;
        Vec_PtrForEachEntry( Abc_Obj_t *, vPseudoPos, pPoSub, k ) {
            if ( nLocalFound >= nMaxLacPerTarget ) break; 
            if ( Abc_ObjFaninNum(pPoSub)==0 ) continue;
            pSubDriver = Abc_ObjFanin0(pPoSub);
            if ( pTargDriver == pSubDriver ) continue;
            
            // Level 剪枝
            level_diff = Abc_ObjLevel(pTargDriver) - Abc_ObjLevel(pSubDriver);
            if (level_diff < 0) continue;

            // --- 6.4 误差计算 (Worst-Case Error Calculation) ---
            fComplT = Abc_ObjFaninC0(pPoTarg);
            fComplS = Abc_ObjFaninC0(pPoSub);
            pSimT = (unsigned*)Vec_PtrEntry( vSimInfo, Abc_ObjId(pTargDriver) );
            pSimS = (unsigned*)Vec_PtrEntry( vSimInfo, Abc_ObjId(pSubDriver) );
            
            // 记录该候选在所有 Pattern 中出现过的“最大错误数” (用于打分)
            int worstErrorDir = 0;
            int worstErrorInv = 0;
            
            // 剪枝标记：只要有一个 Pattern 超过 nMaxError，该方向就无效
            int pruneDir = 0;
            int pruneInv = 0;

            for ( w = 0; w < nWords; w++ ) {
                unsigned valT = fComplT ? ~pSimT[w] : pSimT[w];
                unsigned valS = fComplS ? ~pSimS[w] : pSimS[w];
                unsigned diffDir = valT ^ valS; 
                unsigned diffInv = valT ^ ~valS; 
                for ( b = 0; b < 32; b++ ) {
                    int patIdx = w * 32 + b;
                    if ( patIdx >= pParams->nPatterns ) break;
                    int flipDir = (diffDir >> b) & 1;
                    int flipInv = (diffInv >> b) & 1;
                    // 计算 Delta (仅当发生翻转时)
                    int deltaDir = 0;
                    int deltaInv = 0;
                    // 遍历所有 Real PO 的 Mask
                    int m;
                    for ( m = 0; m < Vec_PtrSize(pOdc->vBaseMasks); m++ ) {
                        unsigned * pFlipMask = (unsigned *)Vec_PtrEntry(pOdc->vFlipMasks, m);
                        unsigned * pBaseMask = (unsigned *)Vec_PtrEntry(pOdc->vBaseMasks, m);
                        // 取出第 m 个 PO 在当前 Pattern 下的误差状态
                        int errFlip = (pFlipMask[w] >> b) & 1;
                        int errBase = (pBaseMask[w] >> b) & 1;
                        int change = errFlip - errBase; // +1, 0, -1
                        if ( flipDir ) deltaDir += change;
                        if ( flipInv ) deltaInv += change;
                    }
                    // 计算当前 Pattern 的最终错误数
                    // Current = Base + Delta
                    int curErrDir = pPatternBaseErrors[patIdx] + deltaDir;
                    int curErrInv = pPatternBaseErrors[patIdx] + deltaInv;

                    // 更新状态
                    if ( !pruneDir ) {
                        if ( curErrDir > pParams->nMaxError ) pruneDir = 1;
                        else if ( curErrDir > worstErrorDir ) worstErrorDir = curErrDir;
                    }
                    if ( !pruneInv ) {
                        if ( curErrInv > pParams->nMaxError ) pruneInv = 1;
                        else if ( curErrInv > worstErrorInv ) worstErrorInv = curErrInv;
                    }

                    if ( pruneDir && pruneInv ) goto NEXT_CAND;
                }
            }
            NEXT_CAND: ;

            // --- 6.5 择优 (基于 Worst-Case Error 和 Gain) ---
            bestType = -1; 
            bestErr = 999999;
            if ( !pruneDir ) { 
                bestType = 2; 
                bestErr = worstErrorDir; 
            }
            if ( !pruneInv ) { 
                if ( bestType == -1 || worstErrorInv < bestErr ) {
                    bestType = 3; 
                    bestErr = worstErrorInv; 
                }
            }
            if ( bestType != -1 ) {
                // pPoSub的名字以rc开头，cost为0
                //         如果以fc开头，cost为从pPoSub的driven开始的fc锥大小    
                cost = Sasimi_CalculateCost( pNtk, pSubDriver );
                Sasimi_Cand_t * pCand = ABC_ALLOC( Sasimi_Cand_t, 1 );
                pCand->pTarg = pPoTarg; 
                pCand->pSub  = pPoSub;
                pCand->Type  = bestType;
                pCand->Gain  = gain - cost;
                pCand->ErrorVal = bestErr; 
                pCand->Score = (double)gain / (double)(bestErr + 1);
                Vec_PtrPush( vCands, pCand );
                nLocalFound++;
            }
        } // End Substitute Loop
        
        Sasimi_OdcFree( pOdc ); 
    } // End Target Loop

    // [进度条] 停止
    Extra_ProgressBarStop( pProgress );
    // print found lac
    printf("Info: Found %d Raw SASIMI candidates.\n", Vec_PtrSize(vCands));

    // ===========================================================================
    // 7. 收尾
    // ===========================================================================
    if ( Vec_PtrSize(vCands) > 0 ) {
        qsort( Vec_PtrArray(vCands), Vec_PtrSize(vCands), sizeof(void*), Sasimi_CompareCand );
        if ( pParams->nTopK != -1 && Vec_PtrSize(vCands) > pParams->nTopK ) {
             for ( i = pParams->nTopK; i < Vec_PtrSize(vCands); i++ )
                ABC_FREE( Vec_PtrArray(vCands)[i] );
            Vec_PtrShrink( vCands, pParams->nTopK );
        }
    }

    // 释放资源
    ABC_FREE( pPatternBaseErrors );
    ABC_FREE( pCounts );
    Vec_PtrFree( vFanoutCounts );
    Vec_PtrFree( vPseudoPos );
    Vec_PtrFree( vTopoNodes );
    
    Vec_PtrForEachEntry( void *, vSimInfo, pData, i ) ABC_FREE( pData );
    Vec_PtrFree( vSimInfo );
    
    Vec_PtrForEachEntry( void *, vGoldPosVals, pData, i ) ABC_FREE( pData );
    Vec_PtrFree( vGoldPosVals );
    
    Vec_PtrFree( vSortedPosInput );
    
    return vCands;
}

// 定义一个简单的结构体来暂存 substitute 信息
typedef struct Sasimi_RawCand_t_ {
    Abc_Obj_t * pObj;
    int Gain;
} Sasimi_RawCand_t;

/**
 * @brief 从外部文件加载候选，按 Target 分组以复用 ODC 计算结果
 */
static Vec_Ptr_t * Abc_NtkSasimiGetExtCandidates( Abc_Ntk_t * pNtk, Abc_Ntk_t * pNtkGold, Sasimi_Params_t * pParams, char * pFileNameCands ) {
    FILE * pFile;
    char Buffer[1000];
    char NameA[500], NameB[500];
    int EstGain;
    
    // 变量声明
    int nWords, i, k, w, b;
    int fComplT, fComplS;
    int bestType, bestErr;
    
    Sasimi_Odc_t * pOdc = NULL;
    unsigned * pSimT = NULL; 
    unsigned * pSimS = NULL;
    unsigned * pSrc = NULL;
    unsigned * pDst = NULL;

    Vec_Ptr_t * vSortedPosInput = NULL;
    Vec_Ptr_t * vSortedPosGold  = NULL;
    Vec_Ptr_t * vSimGold        = NULL;
    Vec_Ptr_t * vGoldPosVals    = NULL;
    Vec_Ptr_t * vSimInfo        = NULL;
    Vec_Ptr_t * vTopoNodes      = NULL;
    Vec_Ptr_t * vCands          = Vec_PtrAlloc( 1000 );
    
    Abc_Obj_t * pObj, * pPoTarg, * pPoSub, * pPoGold;
    Abc_Obj_t * pTargDriver, * pSubDriver;
    void * pData = NULL;

    // =======================================================================
    // 0. 建立 Name -> PO Object 的哈希映射
    // =======================================================================
    st__table * tName2Po = st__init_table(strcmp, st__strhash);
    Abc_NtkForEachPo( pNtk, pObj, i ) {
        st__insert( tName2Po, Abc_ObjName(pObj), (char *)pObj );
    }

    // 1. 初始化仿真环境 (保持不变)
    Abc_NtkLevel( pNtk );
    nWords = Abc_BitWordNum( pParams->nPatterns );

    // 1.1 PO 对齐检查
    vSortedPosInput = Abc_NtkCollectAndSortValidPos( pNtk );
    vSortedPosGold  = Abc_NtkCollectAndSortValidPos( pNtkGold );
    if ( Vec_PtrSize(vSortedPosInput) != Vec_PtrSize(vSortedPosGold) ) {
        printf("Error: Mismatch in valid PO count.\n");
        st__free_table( tName2Po );
        return Vec_PtrAlloc(0);
    }
    
    // 1.2 Golden 仿真
    unsigned seed = (unsigned)time(NULL);
    vSimGold = Sasimi_RunRandomSim( pNtkGold, pParams, seed );
    vGoldPosVals = Vec_PtrAlloc( Vec_PtrSize(vSortedPosGold) );
    Vec_PtrForEachEntry( Abc_Obj_t *, vSortedPosGold, pPoGold, i ) {
        pSrc = (unsigned*)Vec_PtrEntry(vSimGold, Abc_ObjId(pPoGold));
        pDst = ABC_ALLOC( unsigned, nWords );
        memcpy( pDst, pSrc, sizeof(unsigned) * nWords );
        Vec_PtrPush( vGoldPosVals, pDst );
    }
    Vec_PtrForEachEntry( void *, vSimGold, pData, i ) ABC_FREE( pData );
    Vec_PtrFree( vSimGold );
    Vec_PtrFree( vSortedPosGold ); 

    // 1.3 Target 仿真 & 拓扑
    vSimInfo = Sasimi_RunRandomSim( pNtk, pParams, seed );
    vTopoNodes = Abc_NtkDfs( pNtk, 0 ); 
    Vec_PtrForEachEntry( Abc_Obj_t *, vTopoNodes, pObj, i ) pObj->iTemp = i;

    // =======================================================================
    // 2. 读取文件并按 Target 分组 (Grouping)
    // =======================================================================
    pFile = fopen( pFileNameCands, "r" );
    if ( pFile == NULL ) {
        printf("Error: Cannot open candidate file %s\n", pFileNameCands);
        st__free_table( tName2Po );
        return vCands;
    }

    // 创建桶数组：索引为 ObjID，内容为 Vec_Ptr_t (存放 Sasimi_RawCand_t)
    int nObjMax = Abc_NtkObjNumMax(pNtk);
    Vec_Ptr_t ** pBuckets = ABC_CALLOC( Vec_Ptr_t *, nObjMax );

    printf("Loading and grouping candidates from %s...\n", pFileNameCands);
    while ( fgets( Buffer, 1000, pFile ) ) {
        if ( sscanf( Buffer, "%s %s %d", NameA, NameB, &EstGain ) != 3 ) continue;
        Abc_Obj_t * pObjA = NULL;
        Abc_Obj_t * pObjB = NULL;
        if ( !st__lookup( tName2Po, NameA, (char **)&pObjA ) ) pObjA = NULL;
        if ( !st__lookup( tName2Po, NameB, (char **)&pObjB ) ) pObjB = NULL;
        if ( !pObjA || !pObjB ) continue;
        // 原逻辑是双向尝试，这里我们把两个方向都加入各自的桶中
        // 1. 如果 Target=A, Sub=B
        if ( !pBuckets[Abc_ObjId(pObjA)] ) pBuckets[Abc_ObjId(pObjA)] = Vec_PtrAlloc(4);
        Sasimi_RawCand_t * pRaw1 = ABC_ALLOC( Sasimi_RawCand_t, 1 );
        pRaw1->pObj = pObjB; pRaw1->Gain = EstGain;
        Vec_PtrPush( pBuckets[Abc_ObjId(pObjA)], pRaw1 );

        // 2. 如果 Target=B, Sub=A
        if ( !pBuckets[Abc_ObjId(pObjB)] ) pBuckets[Abc_ObjId(pObjB)] = Vec_PtrAlloc(4);
        Sasimi_RawCand_t * pRaw2 = ABC_ALLOC( Sasimi_RawCand_t, 1 );
        pRaw2->pObj = pObjA; pRaw2->Gain = EstGain;
        Vec_PtrPush( pBuckets[Abc_ObjId(pObjB)], pRaw2 );
    }
    fclose( pFile );


    // =======================================================================
    // 3. 遍历桶，批量处理 (External Candidates Mode - Max Error Version)
    // =======================================================================
    int nGroupsProcessed = 0;
    
    // [新增 1] 预计算每个 Pattern 的基准误差 (Max Error Mode)
    // pPatternBaseErrors[k] = 第 k 个 Pattern 下原始网表的错误 PO 数量
    int * pPatternBaseErrors = Sasimi_PrecomputePatternBaseErrors( 
        pNtk, vSortedPosInput, vSimInfo, vGoldPosVals, nWords, pParams->nPatterns 
    );
    
    // 遍历所有可能的 Target 对象 ID
    for ( i = 0; i < nObjMax; i++ ) {
        if ( pBuckets[i] == NULL ) continue; 
        if ( Vec_PtrSize(pBuckets[i]) == 0 ) continue;
        
        pPoTarg = Abc_NtkObj( pNtk, i ); 
        pTargDriver = Abc_ObjFanin0(pPoTarg);
        nGroupsProcessed++;

        // [新增 2] 使用全量记录版 ODC 计算函数 (Full ODC)
        pOdc = Sasimi_ComputeGlobalErrorMasks_Full( 
            pNtk, pTargDriver, vSimInfo, nWords, vTopoNodes, vGoldPosVals, vSortedPosInput 
        );
        
        pSimT = (unsigned*)Vec_PtrEntry( vSimInfo, Abc_ObjId(pTargDriver) );
        fComplT = Abc_ObjFaninC0(pPoTarg);

        // --- 遍历该 Target 下所有的 Substitutes ---
        Sasimi_RawCand_t * pRawCand;
        int k;
        Vec_PtrForEachEntry( Sasimi_RawCand_t *, pBuckets[i], pRawCand, k ) {
            pPoSub = pRawCand->pObj;
            pSubDriver = Abc_ObjFanin0(pPoSub);
            EstGain = pRawCand->Gain;

            // 过滤 1: 自环检查
            if ( pTargDriver == pSubDriver ) continue;
            // 过滤 2: Level 检查
            if ( Abc_ObjLevel(pSubDriver) >= Abc_ObjLevel(pTargDriver) ) continue;

            // 准备 Sub 的仿真信息
            fComplS = Abc_ObjFaninC0(pPoSub);
            pSimS = (unsigned*)Vec_PtrEntry( vSimInfo, Abc_ObjId(pSubDriver) );

            // [新增 3] Worst-Case Error Calculation (Max Error Logic)
            int worstErrorDir = 0;
            int worstErrorInv = 0;
            
            int pruneDir = 0;
            int pruneInv = 0;

            for ( w = 0; w < nWords; w++ ) {
                unsigned valT = fComplT ? ~pSimT[w] : pSimT[w];
                unsigned valS = fComplS ? ~pSimS[w] : pSimS[w];
                
                unsigned diffDir = valT ^ valS; 
                unsigned diffInv = valT ^ ~valS; 
                
                // 优化：如果都不翻转，误差 = Base Error
                // 虽然不需要算 Delta，但仍需检查 Base Error 是否超标 (通常不需要，除非 Base 本身非法)
                // 为了代码简洁，如果 Base 本身合法，这里可以直接 continue
                if ( diffDir == 0 && diffInv == 0 ) {
                    // Optional: Check Base Error validity if input netlist is dirty
                    /*
                    for ( b = 0; b < 32; b++ ) {
                        int patIdx = w * 32 + b;
                        if ( patIdx >= pParams->nPatterns ) break;
                        if ( pPatternBaseErrors[patIdx] > pParams->nMaxError ) { 
                            pruneDir = 1; pruneInv = 1; goto NEXT_CAND; 
                        }
                    }
                    */
                    continue; 
                }

                for ( b = 0; b < 32; b++ ) {
                    int patIdx = w * 32 + b;
                    if ( patIdx >= pParams->nPatterns ) break;

                    int flipDir = (diffDir >> b) & 1;
                    int flipInv = (diffInv >> b) & 1;
                    
                    // 如果都不翻转，直接继承 Base Error，并检查是否超标
                    if ( !flipDir && !flipInv ) {
                        int baseErr = pPatternBaseErrors[patIdx];
                        // Update Prune Status
                        if ( !pruneDir && baseErr > pParams->nMaxError ) pruneDir = 1;
                        if ( !pruneInv && baseErr > pParams->nMaxError ) pruneInv = 1;
                        
                        // Update Worst Error
                        if ( !pruneDir && baseErr > worstErrorDir ) worstErrorDir = baseErr;
                        if ( !pruneInv && baseErr > worstErrorInv ) worstErrorInv = baseErr;
                        
                        if ( pruneDir && pruneInv ) goto NEXT_CAND;
                        continue;
                    }

                    // 计算 Delta (仅当发生翻转时)
                    int deltaDir = 0;
                    int deltaInv = 0;
                    
                    int m;
                    for ( m = 0; m < Vec_PtrSize(pOdc->vBaseMasks); m++ ) {
                        unsigned * pFlipMask = (unsigned *)Vec_PtrEntry(pOdc->vFlipMasks, m);
                        unsigned * pBaseMask = (unsigned *)Vec_PtrEntry(pOdc->vBaseMasks, m);
                        
                        int errFlip = (pFlipMask[w] >> b) & 1;
                        int errBase = (pBaseMask[w] >> b) & 1;
                        int change = errFlip - errBase;
                        
                        if ( flipDir ) deltaDir += change;
                        if ( flipInv ) deltaInv += change;
                    }

                    // [核心] 计算当前 Pattern 的最终错误数
                    int curErrDir = pPatternBaseErrors[patIdx] + deltaDir;
                    int curErrInv = pPatternBaseErrors[patIdx] + deltaInv;

                    // Check & Update Direct
                    if ( !pruneDir ) {
                        if ( curErrDir > pParams->nMaxError ) pruneDir = 1;
                        else if ( curErrDir > worstErrorDir ) worstErrorDir = curErrDir;
                    }
                    // Check & Update Inverted
                    if ( !pruneInv ) {
                        if ( curErrInv > pParams->nMaxError ) pruneInv = 1;
                        else if ( curErrInv > worstErrorInv ) worstErrorInv = curErrInv;
                    }

                    if ( pruneDir && pruneInv ) goto NEXT_CAND;
                }
            }
            
            NEXT_CAND: ;
            
            // [新增 4] 择优逻辑 (Max Error Mode)
            bestType = -1; 
            bestErr = 999999;

            // 优先选择 Gain 高且满足约束的。
            // 如果都满足，WorstError 越小越好。
            
            if ( !pruneDir ) { 
                bestType = 2; 
                bestErr = worstErrorDir; 
            }
            if ( !pruneInv ) { 
                if ( bestType == -1 || worstErrorInv < bestErr ) {
                    bestType = 3; 
                    bestErr = worstErrorInv; 
                }
            }

            if ( bestType != -1 ) {
                Sasimi_Cand_t * pCand = ABC_ALLOC( Sasimi_Cand_t, 1 );
                pCand->pTarg = pPoTarg; 
                pCand->pSub  = pPoSub;
                pCand->Type  = bestType;
                pCand->Gain  = EstGain; 
                pCand->ErrorVal = bestErr; // 记录 Worst Case Error
                
                // Score: Max Error 模式下，Gain 是绝对主导因素
                pCand->Score = (double)pCand->Gain / (double)(bestErr + 1);
                Vec_PtrPush( vCands, pCand );
            }
        } // End Substitute Loop

        if ( pOdc ) { Sasimi_OdcFree( pOdc ); pOdc = NULL; }

    } // End Target Loop

    // =======================================================================
    // 4. 清理 Grouping 结构 & 排序
    // =======================================================================
    for ( i = 0; i < nObjMax; i++ ) {
        if ( pBuckets[i] ) {
            Sasimi_RawCand_t * pRaw;
            int k;
            Vec_PtrForEachEntry( Sasimi_RawCand_t *, pBuckets[i], pRaw, k ) ABC_FREE( pRaw );
            Vec_PtrFree( pBuckets[i] );
        }
    }
    ABC_FREE( pBuckets );

    printf("Info: Processed %d target groups. Found %d candidates.\n", nGroupsProcessed, Vec_PtrSize(vCands));

    if ( Vec_PtrSize(vCands) > 0 ) {
        qsort( Vec_PtrArray(vCands), Vec_PtrSize(vCands), sizeof(void*), Sasimi_CompareCand );
        if ( pParams->nTopK != -1 && Vec_PtrSize(vCands) > pParams->nTopK ) {
             for ( i = pParams->nTopK; i < Vec_PtrSize(vCands); i++ )
                ABC_FREE( Vec_PtrArray(vCands)[i] );
            Vec_PtrShrink( vCands, pParams->nTopK );
        }
    }

    ABC_FREE( pPatternBaseErrors );
    st__free_table( tName2Po );
    Vec_PtrFree( vSortedPosInput );
    Vec_PtrForEachEntry( void *, vSimInfo, pData, i ) ABC_FREE( pData );
    Vec_PtrFree( vSimInfo );
    Vec_PtrForEachEntry( void *, vGoldPosVals, pData, i ) ABC_FREE( pData );
    Vec_PtrFree( vGoldPosVals );
    Vec_PtrFree( vTopoNodes );

    return vCands;
}


// 辅助：计算用于替换的节点指针 (包含极性处理)
static Abc_Obj_t * Sasimi_GetReplacement( Abc_Obj_t * pPoTarg, Abc_Obj_t * pPoSub, int type ) {
    Abc_Obj_t * pDriverOld = Abc_ObjChild0( pPoTarg );
    Abc_Obj_t * pDriverNew = Abc_ObjChild0( pPoSub );
    int cOld = Abc_ObjIsComplement(pDriverOld);
    int cNew = Abc_ObjIsComplement(pDriverNew);
    int cInv = (type == 3);
    Abc_Obj_t * pNewReg = Abc_ObjRegular(pDriverNew);
    // 你的异或公式：Target = Sub ^ NewPol ^ OldPol ^ Type
    int finalCompl = cNew ^ cOld ^ cInv;
    return Abc_ObjNotCond( pNewReg, finalCompl );
}

/**
 * @brief 执行 SASIMI 候选的增量 SAT 验证与结果导出
 * * 核心流程：
 * 1. 将输入网表转为 AIG (支持极性替换)。
 * 2. 逐个应用候选替换 (Commit)。
 * 3. 构建 Miter 并运行 SAT 验证。
 * 4. 如果验证通过 -> 保留替换并写入候选文件。
 * 5. 如果验证失败 -> 回滚替换，并收集反例 Pattern。
 * 6. 最后导出近似网表和去重后的 Patterns。
 * * @param pNtkInput      原始输入网表 (Logic Network)
 * @param pNtkGold       黄金参考网表 (用于 Miter)
 * @param vCands         候选列表
 * @param pParams        参数 (MaxError 等)
 * @param pFileNameOut   输出候选列表文件名
 * @param pFileNameFinal 输出最终网表文件名 (.eqn)
 * @param pFileNamePat   输出反例 Pattern 文件名
 * @param fVerbose       详细输出开关
 * @return int           验证通过并应用的候选数量
 */
static int Sasimi_VerifyAndExport( Abc_Ntk_t * pNtkInput, Abc_Ntk_t * pNtkGold, Vec_Ptr_t * vCands, 
                                   Sasimi_Params_t * pParams, char * pFileNameOut, 
                                   char * pFileNameFinal, char * pFileNamePat, int fVerbose ) 
{
    FILE * pFile = fopen( pFileNameOut, "w" );
    if ( pFile == NULL ) {
        Abc_Print( -1, "Error: Cannot open output file %s.\n", pFileNameOut );
        return 0;
    }

    int nValidSatCands = 0;
    // 用于收集和去重反例模式的哈希表 (Key: Pattern String, Value: NULL)
    st__table * tUniquePatterns = NULL;
    if ( pFileNamePat ) tUniquePatterns = st__init_table( strcmp, st__strhash );

    // [Step 0] 初始化：转换为 AIG 模式
    // 关键：必须在 AIG 上操作才能支持 Edge Complement (INV 替换)
    if ( fVerbose ) printf("Initializing Incremental LAC Verification (AIG Mode)...\n");
    
    // 1. 将当前网表 Strash 为 AIG，建立 pCopy 映射
    Abc_Ntk_t * pNtkLAC = Abc_NtkStrash( pNtkInput, 1, 0, 0 );
    
    // 辅助向量
    Vec_Ptr_t * vModifiedFanouts = Vec_PtrAlloc( 100 );
    Vec_Int_t * vModifiedFaninId = Vec_IntAlloc( 100 );
    // 初始化替换标记表：用于记录哪些节点已经被成功替换过，防止重复操作
    Vec_Bit_t * vReplaced = Vec_BitStart( Abc_NtkObjNumMax(pNtkInput) + 1 ); // Use Input IDs

    Sasimi_Cand_t * pCand;
    int i;
    // [Step 1] 遍历候选并验证
    Vec_PtrForEachEntry( Sasimi_Cand_t *, vCands, pCand, i ) {
        // ===================================================================
        // 1: 准备替换逻辑
        // ===================================================================
        // Map Logic Node -> AIG Node
        Abc_Obj_t * pPoTargLAC =  (Abc_Obj_t *)pCand->pTarg->pCopy;
        Abc_Obj_t * pPoSubLAC  =  (Abc_Obj_t *)pCand->pSub->pCopy;
        if ( !pPoTargLAC || !pPoSubLAC ) continue;
        // 获取驱动节点 (AIG 节点，带极性)
        Abc_Obj_t * pDriverOld = Abc_ObjChild0(pPoTargLAC); 
        Abc_Obj_t * pDriverOldReg       = Abc_ObjRegular(pDriverOld);
        Abc_Obj_t * pDriverNew = Sasimi_GetReplacement( pPoTargLAC, pPoSubLAC, pCand->Type );
        Abc_Obj_t * pDriverNewReg      = Abc_ObjRegular(pDriverNew);
        
        // 检查是否已被替换
        if ( Vec_BitEntry(vReplaced, Abc_ObjId(pCand->pTarg))  ||  Vec_BitEntry(vReplaced, Abc_ObjId(pCand->pSub))  ) continue;
        
        // ===============================================================
        // 2. 收集受影响的 Fanout (Index-Based Collection)
        // ===============================================================
        Vec_PtrClear( vModifiedFanouts );
        Vec_IntClear( vModifiedFaninId );
        Abc_Obj_t * pFanout;
        int k;
        Abc_ObjForEachFanout( pDriverOldReg, pFanout, k ) {
            // get fanin idx
            int nFanins = Abc_ObjFaninNum(pFanout);
            for ( int idx = 0; idx < nFanins; idx++ ) {
                if ( Abc_ObjRegular(Abc_ObjFanin(pFanout, idx)) == pDriverOldReg ) {
                    Vec_PtrPush( vModifiedFanouts, pFanout );
                    Vec_IntPush( vModifiedFaninId, idx );
                }
            }
        }
        if ( Vec_PtrSize(vModifiedFanouts) == 0 ) continue;

        // ===============================================================
        // 3. 执行修改 (Commit using PatchFaninId + XOR)
        // ===============================================================
        Vec_PtrForEachEntry( Abc_Obj_t *, vModifiedFanouts, pFanout, k ) {
            Abc_ObjPatchFaninId( pFanout, Vec_IntEntry( vModifiedFaninId, k ), pDriverNew );
        }

        // 防环检查
        if ( !Abc_NtkIsAcyclic(pNtkLAC) ) {
            if ( fVerbose ) printf("  [Skip] Candidate %d created a cycle (Rolling back).\n", i);
            // 立即回滚
            Vec_PtrForEachEntry( Abc_Obj_t *, vModifiedFanouts, pFanout, k ) {
                Abc_ObjPatchFaninId( pFanout,  
                                    Vec_IntEntry( vModifiedFaninId, k ), 
                                    Abc_ObjNotCond( pDriverOldReg,  Abc_ObjIsComplement(pDriverNew) ) 
                                );
            }
            continue; 
        }

        // ===============================================================
        // 4. SAT 验证
        // ===============================================================
        Abc_Ntk_t * pMiter = Abc_NtkBuildHammingMiterFull( pNtkGold, pNtkLAC, pParams->nMaxError );
        // int satResult = Abc_NtkMiterSat( pMiter, 0, 0, 0, NULL, NULL );
        int satResult = Abc_NtkMiterSat( pMiter, (ABC_INT64_T)500000, (ABC_INT64_T)50000000, 0, NULL, NULL );
        
        // ===============================================================
        // 5. 决策 (Commit or Rollback)
        // ===============================================================
        if ( satResult == 1 ) { // UNSAT -> Accepted
            char * pOldName = Abc_ObjName(pPoTargLAC);
            char * pNewName = Abc_ObjName(pPoSubLAC);
            if ( fVerbose ) printf("  [Accept] Candidate %d (%d<%s> <- %d<%s>, %s, Gain: %d, Error: %d) applied.\n", i, 
                                    Abc_ObjId(pCand->pTarg), 
                                    pOldName, 
                                    Abc_ObjId(pCand->pSub), 
                                    pNewName, 
                                    pCand->Type==2?"BUF":"INV", 
                                    pCand->Gain,
                                    pCand->ErrorVal);
            nValidSatCands++;
            Vec_BitWriteEntry( vReplaced, Abc_ObjId(pCand->pTarg), 1 );
            Vec_BitWriteEntry( vReplaced, Abc_ObjId(pCand->pSub), 1 );
            fprintf( pFile, "%s %s%s\n", 
                Abc_ObjName(pCand->pTarg), 
                (pCand->Type == 3 ? "!" : ""), 
                Abc_ObjName(pCand->pSub) 
            );
        } else { // Reject
            if ( satResult == 0 && tUniquePatterns ) {
                int nPis = Abc_NtkPiNum(pMiter);
                char * pPatternStr = ABC_ALLOC( char, nPis + 1 );
                Vec_Ptr_t * vPisSorted = Vec_PtrAlloc( nPis );
                Abc_Obj_t * pPi; int x;
                Abc_NtkForEachPi( pMiter, pPi, x ) { pPi->iTemp = x; Vec_PtrPush( vPisSorted, pPi ); }
                qsort( Vec_PtrArray(vPisSorted), Vec_PtrSize(vPisSorted), sizeof(void*), Abc_ObjNameCompare );
                Vec_PtrForEachEntry( Abc_Obj_t *, vPisSorted, pPi, x ) 
                    pPatternStr[x] = (pMiter->pModel[pPi->iTemp] == 0) ? '0' : '1';
                pPatternStr[nPis] = '\0';
                Vec_PtrFree( vPisSorted );
                if ( !st__is_member( tUniquePatterns, pPatternStr ) ) st__insert( tUniquePatterns, pPatternStr, NULL );
                else ABC_FREE( pPatternStr );
            }

            // [回滚] XOR 对称回滚
            Vec_PtrForEachEntry( Abc_Obj_t *, vModifiedFanouts, pFanout, k ) {
                Abc_ObjPatchFaninId( pFanout,  
                                    Vec_IntEntry( vModifiedFaninId, k ), 
                                    Abc_ObjNotCond( pDriverOldReg,  Abc_ObjIsComplement(pDriverNew) ) );
            }
        }
        Abc_NtkDelete( pMiter );
    }

    // ===================================================================
    // 6. 导出结果
    // ===================================================================
    // 6.1 导出最终 LAC 网表
    if ( pFileNameFinal ) {
        if ( fVerbose ) printf("Dumping final LAC netlist to %s...\n", pFileNameFinal);
        // 清理伪 PO (可选)
        Abc_NtkRemoveTempPos(pNtkLAC); 
        // 转为 SOP 网表以支持 EQN 导出
        Abc_Ntk_t * pNtktemp = Abc_NtkStrash( pNtkLAC, 1, 0, 0 );
        Io_Write( pNtktemp, pFileNameFinal, IO_FILE_EQN ); 
        Abc_NtkDelete( pNtktemp );
    }
    
    // 6.2 导出反例 Patterns
    if ( tUniquePatterns ) {
        if ( st__count( tUniquePatterns ) > 0 ) {
            if ( fVerbose ) printf("Dumping %d unique counter-example patterns to %s...\n", st__count(tUniquePatterns), pFileNamePat);
            FILE * pFilePat = fopen( pFileNamePat, "a" ); // 追加模式
            if ( pFilePat ) {
                st__generator * gen; char * pPat;
                st__foreach_item( tUniquePatterns, gen, (const char **)&pPat, NULL ) {
                    fprintf( pFilePat, "%s\n", pPat );
                    ABC_FREE( pPat );
                }
                fclose( pFilePat );
            } else {
                Abc_Print( -1, "Error: Cannot open pattern file for writing.\n");
            }
        }
        st__free_table( tUniquePatterns );
    }
    // 清理资源
    Vec_BitFree( vReplaced ); 
    Vec_PtrFree( vModifiedFanouts );
    Vec_IntFree( vModifiedFaninId );
    Abc_NtkDelete( pNtkLAC ); 
    fclose( pFile );
    if ( fVerbose ) printf("Final Valid Candidates (SAT Verified): %d / %d\n", nValidSatCands, Vec_PtrSize(vCands));
    return nValidSatCands;
}

// ===========================================================================
// 主命令: 生成 SASIMI 等价类候选并导出
// ===========================================================================
int Abc_CommandDumpSASIMILACClasses(Abc_Frame_t * pAbc, int argc, char ** argv) 
{
    Sasimi_Params_t Params;
    memset( &Params, 0, sizeof(Sasimi_Params_t) );
    Params.nPatterns   = 2048; 
    Params.nMinGain    = 2;    
    Params.nMaxError   = 0;    
    Params.nTopK       = 50; 
    Params.pExtPatterns = NULL;
    Params.nExtPatNum  = 0;

    int c, i;
    Sasimi_Cand_t * pCand; 
    char * pFileNameIn;
    char * pFileNameOut;
    char * pFileNamePat = NULL;
    char * pFileNameGold = NULL;
    int fVerbose = 0;

    Abc_Ntk_t * pNtkInput = NULL;
    Abc_Ntk_t * pNtkGold = NULL;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "Rtmkpgvh" ) ) != EOF ) {
        switch ( c ) {
        case 'R': if ( globalUtilOptind >= argc ) goto usage; Params.nPatterns = atoi(argv[globalUtilOptind++]); break;
        case 't': if ( globalUtilOptind >= argc ) goto usage; Params.nMinGain = atoi(argv[globalUtilOptind++]); break;
        case 'm': if ( globalUtilOptind >= argc ) goto usage; Params.nMaxError = atoi(argv[globalUtilOptind++]); break;
        case 'k': if ( globalUtilOptind >= argc ) goto usage; Params.nTopK = atoi(argv[globalUtilOptind++]); break;
        case 'p': if ( globalUtilOptind >= argc ) goto usage; pFileNamePat = argv[globalUtilOptind++]; break;
        case 'g': if ( globalUtilOptind >= argc ) goto usage; pFileNameGold = argv[globalUtilOptind++]; break;
        case 'v': fVerbose ^= 1; break;
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) {
        Abc_Print( -1, "Error: Missing input or output filename.\n" );
        goto usage;
    }
    pFileNameIn  = argv[globalUtilOptind];
    pFileNameOut = argv[globalUtilOptind + 1];

    // 1. 读取网表 (Input & Golden)
    pNtkInput = Io_Read( pFileNameIn, IO_FILE_EQN, 1, 0 );
    if ( pNtkInput == NULL ) return 1;
    if ( !Abc_NtkIsStrash(pNtkInput) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkInput, 1, 0, 0 );
        Abc_NtkDelete( pNtkInput );
        pNtkInput = pTemp;
    }

    if ( pFileNameGold ) {
        pNtkGold = Io_Read( pFileNameGold, IO_FILE_EQN, 1, 0 );
        if ( pNtkGold == NULL ) { Abc_NtkDelete( pNtkInput ); return 1; }
        if ( !Abc_NtkIsStrash(pNtkGold) ) {
            Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkGold, 1, 0, 0 );
            Abc_NtkDelete( pNtkGold );
            pNtkGold = pTemp;
        }
    } else {
        printf("Warning: No Golden Model provided. Assuming Input netlist has all PIs.\n");
        pNtkGold = Abc_NtkDup( pNtkInput );
    }

    // 2. PI/PO 严格对齐 (关键修复)
    // 即使 Input 缺 PI，以 Golden 为准补全
    int nTotalPis = Abc_NtkPiNum(pNtkGold);
    
    if ( Abc_NtkPiNum(pNtkInput) > nTotalPis ) nTotalPis = Abc_NtkPiNum(pNtkInput);
    Params.nTotalPis = nTotalPis;
    Abc_NtkInsertPseudoPis( pNtkInput, nTotalPis );
    Abc_NtkInsertPseudoPis( pNtkGold,  nTotalPis );
    Abc_NtkSortPisByName( pNtkInput );
    Abc_NtkSortPisByName( pNtkGold );

    if ( fVerbose ) {
        Abc_NtkCheckPiOrder(pNtkInput, "Input-PI");
        Abc_NtkCheckPiOrder(pNtkGold, "Gold-PI");
    }

    // 3. 加载外部 Patterns
    if ( pFileNamePat ) {
        int nLoaded = 0;
        int * pFilePats = LoadPatternsFromFile( pFileNamePat, nTotalPis, &nLoaded );
        if ( pFilePats ) {
            Params.pExtPatterns = pFilePats;
            Params.nExtPatNum   = nLoaded;
            if ( Params.nExtPatNum > Params.nPatterns ) {
                Params.nPatterns = Params.nExtPatNum;
                if ( Params.nPatterns % 32 != 0 ) Params.nPatterns = ((Params.nPatterns / 32) + 1) * 32;
            }
        }
    }

    // 4. 执行核心算法
    if ( fVerbose ) printf("Running SASIMI (Pats=%d, Ext=%d, Gain=%d, Err=%d)...\n", 
                           Params.nPatterns, Params.nExtPatNum, Params.nMinGain, Params.nMaxError);
    
    Vec_Ptr_t * vCands = Abc_NtkSasimiFindCandidates( pNtkInput, pNtkGold, &Params );

    if ( fVerbose ) printf("Found %d SASIMI LAC candidates.\n", Vec_PtrSize(vCands));
    // 5. 导出
    FILE * pFile = fopen( pFileNameOut, "w" );
    if ( pFile == NULL ) {
        Abc_Print( -1, "Error: Cannot open output file %s.\n", pFileNameOut );
    } else {
        Vec_PtrForEachEntry( Sasimi_Cand_t *, vCands, pCand, i ) {
            // debug， print LAC mesg
            printf( "LAC Candidate: Target=%s, Substitute=%s%s, Gain=%d, Error=%d, Score=%.2f\n",
                    Abc_ObjName(pCand->pTarg),
                    (pCand->Type == 3 ? "!" : ""),
                    Abc_ObjName(pCand->pSub),
                    pCand->Gain,
                    pCand->ErrorVal,
                    pCand->Score
            );
            fprintf( pFile, "%s %s%s\n", 
                Abc_ObjName(pCand->pTarg),          
                (pCand->Type == 3 ? "!" : ""),      
                Abc_ObjName(pCand->pSub)            
            );
        }
        fclose( pFile );
        if ( fVerbose ) printf("Successfully wrote %d LAC candidates.\n", Vec_PtrSize(vCands));
    }

    // 清理
    Vec_PtrForEachEntry( Sasimi_Cand_t *, vCands, pCand, i ) ABC_FREE( pCand );
    Vec_PtrFree( vCands );
    if ( Params.pExtPatterns ) ABC_FREE( Params.pExtPatterns );
    if ( pNtkInput ) Abc_NtkDelete( pNtkInput );
    if ( pNtkGold )  Abc_NtkDelete( pNtkGold );

    return 0;

usage:
    Abc_Print( -2, "usage: get_sasimi_classes -g <gold> -p <pat> ... <in> <out>\n" );
    Abc_Print( -2, "\t         generates SASIMI LAC candidates with Golden Model verification\n" );
    Abc_Print( -2, "\t-R <num> : total simulation patterns [default = %d]\n", Params.nPatterns );
    Abc_Print( -2, "\t-p <file>: external pattern file (.pat)\n" );
    Abc_Print( -2, "\t-g <file>: golden model file (.eqn) [REQUIRED]\n" );
    Abc_Print( -2, "\t-t <num> : minimum gain threshold [default = %d]\n", Params.nMinGain );
    Abc_Print( -2, "\t-m <num> : maximum error count [default = %d]\n", Params.nMaxError );
    Abc_Print( -2, "\t-k <num> : max candidates to output [default = %d]\n", Params.nTopK );
    Abc_Print( -2, "\t-v       : verbose output\n" );
    return 1;
}



// ===========================================================================
// 主命令: 生成 SASIMI 等价类候选并导出（验证版本，对TOK-K就地执行SAT检测，剔除掉失败的）
// ===========================================================================
int Abc_CommandDumpSASIMILACClassesWithSATcheck(Abc_Frame_t * pAbc, int argc, char ** argv) 
{
    Sasimi_Params_t Params;
    memset( &Params, 0, sizeof(Sasimi_Params_t) );
    Params.nPatterns   = 2048; 
    Params.nMinGain    = 0;  
    Params.nMinLevelDiff  = 0;    
    Params.nMaxError   = 0;    
    Params.nTopK       = 50; 
    Params.pExtPatterns = NULL;
    Params.nExtPatNum  = 0;

    int c, i;
    Sasimi_Cand_t * pCand; 
    char * pFileNameIn;
    char * pFileNameOut;
    char * pFileNamePat = NULL;
    char * pFileNameGold = NULL;
    char * pFileNameFinal = NULL; 
    char * pFileNameCands = NULL;
    int fVerbose = 0;

    Abc_Ntk_t * pNtkInput = NULL;
    Abc_Ntk_t * pNtkGold = NULL;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "Rtmkpgvhoc" ) ) != EOF ) {
        switch ( c ) {
        case 'R': if ( globalUtilOptind >= argc ) goto usage; Params.nPatterns = atoi(argv[globalUtilOptind++]); break;
        case 't': if ( globalUtilOptind >= argc ) goto usage; Params.nMinGain = atoi(argv[globalUtilOptind++]); break;
        case 'd': if ( globalUtilOptind >= argc ) goto usage; Params.nMinLevelDiff = atoi(argv[globalUtilOptind++]); break;
        case 'm': if ( globalUtilOptind >= argc ) goto usage; Params.nMaxError = atoi(argv[globalUtilOptind++]); break;
        case 'k': if ( globalUtilOptind >= argc ) goto usage; Params.nTopK = atoi(argv[globalUtilOptind++]); break;
        case 'p': if ( globalUtilOptind >= argc ) goto usage; pFileNamePat = argv[globalUtilOptind++]; break;
        case 'g': if ( globalUtilOptind >= argc ) goto usage; pFileNameGold = argv[globalUtilOptind++]; break;
        case 'o': if ( globalUtilOptind >= argc ) goto usage; pFileNameFinal = argv[globalUtilOptind++]; break;
        case 'c': if ( globalUtilOptind >= argc ) goto usage; pFileNameCands = argv[globalUtilOptind++]; break;
        case 'v': fVerbose ^= 1; break;
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) {
        Abc_Print( -1, "Error: Missing input or output filename.\n" );
        goto usage;
    }
    pFileNameIn  = argv[globalUtilOptind];
    pFileNameOut = argv[globalUtilOptind + 1];

    // 1. 读取网表 (Input & Golden)
    pNtkInput = Io_Read( pFileNameIn, IO_FILE_EQN, 1, 0 );
    if ( pNtkInput == NULL ) return 1;
    if ( !Abc_NtkIsStrash(pNtkInput) ) {
        Abc_NtkSweep(pNtkInput, 1);
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkInput, 1, 0, 0 );
        Abc_NtkDelete( pNtkInput );
        pNtkInput = pTemp;
    }

    if ( pFileNameGold ) {
        pNtkGold = Io_Read( pFileNameGold, IO_FILE_EQN, 1, 0 );
        if ( pNtkGold == NULL ) { Abc_NtkDelete( pNtkInput ); return 1; }
        if ( !Abc_NtkIsStrash(pNtkGold) ) {
            Abc_NtkSweep(pNtkGold, 1);
            Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkGold, 1, 0, 0 );
            Abc_NtkDelete( pNtkGold );
            pNtkGold = pTemp;
        }
    } else {
        printf("Warning: No Golden Model provided. Assuming Input netlist has all PIs.\n");
        pNtkGold = Abc_NtkDup( pNtkInput );
    }

    // 2. PI/PO 严格对齐 (关键修复)
    // 即使 Input 缺 PI，以 Golden 为准补全
    int nTotalPis = Abc_NtkPiNum(pNtkGold);
    
    if ( Abc_NtkPiNum(pNtkInput) > nTotalPis ) nTotalPis = Abc_NtkPiNum(pNtkInput);
    Params.nTotalPis = nTotalPis;
    Abc_NtkInsertPseudoPis( pNtkInput, nTotalPis );
    Abc_NtkInsertPseudoPis( pNtkGold,  nTotalPis );
    Abc_NtkSortPisByName( pNtkInput );
    Abc_NtkSortPisByName( pNtkGold );

    if ( fVerbose ) {
        Abc_NtkCheckPiOrder(pNtkInput, "Input-PI");
        Abc_NtkCheckPiOrder(pNtkGold, "Gold-PI");
    }

    // 3. 加载外部 Patterns
    if ( pFileNamePat ) {
        int nLoaded = 0;
        int * pFilePats = LoadPatternsFromFile( pFileNamePat, nTotalPis, &nLoaded );
        if ( pFilePats ) {
            Params.pExtPatterns = pFilePats;
            Params.nExtPatNum   = nLoaded;
            if ( Params.nExtPatNum > Params.nPatterns ) {
                Params.nPatterns = Params.nExtPatNum;
                if ( Params.nPatterns % 32 != 0 ) Params.nPatterns = ((Params.nPatterns / 32) + 1) * 32;
            }
        }
    }

    // 4. 执行核心算法
    Vec_Ptr_t * vCands;
    abctime clk = Abc_Clock(); // 计时器开始 (start1)
    if ( pFileNameCands ) {
        // [新增分支] 如果提供了候选文件，使用快速验证模式
        if ( fVerbose ) printf("Running SASIMI in Verification Mode (Cands=%s)...\n", pFileNameCands);
        vCands = Abc_NtkSasimiGetExtCandidates( pNtkInput, pNtkGold, &Params, pFileNameCands );
    } else {
        // [原有分支] 否则执行全量搜索
        if ( fVerbose ) printf("Running SASIMI (Pats=%d, Ext=%d, Gain=%d, Err=%d)...\n", Params.nPatterns, Params.nExtPatNum, Params.nMinGain, Params.nMaxError);
        vCands = Abc_NtkSasimiFindCandidates( pNtkInput, pNtkGold, &Params );
    }
    if ( fVerbose ) {
        printf("Found %d SASIMI LAC candidates.  ", Vec_PtrSize(vCands));
        ABC_PRT( "Candidate search time", Abc_Clock() - clk ); // 计时结束并打印 (end1)
    }

    // 5. SAT 验证与导出
    clk = Abc_Clock(); // 计时器重置 (start2)
    Sasimi_VerifyAndExport( pNtkInput, pNtkGold, vCands, &Params,  pFileNameOut, pFileNameFinal, pFileNamePat, fVerbose );
    if ( fVerbose ) {
        ABC_PRT( "SAT verification and export time", Abc_Clock() - clk ); // 计时结束并打印 (end2)
    }

    // 清理
    Vec_PtrForEachEntry( Sasimi_Cand_t *, vCands, pCand, i ) ABC_FREE( pCand );
    Vec_PtrFree( vCands );
    if ( Params.pExtPatterns ) ABC_FREE( Params.pExtPatterns );
    if ( pNtkInput ) Abc_NtkDelete( pNtkInput );
    if ( pNtkGold )  Abc_NtkDelete( pNtkGold );

    return 0;

usage:
    Abc_Print( -2, "usage: get_sasimi_classes -g <gold> -p <pat> ... <in> <out>\n" );
    Abc_Print( -2, "\t         generates SASIMI LAC candidates with Golden Model verification\n" );
    Abc_Print( -2, "\t-R <num> : total simulation patterns [default = %d]\n", Params.nPatterns );
    Abc_Print( -2, "\t-p <file>: external pattern file (.pat)\n" );
    Abc_Print( -2, "\t-g <file>: golden model file (.eqn) [REQUIRED]\n" );
    Abc_Print( -2, "\t-t <num> : minimum gain threshold [default = %d]\n", Params.nMinGain );
    Abc_Print( -2, "\t-d <num> : minimum level difference [default = %d]\n", Params.nMinLevelDiff );
    Abc_Print( -2, "\t-m <num> : maximum error count [default = %d]\n", Params.nMaxError );
    Abc_Print( -2, "\t-k <num> : max candidates to output [default = %d]\n", Params.nTopK );
    Abc_Print( -2, "\t-o <file>: output final LAC netlist (.eqn)\n" );
    Abc_Print( -2, "\t-c <file>: external candidate file (union_lac_cands.txt) [OPTIONAL]\n" );
    Abc_Print( -2, "\t-v       : verbose output\n" );
    return 1;
}

/**
 * @brief 为 Baseline 准备网表：遍历所有内部节点，强制创建 rc_ 开头的 PO
 * 这样做的目的是模拟 E-graph 导出的 "展平" 结构，使 SASIMI 能够看到网表内部的所有节点。
 */
static void Abc_NtkInjectBaselinePseudoPos( Abc_Ntk_t * pNtk )
{
    Abc_Obj_t * pObj, * pPoNew;
    int i;
    char Buffer[2000];

    // 务必确保是在 Logic Network (Netlist) 状态下操作，或者 AIG 状态下
    // 这里我们遍历所有的 Node (Logic Gates)
    // 注意：使用 Vec_Ptr 收集现有节点，因为我们将在循环中添加新 PO，这会改变 ObjList
    Vec_Ptr_t * vNodes = Abc_NtkDfs( pNtk, 0 );
    
    Vec_PtrForEachEntry( Abc_Obj_t *, vNodes, pObj, i )
    {
        // 跳过 PI, PO, Constant, Box 等，只关注内部逻辑节点
        if ( !Abc_ObjIsNode(pObj) ) continue;

        // 创建新的 PO
        pPoNew = Abc_NtkCreatePo( pNtk );
        // 连接：新 PO 的输入是当前内部节点
        Abc_ObjAddFanin( pPoNew, pObj );

        // 命名：强制使用 rc_ 前缀 + 原节点名 (或 ID)
        // 如果原节点有名，用原名；否则用 ID
        char * pName = Abc_ObjName(pObj);
        if ( pName )
            sprintf( Buffer, "rc_%s", pName );
        else
            sprintf( Buffer, "rc_n%d", Abc_ObjId(pObj) );

        Abc_ObjAssignName( pPoNew, Buffer, NULL );
    }
    
    Vec_PtrFree( vNodes );
    
    // 更新网表的 PI/PO 计数信息等
    Abc_NtkOrderCisCos( pNtk );
}


// ===========================================================================
// Baseline 命令: 对普通 EQN 强制暴露内部节点后运行 SASIMI + SAT 验证
// ===========================================================================
int Abc_CommandDumpSASIMILACClassesWithSATcheckBaseline(Abc_Frame_t * pAbc, int argc, char ** argv) 
{
    Sasimi_Params_t Params;
    memset( &Params, 0, sizeof(Sasimi_Params_t) );
    Params.nPatterns    = 2048; 
    Params.nMinGain     = 0;  
    Params.nMinLevelDiff= 0;    
    Params.nMaxError    = 0;    
    Params.nTopK        = 50; 
    Params.pExtPatterns = NULL;
    Params.nExtPatNum   = 0;

    int c, i;
    Sasimi_Cand_t * pCand; 
    char * pFileNameIn;
    char * pFileNameOut;      // 输出候选列表文件 (.txt)
    char * pFileNamePat = NULL;
    char * pFileNameGold = NULL;
    char * pFileNameFinal = NULL; // 输出最终网表文件 (.eqn)
    char * pFileNameCands = NULL; // 输入候选文件 (Verification Mode)
    int fVerbose = 0;

    Abc_Ntk_t * pNtkInput = NULL;
    Abc_Ntk_t * pNtkGold = NULL;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "Rtmkpgvhocd" ) ) != EOF ) { // Added 'd'
        switch ( c ) {
        case 'R': if ( globalUtilOptind >= argc ) goto usage; Params.nPatterns = atoi(argv[globalUtilOptind++]); break;
        case 't': if ( globalUtilOptind >= argc ) goto usage; Params.nMinGain = atoi(argv[globalUtilOptind++]); break;
        case 'd': if ( globalUtilOptind >= argc ) goto usage; Params.nMinLevelDiff = atoi(argv[globalUtilOptind++]); break;
        case 'm': if ( globalUtilOptind >= argc ) goto usage; Params.nMaxError = atoi(argv[globalUtilOptind++]); break;
        case 'k': if ( globalUtilOptind >= argc ) goto usage; Params.nTopK = atoi(argv[globalUtilOptind++]); break;
        case 'p': if ( globalUtilOptind >= argc ) goto usage; pFileNamePat = argv[globalUtilOptind++]; break;
        case 'g': if ( globalUtilOptind >= argc ) goto usage; pFileNameGold = argv[globalUtilOptind++]; break;
        case 'o': if ( globalUtilOptind >= argc ) goto usage; pFileNameFinal = argv[globalUtilOptind++]; break;
        case 'c': if ( globalUtilOptind >= argc ) goto usage; pFileNameCands = argv[globalUtilOptind++]; break;
        case 'v': fVerbose ^= 1; break;
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) {
        Abc_Print( -1, "Error: Missing input or output filename.\n" );
        goto usage;
    }
    pFileNameIn  = argv[globalUtilOptind];
    pFileNameOut = argv[globalUtilOptind + 1];

    // =======================================================================
    // 1. 读取网表 & Baseline 预处理
    // =======================================================================
    // 1.1 读取 Input
    pNtkInput = Io_Read( pFileNameIn, IO_FILE_EQN, 1, 0 );
    if ( pNtkInput == NULL ) return 1;

    // 1.2 [关键] 注入 rc_ Pseudo-POs
    if ( fVerbose ) printf("Baseline Mode: Injecting 'rc_' Pseudo-POs for all internal nodes...\n");
    Abc_NtkInjectBaselinePseudoPos( pNtkInput );

    // 1.3 Strash
    if ( !Abc_NtkIsStrash(pNtkInput) ) {
        Abc_NtkSweep(pNtkInput, 1);
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkInput, 1, 0, 0 );
        Abc_NtkDelete( pNtkInput );
        pNtkInput = pTemp;
    }

    // 1.4 读取 Golden (必须保持纯净，无 rc_ PO)
    if ( pFileNameGold ) {
        pNtkGold = Io_Read( pFileNameGold, IO_FILE_EQN, 1, 0 );
        if ( pNtkGold == NULL ) { Abc_NtkDelete( pNtkInput ); return 1; }
        if ( !Abc_NtkIsStrash(pNtkGold) ) {
            Abc_NtkSweep(pNtkGold, 1);
            Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkGold, 1, 0, 0 );
            Abc_NtkDelete( pNtkGold );
            pNtkGold = pTemp;
        }
    } else {
        // 如果没有 Gold，重新读入一遍 Clean Input 作为 Gold
        if ( fVerbose ) printf("Warning: No Golden Model provided. Using clean Input as Gold.\n");
        pNtkGold = Io_Read( pFileNameIn, IO_FILE_EQN, 1, 0 );
        if ( !Abc_NtkIsStrash(pNtkGold) ) {
             Abc_NtkSweep(pNtkGold, 1);
             Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkGold, 1, 0, 0 );
             Abc_NtkDelete( pNtkGold );
             pNtkGold = pTemp;
        }
    }

    // =======================================================================
    // 2. PI 对齐
    // =======================================================================
    int nTotalPis = Abc_NtkPiNum(pNtkGold);
    if ( Abc_NtkPiNum(pNtkInput) > nTotalPis ) nTotalPis = Abc_NtkPiNum(pNtkInput);
    
    Params.nTotalPis = nTotalPis;
    Abc_NtkInsertPseudoPis( pNtkInput, nTotalPis );
    Abc_NtkInsertPseudoPis( pNtkGold,  nTotalPis );
    Abc_NtkSortPisByName( pNtkInput );
    Abc_NtkSortPisByName( pNtkGold );

    if ( fVerbose ) {
        Abc_NtkCheckPiOrder(pNtkInput, "Input-PI");
        Abc_NtkCheckPiOrder(pNtkGold, "Gold-PI");
    }

    // =======================================================================
    // 3. 加载 Patterns
    // =======================================================================
    if ( pFileNamePat ) {
        int nLoaded = 0;
        int * pFilePats = LoadPatternsFromFile( pFileNamePat, nTotalPis, &nLoaded );
        if ( pFilePats ) {
            Params.pExtPatterns = pFilePats;
            Params.nExtPatNum   = nLoaded;
            if ( Params.nExtPatNum > Params.nPatterns ) {
                Params.nPatterns = Params.nExtPatNum;
                if ( Params.nPatterns % 32 != 0 ) Params.nPatterns = ((Params.nPatterns / 32) + 1) * 32;
            }
        }
    }

    // =======================================================================
    // 4. 执行 SASIMI 查找
    // =======================================================================
    if ( fVerbose ) printf("Running SASIMI Baseline (Pats=%d, Gain=%d, Err=%d)...\n", Params.nPatterns, Params.nMinGain, Params.nMaxError);
    
    Vec_Ptr_t * vCands;
    if ( pFileNameCands ) {
        if ( fVerbose ) printf("Running SASIMI in Verification Mode (Cands=%s)...\n", pFileNameCands);
        vCands = Abc_NtkSasimiGetExtCandidates( pNtkInput, pNtkGold, &Params, pFileNameCands );
    } else {
        vCands = Abc_NtkSasimiFindCandidates( pNtkInput, pNtkGold, &Params );
    }
    if ( fVerbose ) printf("Found %d SASIMI LAC candidates.\n", Vec_PtrSize(vCands));

    // =======================================================================
    // 5. SAT 验证与导出
    // =======================================================================
    Sasimi_VerifyAndExport( pNtkInput, pNtkGold, vCands, &Params,  pFileNameOut, pFileNameFinal, pFileNamePat, fVerbose );

    // Cleanup
    Vec_PtrForEachEntry( Sasimi_Cand_t *, vCands, pCand, i ) ABC_FREE( pCand );
    Vec_PtrFree( vCands );
    if ( Params.pExtPatterns ) ABC_FREE( Params.pExtPatterns );
    if ( pNtkInput ) Abc_NtkDelete( pNtkInput );
    if ( pNtkGold )  Abc_NtkDelete( pNtkGold );

    return 0;

usage:
    Abc_Print( -2, "usage: sasimi_baseline_sat [-R <num>] [-p <file>] [-g <file>] [-t <num>] [-d <num>] [-m <num>] [-k <num>] [-o <file>] [-c <file>] [-v] <file_in> <file_out>\n" );
    Abc_Print( -2, "\t          performs SASIMI approximate synthesis on a standard netlist (Baseline Mode)\n" );
    Abc_Print( -2, "\t          Note: Injects 'rc_' pseudo-POs for all internal nodes to enable deep logic approximation.\n" );
    Abc_Print( -2, "\t-g <file> : golden model file (.eqn) for SAT verification [REQUIRED or uses input]\n" );
    Abc_Print( -2, "\t-R <num>  : number of random simulation patterns [default = %d]\n", Params.nPatterns );
    Abc_Print( -2, "\t-p <file> : external pattern file (.pat) for simulation/verification\n" );
    Abc_Print( -2, "\t-t <num>  : minimum gain threshold to consider a candidate [default = %d]\n", Params.nMinGain );
    Abc_Print( -2, "\t-d <num>  : minimum level difference (Topological constraints) [default = %d]\n", Params.nMinLevelDiff );
    Abc_Print( -2, "\t-m <num>  : maximum error count allowed (Hamming distance) [default = %d]\n", Params.nMaxError );
    Abc_Print( -2, "\t-k <num>  : max candidates to keep/output [default = %d]\n", Params.nTopK );
    Abc_Print( -2, "\t-o <file> : output final approximated netlist file (.eqn)\n" );
    Abc_Print( -2, "\t-c <file> : external candidate file (for Verification Mode only)\n" );
    Abc_Print( -2, "\t-v        : toggle verbose output [default = %s]\n", fVerbose ? "yes" : "no" );
    Abc_Print( -2, "\t<file_in> : input network file (.eqn)\n" );
    Abc_Print( -2, "\t<file_out>: output candidate list file (.txt)\n" );
    return 1;
}
// ----------------------------------------查找SASIM等价点 endin------------------------------------------

// ----------------------------------------海明距离 miter SAT solver begin------------------------------------------
#define Abc_AigConst0(pNtk) Abc_ObjNot(Abc_AigConst1(pNtk))
// ===========================================================================
// 辅助函数：硬件逻辑构造
// ===========================================================================

// 1. 全加器 (Full Adder)
static void CreateFullAdder( Abc_Ntk_t * pNtk, Abc_Obj_t * a, Abc_Obj_t * b, Abc_Obj_t * cin, 
                             Abc_Obj_t ** pSum, Abc_Obj_t ** pCout )
{
    Abc_Aig_t * pMan = (Abc_Aig_t *)pNtk->pManFunc;
    Abc_Obj_t * axorb = Abc_AigXor( pMan, a, b );
    *pSum  = Abc_AigXor( pMan, axorb, cin );
    
    Abc_Obj_t * ab    = Abc_AigAnd( pMan, a, b );
    Abc_Obj_t * xc    = Abc_AigAnd( pMan, axorb, cin );
    *pCout = Abc_AigOr( pMan, ab, xc );
}

// 2. 向量加法: 将单 bit 加到 sumVec
static Vec_Ptr_t * AddBitToVector( Abc_Ntk_t * pNtk, Vec_Ptr_t * sumVec, Abc_Obj_t * bit )
{
    Vec_Ptr_t * newSum = Vec_PtrAlloc( Vec_PtrSize(sumVec) + 1 );
    Abc_Obj_t * carry = bit;
    Abc_Obj_t * a, * s, * c_out;
    int i;

    Vec_PtrForEachEntry( Abc_Obj_t *, sumVec, a, i )
    {
        CreateFullAdder( pNtk, a, carry, Abc_AigConst0(pNtk), &s, &c_out );
        Vec_PtrPush( newSum, s );
        carry = c_out;
    }
    Vec_PtrPush( newSum, carry );
    return newSum;
}

// 3. 比较器: Check if sumVec > threshold
static Abc_Obj_t * BuildGreaterThanConst( Abc_Ntk_t * pNtk, Vec_Ptr_t * sumVec, int threshold )
{
    Abc_Aig_t * pMan = (Abc_Aig_t *)pNtk->pManFunc;
    int nBits = Vec_PtrSize(sumVec);

    Abc_Obj_t * isGT = Abc_AigConst0(pNtk); 
    Abc_Obj_t * isEQ = Abc_AigConst1(pNtk); 

    // 从高位向低位比较
    for ( int i = nBits - 1; i >= 0; --i )
    {
        Abc_Obj_t * bitVal = (Abc_Obj_t *)Vec_PtrEntry( sumVec, i );
        
        // [FIX] 防止移位溢出导致的幽灵位
        // 只有当 i 在 int 范围内 (0-30) 时，threshold 才可能有值
        // threshold 是 signed int，最高位是符号位，这里作为无符号处理限制在 30 位以内更安全
        int k_bit = 0;
        if ( i < 31 ) {
            k_bit = (threshold >> i) & 1;
        }

        if ( k_bit == 0 ) 
        {
            // Thr=0, Val=1 -> GT
            Abc_Obj_t * term = Abc_AigAnd( pMan, isEQ, bitVal );
            isGT = Abc_AigOr( pMan, isGT, term );
            
            // Thr=0, Val=0 -> Continue EQ
            isEQ = Abc_AigAnd( pMan, isEQ, Abc_ObjNot(bitVal) );
        }
        else // k_bit == 1
        {
            // Thr=1, Val=1 -> Continue EQ
            // Thr=1, Val=0 -> LT (不可能再大于了)
            isEQ = Abc_AigAnd( pMan, isEQ, bitVal );
        }
    }
    return isGT; 
}

// 4. Miter 构建 (增强版：名称检查)
static Abc_Ntk_t * Abc_NtkBuildHammingMiter( Abc_Ntk_t * pNtk1, Abc_Ntk_t * pNtk2, int threshold )
{
    // 清除 pCopy，防止脏指针
    Abc_NtkCleanCopy( pNtk1 );
    Abc_NtkCleanCopy( pNtk2 );

    Abc_Ntk_t * pMiter = Abc_NtkAlloc( ABC_NTK_STRASH, ABC_FUNC_AIG, 1 );
    pMiter->pName = Extra_UtilStrsav( "ham_miter_sorted" );

    Abc_AigConst1(pNtk1)->pCopy = Abc_AigConst1(pMiter);
    Abc_AigConst1(pNtk2)->pCopy = Abc_AigConst1(pMiter);
    
    Abc_Obj_t * pObj1, * pObj2;
    int i;

    // =========================================================
    // 1. 处理 PI (收集 -> 排序 -> 映射)
    //    这是确保导出 Pattern 顺序正确的关键！
    // =========================================================
    if ( Abc_NtkPiNum(pNtk1) != Abc_NtkPiNum(pNtk2) ) {
        printf("Error: PI count mismatch (%d vs %d)\n", Abc_NtkPiNum(pNtk1), Abc_NtkPiNum(pNtk2));
        Abc_NtkDelete(pMiter); return NULL;
    }

    // 1.1 收集 pNtk1 的所有 PI
    Vec_Ptr_t * vPisSorted = Vec_PtrAlloc( Abc_NtkPiNum(pNtk1) );
    Abc_NtkForEachPi( pNtk1, pObj1, i ) {
        Vec_PtrPush( vPisSorted, pObj1 );
    }

    // 1.2 按名字字典序排序
    qsort( Vec_PtrArray(vPisSorted), Vec_PtrSize(vPisSorted), sizeof(void*), Abc_ObjNameCompare );

    // 1.3 按排序后的顺序构建 Miter PI
    Vec_PtrForEachEntry( Abc_Obj_t *, vPisSorted, pObj1, i )
    {
        char * pName = Abc_ObjName(pObj1);
        
        // 在 pNtk2 中查找同名 PI
        pObj2 = Abc_NtkFindCi( pNtk2, pName );

        if ( pObj2 == NULL ) {
            printf("Error: PI '%s' found in circuit 1 but missing in circuit 2.\n", pName);
            Vec_PtrFree(vPisSorted); Abc_NtkDelete(pMiter); return NULL;
        }

        // 创建 Miter 的 PI (此时 Miter 的 PI 顺序就是字典序)
        Abc_Obj_t * pNewPi = Abc_NtkCreatePi( pMiter );
        Abc_ObjAssignName( pNewPi, pName, NULL ); 

        // 建立映射
        pObj1->pCopy = pNewPi; 
        pObj2->pCopy = pNewPi; 
    }
    Vec_PtrFree( vPisSorted );

    // =========================================================
    // 2. 复制逻辑锥 (基于已建立的 PI 映射)
    // =========================================================
    Abc_AigForEachAnd( pNtk1, pObj1, i )
        pObj1->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj1), Abc_ObjChild1Copy(pObj1) );
    
    Abc_AigForEachAnd( pNtk2, pObj2, i )
        pObj2->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj2), Abc_ObjChild1Copy(pObj2) );

    // =========================================================
    // 3. 处理 PO (收集 -> 排序 -> 差分)
    //    虽然对 Pattern 无影响，但保证加法树构建顺序一致，便于调试
    // =========================================================
    if ( Abc_NtkPoNum(pNtk1) != Abc_NtkPoNum(pNtk2) ) {
        printf("Error: PO count mismatch (%d vs %d)\n", Abc_NtkPoNum(pNtk1), Abc_NtkPoNum(pNtk2));
        Abc_NtkDelete(pMiter); return NULL;
    }

    // 3.1 收集 pNtk1 的所有 PO
    Vec_Ptr_t * vPosSorted = Vec_PtrAlloc( Abc_NtkPoNum(pNtk1) );
    Abc_NtkForEachPo( pNtk1, pObj1, i ) {
        Vec_PtrPush( vPosSorted, pObj1 );
    }

    // 3.2 按名字字典序排序
    qsort( Vec_PtrArray(vPosSorted), Vec_PtrSize(vPosSorted), sizeof(void*), Abc_ObjNameCompare );

    // 3.3 构建差异位向量
    Vec_Ptr_t * vDiffBits = Vec_PtrAlloc( Abc_NtkPoNum(pNtk1) );
    
    Vec_PtrForEachEntry( Abc_Obj_t *, vPosSorted, pObj1, i )
    {
        char * pName = Abc_ObjName(pObj1);
        
        pObj2 = Abc_NtkFindCo( pNtk2, pName );

        if ( pObj2 == NULL ) {
            printf("Error: PO '%s' found in circuit 1 but missing in circuit 2.\n", pName);
            Vec_PtrFree(vPosSorted); Vec_PtrFree(vDiffBits); Abc_NtkDelete(pMiter); return NULL;
        }

        Abc_Obj_t * pPo1Driver = Abc_ObjChild0Copy( pObj1 );
        Abc_Obj_t * pPo2Driver = Abc_ObjChild0Copy( pObj2 );
        
        // 构造 XOR
        Abc_Obj_t * pXor = Abc_AigXor( (Abc_Aig_t *)pMiter->pManFunc, pPo1Driver, pPo2Driver );
        Vec_PtrPush( vDiffBits, pXor );
    }
    Vec_PtrFree( vPosSorted );

    // =========================================================
    // 4. 构建加法树
    // =========================================================
    Vec_Ptr_t * vSum = Vec_PtrAlloc( 1 );
    Vec_PtrPush( vSum, Abc_AigConst0(pMiter) ); 

    Abc_Obj_t * pBit;
    Vec_PtrForEachEntry( Abc_Obj_t *, vDiffBits, pBit, i )
    {
        Vec_Ptr_t * vNextSum = AddBitToVector( pMiter, vSum, pBit );
        Vec_PtrFree( vSum );
        vSum = vNextSum;
    }
    Vec_PtrFree( vDiffBits );

    // =========================================================
    // 5. 比较器与输出
    // =========================================================
    Abc_Obj_t * pRes = BuildGreaterThanConst( pMiter, vSum, threshold );
    
    printf("Debug: Miter built (Sorted PIs/POs). Adder Width: %d bits. Threshold: %d\n", Vec_PtrSize(vSum), threshold);
    Vec_PtrFree( vSum );

    Abc_Obj_t * pMiterPo = Abc_NtkCreatePo( pMiter );
    Abc_ObjAddFanin( pMiterPo, pRes );
    Abc_ObjAssignName( pMiterPo, "miter_error_flag", NULL );

    return pMiter;
}

// 4. Miter 构建 (兼容 PI 缺失版本), pNtk1 = ori | pNtk2 = als
static Abc_Ntk_t * Abc_NtkBuildHammingMiterFull( Abc_Ntk_t * pNtk1, Abc_Ntk_t * pNtk2, int threshold )
{
    Abc_Obj_t * pObj, * pObj1, * pObj2, * pNewPi;
    Vec_Ptr_t * vNodes;
    int i;
    char * pName;
    Abc_NtkCleanCopy( pNtk1 );
    Abc_NtkCleanCopy( pNtk2 );
    Abc_Ntk_t * pMiter = Abc_NtkAlloc( ABC_NTK_STRASH, ABC_FUNC_AIG, 1 );
    pMiter->pName = Extra_UtilStrsav( "ham_miter_robust" );
    Abc_AigConst1(pNtk1)->pCopy = Abc_AigConst1(pMiter);
    Abc_AigConst1(pNtk2)->pCopy = Abc_AigConst1(pMiter);

    // =========================================================
    // 1. 处理 PI：构建唯一的名字并集 (使用字符串哈希)
    // =========================================================
    st__table * tMiterPis = st__init_table(strcmp, st__strhash); 
    Vec_Ptr_t * vAllNames = Vec_PtrAlloc( Abc_NtkPiNum(pNtk1) + Abc_NtkPiNum(pNtk2) );
    // 收集 Ntk1 的 PI
    Abc_NtkForEachPi( pNtk1, pObj1, i ) {
        pName = Abc_ObjName(pObj1);
        if ( !st__is_member( tMiterPis, pName ) ) {
            st__insert( tMiterPis, pName, NULL );
            Vec_PtrPush( vAllNames, pName );
        }
    }
    // 收集 Ntk2 的 PI (实现去重)
    Abc_NtkForEachPi( pNtk2, pObj2, i ) {
        pName = Abc_ObjName(pObj2);
        if ( !st__is_member( tMiterPis, pName ) ) {
            st__insert( tMiterPis, pName, NULL );
            Vec_PtrPush( vAllNames, pName );
        }
    }
    st__free_table( tMiterPis ); // 名字已存入 vAllNames，表可以释放了
    // 字典序排序，保证 Miter 的 PI 顺序固定（对生成的 Pattern 至关重要）
    Vec_PtrSort( vAllNames, 0 ); 
    // 在 Miter 中创建 PI 并映射回原电路
    Vec_PtrForEachEntry( char *, vAllNames, pName, i ) {
        pNewPi = Abc_NtkCreatePi( pMiter );
        Abc_ObjAssignName( pNewPi, pName, NULL );
        // 映射到 pNtk1 (如果存在)
        pObj1 = Abc_NtkFindCi( pNtk1, pName );
        if ( pObj1 ) pObj1->pCopy = pNewPi;
        // 映射到 pNtk2 (如果存在)
        pObj2 = Abc_NtkFindCi( pNtk2, pName );
        if ( pObj2 ) pObj2->pCopy = pNewPi;
    }
    Vec_PtrFree( vAllNames );

    // =========================================================
    // 2. 复制逻辑锥 (AIG 操作)
    // =========================================================
    // Abc_AigForEachAnd( pNtk1, pObj1, i )
    //     pObj1->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj1), Abc_ObjChild1Copy(pObj1) );
    // Abc_AigForEachAnd( pNtk2, pObj2, i )
    //     pObj2->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj2), Abc_ObjChild1Copy(pObj2) );
    vNodes = Abc_NtkDfs( pNtk1, 0 );
    Vec_PtrForEachEntry( Abc_Obj_t *, vNodes, pObj, i ) 
        pObj->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj), Abc_ObjChild1Copy(pObj) );
    Vec_PtrFree( vNodes );
    vNodes = Abc_NtkDfs( pNtk2, 0 );
    Vec_PtrForEachEntry( Abc_Obj_t *, vNodes, pObj, i )
        pObj->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj), Abc_ObjChild1Copy(pObj) );
    Vec_PtrFree( vNodes );

    // =========================================================
    // 3. 收集并构造差异位向量
    // =========================================================
    Vec_Ptr_t * vDiffBits = Vec_PtrAlloc(Abc_NtkPoNum(pNtk1)+1);
    Abc_NtkForEachPo( pNtk1, pObj1, i ) {
        pName = Abc_ObjName(pObj1);
        if ( strncmp(pName, "po", 2) != 0 ) continue;
        pObj2 = Abc_NtkFindCo( pNtk2, pName );
        if ( pObj2 ) {
            Abc_Obj_t * pXor = Abc_AigXor( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj1), Abc_ObjChild0Copy(pObj2) );
            Vec_PtrPush( vDiffBits, pXor );
        }
    }

    if ( Vec_PtrSize(vDiffBits) == 0 ) {
        Abc_Print(-1, "Error: No matching POs for miter.\n");
        Vec_PtrFree(vDiffBits); Abc_NtkDelete(pMiter); return NULL;
    }

    // =========================================================
    // 4. 构建加法树与比较逻辑
    // =========================================================
    Vec_Ptr_t * vSum = Vec_PtrAlloc( 1 );
    Vec_PtrPush( vSum, Abc_AigConst0(pMiter) ); 
    Abc_Obj_t * pBit;
    Vec_PtrForEachEntry( Abc_Obj_t *, vDiffBits, pBit, i ) {
        Vec_Ptr_t * vNextSum = AddBitToVector( pMiter, vSum, pBit );
        Vec_PtrFree( vSum );
        vSum = vNextSum;
    }
    Vec_PtrFree( vDiffBits );
    Abc_Obj_t * pRes = BuildGreaterThanConst( pMiter, vSum, threshold );
    Vec_PtrFree( vSum );

    // =========================================================
    // 5. 最终 PO 连接
    // =========================================================
    Abc_Obj_t * pMiterPo = Abc_NtkCreatePo( pMiter );
    
    // 确保 pMiterPo 是新创建的，且没有被 BuildGreaterThanConst 意外占用
    if ( Abc_ObjFaninNum(pMiterPo) == 0 ) Abc_ObjAddFanin( pMiterPo, pRes );
    else Abc_Print(-1, "Critical Error: Miter PO already has a fanin!\n");
    Abc_ObjAssignName( pMiterPo, "miter_error_flag", NULL );
    // 检查网络合法性
    if ( !Abc_NtkCheck( pMiter ) ) {
        Abc_Print(-1, "Abc_NtkCheck failed for the miter.\n");
        Abc_NtkDelete(pMiter); return NULL;
    }

    return pMiter;
}

// ===========================================================================
// Command
// ===========================================================================
int Abc_CommandHammingDistanceCheck( Abc_Frame_t * pAbc, int argc, char ** argv )
{
    char * pFileNameOri = NULL;
    char * pFileNameAls = NULL;
    char * pFileNamePat = NULL;
    char * pFileNameMiter = NULL; // Debug Miter
    int threshold = -1;
    int c;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "eohd" ) ) != EOF ) { // Added -d
        switch ( c ) {
        case 'e': threshold = atoi(argv[globalUtilOptind++]); break;
        case 'o': pFileNamePat = argv[globalUtilOptind++]; break;
        case 'd': pFileNameMiter = argv[globalUtilOptind++]; break; // Dump Miter
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) goto usage;
    pFileNameOri = argv[globalUtilOptind];
    pFileNameAls = argv[globalUtilOptind + 1];

    Abc_Ntk_t * pNtkOri = Io_Read( pFileNameOri, IO_FILE_EQN, 1, 0 );
    if ( !pNtkOri ) return 1;
    Abc_Ntk_t * pNtkAls = Io_Read( pFileNameAls, IO_FILE_EQN, 1, 0 );
    if ( !pNtkAls ) { Abc_NtkDelete(pNtkOri); return 1; }

    // Strash
    if ( !Abc_NtkIsStrash(pNtkOri) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkOri, 0, 0, 0 );
        Abc_NtkDelete( pNtkOri ); pNtkOri = pTemp;
    }
    if ( !Abc_NtkIsStrash(pNtkAls) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkAls, 0, 0, 0 );
        Abc_NtkDelete( pNtkAls ); pNtkAls = pTemp;
    }

    // 构建 Miter
    Abc_Print( 1, "Building Hamming Miter for HD > %d ...\n", threshold );
    Abc_Ntk_t * pMiter = Abc_NtkBuildHammingMiterFull( pNtkOri, pNtkAls, threshold );
    
    if ( !pMiter ) { // 构建失败（如PI不匹配）
        Abc_NtkDelete( pNtkOri ); Abc_NtkDelete( pNtkAls );
        return 1;
    }

    // 导出 Miter 以供调试
    if ( pFileNameMiter ) {
        Io_Write( pMiter, pFileNameMiter, IO_FILE_BLIF );
        Abc_Print( 1, "Debug: Miter network saved to %s\n", pFileNameMiter );
    }

    // 运行 SAT
    int satResult = Abc_NtkMiterSat( pMiter, 0, 0, 0, NULL, NULL );

    if ( satResult == 1 ) {
        Abc_Print( 1, "Result: UNSAT. No input produces Hamming Distance > %d.\n", threshold );
    } else if ( satResult == 0 )  {
        Abc_Print( 1, "Result: SAT! Found input with Hamming Distance > %d.\n", threshold );
        if ( pFileNamePat && pMiter->pModel ) {
            FILE * pFile = fopen( pFileNamePat, "w" );
            if ( !pFile ) { 
                Abc_Print( -1, "Error: Cannot open output file\n"); 
            } else {
                // 1. 收集 pMiter 的所有 PI
                Vec_Ptr_t * vPisSorted = Vec_PtrAlloc( Abc_NtkPiNum(pMiter) );
                Abc_Obj_t * pPi;
                int k;
                Abc_NtkForEachPi( pMiter, pPi, k ) {
                    pPi->iTemp = k; 
                    Vec_PtrPush( vPisSorted, pPi );
                }

                // 2. 按名字字典序排序
                // Abc_ObjNameCompare 是之前定义的静态比较函数
                qsort( Vec_PtrArray(vPisSorted), Vec_PtrSize(vPisSorted), 
                       sizeof(void*), Abc_ObjNameCompare );
                // 3. 按排序后的顺序输出
                Vec_PtrForEachEntry( Abc_Obj_t *, vPisSorted, pPi, k ) {
                    fprintf( pFile, "%d", pMiter->pModel[pPi->iTemp] );
                }
                fprintf( pFile, "\n" );
                fclose( pFile );
                Vec_PtrFree( vPisSorted ); // 记得释放 vector
                Abc_Print( 1, "Pattern saved to %s (Sorted by Name)\n", pFileNamePat );
            }
        }
    } else {
        Abc_Print( 1, "Result: UNDECIDED (Timeout).\n" );
    }

    Abc_NtkDelete( pMiter );
    Abc_NtkDelete( pNtkOri );
    Abc_NtkDelete( pNtkAls );
    return 0;

usage:
    Abc_Print( -2, "usage: haiming_distance_check <ori.eqn> <als.eqn> -e <num> [-o <file>] [-d <miter.blif>]\n" );
    Abc_Print( -2, "\t-e : threshold (checks HD > e)\n" );
    Abc_Print( -2, "\t-o : counterexample pattern file (if SAT)\n" );
    Abc_Print( -2, "\t-d : dump the constructed miter for debugging\n");
    return 1;
}

void Io_WriteMiterCnf( Abc_Ntk_t * pNtk, char * pFileName )
{
    FILE * pFile;
    Cnf_Dat_t * pCnf;
    Abc_Obj_t * pPi;
    Aig_Man_t * pMan;
    int i;

    // 1. 转换为 AIG Manager
    pMan = Abc_NtkToDar( pNtk, 0, 1 );
    if ( pMan == NULL ) {
        printf("[Io_WriteMiterCnf] Error: Abc_NtkToDar failed.\n");
        return;
    }

    // 2. 生成 CNF 映射
    pCnf = Cnf_Derive( pMan, 1 );

    // 3. 写入基础 CNF
    // 注意：这个函数内部会调用 Cnf_Lit2Var，导致所有变量 ID + 1
    Cnf_DataWriteIntoFile( pCnf, pFileName, 0, NULL, NULL );

    // =========================================================
    // 4. 追加元数据和关键约束
    // =========================================================
    pFile = fopen( pFileName, "a+" );
    if ( pFile ) {
        fprintf( pFile, "\n" );
        fprintf( pFile, "c =========================================\n" );
        fprintf( pFile, "c Meta-data for Rust Solver (Adjusted for +1 Shift)\n" );

        // -----------------------------------------------------
        // [Fix 1] 强制约束 Const 1 节点
        // -----------------------------------------------------
        // AIG Node 0 是 Const 1。获取其内部 CNF ID。
        int internalConst1 = pCnf->pVarNums[0];
        
        if ( internalConst1 >= 0 ) {
            // [Critical] 必须 +1 才能对应 DIMACS 文件中的变量
            int dimacsConst1 = internalConst1 + 1;
            
            fprintf( pFile, "c Constraint: Const 1 (Node 0, Int %d) -> DIMACS %d must be True\n", 
                     internalConst1, dimacsConst1 );
            fprintf( pFile, "%d 0\n", dimacsConst1 );
        }

        // -----------------------------------------------------
        // [Fix 2] 写入 PI 映射 (必须 +1)
        // -----------------------------------------------------
        printf("\n[Io_WriteMiterCnf] Debug: PI Mapping\n");
        Abc_NtkForEachPi( pNtk, pPi, i ) {
            Aig_Obj_t * pAigPi = (Aig_Obj_t *)pPi->pCopy;
            if ( pAigPi ) {
                int internalVar = pCnf->pVarNums[ Aig_Regular(pAigPi)->Id ];
                
                if ( internalVar >= 0 ) {
                    // [Critical] 必须 +1
                    int dimacsVar = internalVar + 1;
                    fprintf( pFile, "c pi %d %d\n", i, dimacsVar );
                    if (i < 2) printf("  PI[%d] -> Int %d -> DIMACS %d\n", i, internalVar, dimacsVar);
                } else {
                    fprintf( pFile, "c pi %d -1\n", i ); // 未使用的 PI
                }
            } else {
                fprintf( pFile, "c pi %d -1\n", i );
            }
        }

        // -----------------------------------------------------
        // [Fix 3] 写入 PO 状态 (必须 +1)
        // -----------------------------------------------------
        {
            Aig_Obj_t * pAigPo = Aig_ManCo( pMan, 0 ); 
            Aig_Obj_t * pDriver = Aig_ObjFanin0( pAigPo );
            int isCompl = Aig_ObjFaninC0( pAigPo ); 

            printf("[Io_WriteMiterCnf] Debug: PO Check\n");

            if ( Aig_ObjIsConst1(pDriver) ) {
                // Driver 是 Const 1
                int constVal = isCompl ? 0 : 1;
                fprintf( pFile, "c po const %d\n", constVal );
                
                if ( constVal == 0 ) {
                    printf("  -> Result: PO is CONST 0 (Safe). Writing implicit UNSAT.\n");
                    fprintf( pFile, "0\n" ); 
                } else {
                    printf("  -> Result: PO is CONST 1 (Always Error).\n");
                }
            } 
            else {
                // Driver 是普通逻辑
                int internalVar = pCnf->pVarNums[ Aig_ObjId(pDriver) ];
                
                if ( internalVar >= 0 ) {
                    // [Critical] 必须 +1
                    int dimacsVar = internalVar + 1;
                    
                    // 计算字面量：isCompl=1 -> -dimacsVar, 否则 dimacsVar
                    int dimacsLit = isCompl ? -dimacsVar : dimacsVar;

                    fprintf( pFile, "c po %d\n", dimacsLit );
                    
                    printf("  -> Result: PO is Logic Node (Int %d -> DIMACS %d). Logic: %sVar\n", 
                           internalVar, dimacsVar, isCompl ? "NOT " : "");
                } else {
                    // 这种情况很少见，但也可能 PO 直接连到了一个未被 CNF 化的节点
                    printf("  -> Warning: PO Driver has no CNF var!\n");
                }
            }
        }
        fclose( pFile );
    }

    Cnf_DataFree( pCnf );
    Aig_ManStop( pMan );
}
// ===========================================================================
// Command
// ===========================================================================
int Abc_CommandGetHammingDistanceCheckCNF( Abc_Frame_t * pAbc, int argc, char ** argv )
{
    char * pFileNameOri = NULL;
    char * pFileNameAls = NULL;
    char * pFileNameMiter = NULL; // Debug Miter
    int threshold = -1;
    int c;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "ehd" ) ) != EOF ) { // Added -d
        switch ( c ) {
        case 'e': threshold = atoi(argv[globalUtilOptind++]); break;
        case 'd': pFileNameMiter = argv[globalUtilOptind++]; break; // Dump Miter
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) goto usage;
    pFileNameOri = argv[globalUtilOptind];
    pFileNameAls = argv[globalUtilOptind + 1];

    Abc_Ntk_t * pNtkOri = Io_Read( pFileNameOri, IO_FILE_EQN, 1, 0 );
    if ( !pNtkOri ) return 1;
    Abc_Ntk_t * pNtkAls = Io_Read( pFileNameAls, IO_FILE_EQN, 1, 0 );
    if ( !pNtkAls ) { Abc_NtkDelete(pNtkOri); return 1; }

    // Strash
    if ( !Abc_NtkIsStrash(pNtkOri) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkOri, 0, 0, 0 );
        Abc_NtkDelete( pNtkOri ); pNtkOri = pTemp;
    }
    if ( !Abc_NtkIsStrash(pNtkAls) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkAls, 0, 0, 0 );
        Abc_NtkDelete( pNtkAls ); pNtkAls = pTemp;
    }

    // 构建 Miter
    Abc_Print( 1, "Building Hamming Miter for HD > %d ...\n", threshold );
    Abc_Ntk_t * pMiter = Abc_NtkBuildHammingMiterFull( pNtkOri, pNtkAls, threshold );
    
    if ( !pMiter ) { // 构建失败（如PI不匹配）
        Abc_NtkDelete( pNtkOri ); Abc_NtkDelete( pNtkAls );
        return 1;
    }

    // 导出 Miter 以供调试
    if ( pFileNameMiter ) {
        /// 1. 导出 EQN (调试用)
        // char Buffer[2000];
        // sprintf( Buffer, "%s.eqn", pFileNameMiter );
        // Io_Write( pMiter, Buffer, IO_FILE_EQN );

        // 2. 导出带约束的 CNF
        Io_WriteMiterCnf( pMiter, pFileNameMiter );
        Abc_Print( 1, "Debug: Miter CNF saved to %s\n", pFileNameMiter );
    }

    Abc_NtkDelete( pMiter );
    Abc_NtkDelete( pNtkOri );
    Abc_NtkDelete( pNtkAls );
    return 0;

usage:
    Abc_Print( -2, "usage: get_hamming_distance_check_cnf <ori.eqn> <als.eqn> -e <num> [-d <miter.cnf>]\n" );
    Abc_Print( -2, "\t          constructs the CNF for checking HD > e between two EQN files\n" );
    Abc_Print( -2, "\t-e : threshold (checks HD > e)\n" );
    Abc_Print( -2, "\t-d : dump the constructed miter for debugging\n");
    return 1;
}
// ----------------------------------------海明距离 miter SAT solver  endin------------------------------------------

// ----------------------------------------误差距离 miter SAT solver begin------------------------------------------
// ===========================================================================
// 大数解析辅助函数 (支持 Hex 和 Decimal)
// ===========================================================================
// 辅助：字符转数值
static int CharToVal( char c ) {
    if ( c >= '0' && c <= '9' ) return c - '0';
    if ( c >= 'a' && c <= 'f' ) return c - 'a' + 10;
    if ( c >= 'A' && c <= 'F' ) return c - 'A' + 10;
    return 0;
}

// 核心算法：十进制字符串除以 2
// pDecStr: 输入的十进制字符串 (会被原地修改！)
// 返回值: 余数 (0 或 1，即当前的 LSB)
static int DivDecStrBy2( char * pDecStr ) {
    int rem = 0;
    int i;
    int len = strlen(pDecStr);
    
    for ( i = 0; i < len; i++ ) {
        int digit = pDecStr[i] - '0';
        int val = rem * 10 + digit;
        pDecStr[i] = (val / 2) + '0';
        rem = val % 2;
    }
    return rem;
}

// 检查字符串是否全为 '0'
static int IsZeroStr( char * pStr ) {
    while ( *pStr ) {
        if ( *pStr != '0' ) return 0;
        pStr++;
    }
    return 1;
}

// 【核心函数】将任意格式的大数字符串解析为二进制位向量
// 输出: Vec_Int_t* vBits, vBits[0] 是最低位 (2^0), vBits[k] 是 2^k
static Vec_Int_t * ParseBigIntToBits( char * pStr )
{
    Vec_Int_t * vBits = Vec_IntAlloc( 128 );
    if ( !pStr ) return vBits;

    int len = strlen(pStr);
    
    // 1. 处理十六进制 (0x 开头)
    if ( len >= 2 && pStr[0] == '0' && (pStr[1] == 'x' || pStr[1] == 'X') ) 
    {
        Abc_Print(-1, "Debug: Parsing hexadecimal big integer: %s\n", pStr);
        const char * pStart = pStr + 2;
        int hexLen = len - 2;
        int i, k;
        // 从最后一个字符往前读 (低位在后)
        for ( i = hexLen - 1; i >= 0; i-- ) {
            int val = CharToVal( pStart[i] );
            // 一个 Hex 字符对应 4 个 bits
            for ( k = 0; k < 4; k++ ) {
                Vec_IntPush( vBits, (val >> k) & 1 );
            }
        }
    }
    // 2. 处理十进制 (默认)
    else 
    {
        Abc_Print(-1, "Debug: Parsing decimal big integer: %s\n", pStr);
        // 复制一份字符串，因为除法算法会修改它
        char * pTemp = Extra_UtilStrsav( pStr );
        
        // 循环：取模2得到当前位，然后除以2，直到字符串变为0
        while ( !IsZeroStr(pTemp) ) {
            int bit = DivDecStrBy2( pTemp );
            Vec_IntPush( vBits, bit );
        }
        
        ABC_FREE( pTemp );
    }

    return vBits;
}

// 从位向量获取第 i 位 (如果越界返回 0)
static int GetBitFromVec( Vec_Int_t * vBits, int i ) {
    if ( i >= Vec_IntSize(vBits) ) return 0;
    return Vec_IntEntry( vBits, i );
}

// 修改后的比较器：接收预解析好的 vThresholdBits
static Abc_Obj_t * BuildGreaterThanConstBig( Abc_Ntk_t * pNtk, Vec_Ptr_t * sumVec, Vec_Int_t * vThresholdBits )
{
    Abc_Aig_t * pMan = (Abc_Aig_t *)pNtk->pManFunc;
    int nBits = Vec_PtrSize(sumVec);

    Abc_Obj_t * isGT = Abc_AigConst0(pNtk); 
    Abc_Obj_t * isEQ = Abc_AigConst1(pNtk); 

    // 从高位向低位比较
    for ( int i = nBits - 1; i >= 0; --i )
    {
        Abc_Obj_t * bitVal = (Abc_Obj_t *)Vec_PtrEntry( sumVec, i );
        
        // [Change] 从位向量中获取阈值的第 i 位
        int k_bit = GetBitFromVec( vThresholdBits, i );

        if ( k_bit == 0 ) {
            // Thr=0, Val=1 -> GT
            Abc_Obj_t * term = Abc_AigAnd( pMan, isEQ, bitVal );
            isGT = Abc_AigOr( pMan, isGT, term );
            // Thr=0, Val=0 -> Continue EQ
            isEQ = Abc_AigAnd( pMan, isEQ, Abc_ObjNot(bitVal) );
        } else {
            // Thr=1, Val=1 -> Continue EQ
            // Thr=1, Val=0 -> LT
            isEQ = Abc_AigAnd( pMan, isEQ, bitVal );
        }
    }
    return isGT; 
}

// ===========================================================================
// 辅助结构与函数：PO Config 解析
// ===========================================================================
typedef struct PoWeightInfo_t_ {
    char * pName;
    int    weightIdx; // 对应 2^k 中的 k
} PoWeightInfo_t;

// 读取 poconfig 文件
static Vec_Ptr_t * ReadPoConfig( char * pFileName )
{
    FILE * pFile = fopen( pFileName, "r" );
    if ( !pFile ) { printf("Error: Cannot open config file %s\n", pFileName); return NULL; }

    Vec_Ptr_t * vConfig = Vec_PtrAlloc( 100 );
    char Buffer[1024];
    char Name[512], PowerStr[512];
    
    while ( fgets( Buffer, 1024, pFile ) )
    {
        // 跳过注释和空行
        if ( Buffer[0] == '#' || Buffer[0] == '\n' || Buffer[0] == '\0' ) continue;
        // 跳过 TYPE 定义等非映射行
        if ( strncmp(Buffer, "TYPE", 4) == 0 ) continue;

        if ( sscanf( Buffer, "%s %s", Name, PowerStr ) == 2 )
        {
            // 解析 2^k
            char * pUnsigned = strchr( PowerStr, '^' );
            if ( pUnsigned )
            {
                PoWeightInfo_t * pEntry = ABC_ALLOC( PoWeightInfo_t, 1 );
                pEntry->pName = Extra_UtilStrsav( Name );
                pEntry->weightIdx = atoi( pUnsigned + 1 ); 
                Vec_PtrPush( vConfig, pEntry );
            }
        }
    }
    fclose( pFile );
    return vConfig;
}

static int GetWeightIndex( Vec_Ptr_t * vConfig, char * pName )
{
    PoWeightInfo_t * pEntry;
    int i;
    Vec_PtrForEachEntry( PoWeightInfo_t *, vConfig, pEntry, i )
        if ( !strcmp(pEntry->pName, pName) ) return pEntry->weightIdx;
    return -1;
}

static void FreePoConfig( Vec_Ptr_t * vConfig )
{
    PoWeightInfo_t * pEntry;
    int i;
    Vec_PtrForEachEntry( PoWeightInfo_t *, vConfig, pEntry, i )
    {
        ABC_FREE( pEntry->pName );
        ABC_FREE( pEntry );
    }
    Vec_PtrFree( vConfig );
}

// ===========================================================================
// 辅助函数：绝对值差分构造 |A - B|
// ===========================================================================
static Vec_Ptr_t * BuildAbsoluteDiff( Abc_Ntk_t * pMiter, Vec_Ptr_t * vBitsA, Vec_Ptr_t * vBitsB )
{
    Abc_Aig_t * pMan = (Abc_Aig_t *)pMiter->pManFunc;
    int nBits = Vec_PtrSize(vBitsA); 
    int i;

    // 1. 计算 Sub = A - B = A + (~B) + 1
    // -------------------------------------------------
    // 我们使用 Ripple Carry Adder (行波进位加法器)
    Vec_Ptr_t * vSum = Vec_PtrAlloc( nBits + 1 );
    
    // 初始 Carry 设为 1 (实现 +1)
    Abc_Obj_t * carry = Abc_AigConst1(pMiter); 

    for ( i = 0; i < nBits; i++ )
    {
        Abc_Obj_t * a = (Abc_Obj_t *)Vec_PtrEntry( vBitsA, i );
        Abc_Obj_t * b = (Abc_Obj_t *)Vec_PtrEntry( vBitsB, i );
        Abc_Obj_t * b_inv = Abc_ObjNot( b ); // 取反 B

        Abc_Obj_t * s, * c_out;
        CreateFullAdder( pMiter, a, b_inv, carry, &s, &c_out );
        Vec_PtrPush( vSum, s );
        carry = c_out;
    }
    
    // carry 是最后的 Cout。
    // 在 A + ~B + 1 中：
    // 如果 A >= B，Cout = 1 (结果为正)
    // 如果 A < B， Cout = 0 (结果为负)
    // 2. 计算绝对值
    // -------------------------------------------------
    // 公式: Abs = (Sum ^ Mask) + (Mask & 1)
    // Mask = !Cout (即: 若结果为负，Mask=1，取反加1；若结果为正，Mask=0，保持不变)
    
    Abc_Obj_t * isNegative = Abc_ObjNot( carry ); // Mask
    
    // 2.1 XOR Mask (条件取反)
    Vec_Ptr_t * vXorSum = Vec_PtrAlloc( Vec_PtrSize(vSum) );
    Abc_Obj_t * bitVal;
    Vec_PtrForEachEntry( Abc_Obj_t *, vSum, bitVal, i )
    {
        Vec_PtrPush( vXorSum, Abc_AigXor(pMan, bitVal, isNegative) );
    }
    Vec_PtrFree( vSum );

    // 2.2 Add Mask (条件加 1)
    // 这里复用已有的 AddBitToVector，将单 bit (isNegative) 加到向量上
    // 注意：AddBitToVector 会处理进位链扩展向量
    Vec_Ptr_t * vAbsDiff = AddBitToVector( pMiter, vXorSum, isNegative );
    Vec_PtrFree( vXorSum );

    return vAbsDiff;
}

// ===========================================================================
// 核心函数：构建 Error Distance Miter
// ===========================================================================
static Abc_Ntk_t * Abc_NtkBuildErrorDistanceMiterFull( Abc_Ntk_t * pNtk1, Abc_Ntk_t * pNtk2, char * pConfigFileName, char * pThresholdStr )
{
    Abc_Obj_t * pObj, * pObj1, * pObj2, * pNewPi;
    Vec_Ptr_t * vNodes = NULL;
    Vec_Ptr_t * vAllNames = NULL;
    Vec_Ptr_t * vBitsA = NULL;
    Vec_Ptr_t * vBitsB = NULL;
    Vec_Ptr_t * vAbsDiff = NULL;
    Vec_Int_t * vThresholdBits = NULL;
    Vec_Ptr_t * vConfig = NULL;
    PoWeightInfo_t * pEntry;
    Abc_Ntk_t * pMiter = NULL;
    st__table * tMiterPis = NULL;
    char * pName;
    int i;
    int maxWeight = 0;
    int vecSize;

    // 1. 读取配置
    vConfig = ReadPoConfig( pConfigFileName );
    if ( !vConfig )
        return NULL;

    // 确定最大位宽
    Vec_PtrForEachEntry( PoWeightInfo_t *, vConfig, pEntry, i )
        if ( pEntry->weightIdx > maxWeight ) maxWeight = pEntry->weightIdx;
    vecSize = maxWeight + 1;

    // 2. 初始化 Miter
    Abc_NtkCleanCopy( pNtk1 );
    Abc_NtkCleanCopy( pNtk2 );
    pMiter = Abc_NtkAlloc( ABC_NTK_STRASH, ABC_FUNC_AIG, 1 );
    pMiter->pName = Extra_UtilStrsav( "err_dist_miter" );
    Abc_AigConst1(pNtk1)->pCopy = Abc_AigConst1(pMiter);
    Abc_AigConst1(pNtk2)->pCopy = Abc_AigConst1(pMiter);

    // 3. 处理 PI：构建名字并集并按字典序对齐
    tMiterPis = st__init_table(strcmp, st__strhash);
    vAllNames = Vec_PtrAlloc( Abc_NtkPiNum(pNtk1) + Abc_NtkPiNum(pNtk2) );

    Abc_NtkForEachPi( pNtk1, pObj1, i ) {
        pName = Abc_ObjName(pObj1);
        if ( !st__is_member( tMiterPis, pName ) ) {
            st__insert( tMiterPis, pName, NULL );
            Vec_PtrPush( vAllNames, pName );
        }
    }
    Abc_NtkForEachPi( pNtk2, pObj2, i ) {
        pName = Abc_ObjName(pObj2);
        if ( !st__is_member( tMiterPis, pName ) ) {
            st__insert( tMiterPis, pName, NULL );
            Vec_PtrPush( vAllNames, pName );
        }
    }
    st__free_table( tMiterPis );
    tMiterPis = NULL;

    Vec_PtrSort( vAllNames, StrNameCompare );

    Vec_PtrForEachEntry( char *, vAllNames, pName, i ) {
        pNewPi = Abc_NtkCreatePi( pMiter );
        Abc_ObjAssignName( pNewPi, pName, NULL );
        pObj1 = Abc_NtkFindCi( pNtk1, pName );
        if ( pObj1 ) pObj1->pCopy = pNewPi;
        pObj2 = Abc_NtkFindCi( pNtk2, pName );
        if ( pObj2 ) pObj2->pCopy = pNewPi;
    }
    Vec_PtrFree( vAllNames );
    vAllNames = NULL;

    // 4. 复制逻辑锥
    vNodes = Abc_NtkDfs( pNtk1, 0 );
    Vec_PtrForEachEntry( Abc_Obj_t *, vNodes, pObj, i )
        pObj->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj), Abc_ObjChild1Copy(pObj) );
    Vec_PtrFree( vNodes );
    vNodes = NULL;

    vNodes = Abc_NtkDfs( pNtk2, 0 );
    Vec_PtrForEachEntry( Abc_Obj_t *, vNodes, pObj, i )
        pObj->pCopy = Abc_AigAnd( (Abc_Aig_t *)pMiter->pManFunc, Abc_ObjChild0Copy(pObj), Abc_ObjChild1Copy(pObj) );
    Vec_PtrFree( vNodes );
    vNodes = NULL;

    // 5. 对齐 PO 到权重向量
    vBitsA = Vec_PtrAlloc( vecSize );
    vBitsB = Vec_PtrAlloc( vecSize );
    for ( i = 0; i < vecSize; i++ ) {
        Vec_PtrPush( vBitsA, Abc_AigConst0(pMiter) );
        Vec_PtrPush( vBitsB, Abc_AigConst0(pMiter) );
    }

    Abc_NtkForEachPo( pNtk1, pObj1, i ) {
        int w = GetWeightIndex( vConfig, Abc_ObjName(pObj1) );
        if ( w >= 0 && w < vecSize )
            Vec_PtrWriteEntry( vBitsA, w, Abc_ObjChild0Copy(pObj1) );
    }
    Abc_NtkForEachPo( pNtk2, pObj2, i ) {
        int w = GetWeightIndex( vConfig, Abc_ObjName(pObj2) );
        if ( w >= 0 && w < vecSize )
            Vec_PtrWriteEntry( vBitsB, w, Abc_ObjChild0Copy(pObj2) );
    }
    FreePoConfig( vConfig );
    vConfig = NULL;

    // 6. 计算绝对值差 |A-B|
    vAbsDiff = BuildAbsoluteDiff( pMiter, vBitsA, vBitsB );

    // 7. 比较器 (> Threshold)
    vThresholdBits = ParseBigIntToBits( pThresholdStr );
    {
        Abc_Obj_t * pRes = BuildGreaterThanConstBig( pMiter, vAbsDiff, vThresholdBits );
        printf("Debug: Error Miter built. Max Power: 2^%d. Threshold: %s\n", maxWeight, pThresholdStr);

        // 8. 输出 Miter PO
        {
            Abc_Obj_t * pMiterPo = Abc_NtkCreatePo( pMiter );
            Abc_ObjAddFanin( pMiterPo, pRes );
            Abc_ObjAssignName( pMiterPo, "err_miter_flag", NULL );
        }
    }

    Vec_IntFree( vThresholdBits );
    vThresholdBits = NULL;
    Vec_PtrFree( vBitsA );
    vBitsA = NULL;
    Vec_PtrFree( vBitsB );
    vBitsB = NULL;
    Vec_PtrFree( vAbsDiff );
    vAbsDiff = NULL;

    if ( !Abc_NtkCheck( pMiter ) ) {
        Abc_Print(-1, "Abc_NtkCheck failed for error-distance miter.\n");
        Abc_NtkDelete( pMiter );
        return NULL;
    }

    return pMiter;
}

// ===========================================================================
// Command: error_distance_check
// Description: 使用原生 ABC SAT 求解器检查算术误差距离 (支持大数阈值)
// ===========================================================================
int Abc_CommandErrorDistanceCheck( Abc_Frame_t * pAbc, int argc, char ** argv )
{
    char * pFileNameOri = NULL;
    char * pFileNameAls = NULL;
    char * pFileNamePat = NULL;     // Output pattern file
    char * pFileNameMiter = NULL;   // Debug Miter output
    char * pFileNameConfig = NULL;  // PO Config input
    char * pThresholdStr = NULL;    // [Change] 改用字符串存储大数阈值
    int c;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "eohdp" ) ) != EOF ) { 
        switch ( c ) {
        case 'e': pThresholdStr = argv[globalUtilOptind++]; break; // [Change] 直接获取字符串
        case 'o': pFileNamePat = argv[globalUtilOptind++]; break;
        case 'd': pFileNameMiter = argv[globalUtilOptind++]; break;
        case 'p': pFileNameConfig = argv[globalUtilOptind++]; break;
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) goto usage;
    pFileNameOri = argv[globalUtilOptind];
    pFileNameAls = argv[globalUtilOptind + 1];

    if ( pFileNameConfig == NULL ) {
        Abc_Print( -1, "Error: PO configuration file (-p) is required for error distance check.\n" );
        return 1;
    }

    // 设置默认阈值
    if ( pThresholdStr == NULL ) pThresholdStr = "0";

    Abc_Ntk_t * pNtkOri = Io_Read( pFileNameOri, IO_FILE_EQN, 1, 0 );
    if ( !pNtkOri ) return 1;
    Abc_Ntk_t * pNtkAls = Io_Read( pFileNameAls, IO_FILE_EQN, 1, 0 );
    if ( !pNtkAls ) { Abc_NtkDelete(pNtkOri); return 1; }

    // Strash
    if ( !Abc_NtkIsStrash(pNtkOri) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkOri, 0, 0, 0 );
        Abc_NtkDelete( pNtkOri ); pNtkOri = pTemp;
    }
    if ( !Abc_NtkIsStrash(pNtkAls) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkAls, 0, 0, 0 );
        Abc_NtkDelete( pNtkAls ); pNtkAls = pTemp;
    }

    // 构建 Miter (传入字符串阈值)
    Abc_Print( 1, "Building Error Distance Miter for ED > %s ...\n", pThresholdStr );
    
    // [Change] 这里的函数签名应该是接受 char* 的版本
    Abc_Ntk_t * pMiter = Abc_NtkBuildErrorDistanceMiterFull( pNtkOri, pNtkAls, pFileNameConfig, pThresholdStr );
    
    if ( !pMiter ) { 
        Abc_NtkDelete( pNtkOri ); Abc_NtkDelete( pNtkAls );
        return 1;
    }

    // 导出 Miter 以供调试
    if ( pFileNameMiter ) {
        Io_Write( pMiter, pFileNameMiter, IO_FILE_BLIF );
        Abc_Print( 1, "Debug: Miter network saved to %s\n", pFileNameMiter );
    }

    // 运行原生 SAT
    int satResult = Abc_NtkMiterSat( pMiter, 0, 0, 0, NULL, NULL );

    if ( satResult == 1 ) {
        Abc_Print( 1, "Result: UNSAT. No input produces Error Distance > %s.\n", pThresholdStr );
    } 
    else if ( satResult == 0 ) {
        Abc_Print( 1, "Result: SAT! Found input with Error Distance > %s.\n", pThresholdStr );
        
        if ( pFileNamePat && pMiter->pModel ) {
            FILE * pFile = fopen( pFileNamePat, "w" );
            if ( !pFile ) { 
                Abc_Print( -1, "Error: Cannot open output file %s\n", pFileNamePat); 
            } else {
                // 1. 收集并排序 PI (字典序)
                Vec_Ptr_t * vPisSorted = Vec_PtrAlloc( Abc_NtkPiNum(pMiter) );
                Abc_Obj_t * pPi;
                int k;
                Abc_NtkForEachPi( pMiter, pPi, k ) {
                    pPi->iTemp = k; 
                    Vec_PtrPush( vPisSorted, pPi );
                }
                qsort( Vec_PtrArray(vPisSorted), Vec_PtrSize(vPisSorted), sizeof(void*), Abc_ObjNameCompare );

                // 2. 输出 Pattern
                Vec_PtrForEachEntry( Abc_Obj_t *, vPisSorted, pPi, k ) {
                    fprintf( pFile, "%d", pMiter->pModel[pPi->iTemp] );
                }
                fprintf( pFile, "\n" );
                fclose( pFile );
                Vec_PtrFree( vPisSorted );
                
                Abc_Print( 1, "Pattern saved to %s (Sorted by Name)\n", pFileNamePat );
            }
        }
    } else {
        Abc_Print( 1, "Result: UNDECIDED (Timeout).\n" );
    }

    Abc_NtkDelete( pMiter );
    Abc_NtkDelete( pNtkOri );
    Abc_NtkDelete( pNtkAls );
    return 0;

usage:
    Abc_Print( -2, "usage: error_distance_check <ori.eqn> <als.eqn> [-e <num/hex>] -p <config> [-o <file>] [-d <miter.blif>]\n" );
    Abc_Print( -2, "\t          Checks if Error Distance > e using internal SAT solver\n" );
    Abc_Print( -2, "\t-e : threshold string (Decimal or 0xHex). Default: 0\n" );
    Abc_Print( -2, "\t-p : po config file (format: name 2^k)\n" );
    Abc_Print( -2, "\t-o : counterexample pattern file (if SAT)\n" );
    Abc_Print( -2, "\t-d : dump the constructed miter for debugging\n");
    return 1;
}

// ===========================================================================
// Command: get_error_distance_check_cnf
// Description: 导出用于 Rust 求解器的 CNF (支持大数阈值)
// ===========================================================================
int Abc_CommandGetErrorDistanceCheckCNF( Abc_Frame_t * pAbc, int argc, char ** argv )
{
    char * pFileNameOri = NULL;
    char * pFileNameAls = NULL;
    char * pFileNameMiter = NULL; // Debug Miter output
    char * pFileNameConfig = NULL; // PO Config input
    char * pThresholdStr = NULL;   // [Change] 改用字符串
    int c;

    Extra_UtilGetoptReset();
    while ( ( c = Extra_UtilGetopt( argc, argv, "ehdp" ) ) != EOF ) { 
        switch ( c ) {
        case 'e': pThresholdStr = argv[globalUtilOptind++]; break; // [Change]
        case 'd': pFileNameMiter = argv[globalUtilOptind++]; break;
        case 'p': pFileNameConfig = argv[globalUtilOptind++]; break;
        case 'h': goto usage;
        default: goto usage;
        }
    }

    if ( argc - globalUtilOptind != 2 ) goto usage;
    pFileNameOri = argv[globalUtilOptind];
    pFileNameAls = argv[globalUtilOptind + 1];

    if ( pFileNameConfig == NULL ) {
        Abc_Print( -1, "Error: PO configuration file (-p) is required for error distance check.\n" );
        return 1;
    }

    if ( pThresholdStr == NULL ) pThresholdStr = "0";

    Abc_Ntk_t * pNtkOri = Io_Read( pFileNameOri, IO_FILE_EQN, 1, 0 );
    if ( !pNtkOri ) return 1;
    Abc_Ntk_t * pNtkAls = Io_Read( pFileNameAls, IO_FILE_EQN, 1, 0 );
    if ( !pNtkAls ) { Abc_NtkDelete(pNtkOri); return 1; }

    // Strash
    if ( !Abc_NtkIsStrash(pNtkOri) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkOri, 0, 0, 0 );
        Abc_NtkDelete( pNtkOri ); pNtkOri = pTemp;
    }
    if ( !Abc_NtkIsStrash(pNtkAls) ) {
        Abc_Ntk_t * pTemp = Abc_NtkStrash( pNtkAls, 0, 0, 0 );
        Abc_NtkDelete( pNtkAls ); pNtkAls = pTemp;
    }

    // 构建 Error Distance Miter
    Abc_Print( 1, "Building Error Distance Miter for ED > %s ...\n", pThresholdStr );
    
    // [Change] 传入字符串
    Abc_Ntk_t * pMiter = Abc_NtkBuildErrorDistanceMiterFull( pNtkOri, pNtkAls, pFileNameConfig, pThresholdStr );
    
    if ( !pMiter ) { 
        Abc_NtkDelete( pNtkOri ); Abc_NtkDelete( pNtkAls );
        return 1;
    }

    // 导出 Miter 和 CNF
    if ( pFileNameMiter ) {
        /// 1. 导出 EQN (调试用)
        // char Buffer[2000];
        // sprintf( Buffer, "%s.eqn", pFileNameMiter );
        // Io_Write( pMiter, Buffer, IO_FILE_EQN );

        // 2. 导出带约束的 CNF
        Io_WriteMiterCnf( pMiter, pFileNameMiter );
        Abc_Print( 1, "Debug: Miter CNF saved to %s\n", pFileNameMiter );
    }

    Abc_NtkDelete( pMiter );
    Abc_NtkDelete( pNtkOri );
    Abc_NtkDelete( pNtkAls );
    return 0;

usage:
    Abc_Print( -2, "usage: get_error_distance_check_cnf <ori.eqn> <als.eqn> [-e <num/hex>] -p <config> [-d <miter.cnf>]\n" );
    Abc_Print( -2, "\t          constructs the CNF for checking Error Distance > e\n" );
    Abc_Print( -2, "\t-e : threshold string (Decimal or 0xHex). Default: 0\n" );
    Abc_Print( -2, "\t-p : po config file (format: name 2^k)\n" );
    Abc_Print( -2, "\t-d : dump the constructed miter for debugging\n");
    return 1;
}
// ----------------------------------------误差距离 miter SAT solver endin------------------------------------------
