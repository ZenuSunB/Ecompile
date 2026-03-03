## 1. 项目定位

`Ecompile` 是一个围绕 ABC + E-Graph 重写的综合实验仓库，核心目标是：

- 对给定 `eqn` 电路进行重写优化；
- 在延迟/面积/误差约束下搜索更优网表；
- 用 ABC / Yosys /（可选）VECBEE 做后验验证与评估。

在当前默认脚本中，主入口是：

```bash
bash run/test_iterative_rewrite.sh
```

该入口默认运行 **Ecompile（非 baseline）** 路径：

- `is_baseline=0` → 调用 `E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite`。

---

## 2. 仓库关键目录（按入口脚本相关性）

- `run/test_iterative_rewrite.sh`：主实验脚本（推荐入口）。
- `run/utils/utils.sh`：Shell 工具函数（综合报告打印、MaxHD 二分搜索等）。
- `E-Syn-2-SA/iterative_rewrite/`：Rust 实现的迭代重写程序。
- `converted_circuit_strash/`：输入基准电路（`*.eqn`）。
- `poconfig/`：PO 配置文件（误差/输出映射相关）。
- `abc/`：ABC 与库文件相关资源（含 `asap7_clean.scl`）。

---

## 3. 一次完整运行的流程图（高层）

`run/test_iterative_rewrite.sh` 默认执行顺序：

1. 选择工艺库（`rvt/fvt`），准备 `asap7_clean.scl`；
2. 设定目标电路（默认 `ISCAS85/c7552.eqn`）并清空工作目录；
3. 生成初始 `ori.eqn / best.eqn / best.v`；
4. 调用 Rust 可执行程序进行迭代重写；
5. 对最终 `best.v` 做 ABC 时序分析 + CEC 等价检查；
6. 打印综合结果报表（读取 CSV）；
7. 进行最大汉明距离（MaxHD）二分搜索；
8. 若存在误差（`MaxHD > 0`），调用 VECBEE 做误差仿真。

---

## 4. 入口脚本的默认配置（最重要）

在 `run/test_iterative_rewrite.sh` 默认参数中：

- `mode="delay"`
- `mode_str="20f;10iff"`
- `iterations=20`（会被 mode_str 展开后的轮数覆盖）
- `is_baseline=0`（Ecompile 主流程）
- `cache_mode=2`（从原始 eqn 初始化）
- `max_ham_dist=21`

### `mode_str="20f;10iff"` 是什么？

在 Rust 端会被解析成 30 轮调度：

- 前 20 轮：`f`（模式 0）
- 后 10 轮：`iff`（模式 3）

也就是说，这不是“固定 20 次同构操作”，而是“多模式串联重写计划”。

详细逐轮表见：

- `run/iterative_rewrite_30rounds_table.md`

---

## 5. Ecompile 迭代重写（核心机制）

Rust 程序默认走 `run_iterative_rewrite_modestrV2`，每轮大致包含：

1. **模式切换**：根据 `mode_str` 决定该轮策略（E-graph 近似流 / 传统 ABC 流）。
2. **重写阶段**：
   - 模式 0：E-graph 饱和 +（可选）精确语义等价检查。
   - 模式 3：传统 ABC `if -K 6 -g -C 8; ...` 映射流。
3. **近似语义类处理（模式 0）**：调用 `get_sasimi_classes`，施加误差边界。
4. **提取阶段**：选择 extractor 生成候选，并回写 `rewrite_result.eqn/.v`。
5. **接受判定**：按 cost 改善 + SAT/汉明距离约束决定是否更新 `best.*`。

输出核心文件通常包括：

- `best.v`, `best.eqn`, `ori.eqn`
- `rewrite_result.v`, `rewrite_result.eqn`
- `saturated.*`, `counterexamples.pat`

---

# 自动化综合流程 (E-Graph vs. ABC/DC)
## 6. 运行方式

### 6.1 直接运行

本项目是一个自动化的 Shell 脚本，用于对电路进行 E-Graph 重写，并将其综合结果与标准的 ABC 和 Design Compiler (DC) 流程进行 PPA (功耗、性能、面积) 比较。
```bash
bash run/test_iterative_rewrite.sh
```

## 🚀 基本流程
### 6.2 常改参数（脚本内）

