use crate::prelude::*;

use fear_types::{BlockId, InstId, Type, ValueId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MutationError {
    MissingInstruction(InstId),
    MissingValue(ValueId),
    MissingBlock(BlockId),
    OperandOutOfBounds { inst: InstId, index: usize },
    TypeMismatch { from: Type, to: Type },
    ResultHasUses(ValueId),
    CannotEraseTerminator(InstId),
    CannotMoveTerminator(InstId),
    InstructionNotInParent(InstId),
}

impl std::fmt::Display for MutationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingInstruction(id) => {
                write!(f, "instruction {id} does not exist")
            }
            Self::MissingValue(id) => {
                write!(f, "value {id} does not exist")
            }
            Self::MissingBlock(id) => {
                write!(f, "block {id} does not exist")
            }
            Self::OperandOutOfBounds { inst, index } => {
                write!(f, "operand {index} does not exist in instruction {inst}")
            }
            Self::TypeMismatch { from, to } => {
                write!(
                    f,
                    "cannot replace value of type {from} with value of type {to}"
                )
            }
            Self::ResultHasUses(id) => {
                write!(f, "cannot erase instruction: result {id} still has uses")
            }
            Self::CannotEraseTerminator(id) => {
                write!(
                    f,
                    "cannot erase terminator instruction {id} with erase_instruction"
                )
            }
            Self::CannotMoveTerminator(id) => {
                write!(f, "cannot move terminator instruction {id}")
            }
            Self::InstructionNotInParent(id) => {
                write!(f, "instruction {id} is missing from its parent block")
            }
        }
    }
}

impl std::error::Error for MutationError {}

impl FunctionDef {
    /// Replaces one operand and keeps the use-def chains synchronized.
    pub fn set_operand(
        &mut self,
        inst_id: InstId,
        index: usize,
        value: ValueId,
    ) -> Result<(), MutationError> {
        let inst = self
            .insts
            .get(&inst_id)
            .ok_or(MutationError::MissingInstruction(inst_id))?;

        if index >= inst.operands.len() {
            return Err(MutationError::OperandOutOfBounds {
                inst: inst_id,
                index,
            });
        }

        let old_value = inst.operands[index];

        let old_ty = self
            .values
            .get(&old_value)
            .ok_or(MutationError::MissingValue(old_value))?
            .ty;

        let new_ty = self
            .values
            .get(&value)
            .ok_or(MutationError::MissingValue(value))?
            .ty;

        if old_ty != new_ty {
            return Err(MutationError::TypeMismatch {
                from: old_ty,
                to: new_ty,
            });
        }

        if old_value == value {
            return Ok(());
        }

        if let Some(old) = self.values.get_mut(&old_value) {
            old.uses
                .retain(|u| !(u.inst == inst_id && u.index == index as u32));
        }

        self.insts.get_mut(&inst_id).unwrap().operands[index] = value;

        self.values.get_mut(&value).unwrap().uses.push(Use {
            inst: inst_id,
            index: index as u32,
        });

        Ok(())
    }

    /// Replaces every use of `from` with `to` without changing definitions.
    pub fn replace_all_uses(&mut self, from: ValueId, to: ValueId) -> Result<usize, MutationError> {
        if !self.values.contains_key(&from) {
            return Err(MutationError::MissingValue(from));
        }

        let to_ty = self
            .values
            .get(&to)
            .ok_or(MutationError::MissingValue(to))?
            .ty;

        if self.values[&from].ty != to_ty {
            return Err(MutationError::TypeMismatch {
                from: self.values[&from].ty,
                to: to_ty,
            });
        }

        if from == to {
            return Ok(0);
        }

        let uses = self.values[&from].uses.clone();
        let mut changed = 0;

        for usage in uses {
            let Some(inst) = self.insts.get(&usage.inst) else {
                continue;
            };

            if inst.operands.get(usage.index as usize) != Some(&from) {
                continue;
            }

            self.set_operand(usage.inst, usage.index as usize, to)?;

            changed += 1;
        }

        Ok(changed)
    }

