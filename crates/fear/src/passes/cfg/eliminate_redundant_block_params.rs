use super::*;

/// Fold a block parameter when every incoming edge supplies the same integer
/// constant. The replacement constant is defined in the destination block so
/// it dominates uses reached through every predecessor.
pub fn fold_constant_block_params(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let mut blocks = func.block_ids();
    blocks.sort_unstable();

    for block_id in blocks {
        if block_id == func.entry() {
            continue;
        }
        let Some(params) = func.block(block_id).map(|block| block.params.clone()) else {
            continue;
        };
        let edges: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|edge| edge.to == block_id)
            .collect();
        if edges.is_empty() {
            continue;
        }

        for (param_index, param) in params.iter().copied().enumerate() {
            let mut constant = None;
            let mut positions = HashMap::<InstId, Vec<usize>>::new();
            let mut valid = true;

            for edge in &edges {
                if edge.args.len() != params.len() {
                    valid = false;
                    break;
                }
                let argument = edge.args[param_index];
                if func.type_of(argument) != func.type_of(param) {
                    valid = false;
                    break;
                }
                let Some(value) = func.int_const(argument) else {
                    valid = false;
                    break;
                };
                match constant {
                    None => constant = Some(value),
                    Some(previous) if previous == value => {}
                    Some(_) => {
                        valid = false;
                        break;
                    }
                }

                let Some((term_id, term)) = terminator(func, edge.from) else {
                    valid = false;
                    break;
                };
                let position = match (&term.kind, &edge.kind) {
                    (InstKind::Jump(_), EdgeKind::Jump) => param_index,
                    (InstKind::JumpIf { then_block, .. }, EdgeKind::Then)
                        if *then_block == block_id =>
                    {
                        1 + param_index
                    }
                    (
                        InstKind::JumpIf {
                            then_block,
                            else_block,
                        },
                        EdgeKind::Else,
                    ) if *else_block == block_id => {
                        let Some(then_count) =
                            func.block(*then_block).map(|block| block.params.len())
                        else {
                            valid = false;
                            break;
                        };
                        1 + then_count + param_index
                    }
                    _ => {
                        valid = false;
                        break;
                    }
                };
                if position >= term.operands.len() {
                    valid = false;
                    break;
                }
                positions.entry(term_id).or_default().push(position);
            }

            let Some(constant) = constant.filter(|_| valid) else {
                continue;
            };
            let Some(first_inst) = func
                .block(block_id)
                .and_then(|block| block.insts.first())
                .copied()
            else {
                continue;
            };

            let replacement = func.make_int_const(block_id, func.type_of(param), constant);
            let replacement_inst = func
                .value_def(replacement)
                .expect("constant has a definition");
            func.move_inst_before(replacement_inst, block_id, first_inst);

            func.block_mut(block_id)
                .expect("destination block must exist")
                .params
                .remove(param_index);
            func.replace_all_uses(param, replacement)
                .expect("constant replacement must preserve parameter type");

            let mut positions: Vec<_> = positions.into_iter().collect();
            positions.sort_by_key(|(term_id, _)| *term_id);
            for (term_id, positions) in positions {
                let Some(mut term) = func.inst(term_id).cloned() else {
                    continue;
                };
                let mut positions = positions;
                positions.sort_unstable();
                positions.dedup();
                for position in positions.iter().rev() {
                    term.operands.remove(*position);
                }
                func.replace_terminator(term.parent, term);
            }

            func.values_mut().remove(&param);
            func.recompute_control_flow();
            return true;
        }
    }
    false
}

/// Eliminate a block parameter only when every incoming edge supplies the
/// same value (ignoring self-loop occurrences of the parameter itself).
/// Every incoming edge is enumerated independently, including parallel
/// Then/Else edges from the same predecessor.
pub fn eliminate_redundant_block_params(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let idom = crate::analysis::dom::compute_idom(func);
    let mut blocks = func.block_ids();
    blocks.sort_unstable();
    for block_id in blocks {
        if block_id == func.entry() {
            continue;
        }
        let Some(params) = func.block(block_id).map(|b| b.params.clone()) else {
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
                        let then_count = func.block(then_block).map_or(0, |b| b.params.len());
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
                if func.type_of(arg) != func.type_of(param) {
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
                .block(block_id)
                .is_some_and(|b| b.params.contains(&replacement))
                || func.value_def_in(replacement) == Some(block_id)
                || edges
                    .iter()
                    .any(|edge| !value_available_at_with_dom(func, replacement, edge.from, &idom))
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
                        1 + func.block(then_block).map_or(0, |b| b.params.len()) + param_index
                    }
                };
                edits.entry(term_id).or_default().push(position);
            }
            if !valid {
                continue;
            }
            for (term_id, positions) in &mut edits {
                let Some(term) = func.inst(*term_id) else {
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
            if let Some(block) = func.block_mut(block_id) {
                block.params.remove(param_index);
            }
            func.replace_all_uses(param, replacement)
                .expect("cannot replace uses");

            let mut edits: Vec<_> = edits.into_iter().collect();
            edits.sort_by_key(|(term_id, _)| *term_id);
            for (term_id, positions) in edits {
                let Some(mut new) = func.inst(term_id).cloned() else {
                    continue;
                };
                for position in positions.into_iter().rev() {
                    new.operands.remove(position);
                }
                func.replace_terminator(new.parent, new);
            }

            func.values_mut().remove(&param);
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
    fn folds_equal_constants_on_parallel_edges() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let constant_a = func.make_int_const(entry, Type::Int32, 19);
        let constant_b = func.make_int_const(entry, Type::Int32, 19);
        let merge = func.create_block();
        let parameter = func.add_block_param(merge, Type::Int32);
        func.make_jumpif(
            entry,
            condition,
            merge,
            vec![constant_a],
            merge,
            vec![constant_b],
        );
        func.make_ret(merge, Some(parameter));

        assert!(fold_constant_block_params(&mut func));
        assert!(func.block(merge).unwrap().params().is_empty());
        let entry_term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(entry_term.operands, vec![condition]);
        let returned = func
            .inst(func.block(merge).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(func.int_const(returned.operands[0]), Some(19));
        assert_use_def_consistent(&func);
    }

    #[test]
    fn preserves_parameter_when_incoming_constants_differ() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let constant_a = func.make_int_const(entry, Type::Int32, 19);
        let constant_b = func.make_int_const(entry, Type::Int32, 20);
        let merge = func.create_block();
        let parameter = func.add_block_param(merge, Type::Int32);
        func.make_jumpif(
            entry,
            condition,
            merge,
            vec![constant_a],
            merge,
            vec![constant_b],
        );
        func.make_ret(merge, Some(parameter));

        assert!(!fold_constant_block_params(&mut func));
        assert_eq!(func.block(merge).unwrap().params(), &vec![parameter]);
    }
}

#[cfg(test)]
fn assert_use_def_consistent(func: &FunctionDef) {
    for (&inst_id, inst) in func.insts() {
        for (index, &operand) in inst.operands.iter().enumerate() {
            assert!(
                func.uses(operand)
                    .iter()
                    .any(|usage| { usage.inst() == inst_id && usage.index() as usize == index })
            );
        }
    }
    for (&value, data) in func.values() {
        for usage in data.uses() {
            assert_eq!(
                func.inst(usage.inst()).unwrap().operands[usage.index() as usize],
                value
            );
        }
    }
}
