use clap::*;
use fear::prelude::*;
use fear_driver::{init_tracing, read_module, styles};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "fear-link",
    author,
    version,
    about = "FEAR module linker",
    styles = styles(),
    arg_required_else_help = true,
    next_line_help = false,
    term_width = 100,
)]
struct Cli {
    /// Input modules.
    #[arg(value_name = "FILES", required = true)]
    input: Vec<PathBuf>,

    /// Output module.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let cli = Cli::parse();

    let mut modules = Vec::new();
    for path in &cli.input {
        let module = read_module(path)?;
        modules.push(module);
    }

    let out_path = cli
        .output
        .clone()
        .unwrap_or_else(|| cli.input[0].with_extension("fbm"));

    let output_module_name = out_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unnamed".to_string());

    let result = match fear_link::link_modules(output_module_name, &modules) {
        Ok(m) => m,
        Err(err) => {
            let mut report = String::from("linkage error:\n");
            report.push_str(&format!("  - {}\n", err));
            return Err(report.into());
        }
    };

    fear_binary::write_to_file::<Module>(
        &result.module,
        &out_path,
        fear_binary::Compression::default(),
    )
    .map_err(|e| format!("failed to write linked module: {}", e))?;

    Ok(())
}
