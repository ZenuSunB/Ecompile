use super::*;
use colored::*;
use rand::prelude::*;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Ordering;
use std::collections::VecDeque; // [新增] 需要用到双端队列
use std::sync::Arc;

// ==========================================
// 1. 配置参数结构体 (Configuration) - [保持不变]
// ==========================================
#[derive(Clone, Debug)]
pub struct SAParams {
    pub initial_temp: f64,
    pub cooling_rate: f64,
    pub total_iters: usize,
    pub num_samples: usize,
    pub random_prob: f64,
}

impl Default for SAParams {
    fn default() -> Self {
        Self {
            initial_temp: 50.0,
            cooling_rate: 0.995,
            total_iters: 0,
            num_samples: 1,
            random_prob: 0.0,
        }
    }
}

// ==========================================
// 2. 紧凑型成本模型 (Compact Cost Model) - [保持不变]
// ==========================================
#[derive(Clone)]
pub struct CompactCostModel {
    op_to_id: FxHashMap<String, usize>,
    intrinsic_costs: Vec<f64>,
    interaction_matrix: Vec<f64>,
    num_ops: usize,
}

impl CompactCostModel {
    pub fn new(
        op_cost_map: &HashMap<String, f64>,
        op_interaction_map: &HashMap<String, f64>,
    ) -> Self {
        let mut op_to_id = FxHashMap::default();
        let mut ops_vec = Vec::new();

        // 1. [关键] 强制使用 get_target_ops 定义前几个 ID
        let standard_ops = vec!["*", "+", "!", "PI"]; // 或者调用 CostAgent::get_target_ops() 如果能引用的到

        for op in standard_ops {
            op_to_id.insert(op.to_string(), ops_vec.len());
            ops_vec.push(op.to_string());
        }

        // 2. [关键] 强制加入 "ZERO_COST" 作为一个固定的 ID
        if !op_to_id.contains_key("ZERO_COST") {
            op_to_id.insert("ZERO_COST".to_string(), ops_vec.len());
            ops_vec.push("ZERO_COST".to_string());
        }

        // 3. 构建数组
        let num_ops = ops_vec.len();
        let mut intrinsic_costs = vec![0.0; num_ops];
        let mut interaction_matrix = vec![0.0; num_ops * num_ops];

        // 4. 填值
        for (op, &cost) in op_cost_map {
            if let Some(&id) = op_to_id.get(op) {
                intrinsic_costs[id] = cost;
            }
        }

        // 显式保证 ZERO_COST 为 0 (虽然初始化就是0，但为了显式逻辑)
        if let Some(&id) = op_to_id.get("ZERO_COST") {
            intrinsic_costs[id] = 0.0;
        }

        for (key, &cost) in op_interaction_map {
            let parts: Vec<&str> = key.split(':').collect();
            if parts.len() == 2 {
                if let (Some(&d_id), Some(&r_id)) = (op_to_id.get(parts[0]), op_to_id.get(parts[1]))
                {
                    interaction_matrix[d_id * num_ops + r_id] = cost;
                }
            }
        }

        Self {
            op_to_id,
            intrinsic_costs,
            interaction_matrix,
            num_ops,
        }
    }

    #[inline(always)]
    pub fn get_op_id(&self, op_name: &str) -> Option<usize> {
        self.op_to_id.get(op_name).copied()
    }

    #[inline(always)]
    pub fn get_intrinsic(&self, op_id: usize) -> f64 {
        if op_id < self.intrinsic_costs.len() {
            self.intrinsic_costs[op_id]
        } else {
            0.0
        }
    }

    #[inline(always)]
    pub fn get_interaction(&self, driver_id: usize, receiver_id: usize) -> f64 {
        let idx = driver_id * self.num_ops + receiver_id;
        if idx < self.interaction_matrix.len() {
            self.interaction_matrix[idx]
        } else {
            0.0
        }
    }

