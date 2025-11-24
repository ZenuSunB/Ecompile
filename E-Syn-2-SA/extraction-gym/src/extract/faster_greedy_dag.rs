// Calculates the cost where shared nodes are just costed once,
// For example (+ (* x x ) (* x x )) has one mulitplication
// included in the cost.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::*;
use rustc_hash::FxHashMap;
use indexmap::IndexMap;
use std::f64::INFINITY;
const DEPTH_WEIGHT: f64 = 1_000_000.0;


struct CostSet {
    // 依然保留 HashMap 用于精确计算共享后的面积 (DAG Area)
    costs: HashMap<ClassId, Cost>,
    // 这里的 total 是复合成本： Depth * DEPTH_WEIGHT + Area
    total: Cost,
    // 额外记录该方案的实际深度，方便递归计算
    depth: f64,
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

        // ==========================================
        // 1. 处理叶子节点 (Leaf Node)
        // ==========================================
        if node.children.is_empty() {
            // 基础面积成本
            let area = node.cost; 
            
            // 基础深度: 如果是深度模式，叶子深度设为 0 或 1 (这里设为 1.0 代表 1 个逻辑级)
            // 如果是纯面积模式，深度设为 0
            let depth = match cost_function {
                "node_depth_cost" => Cost::new(1.0).unwrap(), 
                _ => Cost::default(),
            };

            // 计算加权总成本
            let total = match cost_function {
                "node_depth_cost" => depth * Cost::new(DEPTH_WEIGHT).unwrap() + area,
                _ => area,
            };

            return CostSet {
                costs: HashMap::from([(cid.clone(), area)]),
                total,
                depth: depth.into_inner(), // 拆包存储 f64
                choice: node_id.clone(),
            };
        }

        // ==========================================
        // 2. 准备子节点数据
        // ==========================================
        let mut childrens_classes = node
            .children
            .iter()
            .map(|c| egraph.nid_to_cid(&c).clone())
            .collect::<Vec<ClassId>>();
        childrens_classes.sort();
        childrens_classes.dedup();

        // 检查是否所有子节点都已就绪
        let cid = egraph.nid_to_cid(&node_id);
        
        // ==========================================
        // 3. 核心：DAG 面积合并 (Union) & 深度最大化 (Max)
        // ==========================================
        
        // 找到依赖集最大的子节点 (为了减少拷贝开销 - Small to Large)
        // 注意：如果 map 里没有 key，说明子节点还未计算完成，由于是 bottom-up，理论上不会发生，除非有环
        if childrens_classes.iter().any(|c| !costs.contains_key(c)) {
             return CostSet { costs: Default::default(), total: Cost::new(INFINITY).unwrap(), depth: INFINITY, choice: node_id.clone() };
        }

        let id_of_biggest = childrens_classes
            .iter()
            .max_by_key(|s| costs.get(s).unwrap().costs.len())
            .unwrap();

        // 克隆最大的那个 Map
        let mut result_costs = costs.get(&id_of_biggest).unwrap().costs.clone();
        
        // 初始化最大深度 (用于计算关键路径)
        let mut max_child_depth = costs.get(&id_of_biggest).unwrap().depth;

        // 遍历其他子节点
        for child_cid in &childrens_classes {
            let child_cost_set = costs.get(child_cid).unwrap();
            
            // A. 更新最大深度 (Max)
            if child_cost_set.depth > max_child_depth {
                max_child_depth = child_cost_set.depth;
            }

            // B. 合并面积成本 (Union) - 跳过已经克隆的那个
            if child_cid == id_of_biggest {
                continue;
            }
            
            for (key, value) in &child_cost_set.costs {
                result_costs.insert(key.clone(), *value);
            }
        }

        // ==========================================
        // 4. 环检测 (Cycle Detection)
        // ==========================================
        if result_costs.contains_key(&cid) {
            return CostSet {
                costs: Default::default(),
                total: Cost::new(INFINITY).unwrap(),
                depth: INFINITY,
                choice: node_id.clone(),
            };
        }

        // ==========================================
        // 5. 计算当前节点的最终指标
        // ==========================================
        
        // 5.1 计算 DAG 真实总面积
        // 将当前节点自己加入依赖表
        let node_self_area = node.cost;
        result_costs.insert(cid.clone(), node_self_area);
        
