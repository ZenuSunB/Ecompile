# Ecompile - E-Graph Based Logic Synthesis and Rewriting Framework

Ecompile 是一个基于 E-Graph 的逻辑综合和重写框架，用于优化数字电路设计。该项目集成了迭代重写算法、模拟退火提取和传统 ABC/Design Compiler 综合流程，提供了全面的电路优化和性能评估能力。

## 🎯 项目简介

本项目提供了一套完整的电路优化工具链，主要特性包括：

- **E-Graph 迭代重写**：使用 E-Graph 数据结构进行电路表达式重写和优化
- **模拟退火提取**：基于模拟退火算法的最优电路提取方法
- **混合综合流程**：结合 ABC 和 Design Compiler 的多种综合策略
- **电路划分与并行优化**：支持使用 hMetis 进行电路划分，实现并行优化
- **等价性验证**：自动进行优化前后的等价性检查 (CEC)
- **PPA 对比分析**：全面的功耗、性能、面积 (PPA) 对比报告

## 📋 前置条件

### 必需工具

- **Rust 工具链** (1.70+)
  - 用于编译 E-Graph 重写器和相关 Rust 组件
- **Berkeley ABC**
  - 电路综合和映射工具
  - 项目包含修改版本，位于 `abc/` 目录
- **hMetis** (1.5+)
  - 电路划分工具
  - 位于 `hmetis-1.5-linux/` 目录
- **Design Compiler** (可选)
  - 用于 DC 再综合流程
  - 需要 Docker 环境运行
- **标准单元库**
  - 默认使用 ASAP7 库 (`abc/asap7_clean.scl`)

### 系统要求

- Linux 操作系统 (推荐 Ubuntu 20.04+)
- 至少 8GB RAM
- 多核 CPU (推荐 16+ 核心用于并行优化)

## 🚀 安装与构建

### 1. 克隆仓库

```bash
git clone https://github.com/ZenuSunB/Ecompile.git
cd Ecompile
```

### 2. 构建 E-Syn-2-SA 组件

```bash
cd E-Syn-2-SA
make
```

这将编译以下组件：
- `e-rewriter`: E-Graph 重写引擎
- `graph2eqn`: 图到等式转换工具
- `egraph-serialize`: E-Graph 序列化工具
- `abc`: 修改版 Berkeley ABC
- `process_json`: JSON 处理工具
- `extraction-gym`: 提取算法实现
- `iterative_rewrite`: 迭代重写工具

### 3. 构建顶层 ABC (可选)

```bash
cd ../abc
make
```

### 4. 验证安装

```bash
# 检查 ABC
./abc/abc -c "version"

# 检查 hMetis
./hmetis-1.5-linux/hmetis

# 检查迭代重写工具
./E-Syn-2-SA/iterative_rewrite/target/release/iterative-rewrite --help
```

## 💡 基本使用

### 快速开始：迭代重写流程

最简单的使用方式是运行 `test_iterative_rewrite.sh` 脚本：

```bash
cd run
./test_iterative_rewrite.sh
```

#### 脚本工作流程

1. **初始综合**：使用 ABC 对输入电路进行标准优化
   ```bash
   abc -c "read_scl ${LIB_FILE}; read_eqn input.eqn; st; if -K 6 -g -C 8; st; dch; map; ..."
   ```

2. **E-Graph 迭代重写**：调用迭代重写工具优化电路
   ```bash
   iterative-rewrite --input ori.eqn --work-dir iterative_rewrite/
   ```

3. **结果评估**：使用 ABC 评估优化后的电路
   ```bash
   abc -c "read_scl ${LIB_FILE}; read -m best.v; stime"
   ```

#### 自定义输入电路

修改脚本中的路径变量：

```bash
# 在 test_iterative_rewrite.sh 中修改
LIB_FILE="/path/to/your/library.scl"
INPUT_EQN="/path/to/your/circuit.eqn"
WORK_DIR="/path/to/work/directory"
```

### 高级使用：完整重写流程

使用 `rewrite.sh` 进行更复杂的优化流程，支持电路划分和并行优化：