    // 获取固有延迟
    #[inline(always)]
    pub fn get_intrinsic_smart(&self, raw_op: &str) -> f64 {
        let norm_op = normalize_op_for_sa(raw_op);

        if norm_op == "ZERO_COST" {
            return 0.0;
        }

        // 尝试直接查找
        if let Some(&id) = self.op_to_id.get(&norm_op) {
            return self.intrinsic_costs[id];
        }
        0.0
    }
    // 获取 Op ID (用于 Interaction Matrix)
    pub fn get_op_id_smart(&self, raw_op: &str) -> usize {
        let norm_op = normalize_op_for_sa(raw_op);
        if let Some(&id) = self.op_to_id.get(&norm_op) {
            return id;
        }
        self.op_to_id.get("*").copied().unwrap_or(0)
    }
}

// ==========================================
// 3. 动态交互状态 (Interactive State)
// ==========================================
#[derive(Clone)]
pub struct InteractiveState {
    pub selections: FxHashMap<ClassId, NodeId>,
    pub op_ids: FxHashMap<ClassId, usize>,
    pub cached_delays: FxHashMap<ClassId, f64>,
    pub topo_order: Vec<ClassId>, // 保留用于随机采样
    pub driver_loads: FxHashMap<ClassId, f64>,
    pub parent_map: FxHashMap<ClassId, Vec<ClassId>>,
    pub critical_path: Vec<ClassId>,
}

impl InteractiveState {
    pub fn new_from_dag(
        egraph: &egraph_serialize::EGraph,
        model: &CompactCostModel,
        initial_selections: &FxHashMap<ClassId, NodeId>,
        roots: &[ClassId],
    ) -> Self {
        let mut selections = initial_selections.clone();
        let mut op_ids = FxHashMap::default();

        for class in egraph.classes().values() {
            let node_id = selections
                .entry(class.id.clone())
                .or_insert_with(|| class.nodes.first().unwrap().clone());

            if let Some(node_data) = egraph.nodes.get(node_id) {
                let op_id = model.get_op_id_smart(&node_data.op);
                op_ids.insert(class.id.clone(), op_id);
            } else {
                op_ids.insert(class.id.clone(), 0);
            }
        }

        // 依然计算一个初始的拓扑序，用于 Random Sampling
        let mut topo_order = Vec::with_capacity(egraph.classes().len());
        let mut visited = FxHashSet::default();
        let mut on_stack = FxHashSet::default();

        for class in egraph.classes().values() {
            Self::topo_dfs(
                egraph,
                &class.id,
                &mut visited,
                &mut on_stack,
                &mut topo_order,
            );
        }

        // 构建完整的静态反向依赖图 (Parent Map)
        let mut parent_map: FxHashMap<ClassId, Vec<ClassId>> = FxHashMap::default();
        for class in egraph.classes().values() {
            for node_id in &class.nodes {
                if let Some(node) = egraph.nodes.get(node_id) {
                    for child_id in &node.children {
                        if let Some(child_node) = egraph.nodes.get(child_id) {
                            let child_cid = &child_node.eclass;
                            let parents = parent_map.entry(child_cid.clone()).or_default();
                            if !parents.contains(&class.id) {
                                parents.push(class.id.clone());
                            }
                        }
                    }
                }
            }
        }

        let driver_loads = Self::compute_initial_loads(egraph, &selections, model, roots);

        Self {
            selections,
            op_ids,
            cached_delays: FxHashMap::default(),
            topo_order,
            driver_loads,
            parent_map,
            critical_path: Vec::new(),
        }
    }

