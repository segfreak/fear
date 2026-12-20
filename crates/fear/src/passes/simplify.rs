use crate::passes::constfold::eval_int_cmp;
use crate::*;
use std::collections::{HashSet, VecDeque};
use target_lexicon::Triple;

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

fn width_mask(ty: Type) -> Option<u64> {
    let width = integer_width(ty)?;
    Some(if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    })
}

fn normalized_int(value: i64, ty: Type) -> Option<i64> {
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

fn int_bits(func: &FunctionDef, value: ValueId) -> Option<u64> {
    let ty = func.type_of(value);
    Some(func.int_const(value)? as u64 & width_mask(ty)?)
}

fn int_const(func: &FunctionDef, value: ValueId) -> Option<i64> {
    normalized_int(func.int_const(value)?, func.type_of(value))
}

fn is_zero(func: &FunctionDef, value: ValueId) -> bool {
    int_const(func, value) == Some(0)
}

fn is_one(func: &FunctionDef, value: ValueId) -> bool {
    int_const(func, value) == Some(1)
}

fn is_all_ones(func: &FunctionDef, value: ValueId) -> bool {
    int_bits(func, value)
        .zip(width_mask(func.type_of(value)))
        .is_some_and(|(bits, mask)| bits == mask)
}

fn from_bits(bits: u64, ty: Type) -> Option<i64> {
    normalized_int((bits & width_mask(ty)?) as i64, ty)
}

fn wrapping_add(a: i64, b: i64, ty: Type) -> Option<i64> {
    from_bits((a as u64).wrapping_add(b as u64), ty)
}

fn wrapping_sub(a: i64, b: i64, ty: Type) -> Option<i64> {
    from_bits((a as u64).wrapping_sub(b as u64), ty)
}

fn wrapping_mul(a: i64, b: i64, ty: Type) -> Option<i64> {
    from_bits((a as u64).wrapping_mul(b as u64), ty)
}

fn make_int_const_before(func: &mut FunctionDef, before: InstId, ty: Type, value: i64) -> ValueId {
    let block = func
        .inst(before)
        .expect("anchor instruction must exist")
        .parent;
    let value = func.make_int_const(block, ty, normalized_int(value, ty).unwrap_or(value));
    let constant = func
        .value_def(value)
        .expect("integer constant must have a definition");
    func.move_inst_before(constant, block, before);
    value
}

fn replace(func: &mut FunctionDef, inst: &Inst, id: InstId, value: ValueId) -> bool {
    let Some(result) = inst.result else {
        return false;
    };
    if func.replace_all_uses(result, value).is_err() {
        return false;
    }
    func.erase_instruction(id)
        .expect("replaced instruction must be erasable");
    true
}

fn rewrite_inst(
    func: &mut FunctionDef,
    id: InstId,
    inst: &Inst,
    kind: InstKind,
    operands: Vec<ValueId>,
) -> bool {
    func.replace_inst(id, Inst::new(kind, &operands, inst.parent, inst.result))
}

fn canonicalize_commutative(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    if !matches!(
        inst.kind,
        InstKind::Add | InstKind::Mul | InstKind::And | InstKind::Or | InstKind::Xor
    ) {
        return false;
    }
    let [lhs, rhs] = inst.operands.as_slice() else {
        return false;
    };
    let lhs_const = func.int_const(*lhs).is_some();
    let rhs_const = func.int_const(*rhs).is_some();
    let should_swap = (lhs_const && !rhs_const) || (!lhs_const && !rhs_const && lhs > rhs);
    if !should_swap {
        return false;
    }
    rewrite_inst(func, id, inst, inst.kind.clone(), vec![*rhs, *lhs])
}

fn binary_operands(inst: &Inst) -> Option<(ValueId, ValueId)> {
    Some((*inst.operands.first()?, *inst.operands.get(1)?))
}

fn nested_offset(func: &FunctionDef, value: ValueId) -> Option<(ValueId, i64, bool)> {
    let def = func.value_def(value)?;
    let inst = func.inst(def)?;
    let (lhs, rhs) = binary_operands(inst)?;
    match inst.kind {
        InstKind::Add => match (int_const(func, lhs), int_const(func, rhs)) {
            (Some(c), None) => Some((rhs, c, true)),
            (None, Some(c)) => Some((lhs, c, true)),
            _ => None,
        },
        InstKind::Sub => int_const(func, rhs).map(|c| (lhs, c, false)),
        _ => None,
    }
}

fn combine_nested_add_sub(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    let ty = func.type_of(inst.result.unwrap());
    let outer_is_sub = matches!(inst.kind, InstKind::Sub);
    let (nested, outer_constant) = if outer_is_sub {
        let Some((lhs, rhs)) = binary_operands(inst) else {
            return false;
        };
        let Some(constant) = int_const(func, rhs) else {
            return false;
        };
        (lhs, constant)
    } else {
        let Some((lhs, rhs)) = binary_operands(inst) else {
            return false;
        };
        if nested_offset(func, lhs).is_some() {
            let Some(constant) = int_const(func, rhs) else {
                return false;
            };
            (lhs, constant)
        } else if nested_offset(func, rhs).is_some() {
            let Some(constant) = int_const(func, lhs) else {
                return false;
            };
            (rhs, constant)
        } else {
            return false;
        }
    };
    let Some((base, inner_constant, inner_is_add)) = nested_offset(func, nested) else {
        return false;
    };
    let combined = match (inner_is_add, outer_is_sub) {
        (true, false) => wrapping_add(inner_constant, outer_constant, ty),
        (false, false) => wrapping_sub(outer_constant, inner_constant, ty),
        (true, true) => wrapping_sub(inner_constant, outer_constant, ty),
        (false, true) => wrapping_sub(
            0,
            wrapping_add(inner_constant, outer_constant, ty).unwrap(),
            ty,
        ),
    };
    let Some(combined) = combined else {
        return false;
    };
    let constant = make_int_const_before(func, id, ty, combined);
    rewrite_inst(func, id, inst, InstKind::Add, vec![base, constant])
}

fn combine_nested_mul(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    let Some((lhs, rhs)) = binary_operands(inst) else {
        return false;
    };
    let Some(outer_constant) = int_const(func, rhs) else {
        return false;
    };
    let Some(inner_id) = func.value_def(lhs) else {
        return false;
    };
    let Some(inner) = func.inst(inner_id) else {
        return false;
    };
    if !matches!(inner.kind, InstKind::Mul) {
        return false;
    }
    let Some((inner_lhs, inner_rhs)) = binary_operands(inner) else {
        return false;
    };
    let (base, inner_constant) = match (int_const(func, inner_lhs), int_const(func, inner_rhs)) {
        (Some(c), None) => (inner_rhs, c),
        (None, Some(c)) => (inner_lhs, c),
        _ => return false,
    };
    let ty = func.type_of(inst.result.unwrap());
    let Some(combined) = wrapping_mul(inner_constant, outer_constant, ty) else {
        return false;
    };
    let constant = make_int_const_before(func, id, ty, combined);
    rewrite_inst(func, id, inst, InstKind::Mul, vec![base, constant])
}

fn combine_nested_bitwise(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    let Some((lhs, rhs)) = binary_operands(inst) else {
        return false;
    };
    let Some(outer_constant) = int_bits(func, rhs) else {
        return false;
    };
    let Some(inner_id) = func.value_def(lhs) else {
        return false;
    };
    let Some(inner) = func.inst(inner_id) else {
        return false;
    };
    if inner.kind != inst.kind {
        return false;
    }
    let Some((inner_lhs, inner_rhs)) = binary_operands(inner) else {
        return false;
    };
    let Some(inner_constant) = int_bits(func, inner_rhs) else {
        return false;
    };
    let ty = func.type_of(inst.result.unwrap());
    let combined = match inst.kind {
        InstKind::And => inner_constant & outer_constant,
        InstKind::Or => inner_constant | outer_constant,
        InstKind::Xor => inner_constant ^ outer_constant,
        _ => return false,
    };
    let Some(combined) = from_bits(combined, ty) else {
        return false;
    };
    let constant = make_int_const_before(func, id, ty, combined);
    rewrite_inst(func, id, inst, inst.kind.clone(), vec![inner_lhs, constant])
}

fn fold_integer_constants(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    let result_ty = inst.result.map(|result| func.type_of(result));
    let operand_ty = inst.operands.first().map(|&value| func.type_of(value));
    let lhs = inst
        .operands
        .first()
        .and_then(|&value| int_const(func, value));
    let rhs = inst
        .operands
        .get(1)
        .and_then(|&value| int_const(func, value));
    let folded = (|| -> Option<i64> {
        match (&inst.kind, lhs, rhs) {
            (InstKind::Add, Some(a), Some(b)) => wrapping_add(a, b, operand_ty?),
            (InstKind::Sub, Some(a), Some(b)) => wrapping_sub(a, b, operand_ty?),
            (InstKind::Mul, Some(a), Some(b)) => wrapping_mul(a, b, operand_ty?),
            (InstKind::Div { signed: true }, Some(a), Some(b)) if b != 0 => {
                let width = integer_width(operand_ty?)?;
                let min = if width == 64 {
                    i64::MIN
                } else {
                    -(1i64 << (width - 1))
                };
                a.checked_div(b).filter(|_| !(a == min && b == -1))
            }
            (InstKind::Div { signed: false }, Some(_), Some(b)) if b != 0 => {
                let ty = operand_ty?;
                from_bits(
                    int_bits(func, inst.operands[0])? / int_bits(func, inst.operands[1])?,
                    ty,
                )
            }
            (InstKind::Rem { signed: true }, Some(a), Some(b)) if b != 0 => {
                let width = integer_width(operand_ty?)?;
                let min = if width == 64 {
                    i64::MIN
                } else {
                    -(1i64 << (width - 1))
                };
                a.checked_rem(b).filter(|_| !(a == min && b == -1))
            }
            (InstKind::Rem { signed: false }, Some(_), Some(b)) if b != 0 => {
                let ty = operand_ty?;
                from_bits(
                    int_bits(func, inst.operands[0])? % int_bits(func, inst.operands[1])?,
                    ty,
                )
            }
            (InstKind::Neg, Some(value), _) => wrapping_sub(0, value, operand_ty?),
            (InstKind::Not, Some(_), _) => {
                from_bits(!int_bits(func, inst.operands[0])?, operand_ty?)
            }
            (InstKind::And, Some(a), Some(b)) => from_bits((a as u64) & (b as u64), operand_ty?),
            (InstKind::Or, Some(a), Some(b)) => from_bits((a as u64) | (b as u64), operand_ty?),
            (InstKind::Xor, Some(a), Some(b)) => from_bits((a as u64) ^ (b as u64), operand_ty?),
            (InstKind::LShl | InstKind::LShr | InstKind::AShr, Some(value), Some(amount)) => {
                let ty = operand_ty?;
                let width = integer_width(ty)?;
                if amount < 0 || amount >= width as i64 {
                    return None;
                }
                let amount = amount as u32;
                match &inst.kind {
                    InstKind::LShl => from_bits(int_bits(func, inst.operands[0])? << amount, ty),
                    InstKind::LShr => from_bits(int_bits(func, inst.operands[0])? >> amount, ty),
                    InstKind::AShr => normalized_int(value >> amount, ty),
                    _ => unreachable!(),
                }
            }
            (InstKind::Cmp(cmp), Some(a), Some(b)) => {
                let (a, b) = if matches!(cmp, IntCmp::ULt | IntCmp::ULe | IntCmp::UGt | IntCmp::UGe)
                {
                    (
                        int_bits(func, inst.operands[0])? as i64,
                        int_bits(func, inst.operands[1])? as i64,
                    )
                } else {
                    (a, b)
                };
                Some(eval_int_cmp(*cmp, a, b) as i64)
            }
            _ => None,
        }
    })();
    let Some(folded) = folded else { return false };
    let Some(result_ty) = result_ty else {
        return false;
    };
    let Some(folded) = normalized_int(folded, result_ty) else {
        return false;
    };
    rewrite_inst(func, id, inst, InstKind::IConst(folded), Vec::new())
}

fn simplify_shift(func: &mut FunctionDef, id: InstId, inst: &Inst) -> Option<bool> {
    let (lhs, rhs) = binary_operands(inst)?;
    let amount = int_const(func, rhs)?;
    if amount == 0 {
        return Some(replace(func, inst, id, lhs));
    }
    if amount < 0 {
        return None;
    }
    let width = integer_width(func.type_of(lhs))?;
    let inner_id = func.value_def(lhs)?;
    let inner = func.inst(inner_id)?.clone();
    let (inner_lhs, inner_rhs) = binary_operands(&inner)?;
    let inner_amount = int_const(func, inner_rhs)?;
    if inner_amount < 0 {
        return None;
    }

    if inner.kind == inst.kind {
        let combined = inner_amount.checked_add(amount)?;
        if combined < width as i64 {
            let shift = make_int_const_before(func, id, func.type_of(lhs), combined);
            return Some(rewrite_inst(
                func,
                id,
                inst,
                inst.kind.clone(),
                vec![inner_lhs, shift],
            ));
        }
    }

    let shift_pair = matches!(
        (inner.kind.clone(), inst.kind.clone()),
        (InstKind::LShl, InstKind::LShr) | (InstKind::LShr, InstKind::LShl)
    );
    if shift_pair && inner_amount == amount && amount < width as i64 {
        let ty = func.type_of(lhs);
        let low_mask = (1u64 << (width - amount as u32)) - 1;
        let mask = if inner.kind == InstKind::LShl {
            low_mask
        } else {
            width_mask(ty)? ^ ((1u64 << amount as u32) - 1)
        };
        let mask = from_bits(mask, ty)?;
        let mask_value = make_int_const_before(func, id, ty, mask);
        return Some(rewrite_inst(
            func,
            id,
            inst,
            InstKind::And,
            vec![inner_lhs, mask_value],
        ));
    }
    None
}

fn simplify_compare(func: &mut FunctionDef, id: InstId, inst: &Inst, cmp: IntCmp) -> Option<bool> {
    let (lhs, rhs) = binary_operands(inst)?;
    if lhs == rhs {
        let value = match cmp {
            IntCmp::Eq | IntCmp::Le | IntCmp::Ge | IntCmp::ULe | IntCmp::UGe => 1,
            IntCmp::Ne | IntCmp::Lt | IntCmp::Gt | IntCmp::ULt | IntCmp::UGt => 0,
        };
        let constant = make_int_const_before(func, id, Type::Int1, value);
        return Some(replace(func, inst, id, constant));
    }

    if !matches!(cmp, IntCmp::Eq | IntCmp::Ne) {
        return None;
    }
    let ty = func.type_of(lhs);
    for (expression, other) in [(lhs, rhs), (rhs, lhs)] {
        let Some(other_constant) = int_const(func, other) else {
            continue;
        };
        let Some((base, expression_constant, expression_is_add)) = nested_offset(func, expression)
        else {
            continue;
        };
        let combined = if expression_is_add {
            wrapping_sub(other_constant, expression_constant, ty)?
        } else {
            wrapping_add(other_constant, expression_constant, ty)?
        };
        let constant = make_int_const_before(func, id, ty, combined);
        return Some(rewrite_inst(
            func,
            id,
            inst,
            InstKind::Cmp(cmp),
            vec![base, constant],
        ));
    }
    None
}

pub fn try_simplify(func: &mut FunctionDef, id: InstId) -> bool {
    let Some(inst) = func.inst(id).cloned() else {
        return false;
    };
    if fold_integer_constants(func, id, &inst) {
        return true;
    }
    if canonicalize_commutative(func, id, &inst) {
        return true;
    }

    match inst.kind {
        InstKind::Add => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, lhs) {
                return replace(func, &inst, id, rhs);
            }
            if is_zero(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if lhs == rhs {
                let two = make_int_const_before(func, id, func.type_of(lhs), 2);
                return rewrite_inst(func, id, &inst, InstKind::Mul, vec![lhs, two]);
            }
            let lhs_def = func.value_def(lhs).and_then(|def| func.inst(def));
            let rhs_def = func.value_def(rhs).and_then(|def| func.inst(def));
            if lhs_def
                .is_some_and(|def| def.kind == InstKind::Neg && def.operands.first() == Some(&rhs))
                || rhs_def.is_some_and(|def| {
                    def.kind == InstKind::Neg && def.operands.first() == Some(&lhs)
                })
            {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            combine_nested_add_sub(func, id, &inst)
        }
        InstKind::Sub => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if lhs == rhs {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if is_zero(func, lhs) {
                return rewrite_inst(func, id, &inst, InstKind::Neg, vec![rhs]);
            }
            combine_nested_add_sub(func, id, &inst)
        }
        InstKind::Mul => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, lhs) || is_zero(func, rhs) {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if is_one(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if is_one(func, lhs) {
                return replace(func, &inst, id, rhs);
            }
            if is_all_ones(func, rhs) {
                return rewrite_inst(func, id, &inst, InstKind::Neg, vec![lhs]);
            }
            let Some(constant) = int_bits(func, rhs) else {
                return false;
            };
            if constant.is_power_of_two() {
                let shift = make_int_const_before(
                    func,
                    id,
                    func.type_of(lhs),
                    constant.trailing_zeros() as i64,
                );
                return rewrite_inst(func, id, &inst, InstKind::LShl, vec![lhs, shift]);
            }
            combine_nested_mul(func, id, &inst)
        }
        InstKind::Div { signed } => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_one(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if !signed {
                if let Some(constant) = int_bits(func, rhs).filter(|bits| bits.is_power_of_two()) {
                    let shift = make_int_const_before(
                        func,
                        id,
                        func.type_of(lhs),
                        constant.trailing_zeros() as i64,
                    );
                    return rewrite_inst(func, id, &inst, InstKind::LShr, vec![lhs, shift]);
                }
            }
            false
        }
        InstKind::Rem { signed } => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_one(func, rhs) {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if !signed {
                if let Some(divisor) = int_bits(func, rhs).filter(|bits| bits.is_power_of_two()) {
                    let ty = func.type_of(lhs);
                    let mask = from_bits(divisor - 1, ty).unwrap();
                    let mask_value = make_int_const_before(func, id, ty, mask);
                    return rewrite_inst(func, id, &inst, InstKind::And, vec![lhs, mask_value]);
                }
            }
            false
        }
        InstKind::Neg => {
            let Some(value) = inst.operands.first().copied() else {
                return false;
            };
            let Some(inner_id) = func.value_def(value) else {
                return false;
            };
            let Some(inner) = func.inst(inner_id) else {
                return false;
            };
            if inner.kind == InstKind::Neg {
                return replace(func, &inst, id, inner.operands[0]);
            }
            false
        }
        InstKind::Not => {
            let Some(value) = inst.operands.first().copied() else {
                return false;
            };
            let Some(inner_id) = func.value_def(value) else {
                return false;
            };
            let Some(inner) = func.inst(inner_id) else {
                return false;
            };
            if inner.kind == InstKind::Not {
                return replace(func, &inst, id, inner.operands[0]);
            }
            false
        }
        InstKind::And => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, lhs) || is_zero(func, rhs) {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if is_all_ones(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if lhs == rhs {
                return replace(func, &inst, id, lhs);
            }
            for (value, other) in [(lhs, rhs), (rhs, lhs)] {
                if let Some(def_id) = func.value_def(value) {
                    if let Some(def) = func.inst(def_id) {
                        if def.kind == InstKind::Or && def.operands.iter().any(|&op| op == other) {
                            return replace(func, &inst, id, other);
                        }
                    }
                }
            }
            combine_nested_bitwise(func, id, &inst)
        }
        InstKind::Or => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if is_all_ones(func, rhs) {
                return replace(func, &inst, id, rhs);
            }
            if lhs == rhs {
                return replace(func, &inst, id, lhs);
            }
            for (value, other) in [(lhs, rhs), (rhs, lhs)] {
                if let Some(def_id) = func.value_def(value) {
                    if let Some(def) = func.inst(def_id) {
                        if def.kind == InstKind::And && def.operands.iter().any(|&op| op == other) {
                            return replace(func, &inst, id, other);
                        }
                    }
                }
            }
            combine_nested_bitwise(func, id, &inst)
        }
        InstKind::Xor => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if lhs == rhs {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if is_all_ones(func, rhs) {
                return rewrite_inst(func, id, &inst, InstKind::Not, vec![lhs]);
            }
            combine_nested_bitwise(func, id, &inst)
        }
        InstKind::LShl | InstKind::LShr | InstKind::AShr => {
            simplify_shift(func, id, &inst).unwrap_or(false)
        }
        InstKind::Cmp(cmp) => simplify_compare(func, id, &inst, cmp).unwrap_or(false),
        InstKind::Select => {
            let [condition, then_value, else_value] = inst.operands.as_slice() else {
                return false;
            };
            if then_value == else_value {
                return replace(func, &inst, id, *then_value);
            }
            match int_const(func, *condition) {
                Some(0) => replace(func, &inst, id, *else_value),
                Some(1) => replace(func, &inst, id, *then_value),
                _ => false,
            }
        }
        InstKind::Cast(CastKind::Trunc) => {
            let Some(value) = inst.operands.first().copied() else {
                return false;
            };
            let Some(inner_id) = func.value_def(value) else {
                return false;
            };
            let Some(inner) = func.inst(inner_id) else {
                return false;
            };
            if matches!(inner.kind, InstKind::Cast(CastKind::Zext | CastKind::Sext))
                && inner.operands.first().is_some_and(|&source| {
                    func.type_of(source) == func.type_of(inst.result.unwrap())
                })
            {
                return replace(func, &inst, id, inner.operands[0]);
            }
            false
        }
        _ => false,
    }
}

