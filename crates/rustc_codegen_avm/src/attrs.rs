//! Cross-crate attribute inspection helpers for `rustc_codegen_avm`.
//!
//! All `avm-sdk` and `avm-macros` markers are encoded as `#[doc(alias = "__avm_...")]`
//! attributes, which `rustc` preserves across crate boundaries without requiring
//! unstable features or `unsafe` attributes in contract crates.

use rustc_attr_ir::find_attr;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;

/// Iterates over all `#[doc(alias = "...")]` string values attached to `def_id`.
pub fn doc_aliases<'tcx>(tcx: TyCtxt<'tcx>, def_id: DefId) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(aliases) = find_attr!(tcx, def_id, Doc(doc) => &doc.aliases) {
        for sym in aliases.keys() {
            out.push(sym.as_str().to_string());
        }
    }
    out
}

/// Returns the intrinsic name if `def_id` is marked with `#[avm_macros::intrinsic("...")]`.
pub fn intrinsic_name(tcx: TyCtxt<'_>, def_id: DefId) -> Option<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .find_map(|s| s.strip_prefix("__avm_intrinsic:").map(str::to_string))
}

/// Returns `true` if `def_id` is an AVM opaque `bytes` type (`Bytes`, `Address`, `String`, `UInt512`).
pub fn is_opaque_bytes(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    doc_aliases(tcx, def_id)
        .iter()
        .any(|s| s == "__avm_opaque_bytes")
}

/// Returns `true` if `def_id` is marked with `#[avm_macros::packed]`.
pub fn is_packed_struct(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    doc_aliases(tcx, def_id)
        .iter()
        .any(|s| s == "__avm_packed")
}

/// Returns `true` if `def_id` is marked with `#[avm_macros::arc4_struct]`.
pub fn is_arc4_struct(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    doc_aliases(tcx, def_id)
        .iter()
        .any(|s| s == "__avm_arc4_struct")
}

/// Returns the contract name if `def_id` is a `#[avm_macros::contract]` struct.
pub fn contract_name(tcx: TyCtxt<'_>, def_id: DefId) -> Option<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .find_map(|s| s.strip_prefix("__avm_contract:").map(str::to_string))
}

/// Storage metadata parsed from `#[doc(alias = "__avm_storage:<kind>:<field>:<key>")]`.
#[derive(Clone, Debug)]
pub struct StorageAttr {
    pub kind: String,
    pub field_name: String,
    pub key: String,
}

pub fn storage_attrs(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<StorageAttr> {
    let mut out = Vec::new();
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_storage:") {
            let mut parts = rest.splitn(3, ':');
            if let (Some(kind), Some(field_name), Some(key)) =
                (parts.next(), parts.next(), parts.next())
            {
                out.push(StorageAttr {
                    kind: kind.to_string(),
                    field_name: field_name.to_string(),
                    key: key.replace("\\:", ":"),
                });
            }
        }
    }
    out
}

/// ABI method metadata parsed from
/// `#[doc(alias = "__avm_abi_method:<contract>:<abi_name>:<readonly>:<create_mode>:<ocs>")]`.
/// `<create_mode>` is `"require"` (or legacy `"true"`), `"allow"`, or `"disallow"` (or legacy `"false"`).
#[derive(Clone, Debug)]
pub struct AbiMethodAttr {
    pub contract_name: String,
    pub abi_name: String,
    pub readonly: bool,
    pub create_mode: String,
    pub on_completions: Vec<String>,
}

pub fn abi_method_attr(tcx: TyCtxt<'_>, def_id: DefId) -> Option<AbiMethodAttr> {
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_abi_method:") {
            let parts: Vec<&str> = rest.splitn(5, ':').collect();
            if parts.len() == 5 {
                let on_completions = parts[4]
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                let create_mode = match parts[3] {
                    "true" | "require" => "require",
                    "allow" => "allow",
                    _ => "disallow",
                }
                .to_string();
                return Some(AbiMethodAttr {
                    contract_name: parts[0].to_string(),
                    abi_name: parts[1].to_string(),
                    readonly: parts[2] == "true",
                    create_mode,
                    on_completions,
                });
            }
        }
    }
    None
}

/// Bare action metadata parsed from
/// `#[doc(alias = "__avm_bare_action:<contract>:<create>:<clear>:<ocs>")]`.
#[derive(Clone, Debug)]
pub struct BareActionAttr {
    pub contract_name: String,
    pub create: bool,
    pub clear: bool,
    pub on_completions: Vec<String>,
}

pub fn bare_action_attr(tcx: TyCtxt<'_>, def_id: DefId) -> Option<BareActionAttr> {
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_bare_action:") {
            let parts: Vec<&str> = rest.splitn(4, ':').collect();
            if parts.len() == 4 {
                let on_completions = parts[3]
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                return Some(BareActionAttr {
                    contract_name: parts[0].to_string(),
                    create: parts[1] == "true",
                    clear: parts[2] == "true",
                    on_completions,
                });
            }
        }
    }
    None
}
