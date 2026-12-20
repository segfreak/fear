use crate::*;

pub(crate) fn integer_width(ty: Type) -> Option<u32> {
    match ty {
        Type::Int1 => Some(1),
        Type::Int8 => Some(8),
        Type::Int16 => Some(16),
        Type::Int32 => Some(32),
        Type::Int64 => Some(64),
        _ => None,
    }
}

pub(crate) fn width_mask(ty: Type) -> Option<u64> {
    let width = integer_width(ty)?;
    Some(if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    })
}

pub(crate) fn normalized_int(value: i64, ty: Type) -> Option<i64> {
    let width = integer_width(ty)?;
    let mask = width_mask(ty)?;
    let bits = value as u64 & mask;
    if width == 64 {
        Some(bits as i64)
    } else if bits & (1u64 << (width - 1)) != 0 {
        Some((bits | !mask) as i64)
    } else {
        Some(bits as i64)
    }
}

pub(crate) fn materialized_int(value: i64, ty: Type) -> Option<i64> {
    let bits = value as u64 & width_mask(ty)?;
    if ty == Type::Int1 {
        Some(bits as i64)
    } else {
        normalized_int(value, ty)
    }
}

pub(crate) fn int_bits(func: &FunctionDef, value: ValueId) -> Option<u64> {
    let ty = func.type_of(value);
    Some(func.int_const(value)? as u64 & width_mask(ty)?)
}

pub(crate) fn int_const(func: &FunctionDef, value: ValueId) -> Option<i64> {
    normalized_int(func.int_const(value)?, func.type_of(value))
}

pub(crate) fn from_bits(bits: u64, ty: Type) -> Option<i64> {
    normalized_int((bits & width_mask(ty)?) as i64, ty)
}

pub(crate) fn wrapping_add(a: i64, b: i64, ty: Type) -> Option<i64> {
    from_bits((a as u64).wrapping_add(b as u64), ty)
}

pub(crate) fn wrapping_sub(a: i64, b: i64, ty: Type) -> Option<i64> {
    from_bits((a as u64).wrapping_sub(b as u64), ty)
}

pub(crate) fn wrapping_mul(a: i64, b: i64, ty: Type) -> Option<i64> {
    from_bits((a as u64).wrapping_mul(b as u64), ty)
}

