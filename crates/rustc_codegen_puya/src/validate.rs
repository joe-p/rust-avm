//! MIR validation pass for `rustc_codegen_puya`.
//!
//! Runs on every reachable MIR `Body` before lowering and emits clear compile-time
//! diagnostics (`tcx.dcx().span_err`) rejecting Rust constructs that are incompatible
//! with Algorand AVM's zero-linear-memory execution model:
//! - Floating-point types (`f16`, `f32`, `f64`, `f128`) and float casts.
//! - Raw pointers (`*const T`, `*mut T`), pointer arithmetic (`offset`), and pointer casts.
//! - Heap allocation (`alloc` crate types and calls).
//! - Dynamic dispatch (`dyn Trait`) and indirect calls through function pointers (`fn(...)`).
//! - References (`&T`, `&mut T`) stored inside structs, enums, or unions.
//! - Inline assembly, thread-locals, and coroutines.

use std::collections::HashSet;

use rustc_middle::mir::{
    BasicBlock, BinOp, Body, CastKind, Local, Operand, Place, Rvalue, StatementKind,
    TerminatorKind,
};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, Ty, TyCtxt, TypingEnv};
use rustc_span::Span;

/// Validates a monomorphized MIR `body` for AVM compatibility.
///
/// `panic_blocks` are basic blocks that unconditionally lead to a panic (`err`) and are
/// collapsed before lowering; statements and compiler-generated formatting locals used
/// exclusively in `panic_blocks` are skipped so `panic!("...")` / `assert!(...)` do not
/// trigger false-positive diagnostics on `core::fmt::Arguments`.
///
/// Returns `true` if no validation errors were emitted for this body.
pub fn validate_body<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &Body<'tcx>,
    panic_blocks: &HashSet<BasicBlock>,
) -> bool {
    let mut validator = MirValidator {
        tcx,
        instance,
        typing_env: TypingEnv::fully_monomorphized(),
        body,
        has_errors: false,
        reported_ty_spans: HashSet::new(),
    };

    validator.run(panic_blocks);
    !validator.has_errors
}

struct MirValidator<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    typing_env: TypingEnv<'tcx>,
    body: &'a Body<'tcx>,
    has_errors: bool,
    /// Deduplicate identical `(ty, span)` diagnostics within a body.
    reported_ty_spans: HashSet<(Ty<'tcx>, Span)>,
}

