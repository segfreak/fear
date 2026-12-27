use clap::ValueEnum;
use enum_display::EnumDisplay;
use fear::prelude::*;
use std::io::Write;
use target_lexicon::Triple;

#[cfg(feature = "llvm")]
use fear_codegen_llvm::inkwell::OptimizationLevel;

use crate::Backend;

#[derive(Debug, EnumDisplay, Default, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum OutputType {
    Text,
    #[cfg(feature = "llvm")]
    #[display("llvm-ir")]
    LlvmIr,
    #[display("assembly")]
    Assembly,
    #[default]
    #[display("object")]
    Object,
}

impl OutputType {
    pub fn is_text(&self) -> bool {
        match self {
            Self::Text => true,
            #[cfg(feature = "llvm")]
            Self::LlvmIr => true,
            Self::Assembly => true,
            _ => false,
        }
    }
}

impl OutputType {
    pub fn extension(&self) -> &'static str {
        match self {
            #[cfg(feature = "llvm")]
            Self::LlvmIr => "ll",
            Self::Assembly => "s",
            Self::Object => "o",
            Self::Text => "ssa",
        }
    }
}

pub fn has_backend(backend: Backend) -> bool {
    match backend {
        #[cfg(feature = "llvm")]
        Backend::Llvm => true,
        #[cfg(feature = "cranelift")]
        Backend::Cranelift => true,
        #[cfg(feature = "forge")]
        Backend::Forge => true,
        _ => false,
    }
}

#[derive(Debug, Clone)]
pub struct CompilerConfig {
    /// target backend
    pub backend: Backend,
    /// output type: object, assembly, etc
    pub output_type: OutputType,
    /// target triple
    pub triple: Triple,
    /// codegen-optimisation level
    pub opt_level: OptLevel,
    /// position independent code
    pub pic: bool,
    // Host CPU Mode
    pub host_cpu: bool,
}

impl Default for CompilerConfig {
    fn default() -> Self {
        Self {
            backend: Backend::new_for_aot(OutputType::Object).unwrap_or(Backend::Dummy),
            output_type: OutputType::Object,
            triple: Triple::host(),
            opt_level: OptLevel::default(),
            pic: true,
            host_cpu: false,
        }
    }
}

impl CompilerConfig {
    pub fn new(
        output_type: OutputType,
        triple: Triple,
        opt_level: OptLevel,
        pic: bool,
        host_cpu: bool,
    ) -> Self {
        tracing::trace!(
            "creating compiler config with output_type: {:?}, triple: {}, opt_level: {:?}, pic: {}, host_cpu: {}",
            output_type,
            triple,
            opt_level,
            pic,
            host_cpu
        );
        let error_msg = format!("cannot select backend for {}", output_type);
        let backend = Backend::new_for_aot(output_type).expect(&error_msg);
        Self {
            backend,
            output_type,
            triple,
            opt_level,
            pic,
            host_cpu,
        }
    }

    pub fn with_backend(mut self, backend: Backend) -> Self {
        self.backend = backend;
        self
    }

    pub fn with_output_type(mut self, output_type: OutputType) -> Self {
        self.output_type = output_type;
        self
    }

    pub fn with_triple(mut self, triple: Triple) -> Self {
        self.triple = triple;
        self
    }

    pub fn with_opt_level(mut self, opt_level: OptLevel) -> Self {
        self.opt_level = opt_level;
        self
    }

    pub fn with_pic(mut self, pic: bool) -> Self {
        self.pic = pic;
        self
    }

    pub fn with_host_cpu(mut self, host_cpu: bool) -> Self {
        self.host_cpu = host_cpu;
        self
    }

    pub(crate) fn is_valid(&self) -> bool {
        let output_is_supported = self
            .backend
            .supported_output_types()
            .contains(&self.output_type);
        if !output_is_supported {
            tracing::error!(
                "output type {} is unsupported by {} backend",
                self.output_type,
                self.backend
            );
        }

        output_is_supported
    }
}

