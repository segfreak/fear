
use std::collections::HashMap;

use fear::prelude::*;

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    #[error("duplicate definition of `{0}`")]
    DuplicateDefinition(String),

    #[error(
        "signature mismatch for `{name}`: existing `{existing}`, incoming `{incoming}`"
    )]
    SignatureMismatch {
        name: String,
        existing: String,
        incoming: String,
    },

    #[error(
        "global layout/attribute mismatch for `{name}`: existing `{existing}`, incoming `{incoming}`"
    )]
    GlobalMismatch {
        name: String,
        existing: String,
        incoming: String,
    },
}

#[derive(Debug, Clone)]
pub enum LinkWarning {
    WeakOverridden { name: String },
    WeakKept { name: String },
    UndefinedSymbol { name: String },
}

#[derive(Debug, Clone)]
pub struct LinkResult {
    pub module: Module,
    pub warnings: Vec<LinkWarning>,
}

#[derive(Debug, Clone)]
pub struct Linker {
    output: Module,
    function_table: HashMap<String, FuncId>,
    global_table: HashMap<String, GlobalId>,
    warnings: Vec<LinkWarning>,
}

impl Linker {
    pub fn new(output_name: impl Into<String>) -> Self {
        Self {
            output: Module::new(output_name),
            function_table: HashMap::new(),
            global_table: HashMap::new(),
            warnings: Vec::new(),
        }
    }

    fn merge_global(
        &mut self,
        existing_gid: GlobalId,
        incoming: Global,
    ) -> Result<(), LinkError> {
        let mut existing = self.output.globals[&existing_gid].clone();
        let name = incoming.symbol.clone();

        if existing.size != incoming.size
            || existing.writable != incoming.writable
            || existing.tls != incoming.tls
        {
            return Err(LinkError::GlobalMismatch {
                name,
                existing: format!(
                    "size={}, align={}, writable={}, tls={}",
                    existing.size,
                    existing.align,
                    existing.writable,
                    existing.tls
                ),
                incoming: format!(
                    "size={}, align={}, writable={}, tls={}",
                    incoming.size,
                    incoming.align,
                    incoming.writable,
                    incoming.tls
                ),
            });
        }

        if !existing.align.is_power_of_two()
            || !incoming.align.is_power_of_two()
        {
            return Err(LinkError::GlobalMismatch {
                name,
                existing: format!("invalid alignment {}", existing.align),
                incoming: format!("invalid alignment {}", incoming.align),
            });
        }

        existing.align = existing.align.max(incoming.align);

        match (&existing.initializer, incoming.initializer) {
            (Some(_), Some(incoming_value)) => {
                match (existing.linkage, incoming.linkage) {
                    (
                        Linkage::External | Linkage::Internal,
                        Linkage::External | Linkage::Internal,
                    ) => {
                        return Err(LinkError::DuplicateDefinition(name));
                    }

                    (Linkage::External | Linkage::Internal, Linkage::Weak) => {
                        self.warnings.push(
                            LinkWarning::WeakKept { name },
                        );
                    }

                    (Linkage::Weak, Linkage::External | Linkage::Internal) => {
                        self.warnings.push(
                            LinkWarning::WeakOverridden { name },
                        );

                        existing.initializer = Some(incoming_value);
                        existing.linkage = incoming.linkage;
                    }

                    (Linkage::Weak, Linkage::Weak) => {
                        self.warnings.push(
                            LinkWarning::WeakKept { name },
                        );
                    }
                }
            }

            (None, Some(incoming_value)) => {
                existing.initializer = Some(incoming_value);
                existing.linkage = incoming.linkage;
            }

            (Some(_), None) | (None, None) => {}
        }

        self.output.globals.insert(existing_gid, existing);

        Ok(())
    }

