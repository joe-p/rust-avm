//! Shared discovery of `#[puya_sdk::contract]` traits implemented for the local contract
//! shell.
//!
//! Both ARC-56 metadata emission and runtime dispatch lowering consume this module so the
//! set of trait storage getters, ABI methods, create modes, and hidden dispatch instances
//! stays identical across metadata and codegen. Direct trait impls are discovered in local
//! HIR/impl order; supertraits are collected deterministically with diamond/cycle-safe
//! `DefId` deduplication.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};

use rustc_hir::def::DefKind;
use rustc_hir::def_id::{DefId, LOCAL_CRATE};
use rustc_middle::ty::{self, Instance, Ty, TyCtxt, TypeVisitableExt, TypingEnv};
use rustc_span::Span;

use crate::attrs;

/// A discovery-time diagnostic to be emitted by the caller (allows deduplicating across
/// callers and avoiding duplicate diagnostics).
#[derive(Clone, Debug)]
pub struct ContractTraitDiagnostic {
    pub span: Span,
    pub message: String,
}

/// One storage getter metadata entry contributed by a contract trait (or supertrait).
#[derive(Clone, Debug)]
pub struct TraitStorageEntry<'tcx> {
    pub trait_def_id: DefId,
    pub trait_path: String,
    pub trait_ref: ty::TraitRef<'tcx>,
    pub storage: attrs::StorageAttr,
    pub getter_def_id: DefId,
    /// Instantiated return type of the trait getter (the storage handle ADT).
    pub field_ty: Ty<'tcx>,
}

/// One ABI method metadata entry contributed by a contract trait (or supertrait).
#[derive(Clone, Debug)]
pub struct TraitMethodEntry<'tcx> {
    pub trait_def_id: DefId,
    pub trait_path: String,
    pub trait_ref: ty::TraitRef<'tcx>,
    pub method_def_id: DefId,
    pub attr: attrs::AbiMethodAttr,
    /// Method signature instantiated with the trait ref generic arguments.
    pub fn_sig: ty::FnSig<'tcx>,
}

/// A discovered contract trait with its instantiated metadata and hidden dispatch method.
#[derive(Clone, Debug)]
pub struct ContractTraitRecord<'tcx> {
    pub trait_def_id: DefId,
    pub trait_path: String,
    pub trait_ref: ty::TraitRef<'tcx>,
    pub storage: Vec<TraitStorageEntry<'tcx>>,
    pub methods: Vec<TraitMethodEntry<'tcx>>,
    pub dispatch_def_id: Option<DefId>,
    pub dispatch_instance: Option<Instance<'tcx>>,
    /// Hidden guardless dispatch companion generated for traits whose ABI methods are all
    /// default-`NoOp`, default-`Disallow` methods (used by the contract router fast path).
    pub dispatch_unchecked_def_id: Option<DefId>,
    pub dispatch_unchecked_instance: Option<Instance<'tcx>>,
    pub has_create: bool,
}

/// Result of discovering all contract traits implemented by a local contract struct.
#[derive(Clone, Debug)]
pub struct ContractTraits<'tcx> {
    pub contract_def_id: DefId,
    /// Trait records in deterministic state-collection DFS/pre-order.
    pub records: Vec<ContractTraitRecord<'tcx>>,
    /// Indices into `records` in method/dispatch order (supertraits before derived traits).
    pub method_traversal: Vec<usize>,
    pub diagnostics: Vec<ContractTraitDiagnostic>,
}

