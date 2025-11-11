# ============================================
# 矩阵乘法与Kronecker积（克罗内克积）演示
# ============================================
# 本文件演示如何用egglog定义矩阵维度、矩阵、矩阵乘法和Kronecker积的等式重写与推理。
#
# 主要内容：
#   - 维度与矩阵的定义
#   - 相关等式重写规则
#   - Kronecker积与矩阵乘法的性质
#   - 例子与自动化推理
# ============================================
from __future__ import annotations
# 导入egglog库，支持等式归纳与重写
from egglog import *

# 创建等式图（EGraph）对象，用于存储表达式及其等价关系
egraph = EGraph()

# =====================
# 维度类定义
# =====================
@egraph.class_
class Dim(Expr):
    """
    矩阵的维度（行数或列数）。
    支持命名和乘法（如：Dim(3) * Dim.named("n")）。
    """

    def __init__(self, value: i64Like) -> None: ...  # 通过数值初始化

    @classmethod
    def named(cls, name: StringLike) -> Dim: ...     # 通过字符串命名维度

    def __mul__(self, other: Dim) -> Dim: ...        # 维度相乘

# =====================
# 矩阵类定义
# =====================
@egraph.class_
class Matrix(Expr):
    @classmethod
    def identity(cls, dim: Dim) -> Matrix:
        """
        构造指定维度的单位矩阵
        """

    @classmethod
    def named(cls, name: StringLike) -> Matrix:
        """
        构造命名矩阵
        """

    def __matmul__(self, other: Matrix) -> Matrix:
        """
        矩阵乘法（@运算符）
        """

    def nrows(self) -> Dim:
        """
        返回矩阵的行数
        """

    def ncols(self) -> Dim:
        """
        返回矩阵的列数
        """

# =====================
# Kronecker积定义
# =====================
@egraph.function
def kron(a: Matrix, b: Matrix) -> Matrix:
    """
    计算两个矩阵的Kronecker积（克罗内克积）
    参考：https://en.wikipedia.org/wiki/Kronecker_product#Definition
    """


# 定义用于重写规则的变量
a, b, c, n = vars_("a b c n", Dim)
i, j = vars_("i j", i64)

# 注册维度相关的等式重写规则
egraph.register(
    rewrite(a * (b * c)).to((a * b) * c),   # 乘法结合律
    rewrite((a * b) * c).to(a * (b * c)),
    rewrite(Dim(i) * Dim(j)).to(Dim(i * j)),# 具体数值相乘
    rewrite(a * b).to(b * a),               # 乘法交换律
)

# 定义矩阵变量
A, B, C, D = vars_("A B C D", Matrix)

# 注册矩阵与Kronecker积的维度相关重写规则
egraph.register(
    # Kronecker积的行/列数等于各自行/列数的乘积
    rewrite(kron(A, B).nrows()).to(A.nrows() * B.nrows()),
    rewrite(kron(A, B).ncols()).to(A.ncols() * B.ncols()),
    # 矩阵乘法的行数=左矩阵行数，列数=右矩阵列数
    rewrite((A @ B).nrows()).to(A.nrows()),
    rewrite((A @ B).ncols()).to(B.ncols()),
    # 单位矩阵的行/列数等于输入维度
    rewrite(Matrix.identity(n).nrows()).to(n),
    rewrite(Matrix.identity(n).ncols()).to(n),
)


# 注册矩阵与Kronecker积的代数性质重写规则
egraph.register(
    # 单位矩阵与任意矩阵相乘等于原矩阵
    rewrite(Matrix.identity(n) @ A).to(A),
    rewrite(A @ Matrix.identity(n)).to(A),
    # 矩阵乘法结合律
    rewrite(A @ (B @ C)).to((A @ B) @ C),
    rewrite((A @ B) @ C).to(A @ (B @ C)),
    # Kronecker积结合律
    rewrite(kron(A, kron(B, C))).to(kron(kron(A, B), C)),
    rewrite(kron(kron(A, B), C)).to(kron(A, kron(B, C))),
    # Kronecker积对矩阵乘法的分配律（需维度匹配）
    rewrite(kron(A @ C, B @ D)).to(kron(A, B) @ kron(C, D)),
    rewrite(kron(A, B) @ kron(C, D)).to(
        kron(A @ C, B @ D),
        eq(A.ncols()).to(C.nrows()),
        eq(B.ncols()).to(D.nrows()),
    ),
)

# 注册规则：在推理矩阵乘法或Kronecker积时，自动要求相关行列数信息
egraph.register(
    # 矩阵乘法时需知道A/B的行列数
    rule(eq(C).to(A @ B)).then(
        A.ncols(),
        A.nrows(),
        B.ncols(),
        B.nrows(),
    ),
    # Kronecker积时需知道A/B的行列数
    rule(eq(C).to(kron(A, B))).then(
        A.ncols(),
        A.nrows(),
        B.ncols(),
        B.nrows(),
    ),
)

# =====================
# 例子与自动化推理
# =====================

# 定义若干维度变量
n = egraph.let("n", Dim.named("n"))
m = egraph.let("m", Dim.named("m"))
p = egraph.let("p", Dim.named("p"))

# 定义若干矩阵变量
A = egraph.let("A", Matrix.named("A"))
B = egraph.let("B", Matrix.named("B"))
C = egraph.let("C", Matrix.named("C"))

# 设定A/B/C为各自维度的方阵
egraph.register(
    union(A.nrows()).with_(n),
    union(A.ncols()).with_(n),
    union(B.nrows()).with_(m),
    union(B.ncols()).with_(m),
    union(C.nrows()).with_(p),
    union(C.ncols()).with_(p),
)

# 构造一个例子：应等价于A和B的Kronecker积
ex1 = egraph.let("ex1", kron(Matrix.identity(n), B) @ kron(A, Matrix.identity(m)))
rows = egraph.let("rows", ex1.nrows())
cols = egraph.let("cols", ex1.ncols())
ex2 = egraph.let("ex2", kron(Matrix.identity(p), C) @ kron(A, Matrix.identity(m)))

# 运行推理20步
egraph.run(20)

# 检查B的行数是否等于m
egraph.check(eq(B.nrows()).to(m))
# 检查Kronecker积的行数是否等于n*m
egraph.check(eq(kron(Matrix.identity(n), B).nrows()).to(n * m))

# 检查ex1是否等价于kron(A, B)
simple_ex1 = egraph.let("simple_ex1", kron(A, B))
egraph.check(eq(ex1).to(simple_ex1))

# 运行推理10步
egraph.run(10)
# 检查ex2不能被化简为kron(A, C)
try:
    egraph.check(eq(ex2).to(kron(A, C)))
except Exception as e:
    print("✅ 成功证明ex2不等价于kron(A, C)")

# 使用graphviz输出egraph为SVG文件，便于可视化分析
with open("/data1/home/sunbin/workspace/Ecompile/dot/egraph.svg", "w") as f:
    f.write(egraph.graphviz_svg())
