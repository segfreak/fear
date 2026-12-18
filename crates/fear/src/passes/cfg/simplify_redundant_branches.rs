use super::*;

/// `br cond, B(args), B(args)` is equivalent to `jmp B(args)`.
/// If the argument lists differ, the branch is not redundant.
pub(crate) fn simplify_redundant_branches(func: &mut FunctionDef) -> bool {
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
        if then_block != else_block {
            continue;
        }
        let edges = func.edges();
        let then_edge = edges
            .iter()
            .find(|e| e.from == block && matches!(&e.kind, EdgeKind::Then));
        let else_edge = edges
            .iter()
            .find(|e| e.from == block && matches!(&e.kind, EdgeKind::Else));
        let (Some(t), Some(e)) = (then_edge, else_edge) else {
            continue;
        };
        if t.to != e.to || t.args != e.args {
            continue;
        }
        set_terminator(func, block, InstKind::Jump(then_block), t.args.clone());
        changed = true;
    }

    changed
}
