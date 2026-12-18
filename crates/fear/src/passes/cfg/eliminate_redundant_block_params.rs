use super::*;

/// Eliminate a block parameter only when every incoming edge supplies the
/// same value (ignoring self-loop occurrences of the parameter itself).
/// Every incoming edge is enumerated independently, including parallel
/// Then/Else edges from the same predecessor.
pub fn eliminate_redundant_block_params(func: &mut FunctionDef) -> bool {
    let blocks = func.get_block_ids();
    for block_id in blocks {
        if block_id == func.get_entry() {
            continue;
        }
        let Some(params) = func.get_block(block_id).map(|b| b.params.clone()) else {
            continue;
        };
        if params.is_empty() {
            continue;
        }
        let edges: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|e| e.to == block_id)
            .collect();
        if edges.is_empty() {
            continue;
        }

        for (param_index, param) in params.iter().copied().enumerate() {
            let mut replacement = None;
            let mut valid = true;
            for edge in &edges {
                let Some((_, term)) = terminator(func, edge.from) else {
                    valid = false;
                    break;
                };
                let arg = match &edge.kind {
                    EdgeKind::Jump => term.operands.get(param_index),
                    EdgeKind::Then => term.operands.get(1 + param_index),
                    EdgeKind::Else => {
                        let InstKind::JumpIf { then_block, .. } = term.kind else {
                            valid = false;
                            break;
                        };
                        let then_count = func.get_block(then_block).map_or(0, |b| b.params.len());
                        term.operands.get(1 + then_count + param_index)
                    }
                };
                let Some(&arg) = arg else {
                    valid = false;
                    break;
                };
                if arg == param {
                    continue;
                }
                if func.get_type_of(arg) != func.get_type_of(param) {
                    valid = false;
                    break;
                }
                match replacement {
                    None => replacement = Some(arg),
                    Some(old) if old == arg => {}
                    Some(_) => {
                        valid = false;
                        break;
                    }
                }
            }
            let Some(replacement) = replacement else {
                continue;
            };
            if !valid || replacement == param {
                continue;
            }
            // A value defined by this block cannot be used on all of its
            // incoming edges. Entry parameters and values defined elsewhere
            // are the only admissible replacements here.
            if func
                .get_block(block_id)
                .is_some_and(|b| b.params.contains(&replacement))
                || func.get_value_def_in(replacement) == Some(block_id)
            {
                continue;
            }

            // Gather and validate operand positions against the old layout.
            let mut edits: HashMap<InstId, Vec<usize>> = HashMap::new();
            for edge in &edges {
                let Some((term_id, term)) = terminator(func, edge.from) else {
                    valid = false;
                    break;
                };
                let position = match &edge.kind {
                    EdgeKind::Jump => param_index,
                    EdgeKind::Then => 1 + param_index,
                    EdgeKind::Else => {
                        let InstKind::JumpIf { then_block, .. } = term.kind else {
                            valid = false;
                            break;
                        };
                        1 + func.get_block(then_block).map_or(0, |b| b.params.len()) + param_index
                    }
                };
                edits.entry(term_id).or_default().push(position);
            }
            if !valid {
                continue;
            }
            for (term_id, positions) in &mut edits {
                let Some(term) = func.get_inst(*term_id) else {
                    valid = false;
                    break;
                };
                positions.sort_unstable();
                positions.dedup();
                if positions
                    .iter()
                    .any(|position| *position >= term.operands.len())
                {
                    valid = false;
                    break;
                }
            }
            if !valid {
                continue;
            }

            // Change the parameter list first: replace_terminator validates
            // edge arity against the current target parameter counts.
            if let Some(block) = func.get_block_mut(block_id) {
                block.params.remove(param_index);
            }
            func.replace_uses(param, replacement);

            for (term_id, positions) in edits {
                let Some(mut new) = func.get_inst(term_id).cloned() else {
                    continue;
                };
                for position in positions.into_iter().rev() {
                    new.operands.remove(position);
                }
                func.replace_terminator(new.parent, new);
            }

            func.get_values_mut().remove(&param);
            func.recompute_control_flow();
            return true;
        }
    }
    false
}
