#[cfg(feature = "aot")]
pub mod aot;

#[cfg(feature = "jit")]
pub mod jit;

use fear::prelude::*;

#[cfg(feature = "aot")]
use aot::OutputType;

#[cfg(feature = "cranelift")]
pub(crate) use fear_codegen_cranelift::cranelift;

#[cfg(feature = "cranelift")]
pub(crate) use fear_codegen_cranelift::cranelift_module;

#[cfg(feature = "llvm")]
#[allow(unused)]
pub(crate) trait ToLlvmOptLevel {
    fn to_llvm(self) -> fear_codegen_llvm::inkwell::OptimizationLevel;
}

#[cfg(feature = "llvm")]
impl ToLlvmOptLevel for OptLevel {
    fn to_llvm(self) -> fear_codegen_llvm::inkwell::OptimizationLevel {
        match self {
            OptLevel::None => fear_codegen_llvm::inkwell::OptimizationLevel::None,
            OptLevel::Default => fear_codegen_llvm::inkwell::OptimizationLevel::Default,
            OptLevel::Full => fear_codegen_llvm::inkwell::OptimizationLevel::Aggressive,
        }
    }
}

#[cfg(feature = "cranelift")]
#[allow(unused)]
pub(crate) trait ToCraneliftOptLevel {
    fn to_cranelift(self) -> cranelift::codegen::settings::OptLevel;
}

#[cfg(feature = "cranelift")]
impl ToCraneliftOptLevel for OptLevel {
    fn to_cranelift(self) -> cranelift::codegen::settings::OptLevel {
        match self {
            OptLevel::None => cranelift::codegen::settings::OptLevel::None,
            OptLevel::Default => cranelift::codegen::settings::OptLevel::Speed,
            OptLevel::Full => cranelift::codegen::settings::OptLevel::SpeedAndSize,
        }
    }
}

/// Backend kind
#[derive(
    Debug, enum_display::EnumDisplay, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum,
)]
pub enum Backend {
    #[display("dummy")]
    Dummy,
    #[cfg(feature = "cranelift")]
    #[display("cranelift")]
    Cranelift,
    #[cfg(feature = "llvm")]
    #[display("llvm")]
    Llvm,
}

impl Backend {
    #[allow(unreachable_code)]
    pub fn first_available() -> Self {
        #[cfg(feature = "cranelift")]
        {
            return Backend::Cranelift;
        }

        #[cfg(feature = "llvm")]
        {
            return Backend::Llvm;
        }

        Backend::Dummy
    }

    pub fn new_for_jit() -> Option<Self> {
        #[cfg(feature = "cranelift")]
        {
            Some(Self::Cranelift)
        }
        #[cfg(all(not(feature = "cranelift"), feature = "llvm"))]
        {
            Some(Self::Llvm)
        }
        #[cfg(all(not(feature = "cranelift"), not(feature = "llvm")))]
        {
            None
        }
    }

    #[cfg(feature = "aot")]
    pub fn new_for_aot(output_type: OutputType) -> Option<Self> {
        match output_type {
            OutputType::Text => Some(Self::Dummy),

            #[cfg(feature = "llvm")]
            OutputType::LlvmIr => Some(Self::Llvm),

            OutputType::Assembly => {
                #[cfg(feature = "llvm")]
                {
                    Some(Self::Llvm)
                }
                #[cfg(not(feature = "llvm"))]
                {
                    None
                }
            }

            OutputType::Object => {
                #[cfg(feature = "llvm")]
                {
                    Some(Self::Llvm)
                }
                #[cfg(all(not(feature = "llvm"), feature = "cranelift"))]
                {
                    Some(Self::Cranelift)
                }
                #[cfg(all(not(feature = "cranelift"), not(feature = "llvm")))]
                {
                    None
                }
            }
        }
    }

    #[cfg(feature = "aot")]
    pub fn supported_output_types(&self) -> &[OutputType] {
        match self {
            #[cfg(feature = "llvm")]
            Self::Llvm => &[
                OutputType::Text,
                OutputType::LlvmIr,
                OutputType::Assembly,
                OutputType::Object,
            ],
            #[cfg(feature = "cranelift")]
            Self::Cranelift => &[OutputType::Text, OutputType::Object],
            Self::Dummy => &[OutputType::Text],
        }
    }
}
