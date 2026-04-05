#include "abcCmsat.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>

#include "satCmsat.h"

#include "base/abc/abc.h"
#include "aig/aig/aig.h"
#include "aig/saig/saig.h"
#include "sat/cnf/cnf.h"

ABC_NAMESPACE_IMPL_START

static inline int Abc_Var2Lit_( int Var, int Sign )
{
    return (Var << 1) | (Sign & 1);
}

static int Abc_CmsatLoadCnf(
    sat_solver_cmsat_t * pSat,
    Cnf_Dat_t * pCnf )
{
    int i;

    if ( pSat == NULL || pCnf == NULL )
        return 0;

    while ( sat_solver_cmsat_nvars(pSat) < pCnf->nVars )
        sat_solver_cmsat_addvar(pSat);

    for ( i = 0; i < pCnf->nClauses; i++ )
    {
        int * pBeg  = pCnf->pClauses[i];
        int * pEnd  = pCnf->pClauses[i + 1];
        int   nLits = pEnd - pBeg;

        if ( !sat_solver_cmsat_addclause(pSat, pBeg, nLits) )
            return 0;
    }
    return 1;
}

static void Abc_CmsatExtractPiModel(
    sat_solver_cmsat_t * pSat,
    Abc_Ntk_t * pNtk,
    Cnf_Dat_t * pCnf,
    int * pModel )
{
    Abc_Obj_t * pPi;
    Aig_Obj_t * pAigPi;
    int i, iVar;

    if ( pModel == NULL )
        return;

    Abc_NtkForEachPi( pNtk, pPi, i )
    {
        pAigPi = (Aig_Obj_t *)pPi->pCopy;
        if ( pAigPi == NULL ) {
            pModel[i] = 0;
            continue;
        }

        pAigPi = Aig_Regular(pAigPi);
        iVar = pCnf->pVarNums[Aig_ObjId(pAigPi)];
        if ( iVar < 0 ) {
            pModel[i] = 0;
            continue;
        }

        pModel[i] = sat_solver_cmsat_var_value(pSat, iVar);
    }
}

static void Abc_CmsatFillPiVars(
    Abc_Ntk_t * pNtk,
    Cnf_Dat_t * pCnf,
    int * piVars )
{
    Abc_Obj_t * pPi;
    Aig_Obj_t * pAigPi;
    int i;

    if ( piVars == NULL )
        return;

    Abc_NtkForEachPi( pNtk, pPi, i )
    {
        pAigPi = (Aig_Obj_t *)pPi->pCopy;
        if ( pAigPi == NULL ) {
            piVars[i] = -1;
            continue;
        }

        pAigPi = Aig_Regular(pAigPi);
        piVars[i] = pCnf->pVarNums[Aig_ObjId(pAigPi)];
    }
}

