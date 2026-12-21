use crate::*;
use std::collections::{HashMap, HashSet};
use target_lexicon::Triple;

#[derive(Debug, Clone, Copy)]
pub struct InlinerSettings {
    max_inline_instructions: usize,
    max_inline_blocks: usize,
    max_caller_growth: usize,
    max_inline_rounds: usize,
}

impl Default for InlinerSettings {
    fn default() -> Self {
        Self {
            max_inline_instructions: 24,
            max_inline_blocks: 8,
            max_caller_growth: 48,
            max_inline_rounds: 3,
        }
    }
}

fn call_graph(module: &Module) -> HashMap<FuncId, Vec<FuncId>> {
    let mut graph = HashMap::new();
    for (&function_id, function) in &module.functions {
        let mut callees = function
            .definition()
            .into_iter()
            .flat_map(|definition| definition.insts().values())
            .filter_map(|inst| match inst.kind {
                InstKind::Call(callee) => Some(callee),
                _ => None,
            })
            .collect::<Vec<_>>();
        callees.sort_unstable();
        callees.dedup();
        graph.insert(function_id, callees);
    }
    graph
}

fn recursive_functions(graph: &HashMap<FuncId, Vec<FuncId>>) -> HashSet<FuncId> {
    struct Tarjan<'a> {
        graph: &'a HashMap<FuncId, Vec<FuncId>>,
        next_index: usize,
        indices: HashMap<FuncId, usize>,
        low_links: HashMap<FuncId, usize>,
        stack: Vec<FuncId>,
        on_stack: HashSet<FuncId>,
        recursive: HashSet<FuncId>,
    }

    fn visit(node: FuncId, state: &mut Tarjan<'_>) {
        let index = state.next_index;
        state.next_index += 1;
        state.indices.insert(node, index);
        state.low_links.insert(node, index);
        state.stack.push(node);
        state.on_stack.insert(node);

        for &successor in state.graph.get(&node).into_iter().flatten() {
            if !state.graph.contains_key(&successor) {
                continue;
            }
            if !state.indices.contains_key(&successor) {
                visit(successor, state);
                let successor_low = state.low_links[&successor];
                state
                    .low_links
                    .entry(node)
                    .and_modify(|low| *low = (*low).min(successor_low));
            } else if state.on_stack.contains(&successor) {
                let successor_index = state.indices[&successor];
                state
                    .low_links
                    .entry(node)
                    .and_modify(|low| *low = (*low).min(successor_index));
            }
        }

        if state.low_links[&node] != state.indices[&node] {
            return;
        }

        let mut component = Vec::new();
        loop {
            let member = state.stack.pop().expect("Tarjan stack must be nonempty");
            state.on_stack.remove(&member);
            component.push(member);
            if member == node {
                break;
            }
        }

        let self_recursive = component.len() == 1
            && state
                .graph
                .get(&node)
                .is_some_and(|callees| callees.contains(&node));
        if component.len() > 1 || self_recursive {
            state.recursive.extend(component);
        }
    }

    let mut state = Tarjan {
        graph,
        next_index: 0,
        indices: HashMap::new(),
        low_links: HashMap::new(),
        stack: Vec::new(),
        on_stack: HashSet::new(),
        recursive: HashSet::new(),
    };

    let mut nodes: Vec<_> = graph.keys().copied().collect();
    nodes.sort_unstable();
    for node in nodes {
        if !state.indices.contains_key(&node) {
            visit(node, &mut state);
        }
    }
    state.recursive
}

fn reachable_blocks(definition: &FunctionDef) -> Vec<BlockId> {
    definition.compute_rpo()
}

fn inline_cost(settings: &InlinerSettings, definition: &FunctionDef) -> Option<(usize, usize)> {
    let blocks = reachable_blocks(definition);
    if blocks.is_empty() || blocks.len() > settings.max_inline_blocks {
        return None;
    }
    let instruction_count = blocks
        .iter()
        .map(|&block| {
            definition
                .block(block)
                .into_iter()
                .flat_map(|block| block.insts())
                .filter(|&&id| {
                    definition
                        .inst(id)
                        .is_some_and(|inst| !inst.kind.is_terminator())
                })
                .count()
        })
        .sum::<usize>();
    (instruction_count <= settings.max_inline_instructions)
        .then_some((instruction_count, blocks.len()))
}

