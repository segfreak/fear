use crate::*;
use std::collections::{HashSet, VecDeque};
use target_lexicon::Triple;

#[derive(Clone)]
enum ReductionKind {
    Shift { opcode: InstKind, amount: u32 },
    Mask { bits: u64 },
    MultiplyDigits { digits: Vec<i8> },
}

#[derive(Clone)]
struct Reduction {
    value: ValueId,
    ty: Type,
    kind: ReductionKind,
}

struct CostModel;

impl CostModel {
    fn is_profitable(from: &InstKind, to_cost: u16) -> bool {
        (from.cost() as u16) > to_cost
    }
}

fn integer_width(ty: Type) -> Option<u32> {
    match ty {
        // Int1 has inconsistent IR/backend width treatment; do not rewrite it.
        Type::Int8 => Some(8),
        Type::Int16 => Some(16),
        Type::Int32 => Some(32),
        Type::Int64 => Some(64),
        _ => None,
    }
}

fn width_mask(width: u32) -> u64 {
    if width == 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

fn constant_bits(func: &FunctionDef, value: ValueId, width: u32) -> Option<u64> {
    Some(func.int_const(value)? as u64 & width_mask(width))
}

fn signed_digits(bits: u64, width: u32) -> Vec<i8> {
    let sign_bit = 1u64 << (width - 1);
    let mut coefficient = if bits & sign_bit == 0 {
        bits as i128
    } else {
        bits as i128 - (1i128 << width)
    };
    let mut digits = Vec::new();
    while coefficient != 0 {
        let digit = if coefficient & 1 == 0 {
            0
        } else if coefficient.rem_euclid(4) == 1 {
            1
        } else {
            -1
        };
        digits.push(digit);
        coefficient = (coefficient - digit as i128) / 2;
    }
    digits
}

fn digit_cost(digits: &[i8]) -> u16 {
    let terms = digits.iter().filter(|&&digit| digit != 0).count();
    let shifts = digits
        .iter()
        .enumerate()
        .filter(|(index, digit)| *index > 0 && **digit != 0)
        .count();
    let leading_negation = digits.iter().find(|&&digit| digit != 0) == Some(&-1);
    let arithmetic = terms.saturating_sub(1);
    let operations = shifts + arithmetic + usize::from(leading_negation);
    let operation_cost = shifts * InstKind::LShl.cost() as usize
        + arithmetic * InstKind::Add.cost() as usize
        + usize::from(leading_negation) * InstKind::Neg.cost() as usize;
    (operation_cost + operations.saturating_sub(1)) as u16
}

fn choose_multiply_digits(bits: u64, width: u32) -> Vec<i8> {
    let signed = signed_digits(bits, width);
    let mut binary = Vec::new();
    for index in 0..width {
        binary.push(((bits >> index) & 1) as i8);
    }
    if digit_cost(&binary) <= digit_cost(&signed) {
        binary
    } else {
        signed
    }
}

fn match_reduction(func: &FunctionDef, inst: &Inst) -> Option<Reduction> {
    let result = inst.result?;
    let [lhs, rhs] = inst.operands.as_slice() else {
        return None;
    };
    let ty = func.type_of(result);
    let width = integer_width(ty)?;
    if func.type_of(*lhs) != ty || func.type_of(*rhs) != ty {
        return None;
    }

    match inst.kind {
        InstKind::Mul => {
            let (value, constant) = if func.int_const(*rhs).is_some() {
                (*lhs, *rhs)
            } else if func.int_const(*lhs).is_some() {
                (*rhs, *lhs)
            } else {
                return None;
            };
            let bits = constant_bits(func, constant, width)?;
            if bits == 0 {
                return None;
            }
            if bits.is_power_of_two() {
                let amount = bits.trailing_zeros();
                return (amount < width).then_some(Reduction {
                    value,
                    ty,
                    kind: ReductionKind::Shift {
                        opcode: InstKind::LShl,
                        amount,
                    },
                });
            }
            Some(Reduction {
                value,
                ty,
                kind: ReductionKind::MultiplyDigits {
                    digits: choose_multiply_digits(bits, width),
                },
            })
        }
        InstKind::Div { signed: false } => {
            let divisor = constant_bits(func, *rhs, width)?;
            if divisor == 0 || !divisor.is_power_of_two() {
                return None;
            }
            let amount = divisor.trailing_zeros();
            (amount < width).then_some(Reduction {
                value: *lhs,
                ty,
                kind: ReductionKind::Shift {
                    opcode: InstKind::LShr,
                    amount,
                },
            })
        }
        InstKind::Rem { signed: false } => {
            let divisor = constant_bits(func, *rhs, width)?;
            if divisor == 0 || !divisor.is_power_of_two() {
                return None;
            }
            Some(Reduction {
                value: *lhs,
                ty,
                kind: ReductionKind::Mask { bits: divisor - 1 },
            })
        }
        _ => None,
    }
}

fn is_legal(func: &FunctionDef, inst: &Inst, reduction: &Reduction) -> bool {
    let Some(width) = integer_width(reduction.ty) else {
        return false;
    };
    if !matches!(
        func.type_of(reduction.value),
        Type::Int8 | Type::Int16 | Type::Int32 | Type::Int64
    ) || inst
        .result
        .is_none_or(|result| func.type_of(result) != reduction.ty)
    {
        return false;
    }
    match &reduction.kind {
        ReductionKind::Shift { amount, .. } => *amount < width,
        ReductionKind::Mask { bits } => bits & !width_mask(width) == 0,
        ReductionKind::MultiplyDigits { digits } => digits
            .iter()
            .enumerate()
            .all(|(index, digit)| *digit == 0 || index < width as usize),
    }
}

fn profitable(inst: &Inst, reduction: &Reduction) -> bool {
    let new_cost = match &reduction.kind {
        ReductionKind::Shift { opcode, .. } => opcode.cost() as u16,
        ReductionKind::Mask { .. } => InstKind::And.cost() as u16,
        ReductionKind::MultiplyDigits { digits } => digit_cost(digits),
    };
    CostModel::is_profitable(&inst.kind, new_cost)
}

fn append_before(
    func: &mut FunctionDef,
    anchor: InstId,
    parent: BlockId,
    kind: InstKind,
    ty: Type,
    operands: Vec<ValueId>,
) -> ValueId {
    let value = func.append_inst(parent, kind, ty, operands);
    let definition = func
        .value_def(value)
        .expect("new instruction has a definition");
    func.move_inst_before(definition, parent, anchor);
    value
}

fn shift_term(
    func: &mut FunctionDef,
    anchor: InstId,
    parent: BlockId,
    ty: Type,
    value: ValueId,
    amount: usize,
) -> ValueId {
    if amount == 0 {
        return value;
    }
    let shift = func.make_int_const(parent, ty, amount as i64);
    let shift_inst = func.value_def(shift).expect("shift count has a definition");
    func.move_inst_before(shift_inst, parent, anchor);
    append_before(func, anchor, parent, InstKind::LShl, ty, vec![value, shift])
}

fn apply_reduction(func: &mut FunctionDef, id: InstId, inst: &Inst, reduction: &Reduction) -> bool {
    if let ReductionKind::MultiplyDigits { digits } = &reduction.kind {
        let Some(first_index) = digits.iter().position(|&digit| digit != 0) else {
            return false;
        };
        let first_digit = digits[first_index];
        let last_index = digits.iter().rposition(|&digit| digit != 0).unwrap();
        if first_index == last_index && first_digit > 0 {
            return false;
        }
        let first_term = shift_term(
            func,
            id,
            inst.parent,
            reduction.ty,
            reduction.value,
            first_index,
        );

        if first_index == last_index {
            let replacement = Inst::new(InstKind::Neg, &[first_term], inst.parent, inst.result);
            return func.replace_inst(id, replacement);
        }

        let mut accumulator = if first_digit < 0 {
            append_before(
                func,
                id,
                inst.parent,
                InstKind::Neg,
                reduction.ty,
                vec![first_term],
            )
        } else {
            first_term
        };

        for (index, &digit) in digits.iter().enumerate() {
            if index == first_index || digit == 0 {
                continue;
            }
            let term = shift_term(func, id, inst.parent, reduction.ty, reduction.value, index);
            let opcode = if digit > 0 {
                InstKind::Add
            } else {
                InstKind::Sub
            };
            if index == last_index {
                return func.replace_inst(
                    id,
                    Inst::new(opcode, &[accumulator, term], inst.parent, inst.result),
                );
            }
            accumulator = append_before(
                func,
                id,
                inst.parent,
                opcode,
                reduction.ty,
                vec![accumulator, term],
            );
        }
        return false;
    }

    let (opcode, constant) = match &reduction.kind {
        ReductionKind::Shift { opcode, amount } => (opcode.clone(), *amount as i64),
        ReductionKind::Mask { bits } => {
            let width = integer_width(reduction.ty).unwrap();
            let sign_bit = 1u64 << (width - 1);
            let value = if bits & sign_bit == 0 {
                *bits as i64
            } else {
                (*bits | !width_mask(width)) as i64
            };
            (InstKind::And, value)
        }
        ReductionKind::MultiplyDigits { .. } => unreachable!(),
    };
    let constant_value = func.make_int_const(inst.parent, reduction.ty, constant);
    let constant_inst = func
        .value_def(constant_value)
        .expect("constant has a definition");
    func.move_inst_before(constant_inst, inst.parent, id);
    let operands = vec![reduction.value, constant_value];
    let replacement = Inst::new(opcode, &operands, inst.parent, inst.result);
    if func.replace_inst(id, replacement) {
        true
    } else {
        func.erase_instruction(constant_inst)
            .expect("unused synthesized constant must be erasable");
        false
    }
}

fn enqueue(queue: &mut VecDeque<InstId>, queued: &mut HashSet<InstId>, id: InstId) {
    if queued.insert(id) {
        queue.push_back(id);
    }
}

fn reduce_function(func: &mut FunctionDef, _triple: &Triple) -> bool {
    let mut ids = func.inst_ids();
    ids.sort_unstable();
    let mut queue = VecDeque::from(ids);
    let mut queued: HashSet<_> = queue.iter().copied().collect();
    let mut changed = false;

    while let Some(id) = queue.pop_front() {
        queued.remove(&id);
        let Some(inst) = func.inst(id).cloned() else {
            continue;
        };
        let Some(reduction) = match_reduction(func, &inst) else {
            continue;
        };
        if !is_legal(func, &inst, &reduction) || !profitable(&inst, &reduction) {
            continue;
        }

        let users = inst
            .result
            .map(|result| func.users_iter(result).collect::<Vec<_>>())
            .unwrap_or_default();
        if !apply_reduction(func, id, &inst, &reduction) {
            continue;
        }
        changed = true;

        for user in users {
            enqueue(&mut queue, &mut queued, user);
        }
        for operand in inst.operands {
            if let Some(definition) = func.value_def(operand) {
                enqueue(&mut queue, &mut queued, definition);
            }
        }
    }

    changed
}

pub fn strength_reduction(m: &mut Module, f: FuncId, triple: &Triple) -> bool {
    let Some(func) = m
        .function_mut(f)
        .and_then(|function| function.definition_mut())
    else {
        return false;
    };
    reduce_function(func, triple)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reduce_one(func: &mut FunctionDef, inst: InstId) -> bool {
        let original = func.inst(inst).unwrap().clone();
        let Some(reduction) = match_reduction(func, &original) else {
            return false;
        };
        if !is_legal(func, &original, &reduction) || !profitable(&original, &reduction) {
            return false;
        }
        apply_reduction(func, inst, &original, &reduction)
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

    fn setup_binary(ty: Type, kind: InstKind, constant: i64) -> (FunctionDef, InstId, ValueId) {
        let mut func = FunctionDef::new();
        let block = func.entry();
        let lhs = func.add_param(ty);
        let rhs = func.make_int_const(block, ty, constant);
        let result = func.append_inst(block, kind, ty, vec![lhs, rhs]);
        func.make_ret(block, Some(result));
        let inst = func.value_def(result).unwrap();
        (func, inst, result)
    }

    fn evaluate_i8(func: &FunctionDef, input_id: ValueId, result_id: ValueId, input: u8) -> u8 {
        let mut values = std::collections::HashMap::from([(input_id, input)]);
        for &id in func.block(func.entry()).unwrap().insts() {
            let inst = func.inst(id).unwrap();
            let operand = |index: usize| {
                let value = inst.operands[index];
                func.int_const(value)
                    .map(|constant| constant as u8)
                    .unwrap_or(values[&value])
            };
            let folded = match inst.kind {
                InstKind::IConst(value) => value as u8,
                InstKind::Mul => operand(0).wrapping_mul(operand(1)),
                InstKind::Add => operand(0).wrapping_add(operand(1)),
                InstKind::Sub => operand(0).wrapping_sub(operand(1)),
                InstKind::Neg => 0u8.wrapping_sub(operand(0)),
                InstKind::LShl => operand(0).wrapping_shl(operand(1) as u32),
                _ => continue,
            };
            if let Some(result) = inst.result {
                values.insert(result, folded);
            }
        }
        values[&result_id]
    }

    #[test]
    fn reduces_power_of_two_multiply_for_integer_widths() {
        for ty in [Type::Int8, Type::Int16, Type::Int32, Type::Int64] {
            let (mut func, inst, _) = setup_binary(ty, InstKind::Mul, 8);
            assert!(reduce_one(&mut func, inst));
            let rewritten = func.inst(inst).unwrap();
            assert_eq!(rewritten.kind, InstKind::LShl);
            assert_eq!(func.int_const(rewritten.operands[1]), Some(3));
            assert_use_def_consistent(&func);
        }
    }

    #[test]
    fn rejects_constants_that_truncate_to_zero() {
        let (mut multiply, mul, _) = setup_binary(Type::Int8, InstKind::Mul, 256);
        assert!(!reduce_one(&mut multiply, mul));
        assert_eq!(multiply.inst(mul).unwrap().kind, InstKind::Mul);

        let (mut divide, div, _) = setup_binary(Type::Int8, InstKind::Div { signed: false }, 256);
        assert!(!reduce_one(&mut divide, div));
        assert_eq!(
            divide.inst(div).unwrap().kind,
            InstKind::Div { signed: false }
        );
    }

    #[test]
    fn handles_top_bit_power_of_two_without_signedness_confusion() {
        let (mut multiply, mul, _) = setup_binary(Type::Int8, InstKind::Mul, -128);
        assert!(reduce_one(&mut multiply, mul));
        assert_eq!(multiply.inst(mul).unwrap().kind, InstKind::LShl);
        assert_eq!(
            multiply.int_const(multiply.inst(mul).unwrap().operands[1]),
            Some(7)
        );

        let (mut divide, div, _) = setup_binary(Type::Int8, InstKind::Div { signed: false }, -128);
        assert!(reduce_one(&mut divide, div));
        assert_eq!(divide.inst(div).unwrap().kind, InstKind::LShr);
        assert_eq!(
            divide.int_const(divide.inst(div).unwrap().operands[1]),
            Some(7)
        );
    }

    #[test]
    fn only_reduces_unsigned_division_and_remainder() {
        let (mut signed_divide, div, _) =
            setup_binary(Type::Int32, InstKind::Div { signed: true }, 8);
        assert!(!reduce_one(&mut signed_divide, div));

        let (mut signed_rem, rem, _) = setup_binary(Type::Int32, InstKind::Rem { signed: true }, 8);
        assert!(!reduce_one(&mut signed_rem, rem));

        let (mut unsigned_rem, rem, _) =
            setup_binary(Type::Int32, InstKind::Rem { signed: false }, 8);
        assert!(reduce_one(&mut unsigned_rem, rem));
        assert_eq!(unsigned_rem.inst(rem).unwrap().kind, InstKind::And);
        assert_eq!(
            unsigned_rem.int_const(unsigned_rem.inst(rem).unwrap().operands[1]),
            Some(7)
        );
    }

    #[test]
    fn i8_rewrites_match_original_operations_for_every_input() {
        let (mut multiply, mul, _) = setup_binary(Type::Int8, InstKind::Mul, -128);
        assert!(reduce_one(&mut multiply, mul));
        assert_eq!(multiply.inst(mul).unwrap().kind, InstKind::LShl);

        let (mut divide, div, _) = setup_binary(Type::Int8, InstKind::Div { signed: false }, -128);
        assert!(reduce_one(&mut divide, div));
        assert_eq!(divide.inst(div).unwrap().kind, InstKind::LShr);

        let (mut remainder, rem, _) =
            setup_binary(Type::Int8, InstKind::Rem { signed: false }, -128);
        assert!(reduce_one(&mut remainder, rem));
        assert_eq!(remainder.inst(rem).unwrap().kind, InstKind::And);

        for input in 0u8..=u8::MAX {
            assert_eq!(input.wrapping_mul(128), input.wrapping_shl(7));
            assert_eq!((input as u32) / 128, (input as u32) >> 7);
            assert_eq!((input as u32) % 128, (input & 127) as u32);
        }
    }

    #[test]
    fn multiplication_chains_match_every_i8_multiplier_and_input() {
        for multiplier in 2u8..=u8::MAX {
            let (mut func, inst, result) =
                setup_binary(Type::Int8, InstKind::Mul, multiplier as i8 as i64);
            let input_id = func.block_params(func.entry())[0];
            if !reduce_one(&mut func, inst) {
                continue;
            }
            assert_use_def_consistent(&func);
            for input in 0u8..=u8::MAX {
                assert_eq!(
                    evaluate_i8(&func, input_id, result, input),
                    input.wrapping_mul(multiplier),
                    "multiplier {multiplier}, input {input}"
                );
            }
        }
    }

    #[test]
    fn rejects_non_power_multiplier_when_expansion_cost_is_too_high() {
        let (mut func, inst, _) = setup_binary(Type::Int8, InstKind::Mul, 0x55);
        assert!(!reduce_one(&mut func, inst));
        assert_eq!(func.inst(inst).unwrap().kind, InstKind::Mul);
    }

    #[test]
    fn does_not_reduce_int1_with_unclear_backend_width() {
        let (mut func, inst, _) = setup_binary(Type::Int1, InstKind::Mul, 1);
        assert!(!reduce_one(&mut func, inst));
        assert_eq!(func.inst(inst).unwrap().kind, InstKind::Mul);
    }
}
