use clap::*;
use fear::prelude::*;
use fear_tools::styles;
use std::path::PathBuf;
use std::str::FromStr;
use target_lexicon::*;

#[derive(Parser, Debug)]
#[command(
    name = "fearopt",
    author,
    version,
    about = "Fear binary-module optimizer",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    #[arg(help = "Input Fear Binary IR module (.bin)")]
    input: PathBuf,

    #[arg(
        short = 'o',
        help = "Output file path (defaults to stdout for text, file for objects)"
    )]
    output_path: Option<PathBuf>,

    #[arg(long = "opt", value_enum)]
    opt_level: Option<OptLevel>,

    #[arg(
        long = "enable-exprtree",
        help = "Enable high-level Expression Tree optimizations"
    )]
    exprtree: bool,

    #[arg(long = "exprtree-max-passes", help = "", default_value = "64")]
    exprtree_max_passes: i32,

    #[arg(
        short = 't',
        long = "triple", 
        value_parser = |s: &str| target_lexicon::Triple::from_str(s).map_err(|e| e.to_string()),
        help = "Target platform triple (defaults to host)"
    )]
    triple: Option<Triple>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let triple = cli.triple.unwrap_or_else(Triple::host);
    let lvl = cli.opt_level.unwrap_or(OptLevel::Default);

    let mut module = fear_binary::load_from_file::<Module>(&cli.input)
        .map_err(|e| format!("failed to load module file: {}", e))?;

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
        &cli.output_path.unwrap_or(cli.input),
        fear_binary::Compression::default(),
    )?;
    Ok(())
}
