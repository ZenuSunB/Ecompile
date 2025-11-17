#ifndef ABC__phys__place__libkahypar_wrapper_h  
#define ABC__phys__place__libkahypar_wrapper_h  
  
#include <libkahypar.h>  
  
void KAHYPAR_PartRecursive(int nvtxs,   
                           int nhedges,   
                           int *vwgts,   
                           size_t *eptr,  
                           int *eind,  
                           int *hewgts,   
                           int nparts,   
                           int nbfactor,   
                           int *options,   
                           int *part,   
                           int *edgecnt);  
  
  
#endif