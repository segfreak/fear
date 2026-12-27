use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use bimap::BiHashMap;
use cranelift::codegen::{
    ir::{BlockArg, Function, LibCall, UserFuncName},
    isa::{CallConv, TargetIsa},
};
use cranelift::prelude::InstBuilder;
use cranelift_codegen::ir::{MemFlagsData, TrapCode};
use cranelift_module::{DataDescription, DataId, Linkage as CLinkage};
use target_lexicon::Triple;

use fear::prelude::*;

pub use cranelift;
pub use cranelift_module;
pub use cranelift_native;

#[cfg(feature = "jit")]
pub use cranelift_jit::JITModule;

#[cfg(feature = "aot")]
pub use cranelift_object::ObjectModule;

#[cfg(feature = "aot")]
use cranelift_object::{ObjectBuilder, ObjectProduct};

#[cfg(feature = "jit")]
use cranelift_jit::JITBuilder;

type ClValue = cranelift::prelude::Value;
type ClBlock = cranelift::prelude::Block;
type ClFuncRef = cranelift::codegen::ir::FuncRef;
type ClGlobalValue = cranelift::codegen::ir::GlobalValue;
type ClSignature = cranelift::prelude::Signature;
type ClType = cranelift::prelude::types::Type;

#[derive(Debug)]
pub enum CodegenError {
    UnsupportedType(Type),
    UnsupportedOperation(&'static str),
    InvalidIr(String),
    MissingValue(ValueId),
    MissingFunction(FuncId),
    MissingGlobal(GlobalId),
    InvalidAlignment(u32),
    InvalidAllocationSize,
    InvalidSignature(String),
    Cranelift(String),
}

impl std::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedType(ty) => {
                write!(f, "unsupported FEAR type: {ty:?}")
            }
            Self::UnsupportedOperation(op) => {
                write!(f, "unsupported operation: {op}")
            }
            Self::InvalidIr(msg) => write!(f, "invalid FEAR IR: {msg}"),
            Self::MissingValue(id) => write!(f, "missing value: {id}"),
            Self::MissingFunction(id) => {
                write!(f, "missing function: {id:?}")
            }
            Self::MissingGlobal(id) => {
                write!(f, "missing global: {id:?}")
            }
            Self::InvalidAlignment(align) => {
                write!(f, "invalid alignment: {align}")
            }
            Self::InvalidAllocationSize => {
                write!(f, "invalid allocation size")
            }
            Self::InvalidSignature(msg) => {
                write!(f, "invalid function signature: {msg}")
            }
            Self::Cranelift(msg) => write!(f, "Cranelift error: {msg}"),
        }
    }
}

impl std::error::Error for CodegenError {}

type Result<T> = std::result::Result<T, CodegenError>;

fn select_int(width: u8) -> Result<ClType> {
    use cranelift::prelude::types::*;

    match width {
        8 => Ok(I8),
        16 => Ok(I16),
        32 => Ok(I32),
        64 => Ok(I64),
        128 => Ok(I128),
        _ => Err(CodegenError::UnsupportedOperation(
            "unsupported integer width",
        )),
    }
}

fn map_type(triple: &Triple, ty: fear::prelude::Type) -> Result<ClType> {
    use cranelift::prelude::types::*;

    match ty {
        fear::prelude::Type::Int1 | fear::prelude::Type::Int8 => Ok(I8),
        fear::prelude::Type::Int16 => Ok(I16),
        fear::prelude::Type::Int32 => Ok(I32),
        fear::prelude::Type::Int64 => Ok(I64),
        fear::prelude::Type::Float32 => Ok(F32),
        fear::prelude::Type::Float64 => Ok(F64),
        fear::prelude::Type::Pointer => {
            let bits = ty.bitwidth(triple);
            select_int(bits as u8)
        }
        fear::prelude::Type::Void => Err(CodegenError::UnsupportedType(ty)),
    }
}

fn pointer_type(triple: &Triple) -> Result<ClType> {
    map_type(triple, Type::Pointer)
}

fn validate_alignment(align: u32) -> Result<u8> {
    if align == 0 || !align.is_power_of_two() {
        return Err(CodegenError::InvalidAlignment(align));
    }

    Ok(align.trailing_zeros() as u8)
}

fn map_global_linkage(global: &fear::Global) -> CLinkage {
    match (&global.linkage, global.is_defined()) {
        (Linkage::External, true) => CLinkage::Export,
        (Linkage::External, false) => CLinkage::Import,

        (Linkage::Internal, true) => CLinkage::Local,
        (Linkage::Internal, false) => CLinkage::Import,

        (Linkage::Weak, true) => CLinkage::Preemptible,
        (Linkage::Weak, false) => CLinkage::Import,
    }
}

fn map_linkage(func: &fear::Function) -> CLinkage {
    match (&func.linkage, func.is_definition()) {
        (Linkage::External, true) => CLinkage::Export,
        (Linkage::External, false) => CLinkage::Import,

        (Linkage::Internal, true) => CLinkage::Local,
        (Linkage::Internal, false) => CLinkage::Import,

        (Linkage::Weak, true) => CLinkage::Preemptible,
        (Linkage::Weak, false) => CLinkage::Import,
    }
}

fn map_int_cond(kind: IntCmp) -> cranelift::prelude::IntCC {
    use cranelift::prelude::IntCC;

    match kind {
        IntCmp::Eq => IntCC::Equal,
        IntCmp::Ne => IntCC::NotEqual,
        IntCmp::Lt => IntCC::SignedLessThan,
        IntCmp::Le => IntCC::SignedLessThanOrEqual,
        IntCmp::Gt => IntCC::SignedGreaterThan,
        IntCmp::Ge => IntCC::SignedGreaterThanOrEqual,
        IntCmp::ULt => IntCC::UnsignedLessThan,
        IntCmp::ULe => IntCC::UnsignedLessThanOrEqual,
        IntCmp::UGt => IntCC::UnsignedGreaterThan,
        IntCmp::UGe => IntCC::UnsignedGreaterThanOrEqual,
    }
}

