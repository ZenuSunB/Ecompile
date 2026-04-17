#include <cryptominisat5/cryptominisat.h>
#include <vector>
#include <iostream>

int main() {
    CMSat::SATSolver solver;
    solver.new_vars(2);

    std::vector<CMSat::Lit> clause;
    clause.push_back(CMSat::Lit(0, false));
    clause.push_back(CMSat::Lit(1, false));
    solver.add_clause(clause);

    CMSat::lbool ret = solver.solve();

    if (ret == CMSat::l_True)
        std::cout << "SAT\n";
    else if (ret == CMSat::l_False)
        std::cout << "UNSAT\n";
    else
        std::cout << "UNDEF\n";

    return 0;
}