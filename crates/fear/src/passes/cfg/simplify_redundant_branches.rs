use super::*;

/// `br cond, B(args), B(args)` is equivalent to `jmp B(args)`.
/// If the argument lists differ, the branch is not redundant.
pub(crate) fn simplify_redundant_branches(func: &mut FunctionDef) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_identical_edges_with_unconditional_jump() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let value = func.add_param(Type::Int32);
        let target = func.create_block();
        let parameter = func.add_block_param(target, Type::Int32);
        func.make_jumpif(entry, condition, target, vec![value], target, vec![value]);
        func.make_ret(target, Some(parameter));

        assert!(simplify_redundant_branches(&mut func));
        let term = func
            .inst(func.block(entry).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(term.kind, InstKind::Jump(target));
        assert_eq!(term.operands, vec![value]);
    }

    #[test]
    fn preserves_edges_when_arguments_differ() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let condition = func.add_param(Type::Int1);
        let lhs = func.add_param(Type::Int32);
        let rhs = func.add_param(Type::Int32);
        let target = func.create_block();
        let parameter = func.add_block_param(target, Type::Int32);
        func.make_jumpif(entry, condition, target, vec![lhs], target, vec![rhs]);
        func.make_ret(target, Some(parameter));

        assert!(!simplify_redundant_branches(&mut func));
        assert!(matches!(
            func.inst(func.block(entry).unwrap().terminator().unwrap())
                .unwrap()
                .kind,
            InstKind::JumpIf { .. }
        ));
    }
}
