use egg::*;
use rayon::prelude::*;
use regex::Regex;
// old：use serde::__private::fmt::Display;
use std::fmt::Display;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::hash::{Hash, Hasher};
use std::io;
use std::io::prelude::*;
use std::io::BufRead;
use std::io::BufReader;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::collections::{VecDeque};

// use crate::ConstantFold;
use crate::Prop;
#[derive(Debug, Deserialize, Serialize, Clone)]
struct Node {
    op: String,
    children: Vec<u32>,
}

//sub function for process_json_prop
pub fn process_data(data: &mut serde_json::Value) {
    if let Some(entries) = data.as_array_mut() {
        for entry in entries.iter_mut() {
            if let Some(entry_obj) = entry.as_object_mut() {
                process_entry(entry_obj);
            }
        }
    } else if let Some(obj) = data.as_object_mut() {
        process_entry(obj);
        for (_, value) in obj.iter_mut() {
            process_data(value);
        }
    }
}

//sub function for process_json_prop
pub fn process_entry(entry_obj: &mut serde_json::Map<String, serde_json::Value>) {
    // handle "op" and "children" keys,values pair
    if let Some(op_value) = entry_obj.remove("op") {
        if let Some(children_value) = entry_obj.remove("children") {
            entry_obj.insert(op_value.as_str().unwrap().to_owned(), children_value);
        }
    }

    for (key, value) in entry_obj.clone().into_iter() {
        if let serde_json::Value::Array(ref arr) = value {
            if arr.is_empty() {
                entry_obj.remove(&key);
                entry_obj.insert("Symbol".to_owned(), serde_json::Value::String(key.clone()));
            }
        }
        if key == "Not" {
            if let serde_json::Value::Array(ref arr1) = value {
                if arr1.len() == 1 {
                    let new_value = arr1[0].clone();
                    entry_obj.insert(key, new_value);
                }
            }
        }
    }
}

//transfer egg's symbol language version json format into your defined language version json format
//The reason is that u must use egg's symbol language 's trait add to add node into graph ,which the self-defined language by define_language! macro definition dosesn't support add node
//
pub fn process_json_prop(json_file: &Path) -> PathBuf {
    let json_str = fs::read_to_string(json_file).expect("Failed to read JSON file");
    let mut data: Value = serde_json::from_str(&json_str).unwrap();

    // handle "memo"
    if let Some(classes) = data
        .get_mut("classes")
        .and_then(|classes| classes.as_object_mut())
    {
        for class in classes.values_mut() {
            if let Some(nodes) = class
                .get_mut("nodes")
                .and_then(|nodes| nodes.as_array_mut())
            {
                for node in nodes.iter_mut() {
                    //    println!("Processed node: {:?}", node);
                    process_data(node);
                }
            }
            if let Some(parents) = class
                .get_mut("parents")
                .and_then(|parents| parents.as_array_mut())
            {
                for parent in parents.iter_mut() {
                    //    println!("Processed parent: {:?}", parent);
                    process_data(parent);
                }
            }
        }
    }

    if let Some(memo) = data.get_mut("memo").and_then(|memo| memo.as_array_mut()) {
        for entry in memo.iter_mut() {
            process_data(entry);
        }
    }

    // converted the modified data into a json string
    let modified_json_str = serde_json::to_string_pretty(&data).unwrap();
    // make the modified json file name
    let json_file_path = PathBuf::from(json_file);
    let modified_json_file = json_file_path.with_file_name(format!(
        "modified_{}",
        json_file_path.file_name().unwrap().to_str().unwrap()
    ));
    // write the modified json file
    fs::write(&modified_json_file, modified_json_str).expect("Failed to write modified JSON file");
    // modified_json_file.to_str().unwrap().to_owned()
    modified_json_file
}

// egraph_serialize::EGraph used in extraction gym
// you need to transfer egg's EGraph to  Egraph_serialize's EGraph for extraction gym input
pub fn egg_to_serialized_egraph<L, A>(egraph: &egg::EGraph<L, A>) -> egraph_serialize::EGraph
where
    L: Language + Display,
    A: Analysis<L>,
{
    use egraph_serialize::*;
    let mut out = EGraph::default();
    for class in egraph.classes() {
        for (i, node) in class.nodes.iter().enumerate() {
            out.add_node(
                format!("{}.{}", class.id, i),
                Node {
                    op: node.to_string(),
                    children: node
                        .children()
                        .iter()
                        .map(|id| NodeId::from(format!("{}.0", id)))
                        .collect(),
                    eclass: ClassId::from(format!("{}", class.id)),
                    cost: Cost::new(1.0).unwrap(),
                },
            )
        }
    }
    out
}

