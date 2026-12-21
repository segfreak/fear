use crate::*;
use target_lexicon::Triple;

// tail recursion elimination
pub fn tre(module: &mut Module, fid: FuncId, _triple: &Triple) -> bool {
    let (entry_block, entry_params, ret_ty) = {
        let func = match module.function(fid) {
            Some(f) => f,
            None => return false,
        };
        let def = match func.definition() {
            Some(d) => d,
            None => return false,
        };
        (
            def.entry(),
            def.entry_block().params.clone(),
            func.signature.returns,
        )
    };

    let entry_param_count = entry_params.len();

    let candidates: Vec<(InstId, InstId, BlockId)> = {
        let func = module.function(fid).unwrap();
        let def = func.definition().unwrap();

        let mut found = Vec::new();

        for (&bid, block) in def.blocks() {
            let term_id = match block.term {
                Some(t) => t,
                None => continue,
            };

            let term = def.inst(term_id).unwrap();
            if !matches!(term.kind, InstKind::Ret) {
                continue;
            }

            let preceding_id = block.insts.iter().rev().nth(1).copied();

            let call_id = match preceding_id {
                Some(id) => id,
                None => continue,
            };

            let call_inst = def.inst(call_id).unwrap();
            if !matches!(call_inst.kind, InstKind::Call(callee) if callee == fid) {
                continue;
            }

            let tail = match term.operands.first() {
                None => ret_ty.is_void(),
                Some(&ret_val) => call_inst.result == Some(ret_val),
            };

            if !tail {
                continue;
            }

            if call_inst.operands.len() != entry_param_count {
                continue;
            }

            found.push((call_id, term_id, bid));
        }

        found
    };

    if candidates.is_empty() {
        return false;
    }

    let def = module.function_mut(fid).unwrap().definition_mut().unwrap();

    let loop_header = def.create_block();
    let loop_header_params: Vec<ValueId> = entry_params
        .iter()
        .map(|&p| {
            let ty = def.type_of(p);
            def.add_block_param(loop_header, ty)
        })
        .collect();

    for (&old_param, &new_param) in entry_params.iter().zip(loop_header_params.iter()) {
        def.replace_all_uses(old_param, new_param)
            .expect("cannot replace uses");
    }

    let entry_insts: Vec<InstId> = def.entry_block().insts.clone();
    let entry_term = def.entry_block().term;

    for &inst_id in &entry_insts {
        def.inst_mut(inst_id).unwrap().parent = loop_header;
    }
    def.block_mut(loop_header).unwrap().insts = entry_insts;
    def.block_mut(entry_block).unwrap().insts = Vec::new();

    def.block_mut(loop_header).unwrap().term = entry_term;
    def.block_mut(entry_block).unwrap().term = None;

    let entry_param_ids = def.entry_block().params.clone();
    def.make_jump(entry_block, loop_header, entry_param_ids);

    for (call_id, term_id, original_block) in candidates {
        let block = if original_block == entry_block {
            loop_header
        } else {
            original_block
        };
        let call_args = def.inst(call_id).unwrap().operands.clone();

        let new_term = Inst {
            kind: InstKind::Jump(loop_header),
            operands: call_args,
            parent: block,
            result: None,
        };

        assert!(def.replace_inst(term_id, new_term));
        def.remove_inst(call_id);
    }

    def.recompute_control_flow();

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_self_tail_call_and_keeps_cfg_valid() {
        let mut module = Module::new("tail_call_test");
        let function = module.declare_function(
            "count",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
        );
        let mut definition = FunctionDef::new();
        let entry = definition.entry();
        let argument = definition.add_param(Type::Int32);
        let recursive_result = definition.make_call(entry, Type::Int32, function, &[argument]);
        definition.make_ret(entry, Some(recursive_result));
        module.set_definition(function, definition).unwrap();

        assert!(tre(&mut module, function, &Triple::host()));
        let definition = module.function(function).unwrap().definition().unwrap();
        assert!(definition.call_sites().is_empty());
        module.verify().unwrap();
    }

    #[test]
    fn removes_branch_tail_call_from_non_entry_block() {
        let mut module = Module::new("branch_tail_call_test");
        let function = module.declare_function(
            "count",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
        );
        let mut definition = FunctionDef::new();
        let entry = definition.entry();
        let argument = definition.add_param(Type::Int32);
        let zero = definition.make_int_const(entry, Type::Int32, 0);
        let base_case = definition.create_block();
        let recursive_case = definition.create_block();
        let is_zero = definition.make_int_cmp(entry, IntCmp::Eq, argument, zero);
        definition.make_jumpif(entry, is_zero, base_case, vec![], recursive_case, vec![]);
        definition.make_ret(base_case, Some(zero));
        let one = definition.make_int_const(recursive_case, Type::Int32, 1);
        let next_argument = definition.make_int_sub(recursive_case, Type::Int32, argument, one);
        let recursive_result =
            definition.make_call(recursive_case, Type::Int32, function, &[next_argument]);
        definition.make_ret(recursive_case, Some(recursive_result));
        module.set_definition(function, definition).unwrap();

        assert!(tre(&mut module, function, &Triple::host()));
        let definition = module.function(function).unwrap().definition().unwrap();
        assert!(definition.call_sites().is_empty());
        module.verify().unwrap();
    }
}
