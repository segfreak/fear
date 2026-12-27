use std::collections::HashMap;

use crate::*;

use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum VerifyError {
    #[error("block B{0} is empty (no insts/terminator)")]
    EmptyBlock(BlockId),

    #[error("block B{0} has invalid inst {1}")]
    InvalidInstInBlock(BlockId, InstId),

    #[error("value {0} has invalid def {1}")]
    InvalidValueDef(ValueId, InstId),

    #[error("inst {0} uses undefined value {1}")]
    UndefinedValueUse(InstId, ValueId),

    #[error("inst {0} has invalid result value {1}")]
    InvalidResultValue(InstId, ValueId),

    #[error("value {0} def mismatch: expected {1}, got {2}")]
    ValueDefMismatch(ValueId, InstId, InstId),

    #[error("inst {0} expects {1} operands")]
    OperandCountMismatch(InstId, usize),

    #[error("ret inst {0} has invalid operand count")]
    RetOperandMismatch(InstId),

    #[error("ret inst {0} expects {1} args, got {2}")]
    RetTypeMismatch(InstId, Type, Type),

    #[error("jump to invalid block B{0}")]
    InvalidJumpTarget(BlockId),

    #[error("jump mismatch: B{0} expects {1} args, got {2}")]
    JumpArityMismatch(BlockId, usize, usize),

    #[error("jump type mismatch: B{0} param {1}, expects {2} got {3}")]
    JumpTypeMismatch(BlockId, usize, Type, Type),

    #[error("use index out of bounds: v{0} in inst {1}")]
    UseIndexOutOfBounds(ValueId, InstId),

    #[error("use mismatch: v{0} in inst {1}")]
    UseMismatch(ValueId, InstId),

    #[error("value {0} has invalid use inst {1}")]
    InvalidUse(ValueId, InstId),

    #[error("inst {0} produces value but has no result")]
    MissingResult(InstId),

    #[error("jump B{0} not listed as successor of B{1}")]
    CFGMissingEdge(BlockId, BlockId),

    #[error("block B{0} has invalid successor B{1}")]
    InvalidSuccessor(BlockId, BlockId),

    #[error("invalid terminator in block B{0}")]
    InvalidTerminator(BlockId),

    #[error("type mismatch: expected {expected} got {got}")]
    TypeMismatch { expected: Type, got: Type },

    #[error("type {0} is unallowed for {1:?}")]
    UnallowedType(Type, InstKind),

    #[error("type class mismatch: expected {expected}, got {got}")]
    TypeClassMismatch { expected: TypeClass, got: TypeClass },

    #[error("invalid cast {1} on inst {0}: source {2} to destination {3}")]
    InvalidCast(InstId, CastKind, Type, Type),

    #[error("undeclared function fn{0}")]
    UndeclaredFunction(FuncId),

    #[error("arg count mismatch: fn{0} expects {1} args, got {2}")]
    FuncArgCountMismatch(FuncId, usize, usize),

    #[error("arg type mismatch: fn{0} param {1}, expects {2} got {3}")]
    FuncArgTypeMismatch(FuncId, usize, Type, Type),

    #[error("bad entry parameters in fn{0}")]
    BadEntryParams(FuncId),

    #[error("undefined global !{0}")]
    UndefinedGlobal(GlobalId),
}

fn integer_width(ty: Type) -> Option<u32> {
    match ty {
        Type::Int1 => Some(1),
        Type::Int8 => Some(8),
        Type::Int16 => Some(16),
        Type::Int32 => Some(32),
        Type::Int64 => Some(64),
        _ => None,
    }
}

fn float_width(ty: Type) -> Option<u32> {
    match ty {
        Type::Float32 => Some(32),
        Type::Float64 => Some(64),
        _ => None,
    }
}

