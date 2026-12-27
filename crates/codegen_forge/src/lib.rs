use std::collections::{HashMap, HashSet};

use fear::prelude::*;
use forge::ir::builder::{FunctionBuilder, SsaState};
use forge::ir::{
    BinaryOp, Block, CallConv as ForgeCallConv, FloatCC as ForgeFloatCC, IntCC as ForgeIntCC,
    MemFlags, Module as ForgeModule, UnaryOp,
};
use target_lexicon::Triple;

pub use forge;

#[derive(Debug)]
pub enum CodegenError {
    UnsupportedType(Type),
    UnsupportedOperation(String),
    InvalidIr(String),
    MissingValue(ValueId),
    MissingFunction(FuncId),
    MissingGlobal(GlobalId),
    InvalidAllocationSize,
    InvalidAlignment,
    Forge(String),
    InvalidSignature(String),
}

impl std::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedType(ty) => write!(f, "unsupported FEAR type: {ty:?}"),
            Self::UnsupportedOperation(op) => write!(f, "unsupported operation: {op}"),
            Self::InvalidIr(msg) => write!(f, "invalid FEAR IR: {msg}"),
            Self::MissingValue(id) => write!(f, "missing value: {id}"),
            Self::MissingFunction(id) => write!(f, "missing function: {id:?}"),
            Self::MissingGlobal(id) => write!(f, "missing global: {id:?}"),
            Self::InvalidAllocationSize => write!(f, "invalid allocation size"),
            Self::InvalidAlignment => write!(f, "invalid alignment"),
            Self::Forge(msg) => write!(f, "Forge error: {msg}"),
            Self::InvalidSignature(msg) => write!(f, "invalid function signature: {msg}"),
        }
    }
}
impl std::error::Error for CodegenError {}
type Result<T> = std::result::Result<T, CodegenError>;

fn forge_type(triple: &Triple, ty: Type) -> Result<forge::ir::Type> {
    match ty {
        Type::Int1 | Type::Int8 => Ok(forge::ir::Type::I8),
        Type::Int16 => Ok(forge::ir::Type::I16),
        Type::Int32 => Ok(forge::ir::Type::I32),
        Type::Int64 => Ok(forge::ir::Type::I64),
        Type::Float32 => Ok(forge::ir::Type::F32),
        Type::Float64 => Ok(forge::ir::Type::F64),
        Type::Pointer => pointer_type(triple),
        Type::Void => Err(CodegenError::UnsupportedType(ty)),
    }
}

fn pointer_type(triple: &Triple) -> Result<forge::ir::Type> {
    match triple.architecture.pointer_width() {
        Ok(target_lexicon::PointerWidth::U32) => Ok(forge::ir::Type::I32),
        Ok(target_lexicon::PointerWidth::U64) => Ok(forge::ir::Type::I64),
        _ => Err(CodegenError::UnsupportedOperation(format!(
            "unsupported pointer width for target {triple}"
        ))),
    }
}

fn forge_linkage(linkage: Linkage, is_definition: bool) -> forge::ir::Linkage {
    match (linkage, is_definition) {
        (Linkage::External, true) => forge::ir::Linkage::Export,
        (Linkage::External, false) => forge::ir::Linkage::Import,
        (Linkage::Internal, true) => forge::ir::Linkage::Local,
        (Linkage::Internal, false) => forge::ir::Linkage::Import,
        (Linkage::Weak, true) => forge::ir::Linkage::Weak,
        (Linkage::Weak, false) => forge::ir::Linkage::WeakImport,
    }
}

fn forge_call_conv(_triple: &Triple, cc: CallingConvention) -> Result<ForgeCallConv> {
    match cc {
        CallingConvention::C | CallingConvention::Fast => Ok(ForgeCallConv::Default),
        CallingConvention::SystemV => Ok(ForgeCallConv::SysV64),
        CallingConvention::MicrosoftAbi => Ok(ForgeCallConv::Win64),
    }
}

