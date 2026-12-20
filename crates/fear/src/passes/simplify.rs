use super::int::{
    fold_integer_inst, from_bits, int_bits, int_const, integer_width, materialized_int, width_mask,
    wrapping_add, wrapping_mul, wrapping_sub,
};
use crate::*;
use std::collections::{HashSet, VecDeque};
use target_lexicon::Triple;

fn is_zero(func: &FunctionDef, value: ValueId) -> bool {
    int_const(func, value) == Some(0)
}

fn is_one(func: &FunctionDef, value: ValueId) -> bool {
    int_const(func, value) == Some(1)
}

fn is_bit_one(func: &FunctionDef, value: ValueId) -> bool {
    int_bits(func, value) == Some(1)
}

fn is_all_ones(func: &FunctionDef, value: ValueId) -> bool {
    int_bits(func, value)
        .zip(width_mask(func.type_of(value)))
        .is_some_and(|(bits, mask)| bits == mask)
}

fn make_int_const_before(func: &mut FunctionDef, before: InstId, ty: Type, value: i64) -> ValueId {
    let block = func
        .inst(before)
        .expect("anchor instruction must exist")
        .parent;
    let value = func.make_int_const(block, ty, materialized_int(value, ty).unwrap_or(value));
    let constant = func
        .value_def(value)
        .expect("integer constant must have a definition");
    func.move_inst_before(constant, block, before);
    value
}

fn make_int_add_before(
    func: &mut FunctionDef,
    before: InstId,
    ty: Type,
    lhs: ValueId,
    rhs: ValueId,
) -> ValueId {
    let block = func
        .inst(before)
        .expect("anchor instruction must exist")
        .parent;
    let value = func.make_int_add(block, ty, lhs, rhs);
    let instruction = func
        .value_def(value)
        .expect("integer addition must have a definition");
    func.move_inst_before(instruction, block, before);
    value
}

fn make_int_mul_before(
    func: &mut FunctionDef,
    before: InstId,
    ty: Type,
    lhs: ValueId,
    rhs: ValueId,
) -> ValueId {
    let block = func
        .inst(before)
        .expect("anchor instruction must exist")
        .parent;
    let value = func.make_int_mul(block, ty, lhs, rhs);
    let instruction = func
        .value_def(value)
        .expect("integer multiplication must have a definition");
    func.move_inst_before(instruction, block, before);
    value
}

fn make_bitnot_before(func: &mut FunctionDef, before: InstId, ty: Type, value: ValueId) -> ValueId {
    let block = func
        .inst(before)
        .expect("anchor instruction must exist")
        .parent;
    let result = func.make_bitnot(block, ty, value);
    let instruction = func
        .value_def(result)
        .expect("bitwise not must have a definition");
    func.move_inst_before(instruction, block, before);
    result
}

fn make_bitand_before(
    func: &mut FunctionDef,
    before: InstId,
    ty: Type,
    lhs: ValueId,
    rhs: ValueId,
) -> ValueId {
    let block = func
        .inst(before)
        .expect("anchor instruction must exist")
        .parent;
    let value = func.make_bitand(block, ty, lhs, rhs);
    let instruction = func
        .value_def(value)
        .expect("integer bitwise and must have a definition");
    func.move_inst_before(instruction, block, before);
    value
}

fn single_use(func: &FunctionDef, value: ValueId) -> bool {
    func.uses(value).len() == 1
}

fn defined_as(func: &FunctionDef, value: ValueId, kind: &InstKind) -> Option<Inst> {
    let definition = func.value_def(value)?;
    let inst = func.inst(definition)?;
    (inst.kind == *kind).then(|| inst.clone())
}

