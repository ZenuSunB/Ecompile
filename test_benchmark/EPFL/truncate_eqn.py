#!/usr/bin/env python3
# -*- coding: utf-8 -*-

from __future__ import annotations
import argparse
import re
from pathlib import Path
from typing import Dict, List, Set


TOKEN_RE = re.compile(r'[A-Za-z_]\w*(?:\[\d+\])?')
BUS_BIT_RE = re.compile(r'^([A-Za-z_]\w*)\[(\d+)\]$')
ASSIGN_RE = re.compile(r'^\s*([A-Za-z_]\w*(?:\[\d+\])?)\s*=\s*(.*?)\s*;\s*$', re.S)


def extract_header(text: str, kind: str) -> tuple[list[str], tuple[int, int]]:
    """
    从全文中提取 INORDER / OUTORDER，返回:
      - 信号列表
      - 在原文中的 span，后续可把原头部从正文中删除
    """
    pattern = re.compile(rf'(^|\n)\s*{kind}\s*=\s*(.*?)\s*;', re.S)
    m = pattern.search(text)
    if not m:
        raise RuntimeError(f"未找到 {kind}")
    body = m.group(2)
    signals = body.split()
    return signals, m.span()


def remove_spans(text: str, spans: list[tuple[int, int]]) -> str:
    """
    从 text 中删除多个区间
    """
    spans = sorted(spans)
    out = []
    last = 0
    for s, e in spans:
        out.append(text[last:s])
        last = e
    out.append(text[last:])
    return ''.join(out)


def split_assignments_and_comments(text: str):
    """
    剩余正文里解析:
      - 注释行
      - 赋值语句 lhs = rhs;
    """
    comments = []
    assignments_order = []
    assignments = {}

    for line in text.splitlines():
        stripped = line.strip()
        if not stripped:
            continue
        if stripped.startswith("#"):
            comments.append(stripped)
            continue

        m = ASSIGN_RE.match(stripped)
        if m:
            lhs, rhs = m.group(1), m.group(2)
            assignments_order.append(lhs)
            assignments[lhs] = rhs
        else:
            # 对于跨行或特殊格式，可先缓存；当前 EPFL eqn 一般单行赋值足够
            comments.append(stripped)

    return comments, assignments_order, assignments


def format_header(kind: str, signals: List[str], wrap: int = 10) -> str:
    if not signals:
        return f"{kind} = ;"

    lines = []
    cur = []
    for i, sig in enumerate(signals, 1):
        cur.append(sig)
        if i % wrap == 0:
            lines.append(' '.join(cur))
            cur = []
    if cur:
        lines.append(' '.join(cur))

    if len(lines) == 1:
        return f"{kind} = {lines[0]};"
    return f"{kind} = " + "\n ".join(lines) + ";"


def parse_keep_specs(specs: List[str]) -> Dict[str, int | str]:
    result: Dict[str, int | str] = {}
    for spec in specs:
        if '=' not in spec:
            raise ValueError(f"非法 keep 参数: {spec}, 应为 name=N 或 name=drop")
        name, val = spec.split('=', 1)
        name = name.strip()
        val = val.strip()
        if val.lower() == 'drop':
            result[name] = 'drop'
        else:
            result[name] = int(val)
    return result


def should_keep_signal(sig: str, keep_map: Dict[str, int | str]) -> bool:
    m = BUS_BIT_RE.match(sig)
    if m:
        bus, idx = m.group(1), int(m.group(2))
        if bus not in keep_map:
            return True
        v = keep_map[bus]
        if v == 'drop':
            return False
        return idx < int(v)

    if sig in keep_map and keep_map[sig] == 'drop':
        return False
    return True


def replace_removed_inputs_in_expr(expr: str, removed_inputs: Set[str], const_zero: str = "0") -> str:
    if not removed_inputs:
        return expr

    def repl(m: re.Match[str]) -> str:
        tok = m.group(0)
        return const_zero if tok in removed_inputs else tok

    return TOKEN_RE.sub(repl, expr)


def extract_dependencies(expr: str) -> Set[str]:
    toks = set(TOKEN_RE.findall(expr))
    toks.discard("0")
    toks.discard("1")
    return toks


def backward_reachable(assignments: Dict[str, str], roots: Set[str]) -> Set[str]:
    needed = set(roots)
    stack = list(roots)

    while stack:
        node = stack.pop()
        if node not in assignments:
            continue
        deps = extract_dependencies(assignments[node])
        for dep in deps:
            if dep not in needed:
                needed.add(dep)
                stack.append(dep)
    return needed


def main():
    parser = argparse.ArgumentParser(description="裁剪 .eqn 为低位版本")
    parser.add_argument("--input", "-i", required=True)
    parser.add_argument("--output", "-o", required=True)
    parser.add_argument("--keep", nargs="+", required=True, help="如 a=64 b=64 f=64 cOut=drop")
    parser.add_argument("--zero", default="0")
    args = parser.parse_args()

    keep_map = parse_keep_specs(args.keep)
    text = Path(args.input).read_text(encoding="utf-8", errors="ignore")

    inorder_signals, inorder_span = extract_header(text, "INORDER")
    outorder_signals, outorder_span = extract_header(text, "OUTORDER")

    # 从正文中删掉头部，再解析赋值
    body = remove_spans(text, [inorder_span, outorder_span])
    comments, assignments_order, assignments = split_assignments_and_comments(body)

    removed_inputs = {s for s in inorder_signals if not should_keep_signal(s, keep_map)}
    removed_outputs = {s for s in outorder_signals if not should_keep_signal(s, keep_map)}

    new_inorder = [s for s in inorder_signals if should_keep_signal(s, keep_map)]
    new_outorder = [s for s in outorder_signals if should_keep_signal(s, keep_map)]

    # 替换高位输入为 0
    new_assignments = {}
    for lhs in assignments_order:
        rhs = assignments[lhs]
        rhs2 = replace_removed_inputs_in_expr(rhs, removed_inputs, args.zero)
        new_assignments[lhs] = rhs2

    # 删除被裁掉输出的定义
    for ro in removed_outputs:
        if ro in new_assignments:
            del new_assignments[ro]

    # 从保留输出反向追踪，删死代码
    roots = set(new_outorder)
    needed = backward_reachable(new_assignments, roots)

    final_order = []
    final_assignments = {}
    for lhs in assignments_order:
        if lhs not in new_assignments:
            continue
        if lhs in roots or lhs in needed:
            final_order.append(lhs)
            final_assignments[lhs] = new_assignments[lhs]

    out_lines = []
    for c in comments:
        if c.startswith("#"):
            out_lines.append(c)

    out_lines.append(format_header("INORDER", new_inorder))
    out_lines.append(format_header("OUTORDER", new_outorder))

    for lhs in final_order:
        out_lines.append(f"{lhs} = {final_assignments[lhs]};")

    Path(args.output).write_text("\n".join(out_lines) + "\n", encoding="utf-8")

    print(f"[OK] 写出: {args.output}")
    print(f"[INFO] INORDER: {len(inorder_signals)} -> {len(new_inorder)}")
    print(f"[INFO] OUTORDER: {len(outorder_signals)} -> {len(new_outorder)}")
    print(f"[INFO] 删除输入: {len(removed_inputs)}")
    print(f"[INFO] 删除输出: {len(removed_outputs)}")
    print(f"[INFO] 方程数: {len(assignments)} -> {len(final_assignments)}")


if __name__ == "__main__":
    main()