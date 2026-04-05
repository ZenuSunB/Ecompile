use anyhow::Result;
use egg::*;
use nalgebra::{DMatrix, DVector};
use osqp::{CscMatrix, Problem, Settings};
use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::VecDeque;
// 从 e-rewriter 导入
use e_rewriter::utils::language::Prop;

// 表达式path结构体
#[derive(Debug, Clone)]
pub struct ExprPath {
    pub ops: Vec<String>,
    pub fanout_details: Vec<Vec<usize>>,
    pub delay: f64,
    pub pi_name: String,
    pub po_name: String,
}

impl Default for ExprPath {
    fn default() -> Self {
        ExprPath {
            ops: Vec::new(),
            fanout_details: Vec::new(),
            delay: 0.0,
            pi_name: String::new(),
            po_name: String::new(),
        }
    }
}

// 成本模型代理结构体
pub struct CostAgent {
    pub history_data: VecDeque<ExprPath>,
    pub max_history_size: usize,
    pub op_cost_map: HashMap<String, f64>,
    pub op_interaction_map: HashMap<String, f64>,
}

impl Default for CostAgent {
    fn default() -> Self {
        CostAgent {
            op_cost_map: HashMap::from([
                ("*".to_string(), 4.0),
                ("+".to_string(), 3.0),
                ("!".to_string(), 2.0),
                ("apx".to_string(), 0.0),
                ("apx_not".to_string(), 0.0),
                ("PI".to_string(), 1.0),
                ("default".to_string(), 1.0),
            ]),
            op_interaction_map: HashMap::new(),
            history_data: VecDeque::new(),
            max_history_size: 2000,
        }
    }
}

// Memo 类型定义
type CriticalPathMemo = HashMap<Id, Option<(f64, String, Option<Id>)>>;

// --- 辅助函数：将 DMatrix 转换为 OSQP 的 CscMatrix ---
fn to_csc_matrix(mat: &DMatrix<f64>, upper_only: bool) -> CscMatrix {
    let (nrows, ncols) = mat.shape();
    let mut values = Vec::new();
    let mut row_indices = Vec::new();
    let mut col_ptr = Vec::with_capacity(ncols + 1);

    col_ptr.push(0);

    // 列优先遍历
    for j in 0..ncols {
        for i in 0..nrows {
            // 核心修复：如果是 P 矩阵模式，且当前元素在下三角 (i > j)，则跳过
            if upper_only && i > j {
                continue;
            }

            let val = mat[(i, j)];
            if val.abs() > 1e-12 {
                values.push(val);
                row_indices.push(i);
            }
        }
        col_ptr.push(values.len());
    }

    CscMatrix {
        nrows,
        ncols,
        indptr: Cow::from(col_ptr),
        indices: Cow::from(row_indices),
        data: Cow::from(values),
    }
}

impl CostAgent {
    // --- 成本查询方法 ---
    pub fn get_cost_by_name(&self, op_name: &str) -> f64 {
        *self
            .op_cost_map
            .get(op_name)
            .or_else(|| self.op_cost_map.get("default"))
            .unwrap_or(&0.0)
    }
    
    pub fn get_cost_by_node(&self, node: &Prop) -> f64 {
        let key = match node {
            Prop::And(_) => "*",
            Prop::Or(_) => "+",
            Prop::Not(_) => "!",
            Prop::Apx(_) => "apx",
            Prop::Symbol(s) if s.as_str().starts_with("pi") || s.as_str().starts_with("boundary") => "PI",
            _ => "default",
        };
        self.get_cost_by_name(key)
    }

    pub fn calculate_node_delay(&self, node: &Prop, fanout_stats: &[usize]) -> f64 {
        // 1. 确定驱动端类型 (Driver)
        let driver_op = match node {
            Prop::And(_) => "*",
            Prop::Or(_) => "+",
            Prop::Not(_) => "!",
            Prop::Apx(_) => "apx",
            Prop::Symbol(s) if s.as_str().starts_with("pi") || s.as_str().starts_with("boundary") => "PI",
            _ => "default",
        };

        // 2. 获取固有延迟 (Intrinsic)
        if driver_op == "default" {
            return 0.0;
        }

        let intrinsic = self.get_cost_by_name(driver_op);

        // 3. 计算交互负载延迟 (Interaction Load)
        let target_ops = Self::get_target_ops();
        let mut load_delay: f64 = 0.0;

        // 遍历每种接收端类型
        for (i, &count) in fanout_stats.iter().enumerate() {
            if count > 0 {
                let Some(receiver_op) =  target_ops.get(i) else {
                    continue;
                };
                let key = format!("{}:{}", driver_op, receiver_op);
                let k_interaction = *self.op_interaction_map.get(&key).unwrap_or(&0.0);
                load_delay += k_interaction * (count as f64);
            }
        }
        intrinsic + load_delay
    }

