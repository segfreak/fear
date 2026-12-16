use clap::*;
use fear::prelude::*;
use fear_tools::{read_module, styles};
use std::path::PathBuf;
use std::str::FromStr;
use target_lexicon::*;

#[derive(Parser, Debug)]
#[command(
    name = "fear-opt",
    author,
    version,
    about = "FEAR module IR optimizer",
    long_about = "Reads a FEAR module (.fbm or .ftm), runs target-aware IR and optional \
                  Expression Tree optimization passes, and writes the optimized module as `.fbm`.",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR module (.fbm or .ftm).
    ///
    /// Path to the binary or textual FEAR IR module to optimize.
    input: PathBuf,

    /// Output FEAR binary module (.fbm).
    ///
    /// Specifies the destination file path. If omitted, overwrites the input
    /// file in place.
    #[arg(short = 'o', long = "output", value_name = "FILE")]
    output: Option<PathBuf>,

    /// Optimization level.
    ///
    /// Controls the intensity of IR optimization passes applied to the module.
    /// Defaults to `default` if omitted.
    #[arg(long = "opt", value_enum, value_name = "LEVEL")]
    opt_level: Option<OptLevel>,

    /// Enable high-level Expression Tree optimizations.
    ///
    /// Lifts function bodies into Expression Trees, runs cost-guided rewrite
    /// passes, and lowers them back to FEAR IR followed by cleanup passes.
    #[arg(long = "enable-exprtree")]
    exprtree: bool,

    /// Maximum number of Expression Tree optimization passes.
    ///
    /// Caps the pass pipeline iterations per function when `--enable-exprtree`
    /// is active.
    #[arg(
        long = "exprtree-max-passes",
        value_name = "COUNT",
        default_value_t = 64,
        requires = "exprtree"
    )]
    exprtree_max_passes: i32,

    /// Target platform triple.
    ///
    /// Specifies the target architecture, vendor, OS, and ABI in standard
    /// `<arch>-<vendor>-<os>-<env>` format (e.g., `x86_64-unknown-linux-gnu`)
    /// for target-specific cost models and transforms. Defaults to the host triple.
    #[arg(
        short = 't',
        long = "triple",
        value_name = "TRIPLE",
        value_parser = |s: &str| Triple::from_str(s).map_err(|e| e.to_string()),
    )]
    triple: Option<Triple>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let triple = cli.triple.unwrap_or_else(Triple::host);
    let lvl = cli.opt_level.unwrap_or(OptLevel::Default);

    let mut module = read_module(&cli.input)?;
    module.optimize(lvl, &triple);

    if cli.exprtree {
        let function_ids: Vec<_> = module.functions.keys().copied().collect();

        for id in function_ids {
            let old_def = module
                .get_function(id)
                .and_then(|func| func.get_definition())
                .cloned();

            if let Some(def) = old_def {
                let mut tdef = fear_codegen_exprtree::codegen(&def);
                let before = tdef.get_cost();

                let res = fear_exprtree::passes::PassManager::optimize_with_pipeline(
                    &fear_exprtree::passes::Pipeline::with_level(cli.exprtree_max_passes, lvl),
                    &triple,
                    &module,
                    &mut tdef,
                );

                let after = tdef.get_cost();

                log::debug!(
                    "tree optimiser performed {} passes ({lvl:?})",
                    res.passes.len()
                );
                log::debug!("is profitable: {}", before > after);

                let new_def = exprtree_codegen_fear::codegen(&tdef);

                if let Some(func) = module.get_function_mut(id)
                    && let Some(def_ref) = func.get_definition_mut()
                {
                    *def_ref = new_def;
                }
            }
        }

        module.optimize(cli.opt_level.unwrap_or(OptLevel::Default), &triple);
    }

    fear_binary::write_to_file::<Module>(
        &module,
        &cli.output.unwrap_or(cli.input),
        fear_binary::Compression::default(),
    )?;
    Ok(())
}
