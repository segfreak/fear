use std::io::Cursor;
use std::path::Path;
use std::{fs, io};

use clap::builder::Styles;
use clap::builder::styling::{AnsiColor, Effects};
use fear::Module;
use fear::prelude::OptLevel;
use target_lexicon::Triple;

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

pub fn optimize_module(
    module: &mut Module,
    triple: &Triple,
    level: OptLevel,
    exprtree: bool,
    exprtree_max_passes: i32,
) {
    if exprtree {
        log::warn!("--exprtree enables an unsafe optimizer with known correctness limitations");
        eprintln!("warning: --exprtree enables an unsafe optimizer with known correctness limitations");
    }

    module.verify().expect("pre-opt verify failed");
    module.optimize(level, triple);
    module.verify().expect("post-opt verify failed");

    if exprtree {
        let function_ids: Vec<_> = module.functions.keys().copied().collect();

        for id in function_ids {
            let old_def = module
                .function(id)
                .and_then(|func| func.definition())
                .cloned();

            if let Some(def) = old_def {
                let mut tdef = fear_codegen_exprtree::codegen(&def);
                let before = tdef.get_cost();

                let res = fear_exprtree::passes::PassManager::optimize_with_pipeline(
                    &fear_exprtree::passes::Pipeline::with_level(exprtree_max_passes, level),
                    &triple,
                    &module,
                    &mut tdef,
                );

                let after = tdef.get_cost();

                log::debug!(
                    "exrptree-opt performed {} passes ({level:?})",
                    res.passes.len()
                );
                log::debug!("is profitable: {}", before > after);

                let new_def = exprtree_codegen_fear::codegen(&tdef);

                if let Some(func) = module.function_mut(id)
                    && let Some(def_ref) = func.definition_mut()
                {
                    *def_ref = new_def;
                }
            }
        }

        module.verify().expect("post-exprtree-opt verify failed");
        module.optimize(level, triple);
        module.verify().expect("post-opt-2 verify failed");
    }
}
