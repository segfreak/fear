use super::*;

fn is_safe_to_speculate(inst: &Inst) -> bool {
    matches!(
        inst.kind,
        InstKind::IConst(_)
            | InstKind::Add
            | InstKind::Sub
            | InstKind::Mul
            | InstKind::And
            | InstKind::Or
            | InstKind::Xor
            | InstKind::Neg
            | InstKind::Not
            | InstKind::Cmp(_)
            | InstKind::Select
    ) && inst.result.is_some()
}

fn is_profitable(select_count: usize, then_cost: usize, else_cost: usize) -> bool {
    let removed_block_credit = 2 * (InstKind::Jump(0).cost() as usize + 1);
    let old_cost = InstKind::JumpIf {
        then_block: 0,
        else_block: 0,
    }
    .cost() as usize
        + 2 * InstKind::Jump(0).cost() as usize;
    let new_cost = InstKind::Jump(0).cost() as usize
        + select_count.saturating_mul(InstKind::Select.cost() as usize);
    new_cost.saturating_add(then_cost.max(else_cost))
        <= old_cost.saturating_add(removed_block_credit)
}

fn required_instructions(
    func: &FunctionDef,
    instructions: &[InstId],
    roots: &[ValueId],
) -> Option<Vec<InstId>> {
    let definitions: HashMap<_, _> = instructions
        .iter()
        .filter_map(|&id| {
            func.inst(id)
                .and_then(|inst| inst.result.map(|value| (value, id)))
        })
        .collect();
    let mut needed = HashSet::new();
    let mut values = roots.to_vec();
    while let Some(value) = values.pop() {
        let Some(&id) = definitions.get(&value) else {
            continue;
        };
        if !needed.insert(id) {
            continue;
        }
        let inst = func.inst(id)?;
        values.extend(inst.operands.iter().copied());
    }
    Some(
        instructions
            .iter()
            .copied()
            .filter(|id| needed.contains(id))
            .collect(),
    )
}

fn instruction_cost(func: &FunctionDef, instructions: &[InstId]) -> Option<usize> {
    instructions.iter().try_fold(0usize, |cost, &id| {
        Some(cost.saturating_add(func.inst(id)?.kind.cost() as usize))
    })
}

fn collect_speculatable_instructions(
    func: &FunctionDef,
    block: BlockId,
    term_id: InstId,
    predecessor: BlockId,
    idom: &std::collections::HashMap<BlockId, BlockId>,
) -> Option<Vec<InstId>> {
    let instructions = func.block(block)?.insts();
    let mut local_values = HashSet::new();
    let mut ordinary = Vec::new();

    for &id in instructions {
        if id == term_id {
            continue;
        }
        let inst = func.inst(id)?;
        if inst.parent != block || !is_safe_to_speculate(inst) {
            return None;
        }
        if inst.operands.iter().any(|&operand| {
            !local_values.contains(&operand)
                && !value_available_at_with_dom(func, operand, predecessor, idom)
        }) {
            return None;
        }
        let result = inst.result?;
        if func
            .uses(result)
            .iter()
            .any(|usage| usage.inst() != term_id && !instructions.contains(&usage.inst()))
        {
            return None;
        }
        local_values.insert(result);
        ordinary.push(id);
    }
    Some(ordinary)
}

fn edge_values_available(
    func: &FunctionDef,
    values: &[ValueId],
    arm: BlockId,
    predecessor: BlockId,
    local_insts: &[InstId],
    idom: &std::collections::HashMap<BlockId, BlockId>,
) -> bool {
    let local_values: HashSet<_> = local_insts
        .iter()
        .filter_map(|&id| func.inst(id).and_then(|inst| inst.result))
        .collect();
    values.iter().all(|&value| {
        (local_values.contains(&value) && func.value_def_in(value) == Some(arm))
            || value_available_at_with_dom(func, value, predecessor, idom)
    })
}

fn unique_select_count(
    func: &FunctionDef,
    then_values: &[ValueId],
    else_values: &[ValueId],
    params: &[ValueId],
) -> usize {
    then_values
        .iter()
        .zip(else_values)
        .zip(params)
        .filter(|((then_value, else_value), _)| then_value != else_value)
        .map(|((then_value, else_value), parameter)| {
            (func.type_of(*parameter), *then_value, *else_value)
        })
        .collect::<HashSet<_>>()
        .len()
}

