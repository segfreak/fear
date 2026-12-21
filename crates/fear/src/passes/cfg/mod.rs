use std::collections::{HashMap, HashSet, VecDeque};

use crate::analysis::dom::dominates;
use target_lexicon::Triple;

pub mod eliminate_dead_blocks;
pub mod eliminate_forwarding_blocks;
pub mod eliminate_redundant_block_params;
pub mod fold_constant_branches;
pub mod if_convert;
pub mod merge_blocks;
pub mod simplify_redundant_branches;
pub mod thread_jumps;

use crate::*;

pub fn cfg(m: &mut Module, f: FuncId, _triple: &Triple) -> bool {
    let Some(func) = m
        .function_mut(f)
        .and_then(|function| function.definition_mut())
    else {
        return false;
    };

    let mut any_changed = false;

    loop {
        let mut changed = false;

        changed |= fold_constant_branches::fold_constant_branches(func);
        changed |= simplify_redundant_branches::simplify_redundant_branches(func);
        changed |= eliminate_dead_blocks::eliminate_dead_blocks(func);
        changed |= merge_blocks::merge_blocks(func);
        changed |= eliminate_forwarding_blocks::eliminate_forwarding_blocks(func);
        changed |= thread_jumps::thread_jumps(func);
        changed |= if_convert::if_convert_simple_diamond(func);
        changed |= eliminate_redundant_block_params::fold_constant_block_params(func);
        changed |= eliminate_redundant_block_params::eliminate_redundant_block_params(func);

        if !changed {
            break;
        }

        any_changed = true;
        func.recompute_control_flow();
        debug_assert_cfg(func);
    }

    if any_changed {
        func.reconstruct();
        debug_assert_cfg(func);
    }

    any_changed
}

pub(super) fn terminator(func: &FunctionDef, block: BlockId) -> Option<(InstId, Inst)> {
    let id = func.block(block)?.term?;
    Some((id, func.inst(id)?.clone()))
}

pub(super) fn set_terminator(
    func: &mut FunctionDef,
    block: BlockId,
    kind: InstKind,
    operands: Vec<ValueId>,
) {
    let term = Inst {
        kind,
        operands,
        parent: block,
        result: None,
    };
    func.replace_terminator(block, term);
}

pub(super) fn value_available_at_with_dom(
    func: &FunctionDef,
    value: ValueId,
    block: BlockId,
    idom: &HashMap<BlockId, BlockId>,
) -> bool {
    let defining_block = func.value_def_in(value).or_else(|| {
        func.block_ids().into_iter().find(|&candidate| {
            func.block(candidate)
                .is_some_and(|block| block.params.contains(&value))
        })
    });
    let Some(defining_block) = defining_block else {
        return false;
    };
    dominates(defining_block, block, idom, func.entry())
}

/// Debug-only structural check. `preds`/`succs` intentionally retain one entry
/// per edge, so parallel Then/Else edges are represented twice.
pub(super) fn debug_assert_cfg(#[allow(unused)] func: &FunctionDef) {
    #[cfg(debug_assertions)]
    {
        let edges = func.edges();
        let mut expected_preds: HashMap<BlockId, Vec<BlockId>> = HashMap::new();
        let mut expected_succs: HashMap<BlockId, Vec<BlockId>> = HashMap::new();
        for edge in edges {
            expected_succs.entry(edge.from).or_default().push(edge.to);
            expected_preds.entry(edge.to).or_default().push(edge.from);
        }
        for (id, block) in func.blocks() {
            let mut preds = block.preds.clone();
            let mut succs = block.succs.clone();
            let mut expected_p = expected_preds.remove(id).unwrap_or_default();
            let mut expected_s = expected_succs.remove(id).unwrap_or_default();
            preds.sort_unstable();
            succs.sort_unstable();
            expected_p.sort_unstable();
            expected_s.sort_unstable();
            debug_assert_eq!(preds, expected_p, "stale predecessors for block {id}");
            debug_assert_eq!(succs, expected_s, "stale successors for block {id}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_values_defined_in_dominating_blocks() {
        let mut func = FunctionDef::new();
        let entry = func.entry();
        let dominating = func.create_block();
        let use_block = func.create_block();
        let value = func.make_int_const(dominating, Type::Int32, 3);
        func.make_jump(entry, dominating, vec![]);
        func.make_jump(dominating, use_block, vec![]);
        func.make_ret(use_block, Some(value));
        func.recompute_control_flow();

        let idom = crate::analysis::dom::compute_idom(&func);
        assert!(value_available_at_with_dom(&func, value, use_block, &idom));
    }
}
