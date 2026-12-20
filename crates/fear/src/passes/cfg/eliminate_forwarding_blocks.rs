use super::*;

/// Remove an empty forwarding block when its sole incoming edge can be
/// redirected without moving or speculating any SSA definitions.
pub fn eliminate_forwarding_blocks(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();

    for block_id in func.block_ids() {
        if block_id == func.entry() {
            continue;
        }

        let Some(block) = func.block(block_id).cloned() else {
            continue;
        };

        // A forwarding block has no parameters and contains only its jump.
        if !block.params.is_empty() || block.insts.len() != 1 {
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

        if !edge_arguments_match_types(
            func,
            &term.operands,
            &target_params,
        ) {
            continue;
        }

        let incoming: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|edge| edge.to == block_id)
            .collect();

        // Require exactly one incoming edge.
        if incoming.len() != 1 {
            continue;
        }

        let edge = &incoming[0];
        let pred = edge.from;

        if pred == block_id {
            continue;
        }

        // Every outgoing argument must already be available in the predecessor.
        if term
            .operands
            .iter()
            .any(|&value| !value_available_at(func, value, pred))
        {
            continue;
        }

        let Some((pred_term_id, mut replacement)) = terminator(func, pred) else {
            continue;
        };

        if replacement.parent != pred || replacement.result.is_some() {
            continue;
        }

        // Validate the predecessor terminator layout before calculating splice ranges.
        let (then_count, else_count) = match &replacement.kind {
            InstKind::Jump(_) => (0, 0),

            InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let (Some(then_bb), Some(else_bb)) = (
                    func.block(*then_block),
                    func.block(*else_block),
                ) else {
                    continue;
                };

                (
                    then_bb.params.len(),
                    else_bb.params.len(),
                )
            }

            _ => continue,
        };

        match &replacement.kind {
            InstKind::Jump(_)
                if !matches!(&edge.kind, EdgeKind::Jump) =>
            {
                continue;
            }

            InstKind::JumpIf { .. }
                if replacement.operands.len() != 1 + then_count + else_count =>
            {
                continue;
            }

            InstKind::JumpIf { .. }
                if !matches!(&edge.kind, EdgeKind::Then | EdgeKind::Else) =>
            {
                continue;
            }

            _ => {}
        }

        // Redirect the selected edge and replace only its arguments.
        let redirected = match (&mut replacement.kind, &edge.kind) {
            (InstKind::Jump(to), EdgeKind::Jump)
                if *to == block_id =>
            {
                *to = target;
                replacement.operands = term.operands.clone();
                true
            }

            (InstKind::JumpIf { then_block, .. }, EdgeKind::Then)
                if *then_block == block_id =>
            {
                *then_block = target;

                replacement
                    .operands
                    .splice(
                        1..1 + then_count,
                        term.operands.clone(),
                    );

                true
            }

            (InstKind::JumpIf { else_block, .. }, EdgeKind::Else)
                if *else_block == block_id =>
            {
                *else_block = target;

                let start = 1 + then_count;

                replacement
                    .operands
                    .splice(
                        start..start + else_count,
                        term.operands.clone(),
                    );

                true
            }

            _ => false,
        };

        if !redirected {
            continue;
        }

        // Validate all resulting edges, including the untouched branch.
        if !terminator_operands_are_valid(func, &replacement) {
            continue;
        }

        // The predecessor terminator must still be the one we inspected.
        if func.block(pred).and_then(|b| b.term) != Some(pred_term_id) {
            continue;
        }

        func.replace_terminator(pred, replacement);
        func.recompute_control_flow();

        // The only incoming edge was redirected, so the block is now unreachable.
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
            .all(|(&argument, &parameter)| {
                match (
                    func.value(argument),
                    func.value(parameter),
                ) {
                    (Some(argument), Some(parameter)) => {
                        argument.ty() == parameter.ty()
                    }
                    _ => false,
                }
            })
}

/// Validates the complete operand layout of a terminator.
fn terminator_operands_are_valid(
    func: &FunctionDef,
    term: &Inst,
) -> bool {
    match &term.kind {
        InstKind::Jump(target) => {
            let Some(target) = func.block(*target) else {
                return false;
            };

            edge_arguments_match_types(
                func,
                &term.operands,
                &target.params,
            )
        }

        InstKind::JumpIf {
            then_block,
            else_block,
        } => {
            let (Some(then_bb), Some(else_bb)) = (
                func.block(*then_block),
                func.block(*else_block),
            ) else {
                return false;
            };

            let Some((&condition, branch_args)) =
                term.operands.split_first()
            else {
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
                && edge_arguments_match_types(
                    func,
                    then_args,
                    &then_bb.params,
                )
                && edge_arguments_match_types(
                    func,
                    else_args,
                    &else_bb.params,
                )
        }

        InstKind::Ret => true,

        _ => false,
    }
}