pub fn egg_to_serialized_egraph_opt<L, A>(egraph: &egg::EGraph<L, A>) -> egraph_serialize::EGraph
where
    L: Language + Display + Sync + Send,
    A: Analysis<L>,
    A::Data: Sync + Send,
{
    use egraph_serialize::*;

    let mut out = EGraph::default();
    
    // 1. 【关键优化】预分配内存
    // egraph.total_number_of_nodes() 获取的是精确的节点总数
    let total_nodes = egraph.total_number_of_nodes();
    out.nodes.reserve(total_nodes); 

    // 2. 【关键优化】先收集引用到 Vec，避免 par_bridge 的锁竞争
    // 收集 &EClass 指针非常快，内存开销极小
    let classes: Vec<&egg::EClass<L, A::Data>> = egraph.classes().collect();

    // 3. 并行生成节点
    let all_nodes: Vec<(NodeId, Node)> = classes
        .par_iter() // 使用 par_iter (分治)，比 par_bridge (抢锁) 快得多
        .flat_map_iter(|class| {
            let class_id_str = class.id.to_string(); 
            let class_id_obj = ClassId::from(class_id_str.clone());

            // 内部串行遍历
            class.nodes.iter().enumerate().map(move |(i, node)| {
                // 优化字符串构造 1: "{class_id}.{i}"
                // 手动拼接通常比 format! 快
                let mut node_key_str = class_id_str.clone();
                node_key_str.push('.');
                node_key_str.push_str(&i.to_string());
                let node_key = NodeId::from(node_key_str);

                let children: Vec<NodeId> = node.children()
                    .iter()
                    .map(|child_id| {
                        // 优化字符串构造 2: "{child_id}.0"
                        // 这是一个极其高频的操作 (Millions calls)
                        let mut s = child_id.to_string();
                        s.push_str(".0");
                        NodeId::from(s)
                    })
                    .collect();

                let serialized_node = Node {
                    op: node.to_string(), 
                    children,
                    eclass: class_id_obj.clone(),
                    cost: Cost::new(1.0).unwrap(), 
                };

                (node_key, serialized_node)
            })
        })
        .collect();

    // 4. 批量插入 (由于预分配了 reserve，这里纯粹是指针移动，极快)
    for (key, value) in all_nodes {
        out.nodes.insert(key, value);
    }

    out
}

pub fn process_json_prop_cost(json_str: &str) -> String {
    let mut data: Value = serde_json::from_str(&json_str).unwrap();

    if let Some(nodes) = data
        .get_mut("nodes")
        .and_then(|nodes| nodes.as_object_mut())
    {
        for node in nodes.values_mut() {
            let op = node["op"].as_str().unwrap();
            let cost = node["cost"].as_f64().unwrap();

            let new_cost = match op {
                "+" => 3.0,
                "!" => 2.0,
                "*" => 4.0,
                // "+" => 1.0,
                // "!" => 1.0,
                // "*" => 1.0,
                _ => cost,
            };

            node["cost"] = serde_json::to_value(new_cost).unwrap();
        }
    }

    serde_json::to_string_pretty(&data).unwrap()
}

pub fn process_file(file_name: &str) -> (egg::Id, Vec<Id>, i32) {
    let file = File::open(file_name).expect("Unable to open the eqn file");
    let reader = BufReader::new(file);
    let mut egraph: egg::EGraph<SymbolLang, ()> = EGraph::default();
    let mut vars = HashMap::new();
    let mut out = HashMap::new();
    let mut count_out = 0;
    let mut id2concat = Vec::new();
    let mut input_id: Vec<Id> = Vec::new();
    let mut one_out_sig = 0;
    fn string_to_unique_id(s: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        s.hash(&mut hasher);
        hasher.finish()
    }

    let id0 = egraph.add(SymbolLang::leaf("0"));
    vars.insert("0".to_string(), id0);
    let id1 = egraph.add(SymbolLang::leaf("1"));
    vars.insert("1".to_string(), id1);
    for line in reader.lines() {
        let line = line.expect("Unable to read line");
        let line = line.trim().trim_end_matches(';');
        if line.starts_with('#') || line.is_empty() {
            continue;
        } else if line.starts_with("INORDER") {
            let inputs = line.trim_start_matches("INORDER = ").split_whitespace();
            for input in inputs {
                let id = egraph.add(SymbolLang::leaf(input)); // 将 "NOT" 替换为每个输入的字符串
                vars.insert(input.to_string(), id);
                input_id.push(id);
            }
        } else if line.starts_with("OUTORDER") {
            let output = line.trim_start_matches("OUTORDER = ").trim();
            for output in output.split_whitespace() {
                let id_u64 = string_to_unique_id(output);
                out.insert(output.to_string(), id_u64);
            }
        } else {
            let parts: Vec<&str> = line.split('=').map(str::trim).collect();
            let left = parts[0];
            let right = parts[1];
            // print!("right {}\n",right);
            let id = if right.contains('+') {
                let operands: Vec<&str> = right.split('+').map(str::trim).collect();
                let lhs = if operands[0].starts_with('!') {
                    let var = &operands[0][1..];
                    let id = vars[var];
                    egraph.add(SymbolLang::new("Not", vec![id]))
                } else {
                    vars[operands[0]]
                };
                let rhs = if operands[1].starts_with('!') {
                    let var = &operands[1][1..];
                    let id = vars[var];
                    egraph.add(SymbolLang::new("Not", vec![id]))
                } else {
                    vars[operands[1]]
                };
                egraph.add(SymbolLang::new("Or", vec![lhs, rhs]))
            } else if right.contains('*') {
                let operands: Vec<&str> = right.split('*').map(str::trim).collect();
                let lhs = if operands[0].starts_with('!') {
                    let var = &operands[0][1..];
                    let id = vars[var];
                    egraph.add(SymbolLang::new("Not", vec![id]))
                } else {
                    vars[operands[0]]
                };
                let rhs = if operands[1].starts_with('!') {
                    let var = &operands[1][1..];
                    let id = vars[var];
                    egraph.add(SymbolLang::new("Not", vec![id]))
                } else {
                    vars[operands[1]]
                };

                egraph.add(SymbolLang::new("And", vec![lhs, rhs]))
            } else if right.starts_with('!') {
                let var = &right[1..];
                let id = vars[var];
                egraph.add(SymbolLang::new("Not", vec![id]))
            } else {
                vars[right]
            };

            if out.contains_key(left) {
                id2concat.push(id);
                count_out += 1;
            }
            vars.insert(left.to_string(), id);
        }
    }

    let mut concat = Vec::new();

    for i in 0..count_out - 1 {
        if i == 0 {
            let id = egraph.add(SymbolLang::new(
                "Concat",
                vec![id2concat[i as usize], id2concat[(i + 1) as usize]],
            ));
            concat.push(id);
        } else {
            let id = egraph.add(SymbolLang::new(
                "Concat",
                vec![concat[(i - 1) as usize], id2concat[(i + 1) as usize]],
            ));
            concat.push(id);
        }
    }
    let last_element: Id = if let Some(element) = concat.pop() {
        element
    } else {
        one_out_sig = 1;
        let id: Id = id2concat.pop().unwrap().into();
        vars.insert(out.keys().next().unwrap().to_string(), id.into());
        // println!("one_out_id: {}", id);
        id
        //print id
    };
    egraph.rebuild();
    let json_str = serde_json::to_string_pretty(&egraph).unwrap();

    let output_dir = Path::new(file_name).parent().unwrap_or(Path::new(""));
    let output_file = format!(
        "{}.json",
        PathBuf::from(file_name)
            .file_name()
            .unwrap()
            .to_string_lossy()
    );
    let output_path = output_dir.join(output_file);
    fs::write(output_path, json_str).expect("Failed to write JSON file");
    (last_element, input_id, one_out_sig)
}

