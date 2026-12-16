use clap::*;
use fear::prelude::*;
use fear_tools::{read_module, styles};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "fear-dis",
    author,
    version,
    about = "FEAR binary module disassembler",
    long_about = "Reads a FEAR binary module (.fbm), decodes its bytecode, \
                  and formats it as a human-readable FEAR textual module (.ftm).",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR binary module (.fbm).
    ///
    /// Path to the compiled binary module file to disassemble.
    input: PathBuf,

    /// Output FEAR textual module (.ftm).
    ///
    /// Specifies the destination file path. If omitted, defaults to the input
    /// filename with its extension replaced by `.ftm`. Pass `-` to write to stdout.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Write textual output to stdout instead of a file.
    ///
    /// Equivalent to passing `-o -`. Useful for inspecting disassembled IR
    /// in a pager or pipeline (e.g., `fear-dis main.fbm --stdout | less`).
    #[arg(long, conflicts_with = "output")]
    stdout: bool,
}


fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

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