fn map_float_cond(kind: FloatCmp) -> Option<cranelift::prelude::FloatCC> {
    use cranelift::prelude::FloatCC;

    match kind {
        FloatCmp::OEq => Some(FloatCC::Equal),
        FloatCmp::ONe => Some(FloatCC::NotEqual),
        FloatCmp::OLt => Some(FloatCC::LessThan),
        FloatCmp::OLe => Some(FloatCC::LessThanOrEqual),
        FloatCmp::OGt => Some(FloatCC::GreaterThan),
        FloatCmp::OGe => Some(FloatCC::GreaterThanOrEqual),

        FloatCmp::UEq => Some(FloatCC::UnorderedOrEqual),
        FloatCmp::UNe => None,
        FloatCmp::ULt => Some(FloatCC::UnorderedOrLessThan),
        FloatCmp::ULe => Some(FloatCC::UnorderedOrLessThanOrEqual),
        FloatCmp::UGt => Some(FloatCC::UnorderedOrGreaterThan),
        FloatCmp::UGe => Some(FloatCC::UnorderedOrGreaterThanOrEqual),

        FloatCmp::Ord => Some(FloatCC::Ordered),
        FloatCmp::Uno => Some(FloatCC::Unordered),
    }
}

pub struct CraneliftCodegen<M: cranelift_module::Module> {
    pub triple: Triple,
    pub module: M,

    functions: HashMap<FuncId, cranelift_module::FuncId>,
    function_names: BiHashMap<FuncId, String>,
    defined_functions: Vec<FuncId>,

    globals: HashMap<GlobalId, DataId>,
}

#[cfg(feature = "jit")]
impl std::fmt::Debug for CraneliftCodegen<JITModule> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CraneliftCodegen<JITModule>")
            .field("triple", &self.triple)
            .field("functions", &self.functions)
            .field("function_names", &self.function_names)
            .finish()
    }
}

#[cfg(feature = "aot")]
impl std::fmt::Debug for CraneliftCodegen<ObjectModule> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CraneliftCodegen<ObjectModule>")
            .field("triple", &self.triple)
            .field("functions", &self.functions)
            .field("function_names", &self.function_names)
            .finish()
    }
}

#[cfg(feature = "aot")]
impl CraneliftCodegen<ObjectModule> {
    pub fn new_aot(
        name: &str,
        triple: Triple,
        isa: Arc<dyn TargetIsa>,
        libcall_names: Box<dyn Fn(LibCall) -> String + Send + Sync>,
    ) -> Self {
        let builder = ObjectBuilder::new(isa, name, libcall_names)
            .expect("failed to create Cranelift object builder");

        Self::from_module(triple, ObjectModule::new(builder))
    }

    pub fn finish(self) -> ObjectProduct {
        self.module.finish()
    }

    pub fn emit(self) -> Vec<u8> {
        self.finish().emit().expect("failed to emit object file")
    }
}

#[cfg(feature = "jit")]
impl CraneliftCodegen<JITModule> {
    pub fn new_jit(
        triple: Triple,
        isa: Arc<dyn TargetIsa>,
        libcall_names: Box<dyn Fn(LibCall) -> String + Send + Sync>,
    ) -> Self {
        let builder = JITBuilder::with_isa(isa, libcall_names);
        Self::from_module(triple, JITModule::new(builder))
    }

    pub fn new_jit_with_symbol_lookup(
        triple: Triple,
        isa: Arc<dyn TargetIsa>,
        libcall_names: Box<dyn Fn(LibCall) -> String + Send + Sync>,
        lookup: Box<dyn Fn(&str) -> Option<*const u8> + Send>,
    ) -> Self {
        let mut builder = JITBuilder::with_isa(isa, libcall_names);
        builder.symbol_lookup_fn(lookup);

        Self::from_module(triple, JITModule::new(builder))
    }

    pub fn finalize(&mut self) {
        self.module
            .finalize_definitions()
            .expect("failed to finalize Cranelift definitions");

        let defined: HashSet<_> = self.defined_functions.iter().copied().collect();

        tracing::debug!("finalizing {} functions", defined.len());

        for (&fear_id, &cl_id) in &self.functions {
            if !defined.contains(&fear_id) {
                tracing::trace!(
                    "import {} : f{:?} : {:?}",
                    self.function_names
                        .get_by_left(&fear_id)
                        .map(String::as_str)
                        .unwrap_or("<unnamed>"),
                    fear_id,
                    cl_id,
                );

                continue;
            }

            let ptr = self.module.get_finalized_function(cl_id);

            tracing::debug!(
                "def {} : f{:?} : {:?} : {:p}",
                self.function_names
                    .get_by_left(&fear_id)
                    .map(String::as_str)
                    .unwrap_or("<unnamed>"),
                fear_id,
                cl_id,
                ptr
            );
        }
    }

    pub fn get_function_ptr(&self, fid: FuncId) -> *const u8 {
        let cl_fid = self.func_id(fid).expect("unknown fear function id");

        self.module.get_finalized_function(cl_fid)
    }
}

impl<M: cranelift_module::Module> CraneliftCodegen<M> {
    fn from_module(triple: Triple, module: M) -> Self {
        Self {
            triple,
            module,
            functions: HashMap::new(),
            function_names: BiHashMap::new(),
            defined_functions: Vec::new(),
            globals: HashMap::new(),
        }
    }

    pub fn get_module(&self) -> &M {
        &self.module
    }

    pub fn get_module_mut(&mut self) -> &mut M {
        &mut self.module
    }

    pub fn into_module(self) -> M {
        self.module
    }

    pub fn func_id(&self, fid: FuncId) -> Option<cranelift_module::FuncId> {
        self.functions.get(&fid).copied()
    }

    pub fn func_name_by_id(&self, fid: FuncId) -> Option<&String> {
        self.function_names.get_by_left(&fid)
    }

