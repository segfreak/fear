use super::*;

pub fn eliminate_dead_blocks(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let entry = func.entry();
    let mut reachable = HashSet::new();
    let mut queue = VecDeque::from([entry]);
    reachable.insert(entry);

    while let Some(block) = queue.pop_front() {
        for edge in func.edges().into_iter().filter(|edge| edge.from == block) {
            if reachable.insert(edge.to) {
                queue.push_back(edge.to);
            }
        }
    }

    let dead: Vec<_> = func
        .block_ids()
        .into_iter()
        .filter(|block| !reachable.contains(block))
        .collect();
    if dead.is_empty() {
        return false;
    }

    // Remove all dead instructions first, so values used only by other dead
    // blocks have no remaining uses when their defining block is removed.
    let dead_insts: Vec<_> = dead
        .iter()
        .filter_map(|block| func.block(*block))
        .flat_map(|block| block.insts.iter().copied())
        .collect();

    for &inst in &dead_insts {
        func.remove_inst_uses(inst);
    }

    for inst in dead_insts {
        func.remove_inst(inst);
    }

    // Block parameters are definitions too. Remove their values only after
    // every instruction in the unreachable subgraph has been detached.
    for block_id in &dead {
        let params = func
            .block(*block_id)
            .map(|block| block.params.clone())
            .unwrap_or_default();
        for value in params {
            debug_assert!(func.uses(value).is_empty());
            func.values_mut().remove(&value);
        }
    }

    for block in dead {
        func.blocks_mut().remove(&block);
    }
    func.recompute_control_flow();
    true
}
