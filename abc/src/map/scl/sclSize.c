/**CFile****************************************************************

  FileName    [sclSize.c]

  SystemName  [ABC: Logic synthesis and verification system.]

  PackageName [Standard-cell library representation.]

  Synopsis    [Core timing analysis used in gate-sizing.]

  Author      [Alan Mishchenko, Niklas Een]
  
  Affiliation [UC Berkeley]

  Date        [Ver. 1.0. Started - August 24, 2012.]

  Revision    [$Id: sclSize.c,v 1.0 2012/08/24 00:00:00 alanmi Exp $]

***********************************************************************/

#include "sclSize.h"
#include "map/mio/mio.h"
#include "misc/vec/vecWec.h"
#include "base/main/main.h"

#ifdef WIN32
#include <windows.h>
#endif

ABC_NAMESPACE_IMPL_START


////////////////////////////////////////////////////////////////////////
///                        DECLARATIONS                              ///
////////////////////////////////////////////////////////////////////////

////////////////////////////////////////////////////////////////////////
///                     FUNCTION DEFINITIONS                         ///
////////////////////////////////////////////////////////////////////////

/**Function*************************************************************

  Synopsis    [Finding most critical objects.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
Abc_Obj_t * Abc_SclFindCriticalCoWithSlack( SC_Man * p, int * pfRise, int is_slack_metric)
{
    Abc_Obj_t * pObj, * pPivot = NULL;
    int i;
    float fMaxArr = 0;
    assert( Abc_NtkPoNum(p->pNtk) > 0 );
    if (is_slack_metric == 0){
        Abc_NtkForEachCo( p->pNtk, pObj, i )
        {
            SC_Pair * pArr = Abc_SclObjTime( p, pObj );
            if ( fMaxArr < pArr->rise )  fMaxArr = pArr->rise, *pfRise = 1, pPivot = pObj;
            if ( fMaxArr < pArr->fall )  fMaxArr = pArr->fall, *pfRise = 0, pPivot = pObj;
        }
    } else {
        Abc_NtkForEachCo( p->pNtk, pObj, i )
        {
            float slack_r = -Abc_SclObjGetSlackR( p, pObj,0 );
            float slack_f = -Abc_SclObjGetSlackF( p, pObj,0 );
            if ( fMaxArr < slack_r )  fMaxArr = slack_r, *pfRise = 1, pPivot = pObj;
            if ( fMaxArr < slack_f )  fMaxArr = slack_f, *pfRise = 0, pPivot = pObj;
        }
    }
    if ( fMaxArr == 0 )
        pPivot = Abc_NtkPo(p->pNtk, 0);
    assert( pPivot != NULL );
    return pPivot;
}

Vec_Int_t * Abc_SclFindCriticalCosWithSlack( SC_Man * p, int * pfRise, int is_slack_metric, int Window )
{
    Vec_Int_t * vPivots;
    Abc_Obj_t * pObj;
    int i;
    float fMaxVal = -1.0e30; // 初始化为一个极小值
    float fThreshold;
    // 用于记录全局最差情况的 rise/fall 状态，以便给 pfRise 赋值
    int globalMaxIsRise = 0; 

    // =======================================================
    // Pass 1: 找到全局最差的值 (Global Max Metric)
    // =======================================================
    Abc_NtkForEachCo( p->pNtk, pObj, i )
    {
        float currentVal;
        int currentIsRise = 0;

        if ( is_slack_metric == 0 ) 
        {
            // --- 延时模式 (Delay) ---
            // 找最大的 Arrival Time
            SC_Pair * pArr = Abc_SclObjTime( p, pObj );
            if ( pArr->rise >= pArr->fall ) {
                currentVal = pArr->rise;
                currentIsRise = 1;
            } else {
                currentVal = pArr->fall;
                currentIsRise = 0;
            }
        } 
        else 
        {
            // --- Slack 模式 ---
            // 找最大的 "-Slack" (即最小 Slack)
            float slack_r = -Abc_SclObjGetSlackR( p, pObj, 0 );
            float slack_f = -Abc_SclObjGetSlackF( p, pObj, 0 );
            
            if ( slack_r >= slack_f ) {
                currentVal = slack_r;
                currentIsRise = 1;
            } else {
                currentVal = slack_f;
                currentIsRise = 0;
            }
        }

        // 更新全局最大值
        if ( currentVal > fMaxVal ) {
            fMaxVal = currentVal;
            globalMaxIsRise = currentIsRise;
        }
    }

    // 处理 pfRise (返回全局最差那个点的边沿方向)
    if ( pfRise ) {
        *pfRise = globalMaxIsRise;
    }

    // =======================================================
    // 2. 计算阈值 (Threshold)
    // =======================================================
    fThreshold = fMaxVal * (100.0 - (float)Window) / 100.0;

    // =======================================================
    // 3. Pass 2: 收集满足阈值的节点
    // =======================================================
    vPivots = Vec_IntAlloc( 100 );
    Abc_NtkForEachCo( p->pNtk, pObj, i )
    {
        float currentVal;
        if ( is_slack_metric == 0 ) {
            currentVal = Abc_SclObjTimeMax( p, pObj ); 
        } else {
            float slack_r = -Abc_SclObjGetSlackR( p, pObj, 0 );
            float slack_f = -Abc_SclObjGetSlackF( p, pObj, 0 );
            currentVal = (slack_r > slack_f) ? slack_r : slack_f;
        }
        // 判定是否在窗口内
        if ( currentVal >= fThreshold )
        {
            Vec_IntPush( vPivots, Abc_ObjId(pObj) );
        }
    }
    // 确保至少返回了一个 (理论上 Pass 1 找到的那个 Max 肯定会被选入)
    assert( Vec_IntSize(vPivots) > 0 );
    return vPivots;
}

Vec_Int_t * Abc_SclFindCriticalNodeWindowWithSlack( SC_Man * p, Vec_Int_t * vPathCos, int Window )
{
    Abc_Obj_t * pObj;
    Vec_Int_t * vPath = Vec_IntAlloc( 100 );
    
    // 辅助 Stack 用于反向遍历
    Vec_Int_t * vStack = Vec_IntAlloc( 100 );
    
    int i;
    float fMaxMetric = -1.0e30; 
    float fThreshold;

    // =========================================================
    // 1. Pass 1: 确定标杆 (Global Max Metric)
    // =========================================================
    Abc_NtkForEachObjVec( vPathCos, p->pNtk, pObj, i )
    {
        float fMetric = -Abc_SclObjSlackMax( p, pObj, 0 ); 
        if ( fMetric > fMaxMetric )
            fMaxMetric = fMetric;
    }

    // =========================================================
    // 2. 计算阈值 (Threshold)
    // =========================================================
    // 阈值 = Max * (100 - Window) / 100
    // 任何 Metric >= fThreshold 的节点都算作"窗口内"
    fThreshold = fMaxMetric * (100.0 - (float)Window) / 100.0;

    // =========================================================
    // 3. 初始化 Stack (Seed with Critical COs)
    // =========================================================
    // 使用 TravId 防止重复访问
    Abc_NtkIncrementTravId( p->pNtk );

    Abc_NtkForEachObjVec( vPathCos, p->pNtk, pObj, i )
    {
        float fMetric = -Abc_SclObjSlackMax( p, pObj, 0 );
        
        // 只有满足 Window 阈值的 CO 才作为起点
        if ( fMetric >= fThreshold )
        {
            if ( !Abc_NodeIsTravIdCurrent( pObj ) )
            {
                Abc_NodeSetTravIdCurrent( pObj );
                // 加入结果集
                Vec_IntPush( vPath, Abc_ObjId(pObj) );
                // 压入 Stack 准备反向搜索
                Vec_IntPush( vStack, Abc_ObjId(pObj) );
            }
        }
    }
    // =========================================================
    // 4. 反向 DFS/Stack 遍历
    // =========================================================
    while ( Vec_IntSize(vStack) > 0 )
    {
        // Pop
        Abc_Obj_t * pCurrent = Abc_NtkObj( p->pNtk, Vec_IntPop(vStack) );
        // 遇到 CI (PI / Latch Output) 停止该路径
        if ( Abc_ObjIsCi(pCurrent) )
            continue;
        // 遍历 Fanin
        Abc_Obj_t * pFanin;
        int k;
        Abc_ObjForEachFanin( pCurrent, pFanin, k )
        {
            // 1. 去重检查
            if ( Abc_NodeIsTravIdCurrent( pFanin ) )
                continue;
            // 2. 计算 Fanin 的 Metric
            float fMetricFanin = -Abc_SclObjSlackMax( p, pFanin, 0 );
            // 3. 阈值过滤
            // 只有当 Fanin 的 Timing 依然很差 (在窗口内) 时，才继续追踪
            if ( fMetricFanin >= fThreshold )
            {
                // Mark visited
                Abc_NodeSetTravIdCurrent( pFanin );
                // 加入路径结果
                Vec_IntPush( vPath, Abc_ObjId(pFanin) );
                // Push to Stack
                Vec_IntPush( vStack, Abc_ObjId(pFanin) );
            }
        }
    }

    // 清理临时内存
    Vec_IntFree( vStack );
    
    return vPath;  
}

Abc_Obj_t * Abc_SclFindCriticalCo( SC_Man * p, int * pfRise )
{
    return Abc_SclFindCriticalCoWithSlack( p, pfRise, 0 );
}

// assumes that slacks are not available (uses arrival times)
Abc_Obj_t * Abc_SclFindMostCriticalFanin2( SC_Man * p, int * pfRise, Abc_Obj_t * pNode )
{
    Abc_Obj_t * pFanin, * pPivot = NULL;
    float fMaxArr = -1.0;
    int i;
    Abc_ObjForEachFanin( pNode, pFanin, i )
    {
        SC_Pair * pArr = Abc_SclObjTime( p, pFanin );
        if ( fMaxArr < pArr->rise )  fMaxArr = pArr->rise, *pfRise = 1, pPivot = pFanin;
        if ( fMaxArr < pArr->fall )  fMaxArr = pArr->fall, *pfRise = 0, pPivot = pFanin;
    }
    return pPivot;
}
// assumes that slack are available
// Abc_Obj_t * Abc_SclFindMostCriticalFanin( SC_Man * p, int * pfRise, Abc_Obj_t * pNode )
// {
//     Abc_Obj_t * pFanin, * pPivot = NULL;
//     float fMinSlack = ABC_INFINITY;
//     SC_Pair * pArr;
//     int i;
//     *pfRise = 0;
//     // find min-slack node
//     Abc_ObjForEachFanin( pNode, pFanin, i )
//         if ( fMinSlack > Abc_SclObjGetSlack( p, pFanin, p->MaxDelay0 ) )
//         {
//             fMinSlack = Abc_SclObjGetSlack( p, pFanin, p->MaxDelay0 );
//             pPivot = pFanin;
//         }
//     if ( pPivot == NULL )
//         return NULL;
//     // find its leading phase
//     pArr = Abc_SclObjTime( p, pPivot );
//     *pfRise = (pArr->rise >= pArr->fall);
//     return pPivot;
// }


Abc_Obj_t * Abc_SclFindMostCriticalFanin( SC_Man * p, int * pfRise, Abc_Obj_t * pNode )
{
    Abc_Obj_t * pFanin, * pPivot = NULL;
    float fMinSlack = ABC_INFINITY;
    float fMaxDelay = -ABC_INFINITY;
    SC_Pair * pArr;
    int i;
    *pfRise = 0;
    // find min-slack node
    Abc_ObjForEachFanin( pNode, pFanin, i ){
        if ( fMinSlack > Abc_SclObjGetSlack( p, pFanin, p->MaxDelay0 ) + 0.000000001)
        {
            fMinSlack = Abc_SclObjGetSlack( p, pFanin, p->MaxDelay0 );
            fMaxDelay = Abc_SclObjTimeMax( p, pFanin );
            pPivot = pFanin;
        } else if(abs(fMinSlack - Abc_SclObjGetSlack( p, pFanin, p->MaxDelay0 )) <= 0.000000001) {
            // tie-breaker: use arrival time
            if (fMaxDelay < Abc_SclObjTimeMax( p, pFanin )) {
                fMinSlack = Abc_SclObjGetSlack( p, pFanin, p->MaxDelay0 );
                fMaxDelay = Abc_SclObjTimeMax( p, pFanin );
                pPivot = pFanin;
            }
        }
    }

    if ( pPivot == NULL )
        return NULL;
    // find its leading phase
    *pfRise = Abc_SclObjGetSlackR( p, pPivot, 0 ) <= Abc_SclObjGetSlackF( p, pPivot, 0 );
    return pPivot;
}



/**Function*************************************************************  
  
  Synopsis    [Print drive strength analysis for critical path.]  
  
  Description [Analyzes cells on critical path to determine  
               optimization potential using ABC's cell classification.]  
                 
  SideEffects []  
  
  SeeAlso     []  
  
***********************************************************************/  
void Abc_SclPrintCriticalPathDriveStats( SC_Man * p, Vec_Ptr_t * vPath )  
{  
    Abc_Obj_t * pObj;  
    int i, nCritCells = 0;  
    float minDriveSum = 0.0, maxDriveSum = 0.0, curDriveSum = 0.0;  
    float loadUtilSum = 0.0, slewSum = 0.0;  
    int nSingleDrive = 0, nMultiDrive = 0;  
      
    // 遍历关键路径上的所有单元  
    Vec_PtrForEachEntry( Abc_Obj_t *, vPath, pObj, i )  
    {  
        if ( !Abc_ObjIsNode(pObj) )  
            continue;  
              
        SC_Cell * pCell = Abc_SclObjCell(pObj);  
        if ( !pCell || pCell->nGates <= 1 )  
        {  
            nSingleDrive++;  
            continue;  
        }  
              
        nCritCells++;  
        nMultiDrive++;  
          
        // curDrive 为当前单元的驱动强度等级（从0到maxDrive - 1）
        float curDrive = (float)pCell->Order;
         // 最小驱动默认为0
        float minDrive = 0.0; 
        // 同类cell的种类数量
        float maxDrive = (float)pCell->nGates - 1;
          
        curDriveSum += curDrive;  
        minDriveSum += minDrive;  
        maxDriveSum += maxDrive;  
          
        // 收集其他指标  
        SC_Pin * pOutPin = SC_CellPin(pCell, pCell->n_inputs);  
        if ( pOutPin && pOutPin->max_out_cap > 0 )  
        {  
            float loadUtil = Abc_SclObjLoadMax(p, pObj) / pOutPin->max_out_cap;  
            loadUtilSum += loadUtil;  
        }  
        slewSum += Abc_SclObjSlewMax(p, pObj);  
    }  
      
    if ( nCritCells > 0 )  
    {  
        printf( "\n=== Critical Path Optimization Potential ===\n" );  
        printf( "Cells analyzed:        %d (single-drive: %d, multi-drive: %d)\n",   
                nCritCells, nSingleDrive, nMultiDrive );  
        printf( "Min drive average:     %.2f\n", minDriveSum / nCritCells );  
        printf( "Max drive average:     %.2f\n", maxDriveSum / nCritCells );  
        printf( "Cur drive average:     %.2f\n", curDriveSum / nCritCells );  
        printf( "Upsize potential:      %.1f%%\n",   
                100.0 * (maxDriveSum - curDriveSum) / maxDriveSum );  
        printf( "Load utilization:      %.1f%%\n",   
                100.0 * loadUtilSum / nCritCells );  
        printf( "Average slew:          %.1f ps\n", slewSum / nCritCells );  
        printf( "Drive diversity:       %.2f\n",   
                (maxDriveSum - minDriveSum) / nCritCells );  
        printf( "Optimization score:    %.1f/100\n",   
                (100.0 * (maxDriveSum - curDriveSum) / maxDriveSum * 0.7 +   
                 (maxDriveSum - minDriveSum) / maxDriveSum * 30.0) );  
        printf( "=============================================\n\n" );  
    }  
    else  
    {  
        printf( "\n=== Critical Path Optimization Potential ===\n" );  
        printf( "No multi-drive cells found on critical path.\n" );  
        printf( "=============================================\n\n" );  
    }  
}

