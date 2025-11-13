好的，这是一个更简洁的版本，只专注于介绍项目的基本流程。

---

# 自动化综合流程 (E-Graph vs. ABC/DC)

本项目是一个自动化的 Shell 脚本，用于对电路进行 E-Graph 重写，并将其综合结果与标准的 ABC 和 Design Compiler (DC) 流程进行 PPA (功耗、性能、面积) 比较。

## 🚀 基本流程

脚本按顺序执行以下主要步骤：

1.  **配置与初始化**
    * 在脚本顶部设置所有工具路径、库文件和要运行的基准电路 (`.eqn` 文件)。
    * 清理上一次运行的临时目录 (`/tmp/hmetis`)。

2.  **初始综合 (Baseline)**
    * 使用 ABC 对原始 `.eqn` 文件进行一系列标准优化和映射 (`st; dch; map;...`)。
    * 将结果保存为 `rewrite.eqn` (作为重写的基础) 和 `ori.eqn` (作为验证的黄金标准)。

3.  **E-Graph 重写**
    * 调用自定义的 `run_sa.sh` 脚本 (E-Syn-2-SA)，对 `rewrite.eqn` 文件执行 E-Graph 优化。
    * (此步骤也可以配置为先用 `hmetis` 划分电路，再并行重写，最后合并)。
    * E-Graph 流程最终会输出一个重写后的 Verilog 网表 (`rewrite_result.v`)。

4.  **等价性检查 (CEC)**
    * 使用 ABC 运行 `cec`，验证重写后的网表 (`rewrite.eqn`) 与原始网表 (`ori.eqn`) 在功能上是否等价。

5.  **并行 PPA 评估**
    * 脚本会**并行**启动多个综合流程，以进行公平比较：
        * **Flow 1 (原始-ABC):** 完整优化 `ori.eqn`。
        * **Flow 2 (重写-ABC):** 评估 `rewrite_result.v`。
        * **Flow 3 (重写-DC):** 使用 Docker 调用 `dc_shell` 对 `rewrite_result.v` 进行再综合。
        * **(可选) Flow 4 (原始-DC):** (在最新版本中添加) 使用 DC 综合原始电路，作为对照组。

6.  **生成报告**
    * 脚本等待所有并行综合任务完成。
    * 从每个流程的日志中提取最终的 `WireLoad` (PPA) 摘要行。
    * 将所有结果汇总到一个易于阅读的 `synthesis_summary.log` 文件中。

---