```bash
cd run
./rewrite.sh
```

#### 主要配置参数

编辑 `rewrite.sh` 中的配置：

```bash
# ABC 可执行文件路径
abc_exe="/path/to/abc"

# 标准单元库
lib_file="/path/to/library.scl"

# 重写模式 (delay/area)
rewrite_mode="delay"

# 提取算法
extract_mode="random-sim-ann-based-faster-bottom-up-fast-par"

# 模拟退火参数
saturate_times_limit=10
parallel_ann_num=32

# 划分配置
num_partitions_list=(1 1 1)    # 每轮的划分数
num_ann_iters_list=(6 6 6)     # 每轮的迭代次数

# 目标电路
target_eqn_file="/path/to/your/circuit.eqn"
```

#### 完整流程说明

1. **预处理与初始综合**
   - 读取目标电路文件
   - 执行标准 ABC 优化流程
   - 生成基准电路 (`ori.eqn`) 和重写电路 (`rewrite.eqn`)

2. **电路划分 (可选)**
   - 如果 `num_partitions > 1`，使用 hMetis 进行电路划分
   - 生成超图表示 (`.hgr` 文件)
   - 根据划分结果生成子电路

3. **并行 E-Graph 重写**
   - 对每个子电路并行执行 E-Graph 重写
   - 使用模拟退火算法进行最优提取
   - 支持多轮迭代优化

4. **子电路合并**
   - 合并所有优化后的子电路
   - 生成完整的重写电路

5. **等价性验证**
   - 使用 ABC 的 CEC 命令验证功能等价性
   ```bash
   abc -c "cec rewrite.eqn ori.eqn"
   ```

6. **并行 PPA 评估**
   - **Flow 1 (原始-ABC)**：完整优化原始电路
   - **Flow 2 (重写-ABC)**：评估 E-Graph 重写结果
   - **Flow 3 (重写-DC)**：使用 DC 对重写结果再综合
   - **Flow 4 (原始-DC)**：使用 DC 综合原始电路

7. **生成综合报告**
   - 汇总所有流程的 PPA 数据
   - 生成 `synthesis_summary.log`

## 📁 项目结构

```
Ecompile/
├── E-Syn-2-SA/              # E-Graph 综合核心组件
│   ├── e-rewriter/          # E-Graph 重写引擎
│   ├── extraction-gym/      # 提取算法集合
│   ├── iterative_rewrite/   # 迭代重写工具
│   ├── graph2eqn/           # 图形式转换工具
│   ├── process_json/        # JSON 数据处理
│   ├── egraph-serialize/    # E-Graph 序列化
│   ├── abc/                 # 修改版 ABC
│   ├── run_sa.sh           # 模拟退火运行脚本
│   └── Makefile            # 构建配置
├── abc/                     # Berkeley ABC 工具
│   └── asap7_clean.scl     # ASAP7 标准单元库
├── hmetis-1.5-linux/        # hMetis 电路划分工具
├── pdk/                     # PDK 相关文件
├── run/                     # 运行脚本目录
│   ├── test_iterative_rewrite.sh  # 迭代重写测试脚本
│   ├── rewrite.sh          # 完整重写流程
│   ├── rewrite_utils.sh    # 工具函数
│   ├── timing_rewrite.sh   # 时序优化脚本
│   └── ...
├── script/                  # 辅助脚本
│   ├── from_rtl/           # RTL 相关脚本
│   ├── from_sog/           # SOG 相关脚本
│   └── yosys/              # Yosys 集成
└── src/                     # 源代码
```

## 🔧 配置说明

### E-Graph 重写参数

在 `run_sa.sh` 中配置：

- **饱和限制** (`saturate_times_limit`): E-Graph 饱和迭代次数
- **重写模式** (`rewrite_mode`): 
  - `delay`: 优化延时
  - `area`: 优化面积
- **提取模式** (`extract_mode`):
  - `faster-bottom-up`: 快速自底向上提取
  - `random-sim-ann-based-faster-bottom-up-fast-par`: 基于模拟退火的并行提取
- **并行退火数** (`parallel_ann_num`): 并行运行的模拟退火实例数量
- **温度系数**: 模拟退火的初始温度 (通常为 0.8)

