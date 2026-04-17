# E-ALS: Approximation-Potential-Aware E-Graph Rewriting for Approximate Logic Synthesis

## 1. Project Introduction
**E-ALS** is an advanced framework aiming to integrate Equality Graphs (E-Graphs) with Approximate Logic Synthesis (ALS). The project mitigates the structural bias inherent in traditional ALS techniques by exploring large spaces of functionally equivalent and near-equivalent circuit implementations. 

By leveraging **Function-Reduced Saturation**, E-ALS identifies and integrates promising approximate variations directly into the E-graph. Furthermore, it employs a highly customizable Rust-based E-graph rewriting engine equipped with a search-based extraction, utilizing an **ALS-coupled surrogate** to accurately rank and extract Pareto-optimal structures under specific user-defined error bounds (such as Hamming Distance and Magnitude Error).

## 2. How to Build
To compile the project, simply execute the `make` command in the root directory. This will automatically set up and compile both the `abc` logic synthesis tool and the Rust-based `Egraph` rewriting engine:

```bash
cd /path/to/E-Graph-Syn/Ecompile
make
```

## 3. Parameter Introduction
The framework tuning parameters can be modified within the `run.sh` entry script. Below is a brief introduction:

### E-Graph Parameters
*   **`saturate_times (120)`**: Defines the maximum number of rewrite iterations before the E-graph forces extraction due to artificial saturation.
*   **`node_limit_ratio (10)`**: Node size limit ratio used to safeguard against exponential graph node blowups.
*   **`is_semantic_eq_check ("true")`**: Indicates whether Function-Reduced Saturation is enabled.
*   **`parallel_ann_num (8)` / `ann_iterations (6)`**: Configures multithreading resources and iteration limits during the extraction steps to accelerate combinatorial cost search operations.
*   **`extraction_mode`**: Determines how the optimal sub-graph is extracted (use default value).

### Approximate Logic Synthesis (ALS) Parameters
*   **`error_mode`**: Selects the threshold evaluation metric for approximation (`"ham"` for Hamming distance or `"error"` for Magnitude error thresholds).
*   **`max_ham_dist (12)` / `max_error_dist ("7600")`**: Global constraints determining the maximum tolerable logical error limit allowed.
*   **`lac_mode (1)`**: Configures the Local Approximate Change metric estimation (`0` for Constant LAC interpolation; `1` for SASIMI-based local approximation calculation).
*   **`n_topk (100)`**: Restricts the maximum number of most promising approximate candidates selected and reserved per evaluation round.
*   **`n_works`**: Number of works for Front-End Opportunity.
*   **`n_patterns`**: Number of random simulation vectors for Front-End Opportunity.
*   **`n_satsolver_works`**: Back-end SAT solver selection (`0`: ABC solver; `1`: cm solver).
*   **`n_alsround_perrewrite (5)`**: Maximum number of ALS rounds after each general E-Graph structural rewrite.
*   **`error_bound_length`**: Evaluation budget-guided structural rewrite limit.
