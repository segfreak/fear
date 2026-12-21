use clap::*;
use fear::passes::Pipeline;
use fear::prelude::*;
use fear_tools::{optimize_module, read_module, styles};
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
    /// Controls the intensity of IR and backend optimization passes applied
    /// prior to JIT compilation.
    #[arg(
        long = "opt",
        value_enum,
        value_name = "LEVEL",
        default_value_t = OptLevel::None
    )]
    opt_level: OptLevel,

    /// Custom optimization pipeline.
    ///
    /// Accepts a comma-separated list of optimization passes.
    /// Cannot be used together with `--opt`.
    #[arg(long = "pipeline", value_name = "PASSES", conflicts_with = "opt_level")]
    pipeline: Option<Pipeline>,

    /// Maximum number of optimization pipeline iterations.
    ///
    /// The pipeline is repeatedly executed until no pass makes changes
    /// or this iteration limit is reached.
    #[arg(
        long = "max-pipeline-iterations",
        value_name = "COUNT",
        default_value_t = 8,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    max_pipeline_iterations: u32,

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

    let mut module = read_module(&cli.input)?;

    let pipeline = cli
        .pipeline
        .unwrap_or(Pipeline::from_opt_level(cli.opt_level));
    optimize_module(&mut module, &triple, pipeline, cli.max_pipeline_iterations);

    fear_binary::write_to_file::<Module>(
        &module,
        &cli.output.unwrap_or(cli.input),
        fear_binary::Compression::default(),
    )?;
    Ok(())
}
