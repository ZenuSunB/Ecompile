// Calculates the cost where shared nodes are just costed once  
use std::cmp::Reverse;  
use std::collections::BinaryHeap;  
  
use super::*;  
use rustc_hash::FxHashMap;  
use indexmap::IndexMap;  
use std::f64::INFINITY;  
use smallvec::SmallVec;
use im_rc::HashMap as ImHashMap; // 关键：重命名以免混淆
use std::collections::HashMap; // 仅用于引用，或者直接用 FxHashMap

#[derive(Clone)] // CostSet 需要可以被 Clone
struct CostSet {
    // 【关键修改】这里改成 ImHashMap
    // 它的 clone() 是 O(1) 的，非常快
    costs: ImHashMap<ClassId, Cost>, 
    
    // 根据 cost_function 决定: delay 或 area
    total: Cost,
    choice: NodeId,
}
  
pub struct FasterGreedyDagExtractor;  
  
impl FasterGreedyDagExtractor {
    fn calculate_cost_set(
        egraph: &EGraph,
        node_id: NodeId,
        costs: &FxHashMap<ClassId, CostSet>, // 外部查表依然用 FxHashMap，速度快
        _best_cost: Cost,
        cost_function: &str,
    ) -> CostSet {
        let node = &egraph[&node_id];
        let cid = egraph.nid_to_cid(&node_id);
        // let is_delay_mode = cost_function == "node_depth_cost";
        let is_delay_mode = false;

        // 1. 叶子节点
        if node.children.is_empty() {
            let total = node.cost;
            return CostSet {
                // Delay 模式给空 Map，Area 模式给只包含自己的 Map
                // ImHashMap::unit 创建包含单个元素的 Map
                costs: if is_delay_mode { 
                    ImHashMap::new() 
                } else { 
                    ImHashMap::unit(cid.clone(), node.cost) 
                },
                total,
                choice: node_id.clone(),
            };
        }

        // 2. 准备子节点
        let mut childrens_classes: SmallVec<[ClassId; 6]> = node
            .children
            .iter()
            .map(|c| egraph.nid_to_cid(c).clone())
            .collect();
            
        if childrens_classes.len() > 1 {
            childrens_classes.sort_unstable();
            childrens_classes.dedup();
        }

        if childrens_classes.iter().any(|c| !costs.contains_key(c)) {
            return CostSet {
                costs: ImHashMap::new(), // 使用 ImHashMap::new()
                total: Cost::new(INFINITY).unwrap(),
                choice: node_id.clone(),
            };
        }

        // ==========================
        // 3a. 快速路径：Delay 模式
        // ==========================
        if is_delay_mode {
            let max_child_delay = childrens_classes
                .iter()
                .map(|c| costs.get(c).unwrap().total)
                .max()
                .unwrap_or(Cost::default());

            return CostSet {
                costs: ImHashMap::new(), // 保持为空
                total: node.cost + max_child_delay,
                choice: node_id.clone(),
            };
        }

        // ==========================
        // 3b. 慢速路径：Area 模式 (使用 im_rc 优化)
        // ==========================

        // 寻找包含节点数最多的子节点
        let id_of_biggest = childrens_classes
            .iter()
            .max_by_key(|s| costs.get(s).unwrap().costs.len())
            .unwrap();

        // 【优化核心】
        // 这里的 clone() 仅仅是增加引用计数，复杂度 O(1)，不再是 O(N) 深拷贝！
        // im_rc::HashMap 支持写时复制 (Cow)，后续 insert 会自动处理数据共享。
        let mut result_costs = costs.get(id_of_biggest).unwrap().costs.clone();

        for child_cid in &childrens_classes {
            if child_cid == id_of_biggest { continue; }

            let child_cost_set = costs.get(child_cid).unwrap();
            
            // 将其他较小的 Map 合并进去
            // im_rc 的遍历和插入也是高效的
            for (key, value) in &child_cost_set.costs {
                result_costs.insert(key.clone(), *value);
            }
        }

        // 4. 环检测
        if result_costs.contains_key(cid) {
            return CostSet {
                costs: ImHashMap::new(),
                total: Cost::new(INFINITY).unwrap(),
                choice: node_id.clone(),
            };
        }

        // 5. 最终计算
        result_costs.insert(cid.clone(), node.cost);
        
        // Area 求和
        // 注意：im_rc 的 values() 迭代器用法和 std 类似
        let total: Cost = result_costs.values().sum();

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
  
    // pub fn pop(&mut self) -> Option<NodeId> {  
    //     let res = self.queue.pop().map(|Reverse(t)| t.1);  
    //     res.as_ref().map(|node_id| self.set.remove(&node_id));  
    //     res  
    // }  

    // 【修改】修复了 pop 的逻辑
    pub fn pop(&mut self) -> Option<NodeId> {
        // 循环直到找到一个有效的节点，或者队列为空
        while let Some(Reverse((cost, node_id))) = self.queue.pop() {
            match self.set.get(&node_id) {
                // 只有当队列出来的 cost 等于 set 中记录的最新 cost 时，才是有效任务
                Some(&current_cost) if current_cost == cost => {
                    self.set.remove(&node_id);
                    return Some(node_id);
                }
                // 如果 set 里没有这个节点，或者 set 里的 cost 比当前更优（更小），
                // 说明这是一条过期的记录，直接丢弃，继续下一轮循环
                _ => continue,
            }
        }
        None
    }

}