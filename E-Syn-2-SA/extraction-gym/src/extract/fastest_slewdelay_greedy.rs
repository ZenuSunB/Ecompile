use std::cmp::Reverse;  
use std::collections::BinaryHeap;  
use std::f64::INFINITY;  
  
use super::*;  
use indexmap::IndexMap;  
use rustc_hash::FxHashMap;  
use std::collections::HashMap;  
  
pub struct FastestSlewDelayGreedyExtractor;  
  
impl Extractor for FastestSlewDelayGreedyExtractor {  
    fn extract(  
        &self,  
        egraph: &EGraph,  
        _roots: &[ClassId],  
        _cost_function: &str, // 忽略此参数，强制执行 Delay 模式  
        _random_prob: f64,  
    ) -> ExtractionResult {  
        let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());  
        let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);  
  
        // 1. 构建反向索引 (Class -> Parent Nodes)  
        for class in egraph.classes().values() {  
            parents.insert(class.id.clone(), Vec::new());  
        }  
        for class in egraph.classes().values() {  
            for node in &class.nodes {  
                for c in &egraph[node].children {  
                    parents[n2c(c)].push(node.clone());  
                }  
            }  
        }  
  
        // 1.5 计算每个 class 的扇出  
        let mut fanouts = FxHashMap::<ClassId, usize>::default();  
        for class in egraph.classes().values() {  
            fanouts.insert(class.id.clone(), parents[&class.id].len());  
        }  
  
        // 2. 初始化状态 - 保持原始的双映射结构  
        let mut best_costs = FxHashMap::<ClassId, Cost>::default();  
        let mut best_choices = FxHashMap::<ClassId, NodeId>::default();  
        let mut best_fanouts = FxHashMap::<ClassId, usize>::default(); // 新增：记录最优路径的扇出  
        let mut worklist = MostlyUniquePriorityQueue::default();  
  
        // 3. 初始填充：找到所有的叶子节点  
        for class in egraph.classes().values() {  
            for node_id in &class.nodes {  
                let node = &egraph[node_id];  
                if node.children.is_empty() {  
                    // 叶子节点，直接推入队列  
                    worklist.insert(node_id.clone(), node.cost);  
                }  
            }  
        }  
  
        // 4. 核心传播循环 - 保持原始逻辑  
        while let Some(node_id) = worklist.pop() {  
            let node = &egraph[&node_id];  
            let class_id = n2c(&node_id);  
  
            // 4.1 计算当前节点的延迟成本  
            let mut max_child_delay = Cost::default();  
            let mut max_child_fanout = 0;  
            let mut ready = true;  
  
            for child_id in &node.children {  
                let child_cid = n2c(child_id);  
                match best_costs.get(child_cid) {  
                    Some(&cost) => {  
                        if cost > max_child_delay {  
                            max_child_delay = cost;  
                        }  
                        // 计算子树的最大扇出  
                        if let Some(&fanout) = best_fanouts.get(child_cid) {  
                            if fanout > max_child_fanout {  
                                max_child_fanout = fanout;  
                            }  
                        }  
                    }  
                    None => {  
                        ready = false;  
                        break;  
                    }  
                }  
            }  
  
            if !ready {  
                continue;  
            }  
  
            let new_cost = node.cost + max_child_delay;  
            let new_max_fanout = std::cmp::max(fanouts[&class_id], max_child_fanout);  
  
            // 4.2 检查是否比当前 Class 已知的最好结果更好  
            let current_best = best_costs.get(&class_id).copied().unwrap_or(Cost::new(INFINITY).unwrap());  
            let current_fanout = best_fanouts.get(&class_id).copied().unwrap_or(usize::MAX);  
  
            let should_update = if new_cost < current_best {  
                true  
            } else if new_cost == current_best && new_max_fanout < current_fanout {  
                // 延迟相同时，选择扇出更小的  
                true  
            } else {  
                false  
            };   
  
            if should_update {  
                // 发现了更好的路径！更新记录  
                best_costs.insert(class_id.clone(), new_cost);  
                best_choices.insert(class_id.clone(), node_id.clone());  
                best_fanouts.insert(class_id.clone(), new_max_fanout);  
  
                // 4.3 唤醒父节点  
                if let Some(parent_nodes) = parents.get(class_id) {  
                    for parent in parent_nodes {  
                        worklist.insert(parent.clone(), new_cost);  
                    }  
                }  
            }  
        }  
  
        // 5. 构造结果 - 保持原始方式  
        let mut result = ExtractionResult::default();  
        for (cid, node_id) in best_choices {  
            result.choose(cid, node_id);  
        }  
        result  
    }  
}  
  
// 保持原始的优先队列结构不变  
#[derive(Clone)]  
pub(crate) struct MostlyUniquePriorityQueue {  
    set: HashMap<NodeId, Cost>,  
    queue: BinaryHeap<Reverse<(Cost, NodeId)>>,  
}  
  
impl Default for MostlyUniquePriorityQueue {  
    fn default() -> Self {  
        MostlyUniquePriorityQueue {  
            set: Default::default(),  
            queue: BinaryHeap::new(),  
        }  
    }  
}  
  
impl MostlyUniquePriorityQueue {
    pub fn insert(&mut self, node_id: NodeId, cost: Cost) {
        let old = self.set.get(&node_id);
        if old.is_some() && *old.unwrap() < cost { 
            return;
        }
        self.set.insert(node_id.clone(), cost.clone());
        self.queue.push(Reverse((cost, node_id.clone())));
    }
    
    // 配合之前的 pop 修复使用
    pub fn pop(&mut self) -> Option<NodeId> {
         while let Some(Reverse((cost, node_id))) = self.queue.pop() {
            match self.set.get(&node_id) {
                Some(&current_cost) if current_cost == cost => {
                    self.set.remove(&node_id);
                    return Some(node_id);
                }
                _ => continue,
            }
        }
        None
    }
}