impl<'tcx> ContractTraits<'tcx> {
    /// Records in deterministic state-collection order (current trait before supertraits).
    pub fn state_records(&self) -> impl Iterator<Item = &ContractTraitRecord<'tcx>> {
        self.records.iter()
    }

    /// Records in method/dispatch order (base/supertrait before derived trait).
    pub fn method_records(&self) -> impl Iterator<Item = &ContractTraitRecord<'tcx>> {
        self.method_traversal
            .iter()
            .map(move |&idx| &self.records[idx])
    }

    /// Method-bearing traits with a resolved hidden dispatch instance, in dispatch order.
    pub fn dispatch_records(&self) -> impl Iterator<Item = &ContractTraitRecord<'tcx>> {
        self.method_records()
            .filter(|record| record.dispatch_instance.is_some())
    }

    /// `true` iff any discovered contract trait ABI method (including supertraits) permits
    /// or requires contract creation.
    pub fn has_create(&self) -> bool {
        self.records.iter().any(|record| record.has_create)
    }

    /// Iterates all ABI methods declared by discovered traits (including supertraits).
    pub fn methods(&self) -> impl Iterator<Item = &TraitMethodEntry<'tcx>> {
        self.records.iter().flat_map(|record| record.methods.iter())
    }

    /// `true` iff no discovered trait ABI method allows a non-default (`!NoOp`) completion.
    pub fn have_non_default_oc(&self) -> bool {
        self.methods()
            .any(|method| !is_default_noop_oc(&method.attr.on_completions))
    }

    /// `true` iff there is at least one trait ABI method and every one is a default-`NoOp`,
    /// default-`Disallow` method. In this shape the contract router has already asserted
    /// `NoOp` and `ApplicationID != 0` before the trait fallback, so the generated guardless
    /// dispatch companion can be called directly.
    pub fn all_methods_default_disallow(&self) -> bool {
        let mut any = false;
        for method in self.methods() {
            any = true;
            if method.attr.create_mode != "disallow"
                || !is_default_noop_oc(&method.attr.on_completions)
            {
                return false;
            }
        }
        any
    }
}

fn is_default_noop_oc(on_completions: &[String]) -> bool {
    on_completions.len() == 1 && on_completions[0] == "NoOp"
}

/// Finds the local `#[contract]` shell struct (last definition wins, matching ARC-56 scan
/// behavior).
pub fn find_local_contract_struct<'tcx>(tcx: TyCtxt<'tcx>) -> Option<(DefId, String)> {
    let mut found = None;
    for local_def_id in tcx.hir_crate_items(()).definitions() {
        let def_id = local_def_id.to_def_id();
        if tcx.def_kind(def_id) != DefKind::Struct {
            continue;
        }
        if let Some(name) = attrs::contract_name(tcx, def_id) {
            found = Some((def_id, name));
        }
    }
    found
}

/// Validates that a contract shell struct is zero-sized (storage handle ZST fields only).
pub fn validate_contract_shell<'tcx>(
    tcx: TyCtxt<'tcx>,
    contract_def_id: DefId,
) -> Option<ContractTraitDiagnostic> {
    let typing_env = TypingEnv::fully_monomorphized();
    let ty = tcx.normalize_erasing_regions(
        typing_env,
        tcx.type_of(contract_def_id).instantiate_identity(),
    );
    if crate::layout::is_rustc_zst(tcx, ty) {
        return None;
    }
    let name = attrs::contract_name(tcx, contract_def_id)
        .unwrap_or_else(|| crate::lower::canonical_def_path(tcx, contract_def_id));
    Some(ContractTraitDiagnostic {
        span: tcx.def_span(contract_def_id),
        message: format!(
            "contract shell `{name}` must be zero-sized; use storage-handle fields (GlobalState, LocalState, BoxMap, BoxVec, etc.) or state traits instead of non-zero-sized fields"
        ),
    })
}

/// Emits discovery diagnostics on the given diagnostic context, returning `true` if any
/// were emitted.
pub fn emit_diagnostics(tcx: TyCtxt<'_>, diagnostics: &[ContractTraitDiagnostic]) -> bool {
    let mut any = false;
    for diagnostic in diagnostics {
        tcx.dcx()
            .span_err(diagnostic.span, diagnostic.message.clone());
        any = true;
    }
    any
}

fn contract_supertraits<'tcx>(
    tcx: TyCtxt<'tcx>,
    typing_env: TypingEnv<'tcx>,
    trait_ref: &ty::TraitRef<'tcx>,
) -> Vec<ty::TraitRef<'tcx>> {
    let self_ty = trait_ref.self_ty();
    tcx.explicit_implied_clauses_of(trait_ref.def_id)
        .iter_instantiated_copied(tcx, trait_ref.args)
        .filter_map(|item| {
            let (clause, _span) = item.unzip();
            let clause = tcx.normalize_erasing_regions(typing_env, clause);
            match clause.kind().skip_binder() {
                ty::ClauseKind::Trait(predicate)
                    if predicate.polarity == ty::ClausePolarity::Positive
                        && attrs::is_contract_trait(tcx, predicate.trait_ref.def_id)
                        && predicate.trait_ref.self_ty() == self_ty =>
                {
                    Some(predicate.trait_ref)
                }
                _ => None,
            }
        })
        .collect()
}