pub fn process_file_with_po_mapping(file_name: &str) -> (egg::Id, Vec<Id>, i32, HashMap<String, Id>) {  
    let file = File::open(file_name).expect("Unable to open the eqn file");  
    let reader = BufReader::new(file);  
    let mut egraph: egg::EGraph<SymbolLang, ()> = EGraph::default();  
    let mut vars = HashMap::new();  
    let mut out = HashMap::new();  
    let mut count_out = 0;  
    let mut id2concat = Vec::new();  
    let mut input_id: Vec<Id> = Vec::new();  
    let mut one_out_sig = 0;  
    let mut po_mapping = HashMap::new(); // 新增：PO名称到ID的映射  
    fn string_to_unique_id(s: &str) -> u64 {  
        let mut hasher = DefaultHasher::new();  
        s.hash(&mut hasher);  
        hasher.finish()  
    }  
  
    let id0 = egraph.add(SymbolLang::leaf("0"));  
    vars.insert("0".to_string(), id0);  
    let id1 = egraph.add(SymbolLang::leaf("1"));  
    vars.insert("1".to_string(), id1);  
      
    for line in reader.lines() {  
        let line = line.expect("Unable to read line");  
        let line = line.trim().trim_end_matches(';');  
        if line.starts_with('#') || line.is_empty() {  
            continue;  
        } else if line.starts_with("INORDER") {  
            let inputs = line.trim_start_matches("INORDER = ").split_whitespace();  
            for input in inputs {  
                let id = egraph.add(SymbolLang::leaf(input));  
                vars.insert(input.to_string(), id);  
                input_id.push(id);  
            }  
        } else if line.starts_with("OUTORDER") {  
            let output = line.trim_start_matches("OUTORDER = ").trim();  
            for output in output.split_whitespace() {  
                let id_u64 = string_to_unique_id(output);  
                out.insert(output.to_string(), id_u64);  
            }  
        } else {  
            let parts: Vec<&str> = line.split('=').map(str::trim).collect();  
            let left = parts[0];  
            let right = parts[1];   // 触发错误
              
            let id = if right.contains('+') {  
                let operands: Vec<&str> = right.split('+').map(str::trim).collect();  
                let lhs = if operands[0].starts_with('!') {  
                    let var = &operands[0][1..];  
                    let id = vars[var];  
                    egraph.add(SymbolLang::new("Not", vec![id]))  
                } else {  
                    vars[operands[0]]  
                };  
                let rhs = if operands[1].starts_with('!') {  
                    let var = &operands[1][1..];  
                    let id = vars[var];  
                    egraph.add(SymbolLang::new("Not", vec![id]))  
                } else {  
                    vars[operands[1]]  
                };  
                egraph.add(SymbolLang::new("Or", vec![lhs, rhs]))  
            } else if right.contains('*') {  
                let operands: Vec<&str> = right.split('*').map(str::trim).collect();  
                let lhs = if operands[0].starts_with('!') {  
                    let var = &operands[0][1..];  
                    let id = vars[var];  
                    egraph.add(SymbolLang::new("Not", vec![id]))  
                } else {  
                    vars[operands[0]]  
                };  
                let rhs = if operands[1].starts_with('!') {  
                    let var = &operands[1][1..];  
                    let id = vars[var];  
                    egraph.add(SymbolLang::new("Not", vec![id]))  
                } else {  
                    vars[operands[1]]  
                };  
                egraph.add(SymbolLang::new("And", vec![lhs, rhs]))  
            } else if right.starts_with('!') {  
                let var = &right[1..];  
                let id = vars[var];  
                egraph.add(SymbolLang::new("Not", vec![id]))  
            } else {  
                vars[right]  
            };  
  
            // 关键修改：当节点是PO时，记录映射关系  
            if out.contains_key(left) {  
                id2concat.push(id);  
                count_out += 1;  
                po_mapping.insert(left.to_string(), id); // 新增：记录PO名称到实际ID的映射  
            }  
            vars.insert(left.to_string(), id);  
        }  
    }  
  
    let mut concat = Vec::new();  
  
    for i in 0..count_out - 1 {  
        if i == 0 {  
            let id = egraph.add(SymbolLang::new(  
                "Concat",  
                vec![id2concat[i as usize], id2concat[(i + 1) as usize]],  
            ));  
            concat.push(id);  
        } else {  
            let id = egraph.add(SymbolLang::new(  
                "Concat",  
                vec![concat[(i - 1) as usize], id2concat[(i + 1) as usize]],  
            ));  
            concat.push(id);  
        }  
    }  
      
    let last_element: Id = if let Some(element) = concat.pop() {  
        element  
    } else {  
        one_out_sig = 1;  
        let id: Id = id2concat.pop().unwrap().into();  
        vars.insert(out.keys().next().unwrap().to_string(), id.into());  
        id  
    };  
      
    egraph.rebuild();  
    let json_str = serde_json::to_string_pretty(&egraph).unwrap();  
  
    let output_dir = Path::new(file_name).parent().unwrap_or(Path::new(""));  
    let output_file = format!(  
        "{}.json",  
        PathBuf::from(file_name)  
            .file_name()  
            .unwrap()  
            .to_string_lossy()  
    );  
    let output_path = output_dir.join(output_file);  
    fs::write(output_path, json_str).expect("Failed to write JSON file");  
      
    (last_element, input_id, one_out_sig, po_mapping) // 新增：返回PO映射  
}