fn valid_cast(kind: CastKind, source: Type, destination: Type) -> bool {
    if source == destination {
        return false;
    }

    match kind {
        CastKind::Zext | CastKind::Sext => {
            let (Some(source_width), Some(destination_width)) =
                (integer_width(source), integer_width(destination))
            else {
                return false;
            };
            destination_width > source_width
        }
        CastKind::Trunc => {
            let (Some(source_width), Some(destination_width)) =
                (integer_width(source), integer_width(destination))
            else {
                return false;
            };
            destination_width < source_width
        }
        CastKind::Bitcast => {
            let source_width = integer_width(source).or_else(|| float_width(source));
            let destination_width = integer_width(destination).or_else(|| float_width(destination));
            matches!((source_width, destination_width), (Some(s), Some(d)) if s == d)
        }
        CastKind::SIToFP | CastKind::UIToFP => {
            integer_width(source).is_some() && float_width(destination).is_some()
        }
        CastKind::FPToSI | CastKind::FPToUI => {
            float_width(source).is_some() && integer_width(destination).is_some()
        }
        CastKind::FPromote => {
            matches!(
                (float_width(source), float_width(destination)),
                (Some(32), Some(64))
            )
        }
        CastKind::FTrunc => {
            matches!(
                (float_width(source), float_width(destination)),
                (Some(64), Some(32))
            )
        }
        CastKind::IntToPtr => integer_width(source).is_some() && destination == Type::Pointer,
        CastKind::PtrToInt => source == Type::Pointer && integer_width(destination).is_some(),
    }
}

impl Module {
    pub fn verify(&self) -> Result<(), HashMap<FuncId, VerifyError>> {
        let mut errs = HashMap::<FuncId, VerifyError>::new();
        for (id, f) in self
            .iter_functions()
            .filter(|(_, f)| f.definition().is_some())
        {
            if let Err(e) = self.verify_function(id, f) {
                errs.insert(id, e.clone());
                tracing::error!("at {}::{} - {}", self.name, f.name, e);
            }
        }

        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }

