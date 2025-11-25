// Calculates the cost where shared nodes are just costed once  
use std::cmp::Reverse;  
use std::collections::BinaryHeap;  
  
use super::*;  
use rustc_hash::FxHashMap;  
use indexmap::IndexMap;  
use std::f64::INFINITY;  
  
struct CostSet {  
    // DAG 面积成本 (共享节点只计算一次)  
    costs: HashMap<ClassId, Cost>,  
    // 根据 cost_function 决定: delay 或 area  
    total: Cost,  
    choice: NodeId,  
}  
  
pub struct FasterGreedyDagExtractor;  
  
impl FasterGreedyDagExtractor {  
    fn calculate_cost_set(  
        egraph: &EGraph,  
        node_id: NodeId,  
        costs: &FxHashMap<ClassId, CostSet>,  
        best_cost: Cost,  
        cost_function: &str,  
    ) -> CostSet {  
        let node = &egraph[&node_id];  
        let cid = egraph.nid_to_cid(&node_id);  
  
        // 1. 叶子节点  
        if node.children.is_empty() {  
            let total = match cost_function {  
                "node_depth_cost" => node.cost,  // delay = node.cost  
                _ => node.cost,                   // area = node.cost  
            };  
  
            return CostSet {  
                costs: HashMap::from([(cid.clone(), node.cost)]),  
                total,  
                choice: node_id.clone(),  
            };  
        }  
  
        // 2. 准备子节点  
        let mut childrens_classes = node  
            .children  
            .iter()  
            .map(|c| egraph.nid_to_cid(&c).clone())  
            .collect::<Vec<ClassId>>();  
        childrens_classes.sort();  
        childrens_classes.dedup();  
  
        if childrens_classes.iter().any(|c| !costs.contains_key(c)) {  
            return CostSet {  
                costs: Default::default(),  
                total: Cost::new(INFINITY).unwrap(),  
                choice: node_id.clone(),  
            };  
        }  
  
        // 3. 合并子节点成本  
        let id_of_biggest = childrens_classes  
            .iter()  
            .max_by_key(|s| costs.get(s).unwrap().costs.len())  
            .unwrap();  
  
        let mut result_costs = costs.get(&id_of_biggest).unwrap().costs.clone();  
  
        for child_cid in &childrens_classes {  
            if child_cid == id_of_biggest {  
                continue;  
            }  
            let child_cost_set = costs.get(child_cid).unwrap();  
            for (key, value) in &child_cost_set.costs {  
                result_costs.insert(key.clone(), *value);  
            }  
        }  
  
        // 4. 环检测  
        if result_costs.contains_key(&cid) {  
            return CostSet {  
                costs: Default::default(),  
                total: Cost::new(INFINITY).unwrap(),  
                choice: node_id.clone(),  
            };  
        }  
  
        // 5. 计算最终成本  
        result_costs.insert(cid.clone(), node.cost);  
  
        let total = match cost_function {  
            "node_depth_cost" => {  
                // Delay: node.cost + max(children_delay)  
                let max_child_delay = childrens_classes  
                    .iter()  
                    .map(|c| costs.get(c).unwrap().total)  
                    .max()  
                    .unwrap_or(Cost::default());  
                node.cost + max_child_delay  
            }  
            _ => {  
                // Area: sum of all unique nodes in DAG  
                result_costs.values().sum()  
            }  
        };  
  
        CostSet {  
            costs: result_costs,  
            total,  
            choice: node_id.clone(),  
        }  
    }  
}  
  
impl Extractor for FasterGreedyDagExtractor {  
    fn extract(  
        &self,  
        egraph: &EGraph,  
        _roots: &[ClassId],  
        cost_function: &str,  
        _random_prob: f64,  
    ) -> ExtractionResult {  
        let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());  
        let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);  
        let mut analysis_pending = MostlyUniquePriorityQueue::default();  
  
        // 1. 构建反向索引  
        for class in egraph.classes().values() {  
            parents.insert(class.id.clone(), Vec::new());  
        }  
  
        for class in egraph.classes().values() {  
            for node in &class.nodes {  
                for c in &egraph[node].children {  
                    parents[n2c(c)].push(node.clone());  
                }  
                if egraph[node].is_leaf() {  
                    analysis_pending.insert(node.clone(), Cost::default());  
                }  
            }  
        }  
  
        let mut result = ExtractionResult::default();  
        let mut costs = FxHashMap::<ClassId, CostSet>::with_capacity_and_hasher(  
            egraph.classes().len(),  
            Default::default(),  
        );  
  
        // 2. 迭代传播  
        while let Some(node_id) = analysis_pending.pop() {  
            let class_id = n2c(&node_id);  
            let prev_cost = costs  
                .get(class_id)  
                .map_or(Cost::new(INFINITY).unwrap(), |v| v.total);  
  
            let cost_set = Self::calculate_cost_set(  
                egraph,  
                node_id.clone(),  
                &costs,  
                prev_cost,  
                cost_function,  
            );  
  
            if cost_set.total < prev_cost {  
                costs.insert(class_id.clone(), cost_set);  
  
                for e in &parents[class_id] {  
                    if egraph[e]  
                        .children  
                        .iter()  
                        .all(|c| costs.contains_key(n2c(c)))  
                    {  
                        analysis_pending.insert(e.clone(), egraph[e].cost);  
                    }  
                }  
            }  
        }  
  
        // 3. 构造结果  
        for (cid, cost_set) in costs {  
            result.choose(cid, cost_set.choice);  
        }  
  
        result  
    }  
}  
  
#[derive(Clone)]  
#[cfg_attr(feature = "serde-1", derive(Serialize, Deserialize))]  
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