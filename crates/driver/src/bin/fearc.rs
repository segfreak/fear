use clap::*;
use fear::passes::Pipeline;
use fear::prelude::*;
use fear_compiler_api::aot::OutputType;
use fear_compiler_api::{Backend, aot};
use fear_driver::{optimize_module, read_module, styles};
use std::str::FromStr;
use std::{fs::File, path::PathBuf};
use target_lexicon::Triple;

#[derive(Parser, Debug)]
#[command(
    name = "fearc",
    author,
    version,
    about = "FEAR module compiler",
    styles = styles(),
    arg_required_else_help = true,
    next_line_help = false,
    term_width = 120,
)]
struct Cli {
    /// Input module.
    input: PathBuf,

    /// Code generation backend.
    #[arg(short, long, value_name = "BACKEND")]
    backend: Option<Backend>,

    /// Output format.
    #[arg(long, value_name = "TYPE")]
    emit: Option<OutputType>,

    /// Output file.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Target triple.
    #[arg(
        short,
        long,
        value_name = "TRIPLE",
        value_parser = |s: &str| Triple::from_str(s).map_err(|e| e.to_string()),
    )]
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

    /// Backend optimization level.
    #[arg(long, value_name = "LEVEL", value_enum, default_value_t = OptLevel::None)]
    backend_opt: OptLevel,

    /// Generate position-independent code.
    #[arg(long)]
    pic: bool,

    /// Optimize for the host CPU.
    #[arg(long)]
    host_cpu: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let output_type = cli.emit.unwrap_or(OutputType::Object);
    let triple = cli.triple.unwrap_or_else(Triple::host);

    let mut module = read_module(&cli.input)?;

    let pipeline = cli
        .pipeline
        .unwrap_or(Pipeline::from_opt_level(cli.opt));
    optimize_module(&mut module, &triple, pipeline, cli.max_pipeline_iterations);

    let config = aot::CompilerConfig::new(
        output_type,
        triple.clone(),
        cli.backend_opt,
        cli.pic,
        cli.host_cpu,
    );

    let writer: Box<dyn std::io::Write> = match cli.output {
        Some(path) => Box::new(
            File::create(&path)
                .map_err(|e| format!("failed to open file '{}': {e}", path.display()))?,
        ),

        None => {
            if config.output_type.is_text() {
                Box::new(std::io::stdout())
            } else {
                let default_path = if module.name.is_empty() {
                    cli.input.with_extension(config.output_type.extenstion())
                } else {
                    PathBuf::from(format!(
                        "{}.{}",
                        module.name,
                        config.output_type.extenstion()
                    ))
                };

                Box::new(File::create(&default_path).map_err(|e| {
                    format!(
                        "failed to open file '{}': {e}",
                        default_path.display()
                    )
                })?)
            }
        }
    };
    aot::compile_module(&module, &config, writer)?;
    Ok(())
}
