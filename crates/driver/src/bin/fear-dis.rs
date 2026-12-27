use clap::*;
use fear_driver::{init_tracing, read_module, styles};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "fear-dis",
    author,
    version,
    about = "FEAR binary module disassembler",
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

    /// Write output to stdout.
    #[arg(long, conflicts_with = "output")]
    stdout: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let cli = Cli::parse();

    let module = read_module(&cli.input)?;

    let text = fear_text::print_module(&module);

    if cli.stdout || cli.output.as_deref() == Some(Path::new("-")) {
        let mut stdout = io::stdout().lock();
        writeln!(stdout, "{text}")?;
    } else {
        let output_path = cli
            .output
            .unwrap_or_else(|| cli.input.with_extension("ftm"));

        fs::write(&output_path, format!("{text}\n"))
            .map_err(|e| format!("failed to write '{}': {}", output_path.display(), e))?;
    }

    Ok(())
}