fn has_reachable_return(definition: &FunctionDef) -> bool {
    reachable_blocks(definition).iter().any(|&block| {
        definition
            .block(block)
            .and_then(|block| block.term)
            .and_then(|term| definition.inst(term))
            .is_some_and(|inst| matches!(inst.kind, InstKind::Ret))
    })
}

fn cloneable_body(definition: &FunctionDef) -> bool {
    let order = reachable_blocks(definition);
    let Some(&entry) = order.first() else {
        return false;
    };
    if entry != definition.entry() {
        return false;
    }
    let reachable: HashSet<_> = order.iter().copied().collect();
    let mut values = HashSet::new();
    for &block_id in &order {
        let Some(block) = definition.block(block_id) else {
            return false;
        };
        values.extend(block.params.iter().copied());
        for &inst_id in &block.insts {
            let Some(inst) = definition.inst(inst_id) else {
                return false;
            };
            if let Some(result) = inst.result {
                values.insert(result);
            }
        }
    }

    for &block_id in &order {
        let Some(block) = definition.block(block_id) else {
            return false;
        };
        let Some(term_id) = block.term else {
            return false;
        };
        let Some(term) = definition.inst(term_id) else {
            return false;
        };
        let targets_valid = match term.kind {
            InstKind::Ret => true,
            InstKind::Jump(target) => reachable.contains(&target),
            InstKind::JumpIf {
                then_block,
                else_block,
            } => reachable.contains(&then_block) && reachable.contains(&else_block),
            _ => false,
        };
        if !targets_valid
            || term
                .operands
                .iter()
                .any(|operand| !values.contains(operand))
        {
            return false;
        }
        if block.insts.last() != Some(&term_id) {
            return false;
        }
    }
    true
}

fn legal_call(
    settings: &InlinerSettings,
    caller: &Function,
    caller_definition: &FunctionDef,
    call_id: InstId,
    callee_id: FuncId,
    callee: &Function,
    callee_definition: &FunctionDef,
    recursive: &HashSet<FuncId>,
) -> Option<(usize, Vec<ValueId>, BlockId)> {
    if recursive.contains(&callee_id)
        || caller.calling_convention != callee.calling_convention
        || !has_reachable_return(callee_definition)
        || !cloneable_body(callee_definition)
    {
        return None;
    }
    let call = caller_definition.inst(call_id)?;
    if !matches!(call.kind, InstKind::Call(id) if id == callee_id) {
        return None;
    }
    if call.operands.len() != callee.signature.params.len()
        || call
            .operands
            .iter()
            .zip(&callee.signature.params)
            .any(|(&argument, &parameter)| caller_definition.type_of(argument) != parameter)
    {
        return None;
    }
    match (callee.signature.returns.is_void(), call.result) {
        (true, None) => {}
        (false, Some(result)) if caller_definition.type_of(result) == callee.signature.returns => {}
        _ => return None,
    }
    let (cost, _) = inline_cost(settings, callee_definition)?;
    let block = call.parent;
    Some((cost.max(1), call.operands.clone(), block))
}

fn remap_operand(value: ValueId, values: &HashMap<ValueId, ValueId>) -> Option<ValueId> {
    values.get(&value).copied()
}

