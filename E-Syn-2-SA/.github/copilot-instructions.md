# Copilot Instructions

- Repository goal: iterative E-Graph rewrite + extraction for logic circuits, orchestrating local ABC runs. Core crates live side-by-side: [iterative_rewrite](iterative_rewrite/src/main.rs), [e-rewriter](e-rewriter/src/utils/language.rs), [extraction-gym](extraction-gym/README.md), and [egraph-serialize](egraph-serialize/README.md); ABC sources are in [abc](abc/).
- Build once with `make` from repo root (see [Makefile](Makefile)); it compiles all Rust crates in release mode and builds ABC with `make -j64`.
- Primary entry point is the CLI in [iterative_rewrite/src/main.rs](iterative_rewrite/src/main.rs). Defaults run `run_iterative_rewrite_new`; `--profile` runs the profiling variant, and `--baseline` uses the baseline loop. Logging is off by default via env_logger.
- Typical run (delay-focused): `cargo run -p iterative-rewrite --release -- --input <eqn> --work-dir <dir> --outer-iterations 10 --rewrite-mode node_depth_cost --extract-mode random-sim-ann-based-faster-bottom-up-fast-par --use-subgraph`. For area, set `--rewrite-mode node_sum_cost`.
- Configuration lives in `IterativeRewriteConfig` inside [iterative_rewrite/src/utils/utils.rs](iterative_rewrite/src/utils/utils.rs). Work dirs are prepared via `work_base_init`, which preserves existing `best.v`/`ori.eqn` and stages `circuit0_opt.eqn`.
- Rewrite rules are defined in [e-rewriter/src/utils/language.rs](e-rewriter/src/utils/language.rs) (Prop language with `*`, `+`, `!`, `->`, `concat`, etc.). Update `make_rules` (and companions) to change the algebra; `make_rules` is the set used by default.
- Main loop anatomy (see [iterative_rewrite/src/iterative_rewrite.rs](iterative_rewrite/src/iterative_rewrite.rs)):
  - Load EQN -> E-Graph via preprocess helpers, track roots.
  - Saturate with `ModifiedRunner` + `BackoffScheduler`, bounded by `node_limit_ratio`, `node_limit`, `saturate_times`, and `time_limit`; rule-level times/bans are captured from the runner report.
  - Serialize using `serialize_egraph_with_costs_fast_json`, which assigns per-node costs from `config.cost_agent`.
  - Extract using extraction-gym; `extract_mode` switches between SA, greedy DAG, delay, or slew-delay extractors. `rewrite_mode` chooses ABC metric (`call_abc_external_delay` vs `call_abc_external_area`).
  - Rebuild the best e-graph, write `rewrite_result.eqn/v`, and update `best.eqn/v` when improved.
  - Optional subgraph flow splits/merges via ABC (`subgraph_mode`, `subgraph_mode_shift_ratio`, `merge_opt_efforts`), using `best.v` for splits and `rewrite_result.v` for merges.
- Cost model specifics live in [iterative_rewrite/src/utils/cost_model.rs](iterative_rewrite/src/utils/cost_model.rs): `CostAgent` holds `op_cost_map` and interaction terms, feeds serialization, and can ingest path samples from CSV; history is capped (`max_history_size`).
- Profiling: `RewriteProfileRecord` in [iterative_rewrite/src/utils/utils.rs](iterative_rewrite/src/utils/utils.rs) accumulates saturation/extraction metrics; `save_profile_records` writes a CSV with dynamic per-rule time/ban columns.
- Legacy pipeline: [run_sa.sh](run_sa.sh) wraps the older flow (rewrite -> extraction-gym -> process_json -> graph2eqn). It expects ABC binaries in `abc`/`abc_old` and uses interactive prompts for iterations/modes.
- Data/paths conventions: work dir keeps `rewrite_result.*`, `best.*`, optional `subgraphs/` outputs, and intermediate EQNs; code avoids deleting preserved artifacts across runs.
- If adding extractors, follow the pattern in [extraction-gym/README.md](extraction-gym/README.md) and register them in `perform_extraction` within [iterative_rewrite/src/iterative_rewrite.rs](iterative_rewrite/src/iterative_rewrite.rs). For serialized format details, see [egraph-serialize/README.md](egraph-serialize/README.md).

Let me know if any section should go deeper (e.g., ABC commands, rule authoring, or cost model tuning).
