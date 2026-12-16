use clap::*;
use fear::prelude::*;
use fear_binary::Compression;
use fear_tools::{read_module, styles};
use std::fs::{self, File};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "fear-as",
    author,
    version,
    about = "FEAR textual module assembler",
    long_about = "Converts FEAR textual modules (.ftm) into FEAR binary modules (.fbm).",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR textual module (.ftm).
    ///
    /// Path to the source file containing human-readable FEAR IR.
    input: PathBuf,

    /// Output FEAR binary module (.fbm).
    ///
    /// Specifies the destination file path. If omitted, defaults to the input
    /// filename with its extension replaced by `.fbm`. Pass `-` to write to stdout.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Write binary output to stdout instead of a file.
    ///
    /// Equivalent to passing `-o -`. Useful for piping assembled bytecode
    /// directly into another tool (e.g., `fear-as main.ftm --stdout | fear-dis -`).
    #[arg(long, conflicts_with = "output")]
    stdout: bool,

    /// Force binary output to terminal.
    ///
    /// By default, `fear-as` refuses to emit raw binary data when stdout is
    /// connected to an interactive terminal (TTY) to prevent corrupting terminal state.
    #[arg(short, long)]
    force: bool,

    /// Compression algorithm for the binary module.
    ///
    /// Controls payload compression in the output `.fbm` container:
    /// `none` writes uncompressed bytecode; `zstd` compresses sections using Zstandard.
    #[arg(long, value_enum, value_name = "ALGO", default_value_t = Compression::Zstd)]
    compression: Compression,
}


fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let module = read_module(&cli.input)?;

    let to_stdout = cli.stdout || cli.output.as_deref() == Some(Path::new("-"));

    if to_stdout {
        let mut stdout = io::stdout().lock();

        if stdout.is_terminal() && !cli.force {
            eprintln!(
                "refusing to write binary output to a terminal (use -f/--force to override)"
            );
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