    pub fn link_module(
        &mut self,
        module: Module,
    ) -> Result<(), LinkError> {
        let mut function_remap = HashMap::new();
        let mut global_remap = HashMap::new();

        for (incoming_gid, incoming_global) in module.globals {
            let name = incoming_global.symbol.clone();

            if incoming_global.linkage == Linkage::Internal {
                let mut global = incoming_global;

                global.symbol = format!(
                    "{}.__internal.{}",
                    name,
                    incoming_gid
                );

                let out_gid = self.output.add_global(global);
                global_remap.insert(incoming_gid, out_gid);

                continue;
            }

            match self.global_table.get(&name).copied() {
                None => {
                    let out_gid = self.output.add_global(incoming_global);

                    self.global_table.insert(name, out_gid);
                    global_remap.insert(incoming_gid, out_gid);
                }

                Some(existing_gid) => {
                    self.merge_global(existing_gid, incoming_global)?;
                    global_remap.insert(incoming_gid, existing_gid);
                }
            }
        }

        for (incoming_id, func) in &module.functions {
            let name = func.name.clone();

            if func.linkage == Linkage::Internal {
                let unique_name = format!(
                    "{}.__internal.{}",
                    name,
                    incoming_id
                );

                let out_id = self.output.declare_function(
                    &unique_name,
                    func.signature.clone(),
                    Linkage::Internal,
                    func.calling_convention,
                );

                function_remap.insert(*incoming_id, out_id);

                continue;
            }

            match self.function_table.get(&name).copied() {
                None => {
                    let out_id = self.output.declare_function(
                        &name,
                        func.signature.clone(),
                        func.linkage,
                        func.calling_convention,
                    );

                    self.function_table.insert(name, out_id);
                    function_remap.insert(*incoming_id, out_id);
                }

                Some(existing_id) => {
                    let existing = &self.output.functions[&existing_id];

                    if existing.signature != func.signature
                        || existing.calling_convention != func.calling_convention
                    {
                        return Err(LinkError::SignatureMismatch {
                            name,
                            existing: format!(
                                "{:?}, {:?}",
                                existing.signature,
                                existing.calling_convention
                            ),
                            incoming: format!(
                                "{:?}, {:?}",
                                func.signature,
                                func.calling_convention
                            ),
                        });
                    }

                    function_remap.insert(*incoming_id, existing_id);
                }
            }
        }

        for (incoming_id, func) in module.functions {
            let out_id = function_remap[&incoming_id];

            let Some(incoming_def) = func.get_definition().cloned() else {
                continue;
            };

            let name = func.name.clone();

            let existing_has_def = self.output.functions[&out_id]
                .get_definition()
                .is_some();

            if existing_has_def {
                match (
                    self.output.functions[&out_id].linkage,
                    func.linkage,
                ) {
                    (
                        Linkage::External | Linkage::Internal,
                        Linkage::External | Linkage::Internal,
                    ) => {
                        return Err(LinkError::DuplicateDefinition(name));
                    }

                    (Linkage::External | Linkage::Internal, Linkage::Weak) => {
                        self.warnings.push(
                            LinkWarning::WeakKept { name },
                        );
                    }

                    (Linkage::Weak, Linkage::External | Linkage::Internal) => {
                        self.warnings.push(
                            LinkWarning::WeakOverridden {
                                name: name.clone(),
                            },
                        );

                        let remapped = remap_function_def(
                            incoming_def,
                            &function_remap,
                            &global_remap,
                        );

                        self.output
                            .set_definition(out_id, remapped)
                            .expect("failed to replace function definition");

                        self.output.functions
                            .get_mut(&out_id)
                            .unwrap()
                            .linkage = func.linkage;
                    }

                    (Linkage::Weak, Linkage::Weak) => {
                        self.warnings.push(
                            LinkWarning::WeakKept { name },
                        );
                    }
                }
            } else {
                let remapped = remap_function_def(
                    incoming_def,
                    &function_remap,
                    &global_remap,
                );

                self.output
                    .define_function(out_id, remapped)
                    .expect("failed to define function");

                self.output.functions
                    .get_mut(&out_id)
                    .unwrap()
                    .linkage = func.linkage;
            }
        }

        Ok(())
    }

    pub fn finish(mut self) -> LinkResult {
        for (name, &out_id) in &self.function_table {
            let func = &self.output.functions[&out_id];

            if func.get_definition().is_none()
                && func.linkage == Linkage::External
            {
                self.warnings.push(
                    LinkWarning::UndefinedSymbol {
                        name: name.clone(),
                    },
                );

                log::warn!("undefined symbol {name}");
            }
        }

        LinkResult {
            module: self.output,
            warnings: self.warnings,
        }
    }
}

fn remap_function_def(
    mut def: FunctionDef,
    function_remap: &HashMap<FuncId, FuncId>,
    global_remap: &HashMap<GlobalId, GlobalId>,
) -> FunctionDef {
    for inst in def.get_insts_mut().values_mut() {
        match &mut inst.kind {
            InstKind::Call(fid) => {
                if let Some(&new_id) = function_remap.get(fid) {
                    *fid = new_id;
                }
            }

            InstKind::GlobalAddr(gid) => {
                if let Some(&new_id) = global_remap.get(gid) {
                    *gid = new_id;
                }
            }

            _ => {}
        }
    }

    def
}

pub fn link_modules(
    output_name: impl Into<String>,
    modules: &[Module],
) -> Result<LinkResult, LinkError> {
    let mut linker = Linker::new(output_name);

    for module in modules {
        linker.link_module(module.clone())?;
    }

    Ok(linker.finish())
}
