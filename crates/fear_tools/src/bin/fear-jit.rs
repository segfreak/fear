use clap::*;
use fear::passes::Pipeline;
use fear::prelude::*;
use fear_compiler_api::Backend;
use fear_compiler_api::jit::{JitConfig, JitSession};
use fear_tools::{optimize_module, read_module, styles};
use std::ffi::CString;
use std::path::PathBuf;
use target_lexicon::Triple;

#[derive(Parser, Debug)]
#[command(
    name = "fearjit",
    author,
    version,
    about = "FEAR module JIT interpreter and execution engine",
    long_about = "Loads a FEAR module (.fbm or .ftm), optimizes its IR, compiles it \
                  in memory using the JIT engine, and executes the entry-point function.",
    styles = styles(),
    propagate_version = true,
    arg_required_else_help = true,
)]
struct Cli {
    /// Input FEAR module (.fbm or .ftm).
    ///
    /// Path to the binary or textual FEAR IR module to execute.
    input: PathBuf,

    /// JIT code generation backend to use.
    ///
    /// Selects the compiler backend used for in-memory compilation.
    /// Automatically selects a supported host JIT backend if omitted.
    #[arg(short = 'b', long = "backend", value_enum, value_name = "BACKEND")]
    backend: Option<Backend>,

    /// Optimization level.
    ///
    /// Controls the intensity of IR and backend optimization passes applied
    /// prior to JIT compilation.
    #[arg(
        long = "opt",
        value_enum,
        value_name = "LEVEL",
        default_value_t = OptLevel::None
    )]
    opt_level: OptLevel,

    /// Custom optimization pipeline.
    ///
    /// Accepts a comma-separated list of optimization passes.
    /// Cannot be used together with `--opt`.
    #[arg(long = "pipeline", value_name = "PASSES", conflicts_with = "opt_level")]
    pipeline: Option<Pipeline>,

    /// Maximum number of optimization pipeline iterations.
    ///
    /// The pipeline is repeatedly executed until no pass makes changes
    /// or this iteration limit is reached.
    #[arg(
        long = "max-pipeline-iterations",
        value_name = "COUNT",
        default_value_t = 8,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    max_pipeline_iterations: u32,

    /// Foreign backend optimization level.
    ///
    /// Controls optimization passes applied after lowering to foreign backend
    /// representations rather than on the primary IR.
    #[arg(long = "backend-opt", value_enum, value_name = "LEVEL", default_value_t = OptLevel::None)]
    backend_opt_level: OptLevel,

    /// Entry-point function name.
    ///
    /// Specifies the exported symbol to invoke as the program entry point.
    /// Must have a C-compatible signature `fn(i32, *const *const i8) -> i32`.
    #[arg(
        short = 'e',
        long = "entry",
        value_name = "SYMBOL",
        default_value = "main"
    )]
    entry: String,

    /// Preload shared libraries before execution.
    ///
    /// Loads one or more dynamic libraries (e.g., `.so`, `.dll`, `.dylib`) into
    /// the JIT process address space to resolve external symbols.
    #[arg(short = 'l', long = "lib", value_name = "PATH", num_args = 1..)]
    libs: Vec<PathBuf>,

    /// Arguments forwarded to the guest program.
    ///
    /// All trailing arguments after the input module are passed to the entry
    /// function via `argc` and `argv` (with `argv[0]` set to the input path).
    #[arg(
        value_name = "ARGS",
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    args: Vec<String>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();

    let cli = Cli::parse();

    let triple = Triple::host();

    let mut module = read_module(&cli.input)?;

    if let Some(entry_id) = module.lookup_function(&cli.entry) {
        if let Some(entry) = module.function_mut(entry_id) {
            entry.linkage = Linkage::External;
        }
    }

    let pipeline = cli
        .pipeline
        .unwrap_or(Pipeline::from_opt_level(cli.opt_level));
    optimize_module(&mut module, &triple, pipeline, cli.max_pipeline_iterations);

    let config = JitConfig::new(
        cli.backend
            .unwrap_or(Backend::new_for_jit().ok_or("no jit backend avaible")?),
        cli.backend_opt_level,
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
