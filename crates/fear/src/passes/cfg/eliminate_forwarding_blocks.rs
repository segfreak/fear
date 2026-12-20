use super::*;

/// Remove an empty forwarding block when its sole incoming edge can be
/// redirected without moving or speculating any SSA definitions.
pub fn eliminate_forwarding_blocks(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let mut blocks = func.block_ids();
    blocks.sort_unstable();

    for block_id in blocks {
        if block_id == func.entry() {
            continue;
        }

        let Some(block) = func.block(block_id).cloned() else {
            continue;
        };

        // A forwarding block contains only its jump. Parameters are substituted
        // independently for each incoming edge below.
        if block.insts.len() != 1 {
            continue;
        }

        let Some(term_id) = block.term else {
            continue;
        };

        if block.insts[0] != term_id {
            continue;
        }

        let Some(term) = func.inst(term_id).cloned() else {
            continue;
        };

        let InstKind::Jump(target) = term.kind else {
            continue;
        };

        if target == block_id {
            continue;
        }

        let Some(target_block) = func.block(target) else {
            continue;
        };

        let target_params = target_block.params.clone();
        if !edge_arguments_match_types(func, &term.operands, &target_params) {
            continue;
        }

        let mut incoming: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|edge| edge.to == block_id)
            .collect();
        incoming.sort_by_key(|edge| {
            let kind = match edge.kind {
                EdgeKind::Jump => 0,
                EdgeKind::Then => 1,
                EdgeKind::Else => 2,
            };
            (edge.from, kind)
        });
        if incoming.is_empty() || incoming.iter().any(|edge| edge.from == block_id) {
            continue;
        }
        let idom = crate::analysis::dom::compute_idom(func);

        // If a parameter is used outside the forwarding terminator, replacing
        // it would require path-sensitive SSA rewriting rather than forwarding.
        if block
            .params
            .iter()
            .any(|&param| func.uses(param).iter().any(|usage| usage.inst() != term_id))
        {
            continue;
        }

        let mut replacements = HashMap::<InstId, Inst>::new();
        let mut legal = true;
        for edge in &incoming {
            if !edge_arguments_match_types(func, &edge.args, &block.params) {
                legal = false;
                break;
            }
            let mut outgoing_args = Vec::with_capacity(term.operands.len());
            for &value in &term.operands {
                let argument =
                    if let Some(index) = block.params.iter().position(|&param| param == value) {
                        edge.args[index]
                    } else if value_available_at_with_dom(func, value, edge.from, &idom) {
                        value
                    } else {
                        legal = false;
                        break;
                    };
                outgoing_args.push(argument);
            }
            if !legal || !edge_arguments_match_types(func, &outgoing_args, &target_params) {
                legal = false;
                break;
            }

            let Some(original_term_id) = func.block(edge.from).and_then(|pred| pred.term) else {
                legal = false;
                break;
            };
            let replacement = replacements
                .entry(original_term_id)
                .or_insert_with(|| func.inst(original_term_id).unwrap().clone());
            if replacement.parent != edge.from || replacement.result.is_some() {
                legal = false;
                break;
            }

            match (&mut replacement.kind, &edge.kind) {
                (InstKind::Jump(to), EdgeKind::Jump) if *to == block_id => {
                    *to = target;
                    replacement.operands = outgoing_args;
                }
                (InstKind::JumpIf { then_block, .. }, EdgeKind::Then)
                    if *then_block == block_id =>
                {
                    let Some(old_count) = func.block(block_id).map(|target| target.params.len())
                    else {
                        legal = false;
                        break;
                    };
                    *then_block = target;
                    replacement.operands.splice(1..1 + old_count, outgoing_args);
                }
                (
                    InstKind::JumpIf {
                        then_block,
                        else_block,
                    },
                    EdgeKind::Else,
                ) if *else_block == block_id => {
                    let Some(then_count) =
                        func.block(*then_block).map(|target| target.params.len())
                    else {
                        legal = false;
                        break;
                    };
                    let Some(old_count) = func.block(block_id).map(|target| target.params.len())
                    else {
                        legal = false;
                        break;
                    };
                    let start = 1 + then_count;
                    *else_block = target;
                    replacement
                        .operands
                        .splice(start..start + old_count, outgoing_args);
                }
                _ => {
                    legal = false;
                    break;
                }
            }
        }

        if !legal
            || replacements
                .values()
                .any(|term| !terminator_operands_are_valid(func, term))
        {
            continue;
        }
        if replacements
            .keys()
            .any(|term_id| !func.insts().contains_key(term_id))
        {
            continue;
        }

        let mut replacements: Vec<_> = replacements.into_values().collect();
        replacements.sort_by_key(|term| term.parent);
        for replacement in replacements {
            func.replace_terminator(replacement.parent, replacement);
        }
        func.recompute_control_flow();
        func.remove_block(block_id);
        func.recompute_control_flow();

        return true;
    }

    false
}

