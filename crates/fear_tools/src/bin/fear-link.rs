use clap::*;
use fear::prelude::*;
use fear_tools::{read_module, styles};
use std::path::PathBuf;


#[derive(Parser, Debug)]
#[command(
    name = "fear-link",
    author,
    version,
    about = "FEAR module linker",
    long_about = "Links one or more FEAR modules (.fbm or .ftm) together, resolving \
                  cross-module symbol references into a single combined FEAR binary module (.fbm).",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR modules (.fbm or .ftm).
    ///
    /// Paths to one or more binary or textual FEAR IR modules to link together.
    /// Modules are linked in the order specified on the command line.
    #[arg(value_name = "FILES", required = true)]
    input: Vec<PathBuf>,

    /// Output FEAR binary module (.fbm).
    ///
    /// Specifies the destination file path. If omitted, defaults to the first
    /// input filename with its extension replaced by `.fbm`.
    #[arg(short = 'o', long = "output", value_name = "FILE")]
    output_path: Option<PathBuf>,
}


fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let mut modules = Vec::new();
    for path in &cli.input {
        let module = read_module(path)?;
        modules.push(module);
    }

    let out_path = cli
        .output_path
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
