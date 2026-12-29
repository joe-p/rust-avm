//! Rust type metadata for the SDK ARC-4 encode/decode bridge intrinsics.
//!
//! Maps monomorphized Rust types to Puya IR `Encoding`s and native `IrType`s so
//! `IrNodeKind::BytesEncode` / `DecodeBytes` can be emitted at ARC-4 boundaries and
//! Puya's `EncodeDecodePairElimination` can fold encode(decode(raw)) round trips.
//!
//! The mapping mirrors `puya_awst::ir_types`:
//! - SDK wrapper types that already store ARC-4-encoded bytes in a single AVM bytes slot
//!   (`arc4::UInt`, `UFixed`, `Bool`, `String`, `DynamicBytes`, `FixedArray`, `Array`,
//!   `Address`-sized wrappers, `FixedBytes`, `Arc4UInt128`, ...) map to
//!   `IrType::Encoded { encoding }` (or `Primitive(Account)` for `Address`), matching Rust's
//!   identity encode/decode.
//! - Native `Bytes`/`String`/`UInt512` map to their native Puya primitives so length
//!   prefixing / padding behavior matches the Rust SDK.
//! - `#[arc4_struct]` structs and Rust tuples flatten to `IrType::Tuple` whose leaves
//!   align with the Rust SROA slot layout.

use puya_ir::types_::{Encoding, IrType, PrimitiveIrType};
use rustc_middle::ty::{self, Ty, TyCtxt, TypingEnv, UintTy};

use crate::attrs;
use crate::layout::is_rustc_zst;

fn bytes_array(size: Option<u32>, length_header: bool) -> Encoding {
    Encoding::Array {
        element: Box::new(Encoding::UInt { n: 8 }),
        size,
        length_header,
    }
}

fn string_encoding() -> Encoding {
    Encoding::Array {
        element: Box::new(Encoding::Utf8),
        size: None,
        length_header: true,
    }
}

fn normalize<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Ty<'tcx> {
    tcx.normalize_erasing_regions(TypingEnv::fully_monomorphized(), ty::Unnormalized::new_wip(ty))
}

/// Derives the top-level ARC-4 `Encoding` and native `IrType` for a bridge intrinsic
/// type argument. Returns a descriptive error for unsupported types (callers surface
/// it as a lowering error).
pub fn derive_bridge_type<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
) -> Result<(Encoding, IrType), String> {
    let ty = normalize(tcx, ty);
    if is_rustc_zst(tcx, ty) {
        return Err(format!(
            "ARC-4 bridge does not support zero-sized type `{:?}`",
            ty
        ));
    }
    let encoding = encoding_for(tcx, ty, false)?;
    let ir_type = ir_type_for(tcx, ty)?;
    Ok((encoding, ir_type))
}

/// Derives the static encoded byte length for a bridge type argument, if the type has
/// a fixed ARC-4 encoding. Returns `None` for dynamic types or types unsupported by the
/// bridge (used only as optimization metadata for `BoxRead`).
pub fn derive_static_num_bytes<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<u32> {
    let ty = normalize(tcx, ty);
    if is_rustc_zst(tcx, ty) {
        return None;
    }
    encoding_for(tcx, ty, false)
        .ok()
        .and_then(|encoding| encoding.num_bytes())
}

