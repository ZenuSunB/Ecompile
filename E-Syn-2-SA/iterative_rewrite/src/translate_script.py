import re
from deep_translator import GoogleTranslator

def has_chinese(text):
    return any('\u4e00' <= char <= '\u9fff' for char in text)

def translate(text):
    if not has_chinese(text):
        return text
    try:
        translated = GoogleTranslator(source='zh-CN', target='en').translate(text)
        return translated if translated else text
    except Exception as e:
        print(f"Failed to translate: {text}, Error: {e}")
        return text

# Match lines that have comments `//` or strings inside `print...("...")` containing Chinese
with open("/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/src/iterative_rewrite.rs", "r", encoding="utf-8") as f:
    lines = f.readlines()

new_lines = []
for i, line in enumerate(lines):
    if not has_chinese(line):
        new_lines.append(line)
        continue
    
    # We will try to isolate what has Chinese.
    # 1. Comment translation
    comment_match = re.search(r'(//.*)', line)
    if comment_match:
        comment = comment_match.group(1)
        if has_chinese(comment):
            translated_comment = translate(comment)
            line = line.replace(comment, translated_comment)
    
    # 2. String literal translation
    string_matches = re.finditer(r'"([^"\\]*(?:\\.[^"\\]*)*)"', line)
    for match in string_matches:
        string_val = match.group(1)
        if has_chinese(string_val):
            translated_string = translate(string_val)
            # handle possible problematic escape replacements 
            line = line.replace(f'"{string_val}"', f'"{translated_string}"')
            
    new_lines.append(line)

with open("/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/src/iterative_rewrite.rs", "w", encoding="utf-8") as f:
    f.writelines(new_lines)

print("Translation completed successfully.")