    // --- 定义所有支持的算子及其顺序 ---
    pub fn get_target_ops() -> Vec<&'static str> {
        vec!["*", "+", "!", "PI"]
    }
    // 辅助：获取算子对应的索引
    pub fn get_op_index(op: &str) -> Option<usize> {
        Self::get_target_ops().iter().position(|&x| x == op)
    }

    // 将所有节点的成本置反
    pub fn invert_all_costs(&mut self) {
        for value in self.op_cost_map.values_mut() {
            *value = -*value;
        }
    }
    // --- 主流程 ---
    pub fn update_data_from_csv(
        &mut self,
        csv_path: &str,
        egraph: &egg::EGraph<Prop, ()>,
        po_mapping: &HashMap<String, Id>,
    ) -> Result<()> {
        use csv::ReaderBuilder;
        use std::fs::File;

        // [Perf] 阶段 1: 预计算索引
        let (leaf_index, fanout_map) = self.build_graph_indices(egraph);

        let file = File::open(csv_path)?;
        let mut rdr = ReaderBuilder::new().has_headers(true).from_reader(file);

        // 临时向量收集当前 CSV 的新数据
        let mut new_entries = Vec::new();

        for result in rdr.records() {
            let record = result?;
            if record.len() < 4 {
                continue;
            }

            let delay: f64 = record[1].parse().unwrap_or(0.0);
            let pi_name = &record[2];
            let po_name = &record[3];

            if let (Some(&pi_id), Some(&po_id)) = (leaf_index.get(pi_name), po_mapping.get(po_name))
            {
                if let Some((ops, path_ids)) = self.extract_critical_path(egraph, pi_id, po_id) {
                    // 获取详细 Fanout 信息 (用于 Interaction Model)
                    let target_ops_len = Self::get_target_ops().len();
                    let empty_stats = vec![0; target_ops_len];

                    let fanout_details: Vec<Vec<usize>> = path_ids
                        .iter()
                        .map(|id| {
                            fanout_map
                                .get(id)
                                .cloned()
                                .unwrap_or_else(|| empty_stats.clone())
                        })
                        .collect();

                    new_entries.push(ExprPath {
                        ops,
                        fanout_details,
                        delay,
                        pi_name: pi_name.to_string(),
                        po_name: po_name.to_string(),
                    });
                }
            }
        }

        // A. 将新数据追加到队列尾部
        self.history_data.extend(new_entries);

        // B. 检查是否超限，如果超限，从头部移除旧数据 (Pop Front)
        while self.history_data.len() > self.max_history_size {
            self.history_data.pop_front();
        }

        println!(
            "  >> [CostAgent] History Updated. Current Size: {} (Max: {})",
            self.history_data.len(),
            self.max_history_size
        );

        Ok(())
    }

    pub fn update_cost_model(&mut self) {
        let history_len = self.history_data.len();
        if history_len == 0 {
            return;
        }

        // 从统一接口获取op列表
        let ops_list = Self::get_target_ops();

        let num_ops = ops_list.len();
        let op_indices: HashMap<&str, usize> = ops_list
            .iter()
            .enumerate()
            .map(|(i, &op)| (op, i))
            .collect();

        // 列数 = Intrinsic(N) + Interaction(N*N)
        let num_cols = num_ops + (num_ops * num_ops);

        let mut a_data = Vec::with_capacity(history_len * num_cols);
        let mut b_data = Vec::with_capacity(history_len);

        for entry in &self.history_data {
            b_data.push(entry.delay);
            let mut row = vec![0.0; num_cols];

            // 遍历路径上的每一个节点
            for (i, op) in entry.ops.iter().enumerate() {
                if let Some(&driver_idx) = op_indices.get(op.as_str()) {
                    // 1. 填充 Intrinsic (固有延迟)
                    // 对应前 num_ops 列
                    row[driver_idx] += 1.0;

                    // 2. 填充 Interaction (交互负载)
                    if let Some(details) = entry.fanout_details.get(i) {
                        for (receiver_idx, &count) in details.iter().enumerate() {
                            if count > 0 {
                                let col_idx = num_ops + (driver_idx * num_ops) + receiver_idx;
                                row[col_idx] += count as f64;
                            }
                        }
                    }
                }
            }
            a_data.extend(row);
        }

        // --- 求解部分 (保持不变，使用 Ridge Regression) ---
        let a_mat = DMatrix::from_row_slice(history_len, num_cols, &a_data);
        let b_vec = DVector::from_column_slice(&b_data);
        let lambda = 0.5;
        let ata = a_mat.transpose() * &a_mat;
        let reg_matrix = DMatrix::identity(num_cols, num_cols) * lambda;
        let results = (ata + reg_matrix)
            .cholesky()
            .map(|c| c.solve(&(a_mat.transpose() * &b_vec)));

        // --- 结果解析与存储 ---
        match results {
            Some(x) => {
                println!("  >> [CostAgent] Interaction Model Solved.");

                // --- 2. 打印固有成本 (Intrinsic) ---
                println!("\n   === Intrinsic Costs (Gate Self-Delay) ===");
                println!("   {:<4} | {:<10}", "Op", "Cost");
                println!("   {:-<4}-|-{:-<10}", "", "");

                for (i, op) in ops_list.iter().enumerate() {
                    let val = x[i].max(0.1); // 非负截断
                    self.op_cost_map.insert(op.to_string(), val);
                    println!("   {:<4} | {:<10.4}", op, val);
                }

                // --- 3. 打印交互矩阵 (Interaction Matrix) ---
                println!("\n   === Interaction Matrix (Driver -> Receiver Load Coeff) ===");

                // 3.1 表头
                print!("   {:<6} |", "Dr\\Rc");
                for op in &ops_list {
                    print!(" {:^8} |", op);
                }
                println!();

                // 3.2 分隔线
                print!("   {:-<6}-+", "");
                for _ in &ops_list {
                    print!("{:-<10}+", "");
                }
                println!();

                // 3.3 数据行
                for driver_i in 0..num_ops {
                    let d_name = ops_list[driver_i];
                    print!("   {:<6} |", d_name);

                    for receiver_i in 0..num_ops {
                        let r_name = ops_list[receiver_i];

                        let col_idx = num_ops + (driver_i * num_ops) + receiver_i;
                        let val = x[col_idx].max(0.0); // 非负截断

                        let key = format!("{}:{}", d_name, r_name);
                        self.op_interaction_map.insert(key, val);

                        if val < 0.0001 {
                            print!(" {:^8} |", ".");
                        } else {
                            print!(" {:^8.4} |", val);
                        }
                    }
                    println!();
                }
                println!();

                // --- 4. 计算并打印拟合误差 (RMSE) ---
                // 我们手动计算预测值，而不是用矩阵乘法，这样更直观且容易处理非负约束带来的偏差
                let mut sum_sq_error = 0.0;
                let mut sum_delay = 0.0;

                for entry in &self.history_data {
                    // 使用刚训练好的参数进行预测
                    // 预测逻辑必须和 calculate_node_delay 完全一致
                    let mut predicted = 0.0;

                    for (i, op) in entry.ops.iter().enumerate() {
                        // 1. Intrinsic
                        predicted += self.get_cost_by_name(op);

                        // 2. Interaction
                        if let Some(details) = entry.fanout_details.get(i) {
                            // details 对应 [count_*, count_+, count_!, count_PI]
                            // 需要和 ops_list 对应
                            for (receiver_idx, &count) in details.iter().enumerate() {
                                if count > 0 {
                                    let r_name = ops_list[receiver_idx];
                                    let key = format!("{}:{}", op, r_name);
                                    let k = self.op_interaction_map.get(&key).unwrap_or(&0.0);
                                    predicted += k * (count as f64);
                                }
                            }
                        }
                    }

                    let diff = predicted - entry.delay;
                    sum_sq_error += diff * diff;
                    sum_delay += entry.delay;
                }

                let mse = sum_sq_error / (history_len as f64);
                let rmse = mse.sqrt();
                let avg_delay = sum_delay / (history_len as f64);
                let relative_error = if avg_delay != 0.0 {
                    (rmse / avg_delay) * 100.0
                } else {
                    0.0
                };
                println!("   ------------------------------------------");
                println!("   [评估] 均方根误差 (RMSE): {:.4}", rmse);
                println!("   [评估] 平均相对误差:      {:.2}%", relative_error);
                println!("   ------------------------------------------");
            }
            None => println!(">> [CostAgent] Solver Failed (Matrix might be singular)."),
        }
    }

    pub fn update_cost_model_v2(&mut self) {
        let history_len = self.history_data.len();
        if history_len == 0 {
            return;
        }

        // --- 1. 数据准备 ---
        let ops_list = Self::get_target_ops();
        let num_ops = ops_list.len();
        let op_indices: HashMap<&str, usize> = ops_list
            .iter()
            .enumerate()
            .map(|(i, &op)| (op, i))
            .collect();

        let num_cols = num_ops + (num_ops * num_ops);
        let mut a_data = Vec::with_capacity(history_len * num_cols);
        let mut b_data = Vec::with_capacity(history_len);

        for entry in &self.history_data {
            b_data.push(entry.delay);
            let mut row = vec![0.0; num_cols];
            for (i, op) in entry.ops.iter().enumerate() {
                if let Some(&driver_idx) = op_indices.get(op.as_str()) {
                    row[driver_idx] += 1.0;
                    if let Some(details) = entry.fanout_details.get(i) {
                        for (receiver_idx, &count) in details.iter().enumerate() {
                            if count > 0 {
                                let col_idx = num_ops + (driver_idx * num_ops) + receiver_idx;
                                row[col_idx] += count as f64;
                            }
                        }
                    }
                }
            }
            a_data.extend(row);
        }

        let a_mat = DMatrix::from_row_slice(history_len, num_cols, &a_data);
        let b_vec = DVector::from_column_slice(&b_data);

        // --- 2. 构建 QP 矩阵 ---
        let lambda = 0.01;
        let ata = a_mat.transpose() * &a_mat;
        let atb = a_mat.transpose() * &b_vec;

        let identity = DMatrix::identity(num_cols, num_cols);
        let p_dense = 2.0 * (ata + identity * lambda);
        // P 矩阵必须是上三角 (true)
        let p_csc = to_csc_matrix(&p_dense, true);
        let q_vec: Vec<f64> = (-2.0 * atb).as_slice().to_vec();
        let a_cons_dense = DMatrix::identity(num_cols, num_cols);

        // 约束矩阵 A 必须是完整的 (false)，虽然这里是单位矩阵上下三角一样，但通用逻辑是 false
        let a_cons_csc = to_csc_matrix(&a_cons_dense, false);

        // 设置约束
        let mut l_vec = vec![0.0; num_cols];
        for i in 0..num_ops {
            l_vec[i] = 1.0;
        }
        let mut u_vec = vec![f64::INFINITY; num_cols];
        for i in num_ops..num_cols {
            u_vec[i] = 0.0;
        }

        // --- 3. 配置与求解 ---
        let settings = Settings::default()
            .verbose(false)
            .alpha(1.0)
            .eps_abs(1e-5)
            .eps_rel(1e-5);

        let mut prob = Problem::new(p_csc, &q_vec, a_cons_csc, &l_vec, &u_vec, &settings)
            .expect("Failed to setup OSQP problem");

        let result = prob.solve();

        // --- 4. 结果解析与打印 ---
        match result.x() {
            Some(x_solution) => {
                // --- 4.1 打印固有成本 (Intrinsic) ---
                println!("   === Intrinsic Costs (NNLS Optimized) ===");
                println!("   {:<4} | {:<10}", "Op", "Cost");
                println!("   {:-<4}-|-{:-<10}", "", "");
                for (i, op) in ops_list.iter().enumerate() {
                    let val = x_solution[i];
                    self.op_cost_map.insert(op.to_string(), val);
                    println!("   {:<4} | {:<10.4}", op, val);
                }
                // --- 4.2 打印交互矩阵 (Interaction Matrix) ---
                println!("\n   === Interaction Matrix (Driver -> Receiver) ===");
                // 表头
                print!("   {:<6} |", "Dr\\Rc");
                for op in &ops_list {
                    print!(" {:^8} |", op);
                }
                println!();
                // 分隔线
                print!("   {:-<6}-+", "");
                for _ in &ops_list {
                    print!("{:-<10}+", "");
                }
                println!();
                // 数据行
                for driver_i in 0..num_ops {
                    let d_name = ops_list[driver_i];
                    print!("   {:<6} |", d_name);
                    for receiver_i in 0..num_ops {
                        let r_name = ops_list[receiver_i];
                        // 计算对应的列索引: Intrinsic偏移量 + (行号 * 列数) + 列号
                        let col_idx = num_ops + (driver_i * num_ops) + receiver_i;
                        let val = x_solution[col_idx];
                        let key = format!("{}:{}", d_name, r_name);
                        self.op_interaction_map.insert(key, val);
                        if val < 0.0001 {
                            print!(" {:^8} |", ".");
                        } else {
                            print!(" {:^8.4} |", val);
                        }
                    }
                    println!();
                }
                println!();
                // --- 4.3 计算并打印拟合误差 (RMSE & Relative Error) ---
                let mut sum_sq_error = 0.0;
                let mut sum_delay = 0.0;
                for entry in &self.history_data {
                    // 使用刚训练好的参数进行预测
                    let mut predicted = 0.0;
                    for (i, op) in entry.ops.iter().enumerate() {
                        // 1. Intrinsic
                        predicted += self.get_cost_by_name(op);

                        // 2. Interaction
                        if let Some(details) = entry.fanout_details.get(i) {
                            for (receiver_idx, &count) in details.iter().enumerate() {
                                if count > 0 {
                                    let r_name = ops_list[receiver_idx];
                                    let key = format!("{}:{}", op, r_name);
                                    if let Some(&k) = self.op_interaction_map.get(&key) {
                                        predicted += k * (count as f64);
                                    }
                                }
                            }
                        }
                    }
                    let diff = predicted - entry.delay;
                    sum_sq_error += diff * diff;
                    sum_delay += entry.delay;
                }
                let mse = sum_sq_error / (history_len as f64);
                let rmse = mse.sqrt();
                let avg_delay = if history_len > 0 {
                    sum_delay / (history_len as f64)
                } else {
                    0.0
                };
                let relative_error = if avg_delay > 1e-6 {
                    (rmse / avg_delay) * 100.0
                } else {
                    0.0
                };
                println!("   ------------------------------------------");
                println!("   [评估] 均方根误差 (RMSE): {:.4}", rmse);
                println!("   [评估] 平均相对误差:      {:.2}%", relative_error);
                println!("   ------------------------------------------");
            }
            None => println!(">> [CostAgent] OSQP Solver Failed (Infeasible or Error)."),
        }
    }

    pub fn clear(&mut self) {
        self.history_data.clear();
    }

    // --- 辅助方法 ---
    fn build_graph_indices(
        &self,
        egraph: &egg::EGraph<Prop, ()>,
    ) -> (HashMap<String, Id>, HashMap<Id, Vec<usize>>) {
        let mut leaf_index = HashMap::new();
        // 假设我们只关心这 4 种接收端类型
        let num_types = 4;
        let mut fanout_map: HashMap<Id, Vec<usize>> = HashMap::new();

        for class in egraph.classes() {
            for node in &class.nodes {
                // 获取当前节点(作为父节点/接收端)的类型索引
                let parent_op = match node {
                    Prop::And(_) => "*",
                    Prop::Or(_) => "+",
                    Prop::Not(_) => "!",
                    Prop::Apx(_) => "apx",
                    Prop::Symbol(s) if s.as_str().starts_with("pi") || s.as_str().starts_with("boundary") => "PI",
                    _ => "default",
                };

                if let Some(type_idx) = Self::get_op_index(parent_op) {
                    // 遍历它引用的子节点(作为驱动端)
                    for &child_id in node.children() {
                        // 给子节点的 Fanout 统计信息中，对应的 parent_type + 1
                        let stats = fanout_map.entry(child_id).or_insert(vec![0; num_types]);
                        stats[type_idx] += 1;
                    }
                }
                if node.children().is_empty() {
                    match node {
                        Prop::Symbol(sym) => {
                            leaf_index.insert(sym.to_string(), class.id);
                        }
                        // 处理常量 true/false 或其他无子节点的类型
                        _ => {
                            leaf_index.insert(node.to_string(), class.id);
                        }
                    }
                }
            }
        }
        (leaf_index, fanout_map)
    }

    fn extract_critical_path(
        &self,
        egraph: &egg::EGraph<Prop, ()>,
        target_pi: Id,
        root_po: Id,
    ) -> Option<(Vec<String>, Vec<Id>)> {
        let mut memo: CriticalPathMemo = HashMap::new();

        // 1. DFS 计算
        // 注意：dfs_critical_path 内部虽然可能会调用 find，但在无 union 情况下 find(id) = id，开销极小
        self.dfs_critical_path(egraph, root_po, target_pi, &mut memo)?;

        // 2. 回溯路径 (Zero-Overhead)
        let mut ops = Vec::new();
        let mut path_ids = Vec::new();
        let mut current = root_po; // 直接使用原始 ID

        loop {
            path_ids.push(current);
            // 直接查表，不进行 find()，也不做环检测
            match memo.get(&current) {
                Some(Some((_, op_name, next_child_opt))) => {
                    ops.push(op_name.clone());
                    match next_child_opt {
                        Some(child_id) => {
                            current = *child_id;
                        }
                        None => break,
                    }
                }
                _ => return None,
            }
        }

        Some((ops, path_ids))
    }

    fn dfs_critical_path(
        &self,
        egraph: &egg::EGraph<Prop, ()>,
        current: Id,
        target: Id,
        memo: &mut CriticalPathMemo,
    ) -> Option<(f64, String, Option<Id>)> {
        // 规范化 ID (Canonical Id)
        let current = egraph.find(current);

        if let Some(res) = memo.get(&current) {
            return res.clone();
        }

        // Base Case: 到达目标
        if current == egraph.find(target) {
            let res = Some((0.0, "PI".to_string(), None));
            memo.insert(current, res.clone());
            return res;
        }

        let class = &egraph[current];

        // 剪枝：如果是叶子节点但不是目标，则是死路
        if class.nodes.iter().all(|n| n.children().is_empty()) {
            memo.insert(current, None);
            return None;
        }

        let mut best_result: Option<(f64, String, Option<Id>)> = None;

        for node in &class.nodes {
            let node_cost = self.get_cost_by_node(node);
            for &child in node.children() {
                if let Some((child_depth, _, _)) =
                    self.dfs_critical_path(egraph, child, target, memo)
                {
                    let total_depth = child_depth + node_cost;

                    let is_better = match &best_result {
                        None => true,
                        Some((best_d, _, _)) => total_depth > *best_d,
                    };

                    if is_better {
                        // [Perf Optimize] 延迟到这里才进行字符串分配
                        let op_name = node.to_string();
                        best_result = Some((total_depth, op_name, Some(child)));
                    }
                }
            }
        }

        memo.insert(current, best_result.clone());
        best_result
    }

    // 计算带详细负载的延迟
    pub fn calculate_detailed_delay(
        &self,
        driver_op: &str,
        fanout_counts: &[usize], // 顺序对应 [*, +, !, PI]
    ) -> f64 {
        let intrinsic = self.get_cost_by_name(driver_op);

        let target_ops = Self::get_target_ops();
        let mut load_delay = 0.0;

        for (i, &count) in fanout_counts.iter().enumerate() {
            if count > 0 {
                let receiver_op = target_ops[i];
                let key = format!("{}:{}", driver_op, receiver_op);
                let k = self.op_interaction_map.get(&key).copied().unwrap_or(0.0);
                load_delay += k * (count as f64);
            }
        }
        intrinsic + load_delay
    }

    pub fn print_history_data(&self) {
        println!("--- CostAgent History Data ---");
        for (i, entry) in self.history_data.iter().enumerate() {
            // 打印每个path的信息，包括pi、anchor（po）、delay、表达式delay
            // 计算表达式delay
            let mut expr_delay = 0.0;
            for (j, op) in entry.ops.iter().enumerate() {
                let fanout_stats = &entry.fanout_details[j];
                let node_delay = self.calculate_detailed_delay(op, fanout_stats);
                expr_delay += node_delay;
            }
            println!(
                "Path #{}, PI: {}, Anchor: {}, Expression Delay: {:.4}, Real Delay: {:.4}",
                i + 1,
                entry.pi_name,
                entry.po_name,
                expr_delay,
                entry.delay
            );
        }
        println!("------------------------------");
    }
}