fn is_trivially_dead(kind: &InstKind) -> bool {
    matches!(
        kind,
        InstKind::IConst(_)
            | InstKind::FConst(_)
            | InstKind::Undef
            | InstKind::Add
            | InstKind::Sub
            | InstKind::Mul
            | InstKind::Div { .. }
            | InstKind::Rem { .. }
            | InstKind::Neg
            | InstKind::FAdd
            | InstKind::FSub
            | InstKind::FMul
            | InstKind::FDiv
            | InstKind::FRem
            | InstKind::FNeg
            | InstKind::Not
            | InstKind::And
            | InstKind::Or
            | InstKind::Xor
            | InstKind::LShl
            | InstKind::LShr
            | InstKind::AShr
            | InstKind::Cmp(_)
            | InstKind::FCmp(_)
            | InstKind::Cast(_)
            | InstKind::Select
    )
}

fn enqueue(queue: &mut VecDeque<InstId>, queued: &mut HashSet<InstId>, id: InstId) {
    if queued.insert(id) {
        queue.push_back(id);
    }
}

fn enqueue_value_related(
    func: &FunctionDef,
    value: ValueId,
    queue: &mut VecDeque<InstId>,
    queued: &mut HashSet<InstId>,
) {
    if let Some(def) = func.value_def(value) {
        enqueue(queue, queued, def);
    }
    for user in func.users_iter(value) {
        enqueue(queue, queued, user);
    }
}