int Abc_NtkMiterSatCmsat(
    Abc_Ntk_t * pNtk,
    ABC_INT64_T nConfLimit,
    ABC_INT64_T nInsLimit,
    int fVerbose,
    int * pModel,
    int * piVars,
    int nThreads )
{
    Aig_Man_t * pMan = NULL;
    Cnf_Dat_t * pCnf = NULL;
    sat_solver_cmsat_t * pSat = NULL;
    Aig_Obj_t * pAigPo = NULL, * pDriver = NULL;
    int iVarConst1 = -1, iVarPo = -1;
    int LitOut = 0;
    int fCompl = 0;
    int status = -1;     /* ABC convention: 1=UNSAT(pass), 0=SAT(fail), -1=UNDEF */
    int rawStatus = -1;  /* CMSAT raw: 1=SAT, 0=UNSAT, -1=UNDEF */

    if ( fVerbose )
        printf("[CMSAT] Abc_NtkMiterSatCmsat() enter\n");

    if ( pNtk == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: pNtk is NULL\n");
        return -1;
    }

    if ( fVerbose )
        printf("[CMSAT] params: confLimit=%lld insLimit=%lld threads=%d pModel=%p piVars=%p\n",
            (long long)nConfLimit,
            (long long)nInsLimit,
            nThreads,
            (void *)pModel,
            (void *)piVars);

    /* optional outputs */
    if ( pModel )
        memset( pModel, 0, sizeof(int) * Abc_NtkPiNum(pNtk) );
    if ( piVars )
        memset( piVars, 0xff, sizeof(int) * Abc_NtkPiNum(pNtk) ); /* -1 */

    /* 1. network -> AIG */
    pMan = Abc_NtkToDar( pNtk, 0, 1 );
    if ( pMan == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: Abc_NtkToDar() failed\n");
        return -1;
    }

    if ( fVerbose )
        printf("[CMSAT] Abc_NtkToDar ok: objMax=%d, coNum=%d\n",
            Aig_ManObjNumMax(pMan),
            Aig_ManCoNum(pMan));

    /* miter should have exactly one CO, but only require >=1 */
    if ( Aig_ManCoNum(pMan) < 1 )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: AIG manager has no COs\n");
        status = -1;
        goto cleanup;
    }

    /* 2. derive CNF */
    pCnf = Cnf_Derive( pMan, 1 );
    if ( pCnf == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: Cnf_Derive() failed\n");
        status = -1;
        goto cleanup;
    }

    if ( fVerbose )
        printf("[CMSAT] Cnf_Derive ok: nVars=%d nClauses=%d pVarNums=%p\n",
            pCnf->nVars,
            pCnf->nClauses,
            (void *)pCnf->pVarNums);

    if ( pCnf->pVarNums == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: pCnf->pVarNums is NULL\n");
        status = -1;
        goto cleanup;
    }

    Abc_CmsatFillPiVars( pNtk, pCnf, piVars );
    if ( fVerbose )
        printf("[CMSAT] PI vars filled\n");

    /* 3. create solver */
    pSat = sat_solver_cmsat_new();
    if ( pSat == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: sat_solver_cmsat_new() failed\n");
        status = -1;
        goto cleanup;
    }

    if ( fVerbose )
        printf("[CMSAT] solver created\n");

    sat_solver_cmsat_set_num_threads( pSat, nThreads > 0 ? nThreads : 1 );
    sat_solver_cmsat_set_verbosity( pSat, fVerbose );

    if ( fVerbose )
        printf("[CMSAT] solver configured: threads=%d verbose=%d\n",
            nThreads > 0 ? nThreads : 1,
            fVerbose);

    /* 4. load base CNF */
    if ( !Abc_CmsatLoadCnf(pSat, pCnf) )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: Abc_CmsatLoadCnf() failed\n");
        status = -1;
        goto cleanup;
    }

    if ( fVerbose )
        printf("[CMSAT] CNF loaded into solver\n");

    /* 5. assert const1 = true */
    iVarConst1 = pCnf->pVarNums[0];
    if ( fVerbose )
        printf("[CMSAT] const1 internal var = %d\n", iVarConst1);

    if ( iVarConst1 >= 0 )
    {
        int LitConst1 = Abc_Var2Lit_( iVarConst1, 0 );
        if ( fVerbose )
            printf("[CMSAT] adding const1 clause: lit=%d (var=%d sign=0)\n",
                LitConst1, iVarConst1);

        if ( !sat_solver_cmsat_addclause(pSat, &LitConst1, 1) )
        {
            /* immediate UNSAT => pass in ABC miter convention */
            if ( fVerbose )
                printf("[CMSAT] const1 clause caused immediate UNSAT => return 1\n");
            status = 1;
            goto cleanup;
        }
    }

    /* 6. assert miter output = 1 */
    pAigPo = Aig_ManCo( pMan, 0 );
    if ( pAigPo == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: Aig_ManCo(pMan,0) returned NULL\n");
        status = -1;
        goto cleanup;
    }

    pDriver = Aig_ObjFanin0( pAigPo );
    if ( pDriver == NULL )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: Aig_ObjFanin0(pAigPo) returned NULL\n");
        status = -1;
        goto cleanup;
    }

    fCompl = Aig_ObjFaninC0( pAigPo );

    if ( fVerbose )
        printf("[CMSAT] PO info: poId=%d driverId(raw)=%d compl=%d\n",
            Aig_ObjId(pAigPo),
            Aig_ObjId(Aig_Regular(pDriver)),
            fCompl);

    if ( Aig_ObjIsConst1(Aig_Regular(pDriver)) )
    {
        /* driver is const1:
           compl=0 => PO is 1 => SAT   => fail => return 0
           compl=1 => PO is 0 => UNSAT => pass => return 1
         */
        status = fCompl ? 1 : 0;
        if ( fVerbose )
            printf("[CMSAT] PO is constant: value=%d => return %d\n",
                fCompl ? 0 : 1, status);
        goto cleanup;
    }

    pDriver = Aig_Regular(pDriver);
    iVarPo = pCnf->pVarNums[Aig_ObjId(pDriver)];

    if ( fVerbose )
        printf("[CMSAT] PO driver regularized: aigId=%d internalVar=%d\n",
            Aig_ObjId(pDriver),
            iVarPo);

    if ( iVarPo < 0 )
    {
        if ( fVerbose )
            printf("[CMSAT] ERROR: PO driver has no CNF variable\n");
        status = -1;
        goto cleanup;
    }

    /* Force miter output = 1 */
    LitOut = Abc_Var2Lit_( iVarPo, fCompl ? 1 : 0 );

    if ( fVerbose )
        printf("[CMSAT] adding PO clause: lit=%d (var=%d sign=%d)\n",
            LitOut, iVarPo, fCompl ? 1 : 0);

    if ( !sat_solver_cmsat_addclause(pSat, &LitOut, 1) )
    {
        /* immediate UNSAT => pass in ABC miter convention */
        if ( fVerbose )
            printf("[CMSAT] PO clause caused immediate UNSAT => return 1\n");
        status = 1;
        goto cleanup;
    }

    /* 7. solve */
    if ( fVerbose )
        printf("[CMSAT] calling solve...\n");

    rawStatus = sat_solver_cmsat_solve(
        pSat,
        NULL,
        0,
        (int)nConfLimit,
        (int)nInsLimit,
        (int)nConfLimit
    );

    if ( fVerbose )
        printf("[CMSAT] raw solve returned rawStatus=%d (1=SAT,0=UNSAT,-1=UNDEF)\n",
            rawStatus);

    if ( rawStatus == 1 )
    {
        /* SAT => counterexample exists => fail => return 0 */
        if ( pModel != NULL )
        {
            if ( fVerbose )
                printf("[CMSAT] extracting PI model for SAT counterexample...\n");
            Abc_CmsatExtractPiModel( pSat, pNtk, pCnf, pModel );
            if ( fVerbose )
                printf("[CMSAT] PI model extracted\n");
        }
        status = 0;
    }
    else if ( rawStatus == 0 )
    {
        /* UNSAT => verified/pass => return 1 */
        status = 1;
    }
    else
    {
        status = -1;
    }

cleanup:
    if ( fVerbose )
        printf("[CMSAT] cleanup begin: status=%d rawStatus=%d pSat=%p pCnf=%p pMan=%p\n",
            status, rawStatus, (void *)pSat, (void *)pCnf, (void *)pMan);

    if ( pSat ){
        if ( fVerbose ) printf("[CMSAT] cleanup pSat\n");
        sat_solver_cmsat_delete(pSat);
    }
    if ( pCnf ) {
        if ( fVerbose ) printf("[CMSAT] cleanup pCnf\n");
        Cnf_DataFree(pCnf);

    }
    if ( pMan ) {
        if ( fVerbose ) printf("[CMSAT] cleanup pMan\n");
        Aig_ManStop(pMan);
    }

    if ( fVerbose )
        printf("[CMSAT] cleanup done, return %d\n", status);

    return status;
}

ABC_NAMESPACE_IMPL_END