void Abc_SclPrintCriticalPathDiagnostic( SC_Man * p, Vec_Ptr_t * vPath )  
{  
    Abc_Obj_t * pObj;  
    int i; 
    
    // 统计变量
    int nCritCells = 0;
    int nGainLow = 0;   // Gain < 0.8 (严重欠载，upsize有害)
    int nGainGood = 0;  // 0.8 <= Gain <= 3.0 (健康范围)
    int nGainHigh = 0;  // Gain > 3.0 (由于负载重，upsize可能有益)
    
    float totalCin = 0.0;
    float totalCout = 0.0;
    int maxFanout = 0;
    
    // printf( "\n=== Critical Path Electrical Diagnostic ===\n" ); 
    // printf( "%-20s %-10s %-10s %-10s %-10s %-10s %-10s\n", 
    //         "Cell Name", "Drive", "MaxDrive", "Fanout", "Cin(fF)", "Cout(fF)", "Gain(h)" );
    // printf( "--------------------------------------------------------------------------\n" );

    // 遍历关键路径上的所有单元  
    Vec_PtrForEachEntry( Abc_Obj_t *, vPath, pObj, i )  
    {  
        if ( !Abc_ObjIsNode(pObj) )  
            continue;  
              
        SC_Cell * pCell = Abc_SclObjCell(pObj);  
        if ( !pCell ) continue;  
        
        nCritCells++;
        
        // 1. 获取输入电容 Cin (通常取第一个输入引脚的电容做估算)
        // 注意：根据你的具体结构，获取Cin的方式可能不同，这里假设 pCell->pPins[0]
        float Cin = 0.0;
        if ( pCell->n_inputs > 0 ) {
            // SC_Pin * pPin = SC_CellPin(pCell, 0); 
            // Cin = pPin->rise_cap; // 或者 average cap
            Cin = SC_CellPinCapAve(pCell); // 或者 average cap
        }
        if (Cin < 0.001) Cin = 0.001; // 避免除以0

        // 2. 获取输出负载 Cout
        float Cout = Abc_SclObjLoadMax(p, pObj);
        
        // 3. 计算 Gain (Electrical Effort)
        float Gain = Cout / Cin;
        
        // 4. 获取 Fanout
        int Fanout = Abc_ObjFanoutNum(pObj);
        if (Fanout > maxFanout) maxFanout = Fanout;

        // 统计分布
        if ( Gain < 0.8 ) nGainLow++;
        else if ( Gain > 4.0 ) nGainHigh++;
        else nGainGood++;
        
        totalCin += Cin;
        totalCout += Cout;

        // 打印详细条目 (调试时很有用，生产环境可注释)
        // 只打印前5个或特别异常的
        // if ( Gain < 0.8 || Gain > 4.0 ) {
        //     printf( "%-20s x%-9d x%-9d %-10d %-10.2f %-10.2f %-10.2f %s\n", 
        //         pCell->pName, 
        //         pCell->Order, // 或者 pCell->drive_strength_index
        //         pCell->nGates-1,
        //         Fanout,
        //         Cin, 
        //         Cout, 
        //         Gain,
        //         (Gain < 0.8) ? "<-- Light" : (Gain > 3.0 ? "<-- Heavy" : "")
        //     );
        // }

    }  
      
    if ( nCritCells > 0 )  
    {  
        printf( "--------------------------------------------------------------------------\n" );
        printf( "Summary Stats:\n");
        printf( "  Avg Gain (Effort):      %.2f  (Target ~4.0, <1.0 means underloaded)\n", (totalCout / totalCin) ); // 这是一个粗略的平均
        printf( "  Max Fanout:             %d\n", maxFanout );
        printf( "\nGain Distribution (Why Upsize fails?):\n");
        printf( "  [Underloaded] (h < 0.8): %d cells  <-- These limit Upsize!\n", nGainLow );
        printf( "  [Healthy]     (0.8-4.0): %d cells\n", nGainGood );
        printf( "  [Overloaded]  (h > 4.0): %d cells  <-- These need Upsize\n", nGainHigh );
        // 打印关键路径中健康cell数量占的比率
        printf( "  [Healthy Ratio]: %.2f%%\n", 100.0 * nGainGood /  nCritCells );
        if ( nGainLow > nGainHigh ) {
            printf( "\n[CONCLUSION]: Path is DOMINATED by parasitic delay (Light Load).\n");
            printf( "              Upsizing will likely degrade performance.\n");
            printf( "              Try: Logic Rewriting / Buffering / Downsizing.\n");
        }
    }  
    printf( "=============================================\n\n" );  
}

