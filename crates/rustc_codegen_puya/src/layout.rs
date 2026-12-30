//! AVM stack/slot layout classification for monomorphized Rust types:
//! - ZSTs (`()`, `PhantomData<T>`, unit structs) -> 0 slots.
//! - Scalars (`u8`/`u16`/`u32`/`u64`/`usize`/`bool`/`char`) -> 1 `uint64` slot.
//! - Opaque AVM bytes (`Bytes`, `Address`, `String`, `BigUInt`, `&[u8]`, `&str`, `[u8; N]`) -> 1 `bytes` slot.
//! - Packed structs (`#[puya_macros::packed]`) -> 1 `bytes` slot with fixed field byte offsets.
//! - Local structs & tuples (SROA) -> flattened leaf slots (`N` slots).
//! - Closures -> SROA layout of their captured upvars tuple.
//! - Simple & tagged enums -> discriminant slot 0 + max variant payload slots.
//! - `&T` (non-byte) -> passed by value as `T`'s layout; `&mut T` -> copy-in/copy-out.

use rustc_abi::VariantIdx;
use rustc_middle::ty::{self, Ty, TyCtxt, TypingEnv, UintTy};

use crate::attrs;

/// Classification of a single field inside a `#[puya_macros::packed]` struct.
#[derive(Clone, Debug)]
pub enum PackedFieldKind {
    Bool,
    U8,
    U16,
    U32,
    U64,
    /// Fixed-width raw bytes (`Address` = 32, `[u8; N]` = N, nested packed struct = inner len).
    FixedBytes,
}

#[derive(Clone, Debug)]
pub struct PackedField<'tcx> {
    pub offset: u64,
    pub len: u64,
    pub kind: PackedFieldKind,
    pub ty: Ty<'tcx>,
}

#[derive(Clone, Debug)]
pub struct SroaField<'tcx> {
    pub slot_offset: usize,
    pub slot_count: usize,
    pub ty: Ty<'tcx>,
    pub layout: AvmLayout<'tcx>,
}

#[derive(Clone, Debug)]
pub enum AvmLayout<'tcx> {
    /// Zero-sized type: 0 stack slots.
    Zst,
    /// 1 AVM `uint64` stack slot.
    ScalarUint,
    /// 1 AVM `bytes` stack slot.
    ScalarBytes,
    /// 1 AVM `bytes` stack slot holding fixed-offset packed fields.
    PackedStruct {
        total_len: u64,
        fields: Vec<PackedField<'tcx>>,
    },
    /// SROA-flattened struct or tuple occupying `total_slots` leaf slots.
    SroaAggregate {
        fields: Vec<SroaField<'tcx>>,
        total_slots: usize,
    },
    /// Enum: slot 0 = discriminant (`uint64`), slots `1..total_slots` = variant payload.
    Enum {
        discriminants: Vec<u64>,
        variants: Vec<Vec<SroaField<'tcx>>>,
        total_slots: usize,
    },
    /// Shared reference `&T` (excluding byte slices `&[u8]`/`&str`/`&[u8; N]` which are `ScalarBytes`).
    SharedRef {
        inner: Box<AvmLayout<'tcx>>,
    },
    /// Mutable reference `&mut T` lowered via local alias resolution and copy-in/copy-out calls.
    MutRef {
        inner: Box<AvmLayout<'tcx>>,
    },
}

impl<'tcx> AvmLayout<'tcx> {
    /// Number of AVM stack slots occupied by a value of this layout.
    pub fn slot_count(&self) -> usize {
        match self {
            AvmLayout::Zst => 0,
            AvmLayout::ScalarUint
            | AvmLayout::ScalarBytes
            | AvmLayout::PackedStruct { .. } => 1,
            AvmLayout::SroaAggregate { total_slots, .. } => *total_slots,
            AvmLayout::Enum { total_slots, .. } => *total_slots,
            AvmLayout::SharedRef { inner } | AvmLayout::MutRef { inner } => inner.slot_count(),
        }
    }

    pub fn is_zst(&self) -> bool {
        self.slot_count() == 0
    }

    /// Unwraps `SharedRef` / `MutRef` to get the pointee layout.
    pub fn deref_layout(&self) -> &AvmLayout<'tcx> {
        match self {
            AvmLayout::SharedRef { inner } | AvmLayout::MutRef { inner } => inner,
            other => other,
        }
    }
}

/// Returns `true` if `ty` is a byte-slice-like reference (`&[u8]`, `&str`, `&[u8; N]`)
/// represented directly as a single AVM `bytes` value rather than a Rust place reference.
pub fn is_byte_slice_ref<'tcx>(ty: Ty<'tcx>) -> bool {
    match ty.kind() {
        ty::Ref(_, inner, rustc_hir::Mutability::Not) => match inner.kind() {
            ty::Str => true,
            ty::Slice(elem) => matches!(elem.kind(), ty::Uint(UintTy::U8)),
            ty::Array(elem, _) => matches!(elem.kind(), ty::Uint(UintTy::U8)),
            _ => false,
        },
        _ => false,
    }
}

