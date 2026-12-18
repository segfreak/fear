use super::*;

/// Thread a nested conditional only when it tests exactly the same SSA value
/// and the intermediate block contains no work except its terminator.
pub fn thread_jumps(func: &mut FunctionDef) -> bool {
    let blocks = func.get_block_ids();
    for pred in blocks {
        let Some((_, outer)) = terminator(func, pred) else {
            continue;
        };
        let InstKind::JumpIf {
            then_block,
            else_block,
        } = outer.kind
        else {
            continue;
        };
        let Some(&outer_cond) = outer.operands.first() else {
            continue;
        };

        for (arm, selected_then) in [(then_block, true), (else_block, false)] {
            let Some(arm_block) = func.get_block(arm).cloned() else {
                continue;
            };
            if !arm_block.params.is_empty() || arm_block.insts.len() != 1 {
                continue;
            }
            let Some(arm_term_id) = arm_block.term else {
                continue;
            };
            let Some(inner) = func.get_inst(arm_term_id).cloned() else {
                continue;
            };
            let InstKind::JumpIf {
                then_block: inner_then,
                else_block: inner_else,
            } = inner.kind
            else {
                continue;
            };
            if inner.operands.first().copied() != Some(outer_cond) {
                continue;
            }
            let inner_then_count = func.get_block(inner_then).map_or(0, |b| b.params.len());
            let inner_else_count = func.get_block(inner_else).map_or(0, |b| b.params.len());
            if inner.operands.len() != 1 + inner_then_count + inner_else_count {
                continue;
            }
            let (target, args) = if selected_then {
                (inner_then, inner.operands[1..1 + inner_then_count].to_vec())
            } else {
                (inner_else, inner.operands[1 + inner_then_count..].to_vec())
            };

            let Some((_, mut replacement)) = terminator(func, pred) else {
                continue;
            };
            let target_count = func
                .get_block(target)
                .map_or(usize::MAX, |b| b.params.len());
            if args.len() != target_count {
                continue;
            }
            match &mut replacement.kind {
                InstKind::JumpIf { then_block: t, .. } if selected_then && *t == arm => {
                    let old_count = func.get_block(arm).map_or(0, |b| b.params.len());
                    replacement.operands.splice(1..1 + old_count, args);
                    *t = target;
                }
                InstKind::JumpIf {
                    then_block: t,
                    else_block: e,
                } if !selected_then && *e == arm => {
                    let then_count = func.get_block(*t).map_or(0, |b| b.params.len());
                    let old_count = func.get_block(arm).map_or(0, |b| b.params.len());
                    let start = 1 + then_count;
                    replacement.operands.splice(start..start + old_count, args);
                    *e = target;
                }
                _ => continue,
            }
            func.replace_terminator(pred, replacement);
            func.recompute_control_flow();
            return true;
        }
    }
    false
}
