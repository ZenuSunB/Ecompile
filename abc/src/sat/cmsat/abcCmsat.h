#ifndef ABC__sat__cmsat__abcCmsat_h
#define ABC__sat__cmsat__abcCmsat_h

#include "base/abc/abc.h"

#ifdef __cplusplus
extern "C" {
#endif

/* return:
 *   1  = SAT
 *   0  = UNSAT
 *  -1  = UNDEF / timeout / aborted
 *
 * pModel:
 *   if SAT and pModel != NULL, writes PI assignments into pModel[i]
 *   in the same PI order as Abc_NtkForEachPi(pNtk, ...)
 *
 * piVars:
 *   optional output, can be NULL for now (reserved)
 */
int Abc_NtkMiterSatCmsat(
    Abc_Ntk_t * pNtk,
    ABC_INT64_T nConfLimit,
    ABC_INT64_T nInsLimit,
    int fVerbose,
    int * pModel,
    int * piVars,
    int nThreads
);

#ifdef __cplusplus
}
#endif

#endif