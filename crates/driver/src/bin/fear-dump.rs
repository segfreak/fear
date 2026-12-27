use clap::*;
use fear_driver::{init_tracing, read_module, styles};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DumpKind {
    #[default]
    Ir,
    Cfg,
    Dfg,
}

#[derive(Parser, Debug)]
#[command(
    name = "fear-dump",
    author,
    version,
    about = "FEAR IR dumper",
    styles = styles(),
    arg_required_else_help = true,
    next_line_help = false,
    term_width = 120,
)]
struct Cli {
    /// Input module.
    input: PathBuf,

    /// Dump format.
    #[arg(long, value_enum, default_value_t = DumpKind::Ir)]
    dump: DumpKind,

    /// Output file (stdout if omitted or '-').
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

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
