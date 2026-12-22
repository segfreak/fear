use crate::*;

use std::fmt::Write;

impl FunctionDef {
    fn fmt_args(args: &[ValueId]) -> String {
        args.iter()
            .map(|v| format!("v{}", v))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn fmt_typed_args(types: &[Type], args: &[ValueId]) -> String {
        types
            .iter()
            .zip(args)
            .map(|(t, v)| format!("{} v{}", t, v))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn fmt_inst(&self, module: &Module, inst: &Inst) -> String {
        let ty = inst.result.map(|v| self.type_of(v)).unwrap_or(Type::Void);
        match &inst.kind {
            InstKind::IConst(x) => {
                format!("iconst {} {} \t# hex: 0x{:X}, bits: 0b{:b}", ty, x, x, x)
            }
            InstKind::FConst(x) => {
                format!(
                    "fconst {} {} \t# hex: 0x{:X}, bits: 0b{:b}",
                    ty,
                    f64::from_bits(*x),
                    x,
                    x
                )
            }
            InstKind::Add => format!("add {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Sub => format!("sub {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Mul => format!("mul {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Div { signed } => format!(
                "{}div {} v{}, v{}",
                if !*signed { "u" } else { "s" },
                ty,
                inst.operands[0],
                inst.operands[1]
            ),
            InstKind::Rem { signed } => format!(
                "{}rem {} v{}, v{}",
                if !*signed { "u" } else { "s" },
                ty,
                inst.operands[0],
                inst.operands[1]
            ),
            InstKind::Neg => format!("neg {} v{}", ty, inst.operands[0]),
            InstKind::FAdd => format!("fadd {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FSub => format!("fsub {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FMul => format!("fmul {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FDiv => format!("fdiv {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FRem => format!("frem {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FNeg => format!("fneg {} v{}", ty, inst.operands[0]),
            InstKind::Not => format!("not {} v{}", ty, inst.operands[0]),
            InstKind::And => format!("and {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Or => format!("or {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Xor => format!("xor {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::LShl => format!("lshl {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::LShr => format!("lshr {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::AShr => format!("ashr {} v{}, v{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Clz => format!("clz {} v{}", ty, inst.operands[0]),
            InstKind::Ctz => format!("ctz {} v{}", ty, inst.operands[0]),
            InstKind::Popcnt => format!("popcnt {} v{}", ty, inst.operands[0]),
            InstKind::BSwap => format!("bswap {} v{}", ty, inst.operands[0]),

            InstKind::Cmp(k) => format!(
                "icmp {} {} v{}, v{}",
                ty, k, inst.operands[0], inst.operands[1]
            ),
            InstKind::FCmp(k) => format!(
                "fcmp {} {} v{}, v{}",
                ty, k, inst.operands[0], inst.operands[1]
            ),

            InstKind::Load { volatile } => format!(
                "{}load {} v{}",
                if *volatile { "volatile " } else { "" },
                ty,
                inst.operands[0]
            ),
            InstKind::Store { volatile } => format!(
                "{}store {} v{}, v{}",
                if *volatile { "volatile " } else { "" },
                self.type_of(inst.operands[1]),
                inst.operands[0],
                inst.operands[1],
            ),

            InstKind::Alloca(t) => format!("alloca {}", t),
            InstKind::NAlloca(t, size) => format!("nalloca {} {}", t, size),

            InstKind::PtrOffset => {
                format!("ptroffset v{}, v{}", inst.operands[0], inst.operands[1])
            }
            InstKind::ElementPtr(ty) => {
                format!(
                    "elementptr {} v{}, v{}",
                    ty, inst.operands[0], inst.operands[1]
                )
            }

            InstKind::Call(fid) => {
                let name = &module.function(*fid).unwrap().name;
                format!("call {}({})", name, Self::fmt_args(&inst.operands))
            }

            InstKind::CallIndirect(sig, cc) => {
                let (ptr, args) = inst
                    .operands
                    .split_first()
                    .expect("CallIndirect requires at least a function pointer");

                format!(
                    "indcall v{} {} ({}) -> {}",
                    ptr,
                    cc,
                    Self::fmt_typed_args(&sig.params, args),
                    sig.returns
                )
            }

            InstKind::Cast(k) => format!("cast {} v{}", k, inst.operands[0]),

            InstKind::Jump(bb) => {
                if inst.operands.is_empty() {
                    format!("jmp L{}", bb)
                } else {
                    let args = Self::fmt_args(&inst.operands);
                    format!("jmp L{}({})", bb, args)
                }
            }

            InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let (cond, then_params, else_params) = self.jumpif_params(inst).unwrap();

                let then_str = if then_params.is_empty() {
                    format!("L{}", then_block)
                } else {
                    format!("L{}({})", then_block, Self::fmt_args(then_params))
                };

                let else_str = if else_params.is_empty() {
                    format!("L{}", else_block)
                } else {
                    format!("L{}({})", else_block, Self::fmt_args(else_params))
                };

                format!("jmpif v{} {}, {}", cond, then_str, else_str)
            }

            InstKind::Ret => {
                if inst.operands.is_empty() {
                    format!("ret {}", Type::Void)
                } else {
                    let op = inst.operands[0];
                    format!("ret {} v{}", self.type_of(op), op)
                }
            }

            InstKind::Undef => format!("undef {}", ty),
            InstKind::Select => format!(
                "select {} v{}, v{}, v{}",
                ty, inst.operands[0], inst.operands[1], inst.operands[2]
            ),

            InstKind::GlobalAddr(globid) => {
                format!("globaddr g{globid}")
            }

            InstKind::FuncAddr(funcid) => {
                format!("funcaddr f{funcid}")
            }
            
            InstKind::DebugTrap => {
                format!("debugtrap")
            }
            
            InstKind::Unreachable => {
                format!("unreachable")
            }
        }
    }

    pub fn dump(&self, m: &Module) -> String {
        let mut s = String::new();

        let blocks = self.compute_rpo();
        for bid in &blocks {
            let block = &self.block(*bid).unwrap();
            let is_entry = self.entry() == *bid;
            if block.params().is_empty() || /* the entry block has no parameters of its own, only function parameters */ is_entry
            {
                s.push_str(&format!("L{}:", bid));
            } else {
                let bparams = block
                    .params()
                    .iter()
                    .map(|p| format!("v{}: {}", p, self.type_of(*p)))
                    .collect::<Vec<_>>()
                    .join(", ");

                s.push_str(&format!("L{}({}):", bid, bparams));
            }
            if is_entry {
                s.push_str(" entry\n");
            } else {
                s.push('\n');
            }

            for inst_id in block.insts() {
                let inst = self.inst(*inst_id).unwrap();

                if let Some(res) = inst.result {
                    s.push_str(&format!("  v{} = ", res));
                } else {
                    s.push_str("  ");
                }

                s.push_str(&self.fmt_inst(m, inst));
                s.push('\n');
            }
        }

        s
    }

    pub fn dump_cfg(&self) -> String {
        let mut s = String::new();

        s.push_str("digraph control_flow {\n");
        s.push_str("  node [style=\"rounded\",fontname=\"monospace\"];\n\n");

        for (bid, block) in self.blocks() {
            let label = if block.params().is_empty() {
                format!("L{}", bid)
            } else {
                let params = block
                    .params()
                    .iter()
                    .map(|p| format!("v{}", p))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("L{}({})", bid, params)
            };

            s.push_str(&format!("  L{} [label=\"{}\"];\n", bid, label));
        }

        s.push('\n');

        for (bid, block) in self.blocks() {
            for succ in block.succs() {
                s.push_str(&format!("  L{} -> L{};\n", bid, succ));
            }
        }

        s.push_str("}\n");
        s
    }
}

impl Module {
    pub fn dump_function(&self, id: FuncId) -> String {
        let mut s = String::new();

        let func = self.function(id).expect("cannot access to function");

        let def = match func.definition() {
            Some(d) => d,
            None => {
                let params = func
                    .signature
                    .params
                    .iter()
                    .map(|p| format!("{}", p))
                    .collect::<Vec<_>>()
                    .join(", ");

                s.push_str(&format!(
                    "declare f{id} [abi({})] {} {}({}) -> {};\n\n",
                    func.calling_convention,
                    func.linkage,
                    func.name,
                    params,
                    func.signature.returns
                ));

                return s;
            }
        };

        let params = def
            .params()
            .iter()
            .map(|p| format!("v{}: {}", p, def.type_of(*p)))
            .collect::<Vec<_>>()
            .join(", ");

        s.push_str(&format!(
            "define f{id} [abi({})] {} {}({}) -> {} {{\n",
            func.calling_convention, func.linkage, func.name, params, func.signature.returns
        ));

        let body = def.dump(self);

        for line in body.lines() {
            if line.is_empty() {
                s.push('\n');
            } else {
                s.push_str(line);
                s.push('\n');
            }
        }

        s.push_str("}\n\n");
        s
    }

    pub fn dump(&self) -> String {
        let mut s = String::new();

        let _ = writeln!(s, "# module \"{}\"\n", self.name);

        for (id, glob) in &self.globals {
            writeln!(
                s,
                "global g{id} symbol({}) writable({}) tls({}) = {:?}",
                glob.symbol, glob.writable, glob.tls, glob.initializer
            )
            .unwrap();
        }
        
        writeln!(s).unwrap();

        for func in self.functions.keys() {
            s.push_str(&self.dump_function(*func));
        }

        s
    }

    pub fn dump_dot(&self) -> String {
        let mut s = String::new();

        s.push_str(&format!("digraph {} {{\n", self.name));
        s.push_str("  node [shape=box, fontname=\"monospace\"];\n");
        s.push_str("  compound=true;\n\n");

        for (fid, func) in &self.functions {
            let def = match func.definition() {
                Some(d) => d,
                None => continue,
            };

            s.push_str(&format!("  subgraph cluster_f{} {{\n", fid));
            s.push_str(&format!(
                "    label=\"__abi({}) {}\";\n",
                func.calling_convention, func.name
            ));
            s.push_str("    style=rounded;\n\n");

            for (bid, block) in def.blocks() {
                let mut label = if block.params().is_empty() {
                    format!("L{}:\\l", bid)
                } else {
                    let params = block
                        .params()
                        .iter()
                        .map(|p| format!("v{}:{}", p, def.type_of(*p)))
                        .collect::<Vec<_>>()
                        .join(", ");

                    format!("L{}({}):\\l", bid, params)
                };

                for inst_id in block.insts() {
                    let inst = def.inst(*inst_id).unwrap();

                    if let Some(res) = inst.result {
                        label.push_str(&format!("  v{} = ", res));
                    } else {
                        label.push_str("  ");
                    }

                    label.push_str(&def.fmt_inst(self, inst));
                    label.push_str("\\l");
                }

                s.push_str(&format!("    f{}_b{} [label=\"{}\"];\n", fid, bid, label));
            }

            s.push('\n');

            for (bid, block) in def.blocks() {
                for succ in block.succs() {
                    s.push_str(&format!("    f{}_b{} -> f{}_b{};\n", fid, bid, fid, succ));
                }
            }

            s.push_str("  }\n\n");
        }

        s.push_str("}\n");
        s
    }
}

impl Module {
    pub fn dump_cfg(&self) -> String {
        let mut s = String::new();

        s.push_str(&format!("digraph \"{}\" {{\n", self.name));
        s.push_str("  node [style=\"rounded\", fontname=\"monospace\"];\n");
        s.push_str("  compound=true;\n\n");

        for (fid, func) in &self.functions {
            let def = match func.definition() {
                Some(d) => d,
                None => continue,
            };

            s.push_str(&format!("  subgraph cluster_f{} {{\n", fid));
            s.push_str(&format!("    label=\"{}\";\n", func.name));
            s.push_str("    style=rounded;\n\n");

            for (bid, block) in def.blocks() {
                let label = if block.params().is_empty() {
                    format!("L{}", bid)
                } else {
                    let params = block
                        .params()
                        .iter()
                        .map(|p| format!("v{}", p))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("L{}({})", bid, params)
                };

                s.push_str(&format!("    f{}_b{} [label=\"{}\"];\n", fid, bid, label));
            }

            s.push('\n');

            for (bid, block) in def.blocks() {
                for succ in block.succs() {
                    s.push_str(&format!("    f{}_b{} -> f{}_b{};\n", fid, bid, fid, succ));
                }
            }

            s.push_str("  }\n\n");
        }

        s.push_str("}\n");
        s
    }
}

impl FunctionDef {
    pub fn dump_dfg(&self, m: &Module) -> String {
        let mut s = String::new();

        s.push_str("digraph data_flow {\n");
        s.push_str("  node [shape=box, style=\"rounded\", fontname=\"monospace\"];\n\n");

        self.write_dfg_body(m, "", &mut s);

        s.push_str("}\n");
        s
    }

    pub(crate) fn write_dfg_body(&self, m: &Module, prefix: &str, s: &mut String) {
        let indent = if prefix.is_empty() { "  " } else { "    " };

        // 1. Узлы для параметров функции и параметров базовых блоков (SSA block args)
        for p in self.params() {
            writeln!(
                s,
                "{indent}{prefix}v{p} [label=\"param %{p}: {}\", style=\"rounded,dashed\"];",
                self.type_of(*p)
            )
            .unwrap();
        }

        for (bid, block) in self.blocks() {
            if self.entry() == *bid {
                continue;
            }
            for p in block.params() {
                writeln!(
                    s,
                    "{indent}{prefix}v{p} [label=\"L{bid} arg %{p}: {}\", style=\"rounded,dashed\"];",
                    self.type_of(*p)
                )
                .unwrap();
            }
        }

        // 2. Узлы для инструкций (если есть result — узел привязываем к v{res}, иначе к i{inst_id})
        for (_, block) in self.blocks() {
            for inst_id in block.insts() {
                let inst = self.inst(*inst_id).unwrap();
                let node_id = match inst.result {
                    Some(res) => format!("{prefix}v{res}"),
                    None => format!("{prefix}i{inst_id}"),
                };

                let text = if let Some(res) = inst.result {
                    format!("v{} = {}", res, self.fmt_inst(m, inst))
                } else {
                    self.fmt_inst(m, inst)
                };

                // Экранируем кавычки (если есть в строковых константах/символах)
                let escaped = text.replace('"', "\\\"");
                writeln!(s, "{indent}{node_id} [label=\"{escaped}\"];").unwrap();
            }
        }

        s.push('\n');

        // 3. Рёбра потока данных: от определения значения (v{op}) к использующей инструкции
        for (_, block) in self.blocks() {
            for inst_id in block.insts() {
                let inst = self.inst(*inst_id).unwrap();
                let dst = match inst.result {
                    Some(res) => format!("{prefix}v{res}"),
                    None => format!("{prefix}i{inst_id}"),
                };

                for (idx, op) in inst.operands.iter().enumerate() {
                    writeln!(
                        s,
                        "{indent}{prefix}v{op} -> {dst} [label=\"op{idx} (%{op})\"];"
                    )
                    .unwrap();
                }
            }
        }
    }
}

impl Module {
    pub fn dump_dfg(&self) -> String {
        let mut s = String::new();

        writeln!(s, "digraph \"{}_dfg\" {{", self.name).unwrap();
        s.push_str("  node [shape=box, style=\"rounded\", fontname=\"monospace\"];\n");
        s.push_str("  compound=true;\n\n");

        for (fid, func) in &self.functions {
            let def = match func.definition() {
                Some(d) => d,
                None => continue,
            };

            writeln!(s, "  subgraph cluster_f{fid} {{").unwrap();
            writeln!(s, "    label=\"{}\";", func.name).unwrap();
            s.push_str("    style=rounded;\n\n");

            def.write_dfg_body(self, &format!("f{fid}_"), &mut s);

            s.push_str("  }\n\n");
        }

        s.push_str("}\n");
        s
    }
}
