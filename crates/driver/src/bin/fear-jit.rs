use clap::*;
use fear::passes::Pipeline;
use fear::prelude::*;
use fear_compiler_api::Backend;
use fear_compiler_api::jit::{JitConfig, JitSession};
use fear_driver::{init_tracing, optimize_module, read_module, styles};
use std::ffi::{CString, c_char};
use std::path::PathBuf;
use target_lexicon::Triple;

#[derive(Parser, Debug)]
#[command(
    name = "fearjit",
    author,
    version,
    about = "FEAR JIT execution engine",
    styles = styles(),
    arg_required_else_help = true,
    next_line_help = false,
    term_width = 120,
)]
struct Cli {
    /// Input module.
    input: PathBuf,

    /// JIT backend.
    #[arg(short, long, value_enum, value_name = "BACKEND")]
    backend: Option<Backend>,

    /// IR optimization level.
    #[arg(long, value_name = "LEVEL", value_enum, default_value_t = OptLevel::None)]
    opt: OptLevel,

    /// Custom optimization pipeline.
    #[arg(long, conflicts_with = "opt")]
    pipeline: Option<Pipeline>,

    /// Maximum pipeline iterations.
    #[arg(long, value_name = "COUNT", default_value_t = 8, value_parser = clap::value_parser!(u32).range(1..))]
    max_pipeline_iterations: u32,

    /// Backend optimization level.
    #[arg(long, value_name = "LEVEL", value_enum, default_value_t = OptLevel::None)]
    backend_opt: OptLevel,

    /// Entry-point symbol.
    #[arg(short = 'e', long, value_name = "SYMBOL", default_value = "main")]
    entry: String,

    /// Shared libraries to preload.
    #[arg(short = 'l', long, value_name = "PATH", num_args = 1..)]
    libs: Vec<PathBuf>,

    /// Arguments passed to the guest program.
    #[arg(
        value_name = "ARGS",
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    args: Vec<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();

    let cli = Cli::parse();

    let triple = Triple::host();

    let mut module = read_module(&cli.input)?;

    if let Some(entry_id) = module.lookup_function(&cli.entry) {
        if let Some(entry) = module.function_mut(entry_id) {
            entry.linkage = Linkage::External;
        }
    }

    let pipeline = cli.pipeline.unwrap_or(Pipeline::from_opt_level(cli.opt));
    optimize_module(&mut module, &triple, pipeline, cli.max_pipeline_iterations);

    let config = JitConfig::new(
        cli.backend
            .unwrap_or(Backend::new_for_jit().ok_or("no jit backend avaible")?),
        cli.backend_opt,
        false,
    );
    let mut session = JitSession::new(config).unwrap();

    for lib in cli.libs.iter() {
        session
            .load_entire_library(lib)
            .expect("failed to load library");
    }

    session.module(&module).expect("jit error");
    session.finalize().expect("jit error");

    type MainFn = unsafe extern "C" fn(i32, *const *const c_char) -> i32;
    let main: MainFn = unsafe { session.symbol(&cli.entry).expect("no entry-point") };

    let mut args: Vec<CString> = Vec::with_capacity(cli.args.len() + 1);
    args.push(CString::new(cli.input.to_string_lossy().to_string())?);

    for arg in &cli.args {
        args.push(CString::new(arg.as_str())?);
    }

    let argc = args.len() as i32;

    let mut argv: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();
    argv.push(std::ptr::null());

    let exit_code = unsafe { main(argc, argv.as_ptr()) };

    std::process::exit(exit_code)
}