fn encoding_for<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
    in_aggregate: bool,
) -> Result<Encoding, String> {
    let ty = normalize(tcx, ty);
    match ty.kind() {
        ty::Bool => Ok(if in_aggregate {
            Encoding::Bool
        } else {
            Encoding::Bool8
        }),
        ty::Uint(UintTy::U8) => Ok(Encoding::UInt { n: 8 }),
        ty::Uint(UintTy::U16) => Ok(Encoding::UInt { n: 16 }),
        ty::Uint(UintTy::U32) => Ok(Encoding::UInt { n: 32 }),
        ty::Uint(UintTy::U64 | UintTy::Usize) => Ok(Encoding::UInt { n: 64 }),
        ty::Array(elem, len_const) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
            let len = len_const
                .try_to_target_usize(tcx)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| format!("cannot evaluate byte array length for `{:?}`", ty))?;
            Ok(bytes_array(Some(len), false))
        }
        ty::Tuple(elems) => {
            let mut elements = Vec::new();
            for elem in elems {
                if is_rustc_zst(tcx, elem) {
                    continue;
                }
                elements.push(encoding_for(tcx, elem, true)?);
            }
            Ok(Encoding::Tuple {
                elements,
                names: None,
            })
        }
        ty::Adt(adt_def, args) => {
            if adt_def.is_phantom_data() {
                return Err("ARC-4 bridge does not support PhantomData".to_string());
            }
            let path = crate::lower::canonical_def_path(tcx, adt_def.did());
            if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                if path.ends_with("::Address") {
                    return Ok(bytes_array(Some(32), false));
                }
                if path.ends_with("::String") {
                    return Ok(string_encoding());
                }
                if path.ends_with("::UInt512") {
                    return Ok(Encoding::UInt { n: 512 });
                }
                if path.ends_with("::Arc4UInt128") {
                    return Ok(Encoding::UInt { n: 128 });
                }
                if path.ends_with("::FixedBytes") {
                    let n = args
                        .consts()
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or_else(|| "cannot evaluate FixedBytes length".to_string())?;
                    return Ok(bytes_array(Some(n), false));
                }
                // `Bytes` and other opaque byte handles.
                return Ok(bytes_array(None, true));
            }
            if path.ends_with("::arc4::UInt") || path.ends_with("::arc4::UFixed") {
                let bits = args
                    .consts()
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| "cannot evaluate arc4 integer bit width".to_string())?;
                return Ok(Encoding::UInt { n: bits });
            }
            if path.ends_with("::arc4::Bool") {
                return Ok(if in_aggregate {
                    Encoding::Bool
                } else {
                    Encoding::Bool8
                });
            }
            if path.ends_with("::arc4::String") {
                return Ok(string_encoding());
            }
            if path.ends_with("::DynamicBytes") {
                return Ok(bytes_array(None, true));
            }
            if path.ends_with("::AppId") || path.ends_with("::AssetId") {
                return Ok(Encoding::UInt { n: 64 });
            }
            if path.ends_with("::FixedArray") || path.ends_with("::ImmutableFixedArray") {
                let elem_ty = args
                    .types()
                    .next()
                    .ok_or_else(|| "missing FixedArray element type".to_string())?;
                let n = args
                    .consts()
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| "cannot evaluate FixedArray length".to_string())?;
                let element = encoding_for(tcx, elem_ty, true)?;
                return Ok(Encoding::Array {
                    element: Box::new(element),
                    size: Some(n),
                    length_header: false,
                });
            }
            if path.ends_with("::Array") || path.ends_with("::ImmutableArray") {
                let elem_ty = args
                    .types()
                    .next()
                    .ok_or_else(|| "missing Array element type".to_string())?;
                let element = encoding_for(tcx, elem_ty, true)?;
                return Ok(Encoding::Array {
                    element: Box::new(element),
                    size: None,
                    length_header: true,
                });
            }
            if attrs::is_arc4_struct(tcx, adt_def.did()) && adt_def.is_struct() {
                if !adt_def.is_struct() {
                    return Err(format!("ARC-4 struct `{path}` is not a struct"));
                }
                let typing_env = TypingEnv::fully_monomorphized();
                let variant = adt_def.non_enum_variant();
                let mut elements = Vec::new();
                let mut names = Vec::new();
                for field in &variant.fields {
                    let field_ty = tcx.normalize_erasing_regions(typing_env, field.ty(tcx, args));
                    if matches!(field_ty.kind(), ty::Adt(f_adt, _) if f_adt.is_phantom_data())
                        || is_rustc_zst(tcx, field_ty)
                    {
                        continue;
                    }
                    elements.push(encoding_for(tcx, field_ty, true)?);
                    names.push(field.name.to_string());
                }
                return Ok(Encoding::Tuple {
                    elements,
                    names: Some(names),
                });
            }
            Err(format!(
                "ARC-4 bridge does not support type `{path}` (encoding)"
            ))
        }
        _ => Err(format!(
            "ARC-4 bridge does not support type `{:?}` (encoding)",
            ty
        )),
    }
}

