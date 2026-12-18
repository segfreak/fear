use std::collections::HashMap;

mod ssa {
    pub use fear::prelude::*;
}

use fear_exprtree::prelude::*;

pub fn codegen(def: &ssa::FunctionDef) -> FunctionDef {
    let mut etg = ExprTreeCodegen::new();
    let mut etf: FunctionDef = FunctionDef::new();
    etg.raise_function(def, &mut etf);
    etf
}

#[derive(Debug, Default)]
pub struct ExprTreeCodegen {
    value_map: HashMap<ssa::ValueId, ValueId>,
    block_map: HashMap<ssa::BlockId, BlockId>,
}

impl ExprTreeCodegen {
    pub fn new() -> Self {
        Self {
            value_map: HashMap::new(),
            block_map: HashMap::new(),
        }
    }

    pub fn raise_function(&mut self, src: &ssa::FunctionDef, dst: &mut FunctionDef) {
        let rpo = src.compute_rpo();

        for &bid in &rpo {
            let block = src.get_block(bid).unwrap();
            let is_entry = bid == src.get_entry();
            let dst_bid = if is_entry {
                dst.get_entry()
            } else {
                dst.new_block()
            };
            self.block_map.insert(bid, dst_bid);
            for &param in block.get_params() {
                let ty = src.get_type_of(param);
                let var_expr = dst.add_block_param(dst_bid, ty);
                if let ExprKind::Var(v) = &var_expr.kind {
                    self.value_map.insert(param, *v);
                }
            }
        }

        for &bid in &rpo {
            self.raise_block(bid, src, dst);
        }
    }

    fn raise_block(&mut self, bid: ssa::BlockId, src: &ssa::FunctionDef, dst: &mut FunctionDef) {
        let dst_bid = self.block_map[&bid];
        let block = src.get_block(bid).unwrap();

        for &iid in block.get_insts() {
            let inst = &src.get_inst(iid).unwrap();
            if inst.kind.is_terminator() {
                continue;
            }

            let expr = self.raise_inst(src, inst, dst_bid, dst);
            if let Some(result) = inst.result
                && let ExprKind::Var(v) = &expr.kind
            {
                self.value_map.insert(result, *v);
            }
        }

        if let Some(term_id) = *block.get_terminator() {
            let inst = &src.get_inst(term_id).unwrap();
            self.raise_terminator(inst, src, dst, dst_bid);
        }
    }

    fn v(&self, ssa_val: ssa::ValueId, dst: &FunctionDef) -> Expr {
        let tvalue = self.value_map[&ssa_val];
        Expr {
            ty: dst.values[&tvalue].ty,
            kind: ExprKind::Var(tvalue),
        }
    }