fn forge_signature(
    triple: &Triple,
    cc: CallingConvention,
    sig: &FunctionSignature,
) -> Result<forge::ir::Signature> {
    let mut params = Vec::new();
    for ty in &sig.params {
        params.push(forge::ir::AbiParam::new(forge_type(triple, *ty)?));
    }
    let returns = if sig.returns == Type::Void {
        Vec::new()
    } else {
        vec![forge::ir::AbiParam::new(forge_type(triple, sig.returns)?)]
    };
    Ok(forge::ir::Signature {
        params,
        returns,
        call_conv: forge_call_conv(triple, cc)?,
        variadic_from: None,
    })
}

fn forge_int_cc(cc: IntCmp) -> ForgeIntCC {
    match cc {
        IntCmp::Eq => ForgeIntCC::Eq,
        IntCmp::Ne => ForgeIntCC::Ne,
        IntCmp::Lt => ForgeIntCC::Slt,
        IntCmp::Le => ForgeIntCC::Sle,
        IntCmp::Gt => ForgeIntCC::Sgt,
        IntCmp::Ge => ForgeIntCC::Sge,
        IntCmp::ULt => ForgeIntCC::Ult,
        IntCmp::ULe => ForgeIntCC::Ule,
        IntCmp::UGt => ForgeIntCC::Ugt,
        IntCmp::UGe => ForgeIntCC::Uge,
    }
}

pub struct ForgeCodegen {
    pub triple: Triple,
    pub module: ForgeModule,
    functions: HashMap<FuncId, forge::ir::FuncId>,
    globals: HashMap<GlobalId, forge::ir::DataId>,
}

impl ForgeCodegen {
    pub fn new(name: &str, triple: Triple) -> Self {
        let mut module = ForgeModule::new();
        module.decls.ptr_32 =
            triple.architecture.pointer_width() == Ok(target_lexicon::PointerWidth::U32);
        module.decls.x86_64 = triple.architecture == target_lexicon::Architecture::X86_64;
        let _ = name;
        Self {
            triple,
            module,
            functions: HashMap::new(),
            globals: HashMap::new(),
        }
    }

    pub fn module(&self) -> &ForgeModule {
        &self.module
    }

    pub fn lower_module(&mut self, m: &fear::Module) -> Result<()> {
        for (&gid, global) in &m.globals {
            let kind = if global.tls {
                forge::ir::DataKind::ThreadLocal
            } else if global.initializer.is_none() {
                forge::ir::DataKind::Zeroed
            } else if global.writable {
                forge::ir::DataKind::Writable
            } else {
                forge::ir::DataKind::ReadOnly
            };
            let linkage = match global.linkage {
                Linkage::External if global.initializer.is_some() => forge::ir::Linkage::Export,
                Linkage::External => forge::ir::Linkage::Import,
                Linkage::Internal => forge::ir::Linkage::Local,
                Linkage::Weak => forge::ir::Linkage::Weak,
            };
            let did = self.module.declare_data(&global.symbol, linkage, kind);
            match &global.initializer {
                Some(GlobalConstant::Zeroinit) => self.module.decls.define_data(
                    did,
                    global.align.max(1) as u32,
                    vec![0; global.size],
                    vec![],
                ),
                Some(GlobalConstant::Bytes(bytes)) => self.module.decls.define_data(
                    did,
                    global.align.max(1) as u32,
                    bytes.clone(),
                    vec![],
                ),
                Some(GlobalConstant::CString(s)) => {
                    let mut bytes = s.as_bytes().to_vec();
                    bytes.push(0);
                    self.module
                        .decls
                        .define_data(did, global.align.max(1) as u32, bytes, vec![]);
                }
                None => {}
            }
            self.globals.insert(gid, did);
        }

        for (&fid, func) in &m.functions {
            let sig = forge_signature(&self.triple, func.calling_convention, &func.signature)?;
            let linkage = forge_linkage(func.linkage, func.is_definition());
            let did = self.module.declare_func(&func.name, sig, linkage);
            self.functions.insert(fid, did);
        }

        for (&fid, func) in &m.functions {
            if let Some(def) = func.definition() {
                self.lower_function(def, fid, func)?;
            }
        }

        tracing::trace!("\n\n{}\n\n", self.module);
        Ok(())
    }

