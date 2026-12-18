use super::*;

/// Merge `B` into `A` only for the simple, provable case:
/// A has an unconditional edge to B; B has no parameters and exactly one
/// incoming edge; all B instructions can therefore be moved into A without
/// changing their availability or requiring block-argument substitution.
pub fn merge_blocks(func: &mut FunctionDef) -> bool {
    let blocks = func.get_block_ids();
    for pred in blocks {
        let Some((pred_term_id, pred_term)) = terminator(func, pred) else {
            continue;
        };
        let InstKind::Jump(succ) = pred_term.kind else {
            continue;
        };
        if succ == pred || succ == func.get_entry() {
            continue;
        }
        let Some(succ_block) = func.get_block(succ).cloned() else {
            continue;
        };
        if !succ_block.params.is_empty() {
            continue;
        }
        let incoming: Vec<_> = func.edges().into_iter().filter(|e| e.to == succ).collect();
        if incoming.len() != 1 || incoming[0].from != pred {
            continue;
        }
        let Some(succ_term_id) = succ_block.term else {
            continue;
        };
        let Some(succ_term) = func.get_inst(succ_term_id).cloned() else {
            continue;
        };

        let moved: Vec<_> = succ_block
            .insts
            .iter()
            .copied()
            .filter(|id| *id != succ_term_id)
            .collect();

        // Move ordinary instructions before A's existing terminator.
        if let Some(pred_block) = func.get_block_mut(pred) {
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
            if let Some(inst) = func.get_inst_mut(*id) {
                inst.parent = pred;
            }
        }

        // Preserve A's terminator instruction identity while replacing its
        // contents with B's terminator.
        func.replace_terminator(pred, succ_term);
        func.remove_inst(succ_term_id);

        if let Some(block) = func.get_block_mut(succ) {
            block.insts.clear();
            block.term = None;
            block.preds.clear();
            block.succs.clear();
        }
        func.get_blocks_mut().remove(&succ);
        func.recompute_control_flow();
        return true;
    }
    false
}
