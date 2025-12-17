use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::INFINITY;

use super::*;
use indexmap::IndexMap;
use rustc_hash::FxHashMap;

pub struct FastestDelayGreedyExtractor;

impl Extractor for FastestDelayGreedyExtractor {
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
        // 这样当一个 Class 的成本降低时，我们可以快速找到受影响的父节点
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

        // 2. 初始化状态
        // best_costs: 记录每个 Class 目前已知的最小延迟
        let mut best_costs = FxHashMap::<ClassId, Cost>::default();
        // best_choices: 记录达到该延迟所选择的 Node
        let mut best_choices = FxHashMap::<ClassId, NodeId>::default();
        // worklist: 优先队列，优先处理成本最低的节点 (Dijkstra 风格)
        let mut worklist = MostlyUniquePriorityQueue::default();

        // 3. 初始填充：找到所有的叶子节点 (Leaf Nodes)
        // 只有没有子节点的节点，初始成本才是确定的 (即它自身的 cost)
        for class in egraph.classes().values() {
            for node_id in &class.nodes {
                let node = &egraph[node_id];
                if node.children.is_empty() {
                    // 叶子节点，直接推入队列
                    worklist.insert(node_id.clone(), node.cost);
                    // worklist.insert(node_id.clone(), Cost::new(1.0).unwrap());
                }
            }
        }

        // 4. 核心传播循环 (Propagation Loop)
        while let Some(node_id) = worklist.pop() {
            let node = &egraph[&node_id];
            let class_id = n2c(&node_id);

            // 4.1 计算当前节点的延迟成本
            // Delay = SelfCost + Max(ChildrenDelay)
            let mut max_child_delay = Cost::default();
            let mut ready = true;

            for child_id in &node.children {
                let child_cid = n2c(child_id);
                match best_costs.get(child_cid) {
                    Some(&cost) => {
                        if cost > max_child_delay {
                            max_child_delay = cost;
                        }
                    }
                    None => {
                        // 子节点还没计算好，当前节点无法计算，跳过
                        ready = false;
                        break;
                    }
                }
            }

            if !ready {
                continue;
            }

            let new_cost = node.cost + max_child_delay;
            // let new_cost = Cost::new(1.0).unwrap() + max_child_delay;

            // 4.2 检查是否比当前 Class 已知的最好结果更好
            let current_best = best_costs.get(class_id).copied().unwrap_or(Cost::new(INFINITY).unwrap());

            if new_cost < current_best {
                // 发现了更好的路径！更新记录
                best_costs.insert(class_id.clone(), new_cost);
                best_choices.insert(class_id.clone(), node_id.clone());

                // 4.3 唤醒父节点
                //既然当前 Class 变快了，依赖它的所有父节点都有可能变快
                if let Some(parent_nodes) = parents.get(class_id) {
                    for parent in parent_nodes {
                        // 这里我们用 new_cost 作为优先级，但这其实只是启发式的
                        // 重要的是把父节点加入队列去检查
                        worklist.insert(parent.clone(), new_cost); 
                    }
                }
            }
        }

        // 5. 构造结果
        let mut result = ExtractionResult::default();
        for (cid, node_id) in best_choices {
            result.choose(cid, node_id);
        }
        result
    }
}

// 复用你提供的优先队列结构，无需修改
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
        if old.is_some() && *old.unwrap() <= cost {
            return;
        }
        self.set.insert(node_id.clone(), cost.clone());
        self.queue.push(Reverse((cost, node_id.clone())));
    }

    pub fn pop(&mut self) -> Option<NodeId> {
        let res = self.queue.pop().map(|Reverse(t)| t.1);
        res.as_ref().map(|node_id| self.set.remove(&node_id));
        res
    }
}