    fn lower_function(&mut self, def: &FunctionDef, fid: FuncId, ir_func: &Function) -> Result<()> {
        let sig = forge_signature(&self.triple, ir_func.calling_convention, &ir_func.signature)?;

        let mut body = forge::ir::Function::new_with_ptr(
            &ir_func.name,
            sig,
            self.triple.architecture.pointer_width() == Ok(target_lexicon::PointerWidth::U32),
        );

        let mut ssa = SsaState::default();
        let mut bx = FunctionBuilder::new(&mut body, &mut ssa);

        let entry = def.entry();
        let block_ids: Vec<BlockId> = def.block_ids();

        if block_ids.is_empty() {
            return Err(CodegenError::InvalidIr(
                "function has no basic blocks".into(),
            ));
        }

        if !block_ids.contains(&entry) {
            return Err(CodegenError::InvalidIr("entry block does not exist".into()));
        }

        let entry_ir = def
            .block(entry)
            .ok_or_else(|| CodegenError::InvalidIr("missing entry block".into()))?;

        if entry_ir.params().len() != ir_func.signature.params.len() {
            return Err(CodegenError::InvalidIr(format!(
                "entry block has {} parameters, but function signature has {}",
                entry_ir.params().len(),
                ir_func.signature.params.len(),
            )));
        }

        let forge_entry = bx.create_block();

        let mut blocks = HashMap::<BlockId, Block>::with_capacity(block_ids.len());

        for &bid in &block_ids {
            blocks.insert(bid, bx.create_block());
        }

        let mut values = HashMap::<ValueId, forge::ir::Value>::new();

        for &bid in &block_ids {
            let block = def
                .block(bid)
                .ok_or_else(|| CodegenError::InvalidIr(format!("missing block {bid:?}")))?;

            let forge_block = blocks[&bid];

            for &param in block.params() {
                let ty = def.type_of(param);
                let forge_ty = forge_type(&self.triple, ty)?;

                let value = bx.append_block_param(forge_block, forge_ty);

                if values.insert(param, value).is_some() {
                    return Err(CodegenError::InvalidIr(format!(
                        "duplicate block parameter value {param}",
                    )));
                }
            }
        }

        let mut args = Vec::with_capacity(entry_ir.params().len());

        for (index, &param) in entry_ir.params().iter().enumerate() {
            let expected_ty = ir_func.signature.params[index];
            let actual_ty = def.type_of(param);

            if actual_ty != expected_ty {
                return Err(CodegenError::InvalidIr(format!(
                    "entry parameter {index} has type {actual_ty:?}, expected {expected_ty:?}",
                )));
            }

            let forge_ty = forge_type(&self.triple, actual_ty)?;
            let value = bx.append_block_param(forge_entry, forge_ty);

            args.push(value);
        }

        bx.switch_to_block(forge_entry);
        bx.jump(blocks[&entry], &args);

        let mut order = def.compute_rpo();
        let mut visited: HashSet<BlockId> = order.iter().copied().collect();

        for &bid in &block_ids {
            if visited.insert(bid) {
                order.push(bid);
            }
        }

        for &bid in &block_ids {
            let block = def.block(bid).unwrap();

            for &iid in block.insts() {
                let inst = def.inst(iid).unwrap();

                match inst.kind() {
                    InstKind::Jump(target) => {
                        let target_block = def.block(*target).unwrap();

                        if inst.operands().len() != target_block.params().len() {
                            return Err(CodegenError::InvalidIr(format!(
                                "jump from {bid:?} to {target:?}: \
                         {} arguments, but target expects {} parameters",
                                inst.operands().len(),
                                target_block.params().len(),
                            )));
                        }
                    }
                    InstKind::JumpIf {
                        then_block,
                        else_block,
                    } => {
                        let (_, then_args, else_args) =
                            def.jumpif_params(inst).ok_or_else(|| {
                                CodegenError::InvalidIr("invalid jumpif parameters".into())
                            })?;

                        let then_params = def.block(*then_block).unwrap().params().len();
                        let else_params = def.block(*else_block).unwrap().params().len();

                        if then_args.len() != then_params {
                            return Err(CodegenError::InvalidIr(format!(
                                "jumpif from {bid:?} to {then_block:?}: \
                         {} arguments, expected {}",
                                then_args.len(),
                                then_params,
                            )));
                        }

                        if else_args.len() != else_params {
                            return Err(CodegenError::InvalidIr(format!(
                                "jumpif from {bid:?} to {else_block:?}: \
                         {} arguments, expected {}",
                                else_args.len(),
                                else_params,
                            )));
                        }
                    }
                    _ => {}
                }
            }
        }

        for bid in order {
            let block = def
                .block(bid)
                .ok_or_else(|| CodegenError::InvalidIr(format!("missing block {bid:?}")))?;

            let forge_block = *blocks.get(&bid).ok_or_else(|| {
                CodegenError::InvalidIr(format!("no Forge block mapped for {bid:?}",))
            })?;

            bx.switch_to_block(forge_block);

            for &iid in block.insts() {
                let inst = def.inst(iid).ok_or_else(|| {
                    CodegenError::InvalidIr(format!("missing instruction {iid:?}"))
                })?;

                lower_inst(
                    def,
                    inst,
                    &mut bx,
                    &mut values,
                    &blocks,
                    &mut self.module,
                    &self.functions,
                    &self.globals,
                    &self.triple,
                )?;
            }
        }

        bx.finalize();

        let fgid = *self
            .functions
            .get(&fid)
            .ok_or(CodegenError::MissingFunction(fid))?;

        self.module.define_func(fgid, body);

        Ok(())
    }