fn clone_body_into(
    caller: &mut FunctionDef,
    callee: &FunctionDef,
    arguments: &[ValueId],
    continuation: BlockId,
    call_block: BlockId,
    return_param: Option<ValueId>,
) -> bool {
    macro_rules! reject {
        ($reason:literal) => {{
            #[cfg(test)]
            eprintln!("inline clone rejected: {}", $reason);
            return false;
        }};
    }
    let order = reachable_blocks(callee);
    let Some(&entry) = order.first() else {
        reject!("no reachable entry");
    };
    let mut blocks = HashMap::new();
    let mut values = HashMap::new();

    for &old_block in &order {
        let new_block = caller.create_block();
        blocks.insert(old_block, new_block);
        let Some(old) = callee.block(old_block) else {
            reject!("missing source block while creating block map");
        };
        for &old_param in &old.params {
            let new_param = caller.add_block_param(new_block, callee.type_of(old_param));
            values.insert(old_param, new_param);
        }
    }
    if callee.entry() != entry {
        reject!("RPO does not begin at entry");
    }
    if caller.block(call_block).is_none() {
        reject!("missing caller block");
    }

    for &old_block in &order {
        let Some(old) = callee.block(old_block) else {
            reject!("missing source block while cloning instructions");
        };
        let new_block = blocks[&old_block];
        let Some(term_id) = old.term else {
            reject!("source block lacks terminator");
        };

        for &old_inst_id in &old.insts {
            if old_inst_id == term_id {
                continue;
            }
            let Some(old_inst) = callee.inst(old_inst_id) else {
                reject!("missing source instruction");
            };
            let Some(operands) = old_inst
                .operands
                .iter()
                .map(|&operand| remap_operand(operand, &values))
                .collect::<Option<Vec<_>>>()
            else {
                reject!("unmapped instruction operand");
            };
            let result_ty = old_inst
                .result
                .map_or(Type::Void, |result| callee.type_of(result));
            let (_, result) =
                caller.append_inst_base(new_block, old_inst.kind.clone(), result_ty, operands);
            match (old_inst.result, result) {
                (Some(old_result), Some(new_result)) => {
                    values.insert(old_result, new_result);
                }
                (None, None) => {}
                _ => reject!("source/result mismatch"),
            }
        }
    }

    for &old_block in &order {
        let Some(old) = callee.block(old_block) else {
            reject!("missing source block while cloning terminators");
        };
        let Some(term_id) = old.term else {
            reject!("source block lacks terminator during terminator clone");
        };
        let Some(term) = callee.inst(term_id) else {
            reject!("missing source terminator");
        };
        let new_block = blocks[&old_block];
        match term.kind {
            InstKind::Ret => {
                let operands = if let Some(&return_value) = term.operands.first() {
                    let Some(mapped) = remap_operand(return_value, &values) else {
                        reject!("unmapped return value");
                    };
                    if return_param.is_none() {
                        reject!("nonvoid return without continuation argument");
                    }
                    vec![mapped]
                } else if return_param.is_some() {
                    reject!("void return with continuation argument");
                } else {
                    Vec::new()
                };
                caller.make_jump(new_block, continuation, operands);
            }
            InstKind::Jump(target) => {
                let Some(&new_target) = blocks.get(&target) else {
                    reject!("unmapped jump target");
                };
                let Some(operands) = term
                    .operands
                    .iter()
                    .map(|&operand| remap_operand(operand, &values))
                    .collect::<Option<Vec<_>>>()
                else {
                    reject!("unmapped jump argument");
                };
                caller.make_jump(new_block, new_target, operands);
            }
            InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let (Some(&new_then), Some(&new_else)) =
                    (blocks.get(&then_block), blocks.get(&else_block))
                else {
                    reject!("unmapped conditional branch target");
                };
                let Some(operands) = term
                    .operands
                    .iter()
                    .map(|&operand| remap_operand(operand, &values))
                    .collect::<Option<Vec<_>>>()
                else {
                    reject!("unmapped conditional branch argument");
                };
                let Some((&condition, arguments)) = operands.split_first() else {
                    reject!("conditional branch has no condition");
                };
                let then_count = callee
                    .block(then_block)
                    .map_or(0, |block| block.params.len());
                let else_count = callee
                    .block(else_block)
                    .map_or(0, |block| block.params.len());
                if arguments.len() != then_count + else_count {
                    reject!("conditional branch argument arity mismatch");
                }
                caller.make_jumpif(
                    new_block,
                    condition,
                    new_then,
                    arguments[..then_count].to_vec(),
                    new_else,
                    arguments[then_count..].to_vec(),
                );
            }
            _ => reject!("unsupported terminator"),
        }
    }

    let Some(&new_entry) = blocks.get(&entry) else {
        reject!("missing cloned entry block");
    };
    caller.make_jump(call_block, new_entry, arguments.to_vec());
    true
}

