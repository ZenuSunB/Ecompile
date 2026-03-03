# test_iterative_rewrite.sh 默认参数下的 30 轮迭代明细

> 入口：`run/test_iterative_rewrite.sh`（默认 `mode_str="20f;10iff"`, `is_baseline=0`）。

## 模式定义（由 `mode_str` 解析）

- `f` -> 模式 `0`：E-graph 近似重写流（`rewrite_mode=aigADP`，`extract_mode=fastest-greedy-delay`，不拆子图）。
- `iff` -> 模式 `3`：传统 ABC `if` 映射流（不走 E-graph 提取）。

## 每轮关键行为对照表

| 轮次 | mode_str片段 | 模式编号 | 主要优化路径 | 关键 ABC 命令（核心） | 典型中间文件/输出 |
|---:|---|---:|---|---|---|
| 1 | f | 0 | E-graph 饱和 + 近似语义类 + 提取 | `get_sasimi_classes -v -R 256 -m 21 -k 100 -p <work>/counterexamples.pat -g <work>/ori.eqn <work>/saturated.allpo.eqn <work>/saturated.txt` | `saturated.allpo.eqn`, `saturated.txt`, `rewrite_result.eqn`, `rewrite_result.v`, `best.eqn`, `best.v` |
| 2 | f | 0 | 同上 | 同上 | 同上 |
| 3 | f | 0 | 同上 | 同上 | 同上 |
| 4 | f | 0 | 同上 | 同上 | 同上 |
| 5 | f | 0 | 同上 | 同上 | 同上 |
| 6 | f | 0 | 同上 | 同上 | 同上 |
| 7 | f | 0 | 同上 | 同上 | 同上 |
| 8 | f | 0 | 同上 | 同上 | 同上 |
| 9 | f | 0 | 同上 | 同上 | 同上 |
| 10 | f | 0 | 同上 | 同上 | 同上 |
| 11 | f | 0 | 同上 | 同上 | 同上 |
| 12 | f | 0 | 同上 | 同上 | 同上 |
| 13 | f | 0 | 同上 | 同上 | 同上 |
| 14 | f | 0 | 同上 | 同上 | 同上 |
| 15 | f | 0 | 同上 | 同上 | 同上 |
| 16 | f | 0 | 同上 | 同上 | 同上 |
| 17 | f | 0 | 同上 | 同上 | 同上 |
| 18 | f | 0 | 同上 | 同上 | 同上 |
| 19 | f | 0 | 同上 | 同上 | 同上 |
| 20 | f | 0 | 同上 | 同上 | 同上 |
| 21 | iff | 3 | 传统 `if` 流 | `read -m <work>/best.v; st; if -K 6 -g -C 8; st; dch; map -f; topo; buffer; upsize; dnsize; stime; write <work>/rewrite_result.v;` | `rewrite_result.v`（再由流程同步到 `best.v`） |
| 22 | iff | 3 | 同上 | 同上 | 同上 |
| 23 | iff | 3 | 同上 | 同上 | 同上 |
| 24 | iff | 3 | 同上 | 同上 | 同上 |
| 25 | iff | 3 | 同上 | 同上 | 同上 |
| 26 | iff | 3 | 同上 | 同上 | 同上 |
| 27 | iff | 3 | 同上 | 同上 | 同上 |
| 28 | iff | 3 | 同上 | 同上 | 同上 |
| 29 | iff | 3 | 同上 | 同上 | 同上 |
| 30 | iff | 3 | 同上 | 同上 | 同上 |

## 备注

1. `20f;10iff` 会展开成 30 轮，程序会用这个长度覆盖 `outer_iterations`。
2. 模式 0 下，提取后会通过综合回填生成 `rewrite_result.eqn/rewrite_result.v`，并用成本+SAT约束检查决定是否覆盖 `best.*`。
3. 模式 3 下主要是纯 ABC 传统重写路径，命令结果写到 `rewrite_result.v`，再进入同一套“是否更新 best”的判定。
4. 脚本末尾还会做 `best.v` 的时序评估、CEC、MaxHD 二分与（可选）VECBEE 仿真；这些属于 30 轮迭代之后的后处理。
