#ifndef ABC__sat__cmsat__satCmsat_h
#define ABC__sat__cmsat__satCmsat_h

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct sat_solver_cmsat_t_ sat_solver_cmsat_t;

/* solver lifecycle */
sat_solver_cmsat_t * sat_solver_cmsat_new(void);
void sat_solver_cmsat_delete(sat_solver_cmsat_t * p);

/* variable management */
int  sat_solver_cmsat_addvar(sat_solver_cmsat_t * p);
int  sat_solver_cmsat_nvars(sat_solver_cmsat_t * p);

/* clause add: literals use ABC-style encoding: lit = var*2 + sign */
int  sat_solver_cmsat_addclause(sat_solver_cmsat_t * p, int * pLits, int nLits);

/* solving
 * return values:
 *   1  = SAT
 *   0  = UNSAT
 *  -1  = UNDEF / timeout / interrupted / solver failure
 */
int  sat_solver_cmsat_solve(
    sat_solver_cmsat_t * p,
    int * pAssumps,
    int nAssumps,
    int nConfLimit,
    int nInsLimit,
    int nConflictBudget );

/* model access after SAT */
int  sat_solver_cmsat_var_value(sat_solver_cmsat_t * p, int iVar);

/* optional configuration */
void sat_solver_cmsat_set_num_threads(sat_solver_cmsat_t * p, int nThreads);
void sat_solver_cmsat_set_verbosity(sat_solver_cmsat_t * p, int fVerbose);
void sat_solver_cmsat_set_max_confl(sat_solver_cmsat_t * p, uint64_t nConfLimit);

/* optional stats */
uint64_t sat_solver_cmsat_get_last_conflicts(sat_solver_cmsat_t * p);
uint64_t sat_solver_cmsat_get_last_propagations(sat_solver_cmsat_t * p);
uint64_t sat_solver_cmsat_get_last_decisions(sat_solver_cmsat_t * p);

#ifdef __cplusplus
}
#endif

#endif