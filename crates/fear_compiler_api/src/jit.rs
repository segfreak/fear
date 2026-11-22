use fear::prelude::OptLevel;
use std::ffi::c_void;
use target_lexicon::Triple;

use fear::prelude::*;

use crate::Backend;

pub type JitError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitConfig {
    pub backend: Backend,
    pub triple: Triple,
    pub opt_level: OptLevel,
    pub pic: bool,
}

impl Default for JitConfig {
    fn default() -> Self {
        Self {
            backend: Backend::new_for_jit().expect("backend new_for_jit failure"),
            triple: Triple::host(),
            opt_level: OptLevel::Default,
            pic: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitState {
    Building,
    Finalized,
}

#[derive(Debug)]
pub enum JitEngine {
    #[cfg(feature = "cranelift")]
    Cranelift(cranelift_jit_impl::CraneliftJit),
    #[cfg(feature = "llvm")]
    Llvm(llvm_jit_impl::LlvmJit<'static>),
}

pub struct JitSession {
    engine: JitEngine,
    state: JitState,
}

impl JitSession {
    pub fn new(config: JitConfig) -> Result<Self, JitError> {
        let engine = match config.backend {
            #[cfg(feature = "cranelift")]
            Backend::Cranelift => {
                JitEngine::Cranelift(cranelift_jit_impl::CraneliftJit::new(&config)?)
            }
            #[cfg(feature = "llvm")]
            Backend::Llvm => JitEngine::Llvm(llvm_jit_impl::LlvmJit::new(&config)?),
            other => {
                return Err(format!("backend {:?} does not support jit", other).into());
            }
        };

        Ok(Self {
            engine,
            state: JitState::Building,
        })
    }

    pub fn module(&mut self, module: &Module) -> Result<(), JitError> {
        if self.state != JitState::Building {
            return Err("jit session not in building state".into());
        }

        match &mut self.engine {
            #[cfg(feature = "cranelift")]
            JitEngine::Cranelift(jit) => jit.module(module),
            #[cfg(feature = "llvm")]
            JitEngine::Llvm(jit) => jit.module(module),
        }
    }

    pub fn finalize(&mut self) -> Result<(), JitError> {
        if self.state != JitState::Building {
            return Err("jit session not in building state".into());
        }

        if self.state == JitState::Finalized {
            return Err("jit session already finalized".into());
        }

        match &mut self.engine {
            #[cfg(feature = "cranelift")]
            JitEngine::Cranelift(jit) => jit.finalize(),
            #[cfg(feature = "llvm")]
            JitEngine::Llvm(jit) => {
                if jit.engine.is_none() {
                    return Err("llvm jit engine not initialized".into());
                }
                Ok(())
            }
        }?;
        self.state = JitState::Finalized;
        Ok(())
    }

    pub unsafe fn symbol<P: Copy>(&self, name: &str) -> Result<P, JitError> {
        if self.state != JitState::Finalized {
            return Err("jit session not finalized".into());
        }

        let raw_ptr = match &self.engine {
            #[cfg(feature = "cranelift")]
            JitEngine::Cranelift(jit) => jit.symbol_ptr(name)?,
            #[cfg(feature = "llvm")]
            JitEngine::Llvm(jit) => jit.symbol_ptr(name)?,
        };

        if raw_ptr.is_null() {
            return Err(format!("jit symbol `{}` resolved to null", name).into());
        }

        unsafe { Ok(std::mem::transmute_copy::<*const c_void, P>(&raw_ptr)) }
    }
}

#[cfg(feature = "cranelift")]
mod cranelift_jit_impl {
    use super::*;
    use cranelift::codegen::settings::{self, Configurable};
    use cranelift_module::default_libcall_names;
    use fear_codegen_cranelift::CraneliftCodegen;
    use fear_link::link_modules;

    #[derive(Debug)]
    pub struct CraneliftJit {
        modules: Vec<Module>,
        codegen: CraneliftCodegen<cranelift_jit::JITModule>,
    }

    impl CraneliftJit {
        fn create_codegen(
            config: &JitConfig,
        ) -> Result<CraneliftCodegen<cranelift_jit::JITModule>, JitError> {
            let mut flag_builder = settings::builder();
            flag_builder.set("is_pic", if config.pic { "true" } else { "false" })?;
            let flags = settings::Flags::new(flag_builder);
            let isa = cranelift::codegen::isa::lookup(config.triple.clone())
                .unwrap()
                .finish(flags)
                .unwrap();
            Ok(CraneliftCodegen::new_jit(
                config.triple.clone(),
                isa,
                default_libcall_names(),
            ))
        }

        pub fn new(config: &JitConfig) -> Result<Self, JitError> {
            Ok(Self {
                modules: Vec::new(),
                codegen: Self::create_codegen(config)?,
            })
        }

        pub fn module(&mut self, m: &Module) -> Result<(), JitError> {
            self.modules.push(m.clone());
            Ok(())
        }

        pub fn finalize(&mut self) -> Result<(), JitError> {
            let m = link_modules("anonymous", &self.modules).unwrap().module;
            self.codegen.lower_module(&m);
            self.codegen.finalize();
            Ok(())
        }

        pub fn symbol_ptr(&self, name: &str) -> Result<*const c_void, JitError> {
            let m = self.codegen.get_module();

            let func_id = self
                .codegen
                .func_id(
                    self.codegen
                        .func_id_by_name(name)
                        .ok_or_else(|| format!("unknown function '{}'", name))?,
                )
                .unwrap();

            let code_ptr: *const u8 = m.get_finalized_function(func_id);
            Ok(code_ptr.cast::<c_void>())
        }
    }
}

#[cfg(feature = "llvm")]
mod llvm_jit_impl {
    use super::*;
    use crate::ToLlvmOptLevel;

    use fear_codegen_llvm::{
        LlvmCodegen, LlvmTarget,
        inkwell::{
            self,
            context::Context,
            execution_engine::ExecutionEngine,
            targets::{CodeModel, InitializationConfig, RelocMode, Target, TargetTriple},
        },
    };

    #[derive(Debug)]
    pub struct LlvmJit<'a> {
        pub(crate) engine: Option<ExecutionEngine<'a>>,
        target: LlvmTarget,
        context: Box<Context>,
        opt_level: inkwell::OptimizationLevel,
    }

    impl<'a> LlvmJit<'a> {
        pub fn new(config: &JitConfig) -> Result<Self, JitError> {
            let reloc_mode = if config.pic {
                RelocMode::PIC
            } else {
                RelocMode::Default
            };

            Target::initialize_all(&InitializationConfig::default());

            let triple = TargetTriple::create(&config.triple.to_string());
            let target =
                Target::from_triple(&triple).map_err(|e| format!("llvm target error: {e}"))?;

            let machine = target
                .create_target_machine(
                    &triple,
                    "generic",
                    "",
                    config.opt_level.to_llvm(),
                    reloc_mode,
                    CodeModel::JITDefault,
                )
                .ok_or("failed to create target machine")?;

            let context = Box::new(Context::create());

            Ok(Self {
                engine: None,
                target: LlvmTarget::new(config.triple.clone(), machine),
                context,
                opt_level: config.opt_level.to_llvm(),
            })
        }

        pub fn module(&mut self, module: &Module) -> Result<(), JitError> {
            // Context is owned by LlvmJit and outlives ExecutionEngine.
            let context: &'static Context = unsafe { &*(self.context.as_ref() as *const Context) };

            // LlvmCodegen<'_>
            let mut codegen = LlvmCodegen::new(&module.name, &self.target, context);

            codegen.lower_module(module);

            let llvm_module = codegen.take_module();

            if let Some(engine) = &self.engine {
                engine
                    .add_module(&llvm_module)
                    .map_err(|_| "failed to add llvm module")?;
            } else {
                let engine = llvm_module
                    .create_jit_execution_engine(self.opt_level)
                    .map_err(|e| format!("failed to create jit engine: {e}"))?;

                self.engine = Some(unsafe {
                    std::mem::transmute::<ExecutionEngine<'_>, ExecutionEngine<'a>>(engine)
                });
            }

            Ok(())
        }

        pub fn symbol_ptr(&self, name: &str) -> Result<*const c_void, JitError> {
            let engine = self
                .engine
                .as_ref()
                .ok_or("no llvm modules have been compiled")?;

            let address = engine
                .get_function_address(name)
                .map_err(|e| format!("failed to resolve `{name}`: {e}"))?;

            if address == 0 {
                return Err(format!("llvm symbol `{name}` resolved to null").into());
            }

            Ok(address as *const c_void)
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    type BinaryFn = unsafe extern "C" fn(i64, i64) -> i64;

    fn make_add_module() -> Module {
        let mut module = Module::new("jit_test");

        let mut fd = FunctionDef::new();
        let entry = fd.get_entry();

        let lhs = fd.add_param(Type::Int64);
        let rhs = fd.add_param(Type::Int64);

        let result = fd.make_int_add(entry, Type::Int64, lhs, rhs);
        fd.make_ret(entry, Some(result));

        let func = Function::definition("add", FunctionSignature::new(vec![Type::Int64, Type::Int64], Type::Int64), Linkage::External, CallingConvention::default(), fd);
        module.add_function(func);

        module
    }

    fn make_sub_module() -> Module {
        let mut module = Module::new("jit_test");

        let mut fd = FunctionDef::new();
        let entry = fd.get_entry();

        let lhs = fd.add_param(Type::Int64);
        let rhs = fd.add_param(Type::Int64);

        let result = fd.make_int_sub(entry, Type::Int64, lhs, rhs);
        fd.make_ret(entry, Some(result));

        let func = Function::definition("sub", FunctionSignature::new(vec![Type::Int64, Type::Int64], Type::Int64), Linkage::External, CallingConvention::default(), fd);
        module.add_function(func);

        module
    }


    #[test]
    fn jit_config_default() {
        let config = JitConfig::default();

        assert_eq!(config.triple, Triple::host());
        assert_eq!(config.opt_level, OptLevel::Default);
        assert!(!config.pic);
    }

    #[test]
    fn jit_session_starts_in_building_state() {
        let config = JitConfig::default();
        let jit = JitSession::new(config).unwrap();

        assert_eq!(jit.state, JitState::Building);
    }

    #[test]
    fn jit_session_rejects_symbol_before_finalize() {
        let jit = JitSession::new(JitConfig::default()).unwrap();

        let result = unsafe {
            jit.symbol::<BinaryFn>("add")
        };

        assert!(result.is_err());
    }

    #[test]
    fn jit_session_compiles_module() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();
        let module = make_add_module();

        jit.module(&module).unwrap();

        assert_eq!(jit.state, JitState::Building);
    }

    #[test]
    fn jit_session_finalizes() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();
        let module = make_add_module();

        jit.module(&module).unwrap();
        jit.finalize().unwrap();

        assert_eq!(jit.state, JitState::Finalized);
    }

    #[test]
    fn jit_session_rejects_double_finalize() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();
        let module = make_add_module();

        jit.module(&module).unwrap();
        jit.finalize().unwrap();

        assert!(jit.finalize().is_err());
    }

    #[test]
    fn jit_session_executes_function() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();
        let module = make_add_module();

        jit.module(&module).unwrap();
        jit.finalize().unwrap();

        let add: BinaryFn = unsafe {
            jit.symbol("add").unwrap()
        };

        assert_eq!(unsafe { add(10, 20) }, 30);
        assert_eq!(unsafe { add(-10, 20) }, 10);
        assert_eq!(unsafe { add(0, 0) }, 0);
    }

    #[test]
    fn jit_session_rejects_unknown_symbol() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();

        jit.module(&make_add_module()).unwrap();
        jit.finalize().unwrap();

        let result = unsafe {
            jit.symbol::<BinaryFn>("unknown_function")
        };

        assert!(result.is_err());
    }

    #[test]
    fn jit_session_accepts_multiple_modules() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();

        jit.module(&make_add_module()).unwrap();
        jit.module(&make_sub_module()).unwrap();

        jit.finalize().unwrap();

        let add: BinaryFn = unsafe {
            jit.symbol("add").unwrap()
        };

        let sub: BinaryFn = unsafe {
            jit.symbol("sub").unwrap()
        };

        assert_eq!(unsafe { add(10, 20) }, 30);
        assert_eq!(unsafe { sub(20, 10) }, 10);
    }

    #[test]
    fn jit_session_rejects_module_after_finalize() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();

        jit.module(&make_add_module()).unwrap();
        jit.finalize().unwrap();

        let result = jit.module(&make_sub_module());

        assert!(result.is_err());
    }
}
