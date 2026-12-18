use super::*;

/// Remove an empty forwarding block only when its outgoing arguments are
/// already available in its sole predecessor. This avoids speculative SSA
/// use motion and avoids the ambiguous `redirect_edge(from, old, ...)` API.
pub fn eliminate_forwarding_blocks(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let blocks = func.get_block_ids();

    for block_id in blocks {
        if block_id == func.get_entry() {
            continue;
        }
        let Some(block) = func.get_block(block_id).cloned() else {
            continue;
        };
        if !block.params.is_empty() || block.insts.len() != 1 {
            continue;
        }
        let Some(term_id) = block.term else {
            continue;
        };
        let Some(term) = func.get_inst(term_id).cloned() else {
            continue;
        };
        let InstKind::Jump(target) = term.kind else {
            continue;
        };
        let incoming: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|e| e.to == block_id)
            .collect();
        if incoming.len() != 1 {
            continue;
        }
        let edge = incoming[0].clone();
        let pred = edge.from;
        if pred == block_id || target == block_id {
            // Self-loops are not forwarding opportunities.
            continue;
        }
        if term
            .operands
            .iter()
            .any(|v| !value_available_at(func, *v, pred))
        {
            continue;
        }

        let Some((_, pred_term)) = terminator(func, pred) else {
            continue;
        };
        let mut replacement = pred_term.clone();
        let target_params = func.get_block(target).map_or(0, |b| b.params.len());
        if term.operands.len() != target_params {
            continue;
        }
        match (&mut replacement.kind, &edge.kind) {
            (InstKind::Jump(to), EdgeKind::Jump) if *to == block_id => {
                *to = target;
                replacement.operands = term.operands.clone();
            }
            (InstKind::JumpIf { then_block, .. }, EdgeKind::Then) if *then_block == block_id => {
                *then_block = target;
                replacement.operands.splice(1..1, term.operands.clone());
            }
            (
                InstKind::JumpIf {
                    then_block,
                    else_block,
                },
                EdgeKind::Else,
            ) if *else_block == block_id => {
                let then_params = func.get_block(*then_block).map_or(0, |b| b.params.len());
                let old_else_params = block.params.len();
                let start = 1 + then_params;
                replacement
                    .operands
                    .splice(start..start + old_else_params, term.operands.clone());
                *else_block = target;
            }
            _ => continue,
        }
        func.replace_terminator(pred, replacement);
        func.remove_block(block_id);
        func.recompute_control_flow();
        return true;
    }
    false
}