fn inline_call(
    caller: &mut FunctionDef,
    call_id: InstId,
    callee: &FunctionDef,
    arguments: &[ValueId],
    call_block: BlockId,
    return_type: Type,
) -> bool {
    let Some(call) = caller.inst(call_id).cloned() else {
        return false;
    };
    let Some(call_index) = caller
        .block(call_block)
        .and_then(|block| block.insts.iter().position(|&id| id == call_id))
    else {
        return false;
    };

    let continuation = caller.create_block();
    let return_param = if return_type.is_void() {
        None
    } else {
        Some(caller.add_block_param(continuation, return_type))
    };
    let Some(block) = caller.block(call_block) else {
        return false;
    };
    let suffix = block.insts[call_index + 1..].to_vec();
    let continuation_term = suffix.last().copied().filter(|&id| {
        caller
            .inst(id)
            .is_some_and(|inst| inst.kind.is_terminator())
    });
    {
        let block = caller.block_mut(call_block).unwrap();
        block.insts.truncate(call_index + 1);
        block.term = None;
    }
    {
        let continuation_block = caller.block_mut(continuation).unwrap();
        continuation_block.insts = suffix.clone();
        continuation_block.term = continuation_term;
    }
    for inst_id in suffix {
        if let Some(inst) = caller.inst_mut(inst_id) {
            inst.parent = continuation;
        }
    }

    if let (Some(call_result), Some(return_param)) = (call.result, return_param) {
        if caller.replace_all_uses(call_result, return_param).is_err() {
            return false;
        }
    }
    caller.remove_inst(call_id);
    if !clone_body_into(
        caller,
        callee,
        arguments,
        continuation,
        call_block,
        return_param,
    ) {
        return false;
    }
    caller.reconstruct();
    true
}

fn inline_round(
    settings: &InlinerSettings,
    module: &mut Module,
    recursive: &HashSet<FuncId>,
    growth: &mut HashMap<FuncId, usize>,
) -> HashSet<FuncId> {
    let sites: Vec<_> = module
        .call_sites()
        .into_iter()
        .map(|(caller, call, _)| (caller, call))
        .collect();
    let mut changed_callers = HashSet::new();

    for (caller_id, call_id) in sites {
        let Some(callee_id) = module
            .function(caller_id)
            .and_then(Function::definition)
            .and_then(|definition| definition.inst(call_id))
            .and_then(|inst| match inst.kind {
                InstKind::Call(callee) => Some(callee),
                _ => None,
            })
        else {
            continue;
        };
        let (Some(caller), Some(callee)) = (module.function(caller_id), module.function(callee_id))
        else {
            continue;
        };
        let (Some(caller_definition), Some(callee_definition)) =
            (caller.definition(), callee.definition())
        else {
            continue;
        };
        let Some((cost, arguments, call_block)) = legal_call(
            settings,
            caller,
            caller_definition,
            call_id,
            callee_id,
            callee,
            callee_definition,
            recursive,
        ) else {
            continue;
        };
        let used = growth.get(&caller_id).copied().unwrap_or_default();
        if used.saturating_add(cost) > settings.max_caller_growth {
            continue;
        }
        let callee_definition = callee_definition.clone();
        let return_type = callee.signature.returns;
        let Some(caller_definition) = module
            .function_mut(caller_id)
            .and_then(Function::definition_mut)
        else {
            continue;
        };
        if inline_call(
            caller_definition,
            call_id,
            &callee_definition,
            &arguments,
            call_block,
            return_type,
        ) {
            *growth.entry(caller_id).or_default() += cost;
            changed_callers.insert(caller_id);
        }
    }
    changed_callers
}

