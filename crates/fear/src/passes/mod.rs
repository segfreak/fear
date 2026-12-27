use std::{collections::HashMap, str::FromStr};

use crate::{passes::inline::InlinerSettings, *};
use target_lexicon::Triple;

use super::{FuncId, Module};

pub mod cfg;
pub mod vn;

pub mod constfold;
pub mod dce;
pub mod dfe;
pub mod dse;
pub mod indirect;
pub mod inline;
pub(crate) mod int;
pub mod mem2reg;
pub mod simplify;
pub mod strength_reduction;
pub mod tcf;
pub mod tre;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PassKind {
    ConstantFolding,
    DeadCodeElimination,
    StrengthReduction,
    CommonSubexpressionElimination,
    DeadStoreElimination,
    TailRecursionElimination,
    Inlining,
    Simplify,
    GlobalValueNumbering,
    CFGSimplify,
    Mem2Reg,
    TrivialComparesFolding,
    DeadFunctionElimination,
    IndirectCallElimination,
}

impl PassKind {
    pub fn is_function_pass(&self) -> bool {
        use PassKind::*;

        matches!(
            self,
            ConstantFolding
                | DeadCodeElimination
                | StrengthReduction
                | CommonSubexpressionElimination
                | DeadStoreElimination
                | TailRecursionElimination
                | Simplify
                | GlobalValueNumbering
                | CFGSimplify
                | Mem2Reg
                | TrivialComparesFolding
                | IndirectCallElimination
        )
    }
}

impl FromStr for PassKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let name = s.trim().to_ascii_lowercase().replace('_', "-");
        if name.is_empty() {
            return Err("pass name cannot be empty".to_string());
        }
        match name.as_str() {
            "constant-folding" | "constant-fold" | "constfold" => Ok(PassKind::ConstantFolding),
            "dead-code-elimination" | "dce" => Ok(PassKind::DeadCodeElimination),
            "strength-reduction" | "strengthreduce" => Ok(PassKind::StrengthReduction),
            "common-subexpression-elimination" | "cse" => {
                Ok(PassKind::CommonSubexpressionElimination)
            }
            "dead-store-elimination" | "dse" => Ok(PassKind::DeadStoreElimination),
            "tail-recursion-elimination" | "tre" => Ok(PassKind::TailRecursionElimination),
            "inline" | "inlining" => Ok(PassKind::Inlining),
            "simplify" => Ok(PassKind::Simplify),
            "global-value-numbering" | "gvn" => Ok(PassKind::GlobalValueNumbering),
            "cfg-simplify" | "cfg" => Ok(PassKind::CFGSimplify),
            "mem2reg" => Ok(PassKind::Mem2Reg),
            "trivial-compares-folding" | "tcf" => Ok(PassKind::TrivialComparesFolding),
            "dead-function-elimination" | "dfe" => Ok(PassKind::DeadFunctionElimination),
            "indirect-call-elimination" | "ice" => Ok(PassKind::IndirectCallElimination),
            _ => Err(format!("unknown pass `{s}`")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pipeline {
    pub passes: Vec<PassKind>,
}

impl Pipeline {
    pub fn new(passes: impl Into<Vec<PassKind>>) -> Self {
        Self {
            passes: passes.into(),
        }
    }

    pub fn from_opt_level(level: OptLevel) -> Self {
        let passes = match level {
            OptLevel::None => vec![],

            OptLevel::Basic => vec![
                PassKind::Mem2Reg,
                PassKind::ConstantFolding,
                PassKind::Simplify,
                PassKind::TrivialComparesFolding,
                PassKind::CommonSubexpressionElimination,
                PassKind::DeadCodeElimination,
                PassKind::CFGSimplify,
                PassKind::IndirectCallElimination,
                PassKind::DeadFunctionElimination,
            ],
            OptLevel::Standard => vec![
                PassKind::ConstantFolding,
                PassKind::Simplify,
                PassKind::StrengthReduction,
                PassKind::Mem2Reg,
                PassKind::GlobalValueNumbering,
                PassKind::CFGSimplify,
                PassKind::TrivialComparesFolding,
                PassKind::CommonSubexpressionElimination,
                PassKind::DeadStoreElimination,
                PassKind::DeadCodeElimination,
                PassKind::TailRecursionElimination,
                PassKind::IndirectCallElimination,
                PassKind::DeadFunctionElimination,
            ],
            OptLevel::Aggressive => vec![
                PassKind::Mem2Reg,
                PassKind::IndirectCallElimination,
                PassKind::Inlining,
                PassKind::ConstantFolding,
                PassKind::Simplify,
                PassKind::TrivialComparesFolding,
                PassKind::GlobalValueNumbering,
                PassKind::CommonSubexpressionElimination,
                PassKind::StrengthReduction,
                PassKind::DeadStoreElimination,
                PassKind::DeadCodeElimination,
                PassKind::TailRecursionElimination,
                PassKind::CFGSimplify,
                PassKind::ConstantFolding,
                PassKind::Simplify,
                PassKind::GlobalValueNumbering,
                PassKind::DeadCodeElimination,
                PassKind::CFGSimplify,
                PassKind::IndirectCallElimination,
                PassKind::DeadFunctionElimination,
            ],
        };

        Self::new(passes)
    }

    pub fn add_pass_kind(mut self, pass: PassKind) -> Self {
        self.passes.push(pass.into());
        self
    }

    pub fn add_pass(mut self, pass_name: &str) -> Result<Self, String> {
        let pass = PassKind::from_str(pass_name)?;
        self.passes.push(pass);
        Ok(self)
    }

    pub fn add_pass_unchecked(mut self, pass_name: &str) -> Self {
        if let Ok(pass) = PassKind::from_str(pass_name) {
            self.passes.push(pass);
        }
        self
    }

    pub fn from_str(input: &str) -> Result<Self, String> {
        let trimmed = input.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            return Ok(Self::from_opt_level(OptLevel::None));
        }
        if trimmed.eq_ignore_ascii_case("basic") {
            return Ok(Self::from_opt_level(OptLevel::Basic));
        }
        if trimmed.eq_ignore_ascii_case("standard") {
            return Ok(Self::from_opt_level(OptLevel::Standard));
        }
        if trimmed.eq_ignore_ascii_case("aggressive") {
            return Ok(Self::from_opt_level(OptLevel::Aggressive));
        }

        let mut passes = Vec::new();
        for (index, name) in trimmed.split(',').enumerate() {
            let pass = PassKind::from_str(&name)
                .map_err(|e| format!("invalid pass name at position {}: {}", index + 1, e))?;
            passes.push(pass);
        }
        Ok(Self { passes })
    }
}

impl FromStr for Pipeline {
    type Err = String;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Pipeline::from_str(input)
    }
}

