use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::INFINITY;

use super::*;
use indexmap::IndexMap;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Clone)]
pub struct OrderedApx {
    /// 完整 APX 序列中的顺序（0-based）
    pub accepted_rank: usize,
    /// 该 APX 对应的目标 eclass（serialized ClassId）
    pub leader_class: ClassId,
    /// 该 APX 节点本身（serialized NodeId）
    pub apx_node: NodeId,
    /// Apx/apx_not 包裹的 substitute 节点（serialized NodeId）
    pub sub_node: NodeId,
    /// substitute 是否取反
    pub is_negated: bool,
}

#[derive(Debug, Clone)]
struct PrefixConstraint {
    locked_choices: FxHashMap<ClassId, NodeId>,
    allowed_apx_nodes: FxHashSet<NodeId>,
    prefix_len: usize,
}

pub struct PrefixConstrainedFastestDelayGreedyExtractor {
    /// 完整有序 APX 列表（不是前缀）
    pub full_ordered_apx: Vec<OrderedApx>,
}

impl PrefixConstrainedFastestDelayGreedyExtractor {
    pub fn new(full_ordered_apx: Vec<OrderedApx>) -> Self {
        Self { full_ordered_apx }
    }

    pub fn determine_prefix_apx_len_from_result(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        result: &ExtractionResult,
    ) -> usize {
        Self::determine_prefix_apx_len_from_result_impl(
            egraph,
            roots,
            result,
            &self.full_ordered_apx,
        )
    }

    fn determine_prefix_apx_len_from_result_impl(
        egraph: &EGraph,
        roots: &[ClassId],
        result: &ExtractionResult,
        ordered_apx: &[OrderedApx],
    ) -> usize {
        if ordered_apx.is_empty() {
            return 0;
        }

        let apx_rank_map: FxHashMap<NodeId, usize> = ordered_apx
            .iter()
            .map(|item| (item.apx_node.clone(), item.accepted_rank))
            .collect();

        let mut visited_classes = FxHashSet::<ClassId>::default();
        let mut visited_nodes = FxHashSet::<NodeId>::default();
        let mut stack = Vec::<ClassId>::new();

        for root in roots {
            stack.push(root.clone());
        }

        let mut max_rank: Option<usize> = None;
        let mut used_apx = Vec::<(usize, ClassId, NodeId)>::new();

        while let Some(cid) = stack.pop() {
            if !visited_classes.insert(cid.clone()) {
                continue;
            }

            let chosen_nid = match result.get_node(&cid) {
                Some(nid) => nid.clone(),
                None => continue,
            };

            if visited_nodes.insert(chosen_nid.clone()) {
                if let Some(&rank) = apx_rank_map.get(&chosen_nid) {
                    used_apx.push((rank, cid.clone(), chosen_nid.clone()));
                    max_rank = Some(max_rank.map_or(rank, |m| m.max(rank)));
                }

                let node = &egraph[&chosen_nid];
                for child_nid in &node.children {
                    let child_cid = egraph.nid_to_cid(child_nid).clone();
                    stack.push(child_cid);
                }
            }
        }

        if !used_apx.is_empty() {
            used_apx.sort_by_key(|x| x.0);
            // println!("  >> [DEBUG] reachable APX in free extraction:");
            // for (rank, cid, nid) in &used_apx {
            //     println!("     rank={}, class={:?}, node={:?}", rank, cid, nid);
            // }
        }

        max_rank.map_or(0, |r| r + 1)
    }

    fn build_constraints(&self, prefix_len: usize) -> anyhow::Result<PrefixConstraint> {
        let mut locked_choices = FxHashMap::<ClassId, NodeId>::default();
        let mut allowed_apx_nodes = FxHashSet::<NodeId>::default();

        let actual_len = prefix_len.min(self.full_ordered_apx.len());

        for item in self.full_ordered_apx.iter().take(actual_len) {
            let leader_cid = item.leader_class.clone();
            let apx_nid = item.apx_node.clone();

            allowed_apx_nodes.insert(apx_nid.clone());

            if let Some(prev) = locked_choices.insert(leader_cid.clone(), apx_nid.clone()) {
                if prev != apx_nid {
                    return Err(anyhow::anyhow!(
                        "Prefix constraint conflict: leader class {:?} is locked to two different APX nodes {:?} and {:?}",
                        leader_cid,
                        prev,
                        apx_nid
                    ));
                }
            }
        }

        Ok(PrefixConstraint {
            locked_choices,
            allowed_apx_nodes,
            prefix_len: actual_len,
        })
    }

    #[inline]
    fn is_apx_node(node: &Node) -> bool {
        node.op == "apx" || node.op == "apx_not"
    }
    fn is_node_allowed(
        egraph: &EGraph,
        class_id: &ClassId,
        node_id: &NodeId,
        constraint: Option<&PrefixConstraint>,
    ) -> bool {
        let Some(constraint) = constraint else {
            return true;
        };

        if let Some(locked_nid) = constraint.locked_choices.get(class_id) {
            return locked_nid == node_id;
        }

        let node = &egraph[node_id];
        if Self::is_apx_node(node) {
            return constraint.allowed_apx_nodes.contains(node_id);
        }

        true
    }