    pub fn func_id_by_name(&self, name: &str) -> Option<FuncId> {
        self.function_names.get_by_right(name).copied()
    }

    fn encode_global(global: &fear::Global) -> Result<Box<[u8]>> {
        let size = global.size;

        let mut bytes = match global.initializer.as_ref() {
            Some(fear::GlobalConstant::Zeroinit) => vec![0; size],

            Some(fear::GlobalConstant::Bytes(data)) => data.clone(),

            Some(fear::GlobalConstant::CString(value)) => {
                let mut data = value.as_bytes().to_vec();

                if !data.ends_with(&[0]) {
                    data.push(0);
                }

                data
            }

            None => {
                return Err(CodegenError::InvalidIr(format!(
                    "defined global '{}' has no initializer",
                    global.symbol
                )));
            }
        };

        if bytes.len() > size {
            return Err(CodegenError::InvalidIr(format!(
                "initializer of '{}' exceeds declared size",
                global.symbol
            )));
        }

        bytes.resize(size, 0);
        Ok(bytes.into_boxed_slice())
    }

    fn declare_global(&mut self, gid: GlobalId, global: &fear::Global) -> Result<()> {
        validate_alignment(global.align as u32)?;

        let data_id = self
            .module
            .declare_data(
                &global.symbol,
                map_global_linkage(global),
                global.writable,
                global.tls,
            )
            .map_err(|e| CodegenError::Cranelift(e.to_string()))?;

        self.globals.insert(gid, data_id);

        if !global.is_defined() {
            return Ok(());
        }

        let mut desc = DataDescription::new();
        desc.define(Self::encode_global(global)?);
        desc.set_align(global.align as u64);

        self.module
            .define_data(data_id, &desc)
            .map_err(|e| CodegenError::Cranelift(e.to_string()))?;

        tracing::debug!("declared global '{}' (gid={})", global.symbol, gid);

        Ok(())
    }

    pub fn lower_module(&mut self, m: &fear::Module) -> Result<()> {
        for (&gid, global) in m.globals.iter() {
            self.declare_global(gid, global)?;
        }

        for (fid, _) in m.iter_functions() {
            self.declare_function(m, fid)?;
        }

        for (fid, func) in m.iter_functions() {
            if func.is_definition() {
                if let Err(e) = self.lower_function(m, fid) {
                    tracing::error!("error while lowering function {}: {e:?}", func.name);
                    panic!()
                }
            }
        }

        Ok(())
    }

    pub fn declare_function(&mut self, m: &fear::Module, fid: FuncId) -> Result<()> {
        let func = m
            .function(fid)
            .ok_or_else(|| CodegenError::InvalidIr(format!("unknown function {fid:?}")))?;

        if self.functions.contains_key(&fid) {
            return Ok(());
        }

        let sig = make_signature(
            &self.module.target_config(),
            &self.triple,
            func.calling_convention,
            &func.signature,
        )?;

        let cl_fid = self
            .module
            .declare_function(&func.name, map_linkage(func), &sig)
            .map_err(|e| CodegenError::Cranelift(e.to_string()))?;

        self.function_names.insert(fid, func.name.clone());
        self.functions.insert(fid, cl_fid);

        tracing::trace!(
            "declare_function(\"{}\") fear={fid:?} clif={cl_fid:?}",
            func.name,
        );

        Ok(())
    }

    pub fn lower_function(&mut self, m: &fear::Module, fid: FuncId) -> Result<()> {
        let ir_func = m
            .function(fid)
            .ok_or_else(|| CodegenError::InvalidIr(format!("unknown function {fid:?}")))?;

        let def = ir_func.definition().ok_or_else(|| {
            CodegenError::InvalidIr(format!("function '{}' has no definition", ir_func.name))
        })?;

        let cl_fid = *self
            .functions
            .get(&fid)
            .ok_or(CodegenError::MissingFunction(fid))?;

        let sig = make_signature(
            &self.module.target_config(),
            &self.triple,
            ir_func.calling_convention,
            &ir_func.signature,
        )?;

        let mut cl_func =
            Function::with_name_signature(UserFuncName::user(0, cl_fid.as_u32()), sig);

        let mut func_refs = HashMap::<cranelift_module::FuncId, ClFuncRef>::new();
        let mut global_refs = HashMap::<GlobalId, ClGlobalValue>::new();

        let mut fctx = cranelift::prelude::FunctionBuilderContext::new();

        let mut fx = cranelift::prelude::FunctionBuilder::new(&mut cl_func, &mut fctx);

        let mut values = HashMap::<ValueId, ClValue>::new();
        let mut blocks = HashMap::<BlockId, ClBlock>::new();

        let entry = def.entry();

        for bid in def.block_ids() {
            blocks.insert(bid, fx.create_block());
        }

        {
            let entry_block = blocks[&entry];

            fx.append_block_params_for_function_params(entry_block);
            fx.switch_to_block(entry_block);
            fx.seal_block(entry_block);

            let entry_ir = def
                .block(entry)
                .ok_or_else(|| CodegenError::InvalidIr("missing entry block".into()))?;

            let params = fx.block_params(entry_block);

            if params.len() != entry_ir.params().len() {
                return Err(CodegenError::InvalidIr(
                    "entry block parameter count does not match function signature".into(),
                ));
            }

            for (i, &param_val) in entry_ir.params().iter().enumerate() {
                values.insert(param_val, params[i]);
            }
        }

        for (&bid, block) in def.blocks() {
            if bid == entry {
                continue;
            }

            let cl_block = blocks[&bid];

            for &param in block.params() {
                let ty = map_type(&self.triple, def.type_of(param))?;
                let cl_val = fx.append_block_param(cl_block, ty);
                values.insert(param, cl_val);
            }
        }

        let target_conf = self.module.target_config().clone();
        let order: Vec<BlockId> = def.compute_rpo();

        for &bid in &order {
            if bid != entry {
                fx.switch_to_block(blocks[&bid]);
            }

            let block = def
                .block(bid)
                .ok_or_else(|| CodegenError::InvalidIr(format!("missing block {bid:?}")))?;

            for &inst_id in block.insts() {
                let inst = def.inst(inst_id).ok_or_else(|| {
                    CodegenError::InvalidIr(format!("missing instruction {inst_id:?}"))
                })?;

                compile_inst(
                    def,
                    inst,
                    &mut self.module,
                    &mut fx,
                    &mut values,
                    &blocks,
                    &self.functions,
                    &self.function_names,
                    &mut func_refs,
                    &mut global_refs,
                    &self.globals,
                    &self.triple,
                    target_conf.clone(),
                )?;
            }
        }

        for bid in def.block_ids() {
            if bid != entry {
                fx.seal_block(blocks[&bid]);
            }
        }

        fx.finalize(self.module.target_config());

        let mut ctx = cranelift::codegen::Context::new();
        ctx.func = cl_func;
        ctx.want_disasm = true;

        let clif_dump = ctx.func.display().to_string();

        tracing::trace!("cranelift dump of {}:\n{}", ir_func.name, clif_dump);

        self.module
            .define_function(cl_fid, &mut ctx)
            .map_err(|e| CodegenError::Cranelift(e.to_string()))?;

        self.defined_functions.push(fid);

        Ok(())
    }
}

