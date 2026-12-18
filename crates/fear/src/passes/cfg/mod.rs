use std::collections::{HashMap, HashSet, VecDeque};

use target_lexicon::Triple;

pub mod eliminate_dead_blocks;
pub mod eliminate_forwarding_blocks;
pub mod eliminate_redundant_block_params;
pub mod fold_constant_branches;
pub mod merge_blocks;
pub mod simplify_redundant_branches;
pub mod thread_jumps;

use crate::*;

pub fn cfg(m: &mut Module, f: FuncId, _triple: &Triple) -> bool {
    let Some(func) = m
        .get_function_mut(f)
        .and_then(|function| function.get_definition_mut())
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
    let id = func.get_block(block)?.term?;
    Some((id, func.get_inst(id)?.clone()))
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

pub(super) fn value_available_at(func: &FunctionDef, value: ValueId, block: BlockId) -> bool {
    if func
        .get_block(block)
        .is_some_and(|b| b.params.contains(&value))
    {
        return true;
    }
    if func
        .get_block(func.get_entry())
        .is_some_and(|b| b.params.contains(&value))
    {
        return true;
    }
    func.get_value_def_in(value) == Some(block)
}

/// Debug-only structural check. `preds`/`succs` intentionally retain one entry
/// per edge, so parallel Then/Else edges are represented twice.
pub(super) fn debug_assert_cfg(func: &FunctionDef) {
    #[cfg(debug_assertions)]
    {
        let edges = func.edges();
        let mut expected_preds: HashMap<BlockId, Vec<BlockId>> = HashMap::new();
        let mut expected_succs: HashMap<BlockId, Vec<BlockId>> = HashMap::new();
        for edge in edges {
            expected_succs.entry(edge.from).or_default().push(edge.to);
            expected_preds.entry(edge.to).or_default().push(edge.from);
        }
        for (id, block) in func.get_blocks() {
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