fn delete_dead_chain(
    func: &mut FunctionDef,
    values: impl IntoIterator<Item = ValueId>,
    queue: &mut VecDeque<InstId>,
    queued: &mut HashSet<InstId>,
) -> bool {
    let mut pending: Vec<_> = values.into_iter().collect();
    let mut changed = false;
    while let Some(value) = pending.pop() {
        if !func.uses(value).is_empty() {
            continue;
        }
        let Some(def_id) = func.value_def(value) else {
            continue;
        };
        let Some(inst) = func.inst(def_id).cloned() else {
            continue;
        };
        if !is_trivially_dead(&inst.kind) || inst.kind.is_terminator() {
            continue;
        }
        for &operand in &inst.operands {
            enqueue_value_related(func, operand, queue, queued);
            pending.push(operand);
        }
        if func.erase_instruction(def_id).is_ok() {
            changed = true;
        }
    }
    changed
}

fn simplify_function(func: &mut FunctionDef) -> bool {
    let mut initial = func.inst_ids();
    initial.sort_unstable();
    let mut queue = VecDeque::from(initial);
    let mut queued: HashSet<_> = queue.iter().copied().collect();
    let mut changed = false;

    while let Some(id) = queue.pop_front() {
        queued.remove(&id);
        let Some(before) = func.inst(id).cloned() else {
            continue;
        };
        let result_users = before
            .result
            .map(|result| func.users_iter(result).collect::<Vec<_>>())
            .unwrap_or_default();
        let old_operands = before.operands.clone();
        if !try_simplify(func, id) {
            continue;
        }
        changed = true;

        for user in result_users {
            enqueue(&mut queue, &mut queued, user);
        }
        for operand in old_operands.iter().copied() {
            enqueue_value_related(func, operand, &mut queue, &mut queued);
        }
        if let Some(after) = func.inst(id) {
            for operand in after.operands.iter().copied() {
                enqueue_value_related(func, operand, &mut queue, &mut queued);
            }
            enqueue(&mut queue, &mut queued, id);
        }
        changed |= delete_dead_chain(func, old_operands, &mut queue, &mut queued);
    }

    changed
}