    pub fn emit(&mut self, opt_level: OptLevel) -> Result<Vec<u8>> {
        let forge_opt = match opt_level {
            OptLevel::None => forge::OptLevel::O0,
            OptLevel::Basic => forge::OptLevel::O1,
            OptLevel::Standard => forge::OptLevel::O2,
            OptLevel::Aggressive => forge::OptLevel::O3,
        };
        let options = forge::CompileOptions {
            triple: self.triple.to_string(),
            opt_level: forge_opt,
            verify: true,
            ..Default::default()
        };
        forge::compile_module(std::mem::take(&mut self.module), &options)
            .map_err(|e| CodegenError::Forge(e.to_string()))
    }

    pub fn get_module(&self) -> &ForgeModule {
        &self.module
    }
}

fn get_operand(
    def: &FunctionDef,
    v: ValueId,
    values: &HashMap<ValueId, forge::ir::Value>,
    bx: &mut FunctionBuilder,
    triple: &Triple,
) -> Result<forge::ir::Value> {
    if let Some(&value) = values.get(&v) {
        return Ok(value);
    }
    if let Some(n) = def.int_const(v) {
        let ty = def.type_of(v);
        let forge_ty = forge_type(triple, ty)?;
        let value = normalize_integer(n, ty)?;

        return Ok(bx.iconst(forge_ty, value));
    }
    if let Some(n) = def.float_const_bits(v) {
        let ty = forge_type(triple, def.type_of(v))?;
        return Ok(bx.fconst_bits(ty, n));
    }
    Err(CodegenError::MissingValue(v))
}

fn normalize_integer(value: i64, ty: Type) -> Result<i64> {
    let bits = match ty {
        Type::Int1 => 1,
        Type::Int8 => 8,
        Type::Int16 => 16,
        Type::Int32 => 32,
        Type::Int64 => 64,
        _ => return Err(CodegenError::UnsupportedType(ty)),
    };

    if bits == 64 {
        return Ok(value);
    }

    let mask = (1u64 << bits) - 1;
    Ok((value as u64 & mask) as i64)
}