/// Checks that edge arguments match the corresponding block parameters.
fn edge_arguments_match_types(
    func: &FunctionDef,
    arguments: &[ValueId],
    parameters: &[ValueId],
) -> bool {
    arguments.len() == parameters.len()
        && arguments
            .iter()
            .zip(parameters)
            .all(
                |(&argument, &parameter)| match (func.value(argument), func.value(parameter)) {
                    (Some(argument), Some(parameter)) => argument.ty() == parameter.ty(),
                    _ => false,
                },
            )
}

/// Validates the complete operand layout of a terminator.
fn terminator_operands_are_valid(func: &FunctionDef, term: &Inst) -> bool {
    match &term.kind {
        InstKind::Jump(target) => {
            let Some(target) = func.block(*target) else {
                return false;
            };

            edge_arguments_match_types(func, &term.operands, &target.params)
        }

        InstKind::JumpIf {
            then_block,
            else_block,
        } => {
            let (Some(then_bb), Some(else_bb)) = (func.block(*then_block), func.block(*else_block))
            else {
                return false;
            };

            let Some((&condition, branch_args)) = term.operands.split_first() else {
                return false;
            };

            let then_count = then_bb.params.len();
            let else_count = else_bb.params.len();

            if branch_args.len() != then_count + else_count {
                return false;
            }

            let then_args = &branch_args[..then_count];
            let else_args = &branch_args[then_count..];

            func.value(condition).is_some()
                && edge_arguments_match_types(func, then_args, &then_bb.params)
                && edge_arguments_match_types(func, else_args, &else_bb.params)
        }

        InstKind::Ret => true,

        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwards_parameterized_block_with_multiple_predecessors() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let lhs = func.add_param(Type::Int32);
        let rhs = func.add_param(Type::Int32);
        let left = func.create_block();
        let right = func.create_block();
        let forwarding = func.create_block();
        let destination = func.create_block();
        let one = func.make_int_const(entry, Type::Int32, 1);
        let forwarded = func.add_block_param(forwarding, Type::Int32);
        let result = func.add_block_param(destination, Type::Int32);

        func.make_jumpif(entry, condition, left, vec![], right, vec![]);
        let left_value = func.make_int_add(left, Type::Int32, lhs, one);
        func.make_jump(left, forwarding, vec![left_value]);
        let right_value = func.make_int_sub(right, Type::Int32, rhs, one);
        func.make_jump(right, forwarding, vec![right_value]);
        func.make_jump(forwarding, destination, vec![forwarded]);
        func.make_ret(destination, Some(result));

        let mut changed = false;
        while eliminate_forwarding_blocks(&mut func) {
            changed = true;
        }
        assert!(changed);
        assert!(func.block(forwarding).is_none());
        let left_edge = func
            .edges()
            .into_iter()
            .find(|edge| edge.from == left)
            .unwrap();
        let right_edge = func
            .edges()
            .into_iter()
            .find(|edge| edge.from == right)
            .unwrap();
        assert_eq!(left_edge.to, destination);
        assert_eq!(left_edge.args, vec![left_value]);
        assert_eq!(right_edge.to, destination);
        assert_eq!(right_edge.args, vec![right_value]);
        assert_eq!(func.block(destination).unwrap().preds().len(), 2);
    }

    #[test]
    fn forwards_both_parallel_conditional_edges_independently() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let lhs = func.add_param(Type::Int32);
        let rhs = func.add_param(Type::Int32);
        let forwarding = func.create_block();
        let destination = func.create_block();
        let forwarded = func.add_block_param(forwarding, Type::Int32);
        let result = func.add_block_param(destination, Type::Int32);

        func.make_jumpif(
            entry,
            condition,
            forwarding,
            vec![lhs],
            forwarding,
            vec![rhs],
        );
        func.make_jump(forwarding, destination, vec![forwarded]);
        func.make_ret(destination, Some(result));

        assert!(eliminate_forwarding_blocks(&mut func));
        assert!(func.block(forwarding).is_none());
        let term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(
            term.kind,
            InstKind::JumpIf {
                then_block: destination,
                else_block: destination,
            }
        );
        assert_eq!(term.operands, vec![condition, lhs, rhs]);
        assert_eq!(func.block(destination).unwrap().preds().len(), 2);
    }

    #[test]
    fn forwards_dominating_value_from_a_different_block() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let dominating = func.create_block();
        let predecessor = func.create_block();
        let forwarding = func.create_block();
        let destination = func.create_block();
        let base = func.add_param(Type::Int32);
        let value = func.make_int_add(dominating, Type::Int32, base, base);
        let ignored = func.make_int_add(predecessor, Type::Int32, base, base);
        let parameter = func.add_block_param(destination, Type::Int32);

        func.make_jump(entry, dominating, vec![]);
        func.make_jump(dominating, predecessor, vec![]);
        func.make_jump(predecessor, forwarding, vec![]);
        func.make_jump(forwarding, destination, vec![value]);
        func.make_ret(destination, Some(parameter));
        let _ = ignored;

        assert!(eliminate_forwarding_blocks(&mut func));
        assert!(func.block(forwarding).is_none());
        let edge = func
            .edges()
            .into_iter()
            .find(|edge| edge.from == predecessor)
            .unwrap();
        assert_eq!(edge.to, destination);
        assert_eq!(edge.args, vec![value]);
    }
}