    pub fn compute_initial_loads(
        egraph: &egraph_serialize::EGraph,
        selections: &FxHashMap<ClassId, NodeId>,
        model: &CompactCostModel,
        roots: &[ClassId],
    ) -> FxHashMap<ClassId, f64> {
        // TODO 有bug

        // --- 1. 活跃性分析 (Liveness Analysis) ---
        let mut active_classes = FxHashSet::default();
        let mut queue = VecDeque::new();

        for root in roots {
            if selections.contains_key(root) {
                if active_classes.insert(root.clone()) {
                    queue.push_back(root.clone());
                }
            }
        }

        while let Some(cid) = queue.pop_front() {
            if let Some(node_id) = selections.get(&cid) {
                if let Some(node) = egraph.nodes.get(node_id) {
                    for child_id in &node.children {
                        if let Some(child_node) = egraph.nodes.get(child_id) {
                            if active_classes.insert(child_node.eclass.clone()) {
                                queue.push_back(child_node.eclass.clone());
                            }
                        }
                    }
                }
            }
        }

        // --- 2. 计算负载 (只针对活跃 Parent) ---
        let mut loads = FxHashMap::default();

        for (cid, chosen_node_id) in selections {
            if !active_classes.contains(cid) {
                continue;
            }
            if let Some(chosen_node) = egraph.nodes.get(chosen_node_id) {
                // concat 节点不计算负载
                if chosen_node.op == "&" {
                    continue;
                }
                let chosen_node_op_id = model.get_op_id_smart(&chosen_node.op);
                for child_id in &chosen_node.children {
                    if let Some(child_node) = egraph.nodes.get(child_id) {
                        let child_cid = &child_node.eclass;
                        if let Some(chosen_node_id_in_child_class) = selections.get(child_cid) {
                            if let Some(chosen_node_in_child_class) =
                                egraph.nodes.get(chosen_node_id_in_child_class)
                            {
                                let chosen_child_node_op_id =
                                    model.get_op_id_smart(&chosen_node_in_child_class.op);
                                let cost = model
                                    .get_interaction(chosen_child_node_op_id, chosen_node_op_id);
                                *loads.entry(child_cid.clone()).or_insert(0.0) += cost;
                            }
                        }
                    }
                }
            }
        }
        loads
    }

    fn topo_dfs(
        egraph: &egraph_serialize::EGraph,
        current: &ClassId,
        visited: &mut FxHashSet<ClassId>,
        on_stack: &mut FxHashSet<ClassId>,
        order: &mut Vec<ClassId>,
    ) {
        if visited.contains(current) {
            return;
        }
        visited.insert(current.clone());
        on_stack.insert(current.clone());

        if let Some(class) = egraph.classes().get(current) {
            for node_id in &class.nodes {
                if let Some(node_data) = egraph.nodes.get(node_id) {
                    for child_id in &node_data.children {
                        if let Some(child_node) = egraph.nodes.get(child_id) {
                            Self::topo_dfs(egraph, &child_node.eclass, visited, on_stack, order);
                        }
                    }
                }
            }
        }
        on_stack.remove(current);
        order.push(current.clone());
    }

    // [保留] 初始时全量计算一次延迟，确保基准正确
    // pub fn recompute_all_delays(
    //     &mut self,
    //     egraph: &egraph_serialize::EGraph,
    //     model: &CompactCostModel,
    // ) {
    //     self.cached_delays.clear();
    //     // 初始仍然可以用拓扑序算一次，因为初始肯定是 DAG
    //     for cid in &self.topo_order {
    //         let delay = self.compute_single_delay_val(cid, egraph, model);
    //         self.cached_delays.insert(cid.clone(), delay);
    //     }
    // }

