use super::*;
use indexmap::IndexMap;
use rand::prelude::*;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Ordering;
use std::sync::Arc;

// ==========================================
// 0. Helper Data Structure: UniqueQueue
// ==========================================
#[derive(Clone)]
pub(crate) struct UniqueQueue<T>
where
    T: Eq + std::hash::Hash + Clone,
{
    set: FxHashSet<T>,
    queue: std::collections::VecDeque<T>,
}

impl<T> Default for UniqueQueue<T>
where
    T: Eq + std::hash::Hash + Clone,
{
    fn default() -> Self {
        UniqueQueue {
            set: Default::default(),
            queue: std::collections::VecDeque::new(),
        }
    }
}

impl<T> UniqueQueue<T>
where
    T: Eq + std::hash::Hash + Clone,
{
    pub fn insert(&mut self, t: T) {
        if self.set.insert(t.clone()) {
            self.queue.push_back(t);
        }
    }

    pub fn extend<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = T>,
    {
        for t in iter.into_iter() {
            self.insert(t);
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        let res = self.queue.pop_front();
        res.as_ref().map(|t| self.set.remove(t));
        res
    }
}

// ==========================================
// 1. Cost Definition
// ==========================================
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlewCost {
    pub delay: Cost,       
    pub max_fanout: usize, 
}

// 保留 PartialOrd 用于最后的排序展示，但核心逻辑中使用加权 Score
impl PartialOrd for SlewCost {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match self.delay.partial_cmp(&other.delay) {
            Some(Ordering::Equal) => self.max_fanout.partial_cmp(&other.max_fanout),
            other => other,
        }
    }
}

// ==========================================
// 2. Main Extractor Struct
// ==========================================
pub struct FastestSlewDelayParallelSA {
    pub initial_temp: f64,
    pub cooling_rate: f64,
    pub total_iters: usize,
    pub num_samples: usize,
    pub random_prob: f64,
    pub delay_weight: f64, 
}

impl Default for FastestSlewDelayParallelSA {
    fn default() -> Self {
        Self {
            initial_temp: 10.0,
            cooling_rate: 0.85,
            total_iters: 15,
            num_samples: 16, 
            random_prob: 0.15,
            delay_weight: 0.001, // 默认权重，需要在 main.rs 根据实际情况调整
        }
    }
}

impl Extractor for FastestSlewDelayParallelSA {
    fn extract(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        cost_function: &str,
        _random_prob: f64, 
    ) -> ExtractionResult {
        self.extract_par(
            egraph, 
            roots, 
            cost_function, 
            self.random_prob, 
            self.num_samples
        )
    }
}

