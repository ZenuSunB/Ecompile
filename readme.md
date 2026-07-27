<div align="center">

# E-ALS: Approximation-Potential-Aware E-Graph Rewriting for Approximate Logic Synthesis

**Bin Sun, Jianan Mu, Jiaxi Zhang, Rengang Zhang, Zhiteng Chao, Jing Ye, and Huawei Li**

ICCAD 2026

[![Paper](https://img.shields.io/badge/Paper-ICCAD%202026-B31B1B.svg)](https://doi.org/10.1145/3831252.3834064)
[![Docker](https://img.shields.io/badge/Docker-sklpedalab%2Fecompile--dev-2496ED.svg?logo=docker&logoColor=white)](https://hub.docker.com/r/sklpedalab/ecompile-dev)

[Overview](#overview) · [Quick Start](#quick-start) · [Build](#build-from-source) · [Configuration](#configuration) · [Results](#results) · [Citation](#citation)

</div>

E-ALS is an e-graph-based approximate logic synthesis framework that addresses
**structural bias**: functionally equivalent netlists can expose very different
approximation opportunities to the same downstream ALS flow. E-ALS jointly
explores equivalent circuit structures and their approximation potential under
maximum Hamming Distance (MaxHD) or maximum Error Distance (MaxED) constraints.

## Overview

<p align="center">
  <img src="docs/readme/eals-overview.png" width="100%" alt="E-ALS framework overview">
</p>

E-ALS combines four stages:

1. **Function-Reduced Saturation** constructs a rich but consolidated e-graph
   of equivalent AIG structures.
2. An **ALS-coupled surrogate** estimates each structure's downstream
   approximation potential through parallel LAC screening and lightweight
   evaluation.
3. **Search-based extraction** uses simulated annealing to select promising
   structures from the e-graph.
4. **Budget-guided refinement** revisits structure selection as the error
   budget is progressively relaxed, followed by SAT-verified ALS.

## Why Structure Matters

The input representation is not a neutral starting point for structural ALS.
Across the evaluated benchmark groups, the structure-induced result gap is
larger than run-to-run randomness and reaches **42.77%** in the most extreme
case. Moreover, the smallest exact AIG before ALS is often not the best
structure after approximation.

<p align="center">
  <img src="docs/readme/structural-bias.png" width="49%" alt="Structural effect versus algorithmic randomness">
  <img src="docs/readme/exact-vs-approximation.png" width="49%" alt="Exact-size-best structure versus post-ALS ranking">
</p>

## Quick Start

The Docker image contains the complete build environment, compiled binaries,
benchmarks, and runtime dependencies.

```bash
docker pull sklpedalab/ecompile-dev:8510df6
docker run --rm -it sklpedalab/ecompile-dev:8510df6 bash run.sh
```

The default example runs `ISCAS85/c5315` with a MaxHD constraint of 12. A
successful approximate run should proceed through both `Saturation completed`
and `Starting Extraction phase`, and finish with output similar to:

```text
Networks are NOT EQUIVALENT.
Approximate Max Hamming Distance: 12
```

`NOT EQUIVALENT` is expected: E-ALS deliberately trades exact equivalence for a
bounded error. If you need to retain generated files, run a named container and
copy the result directory before removing it:

```bash
docker run --name eals-demo sklpedalab/ecompile-dev:8510df6 bash run.sh
docker cp eals-demo:/workspace/Ecompile/tmp/iterative_rewrite/works_temp ./eals-results
docker rm eals-demo
```

## Build from Source

The validated environment is Linux x86-64 with Ubuntu 22.04, GCC/G++ 12,
Rust 1.90, CMake, Boost, GMP, Protobuf, Yosys, GNU Parallel, and `bc`.

```bash
git clone https://github.com/ZenuSunB/Ecompile.git
cd Ecompile

make -j64 JOBS=64 \
  CC=gcc-12 CXX=g++-12 LD=g++-12 \
  LDFLAGS="-no-pie"

bash run.sh
```

The non-PIE link option is required by the validated Ubuntu 22.04 build of the
custom ABC equivalence-class flow.

## Configuration

The main experiment settings are defined near the top of [`run.sh`](run.sh).

| Setting | Default | Description |
| --- | ---: | --- |
| `target_dir` / `target_eqn` | `ISCAS85` / `c5315.eqn` | Input benchmark |
| `error_mode` | `ham` | Error constraint: `ham` or `error` |
| `max_ham_dist` | `12` | MaxHD bound |
| `max_error_dist` | `7600` | MaxED bound |
| `saturate_times` | `120` | Maximum saturation steps |
| `node_limit_ratio` | `10` | E-graph growth limit relative to the input |
| `parallel_ann_num` | `8` | Parallel extraction candidates |
| `ann_iterations` | `6` | Simulated-annealing iterations |
| `n_patterns` | `1024` | Simulation patterns used for LAC screening |
| `n_topk` | `100` | Maximum LAC candidates checked per round |

Default outputs are written to:

```text
tmp/iterative_rewrite/works_temp/ISCAS85/c5315/0/
```

The directory contains the original and optimized EQN/Verilog netlists,
counterexample patterns, timing logs, and error-analysis artifacts.

## Results

Experiments cover ISCAS85, EPFL arithmetic circuits, and benchmarks used in
prior MECALS evaluation. Area and delay are normalized to the exact mapped
netlist under identical error constraints.

| Metric | MaxHD | MaxED |
| --- | ---: | ---: |
| Mean normalized final area of E-ALS | **54.94%** | **74.69%** |
| Additional area reduction over representative structural ALS baselines | **3.2 pp** | **7.0 pp** |

Parallel raw-LAC screening reaches **14.05×** speedup with 16 threads and
**18.50×** with 32 threads on the reported `mult32(ED7131)` experiment.

<p align="center">
  <img src="docs/readme/parallel-screening.png" width="65%" alt="Parallel raw-LAC screening scalability">
</p>

## Repository Layout

```text
Ecompile/
├── E-Syn-2-SA/       # Rust e-graph rewriting and extraction engines
├── abc/              # Customized ABC synthesis and verification engine
├── baseline/         # ALS and error-evaluation utilities
├── test_benchmark/   # Example benchmark circuits
├── poconfig/         # Output-weight configurations
├── run/              # Experiment helper scripts
├── Makefile          # Unified native/Rust build
└── run.sh            # End-to-end experiment entry point
```

## Citation

If you use E-ALS in your research, please cite:

```bibtex
@inproceedings{sun2026eals,
  title     = {E-ALS: Approximation-Potential-Aware E-Graph Rewriting for Approximate Logic Synthesis},
  author    = {Sun, Bin and Mu, Jianan and Zhang, Jiaxi and Zhang, Rengang and
               Chao, Zhiteng and Ye, Jing and Li, Huawei},
  booktitle = {Proceedings of the IEEE/ACM International Conference on
               Computer-Aided Design (ICCAD)},
  year      = {2026},
  doi       = {10.1145/3831252.3834064}
}
```

## Acknowledgements

E-ALS builds on the open-source [`egg`](https://github.com/egraphs-good/egg)
e-graph library and the
[`ABC`](https://github.com/berkeley-abc/abc) logic synthesis framework.
