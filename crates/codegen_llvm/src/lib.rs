#[cfg(feature = "llvm")]
use inkwell::{
    AddressSpace, FloatPredicate, IntPredicate,
    builder::Builder,
    context::Context,
    intrinsics::Intrinsic,
    module::Module,
    targets::{InitializationConfig, Target, TargetMachine, TargetTriple},
    types::{AnyTypeEnum, BasicMetadataTypeEnum, BasicTypeEnum, FloatType, FunctionType, IntType},
    values::{
        BasicMetadataValueEnum, BasicValue, BasicValueEnum, FloatValue, FunctionValue, GlobalValue,
        IntValue, PhiValue,
    },
};

#[cfg(feature = "llvm")]
use fear::prelude::*;
#[cfg(feature = "llvm")]
use std::collections::{HashMap, HashSet};
#[cfg(feature = "llvm")]
use target_lexicon::Triple;

#[cfg(feature = "llvm")]
pub use inkwell;

#[cfg(feature = "llvm")]
#[derive(Debug)]
pub struct LlvmTarget {
    pub triple: Triple,
    pub machine: TargetMachine,
}

#[cfg(feature = "llvm")]
impl LlvmTarget {
    pub fn new(triple: Triple, machine: TargetMachine) -> Self {
        Self { triple, machine }
    }

    pub fn get_machine(&self) -> &TargetMachine {
        &self.machine
    }

    pub fn get_triple(&self) -> &Triple {
        &self.triple
    }
}

#[cfg(feature = "llvm")]
pub struct LlvmCodegen<'ctx> {
    pub target: &'ctx LlvmTarget,
    pub context: &'ctx Context,

    pub module: Module<'ctx>,
    pub builder: Builder<'ctx>,

    pub values: HashMap<ValueId, BasicValueEnum<'ctx>>,
    pub blocks: HashMap<BlockId, inkwell::basic_block::BasicBlock<'ctx>>,
    pub phis: HashMap<ValueId, PhiValue<'ctx>>,
    pub functions: HashMap<FuncId, FunctionValue<'ctx>>,
    pub globals: HashMap<GlobalId, GlobalValue<'ctx>>,
}

#[cfg(feature = "llvm")]
impl<'ctx> LlvmCodegen<'ctx> {
    pub fn new(name: &str, target: &'ctx LlvmTarget, ctx: &'ctx Context) -> Self {
        Target::initialize_all(&InitializationConfig::default());

        let module = ctx.create_module(name);
        let builder = ctx.create_builder();

        let target_triple = TargetTriple::create(&target.get_triple().to_string());
        module.set_triple(&target_triple);

        let data_layout = target.get_machine().get_target_data().get_data_layout();
        module.set_data_layout(&data_layout);

        Self {
            target,
            context: ctx,
            module,
            builder,
            values: HashMap::new(),
            blocks: HashMap::new(),
            phis: HashMap::new(),
            functions: HashMap::new(),
            globals: HashMap::new(),
        }
    }