impl FastestSlewDelayParallelSA {
    // ==========================================
    // 3. Parallel Entry Point
    // ==========================================
    pub fn extract_par(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        _cost_function: &str,
        random_prob: f64,
        num_samples: usize, 
    ) -> ExtractionResult {
        println!("🚀 Starting Parallel Slew/Delay SA (MaxFanout Mode) with {} samples...", num_samples);

        let egraph_arc = Arc::new(egraph.clone());
        let parents = Arc::new(build_parents_parallel(&egraph_arc));
        let delay_w = self.delay_weight; 

        // 1. 并行执行提取
        // 返回类型：(初始指标, 最终结果, 最终指标)
        let candidates: Vec<(SlewCost, ExtractionResult, SlewCost)> = (0..num_samples)
            .into_par_iter() 
            .map(|_sample_id| {
                let local_egraph = egraph_arc.clone();
                let local_parents = parents.clone();
                let mut rng = thread_rng();
                
                let calc_score = |m: &SlewCost| m.delay.into_inner() * delay_w + (m.max_fanout as f64);

                // --- A. 初始解 ---
                let mut current_res = Self::extract_pass(
                    &local_egraph, &local_parents, None, random_prob, delay_w, &mut rng
                );
                
                let mut current_metrics = Self::evaluate_metrics(&local_egraph, roots, &current_res);
                
                // ✅ 捕获初始状态 (Copy SlewCost)
                let initial_metrics = current_metrics; 

                let mut best_res = current_res.clone();
                let mut best_metrics = current_metrics;
                let mut temp = self.initial_temp;

                // --- B. 模拟退火循环 ---
                for _iter in 0..self.total_iters {
                    let hints = Self::count_actual_fanouts(&local_egraph, &current_res, roots);
                    let current_prob = random_prob * (temp / self.initial_temp);
                    
                    let new_res = Self::extract_pass(
                        &local_egraph, &local_parents, Some(&hints), current_prob, delay_w, &mut rng
                    );
                    let new_metrics = Self::evaluate_metrics(&local_egraph, roots, &new_res);

                    let curr_score_val = calc_score(&current_metrics);
                    let new_score_val = calc_score(&new_metrics);
                    let diff = new_score_val - curr_score_val;

                    let accept = if diff <= 0.0 {
                        true
                    } else {
                        let p = (-diff / temp).exp();
                        rng.gen::<f64>() < p
                    };

                    if accept {
                        current_res = new_res;
                        current_metrics = new_metrics;
                        
                        if calc_score(&current_metrics) < calc_score(&best_metrics) {
                            best_res = current_res.clone();
                            best_metrics = current_metrics;
                        }
                    }
                    temp *= self.cooling_rate;
                }
                
                // 返回三元组
                (initial_metrics, best_res, best_metrics)
            })
            .collect();

        // --- Step C: 全局统计与可视化 ---
        
        let score_fn = |c: &SlewCost| c.delay.into_inner() * delay_w + (c.max_fanout as f64);

        // 1. 寻找全局最好起点 (Best Initial across all threads)
        // 使用 map(|(m, _, _)| *m) 来拷贝 SlewCost，避免借用冲突
        let global_best_initial = candidates
            .iter()
            .map(|(init_m, _, _)| *init_m)
            .min_by(|a, b| score_fn(a).partial_cmp(&score_fn(b)).unwrap())
            .expect("No candidates found");

        // 2. 寻找全局最好终点 (Best Final across all threads)
        // 使用 into_iter 消耗 candidates
        let (_, mut best_global_res, best_global_metrics) = candidates
            .into_iter()
            .min_by(|a, b| score_fn(&a.2).partial_cmp(&score_fn(&b.2)).unwrap())
            .expect("No candidates found");

        // 3. 计算数据
        let init_score = score_fn(&global_best_initial);
        let final_score = score_fn(&best_global_metrics);
        let improvement_pct = if init_score.abs() > 1e-6 {
            (init_score - final_score) / init_score * 100.0
        } else {
            0.0
        };

        // 4. 打印清晰的宏观对比日志
        println!("\n{}", "=".repeat(70));
        println!("📊 OPTIMIZATION SUMMARY (Global Best Initial vs. Global Best Final)");
        println!("{}", "=".repeat(70));
        println!("{:<15} | {:<12} | {:<12} | {:<15}", "Metric", "Start", "End", "Change");
        println!("{}", "-".repeat(70));

        // Score
        println!("{:<15} | {:<12.2} | {:<12.2} | \x1b[32m-{:.2}%\x1b[0m", 
            "Weighted Score", init_score, final_score, improvement_pct);

        // Delay
        let init_d = global_best_initial.delay.into_inner();
        let final_d = best_global_metrics.delay.into_inner();
        println!("{:<15} | {:<12.0} | {:<12.0} | {:+.0}", 
            "Delay", init_d, final_d, final_d - init_d);

        // Max Fanout
        let init_f = global_best_initial.max_fanout;
        let final_f = best_global_metrics.max_fanout;
        println!("{:<15} | {:<12} | {:<12} | {:+}", 
            "Max Fanout", init_f, final_f, (final_f as isize - init_f as isize));

        println!("{}", "=".repeat(70));
        println!("🏆 Winner Result: Delay={:.2}, MaxFanout={}", final_d, final_f);

        best_global_res
    }

    // ==========================================
    // 4. Core Logic (Updated with Weights)
    // ==========================================
    fn extract_pass(
        egraph: &Arc<EGraph>, 
        parents: &IndexMap<ClassId, Vec<NodeId>>,
        fanout_hints: Option<&FxHashMap<ClassId, usize>>,
        random_prob: f64,
        delay_weight: f64, // ✅ 新增：权重参数
        rng: &mut ThreadRng,
    ) -> ExtractionResult {
        let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);
        let mut costs = FxHashMap::<ClassId, SlewCost>::default();
        let mut best_nodes = FxHashMap::<ClassId, NodeId>::default();
        let mut analysis_queue = UniqueQueue::default(); 

        // 辅助闭包：计算加权分数
        let get_score = |c: &SlewCost| c.delay.into_inner() * delay_weight + (c.max_fanout as f64);

        for class in egraph.classes().values() {
            for node in &class.nodes {
                if egraph[node].children.is_empty() {
                    analysis_queue.insert(node.clone());
                }
            }
        }

        while let Some(node_id) = analysis_queue.pop() {
            let class_id = n2c(&node_id);
            let node = &egraph[&node_id];

            let mut max_child_delay = Cost::default();
            let mut max_child_fanout = 0;
            let mut ready = true;

            for child in &node.children {
                let child_cid = n2c(child);
                match costs.get(child_cid) {
                    Some(c) => {
                        if c.delay > max_child_delay { max_child_delay = c.delay; }
                        if c.max_fanout > max_child_fanout { max_child_fanout = c.max_fanout; }
                    }
                    None => { ready = false; break; }
                }
            }

            if !ready { continue; }

            let self_fanout = if let Some(h) = fanout_hints {
                *h.get(class_id).unwrap_or(&1)
            } else {
                parents.get(class_id).map(|v| v.len()).unwrap_or(1)
            };

            let new_cost = SlewCost {
                delay: node.cost + max_child_delay,
                max_fanout: std::cmp::max(self_fanout, max_child_fanout),
            };

            let old_cost = costs.get(class_id);
            let should_update = match old_cost {
                None => true,
                Some(prev) => {
                    // ✅ 核心修改：比较加权后的分数，而不是严格的 Delay
                    let new_score = get_score(&new_cost);
                    let prev_score = get_score(prev);

                    if new_score < prev_score {
                        true
                    } else if (new_score - prev_score).abs() < 1e-6 {
                        // 分数近似相等时，随机扰动
                        rng.gen::<f64>() < random_prob
                    } else {
                        false
                    }
                }
            };

            if should_update {
                costs.insert(class_id.clone(), new_cost);
                best_nodes.insert(class_id.clone(), node_id.clone());
                if let Some(ps) = parents.get(class_id) {
                    analysis_queue.extend(ps.iter().cloned());
                }
            }
        }