pub fn simplify(m: &mut Module, f: FuncId, _triple: &Triple) -> bool {
    let Some(func) = m
        .function_mut(f)
        .and_then(|function| function.definition_mut())
    else {
        return false;
    };
    simplify_function(func)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_use_def_consistent(func: &FunctionDef) {
        for (&inst_id, inst) in func.insts() {
            for (index, &operand) in inst.operands.iter().enumerate() {
                assert!(
                    func.uses(operand).iter().any(|usage| {
                        usage.inst() == inst_id && usage.index() as usize == index
                    })
                );
            }
        }
        for (&value, data) in func.values() {
            for usage in data.uses() {
                assert_eq!(
                    func.inst(usage.inst()).unwrap().operands[usage.index() as usize],
                    value
                );
            }
        }
    }

    #[test]
    fn combines_nested_adds_and_removes_dead_intermediate() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int32);
        let three = func.make_int_const(block, Type::Int32, 3);
        let four = func.make_int_const(block, Type::Int32, 4);
        let inner = func.make_int_add(block, Type::Int32, input, three);
        let result = func.make_int_add(block, Type::Int32, inner, four);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Add);
        assert_eq!(result_inst.operands[0], input);
        assert_eq!(int_const(&func, result_inst.operands[1]), Some(7));
        assert!(func.value(inner).is_none());
        assert_use_def_consistent(&func);
    }

    #[test]
    fn reduces_unsigned_remainder_by_power_of_two() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int32);
        let divisor = func.make_int_const(block, Type::Int32, 8);
        let result = func.make_int_rem(block, false, Type::Int32, input, divisor);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::And);
        assert_eq!(int_const(&func, result_inst.operands[1]), Some(7));
        assert_use_def_consistent(&func);
    }

    #[test]
    fn combines_constant_offsets_in_the_worklist() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int32);
        let one = func.make_int_const(block, Type::Int32, 1);
        let two = func.make_int_const(block, Type::Int32, 2);
        let plus_one = func.make_int_add(block, Type::Int32, input, one);
        let result = func.make_int_add(block, Type::Int32, plus_one, two);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Add);
        assert_eq!(result_inst.operands[0], input);
        assert_eq!(int_const(&func, result_inst.operands[1]), Some(3));
        assert_use_def_consistent(&func);
    }

    #[test]
    fn folds_constant_integer_instruction() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let five = func.make_int_const(block, Type::Int32, 5);
        let seven = func.make_int_const(block, Type::Int32, 7);
        let result = func.make_int_mul(block, Type::Int32, five, seven);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        assert_eq!(int_const(&func, result), Some(35));
        assert_use_def_consistent(&func);
    }

    #[test]
    fn folds_identical_integer_comparison() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int64);
        let result = func.make_int_cmp(block, IntCmp::Lt, input, input);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let returned = func.block(block).unwrap().terminator().unwrap();
        let ret = func.inst(returned).unwrap();
        assert_eq!(int_const(&func, ret.operands[0]), Some(0));
        assert_use_def_consistent(&func);
    }
}
