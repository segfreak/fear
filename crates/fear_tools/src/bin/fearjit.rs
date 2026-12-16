use clap::*;
use fear::prelude::*;
use fear_compiler_api::aot::OutputType;
use fear_compiler_api::jit::{JitConfig, JitSession};
use fear_compiler_api::{Backend, aot, jit};
use fear_tools::styles;
use std::ffi::CString;
use std::str::FromStr;
use std::{fs::File, path::PathBuf};
use target_lexicon::Triple;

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

    #[arg(short = 'b', long = "backend", value_enum)]
    backend: Option<Backend>,

    #[arg(long = "opt", value_enum, default_value = "default")]
    opt_level: OptLevel,

    #[arg(short, long, value_enum, default_value = "main")]
    entry: String,

    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,

    #[arg(
        short = 'l',
        long = "lib",
        help = "Preload shared libraries",
        num_args = 1..
    )]
    libs: Vec<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let triple = Triple::host();

    let mut module = fear_binary::load_from_file::<Module>(&cli.input)
        .map_err(|e| format!("failed to load module file: {}", e))?;
    module.optimize(cli.opt_level, &Triple::host());

    let config = JitConfig::new(
        Backend::new_for_jit().ok_or("cannot select backend for jit")?,
        triple,
        cli.opt_level,
        false,
    );
    let mut session = JitSession::new(config).unwrap();

    for lib in cli.libs.iter() {
        let _ = session.load_entire_library(lib);
    }

    session.module(&module).expect("jit error");
    session.finalize().expect("jit error");

    type MainFn = unsafe extern "C" fn(i32, *const *const i8) -> i32;
    let main: MainFn = unsafe { session.symbol(&cli.entry).expect("no entry-point") };

    let mut args: Vec<CString> = Vec::with_capacity(cli.args.len() + 1);
    args.push(CString::new(cli.input.to_string_lossy().to_string())?);

    for arg in &cli.args {
        args.push(CString::new(arg.as_str())?);
    }

    let argc = args.len() as i32;

    let mut argv: Vec<*const i8> = args.iter().map(|arg| arg.as_ptr()).collect();
    argv.push(std::ptr::null());

    let exit_code = unsafe { main(argc, argv.as_ptr()) };

    std::process::exit(exit_code)
}
