//! ARC-56 application specification JSON emission directly from `tcx` type metadata.
//!
//! Discovers `#[avm_macros::contract]` structs, storage fields (`GlobalState`, `LocalState`,
//! `BoxMap`, `BoxVec`), `#[avm_macros::method]` ABI methods, `#[avm_macros::bare]` actions,
//! and referenced `#[avm_macros::packed]` structs, then renders a deterministic,
//! AlgoKit-compatible `<crate>.arc56.json` manifest with zero external dependencies.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt::Write as _;

use rustc_hir::def::DefKind;
use rustc_hir::def_id::{DefId, LOCAL_CRATE};
use rustc_middle::mir::TerminatorKind;
use rustc_middle::ty::{self, Ty, TyCtxt, TypingEnv, UintTy};

use crate::attrs;

/// Structured ARC-56 type reference.
///
/// `abi_type` is always the fully expanded canonical ARC-4 ABI type (structs nested inside
/// tuples/arrays are recursively expanded). `struct_name` is populated only when the
/// top-level declared type is a named `#[arc4_struct]`/`#[packed]` struct; method/event/return
/// entries emit it as the separate ARC-56 `"struct"` field, while struct-table fields and
/// storage values use the struct name directly in place of the expanded ABI tuple.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Arc56Type {
    abi_type: String,
    struct_name: Option<String>,
}

impl Arc56Type {
    fn plain(abi_type: impl Into<String>) -> Self {
        Self {
            abi_type: abi_type.into(),
            struct_name: None,
        }
    }

    fn with_struct(abi_type: impl Into<String>, struct_name: String) -> Self {
        Self {
            abi_type: abi_type.into(),
            struct_name: Some(struct_name),
        }
    }
}

/// Returns the JSON key/value fragment for an ARC-56 type reference, including the optional
/// `"struct"` field after the expanded `"type"`.
fn arc56_type_json_fields(ty: &Arc56Type) -> String {
    match &ty.struct_name {
        Some(name) => format!(
            "\"type\": \"{}\", \"struct\": \"{}\"",
            json_escape(&ty.abi_type),
            json_escape(name)
        ),
        None => format!("\"type\": \"{}\"", json_escape(&ty.abi_type)),
    }
}

#[derive(Clone, Debug)]
struct StructFieldMeta {
    name: String,
    arc56_ty: String,
    /// For a field whose declared type is directly a named struct, the emitted struct-table
    /// name of that referent (used to compute named reachability for the emitted `structs`).
    direct_struct: Option<String>,
}

#[derive(Clone, Debug)]
struct MethodArgMeta {
    name: String,
    ty: Arc56Type,
    default_value: Option<(String, String)>, // (source, data)
}

#[derive(Clone, Debug)]
struct EventArgMeta {
    name: String,
    ty: Arc56Type,
}

#[derive(Clone, Debug)]
struct EventMeta {
    name: String,
    args: Vec<EventArgMeta>,
}

#[derive(Clone, Debug)]
struct MethodMeta {
    name: String,
    args: Vec<MethodArgMeta>,
    return_ty: Arc56Type,
    create_actions: Vec<String>,
    call_actions: Vec<String>,
    readonly: bool,
    events: Vec<EventMeta>,
}

fn method_meta_from_def<'tcx>(
    tcx: TyCtxt<'tcx>,
    def_id: DefId,
    attr: &attrs::AbiMethodAttr,
    events_by_name: &BTreeMap<String, EventMeta>,
    event_def_names: &HashMap<DefId, String>,
    ctx: &mut Arc56TypeCtx<'tcx>,
    allow_event_inference: bool,
) -> MethodMeta {
    let fn_sig = tcx.fn_sig(def_id).instantiate_identity().skip_binder();
    let arg_idents = tcx.fn_arg_idents(def_id);
    let default_args = attrs::default_arg_attrs(tcx, def_id);
    let method_ev_names = attrs::method_event_attrs(tcx, def_id);

    let mut args = Vec::new();
    for (idx, &param_ty) in fn_sig.inputs().iter().enumerate() {
        let ident_name = arg_idents
            .get(idx)
            .and_then(|opt| *opt)
            .map(|id| id.name.as_str().to_string())
            .unwrap_or_else(|| format!("arg_{idx}"));
        // Skip `self` receiver.
        if idx == 0 && ident_name == "self" {
            continue;
        }
        let ty = ctx.abi_type(param_ty, attr.resource_index);
        let default_value = default_args
            .iter()
            .find(|d| d.arg_name == ident_name)
            .map(|d| (d.source.clone(), d.data.clone()));
        args.push(MethodArgMeta {
            name: ident_name,
            ty,
            default_value,
        });
    }

    let return_ty = ctx.abi_type(fn_sig.output(), false);
    let filter_create_ocs = |ocs: &[String]| -> Vec<String> {
        ocs.iter()
            .filter(|oc| matches!(oc.as_str(), "NoOp" | "OptIn" | "DeleteApplication"))
            .cloned()
            .collect()
    };
    let (create_actions, call_actions) = match attr.create_mode.as_str() {
        "require" => (filter_create_ocs(&attr.on_completions), Vec::new()),
        "allow" => (
            filter_create_ocs(&attr.on_completions),
            attr.on_completions.clone(),
        ),
        _ => (Vec::new(), attr.on_completions.clone()),
    };

    let mut method_events = Vec::new();
    if method_ev_names.is_empty() {
        if allow_event_inference {
            for ev_name in infer_emitted_event_names(tcx, def_id, event_def_names) {
                if let Some(ev) = events_by_name.get(&ev_name) {
                    method_events.push(ev.clone());
                }
            }
        }
    } else {
        for ev_name in method_ev_names {
            if let Some(ev) = events_by_name.get(&ev_name) {
                method_events.push(ev.clone());
            }
        }
    }

    MethodMeta {
        name: attr.abi_name.clone(),
        args,
        return_ty,
        create_actions,
        call_actions,
        readonly: attr.readonly,
        events: method_events,
    }
}

#[derive(Clone, Debug)]
struct StorageKeyMeta {
    name: String,
    key_b64: String,
    key_ty: String,
    value_ty: String,
}

#[derive(Clone, Debug)]
struct StorageMapMeta {
    name: String,
    prefix_b64: String,
    key_ty: String,
    value_ty: String,
}

#[derive(Clone, Copy)]
enum StorageSection {
    Global,
    Local,
    Box,
}

impl StorageSection {
    fn key_desc(self) -> &'static str {
        match self {
            StorageSection::Global => "global state key",
            StorageSection::Local => "local state key",
            StorageSection::Box => "box state key",
        }
    }

    fn map_desc(self) -> &'static str {
        match self {
            StorageSection::Global => "global map prefix",
            StorageSection::Local => "local map prefix",
            StorageSection::Box => "box map prefix",
        }
    }
}

#[derive(Default)]
struct StorageMetaCollector {
    global_ints: u64,
    global_bytes: u64,
    local_ints: u64,
    local_bytes: u64,
    global_keys: Vec<StorageKeyMeta>,
    local_keys: Vec<StorageKeyMeta>,
    box_keys: Vec<StorageKeyMeta>,
    global_maps: Vec<StorageMapMeta>,
    local_maps: Vec<StorageMapMeta>,
    box_maps: Vec<StorageMapMeta>,
    seen_global_keys: HashMap<Vec<u8>, (String, String)>,
    seen_local_keys: HashMap<Vec<u8>, (String, String)>,
    seen_box_keys: HashMap<Vec<u8>, (String, String)>,
    seen_global_map_prefixes: HashMap<Vec<u8>, (String, String)>,
    seen_local_map_prefixes: HashMap<Vec<u8>, (String, String)>,
    seen_box_map_prefixes: HashMap<Vec<u8>, (String, String)>,
    seen_field_names: HashMap<String, String>,
    errors: Vec<String>,
}

fn report_duplicate_key(
    seen: &mut HashMap<Vec<u8>, (String, String)>,
    errors: &mut Vec<String>,
    description: &str,
    raw_key: &str,
    field_name: &str,
    state_path: &str,
) {
    let bytes = raw_key.as_bytes().to_vec();
    if let Some((prev_field, prev_path)) = seen.get(&bytes) {
        errors.push(format!(
            "duplicate {description} \"{raw_key}\": field \"{field_name}\" in \"{state_path}\" collides with field \"{prev_field}\" in \"{prev_path}\""
        ));
    } else {
        seen.insert(bytes, (field_name.to_string(), state_path.to_string()));
    }
}