    /// Erases a non-terminator instruction if its result has no remaining uses.
    pub fn erase_instruction(&mut self, inst_id: InstId) -> Result<(), MutationError> {
        let inst = self
            .insts
            .get(&inst_id)
            .ok_or(MutationError::MissingInstruction(inst_id))?;

        if inst.kind.is_terminator() {
            return Err(MutationError::CannotEraseTerminator(inst_id));
        }

        if let Some(result) = inst.result {
            if !self.values.get(&result).map_or(true, |v| v.uses.is_empty()) {
                return Err(MutationError::ResultHasUses(result));
            }
        }

        self.remove_inst(inst_id);

        Ok(())
    }

    /// Replaces all operands while preserving instruction identity.
    pub fn reset_operands(
        &mut self,
        inst_id: InstId,
        operands: Vec<ValueId>,
    ) -> Result<(), MutationError> {
        if !self.insts.contains_key(&inst_id) {
            return Err(MutationError::MissingInstruction(inst_id));
        }

        for &value in &operands {
            if !self.values.contains_key(&value) {
                return Err(MutationError::MissingValue(value));
            }
        }

        let old = std::mem::replace(
            &mut self.insts.get_mut(&inst_id).unwrap().operands,
            operands.clone(),
        );

        for (index, value) in old.into_iter().enumerate() {
            if let Some(v) = self.values.get_mut(&value) {
                v.uses
                    .retain(|u| !(u.inst == inst_id && u.index == index as u32));
            }
        }

        for (index, value) in operands.into_iter().enumerate() {
            self.values.get_mut(&value).unwrap().uses.push(Use {
                inst: inst_id,
                index: index as u32,
            });
        }

        Ok(())
    }

    /// Moves a non-terminator instruction to another position.
    pub fn move_instruction(
        &mut self,
        inst_id: InstId,
        destination: BlockId,
        index: usize,
    ) -> Result<(), MutationError> {
        let inst = self
            .insts
            .get(&inst_id)
            .ok_or(MutationError::MissingInstruction(inst_id))?;

        if inst.kind.is_terminator() {
            return Err(MutationError::CannotMoveTerminator(inst_id));
        }

        if !self.blocks.contains_key(&destination) {
            return Err(MutationError::MissingBlock(destination));
        }

        let source = inst.parent;

        let source_block = self.blocks.get_mut(&source).unwrap();

        let old_index = source_block
            .insts
            .iter()
            .position(|&id| id == inst_id)
            .ok_or(MutationError::InstructionNotInParent(inst_id))?;

        source_block.insts.remove(old_index);

        let target = self.blocks.get_mut(&destination).unwrap();

        let terminator_index = target
            .term
            .and_then(|term| target.insts.iter().position(|&id| id == term));

        let limit = terminator_index.unwrap_or(target.insts.len());
        let insertion = index.min(limit);

        target.insts.insert(insertion, inst_id);

        self.insts.get_mut(&inst_id).unwrap().parent = destination;

        Ok(())
    }

    pub fn remove_block(&mut self, block: BlockId) {
        let Some(b) = self.blocks.get(&block).cloned() else {
            return;
        };

        if block == self.entry {
            tracing::warn!("cannot remove the entry block");
            return;
        }

        if !b.preds.is_empty() {
            tracing::warn!("cannot remove block {block}: it still has predecessors");
            return;
        }

        let block_insts: HashSet<_> = b.insts.iter().copied().collect();

        for value_id in b.params.iter().copied().chain(
            b.insts
                .iter()
                .filter_map(|id| self.insts.get(id).and_then(|inst| inst.result)),
        ) {
            if let Some(value) = self.values.get(&value_id) {
                if value
                    .uses
                    .iter()
                    .any(|usage| !block_insts.contains(&usage.inst))
                {
                    tracing::warn!(
                        "cannot remove block {block}: value {value_id} has uses outside the block"
                    );
                    return;
                }
            }
        }

        // Detach every use first so instruction order does not affect removal.
        for inst_id in b.insts.iter().copied() {
            self.remove_inst_uses(inst_id);
        }

        for inst_id in b.insts.iter().copied() {
            self.remove_inst(inst_id);
        }

        for param in b.params.iter() {
            self.values.remove(param);
        }

        for succ in &b.succs {
            if let Some(successor) = self.blocks.get_mut(succ) {
                successor.preds.retain(|&pred| pred != block);
            }
        }

        self.blocks.remove(&block);
        self.recompute_control_flow();
    }

