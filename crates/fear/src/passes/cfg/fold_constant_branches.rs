use super::*;

pub fn fold_constant_branches(func: &mut FunctionDef) -> bool {
    let blocks = func.get_block_ids();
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
        let Some(value) = func.get_int_const(cond) else {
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