pub(crate) fn fold_integer_inst(func: &FunctionDef, inst: &Inst) -> Option<i64> {
    let result_ty = inst.result.map(|result| func.type_of(result))?;
    let operand_ty = inst.operands.first().map(|&value| func.type_of(value))?;
    let lhs = inst
        .operands
        .first()
        .and_then(|&value| int_const(func, value));
    let rhs = inst
        .operands
        .get(1)
        .and_then(|&value| int_const(func, value));
    let signed_min = || {
        let width = integer_width(operand_ty)?;
        Some(if width == 64 {
            i64::MIN
        } else {
            -(1i64 << (width - 1))
        })
    };

    let folded = match (&inst.kind, lhs, rhs) {
        (InstKind::Add, Some(a), Some(b)) => wrapping_add(a, b, operand_ty),
        (InstKind::Sub, Some(a), Some(b)) => wrapping_sub(a, b, operand_ty),
        (InstKind::Mul, Some(a), Some(b)) => wrapping_mul(a, b, operand_ty),
        (InstKind::Div { signed: true }, Some(a), Some(b))
            if b != 0 && !(Some(a) == signed_min() && b == -1) =>
        {
            a.checked_div(b)
                .and_then(|value| normalized_int(value, operand_ty))
        }
        (InstKind::Div { signed: false }, Some(_), Some(b)) if b != 0 => {
            let ty = operand_ty;
            from_bits(
                int_bits(func, inst.operands[0])? / int_bits(func, inst.operands[1])?,
                ty,
            )
        }
        (InstKind::Rem { signed: true }, Some(a), Some(b))
            if b != 0 && !(Some(a) == signed_min() && b == -1) =>
        {
            a.checked_rem(b)
                .and_then(|value| normalized_int(value, operand_ty))
        }
        (InstKind::Rem { signed: false }, Some(_), Some(b)) if b != 0 => {
            let ty = operand_ty;
            from_bits(
                int_bits(func, inst.operands[0])? % int_bits(func, inst.operands[1])?,
                ty,
            )
        }
        (InstKind::Neg, Some(value), _) => wrapping_sub(0, value, operand_ty),
        (InstKind::Not, Some(_), _) => from_bits(!int_bits(func, inst.operands[0])?, operand_ty),
        (InstKind::And, Some(a), Some(b)) => from_bits((a as u64) & (b as u64), operand_ty),
        (InstKind::Or, Some(a), Some(b)) => from_bits((a as u64) | (b as u64), operand_ty),
        (InstKind::Xor, Some(a), Some(b)) => from_bits((a as u64) ^ (b as u64), operand_ty),
        (InstKind::LShl | InstKind::LShr | InstKind::AShr, Some(value), Some(amount)) => {
            let width = integer_width(operand_ty)?;
            if amount < 0 {
                None
            } else if amount >= width as i64 {
                if inst.kind == InstKind::AShr {
                    Some(if value < 0 { -1 } else { 0 })
                } else {
                    None
                }
            } else {
                let amount = amount as u32;
                match inst.kind {
                    InstKind::LShl => {
                        from_bits(int_bits(func, inst.operands[0])? << amount, operand_ty)
                    }
                    InstKind::LShr => {
                        from_bits(int_bits(func, inst.operands[0])? >> amount, operand_ty)
                    }
                    InstKind::AShr => normalized_int(value >> amount, operand_ty),
                    _ => unreachable!(),
                }
            }
        }
        (InstKind::Cmp(cmp), Some(a), Some(b)) => {
            let (a, b) = if matches!(cmp, IntCmp::ULt | IntCmp::ULe | IntCmp::UGt | IntCmp::UGe) {
                (
                    int_bits(func, inst.operands[0])? as i64,
                    int_bits(func, inst.operands[1])? as i64,
                )
            } else {
                (a, b)
            };
            Some(super::constfold::eval_int_cmp(*cmp, a, b) as i64)
        }
        _ => None,
    }?;

    materialized_int(folded, result_ty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_i8_addition_with_modular_width() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let lhs = func.make_int_const(block, Type::Int8, 120);
        let rhs = func.make_int_const(block, Type::Int8, 20);
        let result = func.make_int_add(block, Type::Int8, lhs, rhs);
        let inst = func.inst(func.value_def(result).unwrap()).unwrap();

        assert_eq!(fold_integer_inst(&func, inst), Some(-116));
    }

    #[test]
    fn folds_i64_addition_without_host_overflow() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let lhs = func.make_int_const(block, Type::Int64, i64::MAX);
        let rhs = func.make_int_const(block, Type::Int64, 1);
        let result = func.make_int_add(block, Type::Int64, lhs, rhs);
        let inst = func.inst(func.value_def(result).unwrap()).unwrap();

        assert_eq!(fold_integer_inst(&func, inst), Some(i64::MIN));
    }

    #[test]
    fn folds_true_comparisons_to_canonical_i1_storage() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let one = func.make_int_const(block, Type::Int1, 1);
        let result = func.make_int_cmp(block, IntCmp::Eq, one, one);
        let inst = func.inst(func.value_def(result).unwrap()).unwrap();

        assert_eq!(fold_integer_inst(&func, inst), Some(1));
    }

    #[test]
    fn does_not_fold_invalid_division_or_shift_amounts() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let lhs = func.make_int_const(block, Type::Int8, i8::MIN as i64);
        let minus_one = func.make_int_const(block, Type::Int8, -1);
        let quotient = func.make_int_div(block, true, Type::Int8, lhs, minus_one);
        let division = func.inst(func.value_def(quotient).unwrap()).unwrap();
        assert_eq!(fold_integer_inst(&func, division), None);

        let remainder = func.make_int_rem(block, true, Type::Int8, lhs, minus_one);
        let remainder_inst = func.inst(func.value_def(remainder).unwrap()).unwrap();
        assert_eq!(fold_integer_inst(&func, remainder_inst), None);

        let zero = func.make_int_const(block, Type::Int8, 0);
        let divide_by_zero = func.make_int_div(block, false, Type::Int8, lhs, zero);
        let zero_division_inst = func.inst(func.value_def(divide_by_zero).unwrap()).unwrap();
        assert_eq!(fold_integer_inst(&func, zero_division_inst), None);

        let amount = func.make_int_const(block, Type::Int8, 8);
        let shift = func.make_lshl(block, Type::Int8, lhs, amount);
        let shift_inst = func.inst(func.value_def(shift).unwrap()).unwrap();
        assert_eq!(fold_integer_inst(&func, shift_inst), None);
    }
}
