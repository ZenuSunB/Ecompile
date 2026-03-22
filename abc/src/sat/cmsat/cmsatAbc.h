#ifndef ABC_CMSAT_ABC_H
#define ABC_CMSAT_ABC_H

#ifdef __cplusplus
extern "C" {
#endif

typedef struct Cmsat_Abc_t_ Cmsat_Abc_t;

Cmsat_Abc_t * Cmsat_AbcStart(int nVars);
void          Cmsat_AbcStop(Cmsat_Abc_t * p);

int           Cmsat_AbcAddClause(Cmsat_Abc_t * p, int * pLits, int nLits);
int           Cmsat_AbcSimplify(Cmsat_Abc_t * p);
int           Cmsat_AbcSolve(Cmsat_Abc_t * p);

int           Cmsat_AbcModelValue(Cmsat_Abc_t * p, int var);

#ifdef __cplusplus
}
#endif

#endif