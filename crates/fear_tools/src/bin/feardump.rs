use clap::*;
use fear::prelude::*;
use fear_tools::styles;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "fearc",
    author,
    version,
    about = "Fear binary-module compiler driver",
    long_about = "Compile Fear Binary IR modules into machine code.",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    #[arg(help = "Input Fear Binary IR module (.bin)")]
    input: PathBuf,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let module = fear_binary::load_from_file::<Module>(&cli.input)
        .map_err(|e| format!("failed to load module file: {}", e))?;

    println!("{}", module.dump());

    Ok(())
}
