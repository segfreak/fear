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

    let mut dead: Vec<_> = func
        .block_ids()
        .into_iter()
        .filter(|block| !reachable.contains(block))
        .collect();
    dead.sort_unstable();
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
    let dead_inst_set: HashSet<_> = dead_insts.iter().copied().collect();

    // Refuse to delete a definition that is still referenced outside the dead
    // region. This also keeps malformed non-dominating IR from becoming
    // structurally dangling during cleanup.
    let dead_values = dead
        .iter()
        .filter_map(|block_id| func.block(*block_id))
        .flat_map(|block| {
            block.params.iter().copied().chain(
                block
                    .insts
                    .iter()
                    .filter_map(|id| func.inst(*id).and_then(|inst| inst.result)),
            )
        });
    if dead_values.into_iter().any(|value| {
        func.uses(value)
            .iter()
            .any(|usage| !dead_inst_set.contains(&usage.inst()))
    }) {
        return false;
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_remove_dead_definition_with_external_use() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let dead = func.create_block();
        let value = func.make_int_const(dead, Type::Int32, 42);
        func.make_ret(entry, Some(value));
        func.make_ret(dead, Some(value));

        assert!(!eliminate_dead_blocks(&mut func));
        assert!(func.block(dead).is_some());
        assert!(func.value(value).is_some());
    }

    #[test]
    fn removes_unreachable_cycle_with_side_effects() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let dead_a = func.create_block();
        let dead_b = func.create_block();
        let pointer = func.add_param(Type::Pointer);
        let value = func.make_int_const(entry, Type::Int32, 0);
        let dead_value = func.make_int_const(dead_a, Type::Int32, 1);
        func.make_ret(entry, Some(value));
        func.make_store(dead_a, true, pointer, dead_value);
        func.make_jump(dead_a, dead_b, vec![]);
        func.make_jump(dead_b, dead_a, vec![]);

        assert!(eliminate_dead_blocks(&mut func));
        assert!(func.block(dead_a).is_none());
        assert!(func.block(dead_b).is_none());
        assert!(
            func.insts()
                .values()
                .all(|inst| inst.parent != dead_a && inst.parent != dead_b)
        );
    }
}
