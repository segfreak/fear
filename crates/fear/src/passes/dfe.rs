use std::collections::{HashSet, VecDeque};

use crate::prelude::*;

pub fn dfe_module(module: &mut Module) -> usize {
    let mut reachable = HashSet::<FuncId>::new();
    let mut worklist = VecDeque::<FuncId>::new();

    for (&id, function) in &module.functions {
        if (function.linkage != Linkage::Internal || function.name == "main")
            && reachable.insert(id)
        {
            worklist.push_back(id);
        }
    }

    while let Some(func_id) = worklist.pop_front() {
        let Some(function) = module.function(func_id) else {
            continue;
        };
        let Some(definition) = function.definition() else {
            continue;
        };

        for inst in definition.insts().values() {
            let callee = match inst.kind() {
                InstKind::Call(callee) | InstKind::FuncAddr(callee) => Some(*callee),
                _ => None,
            };

            let Some(callee) = callee else {
                continue;
            };
            if !module.functions.contains_key(&callee) {
                continue;
            }
            if reachable.insert(callee) {
                worklist.push_back(callee);
            }
        }
    }

    let mut dead_functions: Vec<FuncId> = module
        .functions
        .iter()
        .filter_map(|(&id, function)| {
            (function.linkage == Linkage::Internal
                && function.is_definition()
                && !reachable.contains(&id))
            .then_some(id)
        })
        .collect();
    dead_functions.sort_unstable();

    let removed = dead_functions.len();
    for id in dead_functions {
        module.functions.remove(&id);
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn void_signature() -> FunctionSignature {
        FunctionSignature::new(Vec::new(), Type::Void)
    }

    fn add_leaf(module: &mut Module, name: &str) -> FuncId {
        let mut def = FunctionDef::new();
        def.make_ret(def.entry(), None);
        module.add_function(Function::define(
            name,
            void_signature(),
            Linkage::Internal,
            CallingConvention::C,
            def,
        ))
    }

    #[test]
    fn unused_internal_is_removed_and_second_run_is_noop() {
        let mut module = Module::new("test");
        let dead = add_leaf(&mut module, "dead");
        assert_eq!(dfe_module(&mut module), 1);
        assert!(module.function(dead).is_none());
        assert_eq!(dfe_module(&mut module), 0);
    }

    #[test]
    fn external_root_preserves_transitive_chain_and_mutual_cycle() {
        let mut module = Module::new("test");
        let leaf = add_leaf(&mut module, "leaf");
        let left = add_leaf(&mut module, "left");
        let right = add_leaf(&mut module, "right");

        let mut left_def = FunctionDef::new();
        left_def.make_call(left_def.entry(), Type::Void, right, &[]);
        left_def.make_ret(left_def.entry(), None);
        module.set_definition(left, left_def).unwrap();

        let mut right_def = FunctionDef::new();
        right_def.make_call(right_def.entry(), Type::Void, left, &[]);
        right_def.make_ret(right_def.entry(), None);
        module.set_definition(right, right_def).unwrap();

        let mut root_def = FunctionDef::new();
        root_def.make_call(root_def.entry(), Type::Void, left, &[]);
        root_def.make_call(root_def.entry(), Type::Void, leaf, &[]);
        root_def.make_ret(root_def.entry(), None);
        let root = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            root_def,
        ));

        assert_eq!(dfe_module(&mut module), 0);
        assert!(module.function(root).is_some());
        assert!(module.function(left).is_some());
        assert!(module.function(right).is_some());
        assert!(module.function(leaf).is_some());
        assert!(module.verify().is_ok());
    }

    #[test]
    fn unused_recursive_and_mutually_recursive_groups_are_removed() {
        let mut module = Module::new("test");

        let recursive = add_leaf(&mut module, "recursive");
        let mut recursive_def = FunctionDef::new();
        recursive_def.make_call(recursive_def.entry(), Type::Void, recursive, &[]);
        recursive_def.make_ret(recursive_def.entry(), None);
        module.set_definition(recursive, recursive_def).unwrap();

        let left = add_leaf(&mut module, "left");
        let right = add_leaf(&mut module, "right");
        let mut left_def = FunctionDef::new();
        left_def.make_call(left_def.entry(), Type::Void, right, &[]);
        left_def.make_ret(left_def.entry(), None);
        module.set_definition(left, left_def).unwrap();
        let mut right_def = FunctionDef::new();
        right_def.make_call(right_def.entry(), Type::Void, left, &[]);
        right_def.make_ret(right_def.entry(), None);
        module.set_definition(right, right_def).unwrap();

        assert_eq!(dfe_module(&mut module), 3);
        assert!(module.function(recursive).is_none());
        assert!(module.function(left).is_none());
        assert!(module.function(right).is_none());
        assert!(module.verify().is_ok());
    }

    #[test]
    fn funcaddr_and_indirect_call_preserve_target() {
        let mut module = Module::new("test");
        let target = add_leaf(&mut module, "target");

        let mut root_def = FunctionDef::new();
        let pointer = root_def.make_func_addr(root_def.entry(), target);
        root_def.make_indirect_call(
            root_def.entry(),
            void_signature(),
            CallingConvention::C,
            pointer,
            &[],
        );
        root_def.make_ret(root_def.entry(), None);
        let root = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            root_def,
        ));

        assert_eq!(dfe_module(&mut module), 0);
        assert!(module.function(root).is_some());
        assert!(module.function(target).is_some());
    }

    #[test]
    fn mixed_dependencies_and_linkage_roots_are_handled() {
        let mut module = Module::new("test");
        let reachable_leaf = add_leaf(&mut module, "reachable_leaf");
        let dead_leaf = add_leaf(&mut module, "dead_leaf");

        let dead = add_leaf(&mut module, "dead");
        let mut dead_def = FunctionDef::new();
        dead_def.make_call(dead_def.entry(), Type::Void, dead_leaf, &[]);
        dead_def.make_ret(dead_def.entry(), None);
        module.set_definition(dead, dead_def).unwrap();

        let mut root_def = FunctionDef::new();
        root_def.make_call(root_def.entry(), Type::Void, reachable_leaf, &[]);
        root_def.make_ret(root_def.entry(), None);
        let root = module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            root_def,
        ));

        let weak = add_leaf(&mut module, "weak");
        module.function_mut(weak).unwrap().linkage = Linkage::Weak;
        let main = add_leaf(&mut module, "main");

        assert_eq!(dfe_module(&mut module), 2);
        assert!(module.function(root).is_some());
        assert!(module.function(reachable_leaf).is_some());
        assert!(module.function(dead).is_none());
        assert!(module.function(dead_leaf).is_none());
        assert!(module.function(weak).is_some());
        assert!(module.function(main).is_some());
        assert!(module.verify().is_ok());
    }

    #[test]
    fn declarations_and_empty_module_are_idempotent() {
        let mut declarations = Module::new("declarations");
        let imported = declarations.declare_function(
            "import",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
        );
        assert_eq!(dfe_module(&mut declarations), 0);
        assert_eq!(dfe_module(&mut declarations), 0);
        assert!(declarations.function(imported).is_some());

        let mut empty = Module::new("empty");
        assert_eq!(dfe_module(&mut empty), 0);
        assert_eq!(dfe_module(&mut empty), 0);
    }

    #[test]
    fn large_synthetic_graph_matches_reference_reachability() {
        let mut module = Module::new("large");
        let mut ids = Vec::new();
        for index in 0..64 {
            ids.push(add_leaf(&mut module, &format!("f{index}")));
        }

        let mut edges = vec![Vec::<usize>::new(); 64];
        for (from, targets) in edges.iter_mut().enumerate() {
            for to in 0..64 {
                if (from * 17 + to * 31) % 11 == 0 {
                    targets.push(to);
                }
            }
        }

        let mut expected = HashSet::new();
        let mut stack = vec![0usize];
        expected.insert(0usize);
        while let Some(from) = stack.pop() {
            for &to in edges[from].iter().take(4) {
                if expected.insert(to) {
                    stack.push(to);
                }
            }
        }

        for (from, targets) in edges.iter().enumerate() {
            let mut def = FunctionDef::new();
            for &to in targets.iter().take(4) {
                def.make_call(def.entry(), Type::Void, ids[to], &[]);
            }
            def.make_ret(def.entry(), None);
            module.set_definition(ids[from], def).unwrap();
        }

        let mut root_def = FunctionDef::new();
        root_def.make_call(root_def.entry(), Type::Void, ids[0], &[]);
        root_def.make_ret(root_def.entry(), None);
        module.add_function(Function::define(
            "root",
            void_signature(),
            Linkage::External,
            CallingConvention::C,
            root_def,
        ));

        let removed = dfe_module(&mut module);
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(module.function(*id).is_some(), expected.contains(&index));
        }
        assert_eq!(removed, 64 - expected.len());
        assert!(module.verify().is_ok());
    }
}
