use clap::*;
use fear_tools::{read_module, styles};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DumpKind {
    /// Dump the full internal module structure and IR (default).
    #[default]
    Ir,
    /// Dump the Control Flow Graph (CFG) of functions.
    Cfg,
    /// Dump the Data Flow Graph (DFG) of functions.
    Dfg,
}

#[derive(Parser, Debug)]
#[command(
    name = "fear-dump",
    author,
    version,
    about = "FEAR module debug dumper",
    long_about = "Reads a FEAR module (.fbm or .ftm) and prints a human-readable \
                  internal debug dump of its structure, metadata, and IR to stdout.",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR module (.fbm or .ftm).
    ///
    /// Path to the binary or textual FEAR IR module to inspect and dump.
    input: PathBuf,

    /// Internal representation to dump.
    ///
    /// Selects which view of the module to output: full module IR (`ir`),
    /// Control Flow Graph (`cfg`), or Data Flow Graph (`dfg`).
    #[arg(long, value_enum, value_name = "KIND", default_value_t = DumpKind::Ir)]
    dump: DumpKind,

    /// Output file path.
    ///
    /// Specifies the destination file for the dump output.
    /// Defaults to stdout if omitted or if `-` is passed.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let module = read_module(&cli.input)?;

    let text = match cli.dump {
        DumpKind::Ir => module.dump(),
        DumpKind::Cfg => module.dump_cfg(),
        DumpKind::Dfg => module.dump_dfg(),
    };

    match cli.output.as_deref() {
        None => {
            let mut stdout = io::stdout().lock();
            write!(stdout, "{text}")?;
        }
        Some(path) if path == Path::new("-") => {
            let mut stdout = io::stdout().lock();
            write!(stdout, "{text}")?;
        }
        Some(path) => {
            fs::write(path, text)
                .map_err(|e| format!("failed to write '{}': {}", path.display(), e))?;
        }
    }

    Ok(())
}