/**Function*************************************************************

  Synopsis    [Printing timing information for the node/network.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
static inline void Abc_SclTimeNodePrint( SC_Man * p, Abc_Obj_t * pObj, int fRise, int Length, float maxDelay )
{
    SC_Cell * pCell = Abc_ObjIsNode(pObj) ? Abc_SclObjCell(pObj) : NULL;
    printf( "%8d : ",           Abc_ObjId(pObj) );
    // 打印名称
    printf( "%-*s ",            Length, Abc_ObjName(pObj) );
    printf( "%d ",              Abc_ObjFaninNum(pObj) );
    printf( "%4d ",             Abc_ObjFanoutNum(pObj) );
    printf( "%-*s ",            Length, pCell ? pCell->pName : "pi/po" );
    printf( "A =%7.2f  ",       pCell ? pCell->area : 0.0 );
    printf( "D%s =",            fRise ? "r" : "f" );
    printf( "%6.1f",            Abc_SclObjTimeMax(p, pObj) );
    printf( "%7.1f ps  ",       -Abc_AbsFloat(Abc_SclObjTimeOne(p, pObj, 0) - Abc_SclObjTimeOne(p, pObj, 1)) );
    printf( "S =%6.1f ps  ",    Abc_SclObjSlewMax(p, pObj) );
    printf( "Cin =%5.1f ff  ",  pCell ? SC_CellPinCapAve(pCell) : 0.0 );
    printf( "Cout =%6.1f ff  ", Abc_SclObjLoadMax(p, pObj) );
    printf( "Cmax =%6.1f ff  ", pCell ? SC_CellPin(pCell, pCell->n_inputs)->max_out_cap : 0.0 );
    printf( "G =%5d  ",         pCell ? (int)(100.0 * Abc_SclObjLoadAve(p, pObj) / SC_CellPinCapAve(pCell)) : 0 );
    // 打印departure和departure+maxDelay来评估slack
    SC_Pair * pDept = Abc_SclObjDept(p, pObj);
    SC_Pair * pTime = Abc_SclObjTime(p, pObj);  
    float fMaxDelay = Abc_MaxFloat(pTime->rise, pTime->fall);  
    float fDeparture = Abc_MaxFloat(pDept->rise, pDept->fall);  
    float fMaxDelay_fDeparture = Abc_MaxFloat(pDept->rise + pTime->rise, pDept->fall + pTime->fall);  
    // float fMaxDelay = fRise? pTime->rise: pTime->fall;
    // float fDeparture = fRise? pDept->rise: pDept->fall;
    // float fMaxDelay_fDeparture = fDeparture + fMaxDelay;
    printf( "D =%6.4f ps  ",   fMaxDelay );
    printf( "Dep =%6.4f ps  ",   fDeparture );
    printf( "Dep+D =%6.4f ps",   fMaxDelay_fDeparture );
//    printf( "SL =%6.1f ps",     Abc_SclObjSlackMax(p, pObj, p->MaxDelay0) );
    // if (Abc_ObjIsNode(pObj))
    // {
    //     SC_Cell * pCell = Abc_SclObjCell(pObj);  
    //     float curDrive = (float)pCell->Order;
    //     float maxDrive = (float)pCell->nGates;
    //     printf( "  Drive = %.2f / %.2f", curDrive, maxDrive );
    //     printf( "  Upsize Pot = %.1f%%", 100.0 * (maxDrive - curDrive) / maxDrive );
    // }
    printf( "\n" );
}

void Abc_SclPrintBufferTreeFromNode( SC_Man * p, Abc_Obj_t * pObj, int nOffset, int * pIsLast, int nLevel )  
{  
    Abc_Obj_t * pFanout;  
    int i, nBuffers = 0, nCurrent = 0;  
      
    // 统计buffer扇出数量  
    Abc_ObjForEachFanout( pObj, pFanout, i )  
        if ( Abc_ObjIsBuffer(pFanout) )  
            nBuffers++;  
      
    // 打印当前节点前的树形线  
    for ( i = 0; i < nLevel; i++ )  
    {  
        if ( i == nLevel - 1 )  
        {  
            // 最后一层，根据是否是最后一个节点选择连接符  
            if ( pIsLast[i] )  
                printf( "└── " );  
            else  
                printf( "├── " );  
        }  
        else  
        {  
            // 中间层，根据该层是否需要继续画竖线  
            if ( pIsLast[i] )  
                printf( "    " );  
            else  
                printf( "│   " );  
        }  
    }  
      
    // 打印当前buffer节点信息  
    printf( "%6d: %-16s (fanout=%2d) delay=%6.0f ps\n",   
        Abc_ObjId(pObj),   
        Abc_ObjIsPi(pObj) ? "pi" : Mio_GateReadName((Mio_Gate_t *)pObj->pData),   
        Abc_ObjFanoutNum(pObj),  
        Abc_SclObjTimeOne(p, pObj, 1) );  
      
    // 递归打印buffer扇出  
    Abc_ObjForEachFanout( pObj, pFanout, i )  
        if ( Abc_ObjIsBuffer(pFanout) )  
        {  
            nCurrent++;  
            // 更新isLast数组  
            pIsLast[nLevel] = (nCurrent == nBuffers);  
            Abc_SclPrintBufferTreeFromNode( p, pFanout, nOffset + 1, pIsLast, nLevel + 1 );  
        }  
}

Vec_Int_t *  Abc_SclNearCriticalNodesWithSlack( SC_Man * p, int window )
{
    Vec_Int_t * vPathPos, * vPathNodes;
    int fRise;
    vPathPos   = Abc_SclFindCriticalCosWithSlack( p, &fRise, 1, window );
    vPathNodes = Abc_SclFindCriticalNodeWindowWithSlack( p, vPathPos, window);
    Vec_IntFree( vPathPos );
    return vPathNodes;
}

static int Abc_SclSlewCompareDesc( const void * a, const void * b )
{
    float fa = *(const float*)a;
    float fb = *(const float*)b;
    if ( fa < fb ) return 1;  // 大的在前
    if ( fa > fb ) return -1;
    return 0;
}

void Abc_SclTimeNtkPrint( SC_Man * p, int fShowAll, int fPrintPath, char * pCsvFile , int is_depature)
{
    int fReversePath = 1;
    int i, nLength = 0, fRise = 0;
    float maxDelay = 0;
    Abc_Obj_t * pObj, * pPivot;
    if ( pCsvFile == NULL ){
        pPivot = Abc_SclFindCriticalCo( p, &fRise); 
        maxDelay = Abc_SclObjTimeOne( p, pPivot, fRise );
        assert(maxDelay == -Abc_SclObjGetSlack( p, pPivot, 0 ));
    }
    else {
        pPivot = Abc_SclFindCriticalCoWithSlack( p, &fRise, 1 ); 
        maxDelay = -Abc_SclObjGetSlack( p, pPivot, 0 );
    }
    p->ReportDelay = maxDelay;

#ifdef WIN32
    printf( "WireLoad = \"%s\"  ", p->pWLoadUsed ? p->pWLoadUsed->pName : "none" );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 14 ); // yellow
    printf( "Gates =%7d ",         Abc_NtkNodeNum(p->pNtk) );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 7 );  // normal
    printf( "(%5.1f %%)   ",       100.0 * Abc_SclGetBufInvCount(p->pNtk) / Abc_NtkNodeNum(p->pNtk) );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 10 ); // green
    printf( "Cap =%5.1f ff ",      p->EstLoadAve );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 7 );  // normal
    printf( "(%5.1f %%)   ",       Abc_SclGetAverageSize(p->pNtk) );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 11 ); // blue
    printf( "Area =%12.2f ",       Abc_SclGetTotalArea(p->pNtk) );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 7 );  // normal
    printf( "(%5.1f %%)   ",       100.0 * Abc_SclCountMinSize(p->pLib, p->pNtk, 0) / Abc_NtkNodeNum(p->pNtk) );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 13 ); // magenta
    printf( "Delay =%9.2f ps  ",   maxDelay );
    SetConsoleTextAttribute( GetStdHandle(STD_OUTPUT_HANDLE), 7 );  // normal
    printf( "(%5.1f %%)   ",       100.0 * Abc_SclCountNearCriticalNodes(p) / Abc_NtkNodeNum(p->pNtk) );
    printf( "            \n" );
#else
    Abc_Print( 1, "WireLoad = \"%s\"  ",   p->pWLoadUsed ? p->pWLoadUsed->pName : "none" );
    Abc_Print( 1, "%sGates =%7d%s ",       "\033[1;33m", Abc_NtkNodeNum(p->pNtk),      "\033[0m" ); // yellow
    Abc_Print( 1, "(%5.1f %%)   ",         100.0 * Abc_SclGetBufInvCount(p->pNtk) / Abc_NtkNodeNum(p->pNtk) );
    Abc_Print( 1, "%sCap =%5.1f ff%s ",    "\033[1;32m", p->EstLoadAve,                "\033[0m" ); // green
    Abc_Print( 1, "(%5.1f %%)   ",         Abc_SclGetAverageSize(p->pNtk) );
    Abc_Print( 1, "%sArea =%12.2f%s ",     "\033[1;36m", Abc_SclGetTotalArea(p->pNtk), "\033[0m" ); // blue
    Abc_Print( 1, "(%5.1f %%)   ",         100.0 * Abc_SclCountMinSize(p->pLib, p->pNtk, 0) / Abc_NtkNodeNum(p->pNtk) );
    if ( pCsvFile == NULL ){
        printf( "Delay =%9.2f ps  ",   maxDelay );
    } 
    // else {
    //     // temp change, 先统计关键路径上每个cell的slew+DelayIncrement，记录最大值为Delay
    //     float max_value = 0.0;
    //     float RMS_value = 0.0;
    //     int counter = 0;
    //     float alpha = 0.0; // weight for slew
    //     // find the longest cell name
    //     pObj = Abc_ObjFanin0(pPivot);
    //     while ( pObj && Abc_ObjIsNode(pObj) )
    //     {
    //         float slew = Abc_SclObjSlewMax(p, pObj);
    //         float delayInc = 0;
    //         {  
    //             float fArrOut, fArrInMax;  
    //             Abc_Obj_t * pFanin;  
    //             if ( !Abc_ObjIsNode(pObj) )  
    //                 return 0.0;  
    //             fArrOut = Abc_SclObjTimeMax( p, pObj );  
    //             // Find maximum input arrival time  
    //             fArrInMax = -ABC_INFINITY;  
    //             Abc_ObjForEachFanin( pObj, pFanin, i )  
    //             {  
    //                 float fArrIn = Abc_SclObjTimeMax( p, pFanin );  
    //                 if ( fArrIn > fArrInMax )  
    //                     fArrInMax = fArrIn;  
    //             }  
    //             delayInc = fArrOut - fArrInMax;  
    //         }  
    //         if (is_depature)
    //             pObj = Abc_SclFindMostCriticalFanin( p, &fRise, pObj );
    //         else
    //             pObj = Abc_SclFindMostCriticalFanin2( p, &fRise, pObj );
    //         if ( max_value < slew + delayInc*alpha )
    //             max_value = slew + delayInc*alpha;
    //         RMS_value+= (slew + delayInc*alpha)*(slew + delayInc*alpha);
    //         counter++;
    //     }   
    //     // printf( "Delay =%9.2f ps  ",   max_value );
    //     printf( "Delay =%9.2f ps  ",   sqrt(RMS_value/counter) );
    // }
    else {
        Vec_Int_t * NearCriticalNodes = Abc_SclNearCriticalNodesWithSlack(p, 2);
        // 遍历 NearCriticalNodes 找到最大 10% 的Slew(Abc_SclObjSlewMax(p, pObj);)均值作为Delay
        int nNodes = Vec_IntSize(NearCriticalNodes);
        float avgSlewTop5 = 0.0; // 最终结果
        if ( nNodes > 0 )
        {
            // ---------------------------------------------------------
            // Step 1: 收集所有节点的 Slew 值
            // ---------------------------------------------------------
            float * pSlews = ABC_ALLOC( float, nNodes );
            for ( i = 0; i < nNodes; i++ )
            {
                Abc_Obj_t * pObj = Abc_NtkObj( p->pNtk, Vec_IntEntry( NearCriticalNodes, i ) );
                pSlews[i] = Abc_SclObjSlewMax( p, pObj ); 
            }
            // ---------------------------------------------------------
            // Step 2: 排序 (降序)，将最大的 Slew 排在最前面
            // ---------------------------------------------------------
            qsort( pSlews, nNodes, sizeof(float), Abc_SclSlewCompareDesc );
            // ---------------------------------------------------------
            // Step 3: 计算 Top 10% 的均值
            // ---------------------------------------------------------
            int nTopNodes = (nNodes + 9) / 10;
            double sumSlew = 0.0; // 使用 double 累加防止精度丢失
            for ( i = 0; i < nTopNodes; i++ )
                sumSlew += pSlews[i];
            avgSlewTop5 = (float)(sumSlew / nTopNodes);
            // ---------------------------------------------------------
            // Step 4: 清理临时内存
            // ---------------------------------------------------------
            ABC_FREE( pSlews );
        }
        printf( "Delay =%9.2f ps  ",   avgSlewTop5 );
    }
    Abc_Print( 1, "(%5.1f %%)   ",         100.0 * Abc_SclCountNearCriticalNodes(p) / Abc_NtkNodeNum(p->pNtk) );

    // 打印整个电路所有cell的平均电气努力 Cout_avg/Cin_avg
    float avgEffort = 0.0;
    double TotalEffort = 0.0;  
    int nCells = 0;  
    Abc_NtkForEachNode1( p->pNtk, pObj, i )  
    {  
        SC_Cell * pCell = Abc_SclObjCell(pObj);  
        if ( pCell && pCell->n_inputs > 0 )  
        {  
            float Cout = Abc_SclObjLoadMax(p, pObj);  
            float Cin = SC_CellPinCapAve(pCell);  
            if ( Cin > 0.0 )  
            {  
                TotalEffort += Cout / Cin;  
                nCells++;  
            }  
        }  
    }  
    // 红色打印
    avgEffort = nCells > 0 ? (float)(TotalEffort / nCells) : 0.0;
    Abc_Print( 1, "\033[1;31mEffort =%9.2f\033[0m", avgEffort ); // red
    // 打印cell数量
    Abc_Print( 1, "   Cells =%9d", nCells );
    Abc_Print( 1, "            \n" );



#endif

    if ( fShowAll )
    {
//        printf( "Timing information for all nodes: \n" );
        // find the longest cell name
        Abc_NtkForEachNodeReverse( p->pNtk, pObj, i )
            if ( Abc_ObjFaninNum(pObj) > 0 )
                nLength = Abc_MaxInt( nLength, strlen(Abc_SclObjCell(pObj)->pName) );
        // print timing
        Abc_NtkForEachNodeReverse( p->pNtk, pObj, i )
            // if ( Abc_ObjFaninNum(pObj) > 0 )
            Abc_SclTimeNodePrint( p, pObj, -1, nLength, maxDelay );
    }
    if ( fPrintPath )
    {
        Abc_Obj_t * pTemp, * pPrev = NULL;
        int iStart = -1, iEnd = -1;
        Vec_Ptr_t * vPath;
//        printf( "Critical path: \n" );        
        // find the longest cell name
        pObj = Abc_ObjFanin0(pPivot);
        while ( pObj && Abc_ObjIsNode(pObj) )
        {
            nLength = Abc_MaxInt( nLength, strlen(Abc_SclObjCell(pObj)->pName) );
            if (is_depature)
                pObj = Abc_SclFindMostCriticalFanin( p, &fRise, pObj );
            else
                pObj = Abc_SclFindMostCriticalFanin2( p, &fRise, pObj );
        }

        // print timing
        if ( !fReversePath )
        {
            // print timing
            pObj = Abc_ObjFanin0(pPivot);
            while ( pObj )//&& Abc_ObjIsNode(pObj) )
            {
                printf( "Path%3d --", i-- );
                Abc_SclTimeNodePrint( p, pObj, fRise, nLength, maxDelay );
                pPrev = pObj;
                if (is_depature)
                    pObj = Abc_SclFindMostCriticalFanin( p, &fRise, pObj );
                else
                    pObj = Abc_SclFindMostCriticalFanin2( p, &fRise, pObj );
            }
        }
        else
        {
            // collect path nodes
            vPath = Vec_PtrAlloc( 100 );
            Vec_PtrPush( vPath, pPivot );
            pObj = Abc_ObjFanin0(pPivot);
            int max_print_nodes = 100000; // 最多打印的节点数
            while ( pObj )//&& Abc_ObjIsNode(pObj) )
            {
                Vec_PtrPush( vPath, pObj );
                pPrev = pObj;
                if (is_depature)
                    pObj = Abc_SclFindMostCriticalFanin( p, &fRise, pObj );
                else
                    pObj = Abc_SclFindMostCriticalFanin2( p, &fRise, pObj );

                if (pObj)
                    pObj->fMarkA = fRise;
            }

            Vec_PtrForEachEntryReverse( Abc_Obj_t *, vPath, pObj, i )
            {
                max_print_nodes--;
                if (max_print_nodes <= 0)
                {
                    if (max_print_nodes==0){
                        printf( "Path%3d -- ... (truncated)\n", Vec_PtrSize(vPath)-i-1);
                        continue;
                    }
                    else if (i != 0 && i != 1 && i != 2)
                        continue;
                }

                // 检查当前节点是否是buffer    
                if ( Abc_ObjIsBuffer(pObj) )    
                {    
                    printf( "\n=== BUFFER TREE ANALYSIS (Node %d) ===\n", Abc_ObjId(pObj) );    
                    // 创建isLast数组用于树形绘制  
                    int isLast[100]; // 假设最多100层  
                    Abc_SclPrintBufferTreeFromNode( p, pObj, 0, isLast, 0 );  
                    printf( "=== END BUFFER TREE ===\n\n" );    
                }

                printf( "Path%3d --", Vec_PtrSize(vPath)-1-i );
                fRise = pObj->fMarkA;
                Abc_SclTimeNodePrint( p, pObj, fRise, nLength, maxDelay );
                pObj->fMarkA = 0;
            }
            Abc_SclPrintCriticalPathDriveStats( p, vPath );  
            Abc_SclPrintCriticalPathDiagnostic( p, vPath );
            Vec_PtrFree( vPath );
        }
        
        printf( "Start-point = %s.  End-point = %s.\n", 
            Abc_ObjName(pPrev), 
            Abc_ObjName(pPivot) );
    }
}

/**Function*************************************************************

  Synopsis    [Timing computation for pin/gate/cone/network.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
static inline void Abc_SclTimeFanin( SC_Man * p, SC_Timing * pTime, Abc_Obj_t * pObj, Abc_Obj_t * pFanin )
{
    SC_Pair * pArrIn   = Abc_SclObjTime( p, pFanin );
    SC_Pair * pSlewIn  = Abc_SclObjSlew( p, pFanin );
    SC_Pair * pLoad    = Abc_SclObjLoad( p, pObj );
    SC_Pair * pArrOut  = Abc_SclObjTime( p, pObj );   // modified
    SC_Pair * pSlewOut = Abc_SclObjSlew( p, pObj );   // modified
    Scl_LibPinArrival( pTime, pArrIn, pSlewIn, pLoad, pArrOut, pSlewOut );
}
static inline void Abc_SclDeptFanin( SC_Man * p, SC_Timing * pTime, Abc_Obj_t * pObj, Abc_Obj_t * pFanin )
{
    SC_Pair * pDepIn   = Abc_SclObjDept( p, pFanin );   // modified
    SC_Pair * pSlewIn  = Abc_SclObjSlew( p, pFanin );
    SC_Pair * pLoad    = Abc_SclObjLoad( p, pObj );
    SC_Pair * pDepOut  = Abc_SclObjDept( p, pObj );
    Scl_LibPinDeparture( pTime, pDepIn, pSlewIn, pLoad, pDepOut );
}
static inline void Abc_SclDeptObj( SC_Man * p, Abc_Obj_t * pObj )
{
    SC_Timing * pTime;
    Abc_Obj_t * pFanout;
    int i;
    SC_PairClean( Abc_SclObjDept(p, pObj) );
    Abc_ObjForEachFanout( pObj, pFanout, i )
    {
        if ( Abc_ObjIsCo(pFanout) || Abc_ObjIsLatch(pFanout) )
            continue;
        pTime = Scl_CellPinTime( Abc_SclObjCell(pFanout), Abc_NodeFindFanin(pFanout, pObj) );
        Abc_SclDeptFanin( p, pTime, pFanout, pObj );
    }
}
static inline float Abc_SclObjLoadValue( SC_Man * p, Abc_Obj_t * pObj )
{
//    float Value = Abc_MaxFloat(pLoad->fall, pLoad->rise) / (p->EstLoadAve * p->EstLoadMax);
    return (0.5 * Abc_SclObjLoad(p, pObj)->fall + 0.5 * Abc_SclObjLoad(p, pObj)->rise) / (p->EstLoadAve * p->EstLoadMax);
}
static inline void Abc_SclTimeCi( SC_Man * p, Abc_Obj_t * pObj )
{
    const char * pName = Abc_ObjName(pObj);
    if ( strncmp(pName, "boundary_", 9) == 0 )
    {
        return; // 直接返回
    }

    if ( p->pPiDrive != NULL )
    {
        SC_Pair * pLoad = Abc_SclObjLoad( p, pObj );
        SC_Pair * pTime = Abc_SclObjTime( p, pObj );
        SC_Pair * pSlew = Abc_SclObjSlew( p, pObj );
        Scl_LibHandleInputDriver( p->pPiDrive, pLoad, pTime, pSlew );
    }
}
void Abc_SclTimeNode( SC_Man * p, Abc_Obj_t * pObj, int fDept )
{
    SC_Timing * pTime;
    SC_Cell * pCell;
    int k;
    SC_Pair * pLoad = Abc_SclObjLoad( p, pObj );
    float LoadRise = pLoad->rise;
    float LoadFall = pLoad->fall;
    float DeptRise = 0;
    float DeptFall = 0;
    float Value = p->EstLoadMax ? Abc_SclObjLoadValue( p, pObj ) : 0;
    Abc_Obj_t * pFanin;
    if ( Abc_ObjIsCi(pObj) )
    {
        assert( !fDept );
        Abc_SclTimeCi( p, pObj );
        return;
    }
    if ( Abc_ObjIsCo(pObj) )
    {
        if ( !fDept )
        {
            Abc_SclObjDupFanin( p, pObj );
            Vec_FltWriteEntry( p->vTimesOut, pObj->iData, Abc_SclObjTimeMax(p, pObj) );
            Vec_QueUpdate( p->vQue, pObj->iData );
        }
        return;
    }
    assert( Abc_ObjIsNode(pObj) );
//    if ( !(Abc_ObjFaninNum(pObj) == 1 && Abc_ObjIsPi(Abc_ObjFanin0(pObj))) && p->EstLoadMax && Value > 1 )
    if ( p->EstLoadMax && Value > 1 )
    {
        pLoad->rise = p->EstLoadAve * p->EstLoadMax;
        pLoad->fall = p->EstLoadAve * p->EstLoadMax;
        if ( fDept )
        {
            SC_Pair * pDepOut  = Abc_SclObjDept( p, pObj );
            float EstDelta = p->EstLinear * log( Value );
            DeptRise = pDepOut->rise;
            DeptFall = pDepOut->fall;
            pDepOut->rise += EstDelta;
            pDepOut->fall += EstDelta;
        }
        p->nEstNodes++;
    }
    // get the library cell
    pCell = Abc_SclObjCell( pObj );
    // compute for each fanin
    Abc_ObjForEachFanin( pObj, pFanin, k )
    {
        pTime = Scl_CellPinTime( pCell, k );
        if ( fDept )
            Abc_SclDeptFanin( p, pTime, pObj, pFanin );
        else
            Abc_SclTimeFanin( p, pTime, pObj, pFanin );
    }
    if ( p->EstLoadMax && Value > 1 )
    {
        pLoad->rise = LoadRise;
        pLoad->fall = LoadFall;
        if ( fDept )
        {
            SC_Pair * pDepOut  = Abc_SclObjDept( p, pObj );
            pDepOut->rise = DeptRise;
            pDepOut->fall = DeptFall;
        }
        else
        {
            SC_Pair * pArrOut  = Abc_SclObjTime( p, pObj );
            float EstDelta = p->EstLinear * log( Value );
            pArrOut->rise += EstDelta;
            pArrOut->fall += EstDelta;
        }
    }
}
void Abc_SclTimeCone( SC_Man * p, Vec_Int_t * vCone )
{
    int fVerbose = 0;
    Abc_Obj_t * pObj;
    int i;
    Abc_SclConeClean( p, vCone );
    Abc_NtkForEachObjVec( vCone, p->pNtk, pObj, i )
    {
        if ( fVerbose && Abc_ObjIsNode(pObj) )
        printf( "  Updating node %d with gate %s\n", Abc_ObjId(pObj), Abc_SclObjCell(pObj)->pName );
        if ( fVerbose && Abc_ObjIsNode(pObj) )
        printf( "    before (%6.1f ps  %6.1f ps)   ", Abc_SclObjTimeOne(p, pObj, 1), Abc_SclObjTimeOne(p, pObj, 0) );
        Abc_SclTimeNode( p, pObj, 0 );
        if ( fVerbose && Abc_ObjIsNode(pObj) )
        printf( "after (%6.1f ps  %6.1f ps)\n", Abc_SclObjTimeOne(p, pObj, 1), Abc_SclObjTimeOne(p, pObj, 0) );
    }
}

// void Abc_SclTimeNtkRecomputeWithCsv( SC_Man * p, float * pArea, float * pDelay, int fReverse, float DUser, char * pCsvFile)  
// {  
//     Abc_Obj_t * pObj;  
//     float D;  
//     int i;  
//     Abc_SclComputeLoad( p );  
//     Abc_SclManCleanTime( p );  
//     p->nEstNodes = 0;  
//     Abc_NtkForEachCi( p->pNtk, pObj, i )  
//         Abc_SclTimeNode( p, pObj, 0 );  
//     Abc_NtkForEachNode1( p->pNtk, pObj, i )  
//         Abc_SclTimeNode( p, pObj, 0 );  
//     Abc_NtkForEachCo( p->pNtk, pObj, i )  
//         Abc_SclTimeNode( p, pObj, 0 );  
//     D = Abc_SclReadMaxDelay( p );  
//     if ( fReverse && DUser > 0 && D < DUser )  
//         D = DUser;  
//     if ( pArea )  
//         *pArea = Abc_SclGetTotalArea(p->pNtk);  
//     if ( pDelay )  
//         *pDelay = D;  
//     if ( fReverse )  
//     {  
//         p->nEstNodes = 0;  
//         Abc_NtkForEachNodeReverse1( p->pNtk, pObj, i )  
//             Abc_SclTimeNode( p, pObj, 1 );  
//     }  
// }

void Abc_SclTimeNtkRecomputeWithCsv( SC_Man * p, float * pArea, float * pDelay, int fReverse, float DUser, char * pCsvFile)  
{  
    Abc_Obj_t * pObj;  
    float D;  
    int i;  
    // ============================================================
    // 【步骤 0】: 彻底清空所有负载和时间 (New Safety Step)
    // ============================================================
    Abc_SclManCleanTime( p ); 
    p->nEstNodes = 0;

    // ============================================================
    // 【步骤 1】: 读取 CSV (Load += SideLoad)
    // ============================================================
    // 显式清空 Load，因为稍后的 ComputeLoad 为了保护 SideLoad 而不会清空 PI/PO
    Abc_NtkForEachObj( p->pNtk, pObj, i ) {
        SC_Pair * pLoad = Abc_SclObjLoad( p, pObj );
        pLoad->rise = pLoad->fall = 0.0;
    }

    if ( pCsvFile != NULL ) {
        Abc_SclManReadBoundaryConstraints( p, p->pNtk, pCsvFile );
        // ============================================================
        // 【步骤 2】: 计算负载 (ComputeLoad)
        // ============================================================
        // 此时 PI Load = SideLoad (From Step 1) + InternalLoad (From Step 2)
        Abc_SclComputeLoadWithReset( p, 0 );
    } else {
        // ============================================================
        // 【步骤 2】: 计算负载 (ComputeLoad)
        // ============================================================
        Abc_SclComputeLoadWithReset( p, 1 );
    }

    // ============================================================
    // 【步骤 3】: 计算时间 (TimeNtk)
    // ============================================================
    Abc_NtkForEachCi( p->pNtk, pObj, i ) 
        Abc_SclTimeNode( p, pObj, 0 );
    Abc_NtkForEachNode1( p->pNtk, pObj, i )  
        Abc_SclTimeNode( p, pObj, 0 );  
    Abc_NtkForEachCo( p->pNtk, pObj, i )  
        Abc_SclTimeNode( p, pObj, 0 );  
    D = Abc_SclReadMaxDelay( p );  

    if ( (fReverse || pCsvFile != NULL) && DUser > 0 && D < DUser )  
        D = DUser;  
    if ( pArea )  
        *pArea = Abc_SclGetTotalArea(p->pNtk);  
    if ( pDelay )  
        *pDelay = D;  
    if ( fReverse || pCsvFile != NULL )  
    {  
        p->nEstNodes = 0;  
        Abc_NtkForEachNodeReverse1( p->pNtk, pObj, i )  
            Abc_SclTimeNode( p, pObj, 1 );  
    }  
}


void Abc_SclTimeNtkRecompute( SC_Man * p, float * pArea, float * pDelay, int fReverse, float DUser )
{
    Abc_SclTimeNtkRecomputeWithCsv( p, pArea, pDelay, fReverse, DUser, NULL );
}


/**Function*************************************************************

  Synopsis    [Incremental timing update.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
static inline void Abc_SclTimeIncUpdateClean( SC_Man * p )
{
    Vec_Int_t * vLevel;
    Abc_Obj_t * pObj;
    int i, k;
    Vec_WecForEachLevel( p->vLevels, vLevel, i )
    {
        Abc_NtkForEachObjVec( vLevel, p->pNtk, pObj, k )
        {
            assert( pObj->fMarkC == 1 );
            pObj->fMarkC = 0;
        }
        Vec_IntClear( vLevel );
    }
}
static inline void Abc_SclTimeIncAddNode( SC_Man * p, Abc_Obj_t * pObj )
{
    assert( !Abc_ObjIsLatch(pObj) );
    assert( pObj->fMarkC == 0 );
    pObj->fMarkC = 1;
    Vec_IntPush( Vec_WecEntry(p->vLevels, Abc_ObjLevel(pObj)), Abc_ObjId(pObj) );
    p->nIncUpdates++;
}
static inline void Abc_SclTimeIncAddFanins( SC_Man * p, Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanin;
    int i;
    Abc_ObjForEachFanin( pObj, pFanin, i )
//        if ( !pFanin->fMarkC && Abc_ObjIsNode(pFanin) )
        if ( !pFanin->fMarkC && !Abc_ObjIsLatch(pFanin) )
            Abc_SclTimeIncAddNode( p, pFanin );
}
static inline void Abc_SclTimeIncAddFanouts( SC_Man * p, Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    int i;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        if ( !pFanout->fMarkC && !Abc_ObjIsLatch(pFanout) )
            Abc_SclTimeIncAddNode( p, pFanout );
}
static inline void Abc_SclTimeIncUpdateArrival( SC_Man * p )
{
    Vec_Int_t * vLevel;
    SC_Pair ArrOut, SlewOut;
    SC_Pair * pArrOut, *pSlewOut;
    Abc_Obj_t * pObj;
    float E = (float)0.1;
    int i, k;
    Vec_WecForEachLevel( p->vLevels, vLevel, i )
    {
        Abc_NtkForEachObjVec( vLevel, p->pNtk, pObj, k )
        {
            if ( Abc_ObjIsCo(pObj) )
            {
                Abc_SclObjDupFanin( p, pObj );
                Vec_FltWriteEntry( p->vTimesOut, pObj->iData, Abc_SclObjTimeMax(p, pObj) );
                Vec_QueUpdate( p->vQue, pObj->iData );
                continue;
            }
            pArrOut  = Abc_SclObjTime( p, pObj );
            pSlewOut = Abc_SclObjSlew( p, pObj );
            SC_PairMove( &ArrOut,  pArrOut  );
            SC_PairMove( &SlewOut, pSlewOut );
            Abc_SclTimeNode( p, pObj, 0 );
//            if ( !SC_PairEqual(&ArrOut, pArrOut) || !SC_PairEqual(&SlewOut, pSlewOut) )
            if ( !SC_PairEqualE(&ArrOut, pArrOut, E) || !SC_PairEqualE(&SlewOut, pSlewOut, E) )
                Abc_SclTimeIncAddFanouts( p, pObj );
        }
    }
    p->MaxDelay = Abc_SclReadMaxDelay( p );
}
static inline void Abc_SclTimeIncUpdateDeparture( SC_Man * p )
{
    Vec_Int_t * vLevel;
    SC_Pair DepOut, * pDepOut;
    Abc_Obj_t * pObj;
    float E = (float)0.1;
    int i, k;
    Vec_WecForEachLevelReverse( p->vLevels, vLevel, i )
    {
        Abc_NtkForEachObjVec( vLevel, p->pNtk, pObj, k )
        {
            pDepOut = Abc_SclObjDept( p, pObj );
            SC_PairMove( &DepOut, pDepOut );
            Abc_SclDeptObj( p, pObj );
//            if ( !SC_PairEqual(&DepOut, pDepOut) )
            if ( !SC_PairEqualE(&DepOut, pDepOut, E) )
                Abc_SclTimeIncAddFanins( p, pObj );
        }
    } 
    p->MaxDelay = Abc_SclReadMaxDelay( p );
}
void Abc_SclTimeIncCheckLevel( Abc_Ntk_t * pNtk )
{
    Abc_Obj_t * pObj;
    int i;
    Abc_NtkForEachObj( pNtk, pObj, i )
        if ( (int)pObj->Level != Abc_ObjLevelNew(pObj) )
            printf( "Level of node %d is out of date!\n", i );
}
int Abc_SclTimeIncUpdate( SC_Man * p )
{
    Abc_Obj_t * pObj;
    int i, RetValue;
    if ( Vec_IntSize(p->vChanged) == 0 )
        return 0;
//    Abc_SclTimeIncCheckLevel( p->pNtk );
    Abc_NtkForEachObjVec( p->vChanged, p->pNtk, pObj, i )
    {
        Abc_SclTimeIncAddFanins( p, pObj );
        if ( pObj->fMarkC )
            continue;
        Abc_SclTimeIncAddNode( p, pObj );
    }
    Vec_IntClear( p->vChanged );
    Abc_SclTimeIncUpdateArrival( p );
    Abc_SclTimeIncUpdateDeparture( p );
    Abc_SclTimeIncUpdateClean( p );
    RetValue = p->nIncUpdates;
    p->nIncUpdates = 0;
    return RetValue;
}
void Abc_SclTimeIncInsert( SC_Man * p, Abc_Obj_t * pObj )
{
    Vec_IntPush( p->vChanged, Abc_ObjId(pObj) );
}
void Abc_SclTimeIncUpdateLevel_rec( Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    int i, LevelNew = Abc_ObjLevelNew(pObj);
    if ( LevelNew == (int)pObj->Level && Abc_ObjIsNode(pObj) && Abc_ObjFaninNum(pObj) > 0 )
        return;
    pObj->Level = LevelNew;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Abc_SclTimeIncUpdateLevel_rec( pFanout );
}
void Abc_SclTimeIncUpdateLevel( Abc_Obj_t * pObj )
{
    Abc_SclTimeIncUpdateLevel_rec( pObj );
}



/**Function*************************************************************

  Synopsis    [Read input slew and output load.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
void Abc_SclManReadSlewAndLoad( SC_Man * p, Abc_Ntk_t * pNtk )
{
    if ( Abc_FrameReadMaxLoad() )
    {
        Abc_Obj_t * pObj;  int i;
        float MaxLoad = Abc_FrameReadMaxLoad();
//        printf( "Default output load is specified (%.2f ff).\n", MaxLoad );
        Abc_NtkForEachPo( pNtk, pObj, i )
        {
            SC_Pair * pLoad = Abc_SclObjLoad( p, pObj );
            pLoad->rise = pLoad->fall = MaxLoad;
        }
    }
    if ( Abc_FrameReadDrivingCell() )
    {
        int iCell = Abc_SclCellFind( p->pLib, Abc_FrameReadDrivingCell() );
        if ( iCell == -1 )
            printf( "Cannot find the default PI driving cell (%s) in the library.\n", Abc_FrameReadDrivingCell() );
        else
        {
//            printf( "Default PI driving cell is specified (%s).\n", Abc_FrameReadDrivingCell() );
            p->pPiDrive = SC_LibCell( p->pLib, iCell );
            assert( p->pPiDrive != NULL );
            assert( p->pPiDrive->n_inputs == 1 );
        }
    }
}
 

/**Function*************************************************************

  Synopsis    [Read detailed boundary timing constraints from CSV file.]

  Description [Method 3 Reader: Reconstructs physical environment.
               1. Restores Side Load to allow accurate Delay/Slew calculation.
               2. Uses specific Driver Cell & Pin to simulate exact timing behavior.
               3. Disables pPiDrive to prevent overwriting.
               4. [NEW] Propagates Dept constraints directly to PO drivers.]

***********************************************************************/
void Abc_SclManReadBoundaryConstraints( SC_Man * p, Abc_Ntk_t * pNtk, const char * pCsvFile ) 
{ 
    FILE * pFile; 
    char line[1024]; 
    
    // Parsing variables
    char boundaryName[256], type[16], driverCellName[256];
    int driverPinIndex;
    float arrInRise, arrInFall, slewInRise, slewInFall;
    float loadRise, loadFall, deptRise, deptFall;
    float sideLoadRise, sideLoadFall;
    float dontuse0, dontuse1; // For OutRise and OutFall (not used)
    Abc_Obj_t * pFanout;
    Abc_Obj_t * pObj; 
    int nLines = 0, nFound = 0;
     
    pFile = fopen( pCsvFile, "r" );
    if ( pFile == NULL ) {
        Abc_Print( -1, "Cannot open boundary constraints file \"%s\".\n", pCsvFile );
        return;
    }
     
    // Skip CSV Header
    if ( fgets( line, sizeof(line), pFile ) == NULL ) {
        fclose(pFile); return;
    }

    while ( fgets( line, sizeof(line), pFile ) != NULL ) 
    { 
        nLines++;
        
        // Parse 14 fields (Format: Name, Type, Driver, Pin, [In: Arr, Slew], [Out: Load, Dept], [SideLoad], [OutRise[don't use], OutFall[don't use]])
        if ( sscanf( line, "%[^,],%[^,],%[^,],%d,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f,%f", 
                     boundaryName, type, driverCellName, &driverPinIndex,
                     &arrInRise, &arrInFall, &slewInRise, &slewInFall,
                     &loadRise, &loadFall, &deptRise, &deptFall,
                     &sideLoadRise, &sideLoadFall, &dontuse0, &dontuse1 ) != 16 ) 
        {
            continue; // Skip malformed lines
        }

        // Find Network Object
        pObj = NULL;
        if ( strcmp( type, "pi" ) == 0 ) pObj = Abc_NtkFindCi( pNtk, boundaryName );
        else if ( strcmp( type, "po" ) == 0 ) pObj = Abc_NtkFindCo( pNtk, boundaryName );
        if ( pObj == NULL ) continue;
        // === Process Subgraph Inputs (PIs) ===
        if ( strcmp( type, "pi" ) == 0 )
        {
            SC_Pair * pTime = Abc_SclObjTime( p, pObj );
            SC_Pair * pSlew = Abc_SclObjSlew( p, pObj );
            SC_Pair * pLoad = Abc_SclObjLoad( p, pObj ); // Current internal load of the subgraph
            assert(pLoad->rise == 0.0 && pLoad->fall == 0.0); // Should be zero before adding side load
            // ===========================================================
            // 即时计算 PI 的内部负载 (Internal Fanout Load)
            // ===========================================================
            float internalLoadRise = 0.0;
            float internalLoadFall = 0.0;
            int k;
            Abc_ObjForEachFanout( pObj, pFanout, k )
            {
                if ( Abc_ObjIsNode(pFanout) )
                {
                    SC_Cell * pFanoutCell = Abc_SclObjCell( pFanout );
                    if ( pFanoutCell )
                    {
                        // 找到 pObj 是 pFanout 的第几个输入
                        int m_fanin_index = -1;
                        Abc_Obj_t * pTemp; 
                        int n;
                        Abc_ObjForEachFanin( pFanout, pTemp, n ) {
                            if ( pTemp == pObj ) {
                                m_fanin_index = n;
                                break;
                            }
                        }
                        
                        // 获取对应的 Pin 电容
                        if ( m_fanin_index != -1 ) {
                            SC_Pin * pPin = SC_CellPin( pFanoutCell, m_fanin_index );
                            // 简单的安全检查
                            if ( pPin && pPin->dir == sc_dir_Input ) {
                                internalLoadRise += pPin->rise_cap;
                                internalLoadFall += pPin->fall_cap;
                            }
                            else {
                                assert(0);
                            }
                        }
                    }
                }
                else if ( Abc_ObjIsCo(pFanout) )
                {
                    assert(0); // PIs should not drive POs directly in a subgraph
                }
            }

            // ===========================================================
            // 计算用于仿真的总负载 (Total Load for Simulation)
            // ===========================================================
            SC_Pair TotalLoad;
            TotalLoad.rise = internalLoadRise + sideLoadRise;
            TotalLoad.fall = internalLoadFall + sideLoadFall;
            int isCalculated = 0;

            // Strategy A: Virtual Driver Simulation (for Cut Boundaries)
            if ( strcmp(driverCellName, "none") != 0 )
            {
                // Find the standard cell in the library
                int iCell = Abc_SclCellFind( p->pLib, driverCellName );
                if ( iCell != -1 )
                {
                    SC_Cell * pCell = SC_LibCell( p->pLib, iCell );
                    SC_Timing * pTiming = Scl_CellPinTime( pCell, driverPinIndex );
                    
                    if ( pTiming )
                    {
                        // 1. Restore Input State (Grandparent's output)
                        SC_Pair ArrIn = { arrInRise, arrInFall };
                        SC_Pair SlewIn = { slewInRise, slewInFall };

                        // 2. Reset Accumulators (Safety)
                        // Ensure we don't accumulate on top of old data
                        pTime->rise = 0; pTime->fall = 0; pSlew->rise = 0; pSlew->fall = 0;

                        // 3. Dynamic Calculation (The Magic Step)
                        // Calculate how the driver behaves under the Total Load
                        Scl_LibPinArrival( pTiming, &ArrIn, &SlewIn, &TotalLoad, pTime, pSlew );
                        
                        isCalculated = 1;
                    }
                }
            }

            assert(pLoad->rise == 0.0 && pLoad->fall == 0.0); // Should be zero before adding side load
            pLoad->rise = sideLoadRise;
            pLoad->fall = sideLoadFall;

            // Strategy B: Direct Assignment (for Original PIs or missing drivers)
            if ( !isCalculated )
            {
                pTime->rise = 0; 
                pTime->fall = 0; 
                pSlew->rise = 0; 
                pSlew->fall = 0; 
            }

        }
        // === Process Subgraph Outputs (POs) ===
        else if ( strcmp( type, "po" ) == 0 )
        {
            SC_Pair * pLoad = Abc_SclObjLoad( p, pObj );
            SC_Pair * pDept = Abc_SclObjDept( p, pObj );
            
            // 1. Restore Output Load and Required Time on the PO itself
            pLoad->rise = loadRise; 
            pLoad->fall = loadFall; 
            pDept->rise = deptRise; 
            pDept->fall = deptFall; 

            // 2. [NEW] Propagate Required Time to the Driver (Fanin0)
            // This explicitly bridges the PO -> Driver gap for Reverse STA.
            if ( Abc_ObjFaninNum(pObj) > 0 )
            {
                Abc_Obj_t * pDriver = Abc_ObjFanin0(pObj);
                SC_Pair * pDeptDriver = Abc_SclObjDept( p, pDriver );
                
                // Directly update the driver's required time
                // (Assuming PO implies transparency, Dept_in = Dept_out)
                pDeptDriver->rise = deptRise;
                pDeptDriver->fall = deptFall;
            }
        }
        
        nFound++;
    } 
     
    fclose( pFile );
    
    
    Abc_Print( 1, "Read %d boundary constraints (Virtual Drivers + Side Loads) from \"%s\".\n", nFound, pCsvFile ); 
}

