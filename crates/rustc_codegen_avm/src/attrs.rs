//! Cross-crate attribute inspection helpers for `rustc_codegen_avm`.
//!
//! All `avm-sdk` and `avm-macros` markers are encoded as `#[doc(alias = "__avm_...")]`
//! attributes, which `rustc` preserves across crate boundaries without requiring
//! unstable features or `unsafe` attributes in contract crates.

use rustc_attr_ir::find_attr;
use rustc_hir::def::DefKind;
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

/// Returns `true` if `def_id` is an AVM opaque `bytes` type (`Bytes`, `Address`, `String`, `BigUInt`).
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

/// Returns `true` if `def_id` is a `#[avm_macros::interface]` trait.
pub fn is_interface_trait(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    doc_aliases(tcx, def_id)
        .iter()
        .any(|s| s == "__avm_interface")
}

/// Returns the contract name if `def_id` is a `#[avm_macros::contract]` struct.
pub fn contract_name(tcx: TyCtxt<'_>, def_id: DefId) -> Option<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .find_map(|s| s.strip_prefix("__avm_contract:").map(str::to_string))
}

/// Returns `true` if `def_id` is marked with `#[avm_sdk::contract_state]` metadata.
///
/// Accepts both `contract_state` structs and `contract_state` traits (the marker is encoded
/// as `#[doc(alias = "__avm_contract_state")]` on either item kind).
pub fn is_contract_state(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    doc_aliases(tcx, def_id)
        .iter()
        .any(|s| s == "__avm_contract_state")
}

/// Returns `true` if `def_id` is a `#[avm_sdk::contract_state]` trait.
pub fn is_contract_state_trait(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    tcx.def_kind(def_id) == DefKind::Trait && is_contract_state(tcx, def_id)
}

/// Strips a Rust raw-identifier prefix (`r#type` -> `type`) for canonical name matching.
pub fn canonical_ident_name(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

/// Parses a flattened-field metadata alias `__avm_flatten:<field_name>`.
fn parse_flatten_alias(alias: &str) -> Option<&str> {
    alias
        .strip_prefix("__avm_flatten:")
        .filter(|name| !name.is_empty())
}

/// Returns flattened field names from `#[doc(alias = "__avm_flatten:<field>")]` metadata in
/// alias declaration order.
pub fn flatten_fields(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<String> {
    doc_aliases(tcx, def_id)
        .iter()
        .filter_map(|alias| parse_flatten_alias(alias).map(str::to_string))
        .collect()
}

/// Returns the explicit AVM pragma version (`avm_version = 11|12|13`) if declared on any
/// `#[avm_macros::contract]` or `#[avm_macros::logicsig]` item in the crate.
pub fn contract_avm_version(tcx: TyCtxt<'_>) -> Option<u32> {
    for local_def_id in tcx.hir_crate_items(()).definitions() {
        let def_id = local_def_id.to_def_id();
        for alias in doc_aliases(tcx, def_id) {
            if let Some(v) = alias.strip_prefix("__avm_avm_version:")
                && let Ok(parsed) = v.parse::<u32>()
            {
                return Some(parsed);
            }
        }
    }
    None
}

/// Returns the explicit `autosalt = true|false` option if declared on any
/// `#[avm_macros::contract]` or `#[avm_macros::logicsig]` item in the crate.
pub fn contract_autosalt(tcx: TyCtxt<'_>) -> Option<bool> {
    for local_def_id in tcx.hir_crate_items(()).definitions() {
        let def_id = local_def_id.to_def_id();
        for alias in doc_aliases(tcx, def_id) {
            if let Some(v) = alias.strip_prefix("__avm_autosalt:") {
                match v {
                    "true" => return Some(true),
                    "false" => return Some(false),
                    _ => {}
                }
            }
        }
    }
    None
}

/// Explicit state schema totals override parsed from
/// `#[doc(alias = "__avm_state_totals:<gu>:<gb>:<lu>:<lb>")]` where empty fields mean "auto".
#[derive(Clone, Debug, Default)]
pub struct StateTotalsAttr {
    pub global_uints: Option<u64>,
    pub global_bytes: Option<u64>,
    pub local_uints: Option<u64>,
    pub local_bytes: Option<u64>,
}

pub fn contract_state_totals(tcx: TyCtxt<'_>, def_id: DefId) -> Option<StateTotalsAttr> {
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_state_totals:") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() == 4 {
                let parse_opt = |s: &str| {
                    if s.is_empty() {
                        None
                    } else {
                        s.parse::<u64>().ok()
                    }
                };
                return Some(StateTotalsAttr {
                    global_uints: parse_opt(parts[0]),
                    global_bytes: parse_opt(parts[1]),
                    local_uints: parse_opt(parts[2]),
                    local_bytes: parse_opt(parts[3]),
                });
            }
        }
    }
    None
}