pub fn inline_module(
    settings: &InlinerSettings,
    module: &mut Module,
    _triple: &Triple,
) -> HashSet<FuncId> {
    let graph = call_graph(module);
    let recursive = recursive_functions(&graph);
    let mut changed = HashSet::new();
    let mut growth = HashMap::new();

    for _ in 0..settings.max_inline_rounds {
        let round_changed = inline_round(settings, module, &recursive, &mut growth);
        if round_changed.is_empty() {
            break;
        }
        changed.extend(round_changed);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    fn make_module_with_callee() -> (Module, FuncId, FuncId) {
        let mut module = Module::new("inline_test");
        let mut callee_def = FunctionDef::new();
        let entry = callee_def.entry();
        let condition = callee_def.add_param(Type::Int1);
        let then_block = callee_def.create_block();
        let else_block = callee_def.create_block();
        let then_value = callee_def.make_int_const(then_block, Type::Int32, 41);
        let else_value = callee_def.make_int_const(else_block, Type::Int32, 42);
        callee_def.make_jumpif(entry, condition, then_block, vec![], else_block, vec![]);
        callee_def.make_ret(then_block, Some(then_value));
        callee_def.make_ret(else_block, Some(else_value));
        let callee = module.add_function(Function::define(
            "choose",
            FunctionSignature::new(vec![Type::Int1], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            callee_def,
        ));

        let mut caller_def = FunctionDef::new();
        let entry = caller_def.entry();
        let condition = caller_def.add_param(Type::Int1);
        let call = caller_def.make_call(entry, Type::Int32, callee, &[condition]);
        let one = caller_def.make_int_const(entry, Type::Int32, 1);
        let result = caller_def.make_int_add(entry, Type::Int32, call, one);
        caller_def.make_ret(entry, Some(result));
        let caller = module.add_function(Function::define(
            "caller",
            FunctionSignature::new(vec![Type::Int1], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            caller_def,
        ));
        (module, caller, callee)
    }

    #[test]
    fn inlines_multi_return_callee_and_preserves_caller_continuation() {
        let (mut module, caller, callee) = make_module_with_callee();
        let caller_definition = module.function(caller).unwrap().definition().unwrap();
        assert!(caller_definition.call_sites().len() == 1);

        let changed = inline_module(&InlinerSettings::default(), &mut module, &Triple::host());

        assert!(changed.contains(&caller));
        assert_eq!(
            module
                .function(callee)
                .unwrap()
                .definition()
                .unwrap()
                .call_sites()
                .len(),
            0
        );
        let caller_definition = module.function(caller).unwrap().definition().unwrap();
        assert!(caller_definition.call_sites().is_empty());
        module.verify().unwrap();

        let return_values: Vec<_> = caller_definition
            .insts()
            .values()
            .filter(|inst| matches!(inst.kind, InstKind::Ret))
            .flat_map(|inst| inst.operands.iter().copied())
            .collect();
        assert_eq!(return_values.len(), 1);
        assert_eq!(caller_definition.type_of(return_values[0]), Type::Int32);
    }

    #[test]
    fn inlined_cfg_remains_valid_through_function_passes() {
        let (mut module, caller, _) = make_module_with_callee();
        inline_module(&InlinerSettings::default(), &mut module, &Triple::host());
        module.verify().unwrap();
        let triple = Triple::host();

        macro_rules! run_and_verify {
            ($pass:path) => {
                if $pass(&mut module, caller, &triple) {
                    module
                        .function_mut(caller)
                        .unwrap()
                        .definition_mut()
                        .unwrap()
                        .reconstruct();
                }
                module
                    .verify()
                    .unwrap_or_else(|error| panic!("{}: {error:?}", stringify!($pass)));
            };
        }

        run_and_verify!(super::super::constfold::constfold);
        run_and_verify!(super::super::simplify::simplify);
        run_and_verify!(super::super::strength_reduction::strength_reduction);
        run_and_verify!(super::super::vn::gvn::gvn);
        run_and_verify!(super::super::vn::cse::cse);
        run_and_verify!(super::super::cfg::cfg);
        run_and_verify!(super::super::tcf::tcf);
        run_and_verify!(super::super::dse::dse);
        run_and_verify!(super::super::dce::dce);
        run_and_verify!(super::super::tre::tre);
        run_and_verify!(super::super::mem2reg::mem2reg);
    }

    #[test]
    fn leaves_recursive_call_graphs_unexpanded() {
        let mut module = Module::new("recursive_inline_test");
        let recursive = module.declare_function(
            "recursive",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
        );
        let mut definition = FunctionDef::new();
        let entry = definition.entry();
        let argument = definition.add_param(Type::Int32);
        let result = definition.make_call(entry, Type::Int32, recursive, &[argument]);
        definition.make_ret(entry, Some(result));
        module.set_definition(recursive, definition).unwrap();

        assert!(
            inline_module(&InlinerSettings::default(), &mut module, &Triple::host()).is_empty()
        );
        assert_eq!(
            module
                .function(recursive)
                .unwrap()
                .definition()
                .unwrap()
                .call_sites()
                .len(),
            1
        );
    }

    #[test]
    fn clones_loop_backedges_and_block_arguments() {
        let mut module = Module::new("inline_loop_test");
        let mut callee_def = FunctionDef::new();
        let entry = callee_def.entry();
        let input = callee_def.add_param(Type::Int32);
        let zero = callee_def.make_int_const(entry, Type::Int32, 0);
        let header = callee_def.create_block();
        let remaining = callee_def.add_block_param(header, Type::Int32);
        let accumulator = callee_def.add_block_param(header, Type::Int32);
        let body = callee_def.create_block();
        let exit = callee_def.create_block();
        let final_accumulator = callee_def.add_block_param(exit, Type::Int32);
        let initial_accumulator = callee_def.make_int_const(entry, Type::Int32, 0);
        callee_def.make_jump(entry, header, vec![input, initial_accumulator]);
        let done = callee_def.make_int_cmp(header, IntCmp::Eq, remaining, zero);
        callee_def.make_jumpif(header, done, exit, vec![accumulator], body, vec![]);
        let one = callee_def.make_int_const(body, Type::Int32, 1);
        let next_remaining = callee_def.make_int_sub(body, Type::Int32, remaining, one);
        let next_accumulator = callee_def.make_int_add(body, Type::Int32, accumulator, one);
        callee_def.make_jump(body, header, vec![next_remaining, next_accumulator]);
        callee_def.make_ret(exit, Some(final_accumulator));
        let callee = module.add_function(Function::define(
            "count_down",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            callee_def,
        ));

        let mut caller_def = FunctionDef::new();
        let caller_entry = caller_def.entry();
        let n = caller_def.add_param(Type::Int32);
        let call = caller_def.make_call(caller_entry, Type::Int32, callee, &[n]);
        caller_def.make_ret(caller_entry, Some(call));
        let caller = module.add_function(Function::define(
            "caller",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            caller_def,
        ));

        let caller_function = module.function(caller).unwrap();
        let callee_function = module.function(callee).unwrap();
        let call_id = caller_function
            .definition()
            .unwrap()
            .call_sites()
            .first()
            .unwrap()
            .0;
        assert!(
            legal_call(
                &InlinerSettings::default(),
                caller_function,
                caller_function.definition().unwrap(),
                call_id,
                callee,
                callee_function,
                callee_function.definition().unwrap(),
                &HashSet::new(),
            )
            .is_some()
        );
        assert!(
            inline_module(&InlinerSettings::default(), &mut module, &Triple::host())
                .contains(&caller)
        );
        module.verify().unwrap();
        let caller_definition = module.function(caller).unwrap().definition().unwrap();
        assert!(caller_definition.call_sites().is_empty());
        assert!(
            caller_definition
                .blocks()
                .values()
                .any(|block| block.preds.len() > 1)
        );
    }

    #[test]
    fn skips_external_indirect_and_calling_convention_mismatch_sites() {
        let mut module = Module::new("inline_legality_test");
        let external = module.declare_function(
            "external",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::External,
            CallingConvention::C,
        );
        let fast_callee = module.add_function(Function::define(
            "fast_callee",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::Fast,
            {
                let mut definition = FunctionDef::new();
                let entry = definition.entry();
                let value = definition.add_param(Type::Int32);
                definition.make_ret(entry, Some(value));
                definition
            },
        ));
        let leaf = module.add_function(Function::define(
            "leaf",
            FunctionSignature::new(vec![], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            {
                let mut definition = FunctionDef::new();
                let entry = definition.entry();
                let value = definition.make_int_const(entry, Type::Int32, 7);
                definition.make_ret(entry, Some(value));
                definition
            },
        ));

        let mut caller_definition = FunctionDef::new();
        let entry = caller_definition.entry();
        let input = caller_definition.add_param(Type::Int32);
        let external_call = caller_definition.make_call(entry, Type::Int32, external, &[input]);
        let fast_call = caller_definition.make_call(entry, Type::Int32, fast_callee, &[input]);
        let function_address = caller_definition.make_func_addr(entry, leaf);
        let indirect_call = caller_definition.make_indirect_call(
            entry,
            FunctionSignature::new(vec![], Type::Int32),
            CallingConvention::C,
            function_address,
            &[],
        );
        let sum = caller_definition.make_int_add(entry, Type::Int32, external_call, fast_call);
        let result = caller_definition.make_int_add(entry, Type::Int32, sum, indirect_call);
        caller_definition.make_ret(entry, Some(result));
        let caller = module.add_function(Function::define(
            "caller",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            caller_definition,
        ));

        assert!(
            inline_module(&InlinerSettings::default(), &mut module, &Triple::host()).is_empty()
        );
        let definition = module.function(caller).unwrap().definition().unwrap();
        assert_eq!(definition.call_sites().len(), 3);
    }
}
