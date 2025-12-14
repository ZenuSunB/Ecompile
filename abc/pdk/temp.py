import re
import os

def process_lib_file(input_file, output_file):
    # 定义正则表达式
    # 匹配模式： "area" + 任意空白 + ":" + 任意空白 + "数字(包括小数点)" + ";"
    # group(1) 是 "area : " 前缀
    # group(2) 是 具体数值
    # group(3) 是 ";" 后缀
    pattern = re.compile(r'(area\s*:\s*)([\d\.]+)(;)')

    def modify_value(match):
        prefix = match.group(1)
        original_value = float(match.group(2))
        suffix = match.group(3)
        
        # 计算新数值：乘以 16
        new_value = original_value * 16
        
        # 格式化：保留小数点后 5 位有效数字
        # 返回重新拼接的字符串
        return f"{prefix}{new_value:.5f}{suffix}"

    try:
        with open(input_file, 'r', encoding='utf-8') as f:
            content = f.read()

        # 执行全局替换
        new_content = pattern.sub(modify_value, content)

        with open(output_file, 'w', encoding='utf-8') as f:
            f.write(new_content)
            
        print(f"处理完成！结果已保存至: {output_file}")
        
    except FileNotFoundError:
        print(f"错误：找不到文件 {input_file}")
    except Exception as e:
        print(f"发生错误: {e}")

# --- 配置区域 ---
source_file = '/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7_merged_TT.lib'  # 修改为你的源文件名
target_file = '/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/abc/pdk/asap7_merged_TT_scaled.lib'  # 修改为你想要保存的文件名

if __name__ == "__main__":
    process_lib_file(source_file, target_file)