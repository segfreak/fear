pub mod resolver;

use fear::prelude::OptLevel;
use std::{ffi::c_void, fs::File, path::Path, sync::Arc};
use target_lexicon::Triple;

use libloading::Library;

use fear::prelude::*;

use crate::{Backend, jit::resolver::SymbolResolver};

pub type JitError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitConfig {
    pub backend: Backend,
    pub opt_level: OptLevel,
    pub pic: bool,
}

impl JitConfig {
    pub fn new(backend: Backend, opt_level: OptLevel, pic: bool) -> Self {
        Self {
            backend,
            opt_level,
            pic,
        }
    }
}

impl Default for JitConfig {
    fn default() -> Self {
        Self {
            backend: Backend::new_for_jit().expect("backend new_for_jit failure"),
            opt_level: OptLevel::default(),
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
    symbols: Arc<SymbolResolver>,
}

impl JitSession {
    pub fn new(config: JitConfig) -> Result<Self, JitError> {
        let symbols = Arc::new(SymbolResolver::default());

        let engine = match config.backend {
            #[cfg(feature = "cranelift")]
            Backend::Cranelift => JitEngine::Cranelift(cranelift_jit_impl::CraneliftJit::new(
                &config,
                symbols.clone(),
            )?),

            #[cfg(feature = "llvm")]
            Backend::Llvm => {
                JitEngine::Llvm(llvm_jit_impl::LlvmJit::new(&config, symbols.clone())?)
            }

            other => {
                return Err(format!("backend {:?} does not support jit", other).into());
            }
        };

        Ok(Self {
            engine,
            state: JitState::Building,
            symbols,
        })
    }

    fn ensure_building(&self) -> Result<(), JitError> {
        if self.state != JitState::Building {
            return Err("jit session not in building state".into());
        }
        Ok(())
    }

    pub fn load_library<P: AsRef<Path>>(
        &mut self,
        path: P,
        names: &[&str],
    ) -> Result<(), JitError> {
        tracing::debug!("load_library({}, {:?})", path.as_ref().display(), names);

        self.ensure_building()?;

        let path = path.as_ref();

        let library = unsafe { Library::new(path) }
            .map_err(|e| format!("failed to load library `{}`: {e}", path.display()))?;

        self.symbols.load_library(library, names)?;

        tracing::debug!(
            "registered {} lazy exports from {}",
            names.len(),
            path.display()
        );

        Ok(())
    }

    pub fn load_entire_library<P: AsRef<Path>>(&mut self, path: P) -> Result<(), JitError> {
        self.ensure_building()?;

        let exports = get_library_exports(&path)?;

        let refs: Vec<&str> = exports.iter().map(String::as_str).collect();

        self.load_library(path, &refs)
    }

    /// Binds `name` to a host address (function or data) visible to JIT'd code.
    /// Rebinding an existing name replaces it.
    // pub fn bind_global_addr(&mut self, name: &str, addr: *const c_void) -> Result<(), JitError> {
    //     self.ensure_building()?;

    //     if name.is_empty() {
    //         return Err("cannot bind empty symbol name".into());
    //     }
    //     if addr.is_null() {
    //         return Err(format!("cannot bind `{name}` to a null address").into());
    //     }

    //     self.symbols
    //         .write()
    //         .map_err(|_| "external symbol table poisoned")?
    //         .insert(name.to_owned(), addr as usize);
    //     Ok(())
    // }

    pub fn module(&mut self, module: &Module) -> Result<(), JitError> {
        self.ensure_building()?;

        match &mut self.engine {
            #[cfg(feature = "cranelift")]
            JitEngine::Cranelift(jit) => jit.module(module),
            #[cfg(feature = "llvm")]
            JitEngine::Llvm(jit) => jit.module(module),
        }
    }

    pub fn finalize(&mut self) -> Result<(), JitError> {
        self.ensure_building()?;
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
    use crate::cranelift::codegen::settings::{self, Configurable};
    use crate::cranelift_module::default_libcall_names;
    use fear_codegen_cranelift::CraneliftCodegen;
    use fear_link::{link_modules, module_names_iter};

    #[derive(Debug)]
    pub struct CraneliftJit {
        modules: Vec<Module>,
        codegen: CraneliftCodegen<fear_codegen_cranelift::JITModule>,
    }

    impl CraneliftJit {
        fn create_codegen(
            config: &JitConfig,
            symbol_resolver: Arc<SymbolResolver>,
        ) -> Result<CraneliftCodegen<fear_codegen_cranelift::JITModule>, JitError> {
            let mut flag_builder = settings::builder();
            flag_builder.set("is_pic", if config.pic { "true" } else { "false" })?;
            let flags = settings::Flags::new(flag_builder);

            let isa_builder = fear_codegen_cranelift::cranelift_native::builder()
                .map_err(|e| format!("failed to detect host CPU: {}", e))?;

            let isa = isa_builder
                .finish(flags)
                .map_err(|e| format!("failed to initialize cranelift isa: {}", e))?;

            let lookup = move |name: &str| -> Option<*const u8> {
                let addr = symbol_resolver.resolve(name).map(|addr| addr as *const u8);

                tracing::trace!("lookup {} = {:?}", name, addr);

                addr
            };

            Ok(CraneliftCodegen::new_jit_with_symbol_lookup(
                Triple::host(),
                isa,
                default_libcall_names(),
                Box::new(lookup),
            ))
        }

        pub fn new(
            config: &JitConfig,
            symbol_resolver: Arc<SymbolResolver>,
        ) -> Result<Self, JitError> {
            for (name, address) in symbol_resolver.addresses().read().unwrap().iter() {
                tracing::trace!("{name}: {address:#x}");
            }

            Ok(Self {
                modules: Vec::new(),
                codegen: Self::create_codegen(config, symbol_resolver)?,
            })
        }

        pub fn module(&mut self, m: &Module) -> Result<(), JitError> {
            self.modules.push(m.clone());
            Ok(())
        }

        pub fn finalize(&mut self) -> Result<(), JitError> {
            let names = module_names_iter(&self.modules);
            let total_len = names
                .clone()
                .map(|s| s.len() + 1)
                .sum::<usize>()
                .saturating_sub(1);

            let mut name = String::with_capacity(total_len);
            for (i, s) in names.enumerate() {
                if i > 0 {
                    name.push(',');
                }
                name.push_str(s);
            }

            let m = link_modules(name, &self.modules).unwrap().module;
            self.codegen.lower_module(&m)?;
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
            targets::{
                CodeModel, InitializationConfig, RelocMode, Target, TargetMachine, TargetTriple,
            },
        },
    };

    #[derive(Debug)]
    pub struct LlvmJit<'a> {
        pub(crate) engine: Option<ExecutionEngine<'a>>,
        target: LlvmTarget,
        context: Box<Context>,
        opt_level: inkwell::OptimizationLevel,
        symbol_resolver: Arc<SymbolResolver>,
    }

    impl<'a> LlvmJit<'a> {
        pub fn new(
            config: &JitConfig,
            symbol_resolver: Arc<SymbolResolver>,
        ) -> Result<Self, JitError> {
            let reloc_mode = if config.pic {
                RelocMode::PIC
            } else {
                RelocMode::Default
            };

            Target::initialize_all(&InitializationConfig::default());

            let triple = TargetTriple::create(&Triple::host().to_string());
            let target =
                Target::from_triple(&triple).map_err(|e| format!("llvm target error: {e}"))?;

            let cpu = TargetMachine::get_host_cpu_name().to_string();
            let features = TargetMachine::get_host_cpu_features().to_string();

            let machine = target
                .create_target_machine(
                    &triple,
                    &cpu,
                    &features,
                    config.opt_level.to_llvm(),
                    reloc_mode,
                    CodeModel::JITDefault,
                )
                .ok_or("failed to create target machine")?;

            let context = Box::new(Context::create());

            Ok(Self {
                engine: None,
                target: LlvmTarget::new(Triple::host(), machine),
                context,
                opt_level: config.opt_level.to_llvm(),
                symbol_resolver,
            })
        }

        pub fn module(&mut self, module: &Module) -> Result<(), JitError> {
            let imports: Vec<String> = module.collect_import_symbols();

            self.symbol_resolver
                .resolve_all(&imports.iter().map(String::as_str).collect::<Vec<_>>());

            let context: &'static Context = unsafe { &*(self.context.as_ref() as *const Context) };

            let mut codegen = LlvmCodegen::new(&module.name, &self.target, context);
            codegen.lower_module(module)?;
            let llvm_module = codegen.get_module().clone();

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

            let engine = self.engine.as_ref().expect("engine just initialized");

            for f in llvm_module.get_functions() {
                if f.count_basic_blocks() == 0 {
                    if let Some(addr) = f
                        .get_name()
                        .to_str()
                        .ok()
                        .and_then(|n| self.symbol_resolver.resolve(n))
                    {
                        engine.add_global_mapping(&f, addr);
                    }
                }
            }
            for g in llvm_module.get_globals() {
                if g.is_declaration() {
                    if let Some(addr) = g
                        .get_name()
                        .to_str()
                        .ok()
                        .and_then(|n| self.symbol_resolver.resolve(n))
                    {
                        engine.add_global_mapping(&g, addr);
                    }
                }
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

pub fn get_library_exports<P: AsRef<Path>>(path: P) -> Result<Vec<String>, JitError> {
    tracing::trace!("get_library_exports({})", path.as_ref().to_string_lossy());

    use goblin::Object;
    use memmap2::Mmap;

    let file = File::open(path)?;
    let mmap = unsafe { Mmap::map(&file)? };

    let mut names = Vec::new();

    match Object::parse(&mmap)? {
        Object::Elf(elf) => {
            names.extend(
                elf.dynsyms
                    .iter()
                    .filter(|sym| {
                        sym.is_function()
                            && sym.st_shndx != goblin::elf::section_header::SHN_UNDEF as usize
                            && matches!(
                                sym.st_bind(),
                                goblin::elf::sym::STB_GLOBAL | goblin::elf::sym::STB_WEAK
                            )
                            && matches!(
                                sym.st_visibility(),
                                goblin::elf::sym::STV_DEFAULT | goblin::elf::sym::STV_PROTECTED
                            )
                    })
                    .filter_map(|sym| elf.dynstrtab.get_at(sym.st_name))
                    .map(String::from),
            );
        }

        Object::PE(pe) => {
            names.extend(
                pe.exports
                    .iter()
                    .filter(|export| export.name.is_some() && export.rva != 0)
                    .filter_map(|export| export.name)
                    .map(String::from),
            );
        }

        // Object::Mach(Mach::Binary(mach)) => {
        //     if let Ok(exports) = mach.exports() {
        //         names.extend(exports.iter().map(|export| export.name().to_string()));
        //     }
        // }

        // Object::Mach(Mach::Fat(mach)) => {
        //     for entry in mach.iter_arches() {
        //         let entry = entry?;

        //         let Object::Mach(Mach::Binary(mach)) =
        //             Object::parse(&mmap[entry.offset as usize..])?
        //         else {
        //             continue;
        //         };

        //         if let Ok(exports) = mach.exports() {
        //             names.extend(exports.iter().map(|export| export.name().to_string()));
        //         }
        //     }
        // }
        obj => {
            unimplemented!("object-type {:?}", obj)
        }
    }

    names.sort();
    names.dedup();

    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::ffi::{CStr, c_char};

    use super::*;

    type BinaryFn = unsafe extern "C" fn(i64, i64) -> i64;

    fn make_add_module() -> Module {
        let mut module = Module::new("jit_test");

        let mut fd = FunctionDef::new();
        let entry = fd.entry();

        let lhs = fd.add_param(Type::Int64);
        let rhs = fd.add_param(Type::Int64);

        let result = fd.make_int_add(entry, Type::Int64, lhs, rhs);
        fd.make_ret(entry, Some(result));

        let func = Function::define(
            "add",
            FunctionSignature::new(vec![Type::Int64, Type::Int64], Type::Int64),
            Linkage::External,
            CallingConvention::default(),
            fd,
        );
        module.add_function(func);

        module
    }

    fn make_sub_module() -> Module {
        let mut module = Module::new("jit_test");

        let mut fd = FunctionDef::new();
        let entry = fd.entry();

        let lhs = fd.add_param(Type::Int64);
        let rhs = fd.add_param(Type::Int64);

        let result = fd.make_int_sub(entry, Type::Int64, lhs, rhs);
        fd.make_ret(entry, Some(result));

        let func = Function::define(
            "sub",
            FunctionSignature::new(vec![Type::Int64, Type::Int64], Type::Int64),
            Linkage::External,
            CallingConvention::default(),
            fd,
        );
        module.add_function(func);

        module
    }

    #[test]
    fn jit_config_default() {
        let config = JitConfig::default();

        assert_eq!(config.opt_level, OptLevel::default());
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

        let result = unsafe { jit.symbol::<BinaryFn>("add") };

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

        let add: BinaryFn = unsafe { jit.symbol("add").unwrap() };

        assert_eq!(unsafe { add(10, 20) }, 30);
        assert_eq!(unsafe { add(-10, 20) }, 10);
        assert_eq!(unsafe { add(0, 0) }, 0);
    }

    #[test]
    fn jit_session_rejects_unknown_symbol() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();

        jit.module(&make_add_module()).unwrap();
        jit.finalize().unwrap();

        let result = unsafe { jit.symbol::<BinaryFn>("unknown_function") };

        assert!(result.is_err());
    }

    #[test]
    fn jit_session_accepts_multiple_modules() {
        let mut jit = JitSession::new(JitConfig::default()).unwrap();

        jit.module(&make_add_module()).unwrap();
        jit.module(&make_sub_module()).unwrap();

        jit.finalize().unwrap();

        let add: BinaryFn = unsafe { jit.symbol("add").unwrap() };
        let sub: BinaryFn = unsafe { jit.symbol("sub").unwrap() };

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

    // #[test]
    // fn bind_global_addr_rejects_null_and_empty() {
    //     let mut jit = JitSession::new(JitConfig::default()).unwrap();
    //     assert!(jit.bind_global_addr("x", std::ptr::null()).is_err());
    //     let v = 0u8;
    //     assert!(
    //         jit.bind_global_addr("", &v as *const u8 as *const c_void)
    //             .is_err()
    //     );
    // }

    // #[test]
    // fn bind_global_addr_rejected_after_finalize() {
    //     let mut jit = JitSession::new(JitConfig::default()).unwrap();
    //     jit.module(&make_add_module()).unwrap();
    //     jit.finalize().unwrap();
    //     let v = 0u8;
    //     assert!(
    //         jit.bind_global_addr("x", &v as *const u8 as *const c_void)
    //             .is_err()
    //     );
    // }

    #[test]
    fn test_globals() {
        let m = fear::tests::build_global_test(&Triple::host());

        let mut jit = JitSession::new(JitConfig::default()).unwrap();
        jit.module(&m).unwrap();
        jit.finalize().unwrap();

        // let get_counter = m.lookup_function("get_counter").unwrap();
        // let set_counter = m.lookup_function("set_counter").unwrap();
        // let increment_counter = m.lookup_function("increment_counter").unwrap();
        // let get_constant = m.lookup_function("get_constant").unwrap();
        // let get_message = m.lookup_function("get_message").unwrap();

        unsafe {
            let get_counter = jit
                .symbol::<unsafe extern "C" fn() -> i32>("get_counter")
                .unwrap();
            let set_counter = jit
                .symbol::<unsafe extern "C" fn(i32)>("set_counter")
                .unwrap();
            let increment_counter = jit
                .symbol::<unsafe extern "C" fn() -> i32>("increment_counter")
                .unwrap();
            let get_constant = jit
                .symbol::<unsafe extern "C" fn() -> i32>("get_constant")
                .unwrap();
            let get_message = jit
                .symbol::<unsafe extern "C" fn() -> *const c_char>("get_message")
                .unwrap();
            set_counter(10);
            assert_eq!(get_counter(), 10);
            assert_eq!(increment_counter(), 11);

            println!("get_constant() = {}", get_constant());

            let msg_ptr = get_message();
            assert!(!msg_ptr.is_null());

            let msg = CStr::from_ptr(msg_ptr).to_str().expect("Invalid UTF-8");
            assert_eq!(msg, "Hello from fear!");
        }
    }
}