    fn raise_inst(
        &self,
        src: &ssa::FunctionDef,
        inst: &ssa::Inst,
        block: BlockId,
        dst: &mut FunctionDef,
    ) -> Expr {
        let ops = &inst.operands;
        let ty = if let Some(r) = inst.result {
            src.get_type_of(r)
        } else {
            Type::Void
        };

        match &inst.kind {
            ssa::InstKind::IConst(c) => {
                dst.make_iconst(block, src.get_type_of(inst.result.unwrap()), *c)
            }
            ssa::InstKind::FConst(bits) => {
                dst.make_fconst(block, src.get_type_of(inst.result.unwrap()), *bits)
            }
            ssa::InstKind::GlobalAddr(glob) => dst.make_global_addr(block, *glob),
            ssa::InstKind::FuncAddr(func) => dst.make_func_addr(block, *func),

            ssa::InstKind::Add => {
                dst.make_add(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::Sub => {
                dst.make_sub(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::Mul => {
                dst.make_mul(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::Div { signed } => dst.make_div(
                block,
                ty,
                *signed,
                &self.v(ops[0], dst),
                &self.v(ops[1], dst),
            ),
            ssa::InstKind::Rem { signed } => dst.make_rem(
                block,
                ty,
                *signed,
                &self.v(ops[0], dst),
                &self.v(ops[1], dst),
            ),
            ssa::InstKind::Neg => dst.make_neg(block, ty, &self.v(ops[0], dst)),

            ssa::InstKind::FAdd => {
                dst.make_fadd(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::FSub => {
                dst.make_fsub(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::FMul => {
                dst.make_fmul(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::FDiv => {
                dst.make_fdiv(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::FRem => {
                dst.make_frem(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::FNeg => dst.make_fneg(block, ty, &self.v(ops[0], dst)),

            ssa::InstKind::LShl => {
                dst.make_shl(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::LShr => {
                dst.make_shr(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::AShr => {
                dst.make_ashr(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }

            ssa::InstKind::Not => dst.make_bitneg(block, ty, &self.v(ops[0], dst)),
            ssa::InstKind::And => {
                dst.make_bitand(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::Or => {
                dst.make_bitor(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::Xor => {
                dst.make_bitxor(block, ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }

            ssa::InstKind::Cmp(kind) => {
                dst.make_icmp(block, *kind, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::FCmp(kind) => {
                dst.make_fcmp(block, *kind, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }

            ssa::InstKind::Alloca(ty) => dst.make_alloca(block, *ty),
            ssa::InstKind::NAlloca(ty, cnt) => dst.make_nalloca(block, *ty, *cnt),

            ssa::InstKind::Load { volatile } => {
                dst.make_load(block, ty, *volatile, &self.v(ops[0], dst))
            }
            ssa::InstKind::Store { volatile } => {
                dst.make_store(block, *volatile, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }

            ssa::InstKind::PtrOffset => {
                dst.make_ptr_offset(block, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }
            ssa::InstKind::ElementPtr(elem_ty) => {
                dst.make_element_ptr(block, *elem_ty, &self.v(ops[0], dst), &self.v(ops[1], dst))
            }

            ssa::InstKind::Call(func_id) => {
                let args = ops.iter().map(|&op| self.v(op, dst)).collect();
                dst.make_call(block, ty, *func_id, args)
            }

            ssa::InstKind::CallIndirect(sig, cc) => {
                let args: Vec<_> = ops.iter().map(|&op| self.v(op, dst)).collect();
                dst.make_indirect_call(block, sig.clone(), *cc, args)
            }

            ssa::InstKind::Cast(kind) => dst.make_cast(block, ty, *kind, &self.v(ops[0], dst)),

            ssa::InstKind::Undef => dst.make_undef(block, ty),

            ssa::InstKind::Select => dst.make_select(
                block,
                ty,
                &self.v(ops[0], dst),
                &self.v(ops[1], dst),
                &self.v(ops[2], dst),
            ),

            ssa::InstKind::Ret | ssa::InstKind::Jump(_) | ssa::InstKind::JumpIf { .. } => {
                todo!("{:?} must be handled by raise_terminator", inst.kind)
            }
        }
    }

    fn raise_terminator(
        &self,
        inst: &ssa::Inst,
        src: &ssa::FunctionDef,
        dst: &mut FunctionDef,
        dst_block: BlockId,
    ) {
        match &inst.kind {
            ssa::InstKind::Ret => {
                if inst.operands.is_empty() {
                    dst.make_retvoid(dst_block);
                } else {
                    let expr = self.v(inst.operands[0], dst);
                    dst.make_ret(dst_block, &expr);
                }
            }

            ssa::InstKind::Jump(target) => {
                let dst_target = self.block_map[target];
                let params = inst.operands.iter().map(|&p| self.v(p, dst)).collect();
                dst.make_br(dst_block, dst_target, params);
            }

            ssa::InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let (cond, then_params, else_params) = src.get_jumpif_params(inst).unwrap();

                let dst_then = self.block_map[then_block];
                let dst_else = self.block_map[else_block];
                let cond_v = self.v(cond, dst);
                let t_params: Vec<_> = then_params.iter().map(|&p| self.v(p, dst)).collect();
                let e_params: Vec<_> = else_params.iter().map(|&p| self.v(p, dst)).collect();
                dst.make_brif(dst_block, &cond_v, dst_then, t_params, dst_else, e_params);
            }

            _ => unreachable!("not a terminator"),
        }
    }
}