/// Returns the fixed byte length if `ty` is a valid fixed-size field inside a `#[packed]` struct.
pub fn packed_field_info<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<(u64, PackedFieldKind)> {
    match ty.kind() {
        ty::Bool => Some((1, PackedFieldKind::Bool)),
        ty::Uint(UintTy::U8) => Some((1, PackedFieldKind::U8)),
        ty::Uint(UintTy::U16) => Some((2, PackedFieldKind::U16)),
        ty::Uint(UintTy::U32) => Some((4, PackedFieldKind::U32)),
        ty::Uint(UintTy::U64 | UintTy::Usize) => Some((8, PackedFieldKind::U64)),
        ty::Array(elem, len_const) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
            let n = len_const.try_to_target_usize(tcx)?;
            Some((n, PackedFieldKind::FixedBytes))
        }
        ty::Adt(adt_def, args) => {
            if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                let path = crate::lower::canonical_def_path(tcx, adt_def.did());
                if path.ends_with("::Address") {
                    return Some((32, PackedFieldKind::FixedBytes));
                }
                if path.ends_with("::BigUInt") {
                    return Some((64, PackedFieldKind::FixedBytes));
                }
                if path.ends_with("::FixedBytes") {
                    let n = args.consts().next()?.try_to_target_usize(tcx)?;
                    return Some((n, PackedFieldKind::FixedBytes));
                }
                return None;
            }
            if crate::lower::canonical_def_path(tcx, adt_def.did()).ends_with("::arc4::UInt") {
                let bits = args.consts().next()?.try_to_target_usize(tcx)?;
                if bits == 0 || bits % 8 != 0 || bits > 512 {
                    return None;
                }
                return Some((bits / 8, PackedFieldKind::FixedBytes));
            }
            if attrs::is_packed_struct(tcx, adt_def.did()) {
                let layout = compute_packed_struct(tcx, adt_def, args).ok()?;
                if let AvmLayout::PackedStruct { total_len, .. } = layout {
                    return Some((total_len, PackedFieldKind::FixedBytes));
                }
            }
            // Single-field newtype over a packed scalar (e.g. `AppId(u64)`, `AssetId(u64)`).
            if adt_def.is_struct() {
                let non_zst: Vec<Ty<'tcx>> = adt_def
                    .non_enum_variant()
                    .fields
                    .iter()
                    .map(|f| {
                        tcx.normalize_erasing_regions(
                            TypingEnv::fully_monomorphized(),
                            f.ty(tcx, args),
                        )
                    })
                    .filter(|t| !is_rustc_zst(tcx, *t))
                    .collect();
                if non_zst.len() == 1 {
                    return packed_field_info(tcx, non_zst[0]);
                }
            }
            None
        }
        _ => None,
    }
}

fn compute_packed_struct<'tcx>(
    tcx: TyCtxt<'tcx>,
    adt_def: ty::AdtDef<'tcx>,
    args: ty::GenericArgs<'tcx>,
) -> Result<AvmLayout<'tcx>, ()> {
    if !adt_def.is_struct() {
        return Err(());
    }
    let typing_env = TypingEnv::fully_monomorphized();
    let variant = adt_def.non_enum_variant();
    let mut offset: u64 = 0;
    let mut fields = Vec::with_capacity(variant.fields.len());

    for field in &variant.fields {
        let field_ty = tcx.normalize_erasing_regions(typing_env, field.ty(tcx, args));
        if is_rustc_zst(tcx, field_ty) {
            fields.push(PackedField {
                offset,
                len: 0,
                kind: PackedFieldKind::FixedBytes,
                ty: field_ty,
            });
            continue;
        }
        let Some((len, kind)) = packed_field_info(tcx, field_ty) else {
            return Err(());
        };
        fields.push(PackedField {
            offset,
            len,
            kind,
            ty: field_ty,
        });
        offset = offset.checked_add(len).ok_or(())?;
    }

    Ok(AvmLayout::PackedStruct {
        total_len: offset,
        fields,
    })
}

pub fn is_rustc_zst<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    let typing_env = TypingEnv::fully_monomorphized();
    tcx.layout_of(typing_env.as_query_input(ty))
        .map(|l| l.is_zst())
        .unwrap_or(false)
}

