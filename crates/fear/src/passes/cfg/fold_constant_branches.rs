use super::*;

pub fn fold_constant_branches(func: &mut FunctionDef) -> bool {
    let mut blocks = func.block_ids();
    blocks.sort_unstable();
    let mut changed = false;

    for block in blocks {
        let Some((_, term)) = terminator(func, block) else {
            continue;
        };
        let InstKind::JumpIf {
            then_block,
            else_block,
        } = term.kind
        else {
            continue;
        };
        let Some(&cond) = term.operands.first() else {
            continue;
        };
        let Some(value) = func.int_const(cond) else {
            continue;
        };
        let (target, args) = if value != 0 {
            let Some(edge) = func.edges().into_iter().find(|e| {
                e.from == block && matches!(&e.kind, EdgeKind::Then) && e.to == then_block
            }) else {
                continue;
            };
            (then_block, edge.args)
        } else {
            let Some(edge) = func.edges().into_iter().find(|e| {
                e.from == block && matches!(&e.kind, EdgeKind::Else) && e.to == else_block
            }) else {
                continue;
            };
            (else_block, edge.args)
        };

        set_terminator(func, block, InstKind::Jump(target), args);
        changed = true;
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_constant_branch_and_keeps_selected_arguments() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.make_int_const(entry, Type::Int1, 0);
        let then_value = func.make_int_const(entry, Type::Int32, 11);
        let else_value = func.make_int_const(entry, Type::Int32, 22);
        let then_block = func.create_block();
        let else_block = func.create_block();
        let then_param = func.add_block_param(then_block, Type::Int32);
        let else_param = func.add_block_param(else_block, Type::Int32);
        func.make_jumpif(
            entry,
            condition,
            then_block,
            vec![then_value],
            else_block,
            vec![else_value],
        );
        func.make_ret(then_block, Some(then_param));
        func.make_ret(else_block, Some(else_param));

        assert!(fold_constant_branches(&mut func));
        let term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(term.kind, InstKind::Jump(else_block));
        assert_eq!(term.operands, vec![else_value]);
        assert_eq!(func.block(then_block).unwrap().preds().len(), 0);
    }
}