fn collect_state_order<'tcx>(
    tcx: TyCtxt<'tcx>,
    typing_env: TypingEnv<'tcx>,
    trait_ref: &ty::TraitRef<'tcx>,
    records: &mut Vec<ContractTraitRecord<'tcx>>,
    indices: &mut HashMap<DefId, usize>,
) {
    let trait_did = trait_ref.def_id;
    if !attrs::is_contract_trait(tcx, trait_did) || indices.contains_key(&trait_did) {
        return;
    }
    let idx = records.len();
    indices.insert(trait_did, idx);
    records.push(ContractTraitRecord {
        trait_def_id: trait_did,
        trait_path: crate::lower::canonical_def_path(tcx, trait_did),
        trait_ref: *trait_ref,
        storage: Vec::new(),
        methods: Vec::new(),
        dispatch_def_id: None,
        dispatch_instance: None,
        dispatch_unchecked_def_id: None,
        dispatch_unchecked_instance: None,
        has_create: false,
    });
    for supertrait in contract_supertraits(tcx, typing_env, trait_ref) {
        collect_state_order(tcx, typing_env, &supertrait, records, indices);
    }
}

fn collect_method_traversal<'tcx>(
    tcx: TyCtxt<'tcx>,
    typing_env: TypingEnv<'tcx>,
    trait_ref: &ty::TraitRef<'tcx>,
    indices: &HashMap<DefId, usize>,
    visited: &mut HashSet<DefId>,
    order: &mut Vec<usize>,
) {
    let trait_did = trait_ref.def_id;
    if !attrs::is_contract_trait(tcx, trait_did) || !visited.insert(trait_did) {
        return;
    }
    for supertrait in contract_supertraits(tcx, typing_env, trait_ref) {
        collect_method_traversal(tcx, typing_env, &supertrait, indices, visited, order);
    }
    if let Some(&idx) = indices.get(&trait_did) {
        order.push(idx);
    }
}

/// Matches a trait associated method's canonical name against a storage metadata field name
/// (normalizing raw identifiers such as `r#type` on either side).
pub(crate) fn trait_method_name_matches(method_name: &str, field_name: &str) -> bool {
    attrs::canonical_ident_name(method_name) == attrs::canonical_ident_name(field_name)
}

