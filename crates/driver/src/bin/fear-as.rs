use clap::*;
use fear_binary::Compression;
use fear_driver::{init_tracing, read_module, styles};
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "fear-as",
    author,
    version,
    about = "FEAR textual module assembler",
    styles = styles(),
    arg_required_else_help = true,
    next_line_help = false,
    term_width = 100,
)]
struct Cli {
    /// Input module.
    input: PathBuf,

    /// Output file (stdout if omitted or '-').
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Write binary output to stdout.
    #[arg(long, conflicts_with = "output")]
    stdout: bool,

    /// Allow binary output to terminal.
    #[arg(short, long)]
    force: bool,

    /// Output compression algorithm.
    #[arg(long, value_enum, default_value_t = Compression::Zstd)]
    compression: Compression,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let cli = Cli::parse();

    let module = read_module(&cli.input)?;

    let to_stdout = cli.stdout || cli.output.as_deref() == Some(Path::new("-"));

    if to_stdout {
        let mut stdout = io::stdout().lock();

        if stdout.is_terminal() && !cli.force {
            eprintln!("refusing to write binary output to a terminal (use -f/--force to override)");
            std::process::exit(1);
        }

        fear_binary::write(&module, &mut stdout, cli.compression)
            .map_err(|e| format!("failed to write binary to stdout: {}", e))?;
        stdout.flush()?;
    } else {
        let output_path = cli
            .output
            .unwrap_or_else(|| cli.input.with_extension("fbm"));

        let mut file = File::create(&output_path)
            .map_err(|e| format!("failed to create '{}': {}", output_path.display(), e))?;

        fear_binary::write(&module, &mut file, cli.compression)
            .map_err(|e| format!("failed to write '{}': {}", output_path.display(), e))?;
    }

    Ok(())
}
