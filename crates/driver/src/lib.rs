use std::io::Cursor;
use std::path::Path;
use std::{fs, io};

use fear::Module;
use clap::builder::styling::{AnsiColor, Effects, Styles};
use fear::passes::Pipeline;
use target_lexicon::Triple;

pub const fn styles() -> Styles {
    Styles::plain()
        .header(AnsiColor::BrightWhite.on_default().effects(Effects::BOLD))
        .usage(AnsiColor::BrightWhite.on_default().effects(Effects::BOLD))
        .literal(AnsiColor::White.on_default())
        .placeholder(AnsiColor::White.on_default().effects(Effects::DIMMED))
        .valid(AnsiColor::Green.on_default())
        .invalid(AnsiColor::Red.on_default())
        .error(AnsiColor::Red.on_default().effects(Effects::BOLD))
}

pub fn read_module(path: &Path) -> io::Result<Module> {
    let bytes = fs::read(path)?;

    if bytes.starts_with(fear_binary::MAGIC) {
        fear_binary::read(Cursor::new(bytes))
    } else {
        fear_text::read(Cursor::new(bytes))
    }
}

pub fn optimize_module(
    module: &mut Module,
    triple: &Triple,
    pipeline: Pipeline,
    max_pipeline_iterations: u32,
) {
    module.verify().expect("pre-opt verify failed");
    module.optimize(pipeline, triple, max_pipeline_iterations);
    module.verify().expect("post-opt verify failed");
}
