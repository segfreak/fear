use clap::*;
use fear::passes::Pipeline;
use fear::prelude::*;
use fear_driver::{init_tracing, optimize_module, read_module, styles};
use std::path::PathBuf;
use std::str::FromStr;
use target_lexicon::*;

#[derive(Parser, Debug)]
#[command(
    name = "fear-opt",
    author,
    version,
    about = "FEAR IR optimizer",
    styles = styles(),
    arg_required_else_help = true,
    next_line_help = false,
    term_width = 120,
)]
struct Cli {
    /// Input module.
    input: PathBuf,

    /// Output module (overwrites input if omitted).
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Target triple.
    #[arg(short, long, value_name = "TRIPLE", value_parser = |s: &str| {
        Triple::from_str(s).map_err(|e| e.to_string())
    })]
    triple: Option<Triple>,

    /// IR optimization level.
    #[arg(long, value_name = "LEVEL", value_enum, default_value_t = OptLevel::None)]
    opt: OptLevel,

    /// Custom optimization pipeline.
    #[arg(long, conflicts_with = "opt")]
    pipeline: Option<Pipeline>,

    /// Maximum pipeline iterations.
    #[arg(long, value_name = "COUNT", default_value_t = 8, value_parser = clap::value_parser!(u32).range(1..))]
    max_pipeline_iterations: u32,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let cli = Cli::parse();

    let triple = cli.triple.unwrap_or_else(Triple::host);

    let mut module = read_module(&cli.input)?;

    let pipeline = cli.pipeline.unwrap_or(Pipeline::from_opt_level(cli.opt));
    optimize_module(&mut module, &triple, pipeline, cli.max_pipeline_iterations);

    fear_binary::write_to_file::<Module>(
        &module,
        &cli.output.unwrap_or(cli.input),
        fear_binary::Compression::default(),
    )?;
    Ok(())
}