    // [修改] 鲁棒的延迟重计算：迭代松弛法
    pub fn recompute_all_delays(
        &mut self,
        egraph: &egraph_serialize::EGraph,
        model: &CompactCostModel,
    ) {
        // [优化1] 热启动：不要清零 cached_delays！
        // 只有那些从未计算过的节点（新出现的 Class）才需要初始化为 0.0
        for cid in self.selections.keys() {
            self.cached_delays.entry(cid.clone()).or_insert(0.0);
        }

        // 2. 准备迭代列表 (这部分保持不变，利用拓扑序加速)
        let mut update_order: Vec<ClassId> = Vec::with_capacity(self.selections.len());
        let mut covered = FxHashSet::default();

        for cid in &self.topo_order {
            if self.selections.contains_key(cid) {
                update_order.push(cid.clone());
                covered.insert(cid.clone());
            }
        }
        for cid in self.selections.keys() {
            if !covered.contains(cid) {
                update_order.push(cid.clone());
            }
        }

        // [优化2] 强限制迭代次数
        // 如果 50 轮还没收敛，通常说明有环，或者路径极长。
        // 此时数值已经很大了，足够 SA 做出决策，不需要跑完 N 轮。
        let max_iters = 50;

        for _iter in 0..max_iters {
            let mut changed = false;

            // 记录最大变化幅度，用于更精细的收敛判断
            let mut max_diff = 0.0;

            for cid in &update_order {
                let new_delay = self.compute_single_delay_val(cid, egraph, model);

                // 获取旧值（由于上面做了初始化，这里一定有值）
                let old_delay = *self.cached_delays.get(cid).unwrap();

                // [关键] 只有变化超过阈值才更新
                let diff = (new_delay - old_delay).abs();
                if diff > 1e-5 {
                    self.cached_delays.insert(cid.clone(), new_delay);
                    changed = true;
                    if diff > max_diff {
                        max_diff = diff;
                    }
                }
            }

            if !changed {
                break;
            }
        }
    }

