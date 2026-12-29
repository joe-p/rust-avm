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

#[derive(Clone, Debug)]
struct StructFieldMeta {
    name: String,
    arc56_ty: String,
}

#[derive(Clone, Debug)]
struct MethodArgMeta {
    name: String,
    arc56_ty: String,
    default_value: Option<(String, String)>, // (source, data)
}

#[derive(Clone, Debug)]
struct EventMeta {
    name: String,
    args: Vec<StructFieldMeta>,
}

#[derive(Clone, Debug)]
struct MethodMeta {
    name: String,
    args: Vec<MethodArgMeta>,
    return_ty: String,
    create_actions: Vec<String>,
    call_actions: Vec<String>,
    readonly: bool,
    events: Vec<EventMeta>,
}

#[allow(clippy::too_many_arguments)]
fn method_meta_from_def<'tcx>(
    tcx: TyCtxt<'tcx>,
    def_id: DefId,
    attr: &attrs::AbiMethodAttr,
    contract_parent: Option<DefId>,
    events_by_name: &BTreeMap<String, EventMeta>,
    event_def_names: &HashMap<DefId, String>,
    struct_names: &mut HashMap<DefId, String>,
    structs: &mut BTreeMap<String, Vec<StructFieldMeta>>,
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
        let arc56_ty = ty_to_arc56(
            tcx,
            param_ty,
            attr.resource_index,
            contract_parent,
            struct_names,
            structs,
        );
        let default_value = default_args
            .iter()
            .find(|d| d.arg_name == ident_name)
            .map(|d| (d.source.clone(), d.data.clone()));
        args.push(MethodArgMeta {
            name: ident_name,
            arc56_ty,
            default_value,
        });
    }

    let return_ty = ty_to_arc56(
        tcx,
        fn_sig.output(),
        false,
        contract_parent,
        struct_names,
        structs,
    );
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
    value_ty: String,
}

#[derive(Clone, Debug)]
struct StorageMapMeta {
    name: String,
    prefix_b64: String,
    key_ty: String,
    value_ty: String,
}