    pub fn get_module(&self) -> &Module<'ctx> {
        &self.module
    }

    pub fn get_module_mut(&mut self) -> &mut Module<'ctx> {
        &mut self.module
    }

    pub fn function(&self, f: FuncId) -> Option<&FunctionValue<'ctx>> {
        self.functions.get(&f)
    }

    fn map_type(&self, ty: Type) -> BasicTypeEnum<'ctx> {
        let ctx = self.context;

        match ty {
            Type::Int1 => ctx.bool_type().into(),
            Type::Int8 => ctx.i8_type().into(),
            Type::Int16 => ctx.i16_type().into(),
            Type::Int32 => ctx.i32_type().into(),
            Type::Int64 => ctx.i64_type().into(),
            Type::Float32 => ctx.f32_type().into(),
            Type::Float64 => ctx.f64_type().into(),
            Type::Pointer => ctx.ptr_type(AddressSpace::default()).into(),
            Type::Void => panic!("void cannot be BasicType"),
        }
    }

    fn map_any_type(&self, ty: Type) -> AnyTypeEnum<'ctx> {
        let ctx = self.context;

        match ty {
            Type::Int1 => ctx.bool_type().into(),
            Type::Int8 => ctx.i8_type().into(),
            Type::Int16 => ctx.i16_type().into(),
            Type::Int32 => ctx.i32_type().into(),
            Type::Int64 => ctx.i64_type().into(),
            Type::Float32 => ctx.f32_type().into(),
            Type::Float64 => ctx.f64_type().into(),
            Type::Pointer => ctx.ptr_type(AddressSpace::default()).into(),
            Type::Void => ctx.void_type().into(),
        }
    }

    fn map_int_type(&self, ty: Type) -> IntType<'ctx> {
        let ctx = self.context;

        match ty {
            Type::Int1 => ctx.bool_type(),
            Type::Int8 => ctx.i8_type(),
            Type::Int16 => ctx.i16_type(),
            Type::Int32 => ctx.i32_type(),
            Type::Int64 => ctx.i64_type(),
            _ => panic!("not int"),
        }
    }

    fn map_float_type(&self, ty: Type) -> FloatType<'ctx> {
        let ctx = self.context;

        match ty {
            Type::Float32 => ctx.f32_type(),
            Type::Float64 => ctx.f64_type(),
            _ => panic!("not float"),
        }
    }

    fn map_param_types(&self, params: &[Type]) -> Vec<BasicMetadataTypeEnum<'ctx>> {
        params.iter().map(|ty| self.map_type(*ty).into()).collect()
    }

    fn map_fn_type(&self, returns: Type, params: &[Type]) -> FunctionType<'ctx> {
        let ret_ty = self.map_any_type(returns);
        let params_types: Vec<_> = self.map_param_types(params);

        match ret_ty {
            AnyTypeEnum::IntType(t) => t.fn_type(&params_types, false),
            AnyTypeEnum::FloatType(t) => t.fn_type(&params_types, false),
            AnyTypeEnum::PointerType(t) => t.fn_type(&params_types, false),
            AnyTypeEnum::VoidType(t) => t.fn_type(&params_types, false),

            _ => unreachable!(),
        }
    }

    fn map_signature_type(&self, sig: &FunctionSignature) -> FunctionType<'ctx> {
        self.map_fn_type(sig.returns, &sig.params)
    }

    fn map_linkage(&self, l: &Linkage) -> inkwell::module::Linkage {
        match l {
            Linkage::External => inkwell::module::Linkage::External,
            Linkage::Internal => inkwell::module::Linkage::Internal,
            Linkage::Weak => inkwell::module::Linkage::WeakAny,
        }
    }

    fn map_int_pred(&self, kind: IntCmp) -> IntPredicate {
        match kind {
            IntCmp::Eq => IntPredicate::EQ,
            IntCmp::Ne => IntPredicate::NE,
            IntCmp::Lt => IntPredicate::SLT,
            IntCmp::Le => IntPredicate::SLE,
            IntCmp::Gt => IntPredicate::SGT,
            IntCmp::Ge => IntPredicate::SGE,
            IntCmp::ULt => IntPredicate::ULT,
            IntCmp::ULe => IntPredicate::ULE,
            IntCmp::UGt => IntPredicate::UGT,
            IntCmp::UGe => IntPredicate::UGE,
        }
    }

    fn map_float_pred(&self, kind: FloatCmp) -> FloatPredicate {
        match kind {
            // ordered
            FloatCmp::Ord => FloatPredicate::ORD,
            FloatCmp::OEq => FloatPredicate::OEQ,
            FloatCmp::ONe => FloatPredicate::ONE,
            FloatCmp::OLt => FloatPredicate::OLT,
            FloatCmp::OLe => FloatPredicate::OLE,
            FloatCmp::OGt => FloatPredicate::OGT,
            FloatCmp::OGe => FloatPredicate::OGE,
            // unordered
            FloatCmp::Uno => FloatPredicate::UNO,
            FloatCmp::UEq => FloatPredicate::UEQ,
            FloatCmp::UNe => FloatPredicate::UNE,
            FloatCmp::ULt => FloatPredicate::ULT,
            FloatCmp::ULe => FloatPredicate::ULE,
            FloatCmp::UGt => FloatPredicate::UGT,
            FloatCmp::UGe => FloatPredicate::UGE,
        }
    }

    pub fn get_target_machine(&self) -> &TargetMachine {
        self.target.get_machine()
    }

    fn declare_global(&mut self, id: GlobalId, global: &Global) {
        let i8_ty = self.context.i8_type();

        let llvm_ty = match &global.initializer {
            Some(GlobalConstant::Zeroinit) => i8_ty.array_type(global.size as u32),
            Some(GlobalConstant::Bytes(bytes)) => i8_ty.array_type(bytes.len() as u32),
            Some(GlobalConstant::CString(string)) => {
                let len = string.as_bytes().len() + 1;
                i8_ty.array_type(len as u32)
            }
            None => i8_ty.array_type(global.size as u32),
        };

        let llvm_global = self.module.add_global(llvm_ty, None, &global.symbol);

        llvm_global.set_linkage(self.map_linkage(&global.linkage));
        llvm_global.set_alignment(global.align as u32);
        llvm_global.set_constant(!global.writable);
        llvm_global.set_thread_local(global.tls);

        match &global.initializer {
            Some(GlobalConstant::Zeroinit) => {
                llvm_global.set_initializer(&llvm_ty.const_zero());
            }
            Some(GlobalConstant::Bytes(bytes)) => {
                let values: Vec<_> = bytes
                    .iter()
                    .map(|&byte| i8_ty.const_int(byte as u64, false))
                    .collect();
                let initializer = i8_ty.const_array(&values);
                llvm_global.set_initializer(&initializer);
            }
            Some(GlobalConstant::CString(string)) => {
                let initializer = self.context.const_string(string.as_bytes(), true);
                llvm_global.set_initializer(&initializer);
            }
            None => {
                llvm_global.set_externally_initialized(true);
            }
        }

        self.globals.insert(id, llvm_global);
    }

    pub fn lower_module(&mut self, m: &fear::Module) -> Result<(), String> {
        if let Err(errors) = m.verify() {
            return Err(format!("invalid FEAR IR module '{}': {errors:?}", m.name));
        }

        for (&gid, global) in &m.globals {
            self.declare_global(gid, global);
        }

        for (fid, _func) in m.iter_functions() {
            self.declare_function(m, fid);
        }

        for (fid, func) in m.iter_functions() {
            if func.definition().is_some() {
                self.lower_function(m, fid);
            }
        }

        if let Err(error) = self.module.verify() {
            return Err(format!(
                "LLVM module verification failed for '{}': {}",
                m.name,
                error.to_string()
            ));
        }

        tracing::trace!("\n\n{}\n\n", self.module.to_string());
        Ok(())
    }

    fn lower_function(&mut self, m: &fear::Module, fid: FuncId) {
        let func = m.function(fid).unwrap();
        let def = func.definition().unwrap();
        let llvm_fn = self.functions[&fid];

        self.values.clear();
        self.blocks.clear();
        self.phis.clear();

        let entry = def.entry();
        let bb_entry = self
            .context
            .append_basic_block(llvm_fn, &format!("b{}", entry));
        self.blocks.insert(entry, bb_entry);

        for bid in def.block_ids() {
            if bid != entry {
                let bb = self
                    .context
                    .append_basic_block(llvm_fn, &format!("b{}", bid));
                self.blocks.insert(bid, bb);
            }
        }

        for (i, &param_val) in def.block(entry).unwrap().params().iter().enumerate() {
            let arg = llvm_fn
                .get_nth_param(i as u32)
                .unwrap_or_else(|| panic!("function '{}' missing param #{}", func.name, i));
            self.values.insert(param_val, arg);
        }

        self.build_phi_nodes(def);

        let mut block_ids = def.compute_rpo();
        let reachable: HashSet<BlockId> = block_ids.iter().copied().collect();
        let mut remaining: Vec<BlockId> = def
            .block_ids()
            .into_iter()
            .filter(|bid| !reachable.contains(bid))
            .collect();
        remaining.sort_unstable();
        block_ids.extend(remaining);

        for &bid in &block_ids {
            self.compile_block(m, def, bid);
        }

        let mut block_ids = def.block_ids();
        block_ids.sort_unstable();
        for bid in block_ids {
            self.fill_phi_incoming(def, bid);
        }
    }

    fn map_callconv(&self, callconv: CallingConvention) -> u32 {
        use CallingConvention::*;
        match callconv {
            C => 0,
            Fast => 8,

            // see https://llvm.org/docs/doxygen/llvm-c_2Core_8h_source.html
            SystemV => 78,
            MicrosoftAbi => 79,
        }
    }

    pub fn declare_function(&mut self, m: &fear::Module, fid: FuncId) {
        let func = m.function(fid).unwrap();
        let fn_ty = self.map_signature_type(&func.signature);
        let llvm_fn =
            self.module
                .add_function(&func.name, fn_ty, Some(self.map_linkage(&func.linkage)));
        llvm_fn.set_call_conventions(self.map_callconv(func.calling_convention));
        self.functions.insert(fid, llvm_fn);
    }

    fn build_phi_nodes(&mut self, def: &FunctionDef) {
        for (&bid, block) in def.blocks() {
            if bid == def.entry() {
                continue;
            }

            let llvm_bb = self.blocks[&bid];
            self.builder.position_at_end(llvm_bb);

            for &param in block.params() {
                let ty = def.type_of(param);
                let llvm_ty = self.map_type(ty);
                let phi = self.builder.build_phi(llvm_ty, "").unwrap();
                self.phis.insert(param, phi);
                self.values.insert(param, phi.as_basic_value());
            }
        }
    }

    // todo
    fn fill_phi_incoming(&mut self, def: &FunctionDef, bid: BlockId) {
        if bid == def.entry() {
            return;
        }

        let Some(block) = def.block(bid) else {
            tracing::error!("missing FEAR block B{} while lowering PHI nodes", bid);
            return;
        };

        let mut predecessors: Vec<BlockId> = block.preds().iter().copied().collect();
        predecessors.sort_unstable();
        predecessors.dedup();

        for (param_idx, &param_val) in block.params().iter().enumerate() {
            let Some(&phi) = self.phis.get(&param_val) else {
                continue;
            };

            for pred_bid in &predecessors {
                let Some(pred_block) = def.block(*pred_bid) else {
                    continue;
                };
                let Some(pred_bb) = self.blocks.get(pred_bid).copied() else {
                    continue;
                };
                let Some(term_id) = pred_block.terminator() else {
                    continue;
                };
                let Some(term) = def.inst(*term_id) else {
                    continue;
                };

                let incoming_val: BasicValueEnum = match term.kind() {
                    InstKind::Jump(target) => {
                        if *target != bid {
                            continue;
                        }
                        let Some(op) = term.operands().get(param_idx) else {
                            continue;
                        };
                        self.get_or_const(def, *op)
                    }
                    InstKind::JumpIf {
                        then_block,
                        else_block,
                    } => {
                        let Some((_, then_params, else_params)) = def.jumpif_params(term) else {
                            continue;
                        };

                        if *then_block == bid && *else_block == bid {
                            self.builder.position_at_end(pred_bb);
                            let cond = self.get_int_or_const(def, term.operands()[0]);
                            let Some(&then_op) = then_params.get(param_idx) else {
                                continue;
                            };
                            let Some(&else_op) = else_params.get(param_idx) else {
                                continue;
                            };
                            let then_value = self.get_or_const(def, then_op);
                            let else_value = self.get_or_const(def, else_op);
                            let selected = self
                                .builder
                                .build_select(cond, then_value, else_value, "")
                                .ok();
                            self.builder.position_at_end(self.blocks[&bid]);
                            let Some(selected) = selected else {
                                continue;
                            };
                            selected
                        } else if *then_block == bid {
                            let Some(&op) = then_params.get(param_idx) else {
                                continue;
                            };
                            self.get_or_const(def, op)
                        } else if *else_block == bid {
                            let Some(&op) = else_params.get(param_idx) else {
                                continue;
                            };
                            self.get_or_const(def, op)
                        } else {
                            continue;
                        }
                    }
                    _ => continue,
                };

                phi.add_incoming(&[(&incoming_val, pred_bb)]);
            }
        }
    }

    fn compile_block(&mut self, m: &fear::Module, def: &FunctionDef, bid: BlockId) {
        let llvm_bb = self.blocks[&bid];
        self.builder.position_at_end(llvm_bb);

        let block = def.block(bid).unwrap();

        for &inst_id in block.insts() {
            let inst = def.inst(inst_id).unwrap();
            self.compile_inst(m, def, inst);
        }
    }

    fn compile_inst(&mut self, _m: &fear::Module, def: &FunctionDef, inst: &Inst) {
        // tracing::trace!(
        //     "lowering inst: {:?}, operands: {:?}",
        //     inst.kind(),
        //     inst.operands()
        // );

        match inst.kind() {
            InstKind::IConst(x) => {
                let ty = def.type_of(inst.result_value().unwrap());
                let val = self.map_int_type(ty).const_int(*x as u64, false);
                self.values.insert(inst.result_value().unwrap(), val.into());
            }

            InstKind::FConst(bits) => {
                let ty = def.type_of(inst.result_value().unwrap());
                let val: BasicValueEnum = match ty {
                    Type::Float32 => {
                        let int = self
                            .context
                            .i32_type()
                            .const_int(*bits & 0xffff_ffff, false);
                        self.builder
                            .build_bit_cast(int, self.context.f32_type(), "")
                            .unwrap()
                            .into()
                    }
                    Type::Float64 => {
                        let int = self.context.i64_type().const_int(*bits, false);
                        self.builder
                            .build_bit_cast(int, self.context.f64_type(), "")
                            .unwrap()
                            .into()
                    }
                    _ => panic!("FConst with non-float type"),
                };
                self.values.insert(inst.result_value().unwrap(), val);
            }

            InstKind::GlobalAddr(gid) => {
                let global = self
                    .globals
                    .get(gid)
                    .copied()
                    .unwrap_or_else(|| panic!("unknown global: {:?}", gid));

                self.values.insert(
                    inst.result_value().unwrap(),
                    global.as_pointer_value().into(),
                );
            }

            InstKind::FuncAddr(func) => {
                let fn_val = *self.function(*func).expect("undeclared function");

                let ptr = fn_val.as_global_value().as_pointer_value();

                self.values.insert(inst.result_value().unwrap(), ptr.into());
            }

            InstKind::Add => self.bin_int(def, inst, |b, l, r| b.build_int_add(l, r, "").unwrap()),
            InstKind::Sub => self.bin_int(def, inst, |b, l, r| b.build_int_sub(l, r, "").unwrap()),
            InstKind::Mul => self.bin_int(def, inst, |b, l, r| b.build_int_mul(l, r, "").unwrap()),
            InstKind::Div { signed } => {
                let s = *signed;
                self.bin_int(def, inst, move |b, l, r| {
                    if s {
                        b.build_int_signed_div(l, r, "").unwrap()
                    } else {
                        b.build_int_unsigned_div(l, r, "").unwrap()
                    }
                });
            }
            InstKind::Rem { signed } => {
                let s = *signed;
                self.bin_int(def, inst, move |b, l, r| {
                    if s {
                        b.build_int_signed_rem(l, r, "").unwrap()
                    } else {
                        b.build_int_unsigned_rem(l, r, "").unwrap()
                    }
                });
            }
            InstKind::Neg => {
                self.un_int(def, inst, |b, v| {
                    let zero = v.get_type().const_zero();
                    b.build_int_sub(zero, v, "").unwrap()
                });
            }

            InstKind::Clz => {
                let intrinsic =
                    Intrinsic::find("llvm.ctlz").expect("llvm.ctlz intrinsic not found");
                let func = intrinsic
                    .get_declaration(
                        &self.module,
                        &[self
                            .map_int_type(def.type_of(*inst.operand(0).unwrap()))
                            .into()],
                    )
                    .expect("Failed to declare llvm.ctlz");

                let bzero = self.context.bool_type().const_zero();

                self.un_int(def, inst, |b, v| {
                    let call_site = b.build_call(func, &[v.into(), bzero.into()], "").unwrap();
                    call_site
                        .try_as_basic_value()
                        .unwrap_basic()
                        .into_int_value()
                });
            }

            InstKind::Ctz => {
                let intrinsic =
                    Intrinsic::find("llvm.cttz").expect("llvm.cttz intrinsic not found");
                let func = intrinsic
                    .get_declaration(
                        &self.module,
                        &[self
                            .map_int_type(def.type_of(*inst.operand(0).unwrap()))
                            .into()],
                    )
                    .expect("failed to declare llvm.cttz");

                let bzero = self.context.bool_type().const_zero();

                self.un_int(def, inst, |b, v| {
                    let call_site = b.build_call(func, &[v.into(), bzero.into()], "").unwrap();
                    call_site
                        .try_as_basic_value()
                        .unwrap_basic()
                        .into_int_value()
                });
            }

            InstKind::Popcnt => {
                let intrinsic =
                    Intrinsic::find("llvm.ctpop").expect("llvm.ctpop intrinsic not found");
                let func = intrinsic
                    .get_declaration(
                        &self.module,
                        &[self
                            .map_int_type(def.type_of(*inst.operand(0).unwrap()))
                            .into()],
                    )
                    .expect("failed to declare llvm.ctpop");

                self.un_int(def, inst, |b, v| {
                    let call_site = b.build_call(func, &[v.into()], "").unwrap();
                    call_site
                        .try_as_basic_value()
                        .unwrap_basic()
                        .into_int_value()
                });
            }

            InstKind::BSwap => {
                let intrinsic =
                    Intrinsic::find("llvm.bswap").expect("llvm.bswap intrinsic not found");
                let func = intrinsic
                    .get_declaration(
                        &self.module,
                        &[self
                            .map_int_type(def.type_of(*inst.operand(0).unwrap()))
                            .into()],
                    )
                    .expect("failed to declare llvm.bswap");

                self.un_int(def, inst, |b, v| {
                    let call_site = b.build_call(func, &[v.into()], "").unwrap();
                    call_site
                        .try_as_basic_value()
                        .unwrap_basic()
                        .into_int_value()
                });
            }

            InstKind::FAdd => {
                self.bin_float(def, inst, |b, l, r| b.build_float_add(l, r, "").unwrap())
            }
            InstKind::FSub => {
                self.bin_float(def, inst, |b, l, r| b.build_float_sub(l, r, "").unwrap())
            }
            InstKind::FMul => {
                self.bin_float(def, inst, |b, l, r| b.build_float_mul(l, r, "").unwrap())
            }
            InstKind::FDiv => {
                self.bin_float(def, inst, move |b, l, r| {
                    b.build_float_div(l, r, "").unwrap()
                });
            }
            InstKind::FRem => {
                self.bin_float(def, inst, move |b, l, r| {
                    b.build_float_rem(l, r, "").unwrap()
                });
            }
            InstKind::FNeg => {
                self.un_float(def, inst, |b, v| b.build_float_neg(v, "").unwrap());
            }

            InstKind::Not => self.un_int(def, inst, |b, v| b.build_not(v, "").unwrap()),
            InstKind::And => self.bin_int(def, inst, |b, l, r| b.build_and(l, r, "").unwrap()),
            InstKind::Or => self.bin_int(def, inst, |b, l, r| b.build_or(l, r, "").unwrap()),
            InstKind::Xor => self.bin_int(def, inst, |b, l, r| b.build_xor(l, r, "").unwrap()),
            InstKind::LShl => {
                self.bin_int(def, inst, |b, l, r| b.build_left_shift(l, r, "").unwrap())
            }
            InstKind::LShr => self.bin_int(def, inst, |b, l, r| {
                b.build_right_shift(l, r, false, "").unwrap()
            }),
            InstKind::AShr => self.bin_int(def, inst, |b, l, r| {
                b.build_right_shift(l, r, true, "").unwrap()
            }),

            InstKind::Cmp(kind) => {
                let lhs = self.get_int_or_const(def, inst.operands()[0]);
                let rhs = self.get_int_or_const(def, inst.operands()[1]);
                let pred = self.map_int_pred(*kind);
                let val = self.builder.build_int_compare(pred, lhs, rhs, "").unwrap();
                self.values.insert(inst.result_value().unwrap(), val.into());
            }

            InstKind::FCmp(kind) => {
                let lhs = self.get_float_or_const(def, inst.operands()[0]);
                let rhs = self.get_float_or_const(def, inst.operands()[1]);
                let pred = self.map_float_pred(*kind);
                let val = self
                    .builder
                    .build_float_compare(pred, lhs, rhs, "")
                    .unwrap();
                self.values.insert(inst.result_value().unwrap(), val.into());
            }

            InstKind::Alloca(ty) => {
                let llvm_ty = self.map_type(*ty);
                let ptr = self.builder.build_alloca(llvm_ty, "").unwrap();
                self.values.insert(inst.result_value().unwrap(), ptr.into());
            }

            InstKind::NAlloca(ty, size) => {
                let llvm_ty = self.map_type(*ty);
                let ptr = self
                    .builder
                    .build_array_alloca(
                        llvm_ty,
                        self.context.i64_type().const_int(*size as u64, true),
                        "",
                    )
                    .unwrap();
                self.values.insert(inst.result_value().unwrap(), ptr.into());
            }

            InstKind::Load { volatile } => {
                let ptr_val = self.get(inst.operands()[0]).into_pointer_value();
                let result_ty = def.type_of(inst.result_value().unwrap());
                let llvm_ty = self.map_type(result_ty);
                let load = self.builder.build_load(llvm_ty, ptr_val, "").unwrap();
                load.as_instruction_value()
                    .unwrap()
                    .set_volatile(*volatile)
                    .unwrap();
                self.values.insert(inst.result_value().unwrap(), load);
            }

            InstKind::Store { volatile } => {
                let ptr = self.get(inst.operands()[0]).into_pointer_value();
                let value = self.get(inst.operands()[1]);
                let store = self.builder.build_store(ptr, value).unwrap();
                store.set_volatile(*volatile).unwrap();
            }

            InstKind::PtrOffset => {
                let base = self.get(inst.operands()[0]).into_pointer_value();
                let offset = self.get_int_or_const(def, inst.operands()[1]);
                let i8_ty = self.context.i8_type();
                let ptr = unsafe { self.builder.build_gep(i8_ty, base, &[offset], "").unwrap() };
                self.values.insert(inst.result_value().unwrap(), ptr.into());
            }

            InstKind::ElementPtr(ty) => {
                let base = self.get(inst.operands()[0]).into_pointer_value();
                let offset = self.get_int_or_const(def, inst.operands()[1]);
                let ty = self.map_type(*ty);
                let ptr = unsafe { self.builder.build_gep(ty, base, &[offset], "").unwrap() };
                self.values.insert(inst.result_value().unwrap(), ptr.into());
            }

            InstKind::Call(fid) => {
                let callee = self.functions[fid];
                let args: Vec<BasicValueEnum> =
                    inst.operands().iter().map(|&op| self.get(op)).collect();

                let meta_args: Vec<_> = args.iter().map(|v| (*v).into()).collect();

                let call = self.builder.build_call(callee, &meta_args, "").unwrap();
                call.set_call_convention(callee.get_call_conventions());

                if let Some(res) = inst.result_value() {
                    let ret_val = call
                        .try_as_basic_value()
                        .basic()
                        .expect("call expected to return a value");
                    self.values.insert(res, ret_val);
                }
            }

            InstKind::CallIndirect(sig, cc) => {
                let (&ptr_op, arg_ops) = inst
                    .operands()
                    .split_first()
                    .expect("CallIndirect requires at least a function pointer");

                let callee = self.get(ptr_op).into_pointer_value();

                let meta_args: Vec<BasicMetadataValueEnum> =
                    arg_ops.iter().map(|&op| self.get(op).into()).collect();

                let fn_type = self.map_fn_type(sig.returns, &sig.params);

                let call = self
                    .builder
                    .build_indirect_call(fn_type, callee, &meta_args, "")
                    .unwrap();
                call.set_call_convention(self.map_callconv(*cc));

                if let Some(res) = inst.result_value() {
                    let ret_val = call
                        .try_as_basic_value()
                        .basic()
                        .expect("call expected to return a value");
                    self.values.insert(res, ret_val);
                }
            }

            InstKind::Cast(kind) => {
                let src_val = self.get(inst.operands()[0]);
                let dst_ty = def.type_of(inst.result_value().unwrap());
                let result = self.lower_cast(*kind, src_val, dst_ty);
                self.values.insert(inst.result_value().unwrap(), result);
            }

            InstKind::Jump(target) => {
                let target_bb = self.blocks[target];
                self.builder.build_unconditional_branch(target_bb).unwrap();
            }

            InstKind::JumpIf {
                then_block,
                else_block,
            } => {
                let cond = self.get(inst.operands()[0]).into_int_value();
                self.builder
                    .build_conditional_branch(
                        cond,
                        self.blocks[then_block],
                        self.blocks[else_block],
                    )
                    .unwrap();
            }

            InstKind::Ret => {
                if inst.operands().is_empty() {
                    self.builder.build_return(None).unwrap();
                } else {
                    let v = self.get(inst.operands()[0]);
                    self.builder.build_return(Some(&v)).unwrap();
                }
            }

            InstKind::Undef => {
                let dst_ty = def.type_of(inst.result_value().unwrap());
                let ty: BasicTypeEnum<'_> = self.map_type(dst_ty);
                use inkwell::types::BasicTypeEnum::*;
                let undef = match ty {
                    ArrayType(t) => t.get_undef().into(),
                    FloatType(t) => t.get_undef().into(),
                    IntType(t) => t.get_undef().into(),
                    PointerType(t) => t.get_undef().into(),
                    StructType(t) => t.get_undef().into(),
                    VectorType(t) => t.get_undef().into(),
                    ScalableVectorType(t) => t.get_undef().into(),
                };
                self.values.insert(inst.result_value().unwrap(), undef);
            }

            InstKind::Select => {
                let cond = self.get_int_or_const(def, inst.operands()[0]);
                let tvalue = self.get(inst.operands()[1]);
                let evalue = self.get(inst.operands()[2]);
                let result = self.builder.build_select(cond, tvalue, evalue, "").unwrap();
                self.values.insert(inst.result_value().unwrap(), result);
            }

            InstKind::Unreachable => {
                self.builder.build_unreachable().unwrap();
            }

            InstKind::DebugTrap => {
                let debugtrap =
                    Intrinsic::find("llvm.debugtrap").expect("llvm.debugtrap intrinsic not found");
                let debugtrap_fn = debugtrap
                    .get_declaration(&self.module, &[])
                    .expect("Failed to declare llvm.debugtrap");
                self.builder.build_call(debugtrap_fn, &[], "").unwrap();
            }
        }
    }

    fn lower_cast(
        &self,
        kind: CastKind,
        src: BasicValueEnum<'ctx>,
        dst_ty: Type,
    ) -> BasicValueEnum<'ctx> {
        // todo: type checking when cast
        match kind {
            CastKind::Zext => {
                let int_ty = self.map_int_type(dst_ty);
                self.builder
                    .build_int_z_extend(src.into_int_value(), int_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::Sext => {
                let int_ty = self.map_int_type(dst_ty);
                self.builder
                    .build_int_s_extend(src.into_int_value(), int_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::Trunc => {
                let int_ty = self.map_int_type(dst_ty);
                self.builder
                    .build_int_truncate(src.into_int_value(), int_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::Bitcast => {
                let dst = self.map_type(dst_ty);
                self.builder.build_bit_cast(src, dst, "").unwrap().into()
            }
            CastKind::SIToFP => {
                let int_val = src.into_int_value();
                let float_ty = self.map_float_type(dst_ty);
                self.builder
                    .build_signed_int_to_float(int_val, float_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::UIToFP => {
                let int_val = src.into_int_value();
                let float_ty = self.map_float_type(dst_ty);
                self.builder
                    .build_unsigned_int_to_float(int_val, float_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::FPToSI => {
                let float_val = src.into_float_value();
                let int_ty = self.map_int_type(dst_ty);
                self.builder
                    .build_float_to_signed_int(float_val, int_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::FPToUI => {
                let float_val = src.into_float_value();
                let int_ty = self.map_int_type(dst_ty);
                self.builder
                    .build_float_to_unsigned_int(float_val, int_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::FPromote => {
                let float_val = src.into_float_value();
                let ty = self.map_float_type(dst_ty);
                self.builder
                    .build_float_cast(float_val, ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::FTrunc => {
                let float_val = src.into_float_value();
                let ty = self.map_float_type(dst_ty);
                self.builder
                    .build_float_cast(float_val, ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::IntToPtr => {
                let int_val = src.into_int_value();
                let ptr_ty = self.map_type(dst_ty).into_pointer_type();
                self.builder
                    .build_int_to_ptr(int_val, ptr_ty, "")
                    .unwrap()
                    .into()
            }
            CastKind::PtrToInt => {
                let ptr_val = src.into_pointer_value();
                let int_ty = self.map_int_type(dst_ty);
                self.builder
                    .build_ptr_to_int(ptr_val, int_ty, "")
                    .unwrap()
                    .into()
            }
        }
    }

    fn bin_int<F>(&mut self, def: &FunctionDef, inst: &Inst, f: F)
    where
        F: Fn(
            &Builder<'ctx>,
            inkwell::values::IntValue<'ctx>,
            inkwell::values::IntValue<'ctx>,
        ) -> inkwell::values::IntValue<'ctx>,
    {
        let a = self.get_int_or_const(def, inst.operands()[0]);
        let b = self.get_int_or_const(def, inst.operands()[1]);
        let res = f(&self.builder, a, b);
        self.values.insert(inst.result_value().unwrap(), res.into());
    }

    fn un_int<F>(&mut self, def: &FunctionDef, inst: &Inst, f: F)
    where
        F: Fn(&Builder<'ctx>, inkwell::values::IntValue<'ctx>) -> inkwell::values::IntValue<'ctx>,
    {
        let a = self.get_int_or_const(def, inst.operands()[0]);
        let res = f(&self.builder, a);
        self.values.insert(inst.result_value().unwrap(), res.into());
    }

    fn bin_float<F>(&mut self, def: &FunctionDef, inst: &Inst, f: F)
    where
        F: Fn(
            &Builder<'ctx>,
            inkwell::values::FloatValue<'ctx>,
            inkwell::values::FloatValue<'ctx>,
        ) -> inkwell::values::FloatValue<'ctx>,
    {
        let a = self.get_float_or_const(def, inst.operands()[0]);
        let b = self.get_float_or_const(def, inst.operands()[1]);
        let res = f(&self.builder, a, b);
        self.values.insert(inst.result_value().unwrap(), res.into());
    }

    fn un_float<F>(&mut self, def: &FunctionDef, inst: &Inst, f: F)
    where
        F: Fn(
            &Builder<'ctx>,
            inkwell::values::FloatValue<'ctx>,
        ) -> inkwell::values::FloatValue<'ctx>,
    {
        let a = self.get_float_or_const(def, inst.operands()[0]);
        let res = f(&self.builder, a);
        self.values.insert(inst.result_value().unwrap(), res.into());
    }

    #[allow(unused)]
    fn unary<F>(&mut self, def: &FunctionDef, inst: &Inst, f: F)
    where
        F: Fn(
            &Builder<'ctx>,
            inkwell::values::BasicValueEnum<'ctx>,
        ) -> inkwell::values::BasicValueEnum<'ctx>,
    {
        let a = self.get_or_const(def, inst.operands()[0]);
        let res = f(&self.builder, a);
        self.values.insert(inst.result_value().unwrap(), res);
    }

    #[allow(unused)]
    fn binary<F>(&mut self, def: &FunctionDef, inst: &Inst, f: F)
    where
        F: Fn(
            &Builder<'ctx>,
            inkwell::values::BasicValueEnum<'ctx>,
        ) -> inkwell::values::BasicValueEnum<'ctx>,
    {
        let a = self.get_or_const(def, inst.operands()[0]);
        let res = f(&self.builder, a);
        self.values.insert(inst.result_value().unwrap(), res);
    }

    fn get_or_const(&self, def: &FunctionDef, v: ValueId) -> BasicValueEnum<'ctx> {
        if let Some(c) = def.int_const(v) {
            let ty = self.map_int_type(def.type_of(v));
            return ty.const_int(c as u64, false).into();
        }

        if def.type_of(v).is_float() {
            return self.get_float_or_const(def, v).into();
        }

        self.get(v)
    }

    fn get_int_or_const(&self, def: &FunctionDef, v: ValueId) -> IntValue<'ctx> {
        if let Some(c) = def.int_const(v) {
            let ty = self.map_int_type(def.type_of(v));
            ty.const_int(c as u64, false)
        } else {
            self.get(v).into_int_value()
        }
    }

    fn get_float_or_const(&self, def: &FunctionDef, v: ValueId) -> FloatValue<'ctx> {
        if let Some(bits) = def.float_const_bits(v) {
            match def.type_of(v) {
                Type::Float32 => {
                    let int = self.context.i32_type().const_int(bits & 0xffff_ffff, false);
                    self.builder
                        .build_bit_cast(int, self.context.f32_type(), "")
                        .unwrap()
                        .into_float_value()
                }
                Type::Float64 => {
                    let int = self.context.i64_type().const_int(bits, false);
                    self.builder
                        .build_bit_cast(int, self.context.f64_type(), "")
                        .unwrap()
                        .into_float_value()
                }
                _ => panic!("floating-point constant has non-floating type"),
            }
        } else if let Some(c) = def.float_const(v) {
            let ty = self.map_float_type(def.type_of(v));
            ty.const_float(c)
        } else {
            self.get(v).into_float_value()
        }
    }

    fn get(&self, v: ValueId) -> BasicValueEnum<'ctx> {
        self.values.get(&v).copied().unwrap_or_else(|| {
            tracing::error!("missing value: {}", v);
            tracing::error!(
                "available values: {:?}",
                self.values.keys().collect::<Vec<_>>()
            );
            panic!("missing value: {}", v)
        })
    }
}