#[derive(Debug, Default)]
pub struct PassResult {
    pub changed: bool,
    pub passes: Vec<PassKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassManager {
    pipeline: Pipeline,
}

impl PassManager {
    pub fn from_pipeline(pipeline: Pipeline) -> Self {
        Self { pipeline }
    }

    pub fn from_opt_level(level: OptLevel) -> Self {
        Self::from_pipeline(Pipeline::from_opt_level(level))
    }

    pub fn pipeline(&self) -> &Pipeline {
        &self.pipeline
    }

    pub fn run_function(
        &self,
        triple: &Triple,
        module: &mut Module,
        function: FuncId,
        max_pipeline_iterations: u32,
    ) -> PassResult {
        let mut result = PassResult::default();
        for _ in 0..max_pipeline_iterations {
            let mut changed = false;
            for &pass in &self.pipeline.passes {
                if pass == PassKind::Inlining {
                    continue;
                }
                if run_function_pass(pass, module, function, triple) {
                    module
                        .function_mut(function)
                        .and_then(Function::definition_mut)
                        .expect("function pass target must have a body")
                        .reconstruct();
                    result.changed = true;
                    changed = true;
                    result.passes.push(pass);
                }
            }
            if !changed {
                break;
            }
        }
        result
    }

    pub fn run(
        &self,
        triple: &Triple,
        module: &mut Module,
        max_pipeline_iterations: u32,
        inliner_settings: Option<InlinerSettings>,
    ) -> HashMap<FuncId, PassResult> {
        let mut function_ids: Vec<_> = module
            .iter_functions()
            .filter_map(|(id, function)| function.is_definition().then_some(id))
            .collect();
        function_ids.sort_unstable();
        let mut results: HashMap<_, _> = function_ids
            .iter()
            .copied()
            .map(|id| (id, PassResult::default()))
            .collect();

        for iteration in 0..max_pipeline_iterations {
            let mut changed_this_iteration = false;
            for &pass in &self.pipeline.passes {
                match pass {
                    PassKind::Inlining => {
                        let inlined = inline::inline_module(
                            &inliner_settings.unwrap_or_default(),
                            module,
                            triple,
                        );
                        tracing::debug!("inlined: {inlined:?}");
                        if !inlined.is_empty() {
                            changed_this_iteration = true;
                            for function in inlined {
                                let result = results.entry(function).or_default();
                                result.changed = true;
                                result.passes.push(PassKind::Inlining);
                            }
                        }
                        continue;
                    }
                    PassKind::DeadFunctionElimination => {
                        let count = dfe::dfe_module(module);
                        if count > 0 {
                            tracing::debug!("eliminated {count} dead functions");
                            changed_this_iteration = true;
                            function_ids = module
                                .iter_functions()
                                .filter_map(|(id, function)| function.is_definition().then_some(id))
                                .collect();
                            function_ids.sort_unstable();
                            results.retain(|id, _| module.functions.contains_key(id));
                        }
                        continue;
                    }
                    _ => {}
                }

                for &function in &function_ids {
                    if !run_function_pass(pass, module, function, triple) {
                        continue;
                    }
                    module
                        .function_mut(function)
                        .and_then(Function::definition_mut)
                        .expect("function pass target must have a body")
                        .reconstruct();
                    changed_this_iteration = true;
                    let result = results.get_mut(&function).unwrap();
                    result.changed = true;
                    result.passes.push(pass);
                }
            }

            tracing::trace!(
                "pipeline iteration {} changed module: {}",
                iteration,
                changed_this_iteration
            );
            if !changed_this_iteration {
                break;
            }
        }

        for (&function, result) in &results {
            let name = &module.functions[&function].name;
            let npasses = result.passes.len();
            if npasses > 0 {
                tracing::debug!("{} passes for {}: {:?}", npasses, name, result.passes);
            }
        }
        results
    }
}

impl Default for PassManager {
    fn default() -> Self {
        Self::from_opt_level(OptLevel::Standard)
    }
}

fn run_function_pass(
    pass: PassKind,
    module: &mut Module,
    function: FuncId,
    triple: &Triple,
) -> bool {
    if !pass.is_function_pass() {
        return false;
    }

    match pass {
        PassKind::ConstantFolding => constfold::constfold(module, function, triple),
        PassKind::DeadCodeElimination => dce::dce(module, function, triple),
        PassKind::StrengthReduction => {
            strength_reduction::strength_reduction(module, function, triple)
        }
        PassKind::CommonSubexpressionElimination => vn::cse::cse(module, function, triple),
        PassKind::DeadStoreElimination => dse::dse(module, function, triple),
        PassKind::TailRecursionElimination => tre::tre(module, function, triple),
        PassKind::Simplify => simplify::simplify(module, function, triple),
        PassKind::GlobalValueNumbering => vn::gvn::gvn(module, function, triple),
        PassKind::CFGSimplify => cfg::cfg(module, function, triple),
        PassKind::Mem2Reg => mem2reg::mem2reg(module, function, triple),
        PassKind::TrivialComparesFolding => tcf::tcf(module, function, triple),
        PassKind::IndirectCallElimination => {
            indirect::indirect_call_elimination(module, function, triple)
        }
        _ => unreachable!(),
    }
}

impl Module {
    pub fn optimize(
        &mut self,
        pipeline: Pipeline,
        triple: &Triple,
        max_pipeline_iterations: u32,
    ) -> HashMap<FuncId, PassResult> {
        let manager = PassManager::from_pipeline(pipeline);
        manager.run(triple, self, max_pipeline_iterations, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    #[test]
    fn parses_ordered_pass_names_and_aliases() {
        let pipeline = Pipeline::from_str("inline, constfold, gvn, dead-code-elimination").unwrap();
        assert_eq!(
            pipeline.passes,
            vec![
                PassKind::Inlining,
                PassKind::ConstantFolding,
                PassKind::GlobalValueNumbering,
                PassKind::DeadCodeElimination,
            ]
        );
        assert_eq!(
            "cfg-simplify,mem2reg".parse::<Pipeline>().unwrap().passes,
            vec![PassKind::CFGSimplify, PassKind::Mem2Reg]
        );
    }

    #[test]
    fn accepts_empty_and_named_optimization_level_pipelines() {
        assert!(Pipeline::from_str("").unwrap().passes.is_empty());
        assert!(Pipeline::from_str("none").unwrap().passes.is_empty());
        assert_eq!(
            Pipeline::from_str("basic").unwrap(),
            Pipeline::from_opt_level(OptLevel::Basic)
        );
        assert_eq!(
            PassManager::from_opt_level(OptLevel::Aggressive).pipeline(),
            &Pipeline::from_opt_level(OptLevel::Aggressive)
        );
    }

    #[test]
    fn rejects_empty_entries_and_unknown_passes() {
        assert!(Pipeline::from_str("simplify,,gvn").is_err());
        assert!(Pipeline::from_str("simplify,imaginary-pass").is_err());
    }

    #[test]
    fn manager_executes_custom_module_pipeline_and_reports_inlining() {
        let mut module = Module::new("pipeline_test");
        let mut callee_def = FunctionDef::new();
        let callee_entry = callee_def.entry();
        let argument = callee_def.add_param(Type::Int32);
        let result = callee_def.make_int_add(callee_entry, Type::Int32, argument, argument);
        callee_def.make_ret(callee_entry, Some(result));
        let callee = module.add_function(Function::define(
            "twice",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            callee_def,
        ));

        let mut caller_def = FunctionDef::new();
        let caller_entry = caller_def.entry();
        let argument = caller_def.add_param(Type::Int32);
        let result = caller_def.make_call(caller_entry, Type::Int32, callee, &[argument]);
        caller_def.make_ret(caller_entry, Some(result));
        let caller = module.add_function(Function::define(
            "caller",
            FunctionSignature::new(vec![Type::Int32], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            caller_def,
        ));

        let manager = PassManager::from_pipeline(Pipeline::new(vec![PassKind::Inlining]));
        let results = manager.run(&Triple::host(), &mut module, 32, None);

        assert!(results[&caller].changed);
        assert!(results[&caller].passes.contains(&PassKind::Inlining));
        assert!(
            module
                .function(caller)
                .unwrap()
                .definition()
                .unwrap()
                .call_sites()
                .is_empty()
        );
        module.verify().unwrap();
    }

    #[test]
    fn manager_executes_custom_function_pipeline() {
        let mut module = Module::new("function_pipeline_test");
        let mut definition = FunctionDef::new();
        let entry = definition.entry();
        let lhs = definition.make_int_const(entry, Type::Int32, 2);
        let rhs = definition.make_int_const(entry, Type::Int32, 3);
        let result = definition.make_int_add(entry, Type::Int32, lhs, rhs);
        definition.make_ret(entry, Some(result));
        let function = module.add_function(Function::define(
            "add_constants",
            FunctionSignature::new(vec![], Type::Int32),
            Linkage::Internal,
            CallingConvention::C,
            definition,
        ));
        let manager = PassManager::from_pipeline(Pipeline::new(vec![PassKind::ConstantFolding]));

        let result = manager.run_function(&Triple::host(), &mut module, function, 32);

        assert!(result.changed);
        assert_eq!(result.passes, vec![PassKind::ConstantFolding]);
        let definition = module.function(function).unwrap().definition().unwrap();
        let returned = definition.block(definition.entry()).unwrap().term.unwrap();
        let return_value = definition.inst(returned).unwrap().operands[0];
        assert_eq!(definition.int_const(return_value), Some(5));
    }

    #[test]
    fn manager_dfe_removal_is_iterative_and_does_not_panic() {
        let mut module = Module::new("dfe_pipeline_test");

        let mut dead_def = FunctionDef::new();
        dead_def.make_ret(dead_def.entry(), None);
        let dead = module.add_function(Function::define(
            "dead",
            FunctionSignature::new(vec![], Type::Void),
            Linkage::Internal,
            CallingConvention::C,
            dead_def,
        ));

        let mut root_def = FunctionDef::new();
        root_def.make_ret(root_def.entry(), None);
        let root = module.add_function(Function::define(
            "root",
            FunctionSignature::new(vec![], Type::Void),
            Linkage::External,
            CallingConvention::C,
            root_def,
        ));

        let manager =
            PassManager::from_pipeline(Pipeline::new(vec![PassKind::DeadFunctionElimination]));
        let results = manager.run(&Triple::host(), &mut module, 8, None);

        assert!(module.function(dead).is_none());
        assert!(module.function(root).is_some());
        assert!(!results.contains_key(&dead));
        assert!(results.contains_key(&root));
        assert_eq!(dfe::dfe_module(&mut module), 0);
        module.verify().unwrap();
    }
}