fn reassociate_add_sub(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    let Some((lhs, rhs)) = binary_operands(inst) else {
        return false;
    };
    let ty = func.type_of(inst.result.unwrap());

    if inst.kind == InstKind::Add {
        let lhs_sub = defined_as(func, lhs, &InstKind::Sub);
        let rhs_sub = defined_as(func, rhs, &InstKind::Sub);

        for (expression, other) in [(lhs, rhs), (rhs, lhs)] {
            if let Some(sub) = defined_as(func, expression, &InstKind::Sub) {
                if let [positive, negative] = sub.operands.as_slice() {
                    if other == *negative {
                        return replace(func, inst, id, *positive);
                    }
                }
            }
        }

        if let (Some(left), Some(right)) = (&lhs_sub, &rhs_sub) {
            let [left_positive, left_negative] = left.operands.as_slice() else {
                return false;
            };
            let [right_positive, right_negative] = right.operands.as_slice() else {
                return false;
            };
            if left_positive == right_negative {
                return rewrite_inst(
                    func,
                    id,
                    inst,
                    InstKind::Sub,
                    vec![*right_positive, *left_negative],
                );
            }
            if left_negative == right_positive {
                return rewrite_inst(
                    func,
                    id,
                    inst,
                    InstKind::Sub,
                    vec![*left_positive, *right_negative],
                );
            }
            if single_use(func, lhs) && single_use(func, rhs) {
                let positive = make_int_add_before(func, id, ty, *left_positive, *right_positive);
                let negative = make_int_add_before(func, id, ty, *left_negative, *right_negative);
                return rewrite_inst(func, id, inst, InstKind::Sub, vec![positive, negative]);
            }
        }

        for (expression, other, is_lhs) in [(lhs, rhs, true), (rhs, lhs, false)] {
            if let Some(sub) = defined_as(func, expression, &InstKind::Sub) {
                if !single_use(func, expression) {
                    continue;
                }
                let [first, second] = sub.operands.as_slice() else {
                    continue;
                };
                let (positive_lhs, positive_rhs, negative) = if is_lhs {
                    (*first, other, *second)
                } else {
                    (other, *first, *second)
                };
                let positive = make_int_add_before(func, id, ty, positive_lhs, positive_rhs);
                return rewrite_inst(func, id, inst, InstKind::Sub, vec![positive, negative]);
            }
        }

        for (expression, other) in [(lhs, rhs), (rhs, lhs)] {
            if let Some(neg) = defined_as(func, expression, &InstKind::Neg) {
                if !single_use(func, expression) {
                    continue;
                }
                let Some(&value) = neg.operands.first() else {
                    continue;
                };
                return rewrite_inst(func, id, inst, InstKind::Sub, vec![other, value]);
            }
        }
        return false;
    }

    if let Some(neg) = defined_as(func, rhs, &InstKind::Neg) {
        if single_use(func, rhs) {
            let Some(&value) = neg.operands.first() else {
                return false;
            };
            return rewrite_inst(func, id, inst, InstKind::Add, vec![lhs, value]);
        }
    }

    if let Some(add) = defined_as(func, lhs, &InstKind::Add) {
        if let [first, second] = add.operands.as_slice() {
            if rhs == *first {
                return replace(func, inst, id, *second);
            }
            if rhs == *second {
                return replace(func, inst, id, *first);
            }
        }
    }

    if let Some(add) = defined_as(func, rhs, &InstKind::Add) {
        if let [first, second] = add.operands.as_slice() {
            if lhs == *first {
                return rewrite_inst(func, id, inst, InstKind::Neg, vec![*second]);
            }
            if lhs == *second {
                return rewrite_inst(func, id, inst, InstKind::Neg, vec![*first]);
            }
        }
    }

    if let Some(sub) = defined_as(func, lhs, &InstKind::Sub) {
        if single_use(func, lhs) {
            let [x, y] = sub.operands.as_slice() else {
                return false;
            };
            let sum = make_int_add_before(func, id, ty, *y, rhs);
            return rewrite_inst(func, id, inst, InstKind::Sub, vec![*x, sum]);
        }
    }

    if let Some(sub) = defined_as(func, rhs, &InstKind::Sub) {
        if single_use(func, rhs) {
            let [y, z] = sub.operands.as_slice() else {
                return false;
            };
            let sum = make_int_add_before(func, id, ty, lhs, *z);
            return rewrite_inst(func, id, inst, InstKind::Sub, vec![sum, *y]);
        }
    }
    false
}

fn inverse_cmp(cmp: IntCmp) -> IntCmp {
    match cmp {
        IntCmp::Eq => IntCmp::Ne,
        IntCmp::Ne => IntCmp::Eq,
        IntCmp::Lt => IntCmp::Ge,
        IntCmp::Le => IntCmp::Gt,
        IntCmp::Gt => IntCmp::Le,
        IntCmp::Ge => IntCmp::Lt,
        IntCmp::ULt => IntCmp::UGe,
        IntCmp::ULe => IntCmp::UGt,
        IntCmp::UGt => IntCmp::ULe,
        IntCmp::UGe => IntCmp::ULt,
    }
}

fn inverse_float_cmp(cmp: FloatCmp) -> FloatCmp {
    match cmp {
        FloatCmp::Ord => FloatCmp::Uno,
        FloatCmp::Uno => FloatCmp::Ord,
        FloatCmp::OEq => FloatCmp::UNe,
        FloatCmp::ONe => FloatCmp::UEq,
        FloatCmp::OGt => FloatCmp::ULe,
        FloatCmp::OGe => FloatCmp::ULt,
        FloatCmp::OLt => FloatCmp::UGe,
        FloatCmp::OLe => FloatCmp::UGt,
        FloatCmp::UEq => FloatCmp::ONe,
        FloatCmp::UNe => FloatCmp::OEq,
        FloatCmp::UGt => FloatCmp::OLe,
        FloatCmp::UGe => FloatCmp::OLt,
        FloatCmp::ULt => FloatCmp::OGe,
        FloatCmp::ULe => FloatCmp::OGt,
    }
}

