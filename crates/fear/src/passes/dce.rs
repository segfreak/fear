use crate::*;
use target_lexicon::Triple;

fn can_eliminate(inst: &Inst) -> bool {
    !inst.kind.has_side_effects() || matches!(inst.kind, InstKind::Load { volatile: false })
}

pub fn dce(m: &mut Module, f: FuncId, _triple: &Triple) -> bool {
    let func = m.function_mut(f).unwrap().definition_mut().unwrap();

    let mut changed = false;

    let mut worklist: Vec<ValueId> = func
        .values()
        .iter()
        .filter(|(_, v)| v.uses().is_empty())
        .map(|(&id, _)| id)
        .collect();

    while let Some(v) = worklist.pop() {
        let val = match func.value(v) {
            Some(v) => v,
            None => continue,
        };

        let inst_id = val.def();
        if inst_id == InstId::MAX {
            continue;
        }

        let inst = match func.inst(inst_id) {
            Some(i) => i.clone(),
            None => continue,
        };

        if !can_eliminate(&inst) {
            continue;
        }

        let ops = inst.operands.clone();

        func.remove_inst(inst_id);
        changed = true;

        for op in ops {
            #[allow(clippy::collapsible_if)]
            if let Some(v) = func.value(op) {
                if v.uses().is_empty() {
                    worklist.push(op);
                }
            }
        }
    }

    changed
}