impl StorageMetaCollector {
    fn check_unique_field_name(&mut self, field_name: &str, state_path: &str) {
        if let Some(prev_path) = self.seen_field_names.get(field_name) {
            self.errors.push(format!(
                "duplicate storage field name \"{field_name}\": declared in \"{prev_path}\" and again in \"{state_path}\""
            ));
        } else {
            self.seen_field_names
                .insert(field_name.to_string(), state_path.to_string());
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_key(
        &mut self,
        section: StorageSection,
        field_name: String,
        raw_key: &str,
        key_ty: String,
        value_ty: String,
        state_path: &str,
    ) {
        self.check_unique_field_name(&field_name, state_path);
        let seen = match section {
            StorageSection::Global => &mut self.seen_global_keys,
            StorageSection::Local => &mut self.seen_local_keys,
            StorageSection::Box => &mut self.seen_box_keys,
        };
        report_duplicate_key(
            seen,
            &mut self.errors,
            section.key_desc(),
            raw_key,
            &field_name,
            state_path,
        );
        let meta = StorageKeyMeta {
            name: field_name,
            key_b64: base64_encode(raw_key.as_bytes()),
            key_ty,
            value_ty,
        };
        match section {
            StorageSection::Global => self.global_keys.push(meta),
            StorageSection::Local => self.local_keys.push(meta),
            StorageSection::Box => self.box_keys.push(meta),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_map(
        &mut self,
        section: StorageSection,
        field_name: String,
        raw_prefix: &str,
        key_ty: String,
        value_ty: String,
        state_path: &str,
    ) {
        self.check_unique_field_name(&field_name, state_path);
        let seen = match section {
            StorageSection::Global => &mut self.seen_global_map_prefixes,
            StorageSection::Local => &mut self.seen_local_map_prefixes,
            StorageSection::Box => &mut self.seen_box_map_prefixes,
        };
        report_duplicate_key(
            seen,
            &mut self.errors,
            section.map_desc(),
            raw_prefix,
            &field_name,
            state_path,
        );
        let meta = StorageMapMeta {
            name: field_name,
            prefix_b64: base64_encode(raw_prefix.as_bytes()),
            key_ty,
            value_ty,
        };
        match section {
            StorageSection::Global => self.global_maps.push(meta),
            StorageSection::Local => self.local_maps.push(meta),
            StorageSection::Box => self.box_maps.push(meta),
        }
    }

    fn record_storage_attr<'tcx>(
        &mut self,
        tcx: TyCtxt<'tcx>,
        ctx: &mut Arc56TypeCtx<'tcx>,
        s_attr: &attrs::StorageAttr,
        field_ty: Ty<'tcx>,
        default_key_type: &str,
        state_path: &str,
    ) {
        let ty::Adt(_, gen_args) = field_ty.kind() else {
            return;
        };

        match s_attr.kind.as_str() {
            "global" => {
                if let Some(val_ty) = gen_args.types().next() {
                    if is_avm_uint_storage(tcx, val_ty) {
                        self.global_ints += 1;
                    } else {
                        self.global_bytes += 1;
                    }
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| default_key_type.to_string());
                    let value_ty = s_attr
                        .value_type
                        .clone()
                        .unwrap_or_else(|| ctx.state_value_type(val_ty));
                    self.push_key(
                        StorageSection::Global,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            "local" => {
                if let Some(val_ty) = gen_args.types().next() {
                    if is_avm_uint_storage(tcx, val_ty) {
                        self.local_ints += 1;
                    } else {
                        self.local_bytes += 1;
                    }
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| default_key_type.to_string());
                    let value_ty = s_attr
                        .value_type
                        .clone()
                        .unwrap_or_else(|| ctx.state_value_type(val_ty));
                    self.push_key(
                        StorageSection::Local,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            "global_map" => {
                let mut types = gen_args.types();
                if let (Some(k_ty), Some(v_ty)) = (types.next(), types.next()) {
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| ctx.packable_storage_type(k_ty));
                    let value_ty = s_attr
                        .value_type
                        .clone()
                        .unwrap_or_else(|| ctx.state_value_type(v_ty));
                    self.push_map(
                        StorageSection::Global,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            "local_map" => {
                let mut types = gen_args.types();
                if let (Some(k_ty), Some(v_ty)) = (types.next(), types.next()) {
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| ctx.packable_storage_type(k_ty));
                    let value_ty = s_attr
                        .value_type
                        .clone()
                        .unwrap_or_else(|| ctx.state_value_type(v_ty));
                    self.push_map(
                        StorageSection::Local,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            "box_ref" => {
                let key_ty = s_attr
                    .key_type
                    .clone()
                    .unwrap_or_else(|| default_key_type.to_string());
                let value_ty = s_attr
                    .value_type
                    .clone()
                    .unwrap_or_else(|| "AVMBytes".to_string());
                self.push_key(
                    StorageSection::Box,
                    s_attr.field_name.clone(),
                    &s_attr.key,
                    key_ty,
                    value_ty,
                    state_path,
                );
            }
            "box" => {
                if let Some(val_ty) = gen_args.types().next() {
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| default_key_type.to_string());
                    let value_ty = s_attr
                        .value_type
                        .clone()
                        .unwrap_or_else(|| ctx.packable_storage_type(val_ty));
                    self.push_key(
                        StorageSection::Box,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            "box_map" => {
                let mut types = gen_args.types();
                if let (Some(k_ty), Some(v_ty)) = (types.next(), types.next()) {
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| ctx.packable_storage_type(k_ty));
                    let value_ty = s_attr
                        .value_type
                        .clone()
                        .unwrap_or_else(|| ctx.packable_storage_type(v_ty));
                    self.push_map(
                        StorageSection::Box,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            "box_vec" => {
                if let Some(elem_ty) = gen_args.types().next() {
                    let key_ty = s_attr
                        .key_type
                        .clone()
                        .unwrap_or_else(|| default_key_type.to_string());
                    let value_ty = s_attr.value_type.clone().unwrap_or_else(|| {
                        let elem_arc = ctx.abi_string(elem_ty);
                        format!("{elem_arc}[]")
                    });
                    self.push_key(
                        StorageSection::Box,
                        s_attr.field_name.clone(),
                        &s_attr.key,
                        key_ty,
                        value_ty,
                        state_path,
                    );
                }
            }
            _ => {}
        }
    }

    fn collect_struct<'tcx>(
        &mut self,
        tcx: TyCtxt<'tcx>,
        ctx: &mut Arc56TypeCtx<'tcx>,
        struct_did: DefId,
        default_key_type: &str,
        stack: &mut Vec<DefId>,
    ) {
        let struct_path = crate::lower::canonical_def_path(tcx, struct_did);
        let adt_def = tcx.adt_def(struct_did);
        if !adt_def.is_struct() {
            self.errors.push(format!(
                "contract state type \"{struct_path}\" must be a struct to collect flattened storage metadata"
            ));
            return;
        }
        let variant = adt_def.non_enum_variant();
        let storage_attrs = attrs::storage_attrs(tcx, struct_did);
        let flatten_fields = attrs::flatten_fields(tcx, struct_did);
        let typing_env = TypingEnv::fully_monomorphized();
        let mut found_flatten: HashSet<String> = HashSet::new();

        for field in &variant.fields {
            let field_name = field.name.as_str().to_string();
            let is_flatten = flatten_fields.iter().any(|name| name == &field_name);
            let field_storage_attrs: Vec<&attrs::StorageAttr> = storage_attrs
                .iter()
                .filter(|a| a.field_name == field_name)
                .collect();

            if is_flatten {
                found_flatten.insert(field_name.clone());
                if !field_storage_attrs.is_empty() {
                    self.errors.push(format!(
                        "flattened field \"{field_name}\" on \"{struct_path}\" must not also declare storage metadata"
                    ));
                }
                let field_ty = tcx.normalize_erasing_regions(
                    typing_env,
                    tcx.type_of(field.did).instantiate_identity(),
                );
                let ty::Adt(base_adt, _) = field_ty.kind() else {
                    self.errors.push(format!(
                        "flattened field \"{field_name}\" on \"{struct_path}\" must have a #[avm_sdk::contract_state] struct type, but its type is not an ADT"
                    ));
                    continue;
                };
                let base_did = base_adt.did();
                if stack.contains(&base_did) {
                    let base_path = crate::lower::canonical_def_path(tcx, base_did);
                    let chain = stack
                        .iter()
                        .map(|did| crate::lower::canonical_def_path(tcx, *did))
                        .chain(std::iter::once(base_path))
                        .collect::<Vec<_>>()
                        .join(" -> ");
                    self.errors.push(format!(
                        "flattened field \"{field_name}\" on \"{struct_path}\" creates a contract state cycle: {chain}"
                    ));
                    continue;
                }
                if !attrs::is_contract_state(tcx, base_did) {
                    let base_path = crate::lower::canonical_def_path(tcx, base_did);
                    self.errors.push(format!(
                        "flattened field \"{field_name}\" on \"{struct_path}\" has type \"{base_path}\" which is not marked #[avm_sdk::contract_state]"
                    ));
                    continue;
                }
                stack.push(base_did);
                self.collect_struct(tcx, ctx, base_did, default_key_type, stack);
                stack.pop();
                continue;
            }

            if field_storage_attrs.is_empty() {
                continue;
            }
            let field_ty = tcx.normalize_erasing_regions(
                typing_env,
                tcx.type_of(field.did).instantiate_identity(),
            );
            for s_attr in field_storage_attrs {
                self.record_storage_attr(
                    tcx,
                    ctx,
                    s_attr,
                    field_ty,
                    default_key_type,
                    &struct_path,
                );
            }
        }

        for flatten_name in &flatten_fields {
            if !found_flatten.contains(flatten_name) {
                self.errors.push(format!(
                    "flattened field \"{flatten_name}\" declared on \"{struct_path}\" was not found on that struct"
                ));
            }
        }
    }

    /// Discovers `#[avm_sdk::contract_state]` traits implemented for `contract_did` in the
    /// local crate and collects their storage metadata (recursively following supertraits,
    /// deduplicating by trait `DefId`).
    fn collect_state_traits<'tcx>(
        &mut self,
        tcx: TyCtxt<'tcx>,
        ctx: &mut Arc56TypeCtx<'tcx>,
        contract_did: DefId,
        default_key_type: &str,
    ) {
        let typing_env = TypingEnv::fully_monomorphized();
        let mut roots: Vec<ty::TraitRef<'tcx>> = Vec::new();
        for &impl_def_id in tcx.trait_impls_in_crate(LOCAL_CRATE) {
            let Some(trait_ref) = tcx.impl_opt_trait_ref(impl_def_id) else {
                continue;
            };
            let trait_ref = trait_ref.skip_binder();
            if !attrs::is_contract_state_trait(tcx, trait_ref.def_id) {
                continue;
            }
            let self_ty = tcx.normalize_erasing_regions(
                typing_env,
                tcx.type_of(impl_def_id).instantiate_identity(),
            );
            if let ty::Adt(adt_def, _) = self_ty.kind()
                && adt_def.did() == contract_did
            {
                roots.push(
                    tcx.normalize_erasing_regions(typing_env, ty::Unnormalized::new(trait_ref)),
                );
            }
        }
        // Keep discovery deterministic while preserving local impl order for the same trait.
        roots.sort_by_cached_key(|trait_ref| {
            crate::lower::canonical_def_path(tcx, trait_ref.def_id)
        });

        let mut visited: HashSet<DefId> = HashSet::new();
        for trait_ref in roots {
            self.collect_state_trait(tcx, ctx, &trait_ref, default_key_type, &mut visited);
        }
    }

    fn collect_state_trait<'tcx>(
        &mut self,
        tcx: TyCtxt<'tcx>,
        ctx: &mut Arc56TypeCtx<'tcx>,
        trait_ref: &ty::TraitRef<'tcx>,
        default_key_type: &str,
        visited: &mut HashSet<DefId>,
    ) {
        let trait_did = trait_ref.def_id;
        if !attrs::is_contract_state_trait(tcx, trait_did) {
            return;
        }
        if !visited.insert(trait_did) {
            return;
        }
        let trait_path = crate::lower::canonical_def_path(tcx, trait_did);
        let storage_attrs = attrs::storage_attrs(tcx, trait_did);
        if !storage_attrs.is_empty() {
            let typing_env = TypingEnv::fully_monomorphized();
            let methods: Vec<DefId> = tcx
                .associated_items(trait_did)
                .in_definition_order()
                .filter(|item| item.is_fn())
                .map(|item| item.def_id)
                .collect();
            for s_attr in &storage_attrs {
                let Some((expected_adt_suffixes, required_type_args)) =
                    expected_trait_storage_handle(&s_attr.kind)
                else {
                    self.errors.push(format!(
                        "state trait \"{trait_path}\" has unknown storage kind \"{}\" for field \"{}\"",
                        s_attr.kind, s_attr.field_name
                    ));
                    continue;
                };
                let method_did = methods.iter().copied().find(|&method_did| {
                    trait_method_name_matches(
                        tcx.item_name(method_did).as_str(),
                        &s_attr.field_name,
                    )
                });
                let Some(method_did) = method_did else {
                    self.errors.push(format!(
                        "state trait \"{trait_path}\" has storage metadata for field \"{}\" but no matching trait method with that name",
                        s_attr.field_name
                    ));
                    continue;
                };
                let fn_sig = tcx
                    .instantiate_and_normalize_erasing_regions(
                        trait_ref.args,
                        typing_env,
                        tcx.fn_sig(method_did),
                    )
                    .skip_binder();
                let return_ty = fn_sig.output();
                let ty::Adt(adt_def, gen_args) = return_ty.kind() else {
                    self.errors.push(format!(
                        "state trait \"{trait_path}\" field \"{}\" method \"{}\" must return a supported storage handle ADT, but its return type is not an ADT",
                        s_attr.field_name,
                        tcx.item_name(method_did).as_str(),
                    ));
                    continue;
                };
                let adt_path = crate::lower::canonical_def_path(tcx, adt_def.did());
                if !expected_adt_suffixes
                    .iter()
                    .any(|suffix| adt_path.ends_with(suffix))
                {
                    self.errors.push(format!(
                        "state trait \"{trait_path}\" field \"{}\" method \"{}\" has unsupported storage handle return type \"{adt_path}\" for storage kind \"{}\"",
                        s_attr.field_name,
                        tcx.item_name(method_did).as_str(),
                        s_attr.kind,
                    ));
                    continue;
                }
                if gen_args.types().count() < required_type_args {
                    self.errors.push(format!(
                        "state trait \"{trait_path}\" field \"{}\" method \"{}\" returns storage handle \"{adt_path}\" with too few type arguments for storage kind \"{}\"",
                        s_attr.field_name,
                        tcx.item_name(method_did).as_str(),
                        s_attr.kind,
                    ));
                    continue;
                }
                self.record_storage_attr(
                    tcx,
                    ctx,
                    s_attr,
                    return_ty,
                    default_key_type,
                    &trait_path,
                );
            }
        }

        let typing_env = TypingEnv::fully_monomorphized();
        let supertraits: Vec<ty::TraitRef<'tcx>> = tcx
            .explicit_implied_clauses_of(trait_did)
            .iter_instantiated_copied(tcx, trait_ref.args)
            .filter_map(|item| {
                let (clause, _span) = item.unzip();
                let clause = tcx.normalize_erasing_regions(typing_env, clause);
                match clause.kind().skip_binder() {
                    ty::ClauseKind::Trait(predicate)
                        if predicate.polarity == ty::ClausePolarity::Positive
                            && attrs::is_contract_state_trait(
                                tcx,
                                predicate.trait_ref.def_id,
                            ) =>
                    {
                        Some(predicate.trait_ref)
                    }
                    _ => None,
                }
            })
            .collect();
        for supertrait in supertraits {
            self.collect_state_trait(tcx, ctx, &supertrait, default_key_type, visited);
        }
    }
}

/// Matches a trait associated method's canonical name against a storage metadata field name
/// (normalizing raw identifiers such as `r#type` on either side).
fn trait_method_name_matches(method_name: &str, field_name: &str) -> bool {
    attrs::canonical_ident_name(method_name) == attrs::canonical_ident_name(field_name)
}

/// Returns the accepted canonical-path suffixes and minimum value/key type arg count for a
/// state trait storage metadata `kind`.
fn expected_trait_storage_handle(kind: &str) -> Option<(&'static [&'static str], usize)> {
    match kind {
        "global" => Some((&["::storage::GlobalState"], 1)),
        "global_map" => Some((&["::storage::GlobalMap"], 2)),
        "local" => Some((&["::storage::LocalState"], 1)),
        "local_map" => Some((&["::storage::LocalMap"], 2)),
        "box" => Some((&["::storage::StateBox", "::storage::Box"], 1)),
        "box_ref" => Some((&["::storage::BoxRef"], 0)),
        "box_map" => Some((&["::storage::BoxMap"], 2)),
        "box_vec" => Some((&["::storage::BoxVec"], 1)),
        _ => None,
    }
}

/// Emits an ARC-56 JSON string if the local crate defines a `#[avm_macros::contract]`.
pub fn emit_arc56_json<'tcx>(
    tcx: TyCtxt<'tcx>,
    template_vars: &BTreeMap<String, String>,
) -> Option<String> {
    let mut contract_def_id: Option<DefId> = None;
    let mut contract_name_opt: Option<String> = None;
    let mut abi_method_defs: Vec<(DefId, attrs::AbiMethodAttr)> = Vec::new();
    let mut bare_action_defs: Vec<(DefId, attrs::BareActionAttr)> = Vec::new();
    let mut event_defs: Vec<(DefId, attrs::EventAttr)> = Vec::new();
    let mut interface_trait_defs: Vec<DefId> = Vec::new();
    let mut contract_method_orders: Vec<(String, String)> = Vec::new();

    for local_def_id in tcx.hir_crate_items(()).definitions() {
        let def_id = local_def_id.to_def_id();
        match tcx.def_kind(def_id) {
            DefKind::Trait => {
                if attrs::is_interface_trait(tcx, def_id) {
                    interface_trait_defs.push(def_id);
                }
            }
            DefKind::Struct => {
                if let Some(cname) = attrs::contract_name(tcx, def_id) {
                    contract_def_id = Some(def_id);
                    contract_name_opt = Some(cname);
                }
                if let Some(ev) = attrs::event_attr(tcx, def_id) {
                    event_defs.push((def_id, ev));
                }
            }
            DefKind::Fn | DefKind::AssocFn => {
                if let Some(m) = attrs::abi_method_attr(tcx, def_id) {
                    abi_method_defs.push((def_id, m));
                }
                if let Some(b) = attrs::bare_action_attr(tcx, def_id) {
                    bare_action_defs.push((def_id, b));
                }
                for alias in attrs::doc_aliases(tcx, def_id) {
                    if let Some(rest) = alias.strip_prefix("__avm_contract_method_order:")
                        && let Some((name, order)) = rest.split_once(':')
                    {
                        contract_method_orders
                            .push((name.to_string(), order.to_string()));
                    }
                }
            }
            _ => {}
        }
    }

    let contract_name = contract_name_opt.or_else(|| {
        abi_method_defs
            .first()
            .map(|(_, m)| m.contract_name.clone())
            .or_else(|| bare_action_defs.first().map(|(_, b)| b.contract_name.clone()))
    })?;
    let explicit_first = contract_method_orders
        .iter()
        .any(|(name, order)| name == &contract_name && order == "explicit_first");

    let contract_parent = contract_def_id.and_then(|did| tcx.opt_parent(did));
    let mut ctx = Arc56TypeCtx::new(tcx, contract_parent);
    let mut methods: Vec<MethodMeta> = Vec::new();
    let mut events_by_name: BTreeMap<String, EventMeta> = BTreeMap::new();
    let mut event_def_names: HashMap<DefId, String> = HashMap::new();

    // Also discover interface traits declared in other crates that are implemented by a local
    // type (e.g. `interface_stub_impl!(common::Vault for Caller)`), preserving first-impl order.
    for &impl_def_id in tcx.trait_impls_in_crate(LOCAL_CRATE) {
        let Some(trait_ref) = tcx.impl_opt_trait_ref(impl_def_id) else {
            continue;
        };
        let trait_did = trait_ref.skip_binder().def_id;
        if attrs::is_interface_trait(tcx, trait_did)
            && !interface_trait_defs.contains(&trait_did)
        {
            interface_trait_defs.push(trait_did);
        }
    }

    let mut interface_methods: HashMap<DefId, Vec<(DefId, attrs::AbiMethodAttr)>> =
        HashMap::new();
    let mut interface_method_ids: HashSet<DefId> = HashSet::new();
    for &trait_did in &interface_trait_defs {
        let mut trait_methods = Vec::new();
        for item in tcx.associated_items(trait_did).in_definition_order() {
            if item.is_fn()
                && let Some(m) = attrs::abi_method_attr(tcx, item.def_id)
            {
                interface_method_ids.insert(item.def_id);
                trait_methods.push((item.def_id, m));
            }
        }
        interface_methods.insert(trait_did, trait_methods);
    }

    // 0. Extract ARC-28 `#[event]` struct definitions.
    {
        let typing_env = TypingEnv::fully_monomorphized();
        for (ev_def_id, ev_attr) in &event_defs {
            let adt_def = tcx.adt_def(*ev_def_id);
            let variant = adt_def.non_enum_variant();
            let mut ev_args = Vec::new();
            for f in &variant.fields {
                let f_ty = tcx.normalize_erasing_regions(
                    typing_env,
                    tcx.type_of(f.did).instantiate_identity(),
                );
                let ty = ctx.abi_type(f_ty, false);
                ev_args.push(EventArgMeta {
                    name: f.name.as_str().to_string(),
                    ty,
                });
            }
            events_by_name.insert(
                ev_attr.name.clone(),
                EventMeta {
                    name: ev_attr.name.clone(),
                    args: ev_args,
                },
            );
            event_def_names.insert(*ev_def_id, ev_attr.name.clone());
        }
    }

    let filter_create_ocs = |ocs: &[String]| -> Vec<String> {
        ocs.iter()
            .filter(|oc| matches!(oc.as_str(), "NoOp" | "OptIn" | "DeleteApplication"))
            .cloned()
            .collect()
    };

    // 1. Extract ABI methods using `tcx.fn_sig` and `tcx.fn_arg_idents`.
    for (def_id, attr) in &abi_method_defs {
        if interface_method_ids.contains(def_id) || attr.contract_name != contract_name {
            continue;
        }
        let meta = method_meta_from_def(
            tcx,
            *def_id,
            attr,
            &events_by_name,
            &event_def_names,
            &mut ctx,
            true,
        );
        methods.push(meta);
    }

    // 1b. Include methods declared by interface traits implemented for the contract in
    // interface declaration order, preferring explicit contract overrides at the same position
    // and appending contract-only methods afterwards.
    if let Some(struct_did) = contract_def_id {
        let mut implemented: HashSet<DefId> = HashSet::new();
        for &impl_def_id in tcx.trait_impls_in_crate(LOCAL_CRATE) {
            let Some(trait_ref) = tcx.impl_opt_trait_ref(impl_def_id) else {
                continue;
            };
            let trait_did = trait_ref.skip_binder().def_id;
            if !interface_methods.contains_key(&trait_did) {
                continue;
            }
            let self_ty = tcx.normalize_erasing_regions(
                TypingEnv::fully_monomorphized(),
                tcx.type_of(impl_def_id).instantiate_identity(),
            );
            if let ty::Adt(adt_def, _) = self_ty.kind()
                && adt_def.did() == struct_did
            {
                implemented.insert(trait_did);
            }
        }
        if !implemented.is_empty() {
            let explicit_methods = std::mem::take(&mut methods);
            let mut emitted_names: HashSet<String> = HashSet::new();
            if explicit_first {
                for explicit in explicit_methods {
                    emitted_names.insert(explicit.name.clone());
                    methods.push(explicit);
                }
                for &trait_did in &interface_trait_defs {
                    if !implemented.contains(&trait_did) {
                        continue;
                    }
                    let Some(trait_methods) = interface_methods.get(&trait_did) else {
                        continue;
                    };
                    for (def_id, attr) in trait_methods {
                        let meta = method_meta_from_def(
                            tcx,
                            *def_id,
                            attr,
                            &events_by_name,
                            &event_def_names,
                            &mut ctx,
                            false,
                        );
                        if !emitted_names.insert(meta.name.clone()) {
                            continue;
                        }
                        methods.push(meta);
                    }
                }
            } else {
                let mut explicit_overrides: HashMap<String, MethodMeta> = explicit_methods
                    .iter()
                    .cloned()
                    .map(|m| (m.name.clone(), m))
                    .collect();
                for &trait_did in &interface_trait_defs {
                    if !implemented.contains(&trait_did) {
                        continue;
                    }
                    let Some(trait_methods) = interface_methods.get(&trait_did) else {
                        continue;
                    };
                    for (def_id, attr) in trait_methods {
                        let meta = method_meta_from_def(
                            tcx,
                            *def_id,
                            attr,
                            &events_by_name,
                            &event_def_names,
                            &mut ctx,
                            false,
                        );
                        if !emitted_names.insert(meta.name.clone()) {
                            continue;
                        }
                        let chosen = explicit_overrides.remove(&meta.name).unwrap_or(meta);
                        methods.push(chosen);
                    }
                }
                for explicit in explicit_methods {
                    if emitted_names.insert(explicit.name.clone()) {
                        methods.push(explicit);
                    }
                }
            }
        }
    }

    // 2. Extract bare actions.
    let mut bare_create: Vec<String> = Vec::new();
    let mut bare_call: Vec<String> = Vec::new();
    for (_, attr) in &bare_action_defs {
        if attr.contract_name != contract_name || attr.clear {
            continue;
        }
        match attr.create_mode.as_str() {
            "require" => bare_create.extend(filter_create_ocs(&attr.on_completions)),
            "allow" => {
                bare_create.extend(filter_create_ocs(&attr.on_completions));
                bare_call.extend(attr.on_completions.iter().cloned());
            }
            _ => bare_call.extend(attr.on_completions.iter().cloned()),
        }
    }
    if bare_create.is_empty() && !methods.iter().any(|m| !m.create_actions.is_empty()) {
        bare_create.push("NoOp".to_string());
    }

    // 3. Extract state schema, keys, and maps from the contract struct's fields.
    let mut global_ints: u64 = 0;
    let mut global_bytes: u64 = 0;
    let mut local_ints: u64 = 0;
    let mut local_bytes: u64 = 0;
    let mut global_keys: Vec<StorageKeyMeta> = Vec::new();
    let mut local_keys: Vec<StorageKeyMeta> = Vec::new();
    let mut box_keys: Vec<StorageKeyMeta> = Vec::new();
    let mut global_maps: Vec<StorageMapMeta> = Vec::new();
    let mut local_maps: Vec<StorageMapMeta> = Vec::new();
    let mut box_maps: Vec<StorageMapMeta> = Vec::new();

    if let Some(struct_did) = contract_def_id {
        let default_key_type = attrs::contract_key_type(tcx, struct_did)
            .unwrap_or_else(|| "AVMString".to_string());
        let mut collector = StorageMetaCollector::default();
        let mut stack = vec![struct_did];
        collector.collect_struct(
            tcx,
            &mut ctx,
            struct_did,
            &default_key_type,
            &mut stack,
        );
        collector.collect_state_traits(tcx, &mut ctx, struct_did, &default_key_type);
        global_ints = collector.global_ints;
        global_bytes = collector.global_bytes;
        local_ints = collector.local_ints;
        local_bytes = collector.local_bytes;
        global_keys = collector.global_keys;
        local_keys = collector.local_keys;
        box_keys = collector.box_keys;
        global_maps = collector.global_maps;
        local_maps = collector.local_maps;
        box_maps = collector.box_maps;

        if let Some(totals) = attrs::contract_state_totals(tcx, struct_did) {
            if let Some(v) = totals.global_uints {
                global_ints = v;
            }
            if let Some(v) = totals.global_bytes {
                global_bytes = v;
            }
            if let Some(v) = totals.local_uints {
                local_ints = v;
            }
            if let Some(v) = totals.local_bytes {
                local_bytes = v;
            }
        }

        let root_span = tcx.def_span(struct_did);
        for msg in collector.errors {
            tcx.dcx().span_err(root_span, msg);
        }
    }

    // 4. Render deterministic, pretty-printed ARC-56 JSON.
    let mut out = String::new();
    writeln!(out, "{{").unwrap();
    writeln!(out, "  \"arcs\": [22, 28],").unwrap();
    writeln!(out, "  \"name\": \"{}\",", json_escape(&contract_name)).unwrap();
    writeln!(out, "  \"desc\": \"\",").unwrap();

    // methods
    writeln!(out, "  \"methods\": [").unwrap();
    for (i, m) in methods.iter().enumerate() {
        writeln!(out, "    {{").unwrap();
        writeln!(out, "      \"name\": \"{}\",", json_escape(&m.name)).unwrap();
        writeln!(out, "      \"desc\": \"\",").unwrap();
        write!(out, "      \"args\": [").unwrap();
        if !m.args.is_empty() {
            writeln!(out).unwrap();
            for (j, a) in m.args.iter().enumerate() {
                let comma = if j + 1 < m.args.len() { "," } else { "" };
                let type_fields = arc56_type_json_fields(&a.ty);
                if let Some((ref src, ref data)) = a.default_value {
                    writeln!(
                        out,
                        "        {{ {type_fields}, \"name\": \"{}\", \"desc\": \"\", \"defaultValue\": {{ \"source\": \"{}\", \"data\": \"{}\" }} }}{comma}",
                        json_escape(&a.name),
                        json_escape(src),
                        json_escape(data)
                    )
                    .unwrap();
                } else {
                    writeln!(
                        out,
                        "        {{ {type_fields}, \"name\": \"{}\", \"desc\": \"\" }}{comma}",
                        json_escape(&a.name)
                    )
                    .unwrap();
                }
            }
            writeln!(out, "      ],").unwrap();
        } else {
            writeln!(out, "],").unwrap();
        }
        writeln!(
            out,
            "      \"returns\": {{ {}, \"desc\": \"\" }},",
            arc56_type_json_fields(&m.return_ty)
        )
        .unwrap();
        writeln!(
            out,
            "      \"actions\": {{ \"create\": {}, \"call\": {} }},",
            json_string_array(&m.create_actions),
            json_string_array(&m.call_actions)
        )
        .unwrap();
        writeln!(out, "      \"readonly\": {},", m.readonly).unwrap();
        writeln!(out, "      \"recommendations\": {{}},").unwrap();
        write_events_array(&mut out, "      ", &m.events, false);
        let comma = if i + 1 < methods.len() { "," } else { "" };
        writeln!(out, "    }}{comma}").unwrap();
    }
    writeln!(out, "  ],").unwrap();

    // Compute named reachability for the `structs` table. Emitted metadata references structs
    // by name only via method/event `"struct"` markers, storage `keyType`/`valueType` labels,
    // and direct named struct fields of other emitted structs; structs only expanded inline
    // inside tuples/arrays stay tracked for naming/dedup but are not emitted.
    let mut struct_roots: HashSet<String> = HashSet::new();
    for method in &methods {
        for arg in &method.args {
            if let Some(name) = &arg.ty.struct_name {
                struct_roots.insert(name.clone());
            }
        }
        if let Some(name) = &method.return_ty.struct_name {
            struct_roots.insert(name.clone());
        }
        for ev in &method.events {
            for arg in &ev.args {
                if let Some(name) = &arg.ty.struct_name {
                    struct_roots.insert(name.clone());
                }
            }
        }
    }
    // Contract-level events are scoped to the contract: the ordered union of any explicit
    // `#[contract(events = [...])]` declarations and the events declared (or inferred from
    // reachable event emissions) for this contract's methods.
    let mut contract_events: Vec<EventMeta> = Vec::new();
    let mut seen_contract_events: HashSet<String> = HashSet::new();
    if let Some(did) = contract_def_id {
        for ev_name in attrs::contract_event_attrs(tcx, did) {
            if seen_contract_events.insert(ev_name.clone())
                && let Some(ev) = events_by_name.get(&ev_name)
            {
                contract_events.push(ev.clone());
            }
        }
    }
    for method in &methods {
        for ev in &method.events {
            if seen_contract_events.insert(ev.name.clone()) {
                contract_events.push(ev.clone());
            }
        }
    }
    for ev in &contract_events {
        for arg in &ev.args {
            if let Some(name) = &arg.ty.struct_name {
                struct_roots.insert(name.clone());
            }
        }
    }
    for key in global_keys.iter().chain(&local_keys).chain(&box_keys) {
        if ctx.structs.contains_key(&key.key_ty) {
            struct_roots.insert(key.key_ty.clone());
        }
        if ctx.structs.contains_key(&key.value_ty) {
            struct_roots.insert(key.value_ty.clone());
        }
    }
    for map in global_maps.iter().chain(&local_maps).chain(&box_maps) {
        if ctx.structs.contains_key(&map.key_ty) {
            struct_roots.insert(map.key_ty.clone());
        }
        if ctx.structs.contains_key(&map.value_ty) {
            struct_roots.insert(map.value_ty.clone());
        }
    }
    let reachable_structs = named_reachable_structs(&ctx.structs, &struct_roots);

    // structs
    writeln!(out, "  \"structs\": {{").unwrap();
    let emitted_structs: Vec<(&String, &Vec<StructFieldMeta>)> = ctx
        .structs
        .iter()
        .filter(|(sname, _)| reachable_structs.contains(*sname))
        .collect();
    let struct_count = emitted_structs.len();
    for (i, &(sname, fields)) in emitted_structs.iter().enumerate() {
        writeln!(out, "    \"{}\": [", json_escape(sname)).unwrap();
        for (j, f) in fields.iter().enumerate() {
            let comma = if j + 1 < fields.len() { "," } else { "" };
            writeln!(
                out,
                "      {{ \"name\": \"{}\", \"type\": \"{}\" }}{comma}",
                json_escape(&f.name),
                json_escape(&f.arc56_ty)
            )
            .unwrap();
        }
        let comma = if i + 1 < struct_count { "," } else { "" };
        writeln!(out, "    ]{comma}").unwrap();
    }
    writeln!(out, "  }},").unwrap();

    // state
    writeln!(out, "  \"state\": {{").unwrap();
    writeln!(out, "    \"schema\": {{").unwrap();
    writeln!(
        out,
        "      \"global\": {{ \"ints\": {global_ints}, \"bytes\": {global_bytes} }},"
    )
    .unwrap();
    writeln!(
        out,
        "      \"local\": {{ \"ints\": {local_ints}, \"bytes\": {local_bytes} }}"
    )
    .unwrap();
    writeln!(out, "    }},").unwrap();
    writeln!(out, "    \"keys\": {{").unwrap();
    write_storage_keys(&mut out, "global", &global_keys, true);
    write_storage_keys(&mut out, "local", &local_keys, true);
    write_storage_keys(&mut out, "box", &box_keys, false);
    writeln!(out, "    }},").unwrap();
    writeln!(out, "    \"maps\": {{").unwrap();
    write_storage_maps(&mut out, "global", &global_maps, true);
    write_storage_maps(&mut out, "local", &local_maps, true);
    write_storage_maps(&mut out, "box", &box_maps, false);
    writeln!(out, "    }}").unwrap();
    writeln!(out, "  }},").unwrap();

    // bareActions
    let scratch_slots = contract_def_id.and_then(|did| attrs::contract_scratch_slots(tcx, did));
    writeln!(
        out,
        "  \"bareActions\": {{ \"create\": {}, \"call\": {} }},",
        json_string_array(&bare_create),
        json_string_array(&bare_call)
    )
    .unwrap();
    write_events_array(&mut out, "  ", &contract_events, true);
    if let Some(ss) = scratch_slots {
        writeln!(
            out,
            "  \"scratchVariables\": {{ \"reserved\": {{ \"slot\": \"{}\", \"type\": \"AVMUint64\" }} }},",
            json_escape(&ss)
        )
        .unwrap();
    }
    if template_vars.is_empty() {
        writeln!(out, "  \"templateVariables\": {{}}").unwrap();
    } else {
        writeln!(out, "  \"templateVariables\": {{").unwrap();
        let tmpl_count = template_vars.len();
        for (i, (k, ty_name)) in template_vars.iter().enumerate() {
            let comma = if i + 1 < tmpl_count { "," } else { "" };
            writeln!(
                out,
                "    \"{}\": {{ \"type\": \"{}\" }}{comma}",
                json_escape(k),
                json_escape(ty_name)
            )
            .unwrap();
        }
        writeln!(out, "  }}").unwrap();
    }
    writeln!(out, "}}").unwrap();

    Some(out)
}

fn write_events_array(out: &mut String, indent: &str, events: &[EventMeta], trailing_comma: bool) {
    let end_comma = if trailing_comma { "," } else { "" };
    if events.is_empty() {
        writeln!(out, "{indent}\"events\": []{end_comma}").unwrap();
        return;
    }
    writeln!(out, "{indent}\"events\": [").unwrap();
    for (i, ev) in events.iter().enumerate() {
        let ev_comma = if i + 1 < events.len() { "," } else { "" };
        writeln!(out, "{indent}  {{").unwrap();
        writeln!(out, "{indent}    \"name\": \"{}\",", json_escape(&ev.name)).unwrap();
        write!(out, "{indent}    \"args\": [").unwrap();
        if !ev.args.is_empty() {
            writeln!(out).unwrap();
            for (j, a) in ev.args.iter().enumerate() {
                let a_comma = if j + 1 < ev.args.len() { "," } else { "" };
                writeln!(
                    out,
                    "{indent}      {{ \"name\": \"{}\", {} }}{a_comma}",
                    json_escape(&a.name),
                    arc56_type_json_fields(&a.ty)
                )
                .unwrap();
            }
            writeln!(out, "{indent}    ]").unwrap();
        } else {
            writeln!(out, "]").unwrap();
        }
        writeln!(out, "{indent}  }}{ev_comma}").unwrap();
    }
    writeln!(out, "{indent}]{end_comma}").unwrap();
}

fn write_storage_keys(out: &mut String, section: &str, keys: &[StorageKeyMeta], trailing_comma: bool) {
    let comma = if trailing_comma { "," } else { "" };
    if keys.is_empty() {
        writeln!(out, "      \"{section}\": {{}}{comma}").unwrap();
        return;
    }
    writeln!(out, "      \"{section}\": {{").unwrap();
    for (i, k) in keys.iter().enumerate() {
        let item_comma = if i + 1 < keys.len() { "," } else { "" };
        writeln!(
            out,
            "        \"{}\": {{ \"key\": \"{}\", \"keyType\": \"{}\", \"valueType\": \"{}\" }}{item_comma}",
            json_escape(&k.name),
            json_escape(&k.key_b64),
            json_escape(&k.key_ty),
            json_escape(&k.value_ty)
        )
        .unwrap();
    }
    writeln!(out, "      }}{comma}").unwrap();
}

fn write_storage_maps(out: &mut String, section: &str, maps: &[StorageMapMeta], trailing_comma: bool) {
    let comma = if trailing_comma { "," } else { "" };
    if maps.is_empty() {
        writeln!(out, "      \"{section}\": {{}}{comma}").unwrap();
        return;
    }
    writeln!(out, "      \"{section}\": {{").unwrap();
    for (i, m) in maps.iter().enumerate() {
        let item_comma = if i + 1 < maps.len() { "," } else { "" };
        writeln!(
            out,
            "        \"{}\": {{ \"prefix\": \"{}\", \"keyType\": \"{}\", \"valueType\": \"{}\" }}{item_comma}",
            json_escape(&m.name),
            json_escape(&m.prefix_b64),
            json_escape(&m.key_ty),
            json_escape(&m.value_ty)
        )
        .unwrap();
    }
    writeln!(out, "      }}{comma}").unwrap();
}

/// Computes the set of `structs` table entries named-reachable from `roots`.
///
/// Eager struct discovery registers an entry whenever an `#[arc4_struct]`/`#[packed]` type is
/// encountered during canonical ABI expansion, including structs only nested inside arrays or
/// tuples (where ARC-56 expands them inline and never references them by name). Only entries
/// named by emitted metadata roots — method/event `"struct"` markers and storage
/// `keyType`/`valueType` labels — plus transitively nested direct struct fields of those
/// entries belong in the emitted table.
fn named_reachable_structs(
    structs: &BTreeMap<String, Vec<StructFieldMeta>>,
    roots: &HashSet<String>,
) -> HashSet<String> {
    let mut reachable = HashSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for root in roots {
        if structs.contains_key(root) && reachable.insert(root.clone()) {
            queue.push_back(root.clone());
        }
    }
    while let Some(name) = queue.pop_front() {
        let Some(fields) = structs.get(&name) else {
            continue;
        };
        for field in fields {
            if let Some(direct) = &field.direct_struct
                && structs.contains_key(direct)
                && reachable.insert(direct.clone())
            {
                queue.push_back(direct.clone());
            }
        }
    }
    reachable
}

fn is_avm_uint_storage<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> bool {
    match ty.kind() {
        ty::Bool | ty::Uint(_) | ty::Int(_) => true,
        ty::Adt(adt_def, _) => {
            let path = crate::lower::canonical_def_path(tcx, adt_def.did());
            path.ends_with("::AppId") || path.ends_with("::AssetId")
        }
        _ => false,
    }
}

/// Type-rendering context shared across method/event/struct/storage extraction.
///
/// ARC-56 uses three related but distinct type vocabularies:
/// - canonical ABI types for method args/returns and event args (fully expanded, with an
///   optional top-level `"struct"` name);
/// - struct-table field types (direct named structs stay named, composites expand);
/// - storage types, where native Global/Local state values are raw AVM slots (`AVMUint64`,
///   `AVMString`, `AVMBytes`) while box/map payloads are serialized bytes (ABI labels or
///   native raw-byte labels).
struct Arc56TypeCtx<'tcx> {
    tcx: TyCtxt<'tcx>,
    contract_parent: Option<DefId>,
    struct_names: HashMap<DefId, String>,
    structs: BTreeMap<String, Vec<StructFieldMeta>>,
}

impl<'tcx> Arc56TypeCtx<'tcx> {
    fn new(tcx: TyCtxt<'tcx>, contract_parent: Option<DefId>) -> Self {
        Self {
            tcx,
            contract_parent,
            struct_names: HashMap::new(),
            structs: BTreeMap::new(),
        }
    }

    /// Returns the disambiguated ARC-56 struct name for an `#[arc4_struct]`/`#[packed]`
    /// ADT, creating its `structs` table entry (and recursively nested entries) if needed.
    fn ensure_struct(&mut self, def_id: DefId, args: ty::GenericArgs<'tcx>) -> String {
        if let Some(existing) = self.struct_names.get(&def_id) {
            return existing.clone();
        }
        let tcx = self.tcx;
        let bare = tcx.item_name(def_id).as_str().to_string();
        let _in_contract_mod =
            self.contract_parent.is_some() && tcx.opt_parent(def_id) == self.contract_parent;
        let chosen = if !self.structs.contains_key(&bare) {
            bare
        } else {
            // Canonical module-qualified path disambiguates identical struct names across modules.
            crate::lower::canonical_def_path(tcx, def_id)
        };
        self.struct_names.insert(def_id, chosen.clone());
        // Insert placeholder first to break any hypothetical cycles.
        self.structs.insert(chosen.clone(), Vec::new());

        let typing_env = TypingEnv::fully_monomorphized();
        let adt_def = tcx.adt_def(def_id);
        let variant = adt_def.non_enum_variant();
        let mut field_tys = Vec::with_capacity(variant.fields.len());
        for f in &variant.fields {
            let f_ty = tcx.normalize_erasing_regions(typing_env, f.ty(tcx, args));
            if matches!(f_ty.kind(), ty::Adt(f_adt, _) if f_adt.is_phantom_data()) {
                continue;
            }
            field_tys.push((f.name.as_str().to_string(), f_ty));
        }
        let mut fields_meta = Vec::with_capacity(field_tys.len());
        for (name, f_ty) in field_tys {
            let (arc56_ty, direct_struct) = self.struct_field_type(f_ty);
            fields_meta.push(StructFieldMeta {
                name,
                arc56_ty,
                direct_struct,
            });
        }
        self.structs.insert(chosen.clone(), fields_meta);
        chosen
    }

    fn try_struct_name(&mut self, ty: Ty<'tcx>) -> Option<String> {
        let ty::Adt(adt_def, args) = ty.kind() else {
            return None;
        };
        if adt_def.is_struct()
            && (attrs::is_packed_struct(self.tcx, adt_def.did())
                || attrs::is_arc4_struct(self.tcx, adt_def.did()))
        {
            Some(self.ensure_struct(adt_def.did(), args))
        } else {
            None
        }
    }

    /// Structured canonical ABI type for a method argument/return or event argument.
    fn abi_type(&mut self, ty: Ty<'tcx>, resource_index: bool) -> Arc56Type {
        let struct_name = self.try_struct_name(ty);
        let abi_type = self.render_abi_string(ty, resource_index);
        match struct_name {
            Some(name) => Arc56Type::with_struct(abi_type, name),
            None => Arc56Type::plain(abi_type),
        }
    }

    fn abi_string(&mut self, ty: Ty<'tcx>) -> String {
        self.render_abi_string(ty, false)
    }

    /// Rendering for a field inside the `structs` table: a direct struct field keeps its
    /// struct name, while composite fields use canonical expanded ABI notation. Also returns
    /// the direct struct-table referent (if any) for named-reachability filtering.
    fn struct_field_type(&mut self, ty: Ty<'tcx>) -> (String, Option<String>) {
        if let Some(name) = self.try_struct_name(ty) {
            (name.clone(), Some(name))
        } else {
            (self.render_abi_string(ty, false), None)
        }
    }

    fn render_abi_string(&mut self, ty: Ty<'tcx>, resource_index: bool) -> String {
        let tcx = self.tcx;
        match ty.kind() {
            ty::Never => "void".to_string(),
            ty::Tuple(elems) if elems.is_empty() => "void".to_string(),
            ty::Tuple(elems) => {
                let parts: Vec<String> = elems
                    .iter()
                    .map(|e| self.render_abi_string(e, false))
                    .collect();
                format!("({})", parts.join(","))
            }
            ty::Bool => "bool".to_string(),
            ty::Uint(UintTy::U8) => "uint8".to_string(),
            ty::Uint(UintTy::U16) => "uint16".to_string(),
            ty::Uint(UintTy::U32) => "uint32".to_string(),
            ty::Uint(UintTy::U64 | UintTy::Usize) => "uint64".to_string(),
            ty::Array(elem, len_const) => {
                let len = len_const.try_to_target_usize(tcx).unwrap_or(0);
                format!("{}[{len}]", self.render_abi_string(elem, false))
            }
            ty::Adt(adt_def, args) => {
                let path = crate::lower::canonical_def_path(tcx, adt_def.did());
                if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                    if path.ends_with("::Address") {
                        return if resource_index { "account" } else { "address" }.to_string();
                    }
                    if path.ends_with("::String") {
                        return "string".to_string();
                    }
                    if path.ends_with("::BigUInt") {
                        return "uint512".to_string();
                    }
                    if path.ends_with("::FixedBytes") {
                        let n = args
                            .consts()
                            .next()
                            .and_then(|c| c.try_to_target_usize(tcx))
                            .unwrap_or(0);
                        return format!("byte[{n}]");
                    }
                    return "byte[]".to_string();
                }
                if path.ends_with("::arc4::UInt") {
                    let bits = args
                        .consts()
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    return format!("uint{bits}");
                }
                if path.ends_with("::arc4::UFixed") {
                    let mut consts = args.consts();
                    let bits = consts
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    let m = consts
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    return format!("ufixed{bits}x{m}");
                }
                if path.ends_with("::arc4::Bool") {
                    return "bool".to_string();
                }
                if path.ends_with("::arc4::String") {
                    return "string".to_string();
                }
                if path.ends_with("::PaymentTxn") || path.ends_with("::PaymentTransaction") {
                    return "pay".to_string();
                }
                if path.ends_with("::KeyRegTxn") || path.ends_with("::KeyRegistrationTransaction") {
                    return "keyreg".to_string();
                }
                if path.ends_with("::AssetConfigTxn") || path.ends_with("::AssetConfigTransaction") {
                    return "acfg".to_string();
                }
                if path.ends_with("::AssetTransferTxn")
                    || path.ends_with("::AssetTransferTransaction")
                {
                    return "axfer".to_string();
                }
                if path.ends_with("::AssetFreezeTxn") || path.ends_with("::AssetFreezeTransaction") {
                    return "afrz".to_string();
                }
                if path.ends_with("::AppCallTxn") || path.ends_with("::ApplicationCallTransaction") {
                    return "appl".to_string();
                }
                if path.ends_with("::Transaction") || path.ends_with("::AnyTxn") {
                    return "txn".to_string();
                }
                if (path.ends_with("::AvmVec")
                    || path.ends_with("::Array")
                    || path.ends_with("::ImmutableArray")
                    || path.ends_with("::ReferenceArray"))
                    && let Some(elem_ty) = args.types().next()
                {
                    let elem_arc = self.render_abi_string(elem_ty, false);
                    return format!("{elem_arc}[]");
                }
                if (path.ends_with("::FixedArray") || path.ends_with("::ImmutableFixedArray"))
                    && let Some(elem_ty) = args.types().next()
                {
                    let n = args
                        .consts()
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    // ARC-4 canonical notation uses `byte[N]` for fixed arrays of 8-bit
                    // unsigned elements (the Rust `arc4::Byte`/`arc4::UInt8` aliases are
                    // the same `UInt<8>` type).
                    let elem_is_byte = matches!(
                        elem_ty.kind(),
                        ty::Adt(e_adt, e_args)
                            if crate::lower::canonical_def_path(tcx, e_adt.did())
                                .ends_with("::arc4::UInt")
                                && e_args
                                    .consts()
                                    .next()
                                    .and_then(|c| c.try_to_target_usize(tcx))
                                    == Some(8)
                    );
                    let elem_arc = if elem_is_byte {
                        "byte".to_string()
                    } else {
                        self.render_abi_string(elem_ty, false)
                    };
                    return format!("{elem_arc}[{n}]");
                }
                if path.ends_with("::DynamicBytes") {
                    return "byte[]".to_string();
                }
                if path.ends_with("::AppId") {
                    return if resource_index { "application" } else { "uint64" }.to_string();
                }
                if path.ends_with("::AssetId") {
                    return if resource_index { "asset" } else { "uint64" }.to_string();
                }
                if adt_def.is_struct()
                    && (attrs::is_packed_struct(tcx, adt_def.did())
                        || attrs::is_arc4_struct(tcx, adt_def.did()))
                {
                    let _name = self.ensure_struct(adt_def.did(), args);
                    let typing_env = TypingEnv::fully_monomorphized();
                    let variant = adt_def.non_enum_variant();
                    let mut field_sigs = Vec::with_capacity(variant.fields.len());
                    for f in &variant.fields {
                        let f_ty = tcx.normalize_erasing_regions(typing_env, f.ty(tcx, args));
                        if matches!(f_ty.kind(), ty::Adt(f_adt, _) if f_adt.is_phantom_data()) {
                            continue;
                        }
                        field_sigs.push(self.render_abi_string(f_ty, false));
                    }
                    return format!("({})", field_sigs.join(","));
                }
                tcx.item_name(adt_def.did()).as_str().to_string()
            }
            _ => "AVMBytes".to_string(),
        }
    }

    /// Storage value type for native Global/Local state values (`StateValue` encoding).
    fn state_value_type(&mut self, ty: Ty<'tcx>) -> String {
        let tcx = self.tcx;
        match ty.kind() {
            ty::Bool | ty::Uint(_) | ty::Int(_) => "AVMUint64".to_string(),
            ty::Tuple(_) | ty::Array(..) => self.render_abi_string(ty, false),
            ty::Adt(adt_def, args) => {
                let path = crate::lower::canonical_def_path(tcx, adt_def.did());
                if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                    if path.ends_with("::Address") {
                        return "address".to_string();
                    }
                    if path.ends_with("::String") {
                        return "AVMString".to_string();
                    }
                    if path.ends_with("::BigUInt") {
                        return "uint512".to_string();
                    }
                    // Native `Bytes`/`FixedBytes` (and any other opaque bytes handle) are
                    // stored raw with no ARC-4 length prefix.
                    return "AVMBytes".to_string();
                }
                if path.ends_with("::arc4::UInt") {
                    let bits = args
                        .consts()
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    return format!("uint{bits}");
                }
                if path.ends_with("::arc4::UFixed") {
                    let mut consts = args.consts();
                    let bits = consts
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    let m = consts
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    return format!("ufixed{bits}x{m}");
                }
                if path.ends_with("::arc4::Bool") {
                    return "bool".to_string();
                }
                if path.ends_with("::arc4::String") {
                    return "string".to_string();
                }
                if path.ends_with("::PaymentTxn") || path.ends_with("::PaymentTransaction") {
                    return "pay".to_string();
                }
                if path.ends_with("::KeyRegTxn") || path.ends_with("::KeyRegistrationTransaction") {
                    return "keyreg".to_string();
                }
                if path.ends_with("::AssetConfigTxn") || path.ends_with("::AssetConfigTransaction") {
                    return "acfg".to_string();
                }
                if path.ends_with("::AssetTransferTxn")
                    || path.ends_with("::AssetTransferTransaction")
                {
                    return "axfer".to_string();
                }
                if path.ends_with("::AssetFreezeTxn") || path.ends_with("::AssetFreezeTransaction") {
                    return "afrz".to_string();
                }
                if path.ends_with("::AppCallTxn") || path.ends_with("::ApplicationCallTransaction") {
                    return "appl".to_string();
                }
                if path.ends_with("::Transaction") || path.ends_with("::AnyTxn") {
                    return "txn".to_string();
                }
                if path.ends_with("::DynamicBytes") {
                    return "byte[]".to_string();
                }
                if path.ends_with("::AppId") || path.ends_with("::AssetId") {
                    return "AVMUint64".to_string();
                }
                if adt_def.is_struct()
                    && (attrs::is_packed_struct(tcx, adt_def.did())
                        || attrs::is_arc4_struct(tcx, adt_def.did()))
                {
                    return self.ensure_struct(adt_def.did(), args);
                }
                if path.ends_with("::AvmVec")
                    || path.ends_with("::Array")
                    || path.ends_with("::ImmutableArray")
                    || path.ends_with("::ReferenceArray")
                    || path.ends_with("::FixedArray")
                    || path.ends_with("::ImmutableFixedArray")
                {
                    return self.render_abi_string(ty, false);
                }
                tcx.item_name(adt_def.did()).as_str().to_string()
            }
            _ => "AVMBytes".to_string(),
        }
    }

    /// Storage type for bytes-serialized payloads (boxes, map keys, map values, `BoxVec`
    /// elements): ABI-like labels for native scalars and ARC-4 primitives, raw AVM labels
    /// for native strings/bytes/fixed bytes, and struct names for named structs.
    fn packable_storage_type(&mut self, ty: Ty<'tcx>) -> String {
        let tcx = self.tcx;
        match ty.kind() {
            ty::Bool => "bool".to_string(),
            ty::Uint(UintTy::U8) => "uint8".to_string(),
            ty::Uint(UintTy::U16) => "uint16".to_string(),
            ty::Uint(UintTy::U32) => "uint32".to_string(),
            ty::Uint(UintTy::U64 | UintTy::Usize) => "uint64".to_string(),
            ty::Tuple(_) | ty::Array(..) => self.render_abi_string(ty, false),
            ty::Adt(adt_def, args) => {
                let path = crate::lower::canonical_def_path(tcx, adt_def.did());
                if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                    if path.ends_with("::Address") {
                        return "address".to_string();
                    }
                    if path.ends_with("::String") {
                        return "AVMString".to_string();
                    }
                    if path.ends_with("::BigUInt") {
                        return "uint512".to_string();
                    }
                    return "AVMBytes".to_string();
                }
                if path.ends_with("::arc4::UInt") {
                    let bits = args
                        .consts()
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    return format!("uint{bits}");
                }
                if path.ends_with("::arc4::UFixed") {
                    let mut consts = args.consts();
                    let bits = consts
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    let m = consts
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .unwrap_or(0);
                    return format!("ufixed{bits}x{m}");
                }
                if path.ends_with("::arc4::Bool") {
                    return "bool".to_string();
                }
                if path.ends_with("::arc4::String") {
                    return "string".to_string();
                }
                if path.ends_with("::PaymentTxn") || path.ends_with("::PaymentTransaction") {
                    return "pay".to_string();
                }
                if path.ends_with("::KeyRegTxn") || path.ends_with("::KeyRegistrationTransaction") {
                    return "keyreg".to_string();
                }
                if path.ends_with("::AssetConfigTxn") || path.ends_with("::AssetConfigTransaction") {
                    return "acfg".to_string();
                }
                if path.ends_with("::AssetTransferTxn")
                    || path.ends_with("::AssetTransferTransaction")
                {
                    return "axfer".to_string();
                }
                if path.ends_with("::AssetFreezeTxn") || path.ends_with("::AssetFreezeTransaction") {
                    return "afrz".to_string();
                }
                if path.ends_with("::AppCallTxn") || path.ends_with("::ApplicationCallTransaction") {
                    return "appl".to_string();
                }
                if path.ends_with("::Transaction") || path.ends_with("::AnyTxn") {
                    return "txn".to_string();
                }
                if path.ends_with("::DynamicBytes") {
                    return "byte[]".to_string();
                }
                if path.ends_with("::AppId") || path.ends_with("::AssetId") {
                    return "uint64".to_string();
                }
                if adt_def.is_struct()
                    && (attrs::is_packed_struct(tcx, adt_def.did())
                        || attrs::is_arc4_struct(tcx, adt_def.did()))
                {
                    return self.ensure_struct(adt_def.did(), args);
                }
                if path.ends_with("::AvmVec")
                    || path.ends_with("::Array")
                    || path.ends_with("::ImmutableArray")
                    || path.ends_with("::ReferenceArray")
                    || path.ends_with("::FixedArray")
                    || path.ends_with("::ImmutableFixedArray")
                {
                    return self.render_abi_string(ty, false);
                }
                tcx.item_name(adt_def.did()).as_str().to_string()
            }
            _ => "AVMBytes".to_string(),
        }
    }
}

/// Computes the 4-byte ARC-4 method selector for `method_def_id` by resolving its Rust
/// signature (including nested `#[arc4_struct]` / `#[packed]` structs and type aliases)
/// into canonical ARC-4 tuple notation and hashing with SHA-512/256.
pub fn compute_method_selector<'tcx>(
    tcx: TyCtxt<'tcx>,
    method_def_id: DefId,
    method_args: ty::GenericArgs<'tcx>,
) -> Result<[u8; 4], String> {
    if let Some(sig) = attrs::abi_override_attr(tcx, method_def_id) {
        return Ok(crate::sha512_256::arc4_selector(&sig));
    }
    let attr = attrs::abi_method_attr(tcx, method_def_id);
    let abi_name = attr
        .as_ref()
        .map(|a| a.abi_name.clone())
        .unwrap_or_else(|| tcx.item_name(method_def_id).as_str().to_string());
    let resource_index = attr.as_ref().is_some_and(|a| a.resource_index);

    let typing_env = TypingEnv::fully_monomorphized();
    let fn_sig = tcx
        .instantiate_and_normalize_erasing_regions(
            method_args,
            typing_env,
            tcx.fn_sig(method_def_id),
        )
        .skip_binder();
    let has_self = tcx.is_method(method_def_id);

    let mut visiting = HashSet::new();
    let mut arg_sigs = Vec::with_capacity(fn_sig.inputs().len());
    for (idx, &param_ty) in fn_sig.inputs().iter().enumerate() {
        if idx == 0 && has_self {
            continue;
        }
        arg_sigs.push(ty_to_arc4_inner(
            tcx,
            param_ty,
            resource_index,
            false,
            &mut visiting,
        )?);
    }

    let ret_sig = ty_to_arc4_inner(tcx, fn_sig.output(), false, true, &mut visiting)?;
    let sig = format!("{abi_name}({}){ret_sig}", arg_sigs.join(","));
    Ok(crate::sha512_256::arc4_selector(&sig))
}

/// Returns true if calling `def_id` logs an ARC-28 event with a concrete event type.
fn is_event_emission_call(tcx: TyCtxt<'_>, def_id: DefId) -> bool {
    if attrs::intrinsic_name(tcx, def_id).as_deref() == Some("arc28_event_selector") {
        return true;
    }
    let path = crate::lower::canonical_def_path(tcx, def_id);
    path.ends_with("::arc4::emit") || path.ends_with("::Arc28Event::event_selector")
}

/// Infers ARC-28 event names emitted by `method_def_id`, walking calls to local helper
/// functions that may perform the actual `arc4::emit` / selector intrinsic calls.
fn infer_emitted_event_names<'tcx>(
    tcx: TyCtxt<'tcx>,
    method_def_id: DefId,
    event_def_names: &HashMap<DefId, String>,
) -> Vec<String> {
    if !matches!(tcx.def_kind(method_def_id), DefKind::Fn | DefKind::AssocFn)
        || tcx.generics_of(method_def_id).own_requires_monomorphization()
    {
        return Vec::new();
    }
    let typing_env = TypingEnv::fully_monomorphized();
    let mut names: Vec<String> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut visited: HashSet<ty::Instance<'tcx>> = HashSet::new();
    let mut worklist: VecDeque<ty::Instance<'tcx>> = VecDeque::new();
    worklist.push_back(ty::Instance::mono(tcx, method_def_id));
    while let Some(instance) = worklist.pop_front() {
        if !visited.insert(instance) || !matches!(instance.def, ty::InstanceKind::Item(_)) {
            continue;
        }
        let body = tcx.instance_mir(instance.def);
        for bb_data in body.basic_blocks.iter() {
            let TerminatorKind::Call { func, .. } = &bb_data.terminator.kind else {
                continue;
            };
            let func_ty = instance.instantiate_mir_and_normalize_erasing_regions(
                tcx,
                typing_env,
                ty::EarlyBinder::bind(tcx, func.ty(body, tcx)),
            );
            let ty::FnDef(callee_def_id, callee_args) = func_ty.kind() else {
                continue;
            };
            let callee_args = callee_args.skip_binder();
            if is_event_emission_call(tcx, callee_def_id) {
                if let Some(event_ty) = callee_args.types().next()
                    && let ty::Adt(adt_def, _) = event_ty.kind()
                    && let Some(name) = event_def_names.get(&adt_def.did())
                    && seen_names.insert(name.clone())
                {
                    names.push(name.clone());
                }
                continue;
            }
            if callee_def_id.is_local()
                && matches!(tcx.def_kind(callee_def_id), DefKind::Fn | DefKind::AssocFn)
                && let Ok(Some(callee_instance)) =
                    ty::Instance::try_resolve(tcx, typing_env, callee_def_id, callee_args)
            {
                worklist.push_back(callee_instance);
            }
        }
    }
    names
}

/// Computes the 4-byte ARC-28 event selector for `event_ty` (`EventName(t1,t2,...)`)
/// by resolving its struct fields through `tcx` and hashing with SHA-512/256.
pub fn compute_event_selector<'tcx>(
    tcx: TyCtxt<'tcx>,
    event_ty: Ty<'tcx>,
) -> Result<[u8; 4], String> {
    let typing_env = TypingEnv::fully_monomorphized();
    let ty::Adt(adt_def, args) = event_ty.kind() else {
        return Err(format!(
            "cannot infer ARC-28 event selector for non-struct type `{event_ty:?}`"
        ));
    };
    if !adt_def.is_struct() {
        return Err(format!(
            "cannot infer ARC-28 event selector for non-struct type `{}`",
            crate::lower::canonical_def_path(tcx, adt_def.did())
        ));
    }

    let event_name = attrs::event_attr(tcx, adt_def.did())
        .map(|e| e.name)
        .unwrap_or_else(|| tcx.item_name(adt_def.did()).as_str().to_string());

    let mut visiting = HashSet::new();
    visiting.insert(adt_def.did());
    let variant = adt_def.non_enum_variant();
    let mut field_sigs = Vec::with_capacity(variant.fields.len());
    for f in &variant.fields {
        let f_ty = tcx.normalize_erasing_regions(typing_env, f.ty(tcx, args));
        if matches!(f_ty.kind(), ty::Adt(f_adt, _) if f_adt.is_phantom_data()) {
            continue;
        }
        field_sigs.push(ty_to_arc4_inner(tcx, f_ty, false, false, &mut visiting)?);
    }
    visiting.remove(&adt_def.did());

    let sig = format!("{event_name}({})", field_sigs.join(","));
    Ok(crate::sha512_256::arc4_selector(&sig))
}

/// Resolves a `rustc` `Ty` into its canonical ARC-4 ABI signature type string, recursively
/// expanding `#[arc4_struct]` and `#[packed]` structs into `(t0,t1,...)` tuple notation.
fn ty_to_arc4_inner<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
    resource_index: bool,
    is_return: bool,
    visiting: &mut HashSet<DefId>,
) -> Result<String, String> {
    let typing_env = TypingEnv::fully_monomorphized();

    match ty.kind() {
        ty::Never => Ok("void".to_string()),
        ty::Tuple(elems) if elems.is_empty() => {
            Ok(if is_return { "void" } else { "()" }.to_string())
        }
        ty::Tuple(elems) => {
            let mut parts = Vec::with_capacity(elems.len());
            for elem in elems {
                parts.push(ty_to_arc4_inner(tcx, elem, false, false, visiting)?);
            }
            Ok(format!("({})", parts.join(",")))
        }
        ty::Bool => Ok("bool".to_string()),
        ty::Uint(UintTy::U8) => Ok("uint8".to_string()),
        ty::Uint(UintTy::U16) => Ok("uint16".to_string()),
        ty::Uint(UintTy::U32) => Ok("uint32".to_string()),
        ty::Uint(UintTy::U64 | UintTy::Usize) => Ok("uint64".to_string()),
        ty::Array(elem, len_const) => {
            let len = len_const
                .try_to_target_usize(tcx)
                .ok_or_else(|| "cannot evaluate fixed array length for ARC-4 type".to_string())?;
            let elem_arc = ty_to_arc4_inner(tcx, elem, false, false, visiting)?;
            Ok(format!("{elem_arc}[{len}]"))
        }
        ty::Adt(adt_def, args) => {
            let path = crate::lower::canonical_def_path(tcx, adt_def.did());
            if attrs::is_opaque_bytes(tcx, adt_def.did()) {
                if path.ends_with("::Address") {
                    return Ok(if resource_index { "account" } else { "address" }.to_string());
                }
                if path.ends_with("::String") {
                    return Ok("string".to_string());
                }
                if path.ends_with("::BigUInt") {
                    return Ok("uint512".to_string());
                }
                if path.ends_with("::FixedBytes") {
                    let n = args
                        .consts()
                        .next()
                        .and_then(|c| c.try_to_target_usize(tcx))
                        .ok_or_else(|| {
                            "cannot evaluate FixedBytes length for ARC-4 type".to_string()
                        })?;
                    return Ok(format!("byte[{n}]"));
                }
                return Ok("byte[]".to_string());
            }
            if path.ends_with("::arc4::UInt") {
                let bits = args
                    .consts()
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))
                    .ok_or_else(|| "cannot evaluate arc4::UInt bit width".to_string())?;
                return Ok(format!("uint{bits}"));
            }
            if path.ends_with("::arc4::UFixed") {
                let mut consts = args.consts();
                let bits = consts
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))
                    .ok_or_else(|| "cannot evaluate arc4::UFixed bit width".to_string())?;
                let m = consts
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))
                    .ok_or_else(|| "cannot evaluate arc4::UFixed precision".to_string())?;
                return Ok(format!("ufixed{bits}x{m}"));
            }
            if path.ends_with("::arc4::Bool") {
                return Ok("bool".to_string());
            }
            if path.ends_with("::arc4::String") {
                return Ok("string".to_string());
            }
            if path.ends_with("::PaymentTxn") || path.ends_with("::PaymentTransaction") {
                return Ok("pay".to_string());
            }
            if path.ends_with("::KeyRegTxn") || path.ends_with("::KeyRegistrationTransaction") {
                return Ok("keyreg".to_string());
            }
            if path.ends_with("::AssetConfigTxn") || path.ends_with("::AssetConfigTransaction") {
                return Ok("acfg".to_string());
            }
            if path.ends_with("::AssetTransferTxn") || path.ends_with("::AssetTransferTransaction") {
                return Ok("axfer".to_string());
            }
            if path.ends_with("::AssetFreezeTxn") || path.ends_with("::AssetFreezeTransaction") {
                return Ok("afrz".to_string());
            }
            if path.ends_with("::AppCallTxn") || path.ends_with("::ApplicationCallTransaction") {
                return Ok("appl".to_string());
            }
            if path.ends_with("::Transaction") || path.ends_with("::AnyTxn") {
                return Ok("txn".to_string());
            }
            if (path.ends_with("::AvmVec")
                || path.ends_with("::Array")
                || path.ends_with("::ImmutableArray")
                || path.ends_with("::ReferenceArray"))
                && let Some(elem_ty) = args.types().next()
            {
                let elem_arc = ty_to_arc4_inner(tcx, elem_ty, false, false, visiting)?;
                return Ok(format!("{elem_arc}[]"));
            }
            if (path.ends_with("::FixedArray") || path.ends_with("::ImmutableFixedArray"))
                && let Some(elem_ty) = args.types().next()
            {
                let n = args
                    .consts()
                    .next()
                    .and_then(|c| c.try_to_target_usize(tcx))
                    .ok_or_else(|| {
                        "cannot evaluate FixedArray length for ARC-4 type".to_string()
                    })?;
                let elem_arc = ty_to_arc4_inner(tcx, elem_ty, false, false, visiting)?;
                return Ok(format!("{elem_arc}[{n}]"));
            }
            if path.ends_with("::DynamicBytes") {
                return Ok("byte[]".to_string());
            }
            if path.ends_with("::AppId") {
                return Ok(if resource_index {
                    "application"
                } else {
                    "uint64"
                }
                .to_string());
            }
            if path.ends_with("::AssetId") {
                return Ok(if resource_index { "asset" } else { "uint64" }.to_string());
            }
            if adt_def.is_struct()
                && (attrs::is_packed_struct(tcx, adt_def.did())
                    || attrs::is_arc4_struct(tcx, adt_def.did()))
            {
                if !visiting.insert(adt_def.did()) {
                    return Err(format!("recursive ARC-4 struct `{path}` is not supported"));
                }
                let variant = adt_def.non_enum_variant();
                let mut field_sigs = Vec::with_capacity(variant.fields.len());
                for f in &variant.fields {
                    let f_ty = tcx.normalize_erasing_regions(typing_env, f.ty(tcx, args));
                    if matches!(f_ty.kind(), ty::Adt(f_adt, _) if f_adt.is_phantom_data()) {
                        continue;
                    }
                    field_sigs.push(ty_to_arc4_inner(tcx, f_ty, false, false, visiting)?);
                }
                visiting.remove(&adt_def.did());
                return Ok(format!("({})", field_sigs.join(",")));
            }
            Err(format!(
                "cannot infer ARC-4 ABI type for `{path}`; annotate with `#[arc4_struct]`/`#[packed]` or specify `abi = \"...\"`"
            ))
        }
        _ => Err(format!(
            "cannot infer ARC-4 ABI type for `{ty:?}`; specify `abi = \"...\"`"
        )),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn json_string_array(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_string();
    }
    let quoted: Vec<String> = items
        .iter()
        .map(|s| format!("\"{}\"", json_escape(s)))
        .collect();
    format!("[{}]", quoted.join(", "))
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };

        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_ident_trait_method_names_match_storage_field_names() {
        assert!(trait_method_name_matches("type", "type"));
        assert!(trait_method_name_matches("type", "r#type"));
        assert!(trait_method_name_matches("r#type", "type"));
        assert!(trait_method_name_matches("akitaDAO", "akitaDAO"));
        assert!(!trait_method_name_matches("type", "other"));
    }

    #[test]
    fn state_trait_storage_kinds_map_to_expected_handles() {
        assert_eq!(
            expected_trait_storage_handle("global"),
            Some((&["::storage::GlobalState"][..], 1))
        );
        assert_eq!(
            expected_trait_storage_handle("box_map"),
            Some((&["::storage::BoxMap"][..], 2))
        );
        assert_eq!(
            expected_trait_storage_handle("box"),
            Some((&["::storage::StateBox", "::storage::Box"][..], 1))
        );
        assert_eq!(
            expected_trait_storage_handle("box_ref"),
            Some((&["::storage::BoxRef"][..], 0))
        );
        assert_eq!(expected_trait_storage_handle("bogus"), None);
    }

    #[test]
    fn encodes_base64_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"count"), "Y291bnQ=");
        assert_eq!(base64_encode(b"owner"), "b3duZXI=");
        assert_eq!(base64_encode(b"users"), "dXNlcnM=");
    }

    #[test]
    fn direct_struct_arg_and_return_emit_expanded_abi_plus_struct_name() {
        // Direct named struct (including type aliases to structs and nested
        // arc4_struct/packed fields) renders as the expanded canonical tuple plus a
        // top-level `struct` marker, e.g. Counter `set_user` returning `UserInfo`.
        let user_info = Arc56Type::with_struct("(uint64,uint64)", "UserInfo".to_string());
        assert_eq!(
            arc56_type_json_fields(&user_info),
            "\"type\": \"(uint64,uint64)\", \"struct\": \"UserInfo\""
        );

        let unit = Arc56Type::plain("void");
        assert_eq!(arc56_type_json_fields(&unit), "\"type\": \"void\"");
    }

    #[test]
    fn tuple_and_array_containing_struct_expand_without_top_level_struct_field() {
        // Structs nested inside tuples/arrays are recursively expanded into the canonical
        // ABI type; only a *top-level* named struct gets `"struct"`.
        let tuple_of_structs =
            Arc56Type::plain("((uint64,uint64),(byte[],uint8))");
        assert_eq!(
            arc56_type_json_fields(&tuple_of_structs),
            "\"type\": \"((uint64,uint64),(byte[],uint8))\""
        );

        let array_of_structs = Arc56Type::plain("(uint64,string,string)[]");
        assert_eq!(
            arc56_type_json_fields(&array_of_structs),
            "\"type\": \"(uint64,string,string)[]\""
        );
    }

    #[test]
    fn struct_table_field_naming_keeps_direct_struct_names_only() {
        // Struct-table fields use `struct_name` directly for direct named struct fields,
        // while composite/array-of-struct fields remain expanded ABI types.
        let nested_direct = Arc56Type::with_struct("(byte[],uint8)", "SharedStruct".to_string());
        assert_eq!(
            nested_direct.struct_name.as_deref().unwrap_or(&nested_direct.abi_type),
            "SharedStruct"
        );
        let array_field = Arc56Type::plain("(uint64,uint64)[]");
        assert_eq!(
            array_field.struct_name.as_deref().unwrap_or(&array_field.abi_type),
            "(uint64,uint64)[]"
        );
    }

    fn field(name: &str, arc56_ty: &str, direct_struct: Option<&str>) -> StructFieldMeta {
        StructFieldMeta {
            name: name.to_string(),
            arc56_ty: arc56_ty.to_string(),
            direct_struct: direct_struct.map(str::to_string),
        }
    }

    #[test]
    fn reachable_structs_filters_inline_only_and_keeps_transitive_direct_refs() {
        let mut structs: BTreeMap<String, Vec<StructFieldMeta>> = BTreeMap::new();
        // Root struct with a direct nested struct field (must be retained transitively).
        structs.insert(
            "Root".to_string(),
            vec![
                field("nested", "Nested", Some("Nested")),
                // Array-of-struct fields expand inline and do not name their element struct.
                field("items", "(uint64,uint8)[]", None),
            ],
        );
        structs.insert(
            "Nested".to_string(),
            vec![
                field("leaf", "Leaf", Some("Leaf")),
                field("label", "string", None),
            ],
        );
        structs.insert(
            "Leaf".to_string(),
            vec![field("value", "uint64", None)],
        );
        // Registered only while expanding an inline composite/array, never named anywhere.
        structs.insert(
            "InlineOnly".to_string(),
            vec![field("value", "uint64", None)],
        );
        structs.insert(
            "NestedInlineOnly".to_string(),
            vec![field("ref", "InlineOnly", Some("InlineOnly"))],
        );

        let roots: HashSet<String> = ["Root".to_string()].into_iter().collect();
        let reachable = named_reachable_structs(&structs, &roots);
        assert!(reachable.contains("Root"));
        assert!(reachable.contains("Nested"));
        assert!(reachable.contains("Leaf"));
        assert!(!reachable.contains("InlineOnly"));
        assert!(!reachable.contains("NestedInlineOnly"));
        assert_eq!(reachable.len(), 3);

        // Storage/event-style roots can directly name a struct that is not a direct field.
        let roots: HashSet<String> = ["Nested".to_string(), "Missing".to_string()]
            .into_iter()
            .collect();
        let reachable = named_reachable_structs(&structs, &roots);
        assert!(reachable.contains("Nested"));
        assert!(reachable.contains("Leaf"));
        assert!(!reachable.contains("Root"));
        assert!(!reachable.contains("InlineOnly"));
        assert_eq!(reachable.len(), 2);
    }
}