/// Emits an ARC-56 JSON string if the local crate defines a `#[avm_macros::contract]`.
pub fn emit_arc56_json<'tcx>(
    tcx: TyCtxt<'tcx>,
    template_vars: &BTreeMap<String, &'static str>,
) -> Option<String> {
    let mut contract_def_id: Option<DefId> = None;
    let mut contract_name_opt: Option<String> = None;
    let mut abi_method_defs: Vec<(DefId, attrs::AbiMethodAttr)> = Vec::new();
    let mut bare_action_defs: Vec<(DefId, attrs::BareActionAttr)> = Vec::new();
    let mut event_defs: Vec<(DefId, attrs::EventAttr)> = Vec::new();
    let mut interface_trait_defs: Vec<DefId> = Vec::new();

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

    let mut structs: BTreeMap<String, Vec<StructFieldMeta>> = BTreeMap::new();
    let mut struct_names: HashMap<DefId, String> = HashMap::new();
    let mut methods: Vec<MethodMeta> = Vec::new();
    let mut events_by_name: BTreeMap<String, EventMeta> = BTreeMap::new();
    let mut event_def_names: HashMap<DefId, String> = HashMap::new();
    let contract_parent = contract_def_id.and_then(|did| tcx.opt_parent(did));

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
                let arc56_ty =
                    ty_to_arc56(tcx, f_ty, false, contract_parent, &mut struct_names, &mut structs);
                ev_args.push(StructFieldMeta {
                    name: f.name.as_str().to_string(),
                    arc56_ty,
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
            contract_parent,
            &events_by_name,
            &event_def_names,
            &mut struct_names,
            &mut structs,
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
            let mut explicit_overrides: HashMap<String, MethodMeta> = explicit_methods
                .iter()
                .cloned()
                .map(|m| (m.name.clone(), m))
                .collect();
            let mut emitted_names: HashSet<String> = HashSet::new();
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
                        contract_parent,
                        &events_by_name,
                        &event_def_names,
                        &mut struct_names,
                        &mut structs,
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
        let storage_attrs = attrs::storage_attrs(tcx, struct_did);
        let adt_def = tcx.adt_def(struct_did);
        let variant = adt_def.non_enum_variant();
        let typing_env = TypingEnv::fully_monomorphized();

        for s_attr in &storage_attrs {
            let Some(field) = variant
                .fields
                .iter()
                .find(|f| f.name.as_str() == s_attr.field_name)
            else {
                continue;
            };
            let field_ty = tcx.normalize_erasing_regions(
                typing_env,
                tcx.type_of(field.did).instantiate_identity(),
            );
            let ty::Adt(_, gen_args) = field_ty.kind() else {
                continue;
            };

            match s_attr.kind.as_str() {
                "global" => {
                    if let Some(val_ty) = gen_args.types().next() {
                        if is_avm_uint_storage(tcx, val_ty) {
                            global_ints += 1;
                        } else {
                            global_bytes += 1;
                        }
                        let arc56_val = ty_to_arc56(
                            tcx,
                            val_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        global_keys.push(StorageKeyMeta {
                            name: s_attr.field_name.clone(),
                            key_b64: base64_encode(s_attr.key.as_bytes()),
                            value_ty: arc56_val,
                        });
                    }
                }
                "local" => {
                    if let Some(val_ty) = gen_args.types().next() {
                        if is_avm_uint_storage(tcx, val_ty) {
                            local_ints += 1;
                        } else {
                            local_bytes += 1;
                        }
                        let arc56_val = ty_to_arc56(
                            tcx,
                            val_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        local_keys.push(StorageKeyMeta {
                            name: s_attr.field_name.clone(),
                            key_b64: base64_encode(s_attr.key.as_bytes()),
                            value_ty: arc56_val,
                        });
                    }
                }
                "global_map" => {
                    let mut types = gen_args.types();
                    if let (Some(k_ty), Some(v_ty)) = (types.next(), types.next()) {
                        let key_ty = ty_to_arc56(
                            tcx,
                            k_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        let value_ty = ty_to_arc56(
                            tcx,
                            v_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        global_maps.push(StorageMapMeta {
                            name: s_attr.field_name.clone(),
                            prefix_b64: base64_encode(s_attr.key.as_bytes()),
                            key_ty,
                            value_ty,
                        });
                    }
                }
                "local_map" => {
                    let mut types = gen_args.types();
                    if let (Some(k_ty), Some(v_ty)) = (types.next(), types.next()) {
                        let key_ty = ty_to_arc56(
                            tcx,
                            k_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        let value_ty = ty_to_arc56(
                            tcx,
                            v_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        local_maps.push(StorageMapMeta {
                            name: s_attr.field_name.clone(),
                            prefix_b64: base64_encode(s_attr.key.as_bytes()),
                            key_ty,
                            value_ty,
                        });
                    }
                }
                "box_ref" => {
                    box_keys.push(StorageKeyMeta {
                        name: s_attr.field_name.clone(),
                        key_b64: base64_encode(s_attr.key.as_bytes()),
                        value_ty: "AVMBytes".to_string(),
                    });
                }
                "box" => {
                    if let Some(val_ty) = gen_args.types().next() {
                        let arc56_val = ty_to_arc56(
                            tcx,
                            val_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        box_keys.push(StorageKeyMeta {
                            name: s_attr.field_name.clone(),
                            key_b64: base64_encode(s_attr.key.as_bytes()),
                            value_ty: arc56_val,
                        });
                    }
                }
                "box_map" => {
                    let mut types = gen_args.types();
                    if let (Some(k_ty), Some(v_ty)) = (types.next(), types.next()) {
                        let key_ty = ty_to_arc56(
                            tcx,
                            k_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        let value_ty = ty_to_arc56(
                            tcx,
                            v_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        box_maps.push(StorageMapMeta {
                            name: s_attr.field_name.clone(),
                            prefix_b64: base64_encode(s_attr.key.as_bytes()),
                            key_ty,
                            value_ty,
                        });
                    }
                }
                "box_vec" => {
                    if let Some(elem_ty) = gen_args.types().next() {
                        let elem_arc = ty_to_arc56(
                            tcx,
                            elem_ty,
                            false,
                            contract_parent,
                            &mut struct_names,
                            &mut structs,
                        );
                        box_keys.push(StorageKeyMeta {
                            name: s_attr.field_name.clone(),
                            key_b64: base64_encode(s_attr.key.as_bytes()),
                            value_ty: format!("{elem_arc}[]"),
                        });
                    }
                }
                _ => {}
            }
        }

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
    }

    // 4. Render deterministic, pretty-printed ARC-56 JSON.
    let mut out = String::new();
    writeln!(out, "{{").unwrap();
    writeln!(out, "  \"arcs\": [4, 22, 28, 56],").unwrap();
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
                if let Some((ref src, ref data)) = a.default_value {
                    writeln!(
                        out,
                        "        {{ \"type\": \"{}\", \"name\": \"{}\", \"desc\": \"\", \"defaultValue\": {{ \"source\": \"{}\", \"data\": \"{}\" }} }}{comma}",
                        json_escape(&a.arc56_ty),
                        json_escape(&a.name),
                        json_escape(src),
                        json_escape(data)
                    )
                    .unwrap();
                } else {
                    writeln!(
                        out,
                        "        {{ \"type\": \"{}\", \"name\": \"{}\", \"desc\": \"\" }}{comma}",
                        json_escape(&a.arc56_ty),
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
            "      \"returns\": {{ \"type\": \"{}\", \"desc\": \"\" }},",
            json_escape(&m.return_ty)
        )
        .unwrap();
        writeln!(
            out,
            "      \"actions\": {{ \"create\": {}, \"call\": {} }},",
            json_string_array(&m.create_actions),
            json_string_array(&m.call_actions)
        )
        .unwrap();
        if !m.events.is_empty() {
            writeln!(out, "      \"readonly\": {},", m.readonly).unwrap();
            write_events_array(&mut out, "      ", &m.events, false);
        } else {
            writeln!(out, "      \"readonly\": {}", m.readonly).unwrap();
        }
        let comma = if i + 1 < methods.len() { "," } else { "" };
        writeln!(out, "    }}{comma}").unwrap();
    }
    writeln!(out, "  ],").unwrap();

    // structs
    writeln!(out, "  \"structs\": {{").unwrap();
    let struct_count = structs.len();
    for (i, (sname, fields)) in structs.iter().enumerate() {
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
    let scratch_slots = contract_def_id.and_then(|did| attrs::contract_scratch_slots(tcx, did));
    let has_tmpl = !template_vars.is_empty();
    let has_trailing_sections = scratch_slots.is_some() || has_tmpl;
    writeln!(
        out,
        "  \"bareActions\": {{ \"create\": {}, \"call\": {} }},",
        json_string_array(&bare_create),
        json_string_array(&bare_call)
    )
    .unwrap();
    write_events_array(
        &mut out,
        "  ",
        &contract_events,
        has_trailing_sections,
    );
    if let Some(ss) = scratch_slots {
        let ss_comma = if has_tmpl { "," } else { "" };
        writeln!(
            out,
            "  \"scratchVariables\": {{ \"reserved\": {{ \"slot\": \"{}\", \"type\": \"AVMUint64\" }} }}{ss_comma}",
            json_escape(&ss)
        )
        .unwrap();
    }
    if has_tmpl {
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
                    "{indent}      {{ \"name\": \"{}\", \"type\": \"{}\" }}{a_comma}",
                    json_escape(&a.name),
                    json_escape(&a.arc56_ty)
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
            "        \"{}\": {{ \"key\": \"{}\", \"keyType\": \"AVMString\", \"valueType\": \"{}\" }}{item_comma}",
            json_escape(&k.name),
            json_escape(&k.key_b64),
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

fn disambiguated_struct_name(
    tcx: TyCtxt<'_>,
    def_id: DefId,
    contract_parent: Option<DefId>,
    struct_names: &mut HashMap<DefId, String>,
    structs: &BTreeMap<String, Vec<StructFieldMeta>>,
) -> String {
    if let Some(existing) = struct_names.get(&def_id) {
        return existing.clone();
    }
    let bare = tcx.item_name(def_id).as_str().to_string();
    let _in_contract_mod = contract_parent.is_some() && tcx.opt_parent(def_id) == contract_parent;
    let chosen = if !structs.contains_key(&bare) {
        bare
    } else {
        // Canonical module-qualified path disambiguates identical struct names across modules.
        crate::lower::canonical_def_path(tcx, def_id)
    };
    struct_names.insert(def_id, chosen.clone());
    chosen
}

fn ty_to_arc56<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
    resource_index: bool,
    contract_parent: Option<DefId>,
    struct_names: &mut HashMap<DefId, String>,
    structs: &mut BTreeMap<String, Vec<StructFieldMeta>>,
) -> String {
    match ty.kind() {
        ty::Never => "void".to_string(),
        ty::Tuple(elems) if elems.is_empty() => "void".to_string(),
        ty::Tuple(elems) => {
            let parts: Vec<String> = elems
                .iter()
                .map(|e| ty_to_arc56(tcx, e, false, contract_parent, struct_names, structs))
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
            format!(
                "{}[{len}]",
                ty_to_arc56(tcx, elem, false, contract_parent, struct_names, structs)
            )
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
            if path.ends_with("::AssetTransferTxn") || path.ends_with("::AssetTransferTransaction") {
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
                let elem_arc =
                    ty_to_arc56(tcx, elem_ty, false, contract_parent, struct_names, structs);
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
                let elem_arc =
                    ty_to_arc56(tcx, elem_ty, false, contract_parent, struct_names, structs);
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
            if attrs::is_packed_struct(tcx, adt_def.did())
                || attrs::is_arc4_struct(tcx, adt_def.did())
            {
                let name = disambiguated_struct_name(
                    tcx,
                    adt_def.did(),
                    contract_parent,
                    struct_names,
                    structs,
                );
                if !structs.contains_key(&name) {
                    // Insert placeholder first to break any hypothetical cycles.
                    structs.insert(name.clone(), Vec::new());
                    let typing_env = TypingEnv::fully_monomorphized();
                    let variant = adt_def.non_enum_variant();
                    let mut fields_meta = Vec::new();
                    for f in &variant.fields {
                        let f_ty = tcx.normalize_erasing_regions(typing_env, f.ty(tcx, args));
                        let arc56_ty = ty_to_arc56(
                            tcx,
                            f_ty,
                            false,
                            contract_parent,
                            struct_names,
                            structs,
                        );
                        fields_meta.push(StructFieldMeta {
                            name: f.name.as_str().to_string(),
                            arc56_ty,
                        });
                    }
                    structs.insert(name.clone(), fields_meta);
                }
                return name;
            }
            tcx.item_name(adt_def.did()).as_str().to_string()
        }
        _ => "AVMBytes".to_string(),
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
    fn encodes_base64_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"count"), "Y291bnQ=");
        assert_eq!(base64_encode(b"owner"), "b3duZXI=");
        assert_eq!(base64_encode(b"users"), "dXNlcnM=");
    }
}