/// Computes the AVM stack/slot layout of a monomorphized, normalized Rust type.
///
/// NOTE: Never formats `Ty<'tcx>` via `Display` here, since `Display` queries
/// `trimmed_def_paths` and would cause rustc to ICE if the error is ignored for
/// dead panic-formatting locals.
pub fn compute_layout<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Result<AvmLayout<'tcx>, ()> {
    if is_byte_slice_ref(ty) {
        return Ok(AvmLayout::ScalarBytes);
    }

    if is_rustc_zst(tcx, ty) {
        return Ok(AvmLayout::Zst);
    }

    match ty.kind() {
        ty::Bool | ty::Char | ty::Uint(_) | ty::Int(_) => Ok(AvmLayout::ScalarUint),

        ty::Array(elem, _) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
            Ok(AvmLayout::ScalarBytes)
        }

        ty::Array(elem, len_const) => {
            let n = len_const.try_to_target_usize(tcx).ok_or(())? as usize;
            if n == 0 {
                return Ok(AvmLayout::Zst);
            }
            let elem_layout = compute_layout(tcx, elem)?;
            let elem_slots = elem_layout.slot_count();
            if elem_slots == 0 {
                return Ok(AvmLayout::Zst);
            }
            let mut fields = Vec::with_capacity(n);
            for i in 0..n {
                fields.push(SroaField {
                    slot_offset: i * elem_slots,
                    slot_count: elem_slots,
                    ty: elem,
                    layout: elem_layout.clone(),
                });
            }
            Ok(AvmLayout::SroaAggregate {
                fields,
                total_slots: n * elem_slots,
            })
        }

        ty::Ref(_, inner, rustc_hir::Mutability::Not) => {
            let inner_layout = compute_layout(tcx, inner)?;
            if inner_layout.is_zst() {
                Ok(AvmLayout::Zst)
            } else {
                Ok(AvmLayout::SharedRef {
                    inner: Box::new(inner_layout),
                })
            }
        }

        ty::Ref(_, inner, rustc_hir::Mutability::Mut) => {
            let inner_layout = compute_layout(tcx, inner)?;
            if inner_layout.is_zst() {
                Ok(AvmLayout::Zst)
            } else {
                Ok(AvmLayout::MutRef {
                    inner: Box::new(inner_layout),
                })
            }
        }

        ty::Tuple(elems) => {
            let mut fields = Vec::with_capacity(elems.len());
            let mut next_slot = 0usize;
            for elem_ty in elems {
                let layout = compute_layout(tcx, elem_ty)?;
                let count = layout.slot_count();
                fields.push(SroaField {
                    slot_offset: next_slot,
                    slot_count: count,
                    ty: elem_ty,
                    layout,
                });
                next_slot += count;
            }
            if next_slot == 0 {
                Ok(AvmLayout::Zst)
            } else {
                Ok(AvmLayout::SroaAggregate {
                    fields,
                    total_slots: next_slot,
                })
            }
        }

        ty::Adt(adt_def, args) => {
            if adt_def.is_phantom_data() {
                return Ok(AvmLayout::Zst);
            }
            if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                return Ok(AvmLayout::ScalarBytes);
            }
            if attrs::is_packed_struct(tcx, adt_def.did()) {
                return compute_packed_struct(tcx, adt_def, args);
            }

            let typing_env = TypingEnv::fully_monomorphized();

            if adt_def.is_struct() {
                let variant = adt_def.non_enum_variant();
                let mut fields = Vec::with_capacity(variant.fields.len());
                let mut next_slot = 0usize;
                for field in &variant.fields {
                    let field_ty = tcx.normalize_erasing_regions(typing_env, field.ty(tcx, args));
                    let layout = compute_layout(tcx, field_ty)?;
                    let count = layout.slot_count();
                    fields.push(SroaField {
                        slot_offset: next_slot,
                        slot_count: count,
                        ty: field_ty,
                        layout,
                    });
                    next_slot += count;
                }
                if next_slot == 0 {
                    Ok(AvmLayout::Zst)
                } else {
                    Ok(AvmLayout::SroaAggregate {
                        fields,
                        total_slots: next_slot,
                    })
                }
            } else if adt_def.is_enum() {
                let mut discriminants = Vec::with_capacity(adt_def.variants().len());
                let mut variants = Vec::with_capacity(adt_def.variants().len());
                let mut max_payload_slots = 0usize;

                for (idx, variant) in adt_def.variants().iter().enumerate() {
                    let vidx = VariantIdx::from_usize(idx);
                    let discr = adt_def.discriminant_for_variant(tcx, vidx).val as u64;
                    discriminants.push(discr);

                    let mut vfields = Vec::with_capacity(variant.fields.len());
                    let mut next_slot = 0usize;
                    for field in &variant.fields {
                        let field_ty =
                            tcx.normalize_erasing_regions(typing_env, field.ty(tcx, args));
                        let layout = compute_layout(tcx, field_ty)?;
                        let count = layout.slot_count();
                        vfields.push(SroaField {
                            slot_offset: next_slot,
                            slot_count: count,
                            ty: field_ty,
                            layout,
                        });
                        next_slot += count;
                    }
                    max_payload_slots = max_payload_slots.max(next_slot);
                    variants.push(vfields);
                }

                Ok(AvmLayout::Enum {
                    discriminants,
                    variants,
                    total_slots: 1 + max_payload_slots,
                })
            } else {
                Err(())
            }
        }

        ty::Closure(_, args) => {
            let upvars_ty = args.as_closure().tupled_upvars_ty();
            compute_layout(tcx, upvars_ty)
        }

        ty::Never => Ok(AvmLayout::Zst),

        _ => Err(()),
    }
}