    pub fn remove_inst(&mut self, inst_id: InstId) {
        let Some(inst) = self.insts.get(&inst_id).cloned() else {
            return;
        };

        if let Some(result) = inst.result {
            if self
                .values
                .get(&result)
                .is_some_and(|value| !value.uses.is_empty())
            {
                tracing::warn!(
                    "cannot remove instruction {inst_id}: result {result} still has uses"
                );
                return;
            }
        }

        // Detach operands before removing the instruction itself.
        for (index, operand) in inst.operands.iter().copied().enumerate() {
            if let Some(value) = self.values.get_mut(&operand) {
                value
                    .uses
                    .retain(|usage| !(usage.inst == inst_id && usage.index == index as u32));
            }
        }

        self.insts.remove(&inst_id);

        if let Some(result) = inst.result {
            self.values.remove(&result);
        }

        let mut was_terminator = false;

        if let Some(parent) = self.blocks.get_mut(&inst.parent) {
            parent.insts.retain(|&id| id != inst_id);

            if parent.term == Some(inst_id) {
                parent.term = None;
                was_terminator = true;
            }
        }

        if was_terminator {
            self.recompute_control_flow();
        }
    }

    pub fn remove_inst_uses(&mut self, inst_id: InstId) {
        let Some(inst) = self.insts.get(&inst_id) else {
            return;
        };

        let operands = inst.operands.clone();

        for (index, operand) in operands.into_iter().enumerate() {
            if let Some(value) = self.values.get_mut(&operand) {
                value
                    .uses
                    .retain(|usage| !(usage.inst == inst_id && usage.index == index as u32));
            }
        }
    }

    pub fn replace_operand(&mut self, inst_id: InstId, index: usize, value: ValueId) {
        if let Err(error) = self.set_operand(inst_id, index, value) {
            tracing::warn!("failed to replace operand: {error}");
        }
    }

    pub fn erase_inst(&mut self, inst_id: InstId) {
        if let Err(error) = self.erase_instruction(inst_id) {
            tracing::warn!("failed to erase instruction {inst_id}: {error}");
        }
    }

    pub fn move_inst(&mut self, inst_id: InstId, block: BlockId, position: usize) {
        if let Err(error) = self.move_instruction(inst_id, block, position) {
            tracing::warn!("failed to move instruction {inst_id}: {error}");
        }
    }

    pub fn move_inst_before(&mut self, inst_id: InstId, block: BlockId, before: InstId) {
        let Some(target) = self.insts.get(&before) else {
            tracing::warn!(
                "cannot move instruction {inst_id}: anchor instruction {before} does not exist"
            );
            return;
        };

        if target.parent != block {
            tracing::warn!(
                "cannot move instruction {inst_id}: anchor {before} is not in block {block}"
            );
            return;
        }

        if inst_id == before {
            return;
        }

        let Some(mut position) = self
            .blocks
            .get(&block)
            .and_then(|bb| bb.insts.iter().position(|&candidate| candidate == before))
        else {
            tracing::warn!(
                "cannot move instruction {inst_id}: anchor {before} is absent from its parent block"
            );
            return;
        };

        if self
            .insts
            .get(&inst_id)
            .is_some_and(|inst| inst.parent == block)
        {
            let source_position = self.blocks[&block]
                .insts
                .iter()
                .position(|&candidate| candidate == inst_id);

            if source_position.is_some_and(|source| source < position) {
                position -= 1;
            }
        }

        self.move_inst(inst_id, block, position);
    }

