#include "satCmsat.h"

#include <vector>
#include <cassert>
#include <algorithm>
#include <cstdio>

#include "cryptominisat5/cryptominisat.h"

struct sat_solver_cmsat_t_
{
    CMSat::SATSolver * pSat;
    int nVars;
    std::vector<int> vModel; /* 0/1 per var after SAT */
    int fVerbose;
    int fFrozen; /* once vars/clauses are added, solver config like threads should not change */
};

static inline int Abc_Lit2Var_(int Lit)
{
    return Lit >> 1;
}

static inline int Abc_LitIsCompl_(int Lit)
{
    return Lit & 1;
}

static inline CMSat::Lit Abc_LitToCmsatLit_(int Lit)
{
    return CMSat::Lit((uint32_t)Abc_Lit2Var_(Lit), (bool)Abc_LitIsCompl_(Lit));
}

extern "C" sat_solver_cmsat_t * sat_solver_cmsat_new(void)
{
    sat_solver_cmsat_t * p = new sat_solver_cmsat_t;
    p->pSat = new CMSat::SATSolver();
    p->nVars = 0;
    p->fVerbose = 0;
    p->fFrozen = 0;
    p->vModel.clear();

    /* must be set before vars/clauses are added */
    p->pSat->set_num_threads(1);
    p->pSat->set_verbosity(0);

    return p;
}

extern "C" void sat_solver_cmsat_delete(sat_solver_cmsat_t * p)
{
    if (p == NULL)
        return;

    if (p->pSat != NULL) {
        // debug
        delete p->pSat;
        p->pSat = NULL;
    }
    delete p;
}

extern "C" int sat_solver_cmsat_addvar(sat_solver_cmsat_t * p)
{
    assert(p != NULL);
    p->fFrozen = 1;
    p->pSat->new_var();
    p->nVars++;
    if ((int)p->vModel.size() < p->nVars)
        p->vModel.resize(p->nVars, 0);
    return p->nVars - 1;
}

extern "C" int sat_solver_cmsat_nvars(sat_solver_cmsat_t * p)
{
    assert(p != NULL);
    return p->nVars;
}

extern "C" int sat_solver_cmsat_addclause(sat_solver_cmsat_t * p, int * pLits, int nLits)
{
    std::vector<CMSat::Lit> vClause;
    int i;

    assert(p != NULL);
    assert(nLits >= 0);

    p->fFrozen = 1;

    vClause.reserve((size_t)nLits);
    for (i = 0; i < nLits; i++) {
        int Lit = pLits[i];
        int Var = Abc_Lit2Var_(Lit);

        while (Var >= p->nVars)
            sat_solver_cmsat_addvar(p);

        vClause.push_back(Abc_LitToCmsatLit_(Lit));
    }

    return p->pSat->add_clause(vClause) ? 1 : 0;
}

extern "C" int sat_solver_cmsat_solve(
    sat_solver_cmsat_t * p,
    int * pAssumps,
    int nAssumps,
    int nConfLimit,
    int nInsLimit,
    int nConflictBudget )
{
    CMSat::lbool Res;
    std::vector<CMSat::Lit> vAssumps;
    const std::vector<CMSat::lbool> * pModel;
    int i;

    (void)nInsLimit;

    assert(p != NULL);
    assert(nAssumps >= 0);

    std::fill(p->vModel.begin(), p->vModel.end(), 0);

    /* choose one conflict budget source */
    if (nConfLimit > 0)
        p->pSat->set_max_confl((uint64_t)nConfLimit);
    else if (nConflictBudget > 0)
        p->pSat->set_max_confl((uint64_t)nConflictBudget);
    /* else: do not force a zero budget */
    p->pSat->set_max_time(10); 

    vAssumps.reserve((size_t)nAssumps);
    for (i = 0; i < nAssumps; i++) {
        int Lit = pAssumps[i];
        int Var = Abc_Lit2Var_(Lit);

        while (Var >= p->nVars)
            sat_solver_cmsat_addvar(p);

        vAssumps.push_back(Abc_LitToCmsatLit_(Lit));
    }

    if (nAssumps > 0)
        Res = p->pSat->solve(&vAssumps);
    else
        Res = p->pSat->solve();

    if (Res == CMSat::l_True) {
        pModel = &p->pSat->get_model();

        if ((int)p->vModel.size() < p->nVars)
            p->vModel.resize(p->nVars, 0);

        for (i = 0; i < p->nVars; i++) {
            if ((size_t)i < pModel->size() && (*pModel)[i] == CMSat::l_True)
                p->vModel[i] = 1;
            else
                p->vModel[i] = 0;
        }
        return 1;
    }

    if (Res == CMSat::l_False)
        return 0;

    return -1;
}

extern "C" int sat_solver_cmsat_var_value(sat_solver_cmsat_t * p, int iVar)
{
    assert(p != NULL);
    assert(iVar >= 0 && iVar < p->nVars);

    if (iVar >= (int)p->vModel.size())
        return 0;
    return p->vModel[iVar];
}

extern "C" void sat_solver_cmsat_set_num_threads(sat_solver_cmsat_t * p, int nThreads)
{
    assert(p != NULL);

    if (nThreads < 1)
        nThreads = 1;

    if (p->fFrozen) {
        if (p->fVerbose)
            printf("[CMSAT] warning: set_num_threads(%d) ignored because vars/clauses were already added.\n", nThreads);
        return;
    }

    p->pSat->set_num_threads((unsigned)nThreads);
}

extern "C" void sat_solver_cmsat_set_verbosity(sat_solver_cmsat_t * p, int fVerbose)
{
    assert(p != NULL);

    if (fVerbose < 0)
        fVerbose = 0;

    p->fVerbose = fVerbose;
    p->pSat->set_verbosity((unsigned)fVerbose);
}