    fn verify_function(&self, fid: FuncId, fun: &Function) -> Result<(), VerifyError> {
        let sig = fun.signature.clone();
        let f = fun.definition().unwrap();

        if f.entry_block().params().len() != sig.params.len() {
            return Err(VerifyError::BadEntryParams(fid));
        }
        for (entry_param, signature_type) in f.entry_block().params().iter().zip(&sig.params) {
            if f.type_of(*entry_param) != *signature_type {
                return Err(VerifyError::BadEntryParams(fid));
            }
        }

        // block verify
        for (bid, block) in f.blocks() {
            if block.insts().is_empty() && block.terminator().is_none() {
                return Err(VerifyError::EmptyBlock(*bid));
            }

            if let Some(&last) = block.insts().last() {
                let inst = f
                    .insts()
                    .get(&last)
                    .ok_or(VerifyError::InvalidInstInBlock(*bid, last))?;

                if !inst.kind.is_terminator() && block.terminator().is_none() {
                    return Err(VerifyError::InvalidTerminator(*bid));
                }
            }
        }

        for (id, inst) in f.insts() {
            for &op in &inst.operands {
                if !f.values().contains_key(&op) {
                    return Err(VerifyError::UndefinedValueUse(*id, op));
                }
            }

            if let Some(res) = inst.result {
                let val = f
                    .values()
                    .get(&res)
                    .ok_or(VerifyError::InvalidResultValue(*id, res))?;

                if val.def() != *id {
                    return Err(VerifyError::ValueDefMismatch(res, *id, val.def()));
                }
            } else {
                if !inst.kind.is_terminator() && !inst.kind.optional_result() {
                    return Err(VerifyError::MissingResult(*id));
                }
            }

            let nops = inst.kind.operand_count();

            #[allow(clippy::collapsible_match)]
            match inst.kind {
                InstKind::GlobalAddr(glob) => {
                    if let None = self.global(glob) {
                        return Err(VerifyError::UndefinedGlobal(glob));
                    }
                }

                InstKind::FuncAddr(func) => {
                    if let None = self.function(func) {
                        return Err(VerifyError::UndeclaredFunction(func));
                    }
                }

                InstKind::Neg | InstKind::Clz | InstKind::Ctz | InstKind::Popcnt => {
                    if inst.operands.len() != nops {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    }

                    let ty = f.type_of(inst.operands[0]);

                    let expected = TypeClass::Integer;
                    let got = ty.class();
                    if got != expected {
                        return Err(VerifyError::TypeClassMismatch { expected, got });
                    }
                }

                InstKind::Add
                | InstKind::Sub
                | InstKind::Mul
                | InstKind::Div { .. }
                | InstKind::And
                | InstKind::Or
                | InstKind::Xor
                | InstKind::LShl
                | InstKind::LShr
                | InstKind::AShr => {
                    if inst.operands.len() != nops {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    }

                    let lhs = f.type_of(inst.operands[0]);
                    let rhs = f.type_of(inst.operands[1]);

                    if lhs != rhs {
                        return Err(VerifyError::TypeMismatch {
                            expected: lhs,
                            got: rhs,
                        });
                    }

                    let expected = TypeClass::Integer;
                    let got = lhs.class();
                    if got != expected {
                        return Err(VerifyError::TypeClassMismatch { expected, got });
                    }

                    let got = rhs.class();
                    if got != expected {
                        return Err(VerifyError::TypeClassMismatch { expected, got });
                    }
                }

                InstKind::BSwap => {
                    if inst.operands().len() != nops {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    }

                    let ty = f.type_of(*inst.operand(0).unwrap());

                    let expected = TypeClass::Integer;
                    let got = ty.class();
                    if got != expected {
                        return Err(VerifyError::TypeClassMismatch { expected, got });
                    }

                    if ty == Type::Int8 {
                        return Err(VerifyError::UnallowedType(ty, inst.kind().clone()));
                    }
                }

                InstKind::Cmp(_) => {
                    if inst.operands.len() != nops {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    }
                }

                InstKind::Ret => {
                    let sret_ty = sig.returns;
                    let op_count = inst.operands.len();

                    match (sret_ty.is_void(), op_count) {
                        // void function must have ret without operands
                        (true, 0) => {}

                        // non-void function must have exactly one operand
                        (false, 1) => {
                            let ret_ty = f.type_of(inst.operands[0]);
                            if ret_ty != sret_ty {
                                return Err(VerifyError::RetTypeMismatch(*id, sret_ty, ret_ty));
                            }
                        }

                        _ => {
                            return Err(VerifyError::RetOperandMismatch(*id));
                        }
                    }
                }

                InstKind::Jump(target) => {
                    let tarblock = f
                        .blocks()
                        .get(&target)
                        .ok_or(VerifyError::InvalidJumpTarget(target))?;

                    let expected = tarblock.params().len();
                    let actual = inst.operands.len();

                    if expected != actual {
                        return Err(VerifyError::JumpArityMismatch(target, expected, actual));
                    }

                    // type checking
                    for (i, &op) in inst.operands.iter().enumerate() {
                        let op_ty = f.type_of(op);

                        let param_id = tarblock.params()[i];
                        let param_ty = f.type_of(param_id);

                        if op_ty != param_ty {
                            return Err(VerifyError::JumpTypeMismatch(target, i, param_ty, op_ty));
                        }
                    }
                }

                InstKind::JumpIf {
                    then_block,
                    else_block,
                } => {
                    let ops = f.jumpif_params(inst).unwrap();

                    let then_target = f
                        .blocks()
                        .get(&then_block)
                        .ok_or(VerifyError::InvalidJumpTarget(then_block))?;

                    let else_target = f
                        .blocks()
                        .get(&else_block)
                        .ok_or(VerifyError::InvalidJumpTarget(else_block))?;

                    let cond_val = inst.operands[0];
                    let cond_ty = f.type_of(cond_val);
                    if cond_ty != Type::Int1 {
                        return Err(VerifyError::TypeMismatch {
                            expected: Type::Int1,
                            got: cond_ty,
                        });
                    }

                    let then_param_count = then_target.params().len();
                    let else_param_count = else_target.params().len();

                    if then_param_count != ops.1.len() {
                        return Err(VerifyError::OperandCountMismatch(*id, then_param_count));
                    }

                    if else_param_count != ops.2.len() {
                        return Err(VerifyError::OperandCountMismatch(*id, else_param_count));
                    }

                    for (i, &op) in ops.1.iter().enumerate() {
                        let op_ty = f.type_of(op);
                        let param_id = then_target.params()[i];
                        let param_ty = f.type_of(param_id);

                        if op_ty != param_ty {
                            return Err(VerifyError::JumpTypeMismatch(
                                then_block, i, param_ty, op_ty,
                            ));
                        }
                    }

                    for (i, &op) in ops.2.iter().enumerate() {
                        let op_ty = f.type_of(op);
                        let param_id = else_target.params()[i];
                        let param_ty = f.type_of(param_id);

                        if op_ty != param_ty {
                            return Err(VerifyError::JumpTypeMismatch(
                                then_block, i, param_ty, op_ty,
                            ));
                        }
                    }
                }

                InstKind::Store { .. } | InstKind::Load { .. } => {
                    let expected = Type::Pointer;
                    let actual = f.type_of(inst.operands[0]);
                    if expected != actual {
                        return Err(VerifyError::TypeMismatch {
                            expected,
                            got: actual,
                        });
                    }
                }

                InstKind::CallIndirect(_, _) => {
                    let actual = f.type_of(inst.operands[0]);
                    let expected = Type::Pointer;
                    if expected != actual {
                        return Err(VerifyError::TypeMismatch {
                            expected,
                            got: actual,
                        });
                    }
                }

                InstKind::Call(fid) => {
                    let func = self
                        .function(fid)
                        .ok_or(VerifyError::UndeclaredFunction(fid))?;

                    let expected = func.signature.returns;
                    let actual = if let Some(r) = inst.result {
                        f.type_of(r)
                    } else {
                        Type::Void
                    };

                    if expected != actual {
                        return Err(VerifyError::TypeMismatch {
                            expected,
                            got: actual,
                        });
                    }

                    let expected = func.signature.params.len();
                    let actual = inst.operands.len();

                    if expected != actual {
                        return Err(VerifyError::FuncArgCountMismatch(fid, expected, actual));
                    }

                    for (i, &op) in inst.operands.iter().enumerate() {
                        let op_ty = f.type_of(op);

                        let param_ty = func.signature.params[i];

                        if op_ty != param_ty {
                            return Err(VerifyError::FuncArgTypeMismatch(fid, i, param_ty, op_ty));
                        }
                    }
                }

                InstKind::Cast(kind) => {
                    let Some(&source) = inst.operands.first() else {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    };
                    let source_type = f.type_of(source);
                    let destination_type = inst
                        .result
                        .map(|result| f.type_of(result))
                        .unwrap_or(Type::Void);

                    if !valid_cast(kind, source_type, destination_type) {
                        return Err(VerifyError::InvalidCast(
                            *id,
                            kind,
                            source_type,
                            destination_type,
                        ));
                    }
                }

                InstKind::PtrOffset | InstKind::ElementPtr(_) => {
                    if inst.operands.len() != nops {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    }

                    let vbase = inst.operands[0];

                    let basety = f.type_of(vbase);
                    if basety != Type::Pointer {
                        return Err(VerifyError::TypeMismatch {
                            expected: Type::Pointer,
                            got: basety,
                        });
                    }
                }

                _ => {
                    if inst.operands.len() != nops {
                        return Err(VerifyError::OperandCountMismatch(*id, nops));
                    }
                }
            }
        }

        // verify values
        for (vid, val) in f.values() {
            #[allow(clippy::collapsible_if)]
            if val.def() != InstId::MAX {
                if !f.insts().contains_key(&val.def()) {
                    return Err(VerifyError::InvalidValueDef(*vid, val.def()));
                }
            }

            for u in val.uses() {
                let inst = f
                    .insts()
                    .get(&u.inst())
                    .ok_or(VerifyError::InvalidUse(*vid, u.index()))?;

                if u.index() as usize >= inst.operands.len() {
                    return Err(VerifyError::UseIndexOutOfBounds(*vid, u.index()));
                }

                if inst.operands[u.index() as usize] != *vid {
                    return Err(VerifyError::UseMismatch(*vid, u.inst()));
                }
            }
        }

        // verify cfg
        for (bid, block) in f.blocks() {
            for &inst_id in block.insts() {
                let inst = f.inst(inst_id).unwrap();

                match &inst.kind {
                    InstKind::Jump(target) => {
                        if !f.blocks().contains_key(target) {
                            return Err(VerifyError::InvalidJumpTarget(*target));
                        }

                        if !block.succs().contains(target) {
                            return Err(VerifyError::CFGMissingEdge(*bid, *target));
                        }
                    }

                    InstKind::JumpIf {
                        then_block,
                        else_block,
                    } => {
                        if !f.blocks().contains_key(then_block) {
                            return Err(VerifyError::InvalidJumpTarget(*then_block));
                        }

                        if !block.succs().contains(then_block) {
                            return Err(VerifyError::CFGMissingEdge(*bid, *then_block));
                        }

                        if !f.blocks().contains_key(else_block) {
                            return Err(VerifyError::InvalidJumpTarget(*else_block));
                        }

                        if !block.succs().contains(else_block) {
                            return Err(VerifyError::CFGMissingEdge(*bid, *else_block));
                        }
                    }

                    InstKind::Ret => {}
                    InstKind::Unreachable => {}

                    _ => {
                        if inst.kind.is_terminator() {
                            return Err(VerifyError::InvalidTerminator(*bid));
                        }
                    }
                }
            }

            // check preds/succs consistency
            for succ in block.succs() {
                if !f.blocks().contains_key(succ) {
                    return Err(VerifyError::InvalidSuccessor(*bid, *succ));
                }
                if !f
                    .block(*succ)
                    .is_some_and(|target| target.preds().contains(bid))
                {
                    return Err(VerifyError::InvalidSuccessor(*bid, *succ));
                }
            }
            for pred in block.preds() {
                if !f.blocks().contains_key(pred) {
                    return Err(VerifyError::InvalidSuccessor(*pred, *bid));
                }
                if !f
                    .block(*pred)
                    .is_some_and(|source| source.succs().contains(bid))
                {
                    return Err(VerifyError::InvalidSuccessor(*bid, *pred));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_cast(source: Type, destination: Type, kind: CastKind) -> Result<(), VerifyError> {
        let mut module = Module::new("cast_verifier_test");
        let mut definition = FunctionDef::new();
        let entry = definition.entry();
        let source_value = definition.add_param(source);
        let _ = definition.make_cast(entry, kind, destination, source_value);
        definition.make_ret(entry, None);

        let function = Function::define(
            "test",
            FunctionSignature::new(vec![source], Type::Void),
            Linkage::External,
            CallingConvention::C,
            definition,
        );
        let function_id = module.add_function(function);

        match module.verify() {
            Ok(()) => Ok(()),
            Err(errors) => Err(errors[&function_id].clone()),
        }
    }

    fn assert_invalid(source: Type, destination: Type, kind: CastKind) {
        assert!(matches!(
            verify_cast(source, destination, kind),
            Err(VerifyError::InvalidCast(_, actual, _, _)) if actual == kind
        ));
    }

    #[test]
    fn validates_float_cast_widths() {
        assert_invalid(Type::Float32, Type::Float32, CastKind::FTrunc);
        assert_invalid(Type::Float32, Type::Float32, CastKind::FPromote);
        assert!(verify_cast(Type::Float32, Type::Float64, CastKind::FPromote).is_ok());
        assert!(verify_cast(Type::Float64, Type::Float32, CastKind::FTrunc).is_ok());
        assert_invalid(Type::Float32, Type::Float64, CastKind::FTrunc);
        assert_invalid(Type::Float64, Type::Float32, CastKind::FPromote);
    }

    #[test]
    fn validates_integer_extension_and_truncation_widths() {
        assert!(verify_cast(Type::Int8, Type::Int32, CastKind::Zext).is_ok());
        assert!(verify_cast(Type::Int16, Type::Int64, CastKind::Sext).is_ok());
        assert!(verify_cast(Type::Int64, Type::Int16, CastKind::Trunc).is_ok());

        assert_invalid(Type::Int32, Type::Int32, CastKind::Zext);
        assert_invalid(Type::Int64, Type::Int32, CastKind::Zext);
        assert_invalid(Type::Int32, Type::Int32, CastKind::Sext);
        assert_invalid(Type::Int64, Type::Int32, CastKind::Sext);
        assert_invalid(Type::Int32, Type::Int32, CastKind::Trunc);
        assert_invalid(Type::Int32, Type::Int64, CastKind::Trunc);
    }

    #[test]
    fn validates_bitcast_and_numeric_conversion_categories() {
        assert!(verify_cast(Type::Int32, Type::Float32, CastKind::Bitcast).is_ok());
        assert!(verify_cast(Type::Float32, Type::Int32, CastKind::Bitcast).is_ok());
        assert_invalid(Type::Int32, Type::Int32, CastKind::Bitcast);
        assert_invalid(Type::Int32, Type::Int64, CastKind::Bitcast);

        assert!(verify_cast(Type::Int32, Type::Float32, CastKind::SIToFP).is_ok());
        assert!(verify_cast(Type::Int64, Type::Float64, CastKind::UIToFP).is_ok());
        assert_invalid(Type::Float32, Type::Float64, CastKind::SIToFP);

        assert!(verify_cast(Type::Float32, Type::Int32, CastKind::FPToSI).is_ok());
        assert!(verify_cast(Type::Float64, Type::Int64, CastKind::FPToUI).is_ok());
        assert_invalid(Type::Float32, Type::Float64, CastKind::FPToSI);
        assert_invalid(Type::Int32, Type::Int64, CastKind::FPToSI);
    }

    #[test]
    fn validates_pointer_cast_categories() {
        assert!(verify_cast(Type::Int64, Type::Pointer, CastKind::IntToPtr).is_ok());
        assert!(verify_cast(Type::Pointer, Type::Int64, CastKind::PtrToInt).is_ok());
        assert_invalid(Type::Pointer, Type::Pointer, CastKind::Bitcast);
        assert_invalid(Type::Float32, Type::Pointer, CastKind::IntToPtr);
        assert_invalid(Type::Pointer, Type::Float32, CastKind::PtrToInt);
    }
}