#[allow(unused, clippy::too_many_arguments)]
fn lower_inst(
    def: &FunctionDef,
    inst: &Inst,
    bx: &mut FunctionBuilder,
    values: &mut HashMap<ValueId, forge::ir::Value>,
    blocks: &HashMap<BlockId, Block>,
    module: &mut ForgeModule,
    functions: &HashMap<FuncId, forge::ir::FuncId>,
    globals: &HashMap<GlobalId, forge::ir::DataId>,
    triple: &Triple,
) -> Result<()> {
    let mut pending_values = values.clone();
    let mut store_result = |v: forge::ir::Value| -> Result<()> {
        if let Some(id) = inst.result_value() {
            pending_values.insert(id, v);
        }
        Ok(())
    };

    match inst.kind() {
        InstKind::IConst(n) => {
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("iconst without result".into()))?;

            let ty = def.type_of(id);
            let forge_ty = forge_type(triple, ty)?;
            let value = normalize_integer(*n, ty)?;

            store_result(bx.iconst(forge_ty, value))?;
        }
        InstKind::FConst(bits) => {
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("fconst without result".into()))?;
            let ty = forge_type(triple, def.type_of(id))?;
            store_result(bx.fconst_bits(ty, *bits))?;
        }
        InstKind::Add => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Iadd)?;
            store_result(r)?;
        }
        InstKind::Sub => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Isub)?;
            store_result(r)?;
        }
        InstKind::Mul => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Imul)?;
            store_result(r)?;
        }
        InstKind::Div { signed: true } => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Sdiv)?;
            store_result(r)?;
        }
        InstKind::Div { signed: false } => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Udiv)?;
            store_result(r)?;
        }
        InstKind::Rem { signed: true } => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Srem)?;
            store_result(r)?;
        }
        InstKind::Rem { signed: false } => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Urem)?;
            store_result(r)?;
        }
        InstKind::Neg => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Ineg, bx.ty(v), v))?;
        }
        InstKind::FAdd => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Fadd)?;
            store_result(r)?;
        }
        InstKind::FSub => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Fsub)?;
            store_result(r)?;
        }
        InstKind::FMul => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Fmul)?;
            store_result(r)?;
        }
        InstKind::FDiv => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Fdiv)?;
            store_result(r)?;
        }
        InstKind::FRem => {
            let a = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let b = get_operand(def, inst.operands()[1], values, bx, triple)?;
            let ty = bx.ty(a);
            let name = if ty == forge::ir::Type::F32 {
                "fmodf"
            } else {
                "fmod"
            };
            let sig = forge::ir::Signature::new(&[ty, ty], &[ty]);
            let fid = module.declare_func(name, sig, forge::ir::Linkage::Import);
            let call = bx.call(fid, &[a, b], &[ty]);
            store_result(bx.func.result(call, 0))?;
        }
        InstKind::FNeg => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Fneg, bx.ty(v), v))?;
        }
        InstKind::Clz => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Clz, bx.ty(v), v))?;
        }
        InstKind::Ctz => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Ctz, bx.ty(v), v))?;
        }
        InstKind::Popcnt => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Popcnt, bx.ty(v), v))?;
        }
        InstKind::BSwap => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Bswap, bx.ty(v), v))?;
        }
        InstKind::Not => {
            let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
            store_result(bx.unary(UnaryOp::Bnot, bx.ty(v), v))?;
        }
        InstKind::And => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Band)?;
            store_result(r)?;
        }
        InstKind::Or => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Bor)?;
            store_result(r)?;
        }
        InstKind::Xor => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Bxor)?;
            store_result(r)?;
        }
        InstKind::LShl => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Ishl)?;
            store_result(r)?;
        }
        InstKind::LShr => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Ushr)?;
            store_result(r)?;
        }
        InstKind::AShr => {
            let r = bin(def, inst, bx, values, triple, BinaryOp::Sshr)?;
            store_result(r)?;
        }
        InstKind::Cmp(cc) => {
            let a = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let b = get_operand(def, inst.operands()[1], values, bx, triple)?;
            store_result(bx.icmp(forge_int_cc(*cc), a, b))?;
        }
        InstKind::FCmp(cc) => {
            let a = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let b = get_operand(def, inst.operands()[1], values, bx, triple)?;

            let v = match cc {
                FloatCmp::Ord => bx.fcmp(ForgeFloatCC::Ord, a, b),
                FloatCmp::Uno => bx.fcmp(ForgeFloatCC::Uno, a, b),
                FloatCmp::OEq => bx.fcmp(ForgeFloatCC::Eq, a, b),
                FloatCmp::ONe => {
                    let ord = bx.fcmp(ForgeFloatCC::Ord, a, b);
                    let ne = bx.fcmp(ForgeFloatCC::Ne, a, b);
                    bx.band(ord, ne)
                }
                FloatCmp::OLt => bx.fcmp(ForgeFloatCC::Lt, a, b),
                FloatCmp::OLe => bx.fcmp(ForgeFloatCC::Le, a, b),
                FloatCmp::OGt => bx.fcmp(ForgeFloatCC::Gt, a, b),
                FloatCmp::OGe => bx.fcmp(ForgeFloatCC::Ge, a, b),
                FloatCmp::UEq => {
                    let uno = bx.fcmp(ForgeFloatCC::Uno, a, b);
                    let eq = bx.fcmp(ForgeFloatCC::Eq, a, b);
                    bx.bor(uno, eq)
                }
                FloatCmp::UNe => bx.fcmp(ForgeFloatCC::Ne, a, b),
                FloatCmp::ULt => {
                    let uno = bx.fcmp(ForgeFloatCC::Uno, a, b);
                    let lt = bx.fcmp(ForgeFloatCC::Lt, a, b);
                    bx.bor(uno, lt)
                }
                FloatCmp::ULe => {
                    let uno = bx.fcmp(ForgeFloatCC::Uno, a, b);
                    let le = bx.fcmp(ForgeFloatCC::Le, a, b);
                    bx.bor(uno, le)
                }
                FloatCmp::UGt => {
                    let uno = bx.fcmp(ForgeFloatCC::Uno, a, b);
                    let gt = bx.fcmp(ForgeFloatCC::Gt, a, b);
                    bx.bor(uno, gt)
                }
                FloatCmp::UGe => {
                    let uno = bx.fcmp(ForgeFloatCC::Uno, a, b);
                    let ge = bx.fcmp(ForgeFloatCC::Ge, a, b);
                    bx.bor(uno, ge)
                }
            };

            store_result(v)?;
        }
        InstKind::Alloca(ty) => {
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("alloca without result".into()))?;
            let size =
                u32::try_from(ty.size(triple)).map_err(|_| CodegenError::InvalidAllocationSize)?;
            let align =
                u32::try_from(ty.align(triple)).map_err(|_| CodegenError::InvalidAlignment)?;
            if !align.is_power_of_two() {
                return Err(CodegenError::InvalidAlignment);
            }
            let slot = bx.func.create_stack_slot(size, align);
            store_result(bx.stack_addr(slot, 0))?;
        }
        InstKind::NAlloca(ty, count) => {
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("nalloca without result".into()))?;
            let elem =
                u32::try_from(ty.size(triple)).map_err(|_| CodegenError::InvalidAllocationSize)?;
            let count = u32::try_from(*count).map_err(|_| CodegenError::InvalidAllocationSize)?;
            let size = elem
                .checked_mul(count)
                .ok_or(CodegenError::InvalidAllocationSize)?;
            let align =
                u32::try_from(ty.align(triple)).map_err(|_| CodegenError::InvalidAlignment)?;
            let slot = bx.func.create_stack_slot(size, align);
            store_result(bx.stack_addr(slot, 0))?;
        }
        InstKind::Load { volatile } => {
            let p = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("load without result".into()))?;
            let ty = forge_type(triple, def.type_of(id))?;
            let mut flags = MemFlags::default();
            if *volatile {
                flags = MemFlags(MemFlags::VOLATILE.0)
            }
            store_result(bx.load(ty, flags, p, 0))?;
        }
        InstKind::Store { volatile } => {
            let p = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let v = get_operand(def, inst.operands()[1], values, bx, triple)?;
            let mut flags = MemFlags::default();
            if *volatile {
                flags = MemFlags(MemFlags::VOLATILE.0)
            }
            bx.store(flags, v, p, 0);
        }
        InstKind::PtrOffset => {
            let b = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let o = get_operand(def, inst.operands()[1], values, bx, triple)?;
            let o = bx.int_cast(o, pointer_type(triple)?, true);
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("ptroffset without result".into()))?;
            store_result(bx.iadd(b, o))?;
        }
        InstKind::ElementPtr(ty) => {
            let b = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let o = get_operand(def, inst.operands()[1], values, bx, triple)?;
            let o = bx.int_cast(o, pointer_type(triple)?, true);
            let scale = bx.iconst(pointer_type(triple)?, ty.size(triple) as i64);
            let off = bx.imul(o, scale);
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("elementptr without result".into()))?;
            store_result(bx.iadd(b, off))?;
        }
        InstKind::Call(fid) => {
            let target = *functions
                .get(fid)
                .ok_or(CodegenError::MissingFunction(*fid))?;
            let args = inst
                .operands()
                .iter()
                .map(|&v| get_operand(def, v, values, bx, triple))
                .collect::<Result<Vec<_>>>()?;
            let ret = module
                .decls
                .func(target)
                .sig
                .returns
                .iter()
                .map(|p| p.ty)
                .collect::<Vec<_>>();
            let call = bx.call(target, &args, &ret);
            if let Some(id) = inst.result_value() {
                if ret.len() == 1 {
                    store_result(bx.func.result(call, 0))?;
                } else if ret.len() != 0 {
                    return Err(CodegenError::InvalidSignature(format!(
                        "unsupported multi-value call {}",
                        ret.len()
                    )));
                } else {
                    return Err(CodegenError::InvalidSignature(
                        "call result exists but callee returns void".into(),
                    ));
                }
            }
        }
        InstKind::CallIndirect(sig, cc) => {
            let (&callee, rest) = inst
                .operands()
                .split_first()
                .ok_or_else(|| CodegenError::InvalidIr("indirect call has no callee".into()))?;
            let callee = get_operand(def, callee, values, bx, triple)?;
            let args = rest
                .iter()
                .map(|&v| get_operand(def, v, values, bx, triple))
                .collect::<Result<Vec<_>>>()?;
            let fsig = forge_signature(triple, *cc, sig)?;
            let sref = bx.func.import_signature(fsig.clone());
            let call = bx.call_indirect(sref, callee, &args);
            if let Some(id) = inst.result_value() {
                if fsig.returns.len() == 1 {
                    store_result(bx.func.result(call, 0))?;
                } else if fsig.returns.len() != 0 {
                    return Err(CodegenError::InvalidSignature(format!(
                        "unsupported multi-value indirect call"
                    )));
                } else {
                    return Err(CodegenError::InvalidSignature(
                        "indirect call result exists but callee returns void".into(),
                    ));
                }
            }
        }
        InstKind::Cast(kind) => {
            let src = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("cast without result".into()))?;
            let dst = forge_type(triple, def.type_of(id))?;
            let src_ty = def.type_of(inst.operands()[0]);
            let v = lower_cast(*kind, src, src_ty, dst, bx)?;
            store_result(v)?;
        }
        InstKind::Jump(target) => {
            let target = blocks
                .get(target)
                .copied()
                .ok_or_else(|| CodegenError::InvalidIr("unknown jump target".into()))?;
            let args = inst
                .operands()
                .iter()
                .map(|&v| get_operand(def, v, values, bx, triple))
                .collect::<Result<Vec<_>>>()?;
            bx.jump(target, &args);
        }
        InstKind::JumpIf {
            then_block,
            else_block,
        } => {
            let (cond, then_args, else_args) = def
                .jumpif_params(inst)
                .ok_or_else(|| CodegenError::InvalidIr("invalid jumpif parameters".into()))?;
            let cond = get_operand(def, cond, values, bx, triple)?;
            let thenb = blocks
                .get(then_block)
                .copied()
                .ok_or_else(|| CodegenError::InvalidIr("unknown then block".into()))?;
            let elseb = blocks
                .get(else_block)
                .copied()
                .ok_or_else(|| CodegenError::InvalidIr("unknown else block".into()))?;
            let ta = then_args
                .iter()
                .map(|&v| get_operand(def, v, values, bx, triple))
                .collect::<Result<Vec<_>>>()?;
            let ea = else_args
                .iter()
                .map(|&v| get_operand(def, v, values, bx, triple))
                .collect::<Result<Vec<_>>>()?;
            bx.brif(cond, thenb, &ta, elseb, &ea);
        }
        InstKind::Ret => {
            if inst.operands().is_empty() {
                bx.ret(&[])
            } else {
                let v = get_operand(def, inst.operands()[0], values, bx, triple)?;
                bx.ret(&[v])
            }
        }
        InstKind::Unreachable => {
            bx.trap(1);
        }
        InstKind::Undef => {
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("undef without result".into()))?;
            let ty = def.type_of(id);
            let v = match ty {
                Type::Float32 => bx.f32const(0.0),
                Type::Float64 => bx.f64const(0.0),
                Type::Pointer => bx.iconst(pointer_type(triple)?, 0),
                ty if ty.is_integer() => bx.iconst(forge_type(triple, ty)?, 0),
                ty => return Err(CodegenError::UnsupportedType(ty)),
            };
            store_result(v)?;
        }
        InstKind::Select => {
            let c = get_operand(def, inst.operands()[0], values, bx, triple)?;
            let a = get_operand(def, inst.operands()[1], values, bx, triple)?;
            let b = get_operand(def, inst.operands()[2], values, bx, triple)?;
            store_result(bx.select(c, a, b))?;
        }
        InstKind::GlobalAddr(gid) => {
            let did = *globals.get(gid).ok_or(CodegenError::MissingGlobal(*gid))?;
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("globaladdr without result".into()))?;
            store_result(bx.symbol_addr(forge::ir::Symbol::Data(did), 0))?;
        }
        InstKind::FuncAddr(fid) => {
            let target = *functions
                .get(fid)
                .ok_or(CodegenError::MissingFunction(*fid))?;
            let id = inst
                .result_value()
                .ok_or_else(|| CodegenError::InvalidIr("funcaddr without result".into()))?;
            store_result(bx.symbol_addr(forge::ir::Symbol::Func(target), 0))?;
        }
        InstKind::DebugTrap => {
            tracing::warn!(
                "debugtrap instruction are not supported with `forge` backend, ignoring"
            );
        }
    }
    *values = pending_values;
    Ok(())
}