#[allow(unused)]
fn get(v: ValueId, values: &HashMap<ValueId, ClValue>) -> Result<ClValue> {
    values.get(&v).copied().ok_or(CodegenError::MissingValue(v))
}

fn get_int_or_const(
    def: &FunctionDef,
    v: ValueId,
    values: &HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
    triple: &Triple,
) -> Result<ClValue> {
    if let Some(value) = values.get(&v) {
        return Ok(if def.type_of(v) == Type::Int1 {
            normalize_i1(*value, fx)
        } else {
            *value
        });
    }

    if let Some(c) = def.int_const(v) {
        let value_ty = def.type_of(v);
        let ty = map_type(triple, value_ty)?;
        let value = if value_ty == Type::Int1 { c & 1 } else { c };
        return Ok(fx.ins().iconst(ty, value));
    }

    Err(CodegenError::MissingValue(v))
}

fn get_float_or_const(
    def: &FunctionDef,
    v: ValueId,
    values: &HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
) -> Result<ClValue> {
    if let Some(value) = values.get(&v) {
        return Ok(*value);
    }

    if let Some(f) = def.float_const(v) {
        return match def.type_of(v) {
            Type::Float32 => Ok(fx.ins().f32const(f as f32)),
            Type::Float64 => Ok(fx.ins().f64const(f)),
            ty => Err(CodegenError::UnsupportedType(ty)),
        };
    }

    Err(CodegenError::MissingValue(v))
}

fn get_operand(
    def: &FunctionDef,
    v: ValueId,
    values: &HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
    triple: &Triple,
) -> Result<ClValue> {
    match def.type_of(v) {
        Type::Float32 | Type::Float64 => get_float_or_const(def, v, values, fx),
        _ => get_int_or_const(def, v, values, fx, triple),
    }
}

fn normalize_i1(value: ClValue, fx: &mut cranelift::prelude::FunctionBuilder) -> ClValue {
    fx.ins().band_imm_u(value, 1)
}

// fn bool_to_b1(
//     value: ClValue,
//     fx: &mut cranelift::prelude::FunctionBuilder,
// ) -> ClValue {
//     let ty = fx.func.dfg.value_type(value);

//     if ty == cranelift::prelude::types::B1 {
//         value
//     } else {
//         let zero = fx.ins().iconst(ty, 0);
//         fx.ins().icmp(
//             cranelift::prelude::IntCC::NotEqual,
//             value,
//             zero,
//         )
//     }
// }

// fn b1_to_bool(
//     value: ClValue,
//     fx: &mut cranelift::prelude::FunctionBuilder,
// ) -> ClValue {
//     let ty = fx.func.dfg.value_type(value);

//     if ty == cranelift::prelude::types::B1 {
//         fx.ins().bint(cranelift::prelude::types::I8, value)
//     } else {
//         value
//     }
// }

fn map_callconv(
    target_conf: &cranelift::prelude::isa::TargetFrontendConfig,
    callconv: CallingConvention,
) -> Result<CallConv> {
    use CallingConvention::*;

    match callconv {
        C => Ok(target_conf.default_call_conv),

        // These conventions are target-specific.
        // Only use them when the target actually supports them.
        SystemV => Ok(CallConv::SystemV),
        MicrosoftAbi => Ok(CallConv::WindowsFastcall),
        Fast => Ok(CallConv::Fast),
    }
}

fn make_signature(
    target_conf: &cranelift::prelude::isa::TargetFrontendConfig,
    triple: &Triple,
    callconv: CallingConvention,
    sig: &FunctionSignature,
) -> Result<ClSignature> {
    let call_conv = map_callconv(target_conf, callconv)?;
    let mut s = ClSignature::new(call_conv);

    for &p in &sig.params {
        s.params
            .push(cranelift::prelude::AbiParam::new(map_type(triple, p)?));
    }

    if sig.returns != Type::Void {
        s.returns.push(cranelift::prelude::AbiParam::new(map_type(
            triple,
            sig.returns,
        )?));
    }

    Ok(s)
}

fn declare_fmod<M: cranelift_module::Module>(
    module: &mut M,
    _triple: &Triple,
    target_conf: &cranelift::prelude::isa::TargetFrontendConfig,
    ty: Type,
) -> Result<cranelift_module::FuncId> {
    let (name, cl_ty) = match ty {
        Type::Float32 => ("fmodf", cranelift::prelude::types::F32),
        Type::Float64 => ("fmod", cranelift::prelude::types::F64),
        ty => return Err(CodegenError::UnsupportedType(ty)),
    };

    let mut sig = ClSignature::new(target_conf.default_call_conv);

    sig.params.push(cranelift::prelude::AbiParam::new(cl_ty));
    sig.params.push(cranelift::prelude::AbiParam::new(cl_ty));
    sig.returns.push(cranelift::prelude::AbiParam::new(cl_ty));

    module
        .declare_function(name, CLinkage::Import, &sig)
        .map_err(|e| CodegenError::Cranelift(e.to_string()))
}

