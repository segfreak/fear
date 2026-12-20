use super::*;

/// Merge a single-predecessor successor into its predecessor after substituting
/// the successor's block parameters with the incoming edge arguments.
pub fn merge_blocks(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let idom = crate::analysis::dom::compute_idom(func);
    let mut blocks = func.block_ids();
    blocks.sort_unstable();
    for pred in blocks {
        let Some((pred_term_id, pred_term)) = terminator(func, pred) else {
            continue;
        };
        let InstKind::Jump(succ) = pred_term.kind else {
            continue;
        };
        if succ == pred || succ == func.entry() {
            continue;
        }
        let Some(succ_block) = func.block(succ).cloned() else {
            continue;
        };
        let incoming: Vec<_> = func.edges().into_iter().filter(|e| e.to == succ).collect();
        if incoming.len() != 1
            || incoming[0].from != pred
            || !matches!(incoming[0].kind, EdgeKind::Jump)
            || incoming[0].args.len() != succ_block.params.len()
        {
            continue;
        }
        let incoming_args = &incoming[0].args;
        if incoming_args
            .iter()
            .zip(&succ_block.params)
            .any(|(&argument, &parameter)| {
                func.type_of(argument) != func.type_of(parameter)
                    || !value_available_at_with_dom(func, argument, pred, &idom)
                    || succ_block.params.contains(&argument)
            })
        {
            continue;
        }
        let Some(succ_term_id) = succ_block.term else {
            continue;
        };
        for (&parameter, &argument) in succ_block.params.iter().zip(incoming_args) {
            if func.replace_all_uses(parameter, argument).is_err() {
                return false;
            }
        }
        if let Some(block) = func.block_mut(succ) {
            block.params.clear();
        }
        for parameter in &succ_block.params {
            func.values_mut().remove(parameter);
        }
        let Some(succ_term) = func.inst(succ_term_id).cloned() else {
            return false;
        };

        let moved: Vec<_> = succ_block
            .insts
            .iter()
            .copied()
            .filter(|id| *id != succ_term_id)
            .collect();

        // Move ordinary instructions before A's existing terminator.
        if let Some(pred_block) = func.block_mut(pred) {
            let pos = pred_block
                .insts
                .iter()
                .position(|id| *id == pred_term_id)
                .unwrap_or(pred_block.insts.len());
            for (offset, id) in moved.iter().copied().enumerate() {
                pred_block.insts.insert(pos + offset, id);
            }
        }
        for id in &moved {
            if let Some(inst) = func.inst_mut(*id) {
                inst.parent = pred;
            }
        }

        // Preserve A's terminator instruction identity while replacing its
        // contents with B's terminator.
        func.replace_terminator(pred, succ_term);
        func.remove_inst(succ_term_id);

        if let Some(block) = func.block_mut(succ) {
            block.insts.clear();
            block.term = None;
            block.preds.clear();
            block.succs.clear();
        }
        func.blocks_mut().remove(&succ);
        func.recompute_control_flow();
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_single_predecessor_block_and_substitutes_parameters() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let input = func.add_param(Type::Int32);
        let successor = func.create_block();
        let parameter = func.add_block_param(successor, Type::Int32);
        func.make_jump(entry, successor, vec![input]);
        let result = func.make_int_add(successor, Type::Int32, parameter, input);
        func.make_ret(successor, Some(result));

        assert!(merge_blocks(&mut func));
        assert!(func.block(successor).is_none());
        let term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(term.kind, InstKind::Ret);
        assert_eq!(term.operands, vec![result]);
        let result_inst = func.inst(func.value_def(result).unwrap()).unwrap();
        assert_eq!(result_inst.parent, entry);
        assert_eq!(result_inst.operands, vec![input, input]);
    }

    #[test]
    fn does_not_merge_block_with_multiple_incoming_edges() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let successor = func.create_block();
        func.make_jumpif(entry, condition, successor, vec![], successor, vec![]);
        func.make_ret(successor, None);

        assert!(!merge_blocks(&mut func));
        assert!(func.block(successor).is_some());
    }
}
