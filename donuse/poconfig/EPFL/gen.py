import os

# EPFL Arithmetic Benchmarks 完整规格定义
# Key: 电路关键词
# Value: ("TYPE", Output_Count, Mode, [Possible_Port_Names])
# Mode: 
#   "int": 标准整数权重 (2^0 ... 2^N)
#   "int_adder": 整数 + cOut
#   "frac": 定点小数 (MSB = 2^-1)
#   "logic": 不计算数值误差

ARITHMETIC_RULES = {
    # 1. Adder: 128-bit sum + 1-bit carry
    "adder":      ("UNSIGNED", 128, "int_adder", ["f", "out", "sum"]),
    
    # 2. Multiplier: 64x64 -> 128-bit product
    "multiplier": ("UNSIGNED", 128, "int",       ["f", "out", "p"]),
    
    # 3. Square: 64^2 -> 128-bit square
    "square":     ("UNSIGNED", 128, "int",       ["asquared", "out"]),
    
    # 4. Square-root: sqrt(128) -> 64-bit root
    # 注意：论文明确指出输出是 64 位
    "sqrt":       ("UNSIGNED", 64,  "int",       ["asqrt", "out"]),
    
    # 5. Max: 128-bit value (ignoring address)
    "max":        ("UNSIGNED", 128, "int",       ["result", "max"]),
    
    # 6. Sine: 24-in -> 25-out (Fixed Point)
    # 论文 imply 输出范围 [0, 1)，MSB 权重 2^-1
    "sin":        ("FRACTION", 25,  "frac",      ["sin", "out", "f"]),
    
    # 7. Log2: 32-in -> 32-out
    # 虽然是定点数，但为了方便统计 ED，先按 UNSIGNED 处理（线性缩放不影响相对优劣）
    # 如果按 FRAC，需要知道小数点位置。
    "log2":       ("UNSIGNED", 32,  "int",       ["result", "out", "log"]),
    
    # 8. Hypotenuse: sqrt(a^2+b^2), 128-bit out
    "hyp":        ("UNSIGNED", 128, "int",       ["hypotenuse", "out", "f"]),
    
    # 9. Barrel Shifter: 128-bit out
    "bar":        ("UNSIGNED", 128, "int",       ["d", "out", "result"]),
    
    # 10. Divisor: 128-bit out (64-bit Quotient + 64-bit Remainder)
    # 混合输出难以定义单一 ED，归类为 LOGIC 以避免误导性数据
    "div":        ("LOGIC",    128, "logic",     []),
}

def generate_config(circuit_name, filename=""):
    # 匹配规则
    rule = None
    matched_key = ""
    for key in ARITHMETIC_RULES:
        if key in circuit_name.lower(): # 忽略大小写
            rule = ARITHMETIC_RULES[key]
            matched_key = key
            break
    
    # 默认回退到 Logic
    if rule is None:
        print(f"[Info] '{circuit_name}' treated as generic LOGIC circuit.")
        rule = ("LOGIC", 0, "logic", [])

    type_str, count, mode, prefixes = rule
    
    content = f"# Auto-generated config for {circuit_name} (Matches '{matched_key}')\n"
    content += f"TYPE {type_str}\n\n"

    if mode == "logic":
        content += "# Logic/Mixed circuit. Skipping ED calculation.\n"
    
    elif mode == "int":
        # 标准整数权重
        for prefix in prefixes:
            for i in range(count):
                content += f"{prefix}[{i}] 2^{i}\n"
                
        # 特殊处理 Max 的 address
        if matched_key == "max":
            content += "# Ignore address bits\n"
            content += "address[0] 0\naddress[1] 0\n"

    elif mode == "int_adder":
        # 加法器 (含 cOut)
        for prefix in prefixes:
            for i in range(count):
                content += f"{prefix}[{i}] 2^{i}\n"
        content += f"cOut 2^{count}\n"
        
    elif mode == "frac":
        # 定点小数 (MSB = 2^-1)
        # 假设输出索引是 [count-1 ... 0]，其中 count-1 是 MSB
        for prefix in prefixes:
            for i in range(count):
                power = -(count - i)
                content += f"{prefix}[{i}] 2^{power}\n"

    # 写入
    out_name = filename if filename else f"{circuit_name}.poconfig"
    with open(out_name, "w") as f:
        f.write(content)
    print(f"Generated {out_name} \t[Type: {type_str}]")

if __name__ == "__main__":
    # EPFL 算术电路列表
    arithmetic_circuits = [
        "adder", "bar", "div", "hyp", "log2", 
        "max", "multiplier", "sin", "sqrt", "square"
    ]
    
    print("Generating poconfigs for arithmetic circuits...")
    for c in arithmetic_circuits:
        generate_config(c)
    print("Done.")