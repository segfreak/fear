use std::collections::HashMap;

use fear_exprtree::*;
use fear_types::*;

pub fn codegen(def: &FunctionDef) -> fear::FunctionDef {
    let mut fcg = FearCodegen::new();
    let mut fcf = fear::FunctionDef::new();
    fcg.raise_function(def, &mut fcf);
    fcf
}

#[derive(Debug, Default)]
pub struct FearCodegen {
    pub value_map: HashMap<ValueId, fear_types::ValueId>,
    pub block_map: HashMap<BlockId, fear_types::BlockId>,
}

impl FearCodegen {
    pub fn new() -> Self {
        Self {
            value_map: HashMap::new(),
            block_map: HashMap::new(),
        }
    }

    pub fn raise_function(&mut self, src: &FunctionDef, dst: &mut fear::FunctionDef) {
        let rpo = src.compute_rpo();

        for id in rpo.iter() {
            let block = &src.blocks[id];
            let is_entry = src.get_entry() == *id;
            let did = if is_entry {
                dst.get_entry()
            } else {
                dst.create_block()
            };
            self.block_map.insert(*id, did);
            for p in &block.params {
                let ty = src.values[p].ty;
                let v = if is_entry {
                    dst.add_param(ty)
                } else {
                    dst.add_block_param(did, ty)
                };
                self.value_map.insert(*p, v);
            }
        }
        for id in rpo.iter() {
            self.raise_block(*id, src, dst);
        }
    }

    fn raise_block(&mut self, b: BlockId, src: &FunctionDef, dst: &mut fear::FunctionDef) {
        let dst_block = self.block_map[&b];
        let block = &src.blocks[&b];

        for &vid in &block.values {
            let v = &src.values[&vid];
            let ssa_val = self.raise_expr(v, dst, dst_block);
            self.value_map.insert(vid, ssa_val);
        }

        if let Some(term) = &block.terminator {
            self.raise_term(term, src, dst, dst_block);
        }
    }

    fn raise_term(
        &mut self,
        t: &Terminator,
        _src: &FunctionDef,
        dst: &mut fear::FunctionDef,
        block: BlockId,
    ) {
        match t {
            Terminator::Ret(v) => {
                let val = self.raise_expr(v, dst, block);
                dst.make_ret(block, Some(val));
            }

            Terminator::RetVoid => {
                dst.make_ret(block, None);
            }

            Terminator::Br { bb, params } => {
                let target = self.block_map[bb];
                let mapped: Vec<_> = params
                    .iter()
                    .map(|p| self.raise_expr(p, dst, block))
                    .collect();
                dst.make_jump(block, target, mapped);
            }

            Terminator::BrIf {
                cond,
                then_bb,
                then_params,
                else_bb,
                else_params,
            } => {
                let cond_v = self.raise_expr(cond, dst, block);
                let t_bb = self.block_map[then_bb];
                let e_bb = self.block_map[else_bb];
                let t_params: Vec<_> = then_params
                    .iter()
                    .map(|p| self.raise_expr(p, dst, block))
                    .collect();
                let e_params: Vec<_> = else_params
                    .iter()
                    .map(|p| self.raise_expr(p, dst, block))
                    .collect();
                dst.make_jumpif(block, cond_v, t_bb, t_params, e_bb, e_params);
            }
        }
    }