impl<'a, 'tcx> MirValidator<'a, 'tcx> {
    fn subst_ty(&self, ty: Ty<'tcx>) -> Ty<'tcx> {
        self.instance.instantiate_mir_and_normalize_erasing_regions(
            self.tcx,
            self.typing_env,
            ty::EarlyBinder::bind(self.tcx, ty),
        )
    }

    fn err(&mut self, span: Span, msg: impl Into<String>) {
        self.tcx.dcx().span_err(span, msg.into());
        self.has_errors = true;
    }

    fn run(&mut self, panic_blocks: &HashSet<BasicBlock>) {
        // 1. Always validate return place (`_0`) and arguments (`1..=arg_count`).
        let mut active_locals: HashSet<Local> = HashSet::new();
        active_locals.insert(rustc_middle::mir::RETURN_PLACE);
        for i in 1..=self.body.arg_count {
            active_locals.insert(Local::from_usize(i));
        }

        // 2. Walk all non-panic blocks to collect active locals and validate statements/terminators.
        for (bb, bb_data) in self.body.basic_blocks.iter_enumerated() {
            if panic_blocks.contains(&bb) {
                continue;
            }

            for stmt in &bb_data.statements {
                let span = stmt.source_info.span;
                match &stmt.kind {
                    StatementKind::Assign(assign) => {
                        let (place, rvalue) = &**assign;
                        active_locals.insert(place.local);
                        self.collect_rvalue_locals(rvalue, &mut active_locals);
                        self.validate_rvalue(rvalue, span);
                    }
                    StatementKind::SetDiscriminant { place, .. } => {
                        active_locals.insert(place.local);
                    }
                    StatementKind::Intrinsic(intrinsic) => {
                        use rustc_middle::mir::NonDivergingIntrinsic;
                        match &**intrinsic {
                            NonDivergingIntrinsic::Assume(op) => {
                                self.collect_operand_locals(op, &mut active_locals);
                            }
                            NonDivergingIntrinsic::CopyNonOverlapping(_) => {
                                self.err(
                                    span,
                                    "raw pointer copy (`copy_nonoverlapping`) is not supported on AVM",
                                );
                            }
                        }
                    }
                    StatementKind::StorageLive(_)
                    | StatementKind::StorageDead(_)
                    | StatementKind::StorageAlloc(_)
                    | StatementKind::FakeRead(_)
                    | StatementKind::PlaceMention(_)
                    | StatementKind::AscribeUserType(_, _)
                    | StatementKind::Coverage(_)
                    | StatementKind::ConstEvalCounter
                    | StatementKind::Nop
                    | StatementKind::BackwardIncompatibleDropHint { .. } => {}
                }
            }

            let term = &bb_data.terminator;
            let span = term.source_info.span;
            match &term.kind {
                TerminatorKind::SwitchInt { discr, .. } => {
                    self.collect_operand_locals(discr, &mut active_locals);
                    let discr_ty = self.subst_ty(discr.ty(self.body, self.tcx));
                    self.validate_ty(discr_ty, span, false, &mut HashSet::new());
                }
                TerminatorKind::Assert { cond, .. } => {
                    self.collect_operand_locals(cond, &mut active_locals);
                }
                TerminatorKind::Call {
                    func,
                    args,
                    destination,
                    ..
                } => {
                    self.collect_operand_locals(func, &mut active_locals);
                    for arg in args {
                        self.collect_operand_locals(&arg.node, &mut active_locals);
                    }
                    active_locals.insert(destination.local);

                    let func_ty = self.subst_ty(func.ty(self.body, self.tcx));
                    match func_ty.kind() {
                        ty::FnDef(callee_def_id, _) => {
                            if crate::attrs::intrinsic_name(self.tcx, callee_def_id).is_some() {
                                // AVM intrinsic stub: lowered directly to TEAL opcodes.
                            } else {
                                let krate_name = self.tcx.crate_name(callee_def_id.krate);
                                let def_path =
                                    crate::lower::canonical_def_path(self.tcx, callee_def_id);
                                if krate_name.as_str() == "alloc"
                                    || def_path.starts_with("core::alloc::")
                                {
                                    self.err(
                                        span,
                                        format!(
                                            "heap allocation (`{def_path}`) is not supported on AVM"
                                        ),
                                    );
                                }
                            }
                        }
                        ty::FnPtr(..) => {
                            self.err(
                                span,
                                format!(
                                    "indirect call through function pointer `{func_ty}` is not supported on AVM"
                                ),
                            );
                        }
                        _ => {
                            self.err(
                                span,
                                format!(
                                    "dynamic or indirect call `{func_ty}` is not supported on AVM"
                                ),
                            );
                        }
                    }
                }
                TerminatorKind::InlineAsm { .. } => {
                    self.err(span, "inline assembly is not supported on AVM");
                }
                TerminatorKind::Yield { .. } | TerminatorKind::CoroutineDrop => {
                    self.err(span, "coroutines/async generators are not supported on AVM");
                }
                TerminatorKind::TailCall { .. } => {
                    self.err(span, "tail calls are not supported on AVM");
                }
                TerminatorKind::Goto { .. }
                | TerminatorKind::Return
                | TerminatorKind::Unreachable
                | TerminatorKind::Drop { .. }
                | TerminatorKind::UnwindResume
                | TerminatorKind::UnwindTerminate(_)
                | TerminatorKind::FalseEdge { .. }
                | TerminatorKind::FalseUnwind { .. } => {}
            }
        }

        // 3. Validate types of all active locals in declaration order.
        for (local, decl) in self.body.local_decls.iter_enumerated() {
            if !active_locals.contains(&local) {
                continue;
            }
            let ty = self.subst_ty(decl.ty);
            let span = if decl.source_info.span.is_dummy() {
                self.body.span
            } else {
                decl.source_info.span
            };
            self.validate_ty(ty, span, false, &mut HashSet::new());
        }
    }

    fn collect_operand_locals(&self, op: &Operand<'tcx>, out: &mut HashSet<Local>) {
        match op {
            Operand::Copy(place) | Operand::Move(place) => {
                out.insert(place.local);
            }
            Operand::Constant(_) | Operand::RuntimeChecks(_) => {}
        }
    }

    fn collect_rvalue_locals(&self, rvalue: &Rvalue<'tcx>, out: &mut HashSet<Local>) {
        match rvalue {
            Rvalue::Use(op, _)
            | Rvalue::Repeat(op, _)
            | Rvalue::Cast(_, op, _)
            | Rvalue::UnaryOp(_, op)
            | Rvalue::WrapUnsafeBinder(op, _) => {
                self.collect_operand_locals(op, out);
            }
            Rvalue::BinaryOp(_, ops) => {
                self.collect_operand_locals(&ops.0, out);
                self.collect_operand_locals(&ops.1, out);
            }
            Rvalue::Ref(_, _, place)
            | Rvalue::Reborrow(_, _, place)
            | Rvalue::RawPtr(_, place)
            | Rvalue::Discriminant(place)
            | Rvalue::CopyForDeref(place) => {
                out.insert(place.local);
            }
            Rvalue::Aggregate(_, ops) => {
                for op in ops {
                    self.collect_operand_locals(op, out);
                }
            }
            Rvalue::ThreadLocalRef(_) => {}
        }
    }

    fn validate_rvalue(&mut self, rvalue: &Rvalue<'tcx>, span: Span) {
        match rvalue {
            Rvalue::RawPtr(_, _) => {
                self.err(
                    span,
                    "raw pointer creation (`*const`/`*mut`) is not supported on AVM",
                );
            }
            Rvalue::ThreadLocalRef(_) => {
                self.err(span, "thread-local storage is not supported on AVM");
            }
            Rvalue::BinaryOp(BinOp::Offset, _) => {
                self.err(
                    span,
                    "raw pointer arithmetic (`offset`) is not supported on AVM",
                );
            }
            Rvalue::Cast(cast_kind, op, target_ty) => {
                let target_ty = self.subst_ty(*target_ty);
                let src_ty = self.subst_ty(op.ty(self.body, self.tcx));
                match cast_kind {
                    CastKind::PointerExposeProvenance
                    | CastKind::PointerWithExposedProvenance
                    | CastKind::PtrToPtr
                    | CastKind::FnPtrToPtr
                    | CastKind::BoxDerefTransmute => {
                        self.err(
                            span,
                            format!(
                                "raw pointer cast `{src_ty} as {target_ty}` is not supported on AVM"
                            ),
                        );
                    }
                    CastKind::FloatToInt | CastKind::IntToFloat | CastKind::FloatToFloat => {
                        self.err(
                            span,
                            format!(
                                "floating-point cast `{src_ty} as {target_ty}` is not supported on AVM"
                            ),
                        );
                    }
                    CastKind::PointerCoercion(
                        PointerCoercion::ReifyFnPointer(_)
                        | PointerCoercion::UnsafeFnPointer
                        | PointerCoercion::ClosureFnPointer(_),
                        _,
                    ) => {
                        self.err(
                            span,
                            format!(
                                "coercion to function pointer `{target_ty}` is not supported on AVM"
                            ),
                        );
                    }
                    CastKind::PointerCoercion(PointerCoercion::Unsize, _) => {
                        if self.ty_contains_dynamic(target_ty, &mut HashSet::new()) {
                            self.err(
                                span,
                                format!(
                                    "dynamic dispatch coercion to `{target_ty}` is not supported on AVM"
                                ),
                            );
                        }
                    }
                    CastKind::PointerCoercion(
                        PointerCoercion::MutToConstPointer | PointerCoercion::ArrayToPointer,
                        _,
                    ) => {
                        self.err(
                            span,
                            format!("raw pointer coercion `{target_ty}` is not supported on AVM"),
                        );
                    }
                    CastKind::IntToInt | CastKind::Transmute | CastKind::Subtype => {}
                }
                self.validate_ty(src_ty, span, false, &mut HashSet::new());
                self.validate_ty(target_ty, span, false, &mut HashSet::new());
            }
            Rvalue::Aggregate(_, ops) => {
                for op in ops {
                    let ty = self.subst_ty(op.ty(self.body, self.tcx));
                    self.validate_ty(ty, span, false, &mut HashSet::new());
                }
            }
            Rvalue::Ref(_, _, place) => {
                self.validate_place_ty(place, span);
            }
            _ => {}
        }
    }

    fn validate_place_ty(&mut self, place: &Place<'tcx>, span: Span) {
        let place_ty = self.subst_ty(place.ty(&self.body.local_decls, self.tcx).ty);
        self.validate_ty(place_ty, span, false, &mut HashSet::new());
    }

    fn validate_ty(
        &mut self,
        ty: Ty<'tcx>,
        span: Span,
        in_adt: bool,
        visited: &mut HashSet<(Ty<'tcx>, bool)>,
    ) {
        if !visited.insert((ty, in_adt)) {
            return;
        }

        match ty.kind() {
            ty::Float(_) => {
                if self.reported_ty_spans.insert((ty, span)) {
                    self.err(
                        span,
                        format!(
                            "floating-point type `{ty}` is not supported on AVM (AVM supports uint64 and bytes only)"
                        ),
                    );
                }
            }
            ty::RawPtr(_, _) => {
                if self.reported_ty_spans.insert((ty, span)) {
                    self.err(
                        span,
                        format!(
                            "raw pointer type `{ty}` is not supported on AVM (linear memory emulation is disabled)"
                        ),
                    );
                }
            }
            ty::Dynamic(_, _) => {
                if self.reported_ty_spans.insert((ty, span)) {
                    self.err(
                        span,
                        format!("dynamic dispatch type `{ty}` is not supported on AVM"),
                    );
                }
            }
            ty::FnPtr(_, _) => {
                if self.reported_ty_spans.insert((ty, span)) {
                    self.err(
                        span,
                        format!(
                            "function pointer type `{ty}` is not supported on AVM (use static calls or generics)"
                        ),
                    );
                }
            }
            ty::Ref(_, inner, _) => {
                if in_adt {
                    if self.reported_ty_spans.insert((ty, span)) {
                        self.err(
                            span,
                            format!(
                                "reference `{ty}` stored inside a struct/enum is not supported on AVM"
                            ),
                        );
                    }
                } else {
                    self.validate_ty(inner, span, false, visited);
                }
            }
            ty::Adt(adt_def, args) => {
                if adt_def.is_phantom_data() || crate::attrs::is_opaque_bytes(self.tcx, adt_def.did())
                {
                    return;
                }
                let krate_name = self.tcx.crate_name(adt_def.did().krate);
                if krate_name.as_str() == "alloc" {
                    if self.reported_ty_spans.insert((ty, span)) {
                        self.err(
                            span,
                            format!(
                                "heap-allocated type `{ty}` from `alloc` is not supported on AVM"
                            ),
                        );
                    }
                    return;
                }
                for field in adt_def.all_fields() {
                    let field_ty = self.subst_ty(field.ty(self.tcx, args).skip_normalization());
                    self.validate_ty(field_ty, span, true, visited);
                }
            }
            ty::Tuple(elems) => {
                for elem in elems {
                    self.validate_ty(elem, span, in_adt, visited);
                }
            }
            ty::Array(elem, _) | ty::Slice(elem) | ty::Pat(elem, _) | ty::View(_, _, elem) => {
                self.validate_ty(elem, span, in_adt, visited);
            }
            ty::Closure(_, args) => {
                let upvars_ty = self.subst_ty(args.as_closure().tupled_upvars_ty());
                self.validate_ty(upvars_ty, span, true, visited);
            }
            ty::Coroutine(_, _) | ty::CoroutineWitness(_, _) => {
                if self.reported_ty_spans.insert((ty, span)) {
                    self.err(
                        span,
                        format!("coroutine type `{ty}` is not supported on AVM"),
                    );
                }
            }
            ty::Bool
            | ty::Char
            | ty::Int(_)
            | ty::Uint(_)
            | ty::Str
            | ty::Foreign(_)
            | ty::FnDef(_, _)
            | ty::Never
            | ty::UnsafeBinder(_)
            | ty::Alias(_, _)
            | ty::Param(_)
            | ty::Bound(_, _)
            | ty::Placeholder(_)
            | ty::Infer(_)
            | ty::Error(_)
            | ty::CoroutineClosure(_, _) => {}
        }
    }

    fn ty_contains_dynamic(&self, ty: Ty<'tcx>, visited: &mut HashSet<Ty<'tcx>>) -> bool {
        if !visited.insert(ty) {
            return false;
        }
        match ty.kind() {
            ty::Dynamic(_, _) => true,
            ty::Ref(_, inner, _)
            | ty::RawPtr(inner, _)
            | ty::Array(inner, _)
            | ty::Slice(inner)
            | ty::Pat(inner, _) => self.ty_contains_dynamic(inner, visited),
            ty::Tuple(elems) => elems.iter().any(|e| self.ty_contains_dynamic(e, visited)),
            ty::Adt(adt_def, args) if !adt_def.is_phantom_data() => adt_def.all_fields().any(|f| {
                let f_ty = self.subst_ty(f.ty(self.tcx, args).skip_normalization());
                self.ty_contains_dynamic(f_ty, visited)
            }),
            ty::Closure(_, args) => {
                let upvars_ty = self.subst_ty(args.as_closure().tupled_upvars_ty());
                self.ty_contains_dynamic(upvars_ty, visited)
            }
            _ => false,
        }
    }
}