    fn build_parents_index(egraph: &EGraph) -> IndexMap<ClassId, Vec<NodeId>> {
        let mut parents = IndexMap::<ClassId, Vec<NodeId>>::with_capacity(egraph.classes().len());

        for class_id in egraph.classes().keys() {
            parents.insert(class_id.clone(), Vec::new());
        }

        for (_class_id, class) in egraph.classes() {
            for node_id in &class.nodes {
                let node = &egraph[node_id];
                for child in &node.children {
                    let child_cid = egraph.nid_to_cid(child).clone();
                    parents.entry(child_cid).or_default().push(node_id.clone());
                }
            }
        }

        parents
    }

    fn debug_dump_constraint_summary(&self, egraph: &EGraph, constraint: &PrefixConstraint) {
        println!(
            "  >> [DEBUG] prefix constraint summary: prefix_len={}, locked={}",
            constraint.prefix_len,
            constraint.locked_choices.len()
        );

        let mut items: Vec<_> = constraint.locked_choices.iter().collect();
        items.sort_by_key(|(cid, _)| cid.to_string());

        for (cid, nid) in items {
            let node = &egraph[nid];
            let tag_op = node
                .children
                .get(1)
                .map(|tag_nid| egraph[tag_nid].op.clone());
            println!(
                "     class={:?} -> node={:?}, op={}, child={:?}, tag_op={:?}",
                cid,
                nid,
                node.op,
                node.children.get(0),
                tag_op,
            );
        }
    }

    fn debug_dump_missing_roots(result: &ExtractionResult, roots: &[ClassId]) {
        let mut missing = Vec::new();
        for root in roots {
            if result.get_node(root).is_none() {
                missing.push(root.clone());
            }
        }

        if !missing.is_empty() {
            println!("  >> [DEBUG] missing root choices: {:?}", missing);
        }
    }

    fn debug_dump_unresolved_locked_classes(
        egraph: &EGraph,
        constraint: &PrefixConstraint,
        best_costs: &FxHashMap<ClassId, Cost>,
        best_choices: &FxHashMap<ClassId, NodeId>,
    ) {
        let mut has_unresolved = false;

        for (cid, locked_nid) in &constraint.locked_choices {
            if best_choices.get(cid).is_none() {
                has_unresolved = true;
                let node = &egraph[locked_nid];
                println!(
                    "  >> [Warning] unresolved locked class: class={:?}, node={:?}, op={}, children={:?}",
                    cid,
                    locked_nid,
                    node.op,
                    node.children
                );

                for child in &node.children {
                    let child_cid = egraph.nid_to_cid(child).clone();
                    println!(
                        "       depends on child class={:?}, has_best_cost={}",
                        child_cid,
                        best_costs.contains_key(&child_cid)
                    );
                }
            }
        }
    }

    fn debug_dump_reachable_missing_classes(
        egraph: &EGraph,
        roots: &[ClassId],
        result: &ExtractionResult,
    ) {
        let mut visited = FxHashSet::<ClassId>::default();
        let mut stack = roots.to_vec();
        let mut missing = Vec::<ClassId>::new();

        while let Some(cid) = stack.pop() {
            if !visited.insert(cid.clone()) {
                continue;
            }

            let nid = match result.get_node(&cid) {
                Some(nid) => nid.clone(),
                None => {
                    missing.push(cid);
                    continue;
                }
            };

            let node = &egraph[&nid];
            for child in &node.children {
                stack.push(egraph.nid_to_cid(child).clone());
            }
        }

        if !missing.is_empty() {
            println!(
                "  >> [DEBUG] reachable classes without choice: {:?}",
                missing
            );
        }
    }