// -----------------------------process eqn full version begin------------------------------------
// 定义简单的 Token 类型
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Var(String),
    Op(char), // *, +, !
    LParen,   // (
    RParen,   // )
}

/// 辅助函数：分词器 (Tokenizer)
/// 将 "(!a + b)" 解析为 Tokens
fn tokenize(expr: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = expr.chars().peekable();

    while let Some(&c) = chars.peek() {
        match c {
            ' ' | '\t' | '\r' | '\n' => {
                chars.next(); // 跳过空白
            }
            '(' => {
                tokens.push(Token::LParen);
                chars.next();
            }
            ')' => {
                tokens.push(Token::RParen);
                chars.next();
            }
            '*' | '+' | '!' => {
                tokens.push(Token::Op(c));
                chars.next();
            }
            _ => {
                // 读取变量名 (字母、数字、下划线、或者是带方括号的索引如 a[0])
                if c.is_alphanumeric() || c == '_' || c == '[' || c == ']' {
                    let mut ident = String::new();
                    while let Some(&next_c) = chars.peek() {
                        if next_c.is_alphanumeric() || next_c == '_' || next_c == '[' || next_c == ']' {
                            ident.push(next_c);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if !ident.is_empty() {
                        tokens.push(Token::Var(ident));
                    }
                } else {
                    // 遇到未知字符，直接跳过或 panic，这里选择跳过
                    panic!("Unexpected character in EQN: '{}'", c);
                }
            }
        }
    }
    tokens
}

/// 辅助函数：从后缀表达式构建 EGraph 节点
fn build_expression(
    egraph: &mut EGraph<SymbolLang, ()>,
    vars: &mut HashMap<String, Id>,
    rpn_queue: VecDeque<Token>,
) -> Id {
    let mut stack: Vec<Id> = Vec::new();

    for token in rpn_queue {
        match token {
            Token::Var(name) => {
                // 如果是变量，查找或创建 Leaf
                if let Some(&id) = vars.get(&name) {
                    stack.push(id);
                } else {
                    // 如果变量未定义（可能是常数或前序未定义的中间变量），则新建
                    // 注意：按照逻辑综合，变量通常应该已定义。这里做防御性处理。
                    let id = egraph.add(SymbolLang::leaf(name.clone()));
                    vars.insert(name, id);
                    stack.push(id);
                }
            }
            Token::Op(op) => {
                match op {
                    '!' => {
                        // 一元运算符
                        let child = stack.pop().expect("Stack underflow for NOT (!)");
                        let id = egraph.add(SymbolLang::new("Not", vec![child]));
                        stack.push(id);
                    }
                    '*' => {
                        // 二元运算符 AND
                        let right = stack.pop().expect("Stack underflow for AND (*)");
                        let left = stack.pop().expect("Stack underflow for AND (*)");
                        let id = egraph.add(SymbolLang::new("And", vec![left, right]));
                        stack.push(id);
                    }
                    '+' => {
                        // 二元运算符 OR
                        let right = stack.pop().expect("Stack underflow for OR (+)");
                        let left = stack.pop().expect("Stack underflow for OR (+)");
                        let id = egraph.add(SymbolLang::new("Or", vec![left, right]));
                        stack.push(id);
                    }
                    // '+' => {
                    //     // 二元运算符 OR
                    //     // 用 AIG 形式替换：a + b == !(!a * !b)
                    //     let right = stack.pop().expect("Stack underflow for OR (+)");
                    //     let left = stack.pop().expect("Stack underflow for OR (+)");
                    //     let not_left = egraph.add(SymbolLang::new("Not", vec![left]));
                    //     let not_right = egraph.add(SymbolLang::new("Not", vec![right]));
                    //     let and_id = egraph.add(SymbolLang::new("And", vec![not_left, not_right]));
                    //     let or_as_aig = egraph.add(SymbolLang::new("Not", vec![and_id]));
                    //     stack.push(or_as_aig);
                    // }
                    _ => panic!("Unknown operator in RPN phase"),
                }
            }
            _ => panic!("Unexpected parenthesis in RPN phase"),
        }
    }

    stack.pop().expect("Empty expression result")
}

/// 核心解析函数
fn parse_assignment(
    line: &str,
    egraph: &mut EGraph<SymbolLang, ()>,
    vars: &mut HashMap<String, Id>,
) -> (String, Id) {
    let parts: Vec<&str> = line.split('=').map(|s| s.trim()).collect();
    let left_var = parts[0].to_string();
    let right_expr = parts[1].trim_end_matches(';'); // 去掉分号

    // 1. Tokenize
    let tokens = tokenize(right_expr);

    // 2. Shunting-yard Algorithm (Infix -> RPN)
    let mut output_queue: VecDeque<Token> = VecDeque::new();
    let mut op_stack: Vec<Token> = Vec::new();

    // 优先级映射
    let precedence = |op: char| -> i32 {
        match op {
            '!' => 3, // Not 最高
            '*' => 2, // And 中等
            '+' => 1, // Or 最低
            _ => 0,
        }
    };

    for token in tokens {
        match token {
            Token::Var(_) => output_queue.push_back(token),
            Token::Op(op) => {
                while let Some(top) = op_stack.last() {
                    if let Token::Op(top_op) = top {
                        if precedence(*top_op) >= precedence(op) && op != '!' { 
                             output_queue.push_back(op_stack.pop().unwrap());
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                op_stack.push(Token::Op(op));
            }
            Token::LParen => op_stack.push(Token::LParen),
            Token::RParen => {
                // 弹出直到遇到左括号
                while let Some(top) = op_stack.pop() {
                    if top == Token::LParen {
                        break;
                    }
                    output_queue.push_back(top);
                }
            }
        }
    }
    // 弹出栈中剩余的操作符
    while let Some(op) = op_stack.pop() {
        if op == Token::LParen {
            panic!("Mismatched parentheses");
        }
        output_queue.push_back(op);
    }

    // 3. 构建 EGraph
    let root_id = build_expression(egraph, vars, output_queue);
    
    // 更新左值对应的 ID
    vars.insert(left_var.clone(), root_id);
    
    (left_var, root_id)
}

pub fn process_file_with_po_mapping_full(
    file_name: &str,
) -> (egg::Id, Vec<Id>, i32, HashMap<String, Id>) {
    let file = File::open(file_name).expect("Unable to open the eqn file");
    let reader = BufReader::new(file);
    let mut egraph: EGraph<SymbolLang, ()> = EGraph::default();
    
    // 核心存储
    let mut vars: HashMap<String, Id> = HashMap::new();
    let mut out_vars: HashMap<String, u64> = HashMap::new(); // 记录哪些是 PO
    let mut po_mapping: HashMap<String, Id> = HashMap::new(); // 结果 PO Map
    let mut input_id: Vec<Id> = Vec::new();
    
    // 初始化常量
    let id0 = egraph.add(SymbolLang::leaf("0"));
    vars.insert("0".to_string(), id0);
    let id1 = egraph.add(SymbolLang::leaf("1"));
    vars.insert("1".to_string(), id1);

    // 1. 第一遍扫描：处理声明和逻辑
    let lines: Vec<String> = reader.lines().map(|l| l.unwrap()).collect();
    
    // 先解析 INORDER 和 OUTORDER (通常在文件头部)
    for line in &lines {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() { continue; }
        
        if line.starts_with("INORDER") {
            let inputs = line.trim_start_matches("INORDER = ").trim().trim_end_matches(';').split_whitespace();
            for input in inputs {
                let id = egraph.add(SymbolLang::leaf(input));
                vars.insert(input.to_string(), id);
                input_id.push(id);
            }
        } else if line.starts_with("OUTORDER") {
            let outputs = line.trim_start_matches("OUTORDER = ").trim().trim_end_matches(';').split_whitespace();
            for output in outputs {
                out_vars.insert(output.to_string(), 0); 
            }
        }
    }

    // 2. 解析赋值语句 (按顺序执行，构建 DAG)
    for line in &lines {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() 
           || line.starts_with("INORDER") || line.starts_with("OUTORDER") { 
            continue; 
        }

        // 这是一个赋值语句: left = right;
        let (lhs_name, root_id) = parse_assignment(line, &mut egraph, &mut vars);
        
        // 检查是否是 PO
        if out_vars.contains_key(&lhs_name) {
            po_mapping.insert(lhs_name.clone(), root_id);
        }
    }

    // 3. 按照 OUTORDER 的顺序构建 Concat (复现你原始代码的逻辑)
    // 因为 parse 的顺序可能和 OUTORDER 定义的顺序不完全一致，
    // 但原代码逻辑似乎是按赋值出现的顺序 push 的。
    // 为了最大程度兼容你的原逻辑，这里我根据 OUTORDER 列表来收集 ID。
    
    // 重新读取 OUTORDER 以确保顺序
    let mut ordered_output_ids: Vec<Id> = Vec::new();
    for line in &lines {
        if line.starts_with("OUTORDER") {
            let outputs = line.trim_start_matches("OUTORDER = ").trim().trim_end_matches(';').split_whitespace();
            for output in outputs {
                if let Some(&id) = vars.get(output) {
                    ordered_output_ids.push(id);
                } else {
                    // 防御：如果有 OUTORDER 定义了但没赋值（例如直接连线 INPUT）
                    // 尝试查找，如果找不到可能逻辑有问题，这里假设都有。
                     eprintln!("Warning: Output {} not found in assignments", output);
                }
            }
            break; 
        }
    }

    // 如果没找到 OUTORDER (比如只有1个输出且没写 OUTORDER)，则回退到 map 里的
    if ordered_output_ids.is_empty() && !po_mapping.is_empty() {
         for (_, &id) in &po_mapping {
             ordered_output_ids.push(id);
         }
    }

    // 4. 构建 Concat 树
    let mut one_out_sig = 0;
    let last_element: Id;

    if ordered_output_ids.is_empty() {
        // 极端情况：空
        last_element = id0; 
    } else if ordered_output_ids.len() == 1 {
        one_out_sig = 1;
        last_element = ordered_output_ids[0];
    } else {
        // 多个输出，构建 Concat 链
        // 原逻辑：
        // Concat[0] = Concat(id[0], id[1])
        // Concat[i] = Concat(Concat[i-1], id[i+1])
        let mut prev_concat = egraph.add(SymbolLang::new(
            "Concat",
            vec![ordered_output_ids[0], ordered_output_ids[1]]
        ));

        for i in 2..ordered_output_ids.len() {
            prev_concat = egraph.add(SymbolLang::new(
                "Concat",
                vec![prev_concat, ordered_output_ids[i]]
            ));
        }
        last_element = prev_concat;
    }

    egraph.rebuild();
    
    // 写入 JSON (保留原功能)
    let json_str = serde_json::to_string_pretty(&egraph).unwrap();
    let output_dir = Path::new(file_name).parent().unwrap_or(Path::new(""));
    let output_file = format!(
        "{}.json",
        PathBuf::from(file_name).file_name().unwrap().to_string_lossy()
    );
    let output_path = output_dir.join(output_file);
    fs::write(output_path, json_str).expect("Failed to write JSON file");

    (last_element, input_id, one_out_sig, po_mapping)
}

pub fn process_file_with_po_mapping_full_with_choice(
    file_name: &str,
) -> (egg::Id, Vec<Id>, i32, HashMap<String, Id>) {
    let file = File::open(file_name).expect("Unable to open the eqn file");
    let reader = BufReader::new(file);
    let mut egraph: EGraph<SymbolLang, ()> = EGraph::default();
    
    // 核心存储
    let mut vars: HashMap<String, Id> = HashMap::new();
    let mut out_vars_order: Vec<String> = Vec::new(); // 修改：使用 Vec 保持顺序
    let mut po_mapping: HashMap<String, Id> = HashMap::new();
    let mut input_id: Vec<Id> = Vec::new();
    
    // 初始化常量
    let id0 = egraph.add(SymbolLang::leaf("0"));
    vars.insert("0".to_string(), id0);
    let id1 = egraph.add(SymbolLang::leaf("1"));
    vars.insert("1".to_string(), id1);

    // 1. 读取所有行
    let lines: Vec<String> = reader.lines().map(|l| l.unwrap()).collect();
    
    // 2. 第一遍扫描：处理声明 (INORDER, OUTORDER)
    for line in &lines {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() { continue; }
        
        if line.starts_with("INORDER") {
            let inputs = line.trim_start_matches("INORDER = ").trim().trim_end_matches(';').split_whitespace();
            for input in inputs {
                let id = egraph.add(SymbolLang::leaf(input));
                vars.insert(input.to_string(), id);
                input_id.push(id);
            }
        } else if line.starts_with("OUTORDER") {
            let outputs = line.trim_start_matches("OUTORDER = ").trim().trim_end_matches(';').split_whitespace();
            for output in outputs {
                out_vars_order.push(output.to_string());
            }
        }
    }

    // 3. 第二遍扫描：只解析赋值语句
    for line in &lines {
        let line = line.trim();
        
        // 这一遍只关心赋值，跳过 EQUIV 和其他
        if line.starts_with('#') || line.is_empty() 
           || line.starts_with("INORDER") || line.starts_with("OUTORDER") { 
            continue; 
        }
        let (lhs_name, root_id) = parse_assignment(line, &mut egraph, &mut vars);
        if out_vars_order.contains(&lhs_name) {
            po_mapping.insert(lhs_name.clone(), root_id);
        }
    }

    // =========================================================
    // 4. 第三遍扫描：解析 # EQUIV (支持取反 !)
    // =========================================================
    let mut union_count = 0;
    for line in &lines {
        let line = line.trim();
        if line.starts_with("# EQUIV:") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let rep_name = parts[2];
                // 代表元通常没有 !
                if let Some(&rep_id) = vars.get(rep_name) {
                    for raw_choice_name in &parts[3..] {
                        // 检查是否有 '!' 前缀
                        let is_inverted = raw_choice_name.starts_with('!');
                        let choice_name = if is_inverted { 
                            &raw_choice_name[1..] // 去掉 '!'
                        } else { 
                            raw_choice_name 
                        };

                        if let Some(&base_choice_id) = vars.get(choice_name) {
                            let target_id = if is_inverted {
                                egraph.add(SymbolLang::new("Not", vec![base_choice_id])) 
                            } else {
                                base_choice_id
                            };

                            // 执行 Union: rep_id == target_id
                            egraph.union(rep_id, target_id);
                            union_count += 1;
                        } else {
                            eprintln!("Warning: Choice node {} undefined", choice_name);
                        }
                    }
                }
            }
        }
    }
    
    if union_count > 0 {
        println!("  >> Processed {} choice unions.", union_count);
    }

    // 5. 构建 Concat 树
    // 关键步骤：在收集 ID 之前，必须 rebuild，因为 union 改变了等价类结构
    egraph.rebuild(); 

    let mut ordered_output_ids: Vec<Id> = Vec::new();
    for output in &out_vars_order {
        if let Some(&id) = vars.get(output) {
            // 关键步骤：使用 find 获取最新的规范 ID
            ordered_output_ids.push(egraph.find(id));
        } else {
             // 如果没找到，可能逻辑有问题，或者被回退策略覆盖
             eprintln!("Warning: Output {} not found in vars", output);
        }
    }

    // 回退策略：如果没写 OUTORDER，尝试用 po_mapping 填充
    if ordered_output_ids.is_empty() && !po_mapping.is_empty() {
         for (_, &id) in &po_mapping {
             ordered_output_ids.push(egraph.find(id));
         }
    }

    // 构建 Concat 链 (保持原逻辑)
    let mut one_out_sig = 0;
    let last_element: Id;

    if ordered_output_ids.is_empty() {
        last_element = id0; 
    } else if ordered_output_ids.len() == 1 {
        one_out_sig = 1;
        last_element = ordered_output_ids[0];
    } else {
        let mut prev_concat = egraph.add(SymbolLang::new(
            "Concat",
            vec![ordered_output_ids[0], ordered_output_ids[1]]
        ));

        for i in 2..ordered_output_ids.len() {
            prev_concat = egraph.add(SymbolLang::new(
                "Concat",
                vec![prev_concat, ordered_output_ids[i]]
            ));
        }
        last_element = prev_concat;
    }

    // 最后再 rebuild 一次，确保新加的 Concat 节点也被规范化
    egraph.rebuild();
    
    // 写入 JSON (保留)
    let json_str: String = serde_json::to_string_pretty(&egraph).unwrap();
    let output_dir = Path::new(file_name).parent().unwrap_or(Path::new(""));
    let output_file = format!(
        "{}.json",
        PathBuf::from(file_name).file_name().unwrap().to_string_lossy()
    );
    let output_path = output_dir.join(output_file);
    let _ = fs::write(output_path, json_str);
    (last_element, input_id, one_out_sig, po_mapping)
}

// 返回值: (Root Id, Input Ids, One Out Sig, 所有变量的 Map)
pub fn process_file_with_anchor_mapping_full(
    file_name: &str,
) -> (egg::Id, Vec<Id>, i32, HashMap<String, Id>) {
    let file = File::open(file_name).expect("Unable to open the eqn file");
    let reader = BufReader::new(file);
    let mut egraph: EGraph<SymbolLang, ()> = EGraph::default();

    // 核心存储
    let mut vars: HashMap<String, Id> = HashMap::new();
    let mut input_id: Vec<Id> = Vec::new();
    
    // 初始化常量
    let id0 = egraph.add(SymbolLang::leaf("0"));
    vars.insert("0".to_string(), id0);
    let id1 = egraph.add(SymbolLang::leaf("1"));
    vars.insert("1".to_string(), id1);

    let lines: Vec<String> = reader.lines().map(|l| l.unwrap()).collect();

    // 1. 第一遍扫描：INORDER / OUTORDER
    let mut output_names: Vec<String> = Vec::new();

    for line in &lines {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() { continue; }

        if line.starts_with("INORDER") {
            let inputs = line.trim_start_matches("INORDER = ").trim().trim_end_matches(';').split_whitespace();
            for input in inputs {
                let id = egraph.add(SymbolLang::leaf(input));
                vars.insert(input.to_string(), id);
                input_id.push(id);
            }
        } else if line.starts_with("OUTORDER") {
            let outputs = line.trim_start_matches("OUTORDER = ").trim().trim_end_matches(';').split_whitespace();
            for output in outputs {
                output_names.push(output.to_string());
            }
        }
    }

    // 2. 解析赋值语句
    for line in &lines {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() 
            || line.starts_with("INORDER") || line.starts_with("OUTORDER") { 
            continue; 
        }
        let (_lhs_name, _root_id) = parse_assignment(line, &mut egraph, &mut vars);
    }

    // 3. 构建 Concat 树 (为了保持与原逻辑一致)
    let mut ordered_output_ids: Vec<Id> = Vec::new();
    for name in &output_names {
        if let Some(&id) = vars.get(name) {
            ordered_output_ids.push(id);
        } else {
             // 可能是直接连到 0 或 1
             eprintln!("Warning: Output {} not found in vars", name);
        }
    }

    let mut one_out_sig = 0;
    let last_element: Id;

    if ordered_output_ids.is_empty() {
        last_element = id0; 
    } else if ordered_output_ids.len() == 1 {
        one_out_sig = 1;
        last_element = ordered_output_ids[0];
    } else {
        let mut prev_concat = egraph.add(SymbolLang::new(
            "Concat",
            vec![ordered_output_ids[0], ordered_output_ids[1]]
        ));
        for i in 2..ordered_output_ids.len() {
            prev_concat = egraph.add(SymbolLang::new(
                "Concat",
                vec![prev_concat, ordered_output_ids[i]]
            ));
        }
        last_element = prev_concat;
    }

    egraph.rebuild();
    
    // 写入 JSON
    let json_str = serde_json::to_string_pretty(&egraph).unwrap();
    let output_dir = Path::new(file_name).parent().unwrap_or(Path::new(""));
    let output_file = format!(
        "{}.json",
        PathBuf::from(file_name).file_name().unwrap().to_string_lossy()
    );
    let output_path = output_dir.join(output_file);
    fs::write(output_path, json_str).expect("Failed to write JSON file");

    // 返回 vars，它包含了所有节点 (PI, PO, Anchors) 的 ID
    (last_element, input_id, one_out_sig, vars)
}
// -----------------------------process eqn full version endin------------------------------------


pub fn preprocess_file_concat(file_name: &str) -> Result<(), io::Error> {
    // Open the file for reading
    let file = File::open(file_name)?;
    let reader = BufReader::new(file);

    // Prepare a string to hold the new contents of the file
    let mut new_contents = String::new();

    // Flags to detect INORDER and OUTORDER sections
    let mut in_inorder_section = false;
    let mut in_outorder_section = false;
    for line in reader.lines() {
        let line = line?;

        // Check if we're entering the INORDER section
        if line.trim().starts_with("INORDER") {
            in_inorder_section = true;
            if line.trim().ends_with(";") {
                // Skip this function if INORDER is one line and ends with ;
                in_inorder_section = false;
                new_contents.push_str(&line);
                new_contents.push('\n');
                continue;
            } else {
                new_contents.push_str(&line.trim());
                new_contents.push(' ');
            }
        // Check if we're entering the OUTORDER section
        } else if line.trim().starts_with("OUTORDER") {
            in_outorder_section = true;
            if line.trim().ends_with(";") {
                // Skip this function if OUTORDER is one line and ends with ;
                in_outorder_section = false;
                new_contents.push_str(&line);
                new_contents.push('\n');
                continue;
            } else {
                new_contents.push_str(&line.trim());
                new_contents.push(' ');
            }
        } else if in_inorder_section || in_outorder_section {
            // Continue appending lines that are part of INORDER or OUTORDER sections
            new_contents.push_str(&line.trim());
            if line.trim().ends_with(";") {
                // End of section, reset flags
                in_inorder_section = false;
                in_outorder_section = false;
                new_contents.push('\n');
            } else {
                new_contents.push(' ');
            }
        } else {
            // Append lines that are not part of INORDER or OUTORDER sections
            new_contents.push_str(&line);
            new_contents.push('\n');
        }
    }

    // Open the same file for writing
    let mut file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(file_name)?;

    // Write the new contents to the file
    file.write_all(new_contents.as_bytes())?;

    Ok(())
}


pub fn preprocess_file_order(file_name: &str) -> Result<(), io::Error> {
    // Open the file for reading
    let file = File::open(file_name)?;
    let reader = BufReader::new(file);

    // Search for the first line starting with "new_"
    let mut variables = Vec::new();
    for line in reader.lines() {
        let line = line?;
        if !line.starts_with("OUTORDER")
            && !line.starts_with("INORDER")
            && !line.starts_with("new_")
            && !line.starts_with("# Equations")
            && !line.starts_with("# Equ")
            && !line.starts_with("# EQU")
        {
            let variable = line.split('=').next().unwrap().trim().to_string();
            variables.push(variable.clone());
            //print varibale
            // println!("variable: {}", variable);
        }
    }

    // Generate new OUTORDER line
    let outorder = variables.join(" ");
    let new_outorder = format!("OUTORDER = {};", outorder.trim_end());

    // Create a temporary file
    let temp_file_name = {
        let path = PathBuf::from(file_name);
        let parent = path.parent().unwrap_or(Path::new(""));
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        parent.join(format!("{}_temp.{}", stem, extension))
    };
    let temp_file = File::create(&temp_file_name)?;
    let mut writer = BufWriter::new(temp_file);

    // Write modified content to the temporary file
    let input_file = File::open(file_name)?;
    let reader = BufReader::new(input_file);

    for line in reader.lines() {
        let line = line?;
        if line.starts_with("OUTORDER") {
            writeln!(writer, "{}", new_outorder)?;
        } else {
            writeln!(writer, "{}", line)?;
        }
    }

    // Flush and close the writer
    writer.flush()?;
    drop(writer);

    // Replace the original file with the temporary file
    fs::rename(&temp_file_name, file_name)?;

    Ok(())
}

// -----------------------------Unused Functions----------------------------------

pub fn process_json_prop_prallel(json_file: &str) -> String {
    let json_str = fs::read_to_string(json_file).expect("Failed to read JSON file");
    let mut data: Value = serde_json::from_str(&json_str).unwrap();

    // 处理 "memo"
    if let Some(classes) = data.get_mut("classes").and_then(Value::as_object_mut) {
        classes.iter_mut().for_each(|(_, class)| {
            if let Some(nodes) = class.get_mut("nodes").and_then(Value::as_array_mut) {
                nodes.par_iter_mut().for_each(process_data);
            }
            if let Some(parents) = class.get_mut("parents").and_then(Value::as_array_mut) {
                parents.par_iter_mut().for_each(process_data);
            }
        });
    }

    if let Some(memo) = data.get_mut("memo").and_then(Value::as_array_mut) {
        memo.par_iter_mut().for_each(process_data);
    }

    // converted the modified data into a json string
    let modified_json_str = serde_json::to_string(&data).unwrap();
    let json_file_path = PathBuf::from(json_file);
    let modified_json_file = json_file_path.with_file_name(format!(
        "modified_{}",
        json_file_path.file_name().unwrap().to_str().unwrap()
    ));
    fs::write(&modified_json_file, modified_json_str).expect("Failed to write modified JSON file");
    modified_json_file.to_str().unwrap().to_owned()
}
