use std::collections::{HashMap, HashSet};

use target_lexicon::Triple;

use crate::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum TargetResult {
    Unknown,
    Known(HashSet<FuncId>),
}

impl TargetResult {
    fn merge(&mut self, other: TargetResult) {
        match (&mut *self, other) {
            (TargetResult::Unknown, _) | (_, TargetResult::Unknown) => {
                *self = TargetResult::Unknown;
            }
            (TargetResult::Known(left), TargetResult::Known(right)) => {
                left.extend(right);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ValueKey {
    function: FuncId,
    value: ValueId,
}

struct TargetAnalyzer<'a> {
    module: &'a Module,
    memo: HashMap<ValueKey, TargetResult>,
    visiting: HashSet<ValueKey>,
}

impl<'a> TargetAnalyzer<'a> {
    fn new(module: &'a Module) -> Self {
        Self {
            module,
            memo: HashMap::new(),
            visiting: HashSet::new(),
        }
    }

    fn resolve(
        &mut self,
        function: FuncId,
        definition: &FunctionDef,
        value: ValueId,
    ) -> TargetResult {
        let key = ValueKey { function, value };
        if let Some(result) = self.memo.get(&key) {
            return result.clone();
        }
        if self.visiting.contains(&key) {
            return TargetResult::Unknown;
        }

        self.visiting.insert(key);
        let result = self.resolve_uncached(function, definition, value);
        self.visiting.remove(&key);
        self.memo.insert(key, result.clone());
        result
    }

    fn resolve_uncached(
        &mut self,
        function: FuncId,
        definition: &FunctionDef,
        value: ValueId,
    ) -> TargetResult {
        let Some(value_def) = definition.value_def(value) else {
            if definition.entry_block().params().contains(&value) {
                return self.resolve_entry_parameter(function, definition, value);
            }

            for (&block_id, block) in definition.blocks() {
                if block.params().contains(&value) {
                    return self.resolve_block_parameter(function, definition, block_id, value);
                }
            }
            return TargetResult::Unknown;
        };

        let Some(inst) = definition.inst(value_def).cloned() else {
            return TargetResult::Unknown;
        };

        match inst.kind {
            InstKind::FuncAddr(target) => {
                if self.module.function(target).is_some() {
                    TargetResult::Known(HashSet::from([target]))
                } else {
                    TargetResult::Unknown
                }
            }

            InstKind::Select => {
                let [_, then_value, else_value] = inst.operands.as_slice() else {
                    return TargetResult::Unknown;
                };
                let mut result = self.resolve(function, definition, *then_value);
                let else_result = self.resolve(function, definition, *else_value);
                result.merge(else_result);
                result
            }

            InstKind::Cast(CastKind::Bitcast) => {
                let Some(&source) = inst.operands.first() else {
                    return TargetResult::Unknown;
                };
                self.resolve(function, definition, source)
            }

            InstKind::Cast(CastKind::IntToPtr) => {
                let Some(&source) = inst.operands.first() else {
                    return TargetResult::Unknown;
                };
                let Some(source_def) = definition
                    .value_def(source)
                    .and_then(|id| definition.inst(id))
                else {
                    return TargetResult::Unknown;
                };
                if let InstKind::Cast(CastKind::PtrToInt) = source_def.kind {
                    let Some(&original) = source_def.operands.first() else {
                        return TargetResult::Unknown;
                    };
                    return self.resolve(function, definition, original);
                }
                TargetResult::Unknown
            }

            InstKind::Call(callee) => self.resolve_call_result(callee),

            InstKind::Undef => TargetResult::Unknown,
            _ => TargetResult::Unknown,
        }
    }

    fn resolve_entry_parameter(
        &mut self,
        function: FuncId,
        definition: &FunctionDef,
        value: ValueId,
    ) -> TargetResult {
        let Some(index) = definition
            .entry_block()
            .params()
            .iter()
            .position(|&param| param == value)
        else {
            return TargetResult::Unknown;
        };

        let mut result = TargetResult::Known(HashSet::new());
        let mut found_call = false;

        for (caller, _inst_id, inst) in self.module.call_sites() {
            let InstKind::Call(callee) = inst.kind else {
                continue;
            };
            if callee != function {
                continue;
            }
            found_call = true;

            let argument = inst.operands.get(index);
            let Some(&argument) = argument else {
                return TargetResult::Unknown;
            };
            let Some(caller_function) = self.module.function(caller).and_then(Function::definition)
            else {
                return TargetResult::Unknown;
            };

            let argument_result = self.resolve(caller, caller_function, argument);
            result.merge(argument_result);
        }

        if !found_call {
            TargetResult::Unknown
        } else {
            result
        }
    }

    fn resolve_block_parameter(
        &mut self,
        function: FuncId,
        definition: &FunctionDef,
        block: BlockId,
        value: ValueId,
    ) -> TargetResult {
        let Some(param_index) = definition
            .block(block)
            .and_then(|b| b.params().iter().position(|&param| param == value))
        else {
            return TargetResult::Unknown;
        };

        let mut incoming = Vec::new();
        for edge in definition.edges() {
            if edge.to == block {
                if let Some(&incoming_value) = edge.args.get(param_index) {
                    incoming.push(incoming_value);
                } else {
                    return TargetResult::Unknown;
                }
            }
        }

        if incoming.is_empty() {
            return TargetResult::Unknown;
        }

        let mut result = TargetResult::Known(HashSet::new());

        for incoming_value in incoming {
            if incoming_value == value {
                continue;
            }

            let incoming_result = self.resolve(function, definition, incoming_value);
            result.merge(incoming_result);
        }

        result
    }

    fn resolve_call_result(&mut self, callee: FuncId) -> TargetResult {
        let Some(definition) = self.module.function(callee).and_then(Function::definition) else {
            return TargetResult::Unknown;
        };

        let mut result = TargetResult::Known(HashSet::new());
        let mut found_return = false;

        for inst in definition.insts().values() {
            if inst.kind != InstKind::Ret {
                continue;
            }
            found_return = true;

            let Some(&returned) = inst.operands.first() else {
                return TargetResult::Unknown;
            };
            let returned_result = self.resolve(callee, definition, returned);
            result.merge(returned_result);
        }

        if !found_return {
            TargetResult::Unknown
        } else {
            result
        }
    }
}

pub fn indirect_call_elimination(module: &mut Module, function: FuncId, _triple: &Triple) -> bool {
    let Some(definition) = module
        .function(function)
        .and_then(Function::definition)
        .cloned()
    else {
        return false;
    };

    let mut analyzer = TargetAnalyzer::new(module);
    let mut replacements = Vec::<(InstId, Inst)>::new();

    for inst_id in definition.inst_ids() {
        let Some(inst) = definition.inst(inst_id).cloned() else {
            continue;
        };
        let InstKind::CallIndirect(indirect_signature, indirect_cc) = inst.kind.clone() else {
            continue;
        };
        let Some(&pointer) = inst.operands.first() else {
            continue;
        };

        let targets = analyzer.resolve(function, &definition, pointer);
        let TargetResult::Known(targets) = targets else {
            continue;
        };
        if targets.len() != 1 {
            continue;
        }

        let target = *targets.iter().next().expect("one target");
        let Some(target_function) = module.function(target) else {
            continue;
        };

        if target_function.signature.params != indirect_signature.params
            || target_function.signature.returns != indirect_signature.returns
            || target_function.calling_convention != indirect_cc
        {
            continue;
        }

        let direct_operands = inst.operands[1..].to_vec();
        replacements.push((
            inst_id,
            Inst::new(
                InstKind::Call(target),
                &direct_operands,
                inst.parent(),
                inst.result_value(),
            ),
        ));
    }

    let mut changed = false;
    if let Some(definition_mut) = module
        .function_mut(function)
        .and_then(Function::definition_mut)
    {
        for (inst_id, replacement) in replacements {
            if definition_mut.replace_inst(inst_id, replacement) {
                changed = true;
            }
        }
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn void_signature() -> FunctionSignature {
        FunctionSignature::new(Vec::new(), Type::Void)
    }

    fn add_void_leaf(module: &mut Module, name: &str, linkage: Linkage) -> FuncId {
        let mut def = FunctionDef::new();
        def.make_ret(def.entry(), None);
        module.add_function(Function::define(
            name,
            void_signature(),
            linkage,
            CallingConvention::C,
            def,
        ))
    }

    fn has_call(def: &FunctionDef, target: FuncId) -> bool {
        def.insts()
            .values()
            .any(|inst| inst.kind == InstKind::Call(target))
    }

    #[test]
    fn resolves_direct_function_address_and_is_idempotent() {
        let mut module = Module::new("test");
        let target = add_void_leaf(&mut module, "target", Linkage::Internal);
        let mut def = FunctionDef::new();
        let pointer = def.make_func_addr(def.entry(), target);
        def.make_indirect_call(
            def.entry(),
            void_signature(),
            CallingConvention::C,
            pointer,
            &[],
        );
        def.make_ret(def.entry(), None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));

        assert!(indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
        assert!(has_call(
            module.function(function).unwrap().definition().unwrap(),
            target
        ));
        assert!(!indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
    }

    #[test]
    fn identical_select_resolves_different_select_preserves() {
        let mut module = Module::new("test");
        let target = add_void_leaf(&mut module, "target", Linkage::Internal);
        let mut def = FunctionDef::new();
        let condition = def.make_int_const(def.entry(), Type::Int1, 1);
        let first = def.make_func_addr(def.entry(), target);
        let second = def.make_func_addr(def.entry(), target);
        let pointer = def.make_select(def.entry(), Type::Pointer, condition, first, second);
        def.make_indirect_call(
            def.entry(),
            void_signature(),
            CallingConvention::C,
            pointer,
            &[],
        );
        def.make_ret(def.entry(), None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));
        assert!(indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));

        let mut module = Module::new("test");
        let first = add_void_leaf(&mut module, "first", Linkage::Internal);
        let second = add_void_leaf(&mut module, "second", Linkage::Internal);
        let mut def = FunctionDef::new();
        let condition = def.make_int_const(def.entry(), Type::Int1, 1);
        let first_pointer = def.make_func_addr(def.entry(), first);
        let second_pointer = def.make_func_addr(def.entry(), second);
        let pointer = def.make_select(
            def.entry(),
            Type::Pointer,
            condition,
            first_pointer,
            second_pointer,
        );
        def.make_indirect_call(
            def.entry(),
            void_signature(),
            CallingConvention::C,
            pointer,
            &[],
        );
        def.make_ret(def.entry(), None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));
        assert!(!indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
    }

    #[test]
    fn identical_phi_targets_resolve() {
        let mut module = Module::new("test");
        let target = add_void_leaf(&mut module, "target", Linkage::Internal);

        let mut def = FunctionDef::new();
        let entry = def.entry();
        let condition = def.make_int_const(entry, Type::Int1, 1);
        let then_block = def.create_block();
        let else_block = def.create_block();
        let join = def.create_block();
        let join_pointer = def.add_block_param(join, Type::Pointer);
        let then_pointer = def.make_func_addr(then_block, target);
        let else_pointer = def.make_func_addr(else_block, target);
        def.make_jumpif(
            entry,
            condition,
            then_block,
            vec![then_pointer],
            else_block,
            vec![else_pointer],
        );
        def.make_jump(then_block, join, vec![then_pointer]);
        def.make_jump(else_block, join, vec![else_pointer]);
        def.make_indirect_call(
            join,
            void_signature(),
            CallingConvention::C,
            join_pointer,
            &[],
        );
        def.make_ret(join, None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));

        assert!(indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
    }

    #[test]
    fn mismatch_signature_or_convention_preserves_indirect_call() {
        let mut module = Module::new("test");
        let mut target_def = FunctionDef::new();
        target_def.make_ret(target_def.entry(), None);
        let target = module.add_function(Function::define(
            "target",
            FunctionSignature::new(vec![Type::Int32], Type::Void),
            Linkage::Internal,
            CallingConvention::SystemV,
            target_def,
        ));

        let mut def = FunctionDef::new();
        let pointer = def.make_func_addr(def.entry(), target);
        def.make_indirect_call(
            def.entry(),
            void_signature(),
            CallingConvention::C,
            pointer,
            &[],
        );
        def.make_ret(def.entry(), None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));

        assert!(!indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
    }

    #[test]
    fn entry_parameter_resolves_from_call_sites_and_return_value_resolves() {
        let mut module = Module::new("test");
        let target = add_void_leaf(&mut module, "target", Linkage::Internal);

        let mut invoke_def = FunctionDef::new();
        let callback = invoke_def.add_param(Type::Pointer);
        invoke_def.make_indirect_call(
            invoke_def.entry(),
            void_signature(),
            CallingConvention::C,
            callback,
            &[],
        );
        invoke_def.make_ret(invoke_def.entry(), None);
        let invoke = module.add_function(Function::define(
            "invoke",
            FunctionSignature::new(vec![Type::Pointer], Type::Void),
            Linkage::Internal,
            CallingConvention::C,
            invoke_def,
        ));

        let mut root_def = FunctionDef::new();
        let pointer = root_def.make_func_addr(root_def.entry(), target);
        root_def.make_call(root_def.entry(), Type::Void, invoke, &[pointer]);
        root_def.make_ret(root_def.entry(), None);
        let root = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            root_def,
        ));

        assert!(indirect_call_elimination(
            &mut module,
            invoke,
            &Triple::host()
        ));

        let mut maker_def = FunctionDef::new();
        let returned = maker_def.make_func_addr(maker_def.entry(), target);
        maker_def.make_ret(maker_def.entry(), Some(returned));
        let maker_signature = FunctionSignature::new(Vec::new(), Type::Pointer);
        let maker = module.add_function(Function::define(
            "maker",
            maker_signature,
            Linkage::Internal,
            CallingConvention::C,
            maker_def,
        ));

        let mut caller_def = FunctionDef::new();
        let returned = caller_def.make_call(caller_def.entry(), Type::Pointer, maker, &[]);
        caller_def.make_indirect_call(
            caller_def.entry(),
            void_signature(),
            CallingConvention::C,
            returned,
            &[],
        );
        caller_def.make_ret(caller_def.entry(), None);
        let caller = module.add_function(Function::define(
            "caller",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            caller_def,
        ));

        assert!(indirect_call_elimination(
            &mut module,
            caller,
            &Triple::host()
        ));
        assert!(module.function(root).is_some());
    }

    #[test]
    fn mutable_global_load_and_unknown_pointer_remain_indirect() {
        let mut module = Module::new("test");
        let global = module.add_global(Global {
            size: 8,
            align: 8,
            symbol: ".callback".into(),
            linkage: Linkage::Internal,
            writable: true,
            tls: false,
            initializer: Some(GlobalConstant::Zeroinit),
        });

        let mut def = FunctionDef::new();
        let slot = def.make_global_addr(def.entry(), global);
        let pointer = def.make_load(def.entry(), false, Type::Pointer, slot);
        def.make_indirect_call(
            def.entry(),
            void_signature(),
            CallingConvention::C,
            pointer,
            &[],
        );
        def.make_ret(def.entry(), None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));

        assert!(!indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
        assert!(module.verify().is_ok());

        let mut unknown_def = FunctionDef::new();
        let unknown = unknown_def.make_undef(unknown_def.entry(), Type::Pointer);
        unknown_def.make_indirect_call(
            unknown_def.entry(),
            void_signature(),
            CallingConvention::C,
            unknown,
            &[],
        );
        unknown_def.make_ret(unknown_def.entry(), None);
        let unknown_function = module.add_function(Function::define(
            "unknown",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            unknown_def,
        ));
        assert!(!indirect_call_elimination(
            &mut module,
            unknown_function,
            &Triple::host()
        ));
    }

    #[test]
    fn bitcast_chain_resolves_and_recursive_phi_with_one_target_resolves() {
        let mut module = Module::new("test");
        let target = add_void_leaf(&mut module, "target", Linkage::Internal);

        let mut def = FunctionDef::new();
        let pointer = def.make_func_addr(def.entry(), target);
        let bitcast = def.make_cast(def.entry(), CastKind::Bitcast, Type::Pointer, pointer);
        def.make_indirect_call(
            def.entry(),
            void_signature(),
            CallingConvention::C,
            bitcast,
            &[],
        );
        def.make_ret(def.entry(), None);
        let function = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));
        assert!(indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));

        let mut module = Module::new("test");
        let target = add_void_leaf(&mut module, "target", Linkage::Internal);
        let mut def = FunctionDef::new();
        let entry = def.entry();
        let loop_block = def.create_block();
        let phi = def.add_block_param(loop_block, Type::Pointer);
        let pointer = def.make_func_addr(entry, target);
        let condition = def.make_int_const(loop_block, Type::Int1, 0);
        def.make_jump(entry, loop_block, vec![pointer]);
        def.make_jumpif(
            loop_block,
            condition,
            loop_block,
            vec![phi],
            loop_block,
            vec![pointer],
        );
        def.make_indirect_call(loop_block, void_signature(), CallingConvention::C, phi, &[]);
        def.make_ret(loop_block, None);
        let function = module.add_function(Function::define(
            "recursive_phi",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            def,
        ));
        assert!(indirect_call_elimination(
            &mut module,
            function,
            &Triple::host()
        ));
    }
}