    fn extract_once(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        constraint: Option<&PrefixConstraint>,
    ) -> ExtractionResult {
        let parents = Self::build_parents_index(egraph);
        let n2c = |nid: &NodeId| egraph.nid_to_cid(nid);

        let mut best_costs = FxHashMap::<ClassId, Cost>::default();
        let mut best_choices = FxHashMap::<ClassId, NodeId>::default();
        let mut worklist = MostlyUniquePriorityQueue::default();

        if let Some(constraint) = constraint {
            self.debug_dump_constraint_summary(egraph, constraint);
        }

        for (class_id, class) in egraph.classes() {
            for node_id in &class.nodes {
                let node = &egraph[node_id];
                if node.children.is_empty() {
                    if !Self::is_node_allowed(egraph, class_id, node_id, constraint) {
                        continue;
                    }
                    worklist.insert(node_id.clone(), node.cost);
                }
            }
        }

        while let Some(node_id) = worklist.pop() {
            let node = &egraph[&node_id];
            let class_id = n2c(&node_id);

            if !Self::is_node_allowed(egraph, class_id, &node_id, constraint) {
                continue;
            }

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
                        ready = false;
                        break;
                    }
                }
            }

            if !ready {
                continue;
            }

            let new_cost = node.cost + max_child_delay;
            let current_best = best_costs
                .get(class_id)
                .copied()
                .unwrap_or(Cost::new(INFINITY).unwrap());

            if new_cost < current_best {
                best_choices.insert(class_id.clone(), node_id.clone());
                best_costs.insert(class_id.clone(), new_cost);

                if let Some(parent_nodes) = parents.get(class_id) {
                    for parent in parent_nodes {
                        let parent_cid = n2c(parent);
                        if Self::is_node_allowed(egraph, parent_cid, parent, constraint) {
                            worklist.insert(parent.clone(), new_cost);
                        }
                    }
                }
            }
        }

        if let Some(constraint) = constraint {
            Self::debug_dump_unresolved_locked_classes(
                egraph,
                constraint,
                &best_costs,
                &best_choices,
            );
        }

        let mut result = ExtractionResult::default();
        for (cid, node_id) in best_choices {
            result.choose(cid, node_id);
        }

        if constraint.is_some() {
            Self::debug_dump_missing_roots(&result, roots);
            Self::debug_dump_reachable_missing_classes(egraph, roots, &result);
        }

        result
    }

    fn has_cycle_in_locked_prefix(egraph: &EGraph, constraint: &PrefixConstraint) -> bool {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Mark {
            Visiting,
            Done,
        }

        let mut marks = FxHashMap::<ClassId, Mark>::default();

        fn dfs(
            cid: &ClassId,
            egraph: &EGraph,
            constraint: &PrefixConstraint,
            marks: &mut FxHashMap<ClassId, Mark>,
        ) -> bool {
            match marks.get(cid) {
                Some(Mark::Visiting) => return true, // 找到回边，存在环
                Some(Mark::Done) => return false,
                None => {}
            }

            marks.insert(cid.clone(), Mark::Visiting);

            let locked_nid = match constraint.locked_choices.get(cid) {
                Some(nid) => nid,
                None => {
                    marks.insert(cid.clone(), Mark::Done);
                    return false;
                }
            };

            let node = &egraph[locked_nid];

            // apx/apx_not: children[0] 是真实逻辑 child，children[1] 是 tag
            if let Some(real_child_nid) = node.children.get(0) {
                let child_cid = egraph.nid_to_cid(real_child_nid).clone();

                // 只关心“前缀内部”的依赖
                if constraint.locked_choices.contains_key(&child_cid) {
                    if dfs(&child_cid, egraph, constraint, marks) {
                        return true;
                    }
                }
            }

            marks.insert(cid.clone(), Mark::Done);
            false
        }

        for cid in constraint.locked_choices.keys() {
            if !matches!(marks.get(cid), Some(Mark::Done)) {
                if dfs(cid, egraph, constraint, &mut marks) {
                    return true;
                }
            }
        }

        false
    }
}

impl Extractor for PrefixConstrainedFastestDelayGreedyExtractor {
    fn extract(
        &self,
        egraph: &EGraph,
        roots: &[ClassId],
        _cost_function: &str,
        _random_prob: f64,
    ) -> ExtractionResult {
        let free_result = self.extract_once(egraph, roots, None);

        let mut prefix_len =
            self.determine_prefix_apx_len_from_result(egraph, roots, &free_result);

        if prefix_len == 0 {
            println!(
                "  >> [PrefixConstrainedFastestDelayGreedyExtractor] prefix_apx_len = 0, fallback to free extraction"
            );
            return free_result;
        }

        while prefix_len > 0 {
            let constraint = self
                .build_constraints(prefix_len)
                .expect("build prefix constraints failed");

            if Self::has_cycle_in_locked_prefix(egraph, &constraint) {
                println!(
                    "  >> [PrefixConstrainedFastestDelayGreedyExtractor] prefix_apx_len = {} has cycle, shrink to {}",
                    prefix_len,
                    prefix_len - 1
                );
                prefix_len -= 1;
                continue;
            }

            println!(
                "  >> [PrefixConstrainedFastestDelayGreedyExtractor] prefix_apx_len = {}",
                constraint.prefix_len
            );

            let constrained_result = self.extract_once(egraph, roots, Some(&constraint));

            let all_roots_exist = roots.iter().all(|root| constrained_result.get_node(root).is_some());

            if all_roots_exist {
                return constrained_result;
            }

            println!(
                "  >> [PrefixConstrainedFastestDelayGreedyExtractor] constrained extraction infeasible at prefix_apx_len = {}, shrink to {}",
                prefix_len,
                prefix_len - 1
            );
            prefix_len -= 1;
        }

        println!(
            "  >> [PrefixConstrainedFastestDelayGreedyExtractor] no acyclic feasible prefix, fallback to free extraction"
        );
        free_result
    }
}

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
        self.set.insert(node_id.clone(), cost);
        self.queue.push(Reverse((cost, node_id)));
    }

    pub fn pop(&mut self) -> Option<NodeId> {
        let res = self.queue.pop().map(|Reverse(t)| t.1);
        res.as_ref().map(|node_id| self.set.remove(node_id));
        res
    }
}