#[allow(unused)]
pub fn compile_module<W: Write>(
    module: &Module,
    config: &CompilerConfig,
    mut writer: W,
) -> Result<(), Box<dyn std::error::Error>> {
    if !config.is_valid() {
        tracing::error!("compiling using invalid compiler-config");
    }

    tracing::trace!("compiling with opt-level: {:?}", config.opt_level);

    match (config.backend, config.output_type) {
        (_, OutputType::Text) => {
            writer.write_all(module.dump().as_bytes());
            writer.flush();
            Ok(())
        }
        #[cfg(feature = "llvm")]
        (Backend::Llvm, ty) => {
            #[cfg(feature = "llvm")]
            {
                use fear_codegen_llvm::inkwell::{
                    self,
                    context::Context,
                    targets::{
                        CodeModel, InitializationConfig, RelocMode, Target, TargetMachine,
                        TargetTriple,
                    },
                };
                use fear_codegen_llvm::{LlvmCodegen, LlvmTarget};

                use crate::ToLlvmOptLevel;

                Target::initialize_all(&InitializationConfig::default());

                let triple = config.triple.clone();
                let llvm_ctx = Context::create();

                let cpu = if config.host_cpu {
                    TargetMachine::get_host_cpu_name().to_string()
                } else {
                    "generic".to_string()
                };

                let features = if config.host_cpu {
                    TargetMachine::get_host_cpu_features().to_string()
                } else {
                    String::new()
                };

                let target_triple = TargetTriple::create(&triple.to_string());
                let target = Target::from_triple(&target_triple).expect("invalid target triple");
                let target_machine = target
                    .create_target_machine(
                        &target_triple,
                        &cpu,
                        &features,
                        config.opt_level.to_llvm(),
                        if config.pic {
                            RelocMode::PIC
                        } else {
                            RelocMode::Static
                        },
                        CodeModel::Default,
                    )
                    .expect("failed to create TargetMachine");
                let llvm_target = LlvmTarget::new(triple, target_machine);

                let mut lowerer = LlvmCodegen::new(&module.name, &llvm_target, &llvm_ctx);
                lowerer.lower_module(module);
                let llvm_module = lowerer.get_module();
                let target_machine = lowerer.get_target_machine();

                llvm_module
                    .run_passes(
                        match config.opt_level.to_llvm() {
                            OptimizationLevel::None => "default<O0>",
                            OptimizationLevel::Less => "default<O1>",
                            OptimizationLevel::Default => "default<O2>",
                            OptimizationLevel::Aggressive => "default<O3>",
                        },
                        target_machine,
                        inkwell::passes::PassBuilderOptions::create(),
                    )
                    .unwrap();

                match ty {
                    OutputType::LlvmIr => {
                        let ir_string = llvm_module.print_to_string().to_string();
                        writer.write_all(ir_string.as_bytes())?;
                    }
                    OutputType::Assembly => {
                        let buffer = target_machine
                            .write_to_memory_buffer(
                                llvm_module,
                                inkwell::targets::FileType::Assembly,
                            )
                            .map_err(|e| format!("llvm target machine error: {:?}", e))?;
                        writer.write_all(buffer.as_slice())?;
                    }
                    OutputType::Object => {
                        let buffer = target_machine
                            .write_to_memory_buffer(llvm_module, inkwell::targets::FileType::Object)
                            .map_err(|e| format!("llvm target machine error: {:?}", e))?;
                        writer.write_all(buffer.as_slice())?;
                    }
                    _ => {
                        std::unreachable!();
                    }
                }
                writer.flush()?;
                Ok(())
            }
            #[cfg(not(feature = "llvm"))]
            {
                Err("llvm backend is not supported in this build. recompile with `llvmXX-x` feature".into())
            }
        }

        #[cfg(feature = "cranelift")]
        (Backend::Cranelift, OutputType::Object) => {
            #[cfg(feature = "cranelift")]
            {
                use crate::ToCraneliftOptLevel;
                use crate::cranelift::codegen::settings::{self, Configurable};
                use crate::cranelift_module::default_libcall_names;
                use fear_codegen_cranelift::CraneliftCodegen;

                let mut flag_builder = crate::cranelift::codegen::settings::builder();
                flag_builder
                    .set("use_colocated_libcalls", "false")
                    .map_err(|e| format!("cranelift config error: {:?}", e))?;

                if config.pic {
                    flag_builder
                        .set("is_pic", "true")
                        .map_err(|e| format!("cranelift config error: {:?}", e))?;
                }

                let opt_level = config.opt_level.to_cranelift();
                tracing::debug!("cranelift opt-level is {}", opt_level);
                flag_builder
                    .set("opt_level", &opt_level.to_string())
                    .map_err(|e| format!("cranelift config error: {:?}", e))?;

                let flags = crate::cranelift::codegen::settings::Flags::new(flag_builder);
                let isa_builder = if config.host_cpu {
                    tracing::debug!("using native host CPU");

                    fear_codegen_cranelift::cranelift_native::builder()
                        .map_err(|e| format!("failed to detect host CPU: {}", e))?
                } else {
                    tracing::debug!("using target triple: {}", config.triple);

                    fear_codegen_cranelift::cranelift::codegen::isa::lookup(config.triple.clone())
                        .map_err(|e| format!("unsupported target triple: {}", e))?
                };

                let isa = isa_builder
                    .finish(flags)
                    .map_err(|e| format!("failed to initialize cranelift isa: {}", e))?;

                let mut lowerer = CraneliftCodegen::new_aot(
                    &module.name,
                    config.triple.clone(),
                    isa,
                    default_libcall_names(),
                );
                lowerer.lower_module(module);
                let object_bytes = lowerer.emit();

                writer.write_all(&object_bytes)?;
                writer.flush()?;
                Ok(())
            }
            #[cfg(not(feature = "cranelift"))]
            {
                Err("cranelift backend is not supported in this build. recompile with --features cranelift".into())
            }
        }

        #[cfg(feature = "forge")]
        (Backend::Forge, OutputType::Object) => {
            use fear_codegen_forge::ForgeCodegen;

            let mut lowerer = ForgeCodegen::new(&module.name, config.triple.clone());
            lowerer
                .lower_module(module)
                .map_err(|e| format!("Forge lowering error: {e}"))?;
            let object = lowerer
                .emit(config.opt_level)
                .map_err(|e| format!("Forge object emission error: {e}"))?;
            writer.write_all(&object)?;
            writer.flush()?;
            Ok(())
        }

        (b, t) => Err(format!("output type {:?} is not supported by {:?} backend", t, b).into()),
    }
}
