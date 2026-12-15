use crate::*;

use std::fmt::Write;

impl FunctionDef {
    fn fmt_args(args: &[ValueId]) -> String {
        args.iter()
            .map(|v| format!("%{}", v))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn fmt_inst(&self, module: &Module, inst: &Inst) -> String {
        let ty = inst
            .result
            .map(|v| self.get_type_of(v))
            .unwrap_or(Type::Void);
        match &inst.kind {
            InstKind::IConst(x) => {
                format!("const.{} {} \t# hex: 0x{:X}, bits: 0b{:b}", ty, x, x, x)
            }
            InstKind::FConst(x) => {
                format!(
                    "const.{} {} \t# hex: 0x{:X}, bits: 0b{:b}",
                    ty,
                    f64::from_bits(*x),
                    x,
                    x
                )
            }
            InstKind::Add => format!("add.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Sub => format!("sub.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Mul => format!("mul.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Div { signed } => format!(
                "{}div.{} %{}, %{}",
                if !*signed { "u" } else { "s" },
                ty,
                inst.operands[0],
                inst.operands[1]
            ),
            InstKind::Rem { signed } => format!(
                "{}rem.{} %{}, %{}",
                if !*signed { "u" } else { "s" },
                ty,
                inst.operands[0],
                inst.operands[1]
            ),
            InstKind::Neg => format!("neg.{} %{}", ty, inst.operands[0]),
            InstKind::FAdd => format!("add.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FSub => format!("sub.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FMul => format!("mul.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FDiv => format!("div.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FRem => format!("rem.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::FNeg => format!("neg.{} %{}", ty, inst.operands[0]),
            InstKind::Not => format!("not.{} %{}", ty, inst.operands[0]),
            InstKind::And => format!("and.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Or => format!("or.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::Xor => format!("xor.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::LShl => format!("lshl.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::LShr => format!("lshr.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),
            InstKind::AShr => format!("ashr.{} %{}, %{}", ty, inst.operands[0], inst.operands[1]),

            InstKind::Cmp(k) => format!(
                "icmp.{} {} %{}, %{}",
                ty, k, inst.operands[0], inst.operands[1]
            ),
            InstKind::FCmp(k) => format!(
                "fcmp.{} {} %{}, %{}",
                ty, k, inst.operands[0], inst.operands[1]
            ),

            InstKind::Load { volatile } => format!(
                "{}load.{} %{}",
                if *volatile { "volatile " } else { "" },
                ty,
                inst.operands[0]
            ),
            InstKind::Store { volatile } => format!(
                "{}store.{} %{}, %{}",
                if *volatile { "volatile " } else { "" },
                self.get_type_of(inst.operands[1]),
                inst.operands[0],
                inst.operands[1],
            ),

            InstKind::Alloca(t) => format!("alloca {}", t),
            InstKind::NAlloca(t, size) => format!("nalloca {} {}", t, size),

            InstKind::PtrOffset => {
                format!("ptroffset %{}, %{}", inst.operands[0], inst.operands[1])
            }
            InstKind::ElementPtr(ty) => {
                format!(
                    "elementptr.{} %{}, %{}",
                    ty, inst.operands[0], inst.operands[1]
                )
            }

            InstKind::Call(fid) => {
                let name = &module.get_function(*fid).unwrap().name;
                format!("call {}({})", name, Self::fmt_args(&inst.operands))
            }

            InstKind::Cast(k) => format!("cast.{} %{}", k, inst.operands[0]),

            InstKind::Jump(bb) => {
                if inst.operands.is_empty() {
                    format!("jmp B{}", bb)
                } else {
                    let args = Self::fmt_args(&inst.operands);
                    format!("jmp B{}({})", bb, args)
                }
            }

            InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let (cond, then_params, else_params) = self.get_jumpif_params(inst).unwrap();

                let then_str = if then_params.is_empty() {
                    format!("B{}", then_block)
                } else {
                    format!("B{}({})", then_block, Self::fmt_args(then_params))
                };

                let else_str = if else_params.is_empty() {
                    format!("B{}", else_block)
                } else {
                    format!("B{}({})", else_block, Self::fmt_args(else_params))
                };

                format!("jmpif %{} {}, {}", cond, then_str, else_str)
            }

            InstKind::Ret => {
                if inst.operands.is_empty() {
                    format!("ret.{}", Type::Void)
                } else {
                    let op = inst.operands[0];
                    format!("ret.{} %{}", self.get_type_of(op), op)
                }
            }

            InstKind::Undef => format!("undef.{}", ty),
            InstKind::Select => format!(
                "select.{} %{}, %{}, %{}",
                ty, inst.operands[0], inst.operands[1], inst.operands[2]
            ),

            InstKind::GlobalAddr(globid) => {
                let glob = module.get_global(*globid).unwrap();
                format!("globaddr {} !{globid}", glob.ty)
            }
        }
    }

    pub fn dump(&self, m: &Module) -> String {
        let mut s = String::new();

        let blocks = self.compute_rpo();
        for bid in &blocks {
            let block = &self.get_block(*bid).unwrap();
            let is_entry = self.get_entry() == *bid;
            if block.get_params().is_empty() || /* the entry block has no parameters of its own, only function parameters */ is_entry
            {
                s.push_str(&format!("B{}:", bid));
            } else {
                let bparams = block
                    .get_params()
                    .iter()
                    .map(|p| format!("%{}: {}", p, self.get_type_of(*p)))
                    .collect::<Vec<_>>()
                    .join(", ");

                s.push_str(&format!("B{}({}):", bid, bparams));
            }
            if is_entry {
                s.push_str(" __entry__\n");
            } else {
                s.push('\n');
            }

            for inst_id in block.get_insts() {
                let inst = self.get_inst(*inst_id).unwrap();

                if let Some(res) = inst.result {
                    s.push_str(&format!("  %{} = ", res));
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

        for (bid, block) in self.get_blocks() {
            let label = if block.get_params().is_empty() {
                format!("B{}", bid)
            } else {
                let params = block
                    .get_params()
                    .iter()
                    .map(|p| format!("%{}", p))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("B{}({})", bid, params)
            };

            s.push_str(&format!("  B{} [label=\"{}\"];\n", bid, label));
        }

        s.push('\n');

        for (bid, block) in self.get_blocks() {
            for succ in block.get_succs() {
                s.push_str(&format!("  B{} -> B{};\n", bid, succ));
            }
        }

        s.push_str("}\n");
        s
    }
}

impl Module {
    pub fn dump_function(&self, id: FuncId) -> String {
        let mut s = String::new();

        let func = self.get_function(id).expect("cannot access to function");

        let def = match func.get_definition() {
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
                    "declare [abi({})] {} {}({}) -> {};\n\n",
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
            .get_params()
            .iter()
            .map(|p| format!("%{}: {}", p, def.get_type_of(*p)))
            .collect::<Vec<_>>()
            .join(", ");

        s.push_str(&format!(
            "define [abi({})] {} {}({}) -> {} {{\n",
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
            writeln!(s, "!{id} [type({}), symbol({}), writable({}), tls({})] = {:?}", glob.ty, glob.symbol, glob.writable, glob.tls, glob.value).unwrap();
        }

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
            let def = match func.get_definition() {
                Some(d) => d,
                None => continue,
            };

            s.push_str(&format!("  subgraph cluster_f{} {{\n", fid));
            s.push_str(&format!(
                "    label=\"__abi({}) {}\";\n",
                func.calling_convention, func.name
            ));
            s.push_str("    style=rounded;\n\n");

            for (bid, block) in def.get_blocks() {
                let mut label = if block.get_params().is_empty() {
                    format!("B{}:\\l", bid)
                } else {
                    let params = block
                        .get_params()
                        .iter()
                        .map(|p| format!("%{}:{}", p, def.get_type_of(*p)))
                        .collect::<Vec<_>>()
                        .join(", ");

                    format!("B{}({}):\\l", bid, params)
                };

                for inst_id in block.get_insts() {
                    let inst = def.get_inst(*inst_id).unwrap();

                    if let Some(res) = inst.result {
                        label.push_str(&format!("  %{} = ", res));
                    } else {
                        label.push_str("  ");
                    }

                    label.push_str(&def.fmt_inst(self, inst));
                    label.push_str("\\l");
                }

                s.push_str(&format!("    f{}_b{} [label=\"{}\"];\n", fid, bid, label));
            }

            s.push('\n');

            for (bid, block) in def.get_blocks() {
                for succ in block.get_succs() {
                    s.push_str(&format!("    f{}_b{} -> f{}_b{};\n", fid, bid, fid, succ));
                }
            }

            s.push_str("  }\n\n");
        }

        s.push_str("}\n");
        s
    }
}
