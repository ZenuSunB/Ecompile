#!/usr/bin/env python3
# -*- coding: utf-8 -*-

import os
import re
from pathlib import Path
from typing import List, Tuple

# 使用环境变量或默认路径
PROJECT_ROOT = Path(os.environ.get("PROJECT_ROOT", "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile"))
SRC_ROOT = PROJECT_ROOT / "converted_circuit_strash"
DST_ROOT = PROJECT_ROOT / "poconfig"

RE_INORDER = re.compile(r"\bINORDER\s*=\s*(.*?)\s*;", re.S)
RE_OUTORDER = re.compile(r"\bOUTORDER\s*=\s*(.*?)\s*;", re.S)

def parse_signal_list(block):
    block = block.replace("\n", " ").replace("\r", " ")
    tokens = [tok for tok in block.split() if tok]
    return tokens

def parse_eqn_orders(eqn_text):
    m_in = RE_INORDER.search(eqn_text)
    m_out = RE_OUTORDER.search(eqn_text)

    if not m_in:
        raise ValueError("Cannot find INORDER")
    if not m_out:
        raise ValueError("Cannot find OUTORDER")

    inorder = parse_signal_list(m_in.group(1))
    outorder = parse_signal_list(m_out.group(1))
    return inorder, outorder

def generate_poconfig_text(module_name, outorder):
    lines = []
    lines.append("# Auto-generated config for {} (Matches '{}')".format(module_name, module_name))
    lines.append("TYPE UNSIGNED")
    lines.append("")

    for i, sig in enumerate(outorder):
        lines.append("{} 2^{}".format(sig, i))

    lines.append("")
    return "\n".join(lines)

def process_one_eqn(eqn_path):
    rel_path = eqn_path.relative_to(SRC_ROOT)
    module_name = eqn_path.stem

    dst_path = (DST_ROOT / rel_path).with_suffix(".poconfig")
    dst_path.parent.mkdir(parents=True, exist_ok=True)

    text = eqn_path.read_text(encoding="utf-8", errors="ignore")
    inorder, outorder = parse_eqn_orders(text)

    poconfig_text = generate_poconfig_text(module_name, outorder)
    dst_path.write_text(poconfig_text, encoding="utf-8")

    return {
        "eqn": str(eqn_path),
        "poconfig": str(dst_path),
        "num_inputs": len(inorder),
        "num_outputs": len(outorder),
    }

def main():
    if not SRC_ROOT.exists():
        raise SystemExit("[ERROR] Source root does not exist: {}".format(SRC_ROOT))

    eqn_files = sorted(SRC_ROOT.rglob("*.eqn"))
    if not eqn_files:
        print("[WARN] No .eqn files found under: {}".format(SRC_ROOT))
        return

    ok = 0
    fail = 0

    for eqn_path in eqn_files:
        try:
            info = process_one_eqn(eqn_path)
            ok += 1
            print("[OK] {} -> {} (IN={}, OUT={})".format(
                info["eqn"], info["poconfig"], info["num_inputs"], info["num_outputs"]
            ))
        except Exception as e:
            fail += 1
            print("[FAIL] {}: {}".format(eqn_path, e))

    print("")
    print("Done. success={}, fail={}, total={}".format(ok, fail, len(eqn_files)))

if __name__ == "__main__":
    main()