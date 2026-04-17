import re
import concurrent.futures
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

def process_line(i, line):
    if not has_chinese(line):
        return (i, line)
    
    # 1. Comment translation
    original_line = line
    comment_match = re.search(r'(//.*|/\*.*\*/)', line)
    if comment_match:
        comment = comment_match.group(1)
        if has_chinese(comment):
            translated_comment = translate(comment)
            line = line.replace(comment, translated_comment)
            
    # 2. String literal translation
    string_matches = list(re.finditer(r'"([^"\\]*(?:\\.[^"\\]*)*)"', line))
    # iterate in reverse to easily replace
    for match in reversed(string_matches):
        string_val = match.group(1)
        if has_chinese(string_val):
            translated_string = translate(string_val)
            line = line[:match.start(1)] + translated_string + line[match.end(1):]
            
    if i % 100 == 0:
        print(f"Processed line {i}")
    return (i, line)

def main():
    file_path = "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/iterative_rewrite/src/iterative_rewrite.rs"
    
    # First, restore original contents since previous script might have overwritten partial
    import subprocess
    subprocess.run(["git", "checkout", "--", file_path])
    
    with open(file_path, "r", encoding="utf-8") as f:
        lines = f.readlines()
        
    print(f"Total lines: {len(lines)}")
    
    new_lines = [None] * len(lines)
    with concurrent.futures.ThreadPoolExecutor(max_workers=20) as executor:
        futures = {executor.submit(process_line, i, line): i for i, line in enumerate(lines)}
        for future in concurrent.futures.as_completed(futures):
            i, line = future.result()
            new_lines[i] = line

    with open(file_path, "w", encoding="utf-8") as f:
        f.writelines(new_lines)

    print("Translation completed successfully.")

if __name__ == "__main__":
    main()
