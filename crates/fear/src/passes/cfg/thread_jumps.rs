use super::*;

/// Thread a nested conditional only when it tests exactly the same SSA value
/// and the intermediate block contains no work except its terminator.
pub fn thread_jumps(func: &mut FunctionDef) -> bool {
    let mut blocks = func.block_ids();
    blocks.sort_unstable();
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
            let Some(arm_block) = func.block(arm).cloned() else {
                continue;
            };
            if !arm_block.params.is_empty() || arm_block.insts.len() != 1 {
                continue;
            }
            let Some(arm_term_id) = arm_block.term else {
                continue;
            };
            let Some(inner) = func.inst(arm_term_id).cloned() else {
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
            let inner_then_count = func.block(inner_then).map_or(0, |b| b.params.len());
            let inner_else_count = func.block(inner_else).map_or(0, |b| b.params.len());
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
            let target_count = func.block(target).map_or(usize::MAX, |b| b.params.len());
            if args.len() != target_count {
                continue;
            }
            match &mut replacement.kind {
                InstKind::JumpIf { then_block: t, .. } if selected_then && *t == arm => {
                    let old_count = func.block(arm).map_or(0, |b| b.params.len());
                    replacement.operands.splice(1..1 + old_count, args);
                    *t = target;
                }
                InstKind::JumpIf {
                    then_block: t,
                    else_block: e,
                } if !selected_then && *e == arm => {
                    let then_count = func.block(*t).map_or(0, |b| b.params.len());
                    let old_count = func.block(arm).map_or(0, |b| b.params.len());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_identical_condition_through_taken_edge() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let value = func.add_param(Type::Int32);
        let arm = func.create_block();
        let fallback = func.create_block();
        let then_target = func.create_block();
        let else_target = func.create_block();
        let then_param = func.add_block_param(then_target, Type::Int32);
        let else_param = func.add_block_param(else_target, Type::Int32);
        func.make_jumpif(entry, condition, arm, vec![], fallback, vec![]);
        func.make_jumpif(
            arm,
            condition,
            then_target,
            vec![value],
            else_target,
            vec![value],
        );
        func.make_ret(fallback, None);
        func.make_ret(then_target, Some(then_param));
        func.make_ret(else_target, Some(else_param));

        assert!(thread_jumps(&mut func));
        let term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert!(matches!(
            term.kind,
            InstKind::JumpIf {
                then_block,
                else_block: fallback_block,
            } if then_block == then_target && fallback_block == fallback
        ));
        assert_eq!(term.operands, vec![condition, value]);
    }
}