fn ir_type_for<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Result<IrType, String> {
    let ty = normalize(tcx, ty);
    match ty.kind() {
        ty::Bool => Ok(IrType::bool_()),
        ty::Uint(UintTy::U8 | UintTy::U16 | UintTy::U32 | UintTy::U64 | UintTy::Usize) => {
            Ok(IrType::uint64())
        }
        ty::Array(elem, _) if matches!(elem.kind(), ty::Uint(UintTy::U8)) => {
            Ok(IrType::encoded(encoding_for(tcx, ty, false)?))
        }
        ty::Tuple(elems) => {
            let mut elements = Vec::new();
            for elem in elems {
                if is_rustc_zst(tcx, elem) {
                    continue;
                }
                elements.push(ir_type_for(tcx, elem)?);
            }
            Ok(IrType::Tuple {
                elements,
                fields: None,
            })
        }
        ty::Adt(adt_def, args) => {
            if adt_def.is_phantom_data() {
                return Err("ARC-4 bridge does not support PhantomData".to_string());
            }
            let path = crate::lower::canonical_def_path(tcx, adt_def.did());
            if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                if path.ends_with("::Address") {
                    // The Rust `Address` handle already stores its 32 ARC-4 bytes
                    // unchanged; `Encoded` avoids an Account<->Encoded type conversion
                    // node inside tuple encode/decode lowering.
                    return Ok(IrType::encoded(encoding_for(tcx, ty, false)?));
                }
                if path.ends_with("::String") {
                    return Ok(IrType::Primitive(PrimitiveIrType::String));
                }
                if path.ends_with("::UInt512") {
                    return Ok(IrType::Primitive(PrimitiveIrType::BigUint));
                }
                // Opaque bytes-backed ARC-4 values (FixedBytes, Arc4UInt128, Bytes) are
                // all one encoded bytes slot.
                if path.ends_with("::Bytes") {
                    return Ok(IrType::bytes());
                }
                return Ok(IrType::encoded(encoding_for(tcx, ty, false)?));
            }
            if path.ends_with("::arc4::UInt")
                || path.ends_with("::arc4::UFixed")
                || path.ends_with("::arc4::String")
                || path.ends_with("::DynamicBytes")
                || path.ends_with("::FixedArray")
                || path.ends_with("::ImmutableFixedArray")
                || path.ends_with("::Array")
                || path.ends_with("::ImmutableArray")
            {
                return Ok(IrType::encoded(encoding_for(tcx, ty, false)?));
            }
            if path.ends_with("::arc4::Bool") {
                // The Rust wrapper stores one ARC-4 bool byte (0x80/0x00), even when
                // bit-packed inside an aggregate; `Encoded(Bool8)` has a bytes AVM type.
                return Ok(IrType::encoded(Encoding::Bool8));
            }
            if path.ends_with("::AppId") || path.ends_with("::AssetId") {
                return Ok(IrType::uint64());
            }
            if attrs::is_arc4_struct(tcx, adt_def.did()) && adt_def.is_struct() {
                let typing_env = TypingEnv::fully_monomorphized();
                let variant = adt_def.non_enum_variant();
                let mut elements = Vec::new();
                let mut names = Vec::new();
                for field in &variant.fields {
                    let field_ty = tcx.normalize_erasing_regions(typing_env, field.ty(tcx, args));
                    if matches!(field_ty.kind(), ty::Adt(f_adt, _) if f_adt.is_phantom_data())
                        || is_rustc_zst(tcx, field_ty)
                    {
                        continue;
                    }
                    elements.push(ir_type_for(tcx, field_ty)?);
                    names.push(field.name.to_string());
                }
                return Ok(IrType::Tuple {
                    elements,
                    fields: Some(names),
                });
            }
            Err(format!(
                "ARC-4 bridge does not support type `{path}` (native IrType)"
            ))
        }
        _ => Err(format!(
            "ARC-4 bridge does not support type `{:?}` (native IrType)",
            ty
        )),
    }
}