    fn raise_expr(&mut self, e: &Expr, dst: &mut fear::FunctionDef, block: BlockId) -> ValueId {
        log::trace!("lowering expression: {:?}", e);

        let ty = e.ty;

        match &e.kind {
            ExprKind::Var(v) => self.value_map[v],
            ExprKind::Const(c) => dst.make_int_const(block, ty, *c),
            ExprKind::FConst(c) => dst.make_float_const_from_bits(block, ty, *c),
            ExprKind::GlobalAddr(glob) => dst.make_global_addr(block, *glob),
            ExprKind::FuncAddr(func) => dst.make_func_addr(block, *func),

            ExprKind::Call(func, params) => {
                let params: Vec<_> = params
                    .iter()
                    .map(|expr| self.raise_expr(expr, dst, block))
                    .collect();

                dst.make_call(block, ty, *func, &params)
            }

            ExprKind::CallIndirect(sig, cc, args) => {
                let params: Vec<_> = args
                    .iter()
                    .map(|expr| self.raise_expr(expr, dst, block))
                    .collect();

                let (&ptr, ops) = params
                    .split_first()
                    .expect("CallIndirect requires at least a function pointer");

                dst.make_indirect_call(block, sig.clone(), *cc, ptr, ops)
            }

            ExprKind::Alloca(ty) => dst.make_alloca(block, *ty),
            ExprKind::NAlloca(ty, cnt) => dst.make_nalloca(block, *ty, *cnt),

            ExprKind::PtrOffset(base, offset) => {
                let base = self.raise_expr(base, dst, block);
                let offset = self.raise_expr(offset, dst, block);
                dst.make_ptr_offset(block, base, offset)
            }

            ExprKind::ElementPtr(elem_ty, base, offset) => {
                let base = self.raise_expr(base, dst, block);
                let offset = self.raise_expr(offset, dst, block);
                dst.make_element_ptr(block, *elem_ty, base, offset)
            }

            ExprKind::Load(volatile, ptr) => {
                let ptr = self.raise_expr(ptr, dst, block);
                dst.make_load(block, *volatile, ty, ptr)
            }

            ExprKind::Store(volatile, ptr, value) => {
                let ptr = self.raise_expr(ptr, dst, block);
                let value = self.raise_expr(value, dst, block);
                dst.make_store(block, *volatile, ptr, value)
            }

            ExprKind::Add(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_int_add(block, ty, l, r)
            }

            ExprKind::Sub(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_int_sub(block, ty, l, r)
            }

            ExprKind::Mul(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_int_mul(block, ty, l, r)
            }

            ExprKind::Square(a) => {
                log::warn!(
                    "bug. raising a square instruction, but this expression must be lowered from square(x) into mul(x, x)"
                );
                let l = self.raise_expr(a, dst, block);
                dst.make_int_mul(block, ty, l, l)
            }

            ExprKind::Div(signed, a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_int_div(block, *signed, ty, l, r)
            }

            ExprKind::Rem(signed, a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_int_rem(block, *signed, ty, l, r)
            }

            ExprKind::Neg(a) => {
                let a = self.raise_expr(a, dst, block);
                dst.make_int_neg(block, ty, a)
            }

            ExprKind::FAdd(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_float_add(block, ty, l, r)
            }

            ExprKind::FSub(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_float_sub(block, ty, l, r)
            }

            ExprKind::FMul(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_float_mul(block, ty, l, r)
            }

            ExprKind::FDiv(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_float_div(block, ty, l, r)
            }

            ExprKind::FRem(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_float_rem(block, ty, l, r)
            }

            ExprKind::FNeg(a) => {
                let a = self.raise_expr(a, dst, block);
                dst.make_float_neg(block, ty, a)
            }

            ExprKind::FSquare(a) => {
                log::warn!(
                    "bug. raising a float square instruction, but this expression must be lowered from fsquare(x) into fmul(x, x)"
                );
                let l = self.raise_expr(a, dst, block);
                dst.make_float_mul(block, ty, l, l)
            }

            ExprKind::BitShl(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_lshl(block, ty, l, r)
            }

            ExprKind::BitShr(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_lshr(block, ty, l, r)
            }

            ExprKind::ArithShr(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_ashr(block, ty, l, r)
            }

            ExprKind::BitAnd(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_bitand(block, ty, l, r)
            }

            ExprKind::BitOr(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_bitor(block, ty, l, r)
            }

            ExprKind::BitXor(a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_bitxor(block, ty, l, r)
            }

            ExprKind::BitNeg(a) => {
                let v = self.raise_expr(a, dst, block);
                dst.make_bitnot(block, ty, v)
            }

            ExprKind::Cmp(kind, a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_int_cmp(block, *kind, l, r)
            }

            ExprKind::FCmp(kind, a, b) => {
                let l = self.raise_expr(a, dst, block);
                let r = self.raise_expr(b, dst, block);
                dst.make_float_cmp(block, *kind, l, r)
            }

            ExprKind::Cast(kind, a) => {
                let l = self.raise_expr(a, dst, block);
                dst.make_cast(block, *kind, ty, l)
            }

            ExprKind::Undef => dst.make_undef(block, ty),
            ExprKind::Select(c, t, e) => {
                let c = self.raise_expr(c, dst, block);
                let t = self.raise_expr(t, dst, block);
                let e = self.raise_expr(e, dst, block);
                dst.make_select(block, ty, c, t, e)
            }
        }
    }
}