### ABC 优化序列

标准优化序列：
```bash
if -K 6 -g -C 8; st; dch; map; st; dch; map; st; dch; map; topo; upsize; dnsize;
```

参数说明：
- `if -K 6 -g -C 8`: If-then-else 网络映射
- `st`: 结构哈希
- `dch`: 选择压缩
- `map`: 技术映射
- `topo; upsize; dnsize`: 拓扑排序和门尺寸调整

## 📊 结果解读

综合完成后，在工作目录中查看：

### 主要输出文件

- `ori.eqn`: 原始优化后的电路
- `rewrite.eqn`: E-Graph 重写后的电路
- `rewrite_result.v`: 重写后的 Verilog 网表
- `best.v`: 迭代重写的最优结果
- `synthesis_summary.log`: PPA 对比报告

### PPA 指标

报告包含以下指标：
- **Delay**: 关键路径延时 (ps)
- **Area**: 电路面积 (um²)
- **WireLoad**: 互连负载模型

示例输出：
```
================== 综合结果总结 ==================
原始电路综合结果:
Delay    = 1234.56 ps
Area     = 5678.90 um2
--------------------------------------------------
改写后电路综合结果:
Delay    = 1150.23 ps    (改善 6.8%)
Area     = 5432.10 um2   (改善 4.3%)
```

## 🧪 测试与验证

### 运行基准测试

项目包含多个基准电路，位于 `converted_circuit_strash/` 目录：

```bash
# EPFL 基准
- adder.eqn
- multiplier.eqn
- div.eqn
- sin.eqn
- log2.eqn
- arbiter.eqn
- mem_ctrl.eqn

# ISCAS89 基准
- s38584.eqn
- ...

# ITC99 基准
- b18.eqn
- ...
```

### 等价性验证

每次重写后自动执行 CEC：
```bash
abc -c "cec rewrite.eqn ori.eqn"
```

成功输出：
```
Networks are equivalent.
```

## 🐛 故障排查

### 常见问题

1. **Rust 编译错误**
   ```bash
   # 更新 Rust 工具链
   rustup update
   rustup default stable
   ```

2. **ABC 构建失败**
   ```bash
   # 安装依赖
   sudo apt-get install build-essential libreadline-dev
   ```

3. **hMetis 权限问题**
   ```bash
   chmod +x hmetis-1.5-linux/hmetis
   chmod +x hmetis-1.5-linux/shmetis
   ```

4. **内存不足**
   - 减少 `parallel_ann_num` 参数
   - 增加 `num_partitions` 进行更细粒度的划分

5. **路径配置错误**
   - 检查脚本中的绝对路径
   - 使用 `pwd` 确认当前工作目录

## 🤝 贡献指南

欢迎贡献！请遵循以下步骤：

1. Fork 本仓库
2. 创建特性分支 (`git checkout -b feature/AmazingFeature`)
3. 提交更改 (`git commit -m 'Add some AmazingFeature'`)
4. 推送到分支 (`git push origin feature/AmazingFeature`)
5. 开启 Pull Request

## 📝 许可证

本项目使用 MIT 许可证 - 详见 LICENSE 文件

## 🙏 致谢

- Berkeley ABC 项目
- egg (E-Graph Good) 库
- hMetis 超图划分工具
- ASAP7 PDK 社区

## 📧 联系方式

如有问题或建议，请通过以下方式联系：

- 提交 Issue: [GitHub Issues](https://github.com/ZenuSunB/Ecompile/issues)
- Email: [项目维护者邮箱]

## 🔗 相关资源

- [Berkeley ABC](https://people.eecs.berkeley.edu/~alanmi/abc/)
- [egg: E-Graphs Good](https://egraphs-good.github.io/)
- [hMetis](http://glaros.dtc.umn.edu/gkhome/metis/hmetis/overview)
- [ASAP7 PDK](http://asap.asu.edu/asap/)

---

**注意**: 本项目仍在积极开发中，部分功能可能需要额外配置。如遇问题，请查阅文档或提交 Issue。