/// Convert a simple diamond when both arms contain only total integer
/// operations and jump to a common merge block. Trapping and side-effecting
/// instructions are deliberately excluded from speculation.
pub fn if_convert_simple_diamond(func: &mut FunctionDef) -> bool {
    func.recompute_control_flow();
    let mut idom = crate::analysis::dom::compute_idom(func);
    let mut blocks = func.block_ids();
    blocks.sort_unstable();
    let mut changed = false;

    for predecessor in blocks {
        let Some((predecessor_term_id, branch)) = terminator(func, predecessor) else {
            continue;
        };
        let InstKind::JumpIf {
            then_block,
            else_block,
        } = branch.kind
        else {
            continue;
        };
        if then_block == else_block || then_block == predecessor || else_block == predecessor {
            continue;
        }
        let Some(&condition) = branch.operands.first() else {
            continue;
        };
        if func.type_of(condition) != Type::Int1 {
            continue;
        }
        if branch.parent != predecessor
            || branch.result.is_some()
            || branch.operands.len() != 1
            || func.block(predecessor).and_then(|block| block.term) != Some(predecessor_term_id)
        {
            continue;
        }

        let (Some(then_bb), Some(else_bb)) = (
            func.block(then_block).cloned(),
            func.block(else_block).cloned(),
        ) else {
            continue;
        };
        if !then_bb.params.is_empty() || !else_bb.params.is_empty() {
            continue;
        }
        let then_incoming: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|edge| edge.to == then_block)
            .collect();
        let else_incoming: Vec<_> = func
            .edges()
            .into_iter()
            .filter(|edge| edge.to == else_block)
            .collect();
        if then_incoming.len() != 1
            || else_incoming.len() != 1
            || then_incoming[0].from != predecessor
            || else_incoming[0].from != predecessor
            || !matches!(then_incoming[0].kind, EdgeKind::Then)
            || !matches!(else_incoming[0].kind, EdgeKind::Else)
        {
            continue;
        }

        let (Some(then_term_id), Some(else_term_id)) = (then_bb.term, else_bb.term) else {
            continue;
        };
        let (Some(then_term), Some(else_term)) = (
            func.inst(then_term_id).cloned(),
            func.inst(else_term_id).cloned(),
        ) else {
            continue;
        };
        if then_term.parent != then_block
            || else_term.parent != else_block
            || then_term.result.is_some()
            || else_term.result.is_some()
        {
            continue;
        }
        let (InstKind::Jump(then_merge), InstKind::Jump(else_merge)) =
            (&then_term.kind, &else_term.kind)
        else {
            continue;
        };
        if then_merge != else_merge
            || *then_merge == predecessor
            || *then_merge == then_block
            || *then_merge == else_block
            || *then_merge == func.entry()
        {
            continue;
        }
        let merge = *then_merge;
        let Some(merge_block) = func.block(merge).cloned() else {
            continue;
        };
        if then_term.operands.len() != merge_block.params.len()
            || else_term.operands.len() != merge_block.params.len()
            || then_term
                .operands
                .iter()
                .zip(&merge_block.params)
                .any(|(&value, &param)| func.type_of(value) != func.type_of(param))
            || else_term
                .operands
                .iter()
                .zip(&merge_block.params)
                .any(|(&value, &param)| func.type_of(value) != func.type_of(param))
        {
            continue;
        }

        let Some(then_insts) =
            collect_speculatable_instructions(func, then_block, then_term_id, predecessor, &idom)
        else {
            continue;
        };
        let Some(else_insts) =
            collect_speculatable_instructions(func, else_block, else_term_id, predecessor, &idom)
        else {
            continue;
        };
        if !edge_values_available(
            func,
            &then_term.operands,
            then_block,
            predecessor,
            &then_insts,
            &idom,
        ) || !edge_values_available(
            func,
            &else_term.operands,
            else_block,
            predecessor,
            &else_insts,
            &idom,
        ) {
            continue;
        }
        let mut then_roots = Vec::new();
        let mut else_roots = Vec::new();
        for (&then_value, &else_value) in then_term.operands.iter().zip(&else_term.operands) {
            if then_value != else_value {
                then_roots.push(then_value);
                else_roots.push(else_value);
            }
        }
        let Some(then_live) = required_instructions(func, &then_insts, &then_roots) else {
            continue;
        };
        let Some(else_live) = required_instructions(func, &else_insts, &else_roots) else {
            continue;
        };
        let (Some(then_cost), Some(else_cost)) = (
            instruction_cost(func, &then_live),
            instruction_cost(func, &else_live),
        ) else {
            continue;
        };
        if !is_profitable(
            unique_select_count(
                func,
                &then_term.operands,
                &else_term.operands,
                &merge_block.params,
            ),
            then_cost,
            else_cost,
        ) {
            continue;
        }

        for id in then_live.into_iter().chain(else_live) {
            if func.move_instruction(id, predecessor, usize::MAX).is_err() {
                return false;
            }
        }

        let mut selected_values = Vec::with_capacity(merge_block.params.len());
        let mut selections = HashMap::new();
        for (index, &parameter) in merge_block.params.iter().enumerate() {
            let then_value = then_term.operands[index];
            let else_value = else_term.operands[index];
            let selected = if then_value == else_value {
                then_value
            } else {
                let key = (func.type_of(parameter), then_value, else_value);
                if let Some(&selected) = selections.get(&key) {
                    selected
                } else {
                    let selected =
                        func.make_select(predecessor, key.0, condition, then_value, else_value);
                    let Some(selected_inst) = func.value_def(selected) else {
                        return false;
                    };
                    if func
                        .move_instruction(selected_inst, predecessor, usize::MAX)
                        .is_err()
                    {
                        return false;
                    }
                    selections.insert(key, selected);
                    selected
                }
            };
            selected_values.push(selected);
        }

        func.replace_terminator(
            predecessor,
            Inst::new(InstKind::Jump(merge), &selected_values, predecessor, None),
        );
        func.remove_block(then_block);
        func.remove_block(else_block);
        func.recompute_control_flow();
        idom = crate::analysis::dom::compute_idom(func);
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_integer_diamond_and_removes_join_forwarder() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let lhs = func.add_param(Type::Int32);
        let rhs = func.add_param(Type::Int32);
        let then_block = func.create_block();
        let else_block = func.create_block();
        let merge = func.create_block();
        let final_block = func.create_block();
        let merged = func.add_block_param(merge, Type::Int32);
        let final_value = func.add_block_param(final_block, Type::Int32);

        func.make_jumpif(entry, condition, then_block, vec![], else_block, vec![]);
        let then_value = func.make_int_add(then_block, Type::Int32, lhs, lhs);
        func.make_jump(then_block, merge, vec![then_value]);
        let else_value = func.make_int_sub(else_block, Type::Int32, rhs, rhs);
        func.make_jump(else_block, merge, vec![else_value]);
        func.make_jump(merge, final_block, vec![merged]);
        func.make_ret(final_block, Some(final_value));

        assert!(if_convert_simple_diamond(&mut func));
        assert!(func.block(then_block).is_none());
        assert!(func.block(else_block).is_none());
        while super::super::merge_blocks::merge_blocks(&mut func) {}
        assert!(func.block(merge).is_none());
        assert!(func.block(final_block).is_none());
        let block = func.block(entry).unwrap();
        assert_eq!(block.insts().len(), 4);
        let term = func.inst(block.terminator().unwrap()).unwrap();
        assert_eq!(term.kind, InstKind::Ret);
        assert_eq!(
            func.insts()
                .values()
                .filter(|inst| inst.kind == InstKind::Select)
                .count(),
            1
        );
    }

    #[test]
    fn rejects_diamond_with_side_effecting_arm() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let pointer = func.add_param(Type::Pointer);
        let value = func.add_param(Type::Int32);
        let then_block = func.create_block();
        let else_block = func.create_block();
        let merge = func.create_block();
        let merged = func.add_block_param(merge, Type::Int32);

        func.make_jumpif(entry, condition, then_block, vec![], else_block, vec![]);
        func.make_store(then_block, false, pointer, value);
        func.make_jump(then_block, merge, vec![value]);
        func.make_jump(else_block, merge, vec![value]);
        func.make_ret(merge, Some(merged));

        assert!(!if_convert_simple_diamond(&mut func));
        assert!(func.block(then_block).is_some());
        assert!(func.block(else_block).is_some());
    }

    #[test]
    fn rejects_diamond_with_potentially_trapping_division() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let dividend = func.add_param(Type::Int32);
        let divisor = func.add_param(Type::Int32);
        let then_block = func.create_block();
        let else_block = func.create_block();
        let merge = func.create_block();
        let merged = func.add_block_param(merge, Type::Int32);

        func.make_jumpif(entry, condition, then_block, vec![], else_block, vec![]);
        let quotient = func.make_int_div(then_block, true, Type::Int32, dividend, divisor);
        func.make_jump(then_block, merge, vec![quotient]);
        func.make_jump(else_block, merge, vec![dividend]);
        func.make_ret(merge, Some(merged));

        assert!(!if_convert_simple_diamond(&mut func));
        assert!(func.block(then_block).is_some());
        assert!(func.block(else_block).is_some());
    }

    #[test]
    fn rejects_edge_value_defined_in_the_other_arm() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let value = func.add_param(Type::Int32);
        let then_block = func.create_block();
        let else_block = func.create_block();
        let merge = func.create_block();
        let merged = func.add_block_param(merge, Type::Int32);

        func.make_jumpif(entry, condition, then_block, vec![], else_block, vec![]);
        let then_value = func.make_int_add(then_block, Type::Int32, value, value);
        func.make_jump(then_block, merge, vec![then_value]);
        func.make_jump(else_block, merge, vec![then_value]);
        func.make_ret(merge, Some(merged));

        assert!(!if_convert_simple_diamond(&mut func));
        assert!(func.block(then_block).is_some());
        assert!(func.block(else_block).is_some());
    }

    #[test]
    fn reuses_select_for_duplicate_parameters_and_skips_identical_inputs() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let then_value = func.add_param(Type::Int32);
        let else_value = func.add_param(Type::Int32);
        let then_block = func.create_block();
        let else_block = func.create_block();
        let merge = func.create_block();
        let first = func.add_block_param(merge, Type::Int32);
        let duplicate = func.add_block_param(merge, Type::Int32);
        let identical = func.add_block_param(merge, Type::Int32);

        func.make_jumpif(entry, condition, then_block, vec![], else_block, vec![]);
        func.make_jump(then_block, merge, vec![then_value, then_value, else_value]);
        func.make_jump(else_block, merge, vec![else_value, else_value, else_value]);
        func.make_ret(merge, Some(first));
        let _ = (duplicate, identical);

        assert!(if_convert_simple_diamond(&mut func));
        let term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(term.operands.len(), 3);
        assert_eq!(term.operands[0], term.operands[1]);
        assert_eq!(term.operands[2], else_value);
        assert_eq!(
            func.insts()
                .values()
                .filter(|inst| inst.kind == InstKind::Select)
                .count(),
            1
        );
    }

    #[test]
    fn converts_multiple_diamonds_in_one_invocation() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let first_condition = func.add_param(Type::Int1);
        let second_condition = func.add_param(Type::Int1);
        let then_value = func.add_param(Type::Int32);
        let else_value = func.add_param(Type::Int32);
        let first_branch = func.create_block();
        let first_then = func.create_block();
        let first_else = func.create_block();
        let first_merge = func.create_block();
        let second_branch = func.create_block();
        let second_then = func.create_block();
        let second_else = func.create_block();
        let second_merge = func.create_block();
        let first_result = func.add_block_param(first_merge, Type::Int32);
        let second_result = func.add_block_param(second_merge, Type::Int32);

        func.make_jump(entry, first_branch, vec![]);
        func.make_jumpif(
            first_branch,
            first_condition,
            first_then,
            vec![],
            first_else,
            vec![],
        );
        func.make_jump(first_then, first_merge, vec![then_value]);
        func.make_jump(first_else, first_merge, vec![else_value]);
        func.make_jump(first_merge, second_branch, vec![first_result]);
        func.make_jumpif(
            second_branch,
            second_condition,
            second_then,
            vec![],
            second_else,
            vec![],
        );
        func.make_jump(second_then, second_merge, vec![first_result]);
        func.make_jump(second_else, second_merge, vec![else_value]);
        func.make_ret(second_merge, Some(second_result));

        assert!(if_convert_simple_diamond(&mut func));
        for block in [first_then, first_else, second_then, second_else] {
            assert!(func.block(block).is_none());
        }
        for block in [first_branch, second_branch] {
            let term = func
                .inst(func.block(block).unwrap().terminator().unwrap())
                .unwrap();
            assert!(matches!(term.kind, InstKind::Jump(_)));
        }
    }
}
