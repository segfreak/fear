use std::io::Cursor;
use std::path::Path;
use std::{fs, io};

use clap::builder::Styles;
use clap::builder::styling::{AnsiColor, Effects};
use fear::Module;

pub fn styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::BrightBlue.on_default() | Effects::BOLD)
        .usage(AnsiColor::BrightGreen.on_default() | Effects::BOLD)
        .literal(AnsiColor::BrightCyan.on_default())
        .placeholder(AnsiColor::BrightMagenta.on_default())
}

pub fn read_module(path: &Path) -> io::Result<Module> {
    let bytes = fs::read(path)?;

    if bytes.starts_with(fear_binary::MAGIC) {
        fear_binary::read(Cursor::new(bytes))
    } else {
        fear_text::read(Cursor::new(bytes))
    }
}