fn bin(
    def: &FunctionDef,
    inst: &Inst,
    bx: &mut FunctionBuilder,
    values: &HashMap<ValueId, forge::ir::Value>,
    triple: &Triple,
    op: BinaryOp,
) -> Result<forge::ir::Value> {
    let a = get_operand(def, inst.operands()[0], values, bx, triple)?;
    let b = get_operand(def, inst.operands()[1], values, bx, triple)?;
    Ok(bx.binary(op, a, b))
}

fn lower_cast(
    kind: CastKind,
    src: forge::ir::Value,
    src_ty: Type,
    dst: forge::ir::Type,
    bx: &mut FunctionBuilder,
) -> Result<forge::ir::Value> {
    match kind {
        CastKind::Zext => Ok(bx.int_cast(src, dst, false)),
        CastKind::Sext => Ok(bx.int_cast(src, dst, true)),
        CastKind::Trunc => Ok(bx.int_cast(src, dst, false)),
        CastKind::Bitcast => Ok(bx.unary(UnaryOp::Bitcast, dst, src)),
        CastKind::SIToFP => Ok(bx.unary(UnaryOp::SToF, dst, src)),
        CastKind::UIToFP => Ok(bx.unary(UnaryOp::UToF, dst, src)),
        CastKind::FPToSI => Ok(bx.unary(UnaryOp::FToSSat, dst, src)),
        CastKind::FPToUI => Ok(bx.unary(UnaryOp::FToUSat, dst, src)),
        CastKind::FPromote => Ok(bx.unary(UnaryOp::FPromote, dst, src)),
        CastKind::FTrunc => Ok(bx.unary(UnaryOp::FDemote, dst, src)),
        CastKind::IntToPtr | CastKind::PtrToInt => Ok(bx.int_cast(src, dst, src_ty.is_integer())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_x86_64_object_for_simple_return() {
        let mut def = FunctionDef::new();
        let entry = def.entry();
        let value = def.make_int_const(entry, Type::Int64, 42);
        def.make_ret(entry, Some(value));

        let func = Function::define(
            "fear_forge_test",
            FunctionSignature::new(vec![], Type::Int64),
            Linkage::External,
            CallingConvention::C,
            def,
        );
        let mut module = fear::Module::new("forge-test");
        module.add_function(func);

        let triple: Triple = "x86_64-unknown-linux-gnu".parse().unwrap();
        let mut codegen = ForgeCodegen::new(&module.name, triple);
        codegen.lower_module(&module).unwrap();
        let object = codegen.emit(OptLevel::Standard).unwrap();
        assert!(object.starts_with(b"\x7fELF"));
    }
}
