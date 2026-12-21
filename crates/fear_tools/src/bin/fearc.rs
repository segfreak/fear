use clap::*;
use fear::passes::Pipeline;
use fear::prelude::*;
use fear_compiler_api::aot::OutputType;
use fear_compiler_api::{Backend, aot};
use fear_tools::{optimize_module, read_module, styles};
use std::str::FromStr;
use std::{fs::File, path::PathBuf};
use target_lexicon::Triple;

#[derive(Parser, Debug)]
#[command(
    name = "fearc",
    author,
    version,
    about = "FEAR module compiler driver",
    long_about = "Reads a FEAR module (.fbm or .ftm), runs IR optimization passes, \
                  and compiles it into target assembly or machine code.",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR module (.fbm or .ftm).
    ///
    /// Path to the binary or textual FEAR IR module to compile.
    input: PathBuf,

    /// Code generation backend to use.
    ///
    /// Selects the compiler backend responsible for instruction selection
    /// and target lowering. Uses the default backend if omitted.
    #[arg(short = 'b', long = "backend", value_enum, value_name = "BACKEND")]
    backend: Option<Backend>,

    /// Output artifact type.
    ///
    /// Controls the emitted format (e.g., object file or target assembly).
    /// Defaults to `object` if omitted.
    #[arg(long = "type", value_enum, value_name = "TYPE")]
    output_type: Option<OutputType>,

    /// Output file path.
    ///
    /// Specifies the destination file. If omitted, textual outputs (such as
    /// assembly) are written to stdout, while binary outputs (such as object
    /// files) are written to `<module_name>.<ext>`.
    #[arg(short = 'o', long = "output", value_name = "FILE")]
    output: Option<PathBuf>,

    /// Target platform triple.
    ///
    /// Specifies the target architecture, vendor, OS, and ABI in standard
    /// `<arch>-<vendor>-<os>-<env>` format (e.g., `x86_64-unknown-linux-gnu`).
    /// Defaults to the host platform triple.
    #[arg(
        short = 't',
        long = "triple",
        value_name = "TRIPLE",
        value_parser = |s: &str| Triple::from_str(s).map_err(|e| e.to_string()),
    )]
    triple: Option<Triple>,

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

    /// Foreign backend optimization level.
    ///
    /// Controls optimization passes applied after lowering to foreign backend
    /// representations rather than on the primary IR.
    #[arg(long = "backend-opt", value_enum, value_name = "LEVEL", default_value_t = OptLevel::None)]
    backend_opt_level: OptLevel,

    /// Enable position-independent code (PIC) generation.
    ///
    /// Emits relocatable code suitable for shared libraries and ASLR-enabled
    /// executables.
    #[arg(long = "pic")]
    pic: bool,

    /// Target the host CPU architecture and features.
    ///
    /// Enables all instruction set extensions supported by the local machine
    /// (equivalent to `-mcpu=native` / `-march=native`).
    #[arg(long)]
    host_cpu: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let output_type = cli.output_type.unwrap_or(OutputType::Object);
    let triple = cli.triple.unwrap_or_else(Triple::host);

    let mut module = read_module(&cli.input)?;

    let pipeline = cli
        .pipeline
        .unwrap_or(Pipeline::from_opt_level(cli.opt_level));
    optimize_module(&mut module, &triple, pipeline, cli.max_pipeline_iterations);

    let config = aot::CompilerConfig::new(
        output_type,
        triple.clone(),
        cli.backend_opt_level,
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
