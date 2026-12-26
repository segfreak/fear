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
#[cfg(feature = "forge")]
use fear_codegen_forge::forge;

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
            OptLevel::Basic | OptLevel::Standard => {
                fear_codegen_llvm::inkwell::OptimizationLevel::Default
            }
            OptLevel::Aggressive => fear_codegen_llvm::inkwell::OptimizationLevel::Aggressive,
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
            OptLevel::Basic | OptLevel::Standard => cranelift::codegen::settings::OptLevel::Speed,
            OptLevel::Aggressive => cranelift::codegen::settings::OptLevel::SpeedAndSize,
        }
    }
}

#[cfg(feature = "forge")]
#[allow(unused)]
pub(crate) trait ToForgeOptLevel {
    fn to_forge(self) -> forge::OptLevel;
}

#[cfg(feature = "forge")]
impl ToForgeOptLevel for OptLevel {
    fn to_forge(self) -> forge::OptLevel {
        match self {
            OptLevel::None => forge::OptLevel::O0,
            OptLevel::Basic => forge::OptLevel::O1,
            OptLevel::Standard => forge::OptLevel::O2,
            OptLevel::Aggressive => forge::OptLevel::O3,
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
    #[cfg(feature = "forge")]
    #[display("forge")]
    Forge,
}

impl Backend {
    #[allow(unreachable_code)]
    pub fn first_available() -> Self {
        #[cfg(feature = "llvm")]
        {
            return Backend::Llvm;
        }

        #[cfg(feature = "cranelift")]
        {
            return Backend::Cranelift;
        }

        #[cfg(feature = "forge")]
        {
            return Backend::Forge;
        }

        Backend::Dummy
    }

    pub fn new_for_jit() -> Option<Self> {
        let supports_cranelift_arch = cfg!(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        ));

        #[cfg(feature = "cranelift")]
        if supports_cranelift_arch {
            return Some(Backend::Cranelift);
        }

        Some(Self::first_available()).filter(|b| *b != Backend::Dummy)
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
                #[cfg(all(not(feature = "llvm"), feature = "forge"))]
                {
                    Some(Self::Forge)
                }
                #[cfg(all(not(feature = "llvm"), not(feature = "forge"), feature = "cranelift"))]
                {
                    Some(Self::Cranelift)
                }
                #[cfg(all(
                    not(feature = "cranelift"),
                    not(feature = "llvm"),
                    not(feature = "forge")
                ))]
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
            #[cfg(feature = "forge")]
            Self::Forge => &[OutputType::Text, OutputType::Object],
        }
    }
}
