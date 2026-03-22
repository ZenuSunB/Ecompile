#include "cmsatAbc.h"
#include <cryptominisat5/cryptominisat.h>
#include <vector>
#include <cstdlib>

struct Cmsat_Abc_t_ {
    CMSat::SATSolver* solver;
    std::vector<CMSat::lbool> model;
};

static inline CMSat::Lit AbcLitToCmsLit(int lit)
{
    int var = lit >> 1;
    bool sign = (lit & 1) != 0;
    return CMSat::Lit(var, sign);
}

extern "C" {

Cmsat_Abc_t * Cmsat_AbcStart(int nVars)
{
    Cmsat_Abc_t * p = (Cmsat_Abc_t *)std::malloc(sizeof(Cmsat_Abc_t));
    p->solver = new CMSat::SATSolver;
    p->solver->new_vars(nVars);
    return p;
}

void Cmsat_AbcStop(Cmsat_Abc_t * p)
{
    if (!p) return;
    delete p->solver;
    std::free(p);
}

int Cmsat_AbcAddClause(Cmsat_Abc_t * p, int * pLits, int nLits)
{
    std::vector<CMSat::Lit> lits;
    lits.reserve(nLits);
    for (int i = 0; i < nLits; ++i)
        lits.push_back(AbcLitToCmsLit(pLits[i]));
    return p->solver->add_clause(lits) ? 1 : 0;
}

int Cmsat_AbcSimplify(Cmsat_Abc_t * p)
{
    return p->solver->simplify() == CMSat::l_True ||
           p->solver->simplify() == CMSat::l_Undef;
}

int Cmsat_AbcSolve(Cmsat_Abc_t * p)
{
    CMSat::lbool ret = p->solver->solve();
    if (ret == CMSat::l_True) {
        p->model = p->solver->get_model();
        return 0;   // 与 Abc_NtkMiterSat 语义对齐: 0 = SAT
    }
    if (ret == CMSat::l_False)
        return 1;   // 1 = UNSAT
    return -1;      // -1 = UNDEF / timeout
}

int Cmsat_AbcModelValue(Cmsat_Abc_t * p, int var)
{
    if (var < 0 || (size_t)var >= p->model.size())
        return -1;
    if (p->model[var] == CMSat::l_True)  return 1;
    if (p->model[var] == CMSat::l_False) return 0;
    return -1;
}

}