        // 累加 Map 中所有依赖节点的成本
        let total_area: Cost = result_costs.values().sum();

        // 5.2 计算当前深度
        // Depth = Max(Children Depth) + 1.0 (当前级)
        let my_depth = match cost_function {
            "node_depth_cost" => max_child_depth + 1.0,
            _ => 0.0,
        };

        // 5.3 计算加权总分 (Lexicographical Cost)
        let final_total_cost = match cost_function {
            "node_depth_cost" => {
                // 优先优化深度，其次优化面积
                Cost::new(my_depth * DEPTH_WEIGHT).unwrap() + total_area
            },
            _ => total_area, // 纯面积模式
        };

        // ==========================================
        // 6. 剪枝优化 (Pruning)
        // ==========================================
        // 如果当前算出来的成本已经比已知的最佳成本高，且不是为了打破死锁，可以考虑不用返回完整 Map
        // 但由于我们需要准确的 Map 来给上层合并，通常只在 total 极其离谱时剪枝。
        // 为了安全起见，只要比 best_cost 小就返回完整数据。
        // 这里不做激进剪枝，依靠外部的 `if cost_set.total < prev_cost` 判断。

        CostSet {
            costs: result_costs,
            total: final_total_cost,
            depth: my_depth,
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
        _random_prob: f64, // 这个实现是确定性的 greedy，暂不使用 random
    ) -> ExtractionResult {
        let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());
        let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);
        // 使用优先队列，优先处理叶子，以及成本变小的节点
        let mut analysis_pending = MostlyUniquePriorityQueue::default();

        // 1. 构建反向索引 (Parents Map)
        for class in egraph.classes().values() {
            parents.insert(class.id.clone(), Vec::new());
        }

        for class in egraph.classes().values() {
            for node in &class.nodes {
                for c in &egraph[node].children {
                    parents[n2c(c)].push(node.clone());
                }
                // 初始化：将叶子节点加入队列
                if egraph[node].is_leaf() {
                    // 初始权重设为 0 或 node cost，会在第一次 calculate 时被纠正
                    analysis_pending.insert(node.clone(), Cost::default());
                }
            }
        }

        let mut result = ExtractionResult::default();
        let mut costs = FxHashMap::<ClassId, CostSet>::with_capacity_and_hasher(
            egraph.classes().len(),
            Default::default(),
        );

        // 2. 迭代传播 (Propagation Loop)
        while let Some(node_id) = analysis_pending.pop() {
            let class_id = n2c(&node_id);
            let lookup = costs.get(class_id);
            let prev_cost = lookup.map_or(Cost::new(INFINITY).unwrap(), |v| v.total);

            // 计算当前节点的 [深度, 面积] 组合成本
            let cost_set = Self::calculate_cost_set(
                egraph, 
                node_id.clone(), 
                &costs, 
                prev_cost, 
                cost_function
            );

            // 3. 贪心更新：如果找到了更优的 (Depth 更小，或者 Depth 相同 Area 更小)
            if cost_set.total < prev_cost {
                costs.insert(class_id.clone(), cost_set);
                
                // 通知所有父节点重新计算
                for e in &parents[class_id] {
                    // 只有当父节点的所有孩子都已经有解时，才处理父节点
                    // 这防止了在没有子节点信息时进行无意义的计算
                    if egraph[e]
                        .children
                        .iter()
                        .all(|c| costs.contains_key(n2c(c)))
                    {
                        // 插入队列，权重可以使用 egraph[e].cost 作为启发式，或者直接 0
                        // 实际上这里的 priority 主要是为了 BFS 序，防止频繁抖动
                        analysis_pending.insert(e.clone(), egraph[e].cost);
                    }
                }
            }
        }

        // 4. 构造结果
        for (cid, cost_set) in costs {
            result.choose(cid, cost_set.choice);
        }

        result
    }
}
/** A data structure to maintain a queue of unique elements.

Notably, insert/pop operations have O(1) expected amortized runtime complexity.

Thanks @Bastacyclop for the implementation!
*/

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
    // Note there can be duplicates innserted, but that's fine.
    pub fn insert(&mut self, node_id: NodeId, cost: Cost) {
        let old = self.set.get(&node_id);
        if old.is_some() && *old.unwrap() <= cost {
            // Skip if the existing cost is lower.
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