/// Returns declared scratch-slot reservation string if attached to a contract struct.
pub fn contract_scratch_slots(tcx: TyCtxt<'_>, def_id: DefId) -> Option<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .find_map(|s| s.strip_prefix("__avm_scratch_slots:").map(str::to_string))
}

/// Returns the declared default raw-state key display type (`#[contract(key_type = "...")]`).
pub fn contract_key_type(tcx: TyCtxt<'_>, def_id: DefId) -> Option<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .find_map(|s| s.strip_prefix("__avm_contract_key_type:").map(str::to_string))
}

/// Event names declared at the contract level via `#[doc(alias = "__avm_contract_event:<name>")]`.
pub fn contract_event_attrs(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .filter_map(|s| s.strip_prefix("__avm_contract_event:").map(str::to_string))
        .collect()
}

/// ARC-28 event metadata parsed from `#[doc(alias = "__avm_event:<name>:<sig>")]`.
#[derive(Clone, Debug)]
pub struct EventAttr {
    pub name: String,
}

pub fn event_attr(tcx: TyCtxt<'_>, def_id: DefId) -> Option<EventAttr> {
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_event:")
            && let Some((name, _sig)) = rest.split_once(':')
        {
            return Some(EventAttr {
                name: name.to_string(),
            });
        }
    }
    None
}

/// Default argument metadata parsed from
/// `#[doc(alias = "__avm_default_arg:<arg_name>:<source>:<data>")]`.
#[derive(Clone, Debug)]
pub struct DefaultArgAttr {
    pub arg_name: String,
    pub source: String,
    pub data: String,
}

pub fn default_arg_attrs(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<DefaultArgAttr> {
    let mut out = Vec::new();
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_default_arg:") {
            let mut parts = rest.splitn(3, ':');
            if let (Some(arg_name), Some(source), Some(data)) =
                (parts.next(), parts.next(), parts.next())
            {
                out.push(DefaultArgAttr {
                    arg_name: arg_name.to_string(),
                    source: source.to_string(),
                    data: data.replace("\\:", ":"),
                });
            }
        }
    }
    out
}

/// Event names declared on a method via `#[doc(alias = "__avm_method_event:<name>")]`.
pub fn method_event_attrs(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .filter_map(|s| s.strip_prefix("__avm_method_event:").map(str::to_string))
        .collect()
}

/// Storage metadata parsed from `#[doc(alias = "__avm_storage:<kind>:<field>:<key>")]`,
/// with optional per-field type overrides from
/// `#[doc(alias = "__avm_storage_key_type:<field>:<type>")]` and
/// `#[doc(alias = "__avm_storage_value_type:<field>:<type>")]`.
#[derive(Clone, Debug)]
pub struct StorageAttr {
    pub kind: String,
    pub field_name: String,
    pub key: String,
    pub key_type: Option<String>,
    pub value_type: Option<String>,
}