fn swapped_cmp(cmp: IntCmp) -> IntCmp {
    match cmp {
        IntCmp::Lt => IntCmp::Gt,
        IntCmp::Le => IntCmp::Ge,
        IntCmp::Gt => IntCmp::Lt,
        IntCmp::Ge => IntCmp::Le,
        IntCmp::ULt => IntCmp::UGt,
        IntCmp::ULe => IntCmp::UGe,
        IntCmp::UGt => IntCmp::ULt,
        IntCmp::UGe => IntCmp::ULe,
        cmp => cmp,
    }
}

fn complementary_comparisons(func: &FunctionDef, lhs: ValueId, rhs: ValueId) -> bool {
    let Some(left_id) = func.value_def(lhs) else {
        return false;
    };
    let Some(right_id) = func.value_def(rhs) else {
        return false;
    };
    let Some(left) = func.inst(left_id) else {
        return false;
    };
    let Some(right) = func.inst(right_id) else {
        return false;
    };
    let (InstKind::Cmp(left_cmp), InstKind::Cmp(right_cmp)) = (&left.kind, &right.kind) else {
        return false;
    };
    let Some((left_lhs, left_rhs)) = binary_operands(left) else {
        return false;
    };
    let Some((right_lhs, right_rhs)) = binary_operands(right) else {
        return false;
    };

    (*left_cmp == inverse_cmp(*right_cmp) && left_lhs == right_lhs && left_rhs == right_rhs)
        || (*left_cmp == swapped_cmp(inverse_cmp(*right_cmp))
            && left_lhs == right_rhs
            && left_rhs == right_lhs)
}

fn swapped_float_cmp(cmp: FloatCmp) -> FloatCmp {
    match cmp {
        FloatCmp::OGt => FloatCmp::OLt,
        FloatCmp::OGe => FloatCmp::OLe,
        FloatCmp::OLt => FloatCmp::OGt,
        FloatCmp::OLe => FloatCmp::OGe,
        FloatCmp::UGt => FloatCmp::ULt,
        FloatCmp::UGe => FloatCmp::ULe,
        FloatCmp::ULt => FloatCmp::UGt,
        FloatCmp::ULe => FloatCmp::UGe,
        cmp => cmp,
    }
}

fn complementary_float_comparisons(func: &FunctionDef, lhs: ValueId, rhs: ValueId) -> bool {
    let Some(left_id) = func.value_def(lhs) else {
        return false;
    };
    let Some(right_id) = func.value_def(rhs) else {
        return false;
    };
    let Some(left) = func.inst(left_id) else {
        return false;
    };
    let Some(right) = func.inst(right_id) else {
        return false;
    };
    let (InstKind::FCmp(left_cmp), InstKind::FCmp(right_cmp)) = (&left.kind, &right.kind) else {
        return false;
    };
    let Some((left_lhs, left_rhs)) = binary_operands(left) else {
        return false;
    };
    let Some((right_lhs, right_rhs)) = binary_operands(right) else {
        return false;
    };

    (*left_cmp == inverse_float_cmp(*right_cmp) && left_lhs == right_lhs && left_rhs == right_rhs)
        || (*left_cmp == swapped_float_cmp(inverse_float_cmp(*right_cmp))
            && left_lhs == right_rhs
            && left_rhs == right_lhs)
}

fn is_complement(func: &FunctionDef, lhs: ValueId, rhs: ValueId) -> bool {
    defined_as(func, lhs, &InstKind::Not).and_then(|inst| inst.operands.first().copied())
        == Some(rhs)
        || defined_as(func, rhs, &InstKind::Not).and_then(|inst| inst.operands.first().copied())
            == Some(lhs)
}

fn factor_common_multiplication(func: &mut FunctionDef, id: InstId, inst: &Inst) -> bool {
    let Some((lhs, rhs)) = binary_operands(inst) else {
        return false;
    };
    let (Some(left), Some(right)) = (
        defined_as(func, lhs, &InstKind::Mul),
        defined_as(func, rhs, &InstKind::Mul),
    ) else {
        return false;
    };
    if !single_use(func, lhs) || !single_use(func, rhs) {
        return false;
    }
    let (Some((left_a, left_b)), Some((right_a, right_b))) =
        (binary_operands(&left), binary_operands(&right))
    else {
        return false;
    };
    let (common, left_other, right_other) = if left_a == right_a {
        (left_a, left_b, right_b)
    } else if left_a == right_b {
        (left_a, left_b, right_a)
    } else if left_b == right_a {
        (left_b, left_a, right_b)
    } else if left_b == right_b {
        (left_b, left_a, right_a)
    } else {
        return false;
    };
    let ty = func.type_of(inst.result.unwrap());
    let sum = make_int_add_before(func, id, ty, left_other, right_other);
    rewrite_inst(func, id, inst, InstKind::Mul, vec![common, sum])
}

