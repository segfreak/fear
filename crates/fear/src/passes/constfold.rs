use crate::*;
use target_lexicon::Triple;

pub fn eval_int_cmp(kind: crate::IntCmp, a: i64, b: i64) -> bool {
    use crate::IntCmp;
    match kind {
        IntCmp::Eq => a == b,
        IntCmp::Ne => a != b,
        IntCmp::Lt => a < b,
        IntCmp::Le => a <= b,
        IntCmp::Gt => a > b,
        IntCmp::Ge => a >= b,
        // Unsigned: reinterpret as u64.
        IntCmp::ULt => (a as u64) < (b as u64),
        IntCmp::ULe => (a as u64) <= (b as u64),
        IntCmp::UGt => (a as u64) > (b as u64),
        IntCmp::UGe => (a as u64) >= (b as u64),
    }
}

pub fn eval_float_cmp(cmp: crate::FloatCmp, a: f64, b: f64) -> bool {
    use crate::FloatCmp::*;
    match cmp {
        Ord => !a.is_nan() && !b.is_nan(),
        Uno => a.is_nan() || b.is_nan(),
        OEq => a == b,
        ONe => a != b,
        OGt => a > b,
        OGe => a >= b,
        OLt => a < b,
        OLe => a <= b,
        UEq => a.is_nan() || b.is_nan() || a == b,
        UNe => a.is_nan() || b.is_nan() || a != b,
        UGt => a.is_nan() || a > b,
        UGe => a.is_nan() || a >= b,
        ULt => a.is_nan() || a < b,
        ULe => a.is_nan() || a <= b,
    }
}

pub fn constfold(m: &mut Module, f: FuncId, _triple: &Triple) -> bool {
    let func = m.function_mut(f).unwrap().definition_mut().unwrap();

    let mut changed = false;

    let inst_ids = func.inst_ids();
    for id in inst_ids {
        let inst = match func.inst(id).cloned() {
            Some(i) => i,
            None => continue,
        };

        if let Some(val) = super::int::fold_integer_inst(func, &inst) {
            func.remove_inst_uses(id);
            let inst = func.inst_mut(id).unwrap();
            inst.kind = InstKind::IConst(val);
            inst.operands.clear();
            changed = true;
        }
    }

    changed
}