pub fn storage_attrs(tcx: TyCtxt<'_>, def_id: DefId) -> Vec<StorageAttr> {
    let aliases = doc_aliases(tcx, def_id);
    let mut key_types = std::collections::HashMap::new();
    let mut value_types = std::collections::HashMap::new();
    for alias in &aliases {
        if let Some(rest) = alias.strip_prefix("__avm_storage_key_type:")
            && let Some((field, value)) = rest.split_once(':')
        {
            key_types.insert(field.to_string(), value.to_string());
        } else if let Some(rest) = alias.strip_prefix("__avm_storage_value_type:")
            && let Some((field, value)) = rest.split_once(':')
        {
            value_types.insert(field.to_string(), value.to_string());
        }
    }
    let mut out = Vec::new();
    for alias in aliases {
        if let Some(rest) = alias.strip_prefix("__avm_storage:") {
            let mut parts = rest.splitn(3, ':');
            if let (Some(kind), Some(field_name), Some(key)) =
                (parts.next(), parts.next(), parts.next())
            {
                let field_name = field_name.to_string();
                let key_type = key_types.get(&field_name).cloned();
                let value_type = value_types.get(&field_name).cloned();
                out.push(StorageAttr {
                    kind: kind.to_string(),
                    field_name,
                    key: key.replace("\\:", ":"),
                    key_type,
                    value_type,
                });
            }
        }
    }
    out
}

/// ABI method metadata parsed from
/// `#[doc(alias = "__avm_abi_method:<contract>:<abi_name>:<readonly>:<create_mode>:<ocs>")]`
/// (with optional trailing `:<resource_encoding>`).
#[derive(Clone, Debug)]
pub struct AbiMethodAttr {
    pub contract_name: String,
    pub abi_name: String,
    pub readonly: bool,
    pub create_mode: String,
    pub on_completions: Vec<String>,
    pub resource_index: bool,
}

pub fn abi_method_attr(tcx: TyCtxt<'_>, def_id: DefId) -> Option<AbiMethodAttr> {
    for alias in doc_aliases(tcx, def_id) {
        if let Some(rest) = alias.strip_prefix("__avm_abi_method:") {
            let parts: Vec<&str> = rest.splitn(6, ':').collect();
            if parts.len() >= 5 {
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
                let resource_index = parts.get(5).is_some_and(|&r| r == "index");
                return Some(AbiMethodAttr {
                    contract_name: parts[0].to_string(),
                    abi_name: parts[1].to_string(),
                    readonly: parts[2] == "true",
                    create_mode,
                    on_completions,
                    resource_index,
                });
            }
        }
    }
    None
}

/// Explicit `#[method(abi = "...")]` signature override parsed from
/// `#[doc(alias = "__avm_abi_override:<signature>")]`.
pub fn abi_override_attr(tcx: TyCtxt<'_>, def_id: DefId) -> Option<String> {
    doc_aliases(tcx, def_id)
        .into_iter()
        .find_map(|s| s.strip_prefix("__avm_abi_override:").map(str::to_string))
}

/// Bare action metadata parsed from
/// `#[doc(alias = "__avm_bare_action:<contract>:<create_mode>:<clear>:<ocs>")]`.
#[derive(Clone, Debug)]
pub struct BareActionAttr {
    pub contract_name: String,
    pub create_mode: String,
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
                let create_mode = match parts[1] {
                    "true" | "require" => "require",
                    "allow" => "allow",
                    _ => "disallow",
                }
                .to_string();
                return Some(BareActionAttr {
                    contract_name: parts[0].to_string(),
                    create_mode,
                    clear: parts[2] == "true",
                    on_completions,
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{canonical_ident_name, parse_flatten_alias};

    #[test]
    fn parses_flatten_alias_names() {
        assert_eq!(parse_flatten_alias("__avm_flatten:base"), Some("base"));
        assert_eq!(
            parse_flatten_alias("__avm_flatten:nested_base"),
            Some("nested_base")
        );
        assert_eq!(parse_flatten_alias("__avm_flatten:"), None);
        assert_eq!(parse_flatten_alias("__avm_contract_state"), None);
        assert_eq!(parse_flatten_alias("__avm_storage:global:foo:key"), None);
    }

    #[test]
    fn canonical_ident_name_strips_raw_prefix() {
        assert_eq!(canonical_ident_name("r#type"), "type");
        assert_eq!(canonical_ident_name("type"), "type");
        assert_eq!(canonical_ident_name("akitaDAO"), "akitaDAO");
    }
}