#[allow(clippy::too_many_arguments)]
fn compile_inst<M: cranelift_module::Module>(
    def: &FunctionDef,
    inst: &Inst,
    module: &mut M,
    fx: &mut cranelift::prelude::FunctionBuilder,
    values: &mut HashMap<ValueId, ClValue>,
    blocks: &HashMap<BlockId, ClBlock>,
    functions: &HashMap<FuncId, cranelift_module::FuncId>,
    function_names: &BiHashMap<FuncId, String>,
    func_refs: &mut HashMap<cranelift_module::FuncId, ClFuncRef>,
    global_refs: &mut HashMap<GlobalId, ClGlobalValue>,
    globals: &HashMap<GlobalId, DataId>,
    triple: &Triple,
    target_conf: cranelift::prelude::isa::TargetFrontendConfig,
) -> Result<()> {
    use cranelift::prelude::{FloatCC, MemFlagsData};

    // tracing::trace!(
    //     "lowering inst: {:?}, operands: {:?}",
    //     inst.kind,
    //     inst.operands
    // );

    let result_id = inst.result_value();

    match inst.kind() {
        InstKind::IConst(x) => {
            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("iconst without result".into()))?;

            let ty = map_type(triple, def.type_of(result))?;
            let value = fx.ins().iconst(
                ty,
                if def.type_of(result) == Type::Int1 {
                    *x & 1
                } else {
                    *x
                },
            );
            values.insert(result, value);
        }

        InstKind::FConst(bits) => {
            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("fconst without result".into()))?;

            let value = match def.type_of(result) {
                Type::Float32 => fx.ins().f32const(f32::from_bits(*bits as u32)),
                Type::Float64 => fx.ins().f64const(f64::from_bits(*bits)),
                ty => return Err(CodegenError::UnsupportedType(ty)),
            };

            values.insert(result, value);
        }

        InstKind::GlobalAddr(gid) => {
            let result = result_id
                .ok_or_else(|| CodegenError::InvalidIr("globaladdr without result".into()))?;

            let data_id = *globals.get(gid).ok_or(CodegenError::MissingGlobal(*gid))?;

            let gv = if let Some(gv) = global_refs.get(gid) {
                *gv
            } else {
                let gv = module.declare_data_in_func(data_id, &mut fx.func);
                global_refs.insert(*gid, gv);
                gv
            };

            let ptr = fx.ins().symbol_value(pointer_type(triple)?, gv);
            values.insert(result, ptr);
        }

        InstKind::FuncAddr(fid) => {
            let target = functions
                .get(fid)
                .ok_or(CodegenError::MissingFunction(*fid))?;

            tracing::trace!(
                "funcaddr fear={fid:?} name={:?} clif={target:?}",
                function_names.get_by_left(fid),
            );

            let result = result_id
                .ok_or_else(|| CodegenError::InvalidIr("func_addr without result".into()))?;

            let cl_id = *functions
                .get(fid)
                .ok_or(CodegenError::MissingFunction(*fid))?;

            let fref = if let Some(fref) = func_refs.get(&cl_id) {
                *fref
            } else {
                let fref = module.declare_func_in_func(cl_id, &mut fx.func);
                func_refs.insert(cl_id, fref);
                fref
            };

            let ptr = fx.ins().func_addr(pointer_type(triple)?, fref);
            values.insert(result, ptr);
        }

        InstKind::Add => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().iadd(a, b)
        })?,
        InstKind::Sub => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().isub(a, b)
        })?,
        InstKind::Mul => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().imul(a, b)
        })?,
        InstKind::Div { signed: true } => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().sdiv(a, b)
        })?,
        InstKind::Div { signed: false } => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().udiv(a, b)
        })?,
        InstKind::Rem { signed: true } => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().srem(a, b)
        })?,
        InstKind::Rem { signed: false } => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().urem(a, b)
        })?,
        InstKind::Neg => un_int(def, inst, values, fx, triple, |fx, a| fx.ins().ineg(a))?,
        InstKind::Clz => un_int(def, inst, values, fx, triple, |fx, a| fx.ins().clz(a))?,
        InstKind::Ctz => un_int(def, inst, values, fx, triple, |fx, a| fx.ins().ctz(a))?,
        InstKind::Popcnt => un_int(def, inst, values, fx, triple, |fx, a| fx.ins().popcnt(a))?,
        InstKind::BSwap => un_int(def, inst, values, fx, triple, |fx, a| fx.ins().bswap(a))?,

        InstKind::FAdd => bin_float(def, inst, values, fx, |fx, a, b| fx.ins().fadd(a, b))?,
        InstKind::FSub => bin_float(def, inst, values, fx, |fx, a, b| fx.ins().fsub(a, b))?,
        InstKind::FMul => bin_float(def, inst, values, fx, |fx, a, b| fx.ins().fmul(a, b))?,
        InstKind::FDiv => bin_float(def, inst, values, fx, |fx, a, b| fx.ins().fdiv(a, b))?,
        InstKind::FRem => {
            let lhs_id = inst.operands()[0];
            let rhs_id = inst.operands()[1];

            let lhs = get_float_or_const(def, lhs_id, values, fx)?;
            let rhs = get_float_or_const(def, rhs_id, values, fx)?;

            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("frem without result".into()))?;

            let ty = def.type_of(result);

            let func_id = declare_fmod(module, triple, &target_conf, ty)?;

            let func_ref = if let Some(&reference) = func_refs.get(&func_id) {
                reference
            } else {
                let reference = module.declare_func_in_func(func_id, &mut fx.func);
                func_refs.insert(func_id, reference);
                reference
            };

            let call = fx.ins().call(func_ref, &[lhs, rhs]);
            let value = fx.inst_results(call)[0];

            values.insert(result, value);
        }
        InstKind::FNeg => un_float(def, inst, values, fx, |fx, a| fx.ins().fneg(a))?,

        InstKind::Not => un_int(def, inst, values, fx, triple, |fx, a| fx.ins().bnot(a))?,
        InstKind::And => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().band(a, b)
        })?,
        InstKind::Or => bin_int(def, inst, values, fx, triple, |fx, a, b| fx.ins().bor(a, b))?,
        InstKind::Xor => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().bxor(a, b)
        })?,
        InstKind::LShl => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().ishl(a, b)
        })?,
        InstKind::LShr => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().ushr(a, b)
        })?,
        InstKind::AShr => bin_int(def, inst, values, fx, triple, |fx, a, b| {
            fx.ins().sshr(a, b)
        })?,

        InstKind::Cmp(kind) => {
            let lhs = get_operand(def, inst.operands()[0], values, fx, triple)?;
            let rhs = get_operand(def, inst.operands()[1], values, fx, triple)?;

            let b1 = fx.ins().icmp(map_int_cond(*kind), lhs, rhs);
            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("icmp without result".into()))?;

            values.insert(result, normalize_i1(b1, fx));
        }

        InstKind::FCmp(kind) => {
            let lhs = get_float_or_const(def, inst.operands()[0], values, fx)?;
            let rhs = get_float_or_const(def, inst.operands()[1], values, fx)?;

            let b1 = if *kind == FloatCmp::UNe {
                let unordered = fx.ins().fcmp(FloatCC::Unordered, lhs, rhs);

                let not_equal = fx.ins().fcmp(FloatCC::NotEqual, lhs, rhs);

                fx.ins().bor(unordered, not_equal)
            } else {
                fx.ins().fcmp(map_float_cond(*kind).unwrap(), lhs, rhs)
            };

            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("fcmp without result".into()))?;

            values.insert(result, normalize_i1(b1, fx));
        }

        InstKind::Alloca(ty) => {
            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("alloca without result".into()))?;

            let align = validate_alignment(ty.align(triple) as u32)?;
            let cl_ty = map_type(triple, *ty)?;
            let size = cl_ty.bytes();

            let slot = fx.create_sized_stack_slot(cranelift::prelude::StackSlotData::new(
                cranelift::prelude::StackSlotKind::ExplicitSlot,
                size,
                align,
            ));

            let ptr = fx.ins().stack_addr(pointer_type(triple)?, slot, 0);

            values.insert(result, ptr);
        }

        InstKind::NAlloca(ty, count) => {
            let result = result_id
                .ok_or_else(|| CodegenError::InvalidIr("nalloca without result".into()))?;

            let align = validate_alignment(ty.align(triple) as u32)?;
            let cl_ty = map_type(triple, *ty)?;
            let elem_bytes = cl_ty.bytes();

            let count = u32::try_from(*count).map_err(|_| CodegenError::InvalidAllocationSize)?;

            let size = elem_bytes
                .checked_mul(count)
                .ok_or(CodegenError::InvalidAllocationSize)?;

            let slot = fx.create_sized_stack_slot(cranelift::prelude::StackSlotData::new(
                cranelift::prelude::StackSlotKind::ExplicitSlot,
                size,
                align,
            ));

            let ptr = fx.ins().stack_addr(pointer_type(triple)?, slot, 0);

            values.insert(result, ptr);
        }

        InstKind::Load { volatile } => {
            let ptr = get_operand(def, inst.operands()[0], values, fx, triple)?;

            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("load without result".into()))?;

            let result_ty = map_type(triple, def.type_of(result))?;

            let value = fx.ins().load(
                result_ty,
                MemFlagsData::new().with_volatile(*volatile),
                ptr,
                0,
            );

            values.insert(result, value);
        }

        InstKind::Store { volatile } => {
            let ptr = get_operand(def, inst.operands()[0], values, fx, triple)?;

            let value = get_operand(def, inst.operands()[1], values, fx, triple)?;

            fx.ins()
                .store(MemFlagsData::new().with_volatile(*volatile), value, ptr, 0);
        }

        InstKind::PtrOffset => {
            let base = get_operand(def, inst.operands()[0], values, fx, triple)?;

            let raw_offset = get_operand(def, inst.operands()[1], values, fx, triple)?;

            let ptr_ty = pointer_type(triple)?;
            let offset_ty = fx.func.dfg.value_type(raw_offset);

            let offset = if offset_ty.bits() < ptr_ty.bits() {
                fx.ins().sextend(ptr_ty, raw_offset)
            } else if offset_ty.bits() > ptr_ty.bits() {
                fx.ins().ireduce(ptr_ty, raw_offset)
            } else {
                raw_offset
            };

            let base_ty = fx.func.dfg.value_type(base);
            let base = if base_ty != ptr_ty {
                if base_ty.bits() < ptr_ty.bits() {
                    fx.ins().uextend(ptr_ty, base)
                } else {
                    fx.ins().ireduce(ptr_ty, base)
                }
            } else {
                base
            };

            let ptr = fx.ins().iadd(base, offset);

            let result = result_id
                .ok_or_else(|| CodegenError::InvalidIr("ptroffset without result".into()))?;

            values.insert(result, ptr);
        }

        InstKind::ElementPtr(ty) => {
            let base = get_operand(def, inst.operands()[0], values, fx, triple)?;

            let raw_offset = get_operand(def, inst.operands()[1], values, fx, triple)?;

            let ptr_ty = pointer_type(triple)?;
            let offset_ty = fx.func.dfg.value_type(raw_offset);

            let offset = if offset_ty.bits() < ptr_ty.bits() {
                fx.ins().sextend(ptr_ty, raw_offset)
            } else if offset_ty.bits() > ptr_ty.bits() {
                fx.ins().ireduce(ptr_ty, raw_offset)
            } else {
                raw_offset
            };

            let base_ty = fx.func.dfg.value_type(base);

            let base = if base_ty != ptr_ty {
                if base_ty.bits() < ptr_ty.bits() {
                    fx.ins().uextend(ptr_ty, base)
                } else {
                    fx.ins().ireduce(ptr_ty, base)
                }
            } else {
                base
            };

            let element_size = ty.size(triple);

            let element_size =
                i64::try_from(element_size).map_err(|_| CodegenError::InvalidAllocationSize)?;

            let scale = fx.ins().iconst(ptr_ty, element_size);
            let byte_offset = fx.ins().imul(offset, scale);
            let ptr = fx.ins().iadd(base, byte_offset);

            let result = result_id
                .ok_or_else(|| CodegenError::InvalidIr("elementptr without result".into()))?;

            values.insert(result, ptr);
        }

        InstKind::Call(fid) => {
            let cl_fid = *functions
                .get(fid)
                .ok_or(CodegenError::MissingFunction(*fid))?;

            let func_ref = if let Some(reference) = func_refs.get(&cl_fid) {
                *reference
            } else {
                let reference = module.declare_func_in_func(cl_fid, &mut fx.func);
                func_refs.insert(cl_fid, reference);
                reference
            };

            let args = inst
                .operands()
                .iter()
                .map(|&v| get_operand(def, v, values, fx, triple))
                .collect::<Result<Vec<_>>>()?;

            let call = fx.ins().call(func_ref, &args);
            let results = fx.inst_results(call);

            match (result_id, results.first()) {
                (Some(result), Some(&value)) => {
                    values.insert(result, value);
                }
                (Some(_), None) => {
                    return Err(CodegenError::InvalidSignature(
                        "call result exists but callee returns void".into(),
                    ));
                }
                (None, Some(_)) => {
                    return Err(CodegenError::InvalidSignature(
                        "call returns a value but IR discards it".into(),
                    ));
                }
                (None, None) => {}
            }
        }

        InstKind::CallIndirect(sig, cc) => {
            let (&callee_op, arg_ops) = inst
                .operands()
                .split_first()
                .ok_or_else(|| CodegenError::InvalidIr("call_indirect has no callee".into()))?;

            let callee = get_operand(def, callee_op, values, fx, triple)?;

            let args = arg_ops
                .iter()
                .map(|&v| get_operand(def, v, values, fx, triple))
                .collect::<Result<Vec<_>>>()?;

            let signature = make_signature(&target_conf, triple, *cc, sig)?;

            let sig_ref = fx.import_signature(signature);
            let call = fx.ins().call_indirect(sig_ref, callee, &args);
            let results = fx.inst_results(call);

            match (result_id, results.first()) {
                (Some(result), Some(&value)) => {
                    values.insert(result, value);
                }
                (Some(_), None) => {
                    return Err(CodegenError::InvalidSignature(
                        "indirect call result exists but signature returns void".into(),
                    ));
                }
                (None, Some(_)) => {
                    return Err(CodegenError::InvalidSignature(
                        "indirect call returns a value but IR discards it".into(),
                    ));
                }
                (None, None) => {}
            }
        }

        InstKind::Cast(kind) => {
            let src_id = inst.operands()[0];
            let src = get_operand(def, src_id, values, fx, triple)?;

            let src_ty = def.type_of(src_id);
            let dst_ty = def.type_of(
                result_id.ok_or_else(|| CodegenError::InvalidIr("cast without result".into()))?,
            );

            let result = lower_cast(*kind, src, src_ty, dst_ty, fx, triple)?;
            let result = if dst_ty == Type::Int1 {
                normalize_i1(result, fx)
            } else {
                result
            };

            values.insert(result_id.unwrap(), result);
        }

        InstKind::Jump(target) => {
            let target_bb = *blocks.get(target).ok_or_else(|| {
                CodegenError::InvalidIr(format!("unknown jump target {target:?}"))
            })?;

            let args = inst
                .operands()
                .iter()
                .map(|&op| get_operand(def, op, values, fx, triple).map(BlockArg::Value))
                .collect::<Result<Vec<_>>>()?;

            fx.ins().jump(target_bb, &args);
        }

        InstKind::JumpIf {
            then_block,
            else_block,
        } => {
            let cond = get_operand(def, inst.operands()[0], values, fx, triple)?;

            let (_, then_params, else_params) = def
                .jumpif_params(inst)
                .ok_or_else(|| CodegenError::InvalidIr("invalid jumpif parameters".into()))?;

            let then_bb = *blocks
                .get(then_block)
                .ok_or_else(|| CodegenError::InvalidIr("unknown then block".into()))?;

            let else_bb = *blocks
                .get(else_block)
                .ok_or_else(|| CodegenError::InvalidIr("unknown else block".into()))?;

            let then_args = then_params
                .iter()
                .map(|&op| get_operand(def, op, values, fx, triple).map(BlockArg::Value))
                .collect::<Result<Vec<_>>>()?;

            let else_args = else_params
                .iter()
                .map(|&op| get_operand(def, op, values, fx, triple).map(BlockArg::Value))
                .collect::<Result<Vec<_>>>()?;

            fx.ins()
                .brif(cond, then_bb, &then_args, else_bb, &else_args);
        }

        InstKind::Ret => {
            if inst.operands().is_empty() {
                fx.ins().return_(&[]);
            } else {
                let value = get_operand(def, inst.operands()[0], values, fx, triple)?;

                fx.ins().return_(&[value]);
            }
        }

        InstKind::Undef => {
            let result =
                result_id.ok_or_else(|| CodegenError::InvalidIr("undef without result".into()))?;

            let ty = def.type_of(result);
            let cl_ty = map_type(triple, ty)?;

            // A deterministic zero is a valid refinement of undef.
            // This is not a replacement for poison semantics.
            let value = match ty {
                Type::Float32 => fx.ins().f32const(0.0),
                Type::Float64 => fx.ins().f64const(0.0),
                _ => fx.ins().iconst(cl_ty, 0),
            };

            values.insert(result, value);
        }

        InstKind::Select => {
            let cond = get_operand(def, inst.operands()[0], values, fx, triple)?;

            let true_value = get_operand(def, inst.operands()[1], values, fx, triple)?;

            let false_value = get_operand(def, inst.operands()[2], values, fx, triple)?;

            let result = fx.ins().select(cond, true_value, false_value);

            let result_id =
                result_id.ok_or_else(|| CodegenError::InvalidIr("select without result".into()))?;

            values.insert(
                result_id,
                if def.type_of(result_id) == Type::Int1 {
                    normalize_i1(result, fx)
                } else {
                    result
                },
            );
        }

        InstKind::Unreachable => {
            fx.ins().trap(TrapCode::user(1).unwrap());
        }

        InstKind::DebugTrap => {
            fx.ins().debugtrap();
        }
    }

    Ok(())
}