    /// Replaces an instruction while preserving its ID, parent block and result value.
    ///
    /// The replacement is validated before any IR state is mutated. Operand use-def
    /// chains are updated and CFG edges are recomputed when replacing a terminator.
    pub fn replace_inst(&mut self, id: InstId, mut to: Inst) -> bool {
        let Some(old) = self.insts.get(&id).cloned() else {
            tracing::warn!("cannot replace missing instruction {id}");
            return false;
        };

        let Some(block) = self.blocks.get(&old.parent) else {
            tracing::warn!(
                "cannot replace instruction {id}: parent block {} does not exist",
                old.parent
            );
            return false;
        };

        if to.parent != old.parent {
            tracing::warn!(
                "cannot replace instruction {id}: replacement has a different parent block"
            );
            return false;
        }

        if !block.insts.contains(&id) {
            tracing::warn!("cannot replace instruction {id}: it is absent from its parent block");
            return false;
        }

        // The replacement must preserve the original SSA result.
        if old.result != to.result {
            tracing::warn!(
                "cannot replace instruction {id}: replacement must preserve its result value"
            );
            return false;
        }

        let old_is_terminator = old.kind.is_terminator();
        let new_is_terminator = to.kind.is_terminator();

        // Replacing a terminator with a regular instruction (or vice versa)
        // would invalidate the basic block structure.
        if old_is_terminator != new_is_terminator {
            tracing::warn!(
                "cannot replace instruction {id}: replacement must preserve terminator status"
            );
            return false;
        }

        if old_is_terminator && block.term != Some(id) {
            tracing::warn!(
                "cannot replace instruction {id}: terminator is inconsistent with its parent block"
            );
            return false;
        }

        // Validate the expected operand count.
        let expected_operands = match &to.kind {
            InstKind::Jump(target) => {
                let Some(target_block) = self.blocks.get(target) else {
                    tracing::warn!(
                        "cannot replace instruction {id}: target block {target} does not exist"
                    );
                    return false;
                };

                target_block.params.len()
            }

            InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let (Some(then_bb), Some(else_bb)) =
                    (self.blocks.get(then_block), self.blocks.get(else_block))
                else {
                    tracing::warn!(
                        "cannot replace instruction {id}: conditional branch target does not exist"
                    );
                    return false;
                };

                1 + then_bb.params.len() + else_bb.params.len()
            }

            InstKind::Ret => {
                if to.operands.len() > 1 {
                    tracing::warn!(
                        "cannot replace instruction {id}: Ret expects zero or one operands, got {}",
                        to.operands.len()
                    );
                    return false;
                }
                usize::MAX
            }

            _ => to.kind.operand_count(),
        };

        if expected_operands != usize::MAX && to.operands.len() != expected_operands {
            tracing::warn!(
                "cannot replace instruction {id}: {:?} expects {expected_operands} operands, got {}",
                to.kind,
                to.operands.len()
            );
            return false;
        }

        // Validate all operand references before modifying anything.
        for &operand in &to.operands {
            if !self.values.contains_key(&operand) {
                tracing::warn!(
                    "cannot replace instruction {id}: operand value {operand} does not exist"
                );
                return false;
            }
        }

        // Ensure the preserved result still belongs to this instruction.
        if let Some(result) = old.result {
            match self.values.get(&result) {
                Some(value) if value.def == id => {}
                _ => {
                    tracing::warn!(
                        "cannot replace instruction {id}: result value {result} is missing or has a different definition"
                    );
                    return false;
                }
            }
        }
        
        let old_cost = old.kind.cost();
        let new_cost = to.kind.cost();

        if new_cost > old_cost && !(old.kind.is_terminator() && to.kind.is_terminator()) {
            tracing::warn!(
                old_kind = ?old.kind,
                old_cost,
                new_kind = ?to.kind,
                new_cost,
                "replacement is more expensive"
            );
        }

        // Preserve the canonical parent.
        to.parent = old.parent;

        // Remove old operand-use records.
        // The index is important because an instruction can use the same value
        // multiple times.
        for (index, operand) in old.operands.iter().copied().enumerate() {
            if let Some(value) = self.values.get_mut(&operand) {
                value
                    .uses
                    .retain(|usage| !(usage.inst == id && usage.index == index as u32));
            }
        }

        // Replace the instruction without changing its identity.
        self.insts.insert(id, to.clone());

        // Register new operand-use records.
        for (index, operand) in to.operands.iter().copied().enumerate() {
            self.add_use(operand, id, index as u32);
        }

        // Terminator targets may have changed.
        if new_is_terminator {
            self.recompute_control_flow();
        }

        true
    }
}