/// Returns the accepted canonical-path suffixes and minimum type arg count for a contract
/// trait storage metadata `kind`.
pub(crate) fn expected_trait_storage_handle(
    kind: &str,
) -> Option<(&'static [&'static str], usize)> {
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

/// Discovers all `#[puya_sdk::contract]` traits implemented for `contract_def_id` in the
/// local crate, recursively following marked supertraits with diamond/cycle-safe `DefId`
/// deduplication.
pub fn discover_contract_traits<'tcx>(
    tcx: TyCtxt<'tcx>,
    typing_env: TypingEnv<'tcx>,
    contract_def_id: DefId,
) -> ContractTraits<'tcx> {
    let contract_path = crate::lower::canonical_def_path(tcx, contract_def_id);
    let mut diagnostics = Vec::new();
    let mut roots: Vec<ty::TraitRef<'tcx>> = Vec::new();

    for &impl_def_id in tcx.trait_impls_in_crate(LOCAL_CRATE) {
        let Some(trait_ref_binder) = tcx.impl_opt_trait_ref(impl_def_id) else {
            continue;
        };
        let trait_ref_raw = trait_ref_binder.skip_binder();
        if !attrs::is_contract_trait(tcx, trait_ref_raw.def_id) {
            continue;
        }
        let self_ty = tcx.normalize_erasing_regions(
            typing_env,
            tcx.type_of(impl_def_id).instantiate_identity(),
        );
        if !matches!(self_ty.kind(), ty::Adt(adt_def, _) if adt_def.did() == contract_def_id) {
            continue;
        }
        if trait_ref_raw.has_param() || self_ty.has_param() {
            let trait_path = crate::lower::canonical_def_path(tcx, trait_ref_raw.def_id);
            diagnostics.push(ContractTraitDiagnostic {
                span: tcx.def_span(impl_def_id),
                message: format!(
                    "contract trait impl `{trait_path}` for contract `{contract_path}` must be monomorphic; remove generic parameters from the trait implementation"
                ),
            });
            continue;
        }
        let trait_ref = tcx.normalize_erasing_regions(
            typing_env,
            ty::Unnormalized::new(trait_ref_raw),
        );
        roots.push(trait_ref);
    }

    let mut records: Vec<ContractTraitRecord<'tcx>> = Vec::new();
    let mut indices: HashMap<DefId, usize> = HashMap::new();
    for root in &roots {
        collect_state_order(tcx, typing_env, root, &mut records, &mut indices);
    }

    let mut method_traversal: Vec<usize> = Vec::new();
    let mut visited_methods: HashSet<DefId> = HashSet::new();
    for root in &roots {
        collect_method_traversal(
            tcx,
            typing_env,
            root,
            &indices,
            &mut visited_methods,
            &mut method_traversal,
        );
    }

    for record in &mut records {
        let trait_did = record.trait_def_id;
        let trait_path = record.trait_path.clone();
        let trait_ref = record.trait_ref;

        let mut fn_methods: Vec<DefId> = Vec::new();
        let mut method_entries: Vec<TraitMethodEntry<'tcx>> = Vec::new();
        let mut dispatch_def_id = None;
        let mut dispatch_unchecked_def_id = None;
        for item in tcx.associated_items(trait_did).in_definition_order() {
            if !item.is_fn() {
                continue;
            }
            let method_did = item.def_id;
            match tcx.item_name(method_did).as_str() {
                "__puya_contract_trait_dispatch" => {
                    dispatch_def_id = Some(method_did);
                    continue;
                }
                "__puya_contract_trait_dispatch_unchecked" => {
                    dispatch_unchecked_def_id = Some(method_did);
                    continue;
                }
                _ => {}
            }
            fn_methods.push(method_did);
            if let Some(attr) = attrs::abi_method_attr(tcx, method_did) {
                let fn_sig = tcx
                    .instantiate_and_normalize_erasing_regions(
                        trait_ref.args,
                        typing_env,
                        tcx.fn_sig(method_did),
                    )
                    .skip_binder();
                method_entries.push(TraitMethodEntry {
                    trait_def_id: trait_did,
                    trait_path: trait_path.clone(),
                    trait_ref,
                    method_def_id: method_did,
                    attr,
                    fn_sig,
                });
            }
        }

        let mut storage_entries: Vec<TraitStorageEntry<'tcx>> = Vec::new();
        let storage_attrs = attrs::storage_attrs(tcx, trait_did);
        if !storage_attrs.is_empty() {
            let trait_span = tcx.def_span(trait_did);
            for s_attr in storage_attrs {
                let Some((expected_adt_suffixes, required_type_args)) =
                    expected_trait_storage_handle(&s_attr.kind)
                else {
                    diagnostics.push(ContractTraitDiagnostic {
                        span: trait_span,
                        message: format!(
                            "state trait \"{trait_path}\" has unknown storage kind \"{}\" for field \"{}\"",
                            s_attr.kind, s_attr.field_name
                        ),
                    });
                    continue;
                };
                let method_did = fn_methods.iter().copied().find(|&method_did| {
                    trait_method_name_matches(
                        tcx.item_name(method_did).as_str(),
                        &s_attr.field_name,
                    )
                });
                let Some(method_did) = method_did else {
                    diagnostics.push(ContractTraitDiagnostic {
                        span: trait_span,
                        message: format!(
                            "state trait \"{trait_path}\" has storage metadata for field \"{}\" but no matching trait method with that name",
                            s_attr.field_name
                        ),
                    });
                    continue;
                };
                let method_name = tcx.item_name(method_did).as_str().to_string();
                let fn_sig = tcx
                    .instantiate_and_normalize_erasing_regions(
                        trait_ref.args,
                        typing_env,
                        tcx.fn_sig(method_did),
                    )
                    .skip_binder();
                let return_ty = fn_sig.output();
                let ty::Adt(adt_def, gen_args) = return_ty.kind() else {
                    diagnostics.push(ContractTraitDiagnostic {
                        span: trait_span,
                        message: format!(
                            "state trait \"{trait_path}\" field \"{}\" method \"{method_name}\" must return a supported storage handle ADT, but its return type is not an ADT",
                            s_attr.field_name,
                        ),
                    });
                    continue;
                };
                let adt_path = crate::lower::canonical_def_path(tcx, adt_def.did());
                if !expected_adt_suffixes
                    .iter()
                    .any(|suffix| adt_path.ends_with(suffix))
                {
                    diagnostics.push(ContractTraitDiagnostic {
                        span: trait_span,
                        message: format!(
                            "state trait \"{trait_path}\" field \"{}\" method \"{method_name}\" has unsupported storage handle return type \"{adt_path}\" for storage kind \"{}\"",
                            s_attr.field_name, s_attr.kind,
                        ),
                    });
                    continue;
                }
                if gen_args.types().count() < required_type_args {
                    diagnostics.push(ContractTraitDiagnostic {
                        span: trait_span,
                        message: format!(
                            "state trait \"{trait_path}\" field \"{}\" method \"{method_name}\" returns storage handle \"{adt_path}\" with too few type arguments for storage kind \"{}\"",
                            s_attr.field_name, s_attr.kind,
                        ),
                    });
                    continue;
                }
                storage_entries.push(TraitStorageEntry {
                    trait_def_id: trait_did,
                    trait_path: trait_path.clone(),
                    trait_ref,
                    storage: s_attr,
                    getter_def_id: method_did,
                    field_ty: return_ty,
                });
            }
        }

        let has_create = method_entries.iter().any(|entry| {
            matches!(entry.attr.create_mode.as_str(), "require" | "allow")
        });
        let resolve_dispatch = |dispatch_did: DefId, method_name: &str, diagnostics: &mut Vec<ContractTraitDiagnostic>| {
            match Instance::try_resolve(tcx, typing_env, dispatch_did, trait_ref.args) {
                Ok(Some(instance)) => Some(instance),
                Ok(None) | Err(_) => {
                    diagnostics.push(ContractTraitDiagnostic {
                        span: tcx.def_span(trait_did),
                        message: format!(
                            "failed to resolve `{method_name}` for contract trait `{trait_path}` on contract `{contract_path}`"
                        ),
                    });
                    None
                }
            }
        };
        let mut dispatch_instance = None;
        let mut dispatch_unchecked_instance = None;
        if !method_entries.is_empty() {
            match dispatch_def_id {
                Some(dispatch_did) => {
                    dispatch_instance = resolve_dispatch(
                        dispatch_did,
                        "__puya_contract_trait_dispatch",
                        &mut diagnostics,
                    );
                }
                None => diagnostics.push(ContractTraitDiagnostic {
                    span: tcx.def_span(trait_did),
                    message: format!(
                        "contract trait `{trait_path}` declares ABI methods but is missing hidden dispatch method `__puya_contract_trait_dispatch`"
                    ),
                }),
            }
            if let Some(dispatch_unchecked_did) = dispatch_unchecked_def_id {
                dispatch_unchecked_instance = resolve_dispatch(
                    dispatch_unchecked_did,
                    "__puya_contract_trait_dispatch_unchecked",
                    &mut diagnostics,
                );
            }
        }

        record.storage = storage_entries;
        record.methods = method_entries;
        record.dispatch_def_id = dispatch_def_id;
        record.dispatch_instance = dispatch_instance;
        record.dispatch_unchecked_def_id = dispatch_unchecked_def_id;
        record.dispatch_unchecked_instance = dispatch_unchecked_instance;
        record.has_create = has_create;
    }

    ContractTraits {
        contract_def_id,
        records,
        method_traversal,
        diagnostics,
    }
}