fn simplify_and_shift_mask(
    func: &mut FunctionDef,
    id: InstId,
    inst: &Inst,
    lhs: ValueId,
    rhs: ValueId,
) -> Option<bool> {
    let (shift, mask) = if int_const(func, rhs).is_some() {
        (lhs, rhs)
    } else if int_const(func, lhs).is_some() {
        (rhs, lhs)
    } else {
        return None;
    };
    let shift_inst = defined_as(func, shift, &InstKind::LShl)?;
    let (value, amount_value) = binary_operands(&shift_inst)?;
    let amount = int_const(func, amount_value)?;
    let ty = func.type_of(value);
    let width = integer_width(ty)?;
    if amount < 0 || amount >= width as i64 {
        return None;
    }
    let mask_bits = int_bits(func, mask)?;
    let shifted_mask = from_bits(mask_bits >> amount as u32, ty)?;
    if shifted_mask == 0 {
        let zero = make_int_const_before(func, id, ty, 0);
        return Some(replace(func, inst, id, zero));
    }
    let mask_value = make_int_const_before(func, id, ty, shifted_mask);
    let masked_value = make_bitand_before(func, id, ty, value, mask_value);
    Some(rewrite_inst(
        func,
        id,
        inst,
        InstKind::LShl,
        vec![masked_value, amount_value],
    ))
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
    let Some(folded) = fold_integer_inst(func, inst) else {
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
            reassociate_add_sub(func, id, &inst)
                || factor_common_multiplication(func, id, &inst)
                || combine_nested_add_sub(func, id, &inst)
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
            reassociate_add_sub(func, id, &inst) || combine_nested_add_sub(func, id, &inst)
        }
        InstKind::Mul => {
            let Some((lhs, rhs)) = binary_operands(&inst) else {
                return false;
            };
            if is_zero(func, lhs) || is_zero(func, rhs) {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if is_bit_one(func, rhs) {
                return replace(func, &inst, id, lhs);
            }
            if is_bit_one(func, lhs) {
                return replace(func, &inst, id, rhs);
            }
            if is_all_ones(func, rhs) {
                return rewrite_inst(func, id, &inst, InstKind::Neg, vec![lhs]);
            }
            for (value, other) in [(lhs, rhs), (rhs, lhs)] {
                if let Some(neg) = defined_as(func, value, &InstKind::Neg) {
                    if single_use(func, value) {
                        if let Some(&inner) = neg.operands.first() {
                            let product =
                                make_int_mul_before(func, id, func.type_of(lhs), other, inner);
                            return rewrite_inst(func, id, &inst, InstKind::Neg, vec![product]);
                        }
                    }
                }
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
            if (signed && is_one(func, rhs)) || (!signed && is_bit_one(func, rhs)) {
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
            if (signed && is_one(func, rhs)) || (!signed && is_bit_one(func, rhs)) {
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
            let Some(inner) = func.inst(inner_id).cloned() else {
                return false;
            };
            if inner.kind == InstKind::Neg {
                return replace(func, &inst, id, inner.operands[0]);
            }
            if inner.kind == InstKind::Sub && single_use(func, value) {
                if let Some((lhs, rhs)) = binary_operands(&inner) {
                    return rewrite_inst(func, id, &inst, InstKind::Sub, vec![rhs, lhs]);
                }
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
            let Some(inner) = func.inst(inner_id).cloned() else {
                return false;
            };
            if inner.kind == InstKind::Not {
                return replace(func, &inst, id, inner.operands[0]);
            }
            if let InstKind::Cmp(cmp) = inner.kind {
                return rewrite_inst(
                    func,
                    id,
                    &inst,
                    InstKind::Cmp(inverse_cmp(cmp)),
                    inner.operands.clone(),
                );
            }
            if let InstKind::FCmp(cmp) = inner.kind {
                return rewrite_inst(
                    func,
                    id,
                    &inst,
                    InstKind::FCmp(inverse_float_cmp(cmp)),
                    inner.operands.clone(),
                );
            }
            if matches!(inner.kind, InstKind::And | InstKind::Or) {
                let [lhs, rhs] = inner.operands.as_slice() else {
                    return false;
                };
                let left_not = make_bitnot_before(func, id, func.type_of(*lhs), *lhs);
                let right_not = make_bitnot_before(func, id, func.type_of(*rhs), *rhs);
                let kind = if inner.kind == InstKind::And {
                    InstKind::Or
                } else {
                    InstKind::And
                };
                return rewrite_inst(func, id, &inst, kind, vec![left_not, right_not]);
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
            if is_complement(func, lhs, rhs) {
                let zero = make_int_const_before(func, id, func.type_of(lhs), 0);
                return replace(func, &inst, id, zero);
            }
            if complementary_comparisons(func, lhs, rhs)
                || complementary_float_comparisons(func, lhs, rhs)
            {
                let zero = make_int_const_before(func, id, Type::Int1, 0);
                return replace(func, &inst, id, zero);
            }
            if let Some(changed) = simplify_and_shift_mask(func, id, &inst, lhs, rhs) {
                return changed;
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
            if is_complement(func, lhs, rhs) {
                let ones = make_int_const_before(func, id, func.type_of(lhs), -1);
                return replace(func, &inst, id, ones);
            }
            if complementary_comparisons(func, lhs, rhs)
                || complementary_float_comparisons(func, lhs, rhs)
            {
                let ones = make_int_const_before(func, id, Type::Int1, 1);
                return replace(func, &inst, id, ones);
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
            if is_complement(func, lhs, rhs) {
                let ones = make_int_const_before(func, id, func.type_of(lhs), -1);
                return replace(func, &inst, id, ones);
            }
            if complementary_comparisons(func, lhs, rhs)
                || complementary_float_comparisons(func, lhs, rhs)
            {
                let ones = make_int_const_before(func, id, Type::Int1, 1);
                return replace(func, &inst, id, ones);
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
            match int_bits(func, *condition) {
                Some(0) => replace(func, &inst, id, *else_value),
                Some(1) => replace(func, &inst, id, *then_value),
                _ => {
                    if func.type_of(inst.result.unwrap()) != Type::Int1 {
                        return false;
                    }
                    match (int_bits(func, *then_value), int_bits(func, *else_value)) {
                        (Some(1), Some(0)) => replace(func, &inst, id, *condition),
                        (Some(0), Some(1)) => {
                            let zero = make_int_const_before(func, id, Type::Int1, 0);
                            rewrite_inst(
                                func,
                                id,
                                &inst,
                                InstKind::Cmp(IntCmp::Eq),
                                vec![*condition, zero],
                            )
                        }
                        _ => false,
                    }
                }
            }
        }
        InstKind::Cast(CastKind::Trunc) => {
            let Some(value) = inst.operands.first().copied() else {
                return false;
            };
            let Some(inner_id) = func.value_def(value) else {
                return false;
            };
            let Some(inner) = func.inst(inner_id).cloned() else {
                return false;
            };
            if matches!(inner.kind, InstKind::Cast(CastKind::Zext | CastKind::Sext))
                && inner.operands.first().is_some_and(|&source| {
                    func.type_of(source) == func.type_of(inst.result.unwrap())
                })
            {
                return replace(func, &inst, id, inner.operands[0]);
            }
            if inner.kind == InstKind::Cast(CastKind::Trunc) {
                let Some(&source) = inner.operands.first() else {
                    return false;
                };
                if integer_width(func.type_of(source))
                    > integer_width(func.type_of(inst.result.unwrap()))
                {
                    return rewrite_inst(
                        func,
                        id,
                        &inst,
                        InstKind::Cast(CastKind::Trunc),
                        vec![source],
                    );
                }
            }
            false
        }
        InstKind::Cast(kind @ (CastKind::Zext | CastKind::Sext)) => {
            let Some(value) = inst.operands.first().copied() else {
                return false;
            };
            let Some(inner_id) = func.value_def(value) else {
                return false;
            };
            let Some(inner) = func.inst(inner_id).cloned() else {
                return false;
            };
            if inner.kind == InstKind::Cast(kind) {
                let Some(&source) = inner.operands.first() else {
                    return false;
                };
                if integer_width(func.type_of(source))
                    < integer_width(func.type_of(inst.result.unwrap()))
                {
                    return rewrite_inst(func, id, &inst, InstKind::Cast(kind), vec![source]);
                }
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
    use std::collections::HashMap;

    fn evaluate_i8(func: &FunctionDef, inputs: &[(ValueId, u8)]) -> u8 {
        let mut values: HashMap<_, _> = inputs.iter().copied().collect();
        for &id in func.block(func.entry()).unwrap().insts() {
            let inst = func.inst(id).unwrap();
            let operand = |index: usize| {
                let value = inst.operands[index];
                func.int_const(value)
                    .map(|constant| constant as u8)
                    .unwrap_or(values[&value])
            };
            if inst.kind == InstKind::Ret {
                return operand(0);
            }
            let folded = match inst.kind {
                InstKind::IConst(value) => value as u8,
                InstKind::Add => operand(0).wrapping_add(operand(1)),
                InstKind::Sub => operand(0).wrapping_sub(operand(1)),
                InstKind::Mul => operand(0).wrapping_mul(operand(1)),
                InstKind::Neg => 0u8.wrapping_sub(operand(0)),
                InstKind::Not => !operand(0),
                InstKind::And => operand(0) & operand(1),
                InstKind::Or => operand(0) | operand(1),
                InstKind::Xor => operand(0) ^ operand(1),
                InstKind::LShl => operand(0).wrapping_shl(operand(1) as u32),
                InstKind::LShr => operand(0).wrapping_shr(operand(1) as u32),
                _ => continue,
            };
            if let Some(result) = inst.result {
                values.insert(result, folded);
            }
        }
        panic!("function has no return")
    }

    fn assert_i8_equivalent(
        original: &FunctionDef,
        optimized: &FunctionDef,
        inputs: &[ValueId],
        samples: &[u8],
    ) {
        let combinations = samples.len().pow(inputs.len() as u32);
        for mut combination in 0..combinations {
            let mut values = Vec::with_capacity(inputs.len());
            for &input in inputs {
                values.push((input, samples[combination % samples.len()]));
                combination /= samples.len();
            }
            assert_eq!(
                evaluate_i8(original, &values),
                evaluate_i8(optimized, &values),
                "inputs: {values:?}"
            );
        }
    }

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

    #[test]
    fn comparison_true_is_materialized_as_i1_one() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int32);
        let result = func.make_int_cmp(block, IntCmp::Eq, input, input);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let returned = func.block(block).unwrap().terminator().unwrap();
        let value = func.inst(returned).unwrap().operands[0];
        let definition = func.value_def(value).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(definition.kind, InstKind::IConst(1));
        assert_eq!(func.type_of(value), Type::Int1);
    }

    #[test]
    fn select_uses_the_i1_bit_pattern_for_constant_conditions() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let condition = func.make_int_const(block, Type::Int1, 1);
        let then_value = func.add_param(Type::Int32);
        let else_value = func.add_param(Type::Int32);
        let result = func.make_select(block, Type::Int32, condition, then_value, else_value);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let returned = func.block(block).unwrap().terminator().unwrap();
        assert_eq!(func.inst(returned).unwrap().operands[0], then_value);
        assert_use_def_consistent(&func);
    }

    #[test]
    fn does_not_delete_a_potentially_trapping_division_from_a_dead_chain() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let numerator = func.add_param(Type::Int32);
        let zero = func.make_int_const(block, Type::Int32, 0);
        let quotient = func.make_int_div(block, true, Type::Int32, numerator, zero);
        let result = func.make_int_mul(block, Type::Int32, quotient, zero);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let quotient_id = func.value_def(quotient).unwrap();
        assert_eq!(
            func.inst(quotient_id).unwrap().kind,
            InstKind::Div { signed: true }
        );
        assert_use_def_consistent(&func);
    }

    #[test]
    fn reassociates_mixed_add_sub_trees_without_changing_modular_results() {
        let samples = [0, 1, 2, 127, 128, 255];
        for pattern in 0..5 {
            let mut func = FunctionDef::new();
            let block = func.entry();
            let x = func.add_param(Type::Int8);
            let y = func.add_param(Type::Int8);
            let z = func.add_param(Type::Int8);
            let expression = match pattern {
                0 => {
                    let inner = func.make_int_sub(block, Type::Int8, y, z);
                    func.make_int_add(block, Type::Int8, x, inner)
                }
                1 => {
                    let inner = func.make_int_sub(block, Type::Int8, x, y);
                    func.make_int_add(block, Type::Int8, inner, z)
                }
                2 => {
                    let inner = func.make_int_add(block, Type::Int8, x, y);
                    func.make_int_sub(block, Type::Int8, inner, z)
                }
                3 => {
                    let inner = func.make_int_sub(block, Type::Int8, y, z);
                    func.make_int_sub(block, Type::Int8, x, inner)
                }
                _ => {
                    let inner = func.make_int_sub(block, Type::Int8, x, y);
                    func.make_int_sub(block, Type::Int8, inner, z)
                }
            };
            func.make_ret(block, Some(expression));
            let original = func.clone();

            assert_eq!(simplify_function(&mut func), pattern != 2);
            assert_i8_equivalent(&original, &func, &[x, y, z], &samples);
            assert_use_def_consistent(&func);
        }
    }

    #[test]
    fn distributes_addition_over_two_subtractions_once() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int8);
        let y = func.add_param(Type::Int8);
        let z = func.add_param(Type::Int8);
        let w = func.add_param(Type::Int8);
        let left = func.make_int_sub(block, Type::Int8, x, y);
        let right = func.make_int_sub(block, Type::Int8, z, w);
        let result = func.make_int_add(block, Type::Int8, left, right);
        func.make_ret(block, Some(result));
        let original = func.clone();

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Sub);
        assert_i8_equivalent(&original, &func, &[x, y, z, w], &[0, 1, 127, 128, 255]);
        assert_use_def_consistent(&func);
    }

    #[test]
    fn cancels_matching_add_sub_operands() {
        let samples = [0, 1, 2, 127, 128, 255];
        for pattern in 0..3 {
            let mut func = FunctionDef::new();
            let block = func.entry();
            let x = func.add_param(Type::Int8);
            let y = func.add_param(Type::Int8);
            let result = match pattern {
                0 => {
                    let difference = func.make_int_sub(block, Type::Int8, y, x);
                    func.make_int_add(block, Type::Int8, x, difference)
                }
                1 => {
                    let sum = func.make_int_add(block, Type::Int8, x, y);
                    func.make_int_sub(block, Type::Int8, sum, x)
                }
                _ => {
                    let sum = func.make_int_add(block, Type::Int8, x, y);
                    func.make_int_sub(block, Type::Int8, x, sum)
                }
            };
            func.make_ret(block, Some(result));
            let original = func.clone();

            assert!(simplify_function(&mut func));
            assert_i8_equivalent(&original, &func, &[x, y], &samples);
            assert_use_def_consistent(&func);
        }
    }

    #[test]
    fn factors_a_shared_multiplier_when_it_reduces_instruction_count() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int8);
        let y = func.add_param(Type::Int8);
        let z = func.add_param(Type::Int8);
        let left = func.make_int_mul(block, Type::Int8, x, y);
        let right = func.make_int_mul(block, Type::Int8, x, z);
        let result = func.make_int_add(block, Type::Int8, left, right);
        func.make_ret(block, Some(result));
        let original = func.clone();

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Mul);
        assert_i8_equivalent(&original, &func, &[x, y, z], &[0, 1, 127, 128, 255]);
        assert_use_def_consistent(&func);
    }

    #[test]
    fn folds_complementary_integer_comparisons_in_boolean_algebra() {
        for root_kind in [InstKind::And, InstKind::Or] {
            let mut func = FunctionDef::new();
            let block = func.entry();
            let x = func.add_param(Type::Int32);
            let y = func.add_param(Type::Int32);
            let less = func.make_int_cmp(block, IntCmp::Lt, x, y);
            let not_greater_equal = func.make_int_cmp(block, IntCmp::Le, y, x);
            let result = func.append_inst(
                block,
                root_kind.clone(),
                Type::Int1,
                vec![less, not_greater_equal],
            );
            func.make_ret(block, Some(result));

            assert!(simplify_function(&mut func));
            let returned = func.block(block).unwrap().terminator().unwrap();
            let value = func.inst(returned).unwrap().operands[0];
            let definition = func.value_def(value).and_then(|id| func.inst(id)).unwrap();
            assert_eq!(
                definition.kind,
                InstKind::IConst(if root_kind == InstKind::And { 0 } else { 1 })
            );
            assert_use_def_consistent(&func);
        }
    }

    #[test]
    fn simplifies_boolean_select_constants() {
        for reversed in [false, true] {
            let mut func = FunctionDef::new();
            let block = func.entry();
            let condition = func.add_param(Type::Int1);
            let then_value = func.make_int_const(block, Type::Int1, i64::from(!reversed));
            let else_value = func.make_int_const(block, Type::Int1, i64::from(reversed));
            let result = func.make_select(block, Type::Int1, condition, then_value, else_value);
            func.make_ret(block, Some(result));

            assert!(simplify_function(&mut func));
            if reversed {
                let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
                assert_eq!(result_inst.kind, InstKind::Cmp(IntCmp::Eq));
                assert_eq!(result_inst.operands[0], condition);
                assert_eq!(int_bits(&func, result_inst.operands[1]), Some(0));
            } else {
                let returned = func.block(block).unwrap().terminator().unwrap();
                assert_eq!(func.inst(returned).unwrap().operands[0], condition);
            }
            assert_use_def_consistent(&func);
        }
    }

    #[test]
    fn removes_redundant_nested_integer_casts() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int8);
        let wide = func.make_cast(block, CastKind::Zext, Type::Int16, input);
        let wider = func.make_cast(block, CastKind::Zext, Type::Int32, wide);
        func.make_ret(block, Some(wider));

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(wider).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Cast(CastKind::Zext));
        assert_eq!(result_inst.operands[0], input);
        assert_use_def_consistent(&func);
    }

    #[test]
    fn rewrites_addition_and_multiplication_of_negated_values() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int8);
        let y = func.add_param(Type::Int8);
        let negated = func.make_int_neg(block, Type::Int8, y);
        let result = func.make_int_mul(block, Type::Int8, x, negated);
        func.make_ret(block, Some(result));
        let original = func.clone();

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Neg);
        assert_i8_equivalent(&original, &func, &[x, y], &[0, 1, 127, 128, 255]);
        assert_use_def_consistent(&func);
    }

    #[test]
    fn canonicalizes_addition_with_negated_operands() {
        for pattern in 0..3 {
            let mut func = FunctionDef::new();
            let block = func.entry();
            let x = func.add_param(Type::Int8);
            let y = func.add_param(Type::Int8);
            let negated = func.make_int_neg(block, Type::Int8, if pattern == 1 { x } else { y });
            let result = match pattern {
                0 => func.make_int_add(block, Type::Int8, x, negated),
                1 => func.make_int_add(block, Type::Int8, negated, y),
                _ => func.make_int_sub(block, Type::Int8, x, negated),
            };
            func.make_ret(block, Some(result));
            let original = func.clone();

            assert!(simplify_function(&mut func));
            assert_eq!(
                func.value_def(result)
                    .and_then(|id| func.inst(id))
                    .unwrap()
                    .kind,
                if pattern == 2 {
                    InstKind::Add
                } else {
                    InstKind::Sub
                }
            );
            assert_i8_equivalent(&original, &func, &[x, y], &[0, 1, 127, 128, 255]);
            assert_use_def_consistent(&func);
        }
    }

    #[test]
    fn does_not_reassociate_shared_subexpressions() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int32);
        let y = func.add_param(Type::Int32);
        let z = func.add_param(Type::Int32);
        let shared = func.make_int_sub(block, Type::Int32, x, y);
        let result = func.make_int_add(block, Type::Int32, shared, z);
        let other_use = func.make_int_mul(block, Type::Int32, shared, z);
        func.make_int_add(block, Type::Int32, result, other_use);
        func.make_ret(block, Some(result));

        let result_id = func.value_def(result).unwrap();
        let result_inst = func.inst(result_id).unwrap().clone();
        assert!(!reassociate_add_sub(&mut func, result_id, &result_inst));
        assert_eq!(func.inst(result_id).unwrap().kind, InstKind::Add);
        assert_use_def_consistent(&func);
    }

    #[test]
    fn simplifies_complements_and_inverts_comparisons() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int32);
        let y = func.add_param(Type::Int32);
        let comparison = func.make_int_cmp(block, IntCmp::ULt, x, y);
        let result = func.make_bitnot(block, Type::Int1, comparison);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::Cmp(IntCmp::UGe));
        assert_eq!(result_inst.operands, [x, y]);
        assert_use_def_consistent(&func);

        let mut bits = FunctionDef::new();
        let block = bits.entry();
        let value = bits.add_param(Type::Int32);
        let complement = bits.make_bitnot(block, Type::Int32, value);
        let conjunction = bits.make_bitand(block, Type::Int32, value, complement);
        bits.make_ret(block, Some(conjunction));
        assert!(simplify_function(&mut bits));
        let ret = bits
            .inst(bits.block(block).unwrap().terminator().unwrap())
            .unwrap();
        assert_eq!(int_const(&bits, ret.operands[0]), Some(0));
    }

    #[test]
    fn inverts_float_comparisons_with_nan_aware_predicates() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let lhs = func.add_param(Type::Float64);
        let rhs = func.add_param(Type::Float64);
        let comparison = func.make_float_cmp(block, FloatCmp::OEq, lhs, rhs);
        let result = func.make_bitnot(block, Type::Int1, comparison);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::FCmp(FloatCmp::UNe));
        assert_eq!(result_inst.operands, [lhs, rhs]);
    }

    #[test]
    fn folds_complementary_float_comparisons() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let lhs = func.add_param(Type::Float64);
        let rhs = func.add_param(Type::Float64);
        let equal = func.make_float_cmp(block, FloatCmp::OEq, lhs, rhs);
        let not_equal = func.make_float_cmp(block, FloatCmp::UNe, lhs, rhs);
        let result = func.append_inst(block, InstKind::And, Type::Int1, vec![equal, not_equal]);
        func.make_ret(block, Some(result));

        assert!(simplify_function(&mut func));
        let returned = func.block(block).unwrap().terminator().unwrap();
        let value = func.inst(returned).unwrap().operands[0];
        let definition = func.value_def(value).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(definition.kind, InstKind::IConst(0));
    }

    #[test]
    fn applies_de_morgan_with_i8_semantic_equivalence() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int8);
        let y = func.add_param(Type::Int8);
        let conjunction = func.make_bitand(block, Type::Int8, x, y);
        let result = func.make_bitnot(block, Type::Int8, conjunction);
        func.make_ret(block, Some(result));
        let original = func.clone();

        assert!(simplify_function(&mut func));
        assert_eq!(
            func.value_def(result)
                .and_then(|id| func.inst(id))
                .unwrap()
                .kind,
            InstKind::Or
        );
        assert_i8_equivalent(
            &original,
            &func,
            &[x, y],
            &(0..=u8::MAX).collect::<Vec<_>>(),
        );
        assert_use_def_consistent(&func);
    }

    #[test]
    fn pushes_constant_mask_through_left_shift() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let input = func.add_param(Type::Int8);
        let amount = func.make_int_const(block, Type::Int8, 3);
        let mask = func.make_int_const(block, Type::Int8, 0x78);
        let shifted = func.make_lshl(block, Type::Int8, input, amount);
        let result = func.make_bitand(block, Type::Int8, shifted, mask);
        func.make_ret(block, Some(result));
        let original = func.clone();

        assert!(simplify_function(&mut func));
        let result_inst = func.value_def(result).and_then(|id| func.inst(id)).unwrap();
        assert_eq!(result_inst.kind, InstKind::LShl);
        assert_i8_equivalent(
            &original,
            &func,
            &[input],
            &(0..=u8::MAX).collect::<Vec<_>>(),
        );
        assert_use_def_consistent(&func);
    }

    #[test]
    fn retains_division_patterns_that_need_nonzero_or_exactness_proofs() {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let x = func.add_param(Type::Int32);
        let y = func.add_param(Type::Int32);
        let z = func.add_param(Type::Int32);
        let quotient = func.make_int_div(block, true, Type::Int32, y, z);
        let result = func.make_int_mul(block, Type::Int32, x, quotient);
        func.make_ret(block, Some(result));

        simplify_function(&mut func);
        assert_eq!(
            func.inst(func.value_def(result).unwrap()).unwrap().kind,
            InstKind::Mul
        );
        assert_eq!(
            func.inst(func.value_def(quotient).unwrap()).unwrap().kind,
            InstKind::Div { signed: true }
        );
    }
}