/**Function*************************************************************

  Synopsis    [Prepare timing manager.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
SC_Man * Abc_SclManStartWithCsv( SC_Lib * pLib, Abc_Ntk_t * pNtk, int fUseWireLoads, int fDept, float DUser, int nTreeCRatio, char * pCsvFile)
{
    SC_Man * p = Abc_SclManAlloc( pLib, pNtk );
    if ( nTreeCRatio )
    {
        p->EstLoadMax = 0.01 * nTreeCRatio;  // max ratio of Cout/Cave when the estimation is used
        p->EstLinear  = 100;                  // linear coefficient
    }
    Abc_SclMioGates2SclGates( pLib, pNtk );
    Abc_SclManReadSlewAndLoad( p, pNtk );  

    if ( fUseWireLoads )
    {
        if ( pNtk->pWLoadUsed == NULL )
        {            
            p->pWLoadUsed = Abc_SclFindWireLoadModel( pLib, Abc_SclGetTotalArea(p->pNtk) );
            if ( p->pWLoadUsed )
            pNtk->pWLoadUsed = Abc_UtilStrsav( p->pWLoadUsed->pName );
        }
        else
            p->pWLoadUsed = Abc_SclFetchWireLoadModel( pLib, pNtk->pWLoadUsed );
    }
    Abc_SclTimeNtkRecomputeWithCsv( p, &p->SumArea0, &p->MaxDelay0, fDept, DUser, pCsvFile );
    p->SumArea  = p->SumArea0;
    p->MaxDelay = p->MaxDelay0;
    return p;
}

SC_Man * Abc_SclManStart( SC_Lib * pLib, Abc_Ntk_t * pNtk, int fUseWireLoads, int fDept, float DUser, int nTreeCRatio)
{
    return Abc_SclManStartWithCsv( pLib, pNtk, fUseWireLoads, fDept, DUser, nTreeCRatio, NULL );
}

/**Function*************************************************************

  Synopsis    [Printing out timing information for the network.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
void Abc_SclTimePerformInt( SC_Lib * pLib, Abc_Ntk_t * pNtk, int nTreeCRatio, int fUseWireLoads, int fShowAll, int fPrintPath, int fDumpStats, char * pCsvFile, int is_depature)
{
    SC_Man * p;
    p = Abc_SclManStartWithCsv( pLib, pNtk, fUseWireLoads, 1, 0, nTreeCRatio, pCsvFile );
    Abc_SclTimeNtkPrint( p, fShowAll, fPrintPath, pCsvFile, is_depature);
    if ( fDumpStats )
        Abc_SclDumpStats( p, "stats.txt", 0 );
    Abc_SclManFree( p );
}

/**Function*************************************************************

  Synopsis    []

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
void Abc_SclTimePerform( SC_Lib * pLib, Abc_Ntk_t * pNtk, int nTreeCRatio, int fUseWireLoads, int fShowAll, int fPrintPath, int fDumpStats, char * pCsvFile, int is_depature)
{
    Abc_Ntk_t * pNtkNew = pNtk;
    if ( pNtk->nBarBufs2 > 0 )
        pNtkNew = Abc_NtkDupDfsNoBarBufs( pNtk );
    Abc_SclTimePerformInt( pLib, pNtkNew, nTreeCRatio, fUseWireLoads, fShowAll, fPrintPath, fDumpStats, pCsvFile, is_depature);
    if ( pNtk->nBarBufs2 > 0 )
        Abc_NtkDelete( pNtkNew );
}



/**Function*************************************************************

  Synopsis    [Printing out fanin information.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
int Abc_SclCheckCommonInputs( Abc_Obj_t * pObj, Abc_Obj_t * pFanin )
{
    Abc_Obj_t * pTemp;
    int i;
    Abc_ObjForEachFanin( pObj, pTemp, i )
        if ( Abc_NodeFindFanin( pFanin, pTemp ) >= 0 )
        {
            printf( "Node %d and its fanin %d have common fanin %d.\n", Abc_ObjId(pObj), Abc_ObjId(pFanin), Abc_ObjId(pTemp) );

            printf( "%-16s : ", Mio_GateReadName((Mio_Gate_t *)pObj->pData) ); 
            Abc_ObjPrint( stdout, pObj );

            printf( "%-16s : ", Mio_GateReadName((Mio_Gate_t *)pFanin->pData) ); 
            Abc_ObjPrint( stdout, pFanin );

            if ( pTemp->pData )
            printf( "%-16s : ", Mio_GateReadName((Mio_Gate_t *)pTemp->pData) ); 
            Abc_ObjPrint( stdout, pTemp );
            return 1;
        }
    return 0;
}
void Abc_SclPrintFaninPairs( SC_Man * p, Abc_Ntk_t * pNtk )
{
    Abc_Obj_t * pObj, * pFanin;
    int i, k;
    Abc_NtkForEachNode( pNtk, pObj, i )
        Abc_ObjForEachFanin( pObj, pFanin, k )
            if ( Abc_ObjIsNode(pFanin) && Abc_ObjFanoutNum(pFanin) == 1 )
                Abc_SclCheckCommonInputs( pObj, pFanin );
}

/**Function*************************************************************

  Synopsis    [Printing out buffer information.]

  Description []
               
  SideEffects []

  SeeAlso     []

***********************************************************************/
inline int Abc_ObjIsBuffer( Abc_Obj_t * pObj ) { return Abc_ObjIsNode(pObj) && Abc_ObjFaninNum(pObj) == 1; }
int Abc_SclHasBufferFanout( Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    int i;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        if ( Abc_ObjIsBuffer(pFanout) )
            return 1;
    return 0;
}
int Abc_SclCountBufferFanoutsInt( Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    int i, Counter = 0;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        if ( Abc_ObjIsBuffer(pFanout) )
            Counter += Abc_SclCountBufferFanoutsInt( pFanout );
    return Counter + Abc_ObjIsBuffer(pObj);
}
int Abc_SclCountBufferFanouts( Abc_Obj_t * pObj )
{
    return Abc_SclCountBufferFanoutsInt(pObj) - Abc_ObjIsBuffer(pObj);
}
int Abc_SclCountNonBufferFanoutsInt( Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    int i, Counter = 0;
    if ( !Abc_ObjIsBuffer(pObj) )
        return 1;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Counter += Abc_SclCountNonBufferFanoutsInt( pFanout );
    return Counter;
}
int Abc_SclCountNonBufferFanouts( Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    int i, Counter = 0;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Counter += Abc_SclCountNonBufferFanoutsInt( pFanout );
    return Counter;
}
float Abc_SclCountNonBufferDelayInt( SC_Man * p, Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    float Delay = 0;
    int i; 
    if ( !Abc_ObjIsBuffer(pObj) )
        return Abc_SclObjTimeMax(p, pObj);
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Delay += Abc_SclCountNonBufferDelayInt( p, pFanout );
    return Delay;
}
float Abc_SclCountNonBufferDelay( SC_Man * p, Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    float Delay = 0;
    int i; 
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Delay += Abc_SclCountNonBufferDelayInt( p, pFanout );
    return Delay;
}
float Abc_SclCountNonBufferLoadInt( SC_Man * p, Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    float Load = 0;
    int i; 
    if ( !Abc_ObjIsBuffer(pObj) )
        return 0;
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Load += Abc_SclCountNonBufferLoadInt( p, pFanout );
    Load += 0.5 * Abc_SclObjLoad(p, pObj)->rise + 0.5 * Abc_SclObjLoad(p, pObj)->fall;
    Load -= 0.5 * SC_CellPin(Abc_SclObjCell(pObj), 0)->rise_cap + 0.5 * SC_CellPin(Abc_SclObjCell(pObj), 0)->fall_cap;
    return Load;
}
float Abc_SclCountNonBufferLoad( SC_Man * p, Abc_Obj_t * pObj )
{
    Abc_Obj_t * pFanout;
    float Load = 0;
    int i; 
    Abc_ObjForEachFanout( pObj, pFanout, i )
        Load += Abc_SclCountNonBufferLoadInt( p, pFanout );
    Load += 0.5 * Abc_SclObjLoad(p, pObj)->rise + 0.5 * Abc_SclObjLoad(p, pObj)->fall;
    return Load;
}
void Abc_SclPrintBuffersOne( SC_Man * p, Abc_Obj_t * pObj, int nOffset )
{
    int i;
    for ( i = 0; i < nOffset; i++ )
        printf( "    " );
    printf( "%6d: %-16s (%2d:%3d:%3d)  ", 
        Abc_ObjId(pObj), 
        Abc_ObjIsPi(pObj) ? "pi" : Mio_GateReadName((Mio_Gate_t *)pObj->pData), 
        Abc_ObjFanoutNum(pObj), 
        Abc_SclCountBufferFanouts(pObj), 
        Abc_SclCountNonBufferFanouts(pObj) );
    for ( ; i < 4; i++ )
        printf( "    " );
    printf( "a =%5.2f  ",      Abc_ObjIsPi(pObj) ? 0 : Abc_SclObjCell(pObj)->area );
    printf( "d = (" );
    printf( "%6.0f ps; ",      Abc_SclObjTimeOne(p, pObj, 1) );
    printf( "%6.0f ps)  ",     Abc_SclObjTimeOne(p, pObj, 0) );
    printf( "l =%5.0f ff  ",   Abc_SclObjLoadMax(p, pObj) );
    printf( "s =%5.0f ps   ",  Abc_SclObjSlewMax(p, pObj) );
    printf( "sl =%5.0f ps   ", Abc_SclObjSlackMax(p, pObj, p->MaxDelay0) );
    if ( nOffset == 0 )
    {
    printf( "L =%5.0f ff   ",  Abc_SclCountNonBufferLoad(p, pObj) );
    printf( "Lx =%5.0f ff  ",  100.0*Abc_SclCountNonBufferLoad(p, pObj)/p->EstLoadAve );
    printf( "Dx =%5.0f ps  ",  Abc_SclCountNonBufferDelay(p, pObj)/Abc_SclCountNonBufferFanouts(pObj) - Abc_SclObjTimeOne(p, pObj, 1) );
    printf( "Cx =%5.0f ps",    (Abc_SclCountNonBufferDelay(p, pObj)/Abc_SclCountNonBufferFanouts(pObj) - Abc_SclObjTimeOne(p, pObj, 1))/log(Abc_SclCountNonBufferLoad(p, pObj)/p->EstLoadAve) );
    }
    printf( "\n" );
}
void Abc_SclPrintBuffersInt( SC_Man * p, Abc_Obj_t * pObj, int nOffset )
{
    Abc_Obj_t * pFanout;
    int i;
    Abc_SclPrintBuffersOne( p, pObj, nOffset );
    assert( Abc_ObjIsBuffer(pObj) );
    Abc_ObjForEachFanout( pObj, pFanout, i )
        if ( Abc_ObjIsBuffer(pFanout) )
            Abc_SclPrintBuffersInt( p, pFanout, nOffset + 1 );
}
void Abc_SclPrintBufferTrees( SC_Man * p, Abc_Ntk_t * pNtk )
{
    Abc_Obj_t * pObj, * pFanout;
    int i, k;
    Abc_NtkForEachObj( pNtk, pObj, i )
    {
        if ( !Abc_ObjIsBuffer(pObj) && Abc_SclCountBufferFanouts(pObj) > 3 )
        {           
            Abc_SclPrintBuffersOne( p, pObj, 0 );
            Abc_ObjForEachFanout( pObj, pFanout, k )
                if ( Abc_ObjIsBuffer(pFanout) )
                    Abc_SclPrintBuffersInt( p, pFanout, 1 );
            printf( "\n" );
        }
    }
}
void Abc_SclPrintBuffers( SC_Lib * pLib, Abc_Ntk_t * pNtk, int fVerbose )
{
    int fUseWireLoads = 0;
    SC_Man * p;
    assert( Abc_NtkIsMappedLogic(pNtk) );
    p = Abc_SclManStart( pLib, pNtk, fUseWireLoads, 1, 0, 10000 ); 
    Abc_SclPrintBufferTrees( p, pNtk ); 
//    Abc_SclPrintFaninPairs( p, pNtk );
    Abc_SclManFree( p );
}


////////////////////////////////////////////////////////////////////////
///                       END OF FILE                                ///
////////////////////////////////////////////////////////////////////////


ABC_NAMESPACE_IMPL_END