        let mut res = ExtractionResult::default();
        for (c, n) in best_nodes {
            res.choose(c, n);
        }
        res
    }

    // ==========================================
    // 5. Metric Helpers (Iterative Fix Included)
    // ==========================================
    fn evaluate_metrics(egraph: &EGraph, roots: &[ClassId], result: &ExtractionResult) -> SlewCost {
        let hints = Self::count_actual_fanouts(egraph, result, roots);
        let max_fanout = hints.values().max().copied().unwrap_or(0);
        
        let mut node_delays = FxHashMap::<ClassId, Cost>::default();
        let mut max_delay = Cost::default();
        
        for root in roots {
            let d = Self::get_delay_iterative(egraph, root, result, &mut node_delays);
            if d > max_delay { max_delay = d; }
        }
        
        SlewCost { delay: max_delay, max_fanout }
    }

    fn get_delay_iterative(
        egraph: &EGraph, 
        root: &ClassId, 
        res: &ExtractionResult, 
        memo: &mut FxHashMap<ClassId, Cost>
    ) -> Cost {
        if let Some(&d) = memo.get(root) { return d; }

        let mut stack = vec![(root.clone(), false)];
        let mut visited = FxHashSet::default();
        let mut computation_order = Vec::new();
        visited.insert(root.clone());

        while let Some((cid, children_processed)) = stack.pop() {
            if children_processed {
                computation_order.push(cid);
            } else {
                stack.push((cid.clone(), true));
                if let Some(nid) = res.choices.get(&cid) {
                    let node = &egraph[nid];
                    for child in &node.children {
                        let child_cid = egraph.nid_to_cid(child);
                        if !memo.contains_key(child_cid) && visited.insert(child_cid.clone()) {
                            stack.push((child_cid.clone(), false));
                        }
                    }
                }
            }
        }

        for cid in computation_order {
            let mut my_delay = Cost::default();
            if let Some(nid) = res.choices.get(&cid) {
                let node = &egraph[nid];
                let mut max_child_delay = Cost::default();
                for child in &node.children {
                    let child_cid = egraph.nid_to_cid(child);
                    let d = *memo.get(child_cid).unwrap_or(&Cost::default());
                    if d > max_child_delay { max_child_delay = d; }
                }
                my_delay = node.cost + max_child_delay;
            }
            memo.insert(cid, my_delay);
        }
        *memo.get(root).unwrap_or(&Cost::default())
    }

    fn count_actual_fanouts(
        egraph: &EGraph,
        result: &ExtractionResult,
        roots: &[ClassId],
    ) -> FxHashMap<ClassId, usize> {
        let mut counts = FxHashMap::default();
        let mut worklist = roots.to_vec();
        let mut visited = FxHashSet::default();
        
        for r in roots {
            *counts.entry(r.clone()).or_insert(0) += 1;
        }
        
        while let Some(cid) = worklist.pop() {
            if !visited.insert(cid.clone()) { continue; }
            if let Some(nid) = result.choices.get(&cid) {
                let node = &egraph[nid];
                for child in &node.children {
                    let child_cid = egraph.nid_to_cid(child);
                    *counts.entry(child_cid.clone()).or_insert(0) += 1;
                    worklist.push(child_cid.clone());
                }
            }
        }
        counts
    }
}

// ==========================================
// 6. Fixed Parallel Function
// ==========================================
fn build_parents_parallel(egraph: &Arc<EGraph>) -> IndexMap<ClassId, Vec<NodeId>> {
    let classes: Vec<_> = egraph.classes().values().collect();

    let entries: Vec<(ClassId, NodeId)> = classes.par_iter()
        .flat_map(|class| {
            let mut list = Vec::new();
            for node in &class.nodes {
                for child in &egraph[node].children {
                    let child_cid = egraph.nid_to_cid(child);
                    list.push((child_cid.clone(), node.clone()));
                }
            }
            list
        })
        .collect();

    let mut parents = IndexMap::with_capacity(egraph.classes().len());
    for class in egraph.classes().values() {
        parents.insert(class.id.clone(), Vec::new());
    }
    for (cid, nid) in entries {
        if let Some(v) = parents.get_mut(&cid) {
            v.push(nid);
        }
    }
    parents
}