    // 核心：Worklist 驱动的增量延迟更新
    pub fn update_delays_worklist(
        &mut self,
        egraph: &egraph_serialize::EGraph,
        model: &CompactCostModel,
        seeds: Vec<ClassId>,
    ) {
        let mut queue: VecDeque<ClassId> = VecDeque::from(seeds);
        let mut in_queue: FxHashSet<ClassId> = queue.iter().cloned().collect();

        while let Some(cid) = queue.pop_front() {
            in_queue.remove(&cid);

            // 1. 获取旧值
            let old_delay = *self.cached_delays.get(&cid).unwrap_or(&0.0);

            // 2. 计算新值
            let new_delay = self.compute_single_delay_val(&cid, egraph, model);

            // 3. 如果变化显著，更新缓存并传播给父节点
            if (new_delay - old_delay).abs() > 1e-6 {
                self.cached_delays.insert(cid.clone(), new_delay);

                // 查找所有可能使用当前 Class 的父节点
                if let Some(parents) = self.parent_map.get(&cid) {
                    for parent_cid in parents {
                        // 只有当父节点 *当前选中* 的 Node 确实使用了 cid 时，才加入队列
                        if self.is_using_child(egraph, parent_cid, &cid) {
                            if in_queue.insert(parent_cid.clone()) {
                                queue.push_back(parent_cid.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    // [辅助] 计算单个节点的延迟（纯计算，不修改状态）
    #[inline(always)]
    fn compute_single_delay_val(
        &self,
        cid: &ClassId,
        egraph: &egraph_serialize::EGraph,
        model: &CompactCostModel,
    ) -> f64 {
        let node_id = &self.selections[cid];
        let node_data = egraph.nodes.get(node_id).expect("Node lookup failed");

        let mut max_child_arrival = 0.0;
        for child_id in &node_data.children {
            let child_node = egraph.nodes.get(child_id).expect("Child lookup failed");
            let child_cid = &child_node.eclass;
            let child_delay = *self.cached_delays.get(child_cid).unwrap_or(&0.0);
            if child_delay > max_child_arrival {
                max_child_arrival = child_delay;
            }
        }

        let intrinsic = model.get_intrinsic_smart(&node_data.op);
        let load_delay = *self.driver_loads.get(cid).unwrap_or(&0.0);

        max_child_arrival + intrinsic + load_delay
    }

    // [辅助] 检查 parent 当前选中的节点是否真的依赖 child_cid
    fn is_using_child(
        &self,
        egraph: &egraph_serialize::EGraph,
        parent_cid: &ClassId,
        child_cid: &ClassId,
    ) -> bool {
        if let Some(selected_node_id) = self.selections.get(parent_cid) {
            if let Some(node) = egraph.nodes.get(selected_node_id) {
                for ch_id in &node.children {
                    if let Some(ch_node) = egraph.nodes.get(ch_id) {
                        if &ch_node.eclass == child_cid {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    pub fn causes_cycle(
        &self,
        egraph: &egraph_serialize::EGraph,
        target_cid: &ClassId,
        new_node_id: &NodeId,
    ) -> bool {
        let node_data = egraph.nodes.get(new_node_id).expect("Node lookup failed");
        if node_data.children.is_empty() {
            return false;
        }

        let mut stack = Vec::new();
        let mut visited = FxHashSet::default();

        for child_id in &node_data.children {
            if let Some(child_node) = egraph.nodes.get(child_id) {
                stack.push(child_node.eclass.clone());
            }
        }

        while let Some(current_cid) = stack.pop() {
            if &current_cid == target_cid {
                return true;
            }

            if !visited.insert(current_cid.clone()) {
                continue;
            }

            if let Some(selected_node_id) = self.selections.get(&current_cid) {
                if let Some(selected_node) = egraph.nodes.get(selected_node_id) {
                    for child_id in &selected_node.children {
                        if let Some(child_node) = egraph.nodes.get(child_id) {
                            stack.push(child_node.eclass.clone());
                        }
                    }
                }
            }
        }
        false
    }
}

fn normalize_op_for_sa(op: &str) -> String {
    match op {
        // 1. 标准逻辑门映射
        "*" => "*".to_string(),
        "+" => "+".to_string(),
        "!" => "!".to_string(),
        // 2. 输入端口 (PI) 映射
        s if s.starts_with("pi") || s.starts_with("boundary") => "PI".to_string(),
        // 3. 零成本节点映射
        "0" | "1" | "true" | "false" => "ZERO_COST".to_string(),
        other => other.to_string(),
    }
}

// ==========================================
// 4. 核心算法: 交互式模拟退火提取器 - [修改 extract]
// ==========================================
pub struct FastestInteractionSA {
    pub params: SAParams,
    pub model: Arc<CompactCostModel>,
}

impl FastestInteractionSA {
    pub fn new(
        params: SAParams,
        op_cost_map: &HashMap<String, f64>,
        op_interaction_map: &HashMap<String, f64>,
    ) -> Self {
        let model = Arc::new(CompactCostModel::new(op_cost_map, op_interaction_map));
        Self { params, model }
    }

    pub fn extract(
        &self,
        egraph: &egraph_serialize::EGraph,
        roots: &[ClassId],
    ) -> ExtractionResult {
        let model = Arc::clone(&self.model);
        let egraph_arc = Arc::new(egraph.clone());
        let roots_vec = roots.to_vec();

        let valid_initial_selections = Self::find_valid_initial_dag(egraph, &model);

        for root in roots {
            if !valid_initial_selections.contains_key(root) {
                panic!("Fatal: Root {:?} cannot be extracted.", root);
            }
        }

        let initial_selections_arc = Arc::new(valid_initial_selections);

        let candidates: Vec<(f64, ExtractionResult)> = (0..self.params.num_samples)
            .into_par_iter()
            .map(|sample_idx| {
                let mut rng = thread_rng();
                let mut state = InteractiveState::new_from_dag(
                    &egraph_arc,
                    &model,
                    &initial_selections_arc,
                    &roots,
                );
                let mut imp_accepted_moves = 0;
                let mut noimp_accepted_moves = 0;
                let mut rejected_cycle = 0;

                // 初始全量计算
                state.recompute_all_delays(&egraph_arc, &model);

                let mut current_score = Self::get_critical_path_delay(&state, &roots_vec);

                if sample_idx == 0 {
                    println!(
                        "{}",
                        format!("  >> [信息] 初始成本: {:.4}", current_score)
                            .blue()
                            .bold()
                    );
                }

                let mut best_state_selections = state.selections.clone();
                let mut best_score = current_score;
                let mut temp = self.params.initial_temp;

                for _iter in 0..self.params.total_iters {
                    let idx = rng.gen_range(0..state.topo_order.len());
                    let target_cid = state.topo_order[idx].clone();

                    if let Some(class) = egraph_arc.classes().get(&target_cid) {
                        if class.nodes.len() <= 1 {
                            temp *= self.params.cooling_rate;
                            continue;
                        }

                        let current_node_id = &state.selections[&target_cid];
                        let new_node_id = loop {
                            let candidate = &class.nodes[rng.gen_range(0..class.nodes.len())];
                            if candidate != current_node_id {
                                break candidate;
                            }
                        };

                        // 1. 环路检测
                        if state.causes_cycle(&egraph_arc, &target_cid, new_node_id) {
                            rejected_cycle += 1;
                            continue;
                        }

                        // =================================================================
                        // [修改] 准备收集 Worklist 种子节点
                        // =================================================================
                        let mut seeds: Vec<ClassId> = Vec::new();
                        seeds.push(target_cid.clone()); // 目标节点本身肯定是种子

                        let old_node_id = current_node_id.clone();
                        let old_op_id = *state.op_ids.get(&target_cid).unwrap();

                        // A. 移除旧节点的负载 (Load --)
                        if let Some(old_node) = egraph_arc.nodes.get(&old_node_id) {
                            for child_id in &old_node.children {
                                let child_node = egraph_arc.nodes.get(child_id).unwrap();
                                let child_cid = &child_node.eclass;
                                let child_op_id = *state.op_ids.get(child_cid).unwrap_or(&0);
                                let cost = model.get_interaction(child_op_id, old_op_id);
                                if let Some(load) = state.driver_loads.get_mut(child_cid) {
                                    *load -= cost;
                                    seeds.push(child_cid.clone());
                                }
                            }
                        }

                        // B. 增加新节点的负载 (Load ++)
                        let new_node_data = egraph_arc.nodes.get(new_node_id).unwrap();
                        let new_op_id = model.get_op_id_smart(&new_node_data.op);
                        for child_id in &new_node_data.children {
                            let child_node = egraph_arc.nodes.get(child_id).unwrap();
                            let child_cid = &child_node.eclass;
                            let child_op_id = *state.op_ids.get(child_cid).unwrap_or(&0);
                            let cost = model.get_interaction(child_op_id, new_op_id);
                            if let Some(load) = state.driver_loads.get_mut(child_cid) {
                                *load += cost;
                                seeds.push(child_cid.clone());
                            }
                        }

                        // C. 应用选择更改
                        state
                            .selections
                            .insert(target_cid.clone(), new_node_id.clone());
                        state.op_ids.insert(target_cid.clone(), new_op_id);

                        // D. [修改] 使用 Worklist 传播延迟更新
                        // 先简单去重 seeds
                        seeds.sort();
                        seeds.dedup();
                        // 传入 Worklist
                        state.update_delays_worklist(&egraph_arc, &model, seeds.clone());

                        // 2. 计算新分数
                        let new_score = Self::get_critical_path_delay(&state, &roots_vec);

                        // 3. 决策
                        let diff = new_score - current_score;
                        let accept = if diff < 0.0 {
                            true
                        } else {
                            let p = (-diff / temp).exp();
                            rng.gen::<f64>() < p
                        };

                        if accept {
                            current_score = new_score;
                            if new_score <= best_score {
                                imp_accepted_moves += 1;
                                best_score = new_score;
                                best_state_selections = state.selections.clone();
                            } else {
                                noimp_accepted_moves += 1;
                            }
                        } else {
                            // =========================================================
                            // [回滚核心] - 同样使用 Worklist
                            // =========================================================
                            // 1. 撤销新节点负载 (Load --)
                            for child_id in &new_node_data.children {
                                let child_node = egraph_arc.nodes.get(child_id).unwrap();
                                let child_cid = &child_node.eclass;
                                let child_op_id = *state.op_ids.get(child_cid).unwrap_or(&0);
                                let cost = model.get_interaction(child_op_id, new_op_id);
                                if let Some(load) = state.driver_loads.get_mut(child_cid) {
                                    *load -= cost;
                                }
                            }
                            // 2. 恢复旧节点负载 (Load ++)
                            if let Some(old_node) = egraph_arc.nodes.get(&old_node_id) {
                                for child_id in &old_node.children {
                                    let child_node = egraph_arc.nodes.get(child_id).unwrap();
                                    let child_cid = &child_node.eclass;
                                    let child_op_id = *state.op_ids.get(child_cid).unwrap_or(&0);
                                    let cost = model.get_interaction(child_op_id, old_op_id);
                                    if let Some(load) = state.driver_loads.get_mut(child_cid) {
                                        *load += cost;
                                    }
                                }
                            }
                            // 3. 恢复选择
                            state.selections.insert(target_cid.clone(), old_node_id);
                            state.op_ids.insert(target_cid.clone(), old_op_id);

                            // 4. [修改] 恢复延迟
                            // 使用完全相同的 seeds 再次运行 worklist，就会把延迟改回去
                            state.update_delays_worklist(&egraph_arc, &model, seeds);
                        }
                    }
                    temp *= self.params.cooling_rate;
                }

                let mut res = ExtractionResult::default();
                for (cid, nid) in best_state_selections {
                    res.choose(cid, nid);
                }
                // if sample_idx == 0 {
                //     println!(
                //         "  >> [诊断 Sample 0] 总迭代: {} | 改善更新: {} | 非改善更新: {} | 环路拒绝: {}",
                //         self.params.total_iters, imp_accepted_moves, noimp_accepted_moves, rejected_cycle
                //     );
                // }
                (best_score, res)
            })
            .collect();

        let (best_global_score, best_global_res) = candidates
            .into_iter()
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
            .expect("No candidates generated");

        println!(
            "{}",
            format!("  >> [信息] 估计成本: {:.4}", best_global_score)
                .blue()
                .bold()
        );

        best_global_res
    }

    fn get_critical_path_delay(state: &InteractiveState, roots: &[ClassId]) -> f64 {
        let mut max_delay: f64 = 0.0;
        for root in roots {
            let d: f64 = *state.cached_delays.get(root).unwrap_or(&0.0);
            if d > max_delay {
                max_delay = d;
            }
        }
        max_delay
    }

    // [保持不变] 自底向上寻找一个合法的无环初始解
    fn find_valid_initial_dag(
        egraph: &egraph_serialize::EGraph,
        model: &CompactCostModel,
    ) -> FxHashMap<ClassId, NodeId> {
        let mut costs: FxHashMap<ClassId, f64> = FxHashMap::default();
        let mut selections: FxHashMap<ClassId, NodeId> = FxHashMap::default();

        let mut changed = true;
        while changed {
            changed = false;

            for class in egraph.classes().values() {
                let cid = &class.id;

                for node_id in &class.nodes {
                    let node_data = egraph.nodes.get(node_id).expect("Node missing");

                    let mut max_child_arrival = 0.0;
                    let mut ready = true;

                    for child_id in &node_data.children {
                        let child_node = egraph.nodes.get(child_id).expect("Child missing");
                        let child_cid = &child_node.eclass;

                        if let Some(&c) = costs.get(child_cid) {
                            if c > max_child_arrival {
                                max_child_arrival = c;
                            }
                        } else {
                            ready = false;
                            break;
                        }
                    }

                    if !ready {
                        continue;
                    }

                    let my_cost = model.get_intrinsic_smart(&node_data.op) + max_child_arrival;

                    let current_best = costs.get(cid).copied().unwrap_or(f64::INFINITY);
                    if my_cost < current_best {
                        costs.insert(cid.clone(), my_cost);
                        selections.insert(cid.clone(), node_id.clone());
                        changed = true;
                    }
                }
            }
        }

        selections
    }
}

impl Extractor for FastestInteractionSA {
    fn extract(
        &self,
        egraph: &egraph_serialize::EGraph,
        roots: &[ClassId],
        _cost_function: &str,
        _random_prob: f64,
    ) -> ExtractionResult {
        self.extract(egraph, roots)
    }
}