fn lower_cast(
    kind: CastKind,
    src: ClValue,
    src_ty: Type,
    dst_ty: Type,
    fx: &mut cranelift::prelude::FunctionBuilder,
    triple: &Triple,
) -> Result<ClValue> {
    let cl_dst = map_type(triple, dst_ty)?;
    let cl_src = fx.func.dfg.value_type(src);

    let value = match kind {
        CastKind::Zext => fx.ins().uextend(cl_dst, src),
        CastKind::Sext => fx.ins().sextend(cl_dst, src),
        CastKind::Trunc => fx.ins().ireduce(cl_dst, src),

        CastKind::Bitcast => match (src_ty, dst_ty) {
            (Type::Int32, Type::Float32)
            | (Type::Int64, Type::Float64)
            | (Type::Float32, Type::Int32)
            | (Type::Float64, Type::Int64) => fx.ins().bitcast(cl_dst, MemFlagsData::new(), src),
            _ if cl_src.bits() == cl_dst.bits() => src,
            _ => {
                return Err(CodegenError::InvalidIr(format!(
                    "invalid bitcast: {src_ty:?} -> {dst_ty:?}"
                )));
            }
        },

        CastKind::SIToFP => fx.ins().fcvt_from_sint(cl_dst, src),
        CastKind::UIToFP => fx.ins().fcvt_from_uint(cl_dst, src),
        CastKind::FPToSI => fx.ins().fcvt_to_sint(cl_dst, src),
        CastKind::FPToUI => fx.ins().fcvt_to_uint(cl_dst, src),
        CastKind::FPromote => fx.ins().fpromote(cl_dst, src),
        CastKind::FTrunc => fx.ins().fdemote(cl_dst, src),

        CastKind::IntToPtr | CastKind::PtrToInt => match cl_src.bits().cmp(&cl_dst.bits()) {
            std::cmp::Ordering::Less => fx.ins().uextend(cl_dst, src),
            std::cmp::Ordering::Greater => fx.ins().ireduce(cl_dst, src),
            std::cmp::Ordering::Equal => src,
        },
    };

    Ok(value)
}

