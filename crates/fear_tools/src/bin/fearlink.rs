use clap::*;
use fear::prelude::*;
use fear_tools::styles;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "fearopt",
    author,
    version,
    about = "Fear binary-module linker",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    #[arg(help = "Input Fear Binary IR modules (.bin)")]
    input: Vec<PathBuf>,

    #[arg(
        short = 'o',
        help = "Output file path (defaults to stdout for text, file for objects)"
    )]
    output_path: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let mut modules = Vec::new();
    for path in &cli.input {
        let m = fear_binary::load_from_file::<Module>(path).map_err(|e| {
            format!(
                "failed to load module file '{}': {}",
                path.to_string_lossy(),
                e
            )
        })?;
        modules.push(m);
    }

    let out_path = cli
        .output_path
        .clone()
        .unwrap_or_else(|| cli.input[0].with_extension("bin"));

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