脚本按顺序执行以下主要步骤：
你可以直接修改这些变量后再运行：

- benchmark：`target_dir` / `target_eqn`
- 近似约束：`max_ham_dist`, `max_error_dist`
- 策略：`mode_str`, `is_baseline`, `extraction_mode`
- 子图参数：`subgraph_*`

---

1.  **配置与初始化**
    * 在脚本顶部设置所有工具路径、库文件和要运行的基准电路 (`.eqn` 文件)。
    * 清理上一次运行的临时目录 (`/tmp/hmetis`)。
## 7. 运行产物与检查项

2.  **初始综合 (Baseline)**
    * 使用 ABC 对原始 `.eqn` 文件进行一系列标准优化和映射 (`st; dch; map;...`)。
    * 将结果保存为 `rewrite.eqn` (作为重写的基础) 和 `ori.eqn` (作为验证的黄金标准)。
### 7.1 时序与网表

3.  **E-Graph 重写**
    * 调用自定义的 `run_sa.sh` 脚本 (E-Syn-2-SA)，对 `rewrite.eqn` 文件执行 E-Graph 优化。
    * (此步骤也可以配置为先用 `hmetis` 划分电路，再并行重写，最后合并)。
    * E-Graph 流程最终会输出一个重写后的 Verilog 网表 (`rewrite_result.v`)。
- `best.v`：最终候选网表
- `best4cec.eqn`：用于 CEC/误差检查的 eqn
- `stime.log`：ABC 时序输出
- `best_rename.v`：Yosys 重命名后的网表

4.  **等价性检查 (CEC)**
    * 使用 ABC 运行 `cec`，验证重写后的网表 (`rewrite.eqn`) 与原始网表 (`ori.eqn`) 在功能上是否等价。
### 7.2 功能与误差

- CEC：`abc -c "read_eqn ori.eqn; miter best4cec.eqn; &get; &cec -m"`
- MaxHD：`find_max_hd`（二分搜索）
- 反例：`max_hd_counterexample.pat`
- VECBEE：仅在 `MaxHD > 0` 时触发

---

## 8. 常见问题（FAQ）

### Q1. 为什么 `iterations=20`，却看起来不止 20 轮？
因为 mode-string 会在 Rust 端展开并覆盖外层轮数；`20f;10iff` 会变成 30 轮。

### Q2. `is_baseline` 有什么区别？
- `0`：Ecompile（默认，本文描述路径）
- `1`：Ecompile_baseline
- `2`：E-morphic

### Q3. 为什么会“跳过近似”？
当日志判断已触及误差边界时，会在对应模式下跳过进一步近似尝试，防止越界。

---

## 9. 建议的阅读顺序（快速上手）

1. `run/test_iterative_rewrite.sh`
2. `run/utils/utils.sh`
3. `E-Syn-2-SA/iterative_rewrite/src/main.rs`
4. `E-Syn-2-SA/iterative_rewrite/src/iterative_rewrite.rs`
5. `run/iterative_rewrite_30rounds_table.md`

---

5.  **并行 PPA 评估**
    * 脚本会**并行**启动多个综合流程，以进行公平比较：
        * **Flow 1 (原始-ABC):** 完整优化 `ori.eqn`。
        * **Flow 2 (重写-ABC):** 评估 `rewrite_result.v`。
        * **Flow 3 (重写-DC):** 使用 Docker 调用 `dc_shell` 对 `rewrite_result.v` 进行再综合。
        * **(可选) Flow 4 (原始-DC):** (在最新版本中添加) 使用 DC 综合原始电路，作为对照组。
## 10. 最小复现实验建议

6.  **生成报告**
    * 脚本等待所有并行综合任务完成。
    * 从每个流程的日志中提取最终的 `WireLoad` (PPA) 摘要行。
    * 将所有结果汇总到一个易于阅读的 `synthesis_summary.log` 文件中。
- 先保持默认 `ISCAS85/c7552.eqn` 跑通。
- 只改一个变量（如 `mode_str` 或 `max_ham_dist`）观察差异。
- 重点关注三类输出：
  - `best.v` 的时序变化（`stime.log`）；
  - CEC 是否通过；
  - MaxHD 与 VECBEE 指标是否符合预期。