fn bin_int<F>(
    def: &FunctionDef,
    inst: &Inst,
    values: &mut HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
    triple: &Triple,
    f: F,
) -> Result<()>
where
    F: Fn(&mut cranelift::prelude::FunctionBuilder, ClValue, ClValue) -> ClValue,
{
    let a = get_operand(def, inst.operands()[0], values, fx, triple)?;

    let b = get_operand(def, inst.operands()[1], values, fx, triple)?;

    let result = inst
        .result_value()
        .ok_or_else(|| CodegenError::InvalidIr("integer instruction without result".into()))?;

    let value = f(fx, a, b);
    let value = if def.type_of(result) == Type::Int1 {
        normalize_i1(value, fx)
    } else {
        value
    };
    values.insert(result, value);

    Ok(())
}

fn un_int<F>(
    def: &FunctionDef,
    inst: &Inst,
    values: &mut HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
    triple: &Triple,
    f: F,
) -> Result<()>
where
    F: Fn(&mut cranelift::prelude::FunctionBuilder, ClValue) -> ClValue,
{
    let a = get_operand(def, inst.operands()[0], values, fx, triple)?;

    let result = inst
        .result_value()
        .ok_or_else(|| CodegenError::InvalidIr("integer instruction without result".into()))?;

    let value = f(fx, a);
    let value = if def.type_of(result) == Type::Int1 {
        normalize_i1(value, fx)
    } else {
        value
    };
    values.insert(result, value);

    Ok(())
}

fn bin_float<F>(
    def: &FunctionDef,
    inst: &Inst,
    values: &mut HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
    f: F,
) -> Result<()>
where
    F: Fn(&mut cranelift::prelude::FunctionBuilder, ClValue, ClValue) -> ClValue,
{
    let a = get_float_or_const(def, inst.operands()[0], values, fx)?;

    let b = get_float_or_const(def, inst.operands()[1], values, fx)?;

    let result = inst
        .result_value()
        .ok_or_else(|| CodegenError::InvalidIr("float instruction without result".into()))?;

    let value = f(fx, a, b);
    values.insert(result, value);

    Ok(())
}

fn un_float<F>(
    def: &FunctionDef,
    inst: &Inst,
    values: &mut HashMap<ValueId, ClValue>,
    fx: &mut cranelift::prelude::FunctionBuilder,
    f: F,
) -> Result<()>
where
    F: Fn(&mut cranelift::prelude::FunctionBuilder, ClValue) -> ClValue,
{
    let a = get_float_or_const(def, inst.operands()[0], values, fx)?;

    let result = inst
        .result_value()
        .ok_or_else(|| CodegenError::InvalidIr("float instruction without result".into()))?;

    let value = f(fx, a);
    values.insert(result, value);

    Ok(())
}
