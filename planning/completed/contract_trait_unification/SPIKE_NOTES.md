# Backend Spike Notes — Unified Contract Traits (Plan Phase 0)

Read-only spike for `planning/completed/contract_trait_unification/PLAN.md` / ADR-0002.
No source/test files were modified; only this note was added.

Pinned compiler: `rustc +nightly-2026-12-27` (`rustc 1.103.0-nightly`), sysroot:

```text
/home/joe.guest/.rustup/toolchains/nightly-2026-12-27-aarch64-unknown-linux-gnu
```

Rustc source references below are under:

```text
<sysroot>/lib/rustlib/rustc-src/rust/compiler/
```

Line numbers in the repo are approximate because the working tree already has concurrent
Phase 0 edits (`method_order` removal / comparator work).

---

## 1. Trait impl discovery in rustc 1.103

### 1.1 `tcx.trait_impls_in_crate(LOCAL_CRATE)`

* Query definition: `rustc_middle/src/queries.rs:2477`:
  `query trait_impls_in_crate(_: CrateNum) -> &'tcx [DefId]`.
* Local provider: `rustc_middle/src/ty/trait_def.rs:444`
  (`trait_impls_in_crate_provider`):
  ```rust
  for id in tcx.hir_free_items() {
      if tcx.def_kind(id.owner_id) == (DefKind::Impl { of_trait: true }) {
          trait_impls.push(id.owner_id.to_def_id())
      }
  }
  ```
  It returns **all local trait impl blocks**, including impls in nested modules,
  macro-expanded impls (e.g. current `interface_stub_impl!`, future empty
  `impl Trait for Contract {}`), and trait impls for unrelated types. Filter by
  `impl_opt_trait_ref` + self type.

### 1.2 Determinism / source-impl order

`hir_free_items()` is `tcx.hir_crate_items(()).free_items` (`rustc_middle/src/hir/map.rs:206`).
`hir_crate_items` is built by `ItemCollector` (`map.rs:1361` onward), whose `visit_item`
pushes `self.items.push(item_id)` **before** calling `intravisit::walk_item`, and recurses
into modules in order. Thus the slice order is deterministic HIR pre-order traversal
(source declaration order within each module, with inline/file modules visited at their
declaration point). It is **not** `DefId` numeric order and not an arbitrary HashSet order.

Recommendation:
* Use `tcx.trait_impls_in_crate(LOCAL_CRATE)` directly and preserve its iteration order for
  direct impl source order; do **not** sort by `canonical_def_path` (the current
  `StorageMetaCollector::collect_state_traits` in `arc56.rs` does that today — remove it in
  the unified helper per plan).
* If exact cross-file source order is ever required, `tcx.def_span(impl_def_id)` gives a span
  (same-file `lo()` order), but HIR traversal order is deterministic and matches normal
  source/impl declaration order; sorting by file/span is unnecessary and can be fragile with
  macro expansions.
* `tcx.hir_crate_items(()).definitions()` (`ModuleItems::definitions` in
  `rustc_middle/src/hir/mod.rs:106`) yields root/free/trait/impl/foreign owners in the same
  visitor order. Existing code in `arc56.rs` uses it for local trait/struct/function scans.
  `hir_free_items()` is the simpler source for impl blocks.

### 1.3 Getting trait ref, trait DefId, self type, impl generics

Exact APIs (used already in `crates/rustc_codegen_avm/src/arc56.rs`):

```rust
let typing_env = TypingEnv::fully_monomorphized();

for &impl_def_id in tcx.trait_impls_in_crate(LOCAL_CRATE) {
    let Some(trait_ref_binder) = tcx.impl_opt_trait_ref(impl_def_id) else { continue };
    // Option<EarlyBinder<'tcx, TraitRef<'tcx>>>
    let trait_ref_raw = trait_ref_binder.skip_binder(); // ty::TraitRef<'tcx>
    let trait_did = trait_ref_raw.def_id;              // DefId of trait

    // Normalize the trait ref (args[0] = Self, then trait generic args).
    let trait_ref = tcx.normalize_erasing_regions(
        typing_env,
        ty::Unnormalized::new(trait_ref_raw),
    );

    // Impl self type (type_of(impl) is the impl's Self type as EarlyBinder).
    let self_ty = tcx.normalize_erasing_regions(
        typing_env,
        tcx.type_of(impl_def_id).instantiate_identity(),
    );
    if let ty::Adt(adt_def, _) = self_ty.kind()
        && adt_def.did() == contract_did
    {
        // impl applies to the local contract struct
    }
}
```

Relevant definitions:
* `TyCtxt::impl_opt_trait_ref` / `impl_trait_ref` / `impl_trait_id` in
  `rustc_middle/src/ty/mod.rs:2303-2325`.
* `type_of` query: `queries.rs:328` -> `EarlyBinder<'tcx, Ty<'tcx>>`. For an impl, this is
  the self type. `.instantiate_identity()` returns `Unnormalized<Ty>`.
* `normalize_erasing_regions(typing_env, value: Unnormalized<T>) -> T`
  (`rustc_middle/src/ty/normalize_erasing_regions.rs:42`). Note this compiler version takes
  `Unnormalized<T>` explicitly (`ty::Unnormalized::new(...)` / `.new_wip(...)`).
* `tcx.instantiate_and_normalize_erasing_regions(args, typing_env, value)` is at
  `normalize_erasing_regions.rs:162`; existing `arc56.rs` uses it for generic state getter
  signatures:
  ```rust
  let fn_sig = tcx
      .instantiate_and_normalize_erasing_regions(
          trait_ref.args,
          typing_env,
          tcx.fn_sig(method_did),
      )
      .skip_binder();
  ```
* `tcx.fn_sig(def_id)` returns `EarlyBinder<'tcx, Binder<'tcx, FnSig<'tcx>>>`; `.skip_binder()`
  after instantiation/normalization yields `FnSig` (`inputs()`, `output()`).

**Generic impl caveat:** `impl GenericState<u64> for Contract {}` has no impl own generics,
so `impl_opt_trait_ref(...).skip_binder().args` already contains `[Contract, u64]` and is
concrete. An impl with its own generics, e.g. `impl<T> State<T> for Contract`, leaves `Param`
in the trait ref; detect `trait_ref_raw.has_param()` / inspect
`tcx.generics_of(impl_def_id).own_params` and emit a clear diagnostic (contract impls must be
concrete/monomorphic) rather than passing unresolved params into discovery or
`Instance::try_resolve`.

### 1.4 Trait associated methods

Existing pattern in `arc56.rs` (`collect_state_trait`, `interface_methods`):

```rust
for item in tcx.associated_items(trait_did).in_definition_order() {
    if item.is_fn() {
        let method_did = item.def_id;
        let name = tcx.item_name(method_did); // Symbol; compare with as_str()
        // trait metadata aliases live on the trait method DefId
    }
}
```

* Storage metadata aliases (`__avm_storage:*`) are attached to the **trait DefId** by the
  macro; read with `attrs::storage_attrs(tcx, trait_did)`.
* ABI method aliases (`__avm_abi_method:<TraitName>:...`) are attached to each trait method
  DefId; read with `attrs::abi_method_attr(tcx, method_did)` / `default_arg_attrs` /
  `method_event_attrs` / `abi_override_attr`.
* Match canonical field names with `attrs::canonical_ident_name` (`r#type` -> `type`), as in
  `arc56.rs::trait_method_name_matches`.
* Find hidden dispatch with `tcx.item_name(item.def_id).as_str() ==
  "__avm_contract_trait_dispatch"` (or look up the trait assoc item by name; no direct
  name-to-DefId query needed). State-only traits may have no dispatch item.

### 1.5 Supertrait instantiation via `explicit_implied_clauses_of`

Exact query: `queries.rs:868`:

```rust
query explicit_implied_clauses_of(key: DefId)
    -> ty::EarlyBinder<'tcx, &'tcx [(ty::Clause<'tcx>, Span)]>
```

It includes all super-clauses implied by the trait definition (supertraits and associated
type bounds). Instantiate with the current trait's `trait_ref.args` (Self + trait generic
args) and filter positive trait clauses that are marked `__avm_contract_trait`. Existing
working pattern in `arc56.rs::collect_state_trait`:

```rust
let supertraits: Vec<ty::TraitRef<'tcx>> = tcx
    .explicit_implied_clauses_of(trait_did)
    .iter_instantiated_copied(tcx, trait_ref.args)
    .filter_map(|item| {
        let (clause, _span) = item.unzip(); // Unnormalized<(Clause, Span)>
        let clause = tcx.normalize_erasing_regions(typing_env, clause);
        match clause.kind().skip_binder() {
            ty::ClauseKind::Trait(predicate)
                if predicate.polarity == ty::ClausePolarity::Positive
                    && attrs::is_contract_trait(tcx, predicate.trait_ref.def_id) =>
            {
                Some(predicate.trait_ref) // already instantiated with Self + generic args
            }
            _ => None,
        }
    })
    .collect();
```

`EarlyBinder::iter_instantiated_copied` and `Unnormalized::unzip` are in
`rustc_type_ir/src/binder.rs` and `rustc_type_ir/src/unnormalized.rs:104`.
For extra safety, also verify the predicate's self type matches the current trait's
instantiated self (`predicate.trait_ref.self_ty() == trait_ref.self_ty()` after
normalization) so `where` clauses on generic parameters are not mistaken for supertraits.

Traverse supertraits recursively with a `HashSet<DefId>` visited set (dedup diamond and
cycle-safe, matching current `arc56.rs` state collection). Ordering decision:
* Direct roots: HIR/local impl order from `trait_impls_in_crate`.
* For method dispatch order, emit supertrait methods before derived-trait methods
  (post-order: recurse into supertraits first, then current trait), deduped by `DefId`.
* Existing `collect_state_trait` records current trait storage before recursing supertraits;
  decide/keep deterministic state order but do not reuse its canonical-path root sort.

### 1.6 Existing discovery code to replace / refactor

* `crates/rustc_codegen_avm/src/arc56.rs`:
  * `StorageMetaCollector::collect_state_traits` (~582-622): scans
    `trait_impls_in_crate`, filters `is_contract_state_trait`, self_ty == contract, then
    **sorts roots by canonical path** (remove).
  * `StorageMetaCollector::collect_state_trait` (~624-748): records storage attrs, finds
    trait methods by canonical name, instantiates `fn_sig` with `trait_ref.args`, follows
    supertraits via `explicit_implied_clauses_of`.
  * `emit_arc56_json` (~771 onward): currently separate:
    * `interface_trait_defs` from local `hir_crate_items(().definitions())` (trait declaration
      order), then adds cross-crate interface traits from `trait_impls_in_crate` (first-impl
      order);
    * `interface_methods` map trait DefId -> method attrs;
    * `implemented` scan of local trait impls for contract struct;
    * explicit contract methods filtered by `attr.contract_name == contract_name`;
    * order handling (method_order already being removed) currently emits interface trait
      declaration order rather than per-contract impl order. Unified discovery must become
      the single source for both metadata and dispatch, ordered by local impl order +
      supertrait traversal, with explicit contract methods overriding by ABI name.

---

## 2. Macro `#[interface]` dispatch / router and backend intrinsic lowering

### 2.1 What the macros currently emit

`crates/avm-macros/src/interface.rs` (`expand_interface`, ~175-496):

* Trait marker alias: `#[doc(alias = "__avm_interface")]` on trait (~470).
* Trait method aliases/marker:
  * Metadata aliases on each `#[method]` trait method:
    `__avm_abi_method:<TraitName>:<abi_name>:<readonly>:<create>:<oc_list>:<res_encoding>`,
    optional `__avm_abi_override`, `__avm_default_arg`, `__avm_method_event`.
  * Trait method with no body gets a generated default body: unit -> empty, value/never ->
    `avm_sdk::abort()`.
* Hidden method (~451-464):
  ```rust
  #[doc(hidden)]
  #[allow(unused_mut, unused_variables, dead_code)]
  fn __avm_interface_dispatch(&mut self, __avm_selector: avm_sdk::Bytes) -> bool {
      // emit_interface_abi_dispatch(&mut code, "Self", specs, indent,
      //     DispatchSelector::Var("__avm_selector"))
  }
  ```
  `emit_interface_abi_dispatch` is `crates/avm-macros/src/contract.rs:3212`. It uses
  `emit_selector_expr("Self", m)` which becomes
  `avm_sdk::intrinsics::arc4_method_selector(Self::<rust_name>)` (backend resolves the
  function item type argument at compile time via `intrinsics.rs:1458` +
  `arc56::compute_method_selector`). It groups methods by allowed OnCompletion, emits
  `if __avm_selector == sel { ... }`, create-mode guards (`return false` on mismatch), OC
  asserts, then invokes `self.<rust_name>(decoded_args)` via `emit_abi_method_body`.
* Constant (~465):
  `const __AVM_INTERFACE_HAS_CREATE: bool = <has_create>;` where `has_create` is true if any
  **declared** method in this interface has `create = require`/`allow` (note: currently only
  direct methods of this trait, not separately expanded supertrait interfaces).

`crates/avm-macros/src/contract.rs` (`expand_contract_impl`, `generate_interface_router`,
`generate_router`):

* `#[contract(interfaces = [A, B], method_order = ...)]` on `impl Contract` currently:
  * emits explicit methods' `impl Contract { pub fn __avm_dispatch_explicit(&mut self) ->
    bool }` using `emit_interface_abi_dispatch(..., contract_name, explicit_refs, ...)`
    (lines ~3530-3555), and
  * emits `pub fn __avm_dispatch_router(&mut self) -> bool` (lines ~3556-3617):
    ```rust
    // bare num_app_args()==0 handling, using:
    //   interface_create_expr = [ "<Contract as Iface>::__AVM_INTERFACE_HAS_CREATE", ... ].join(" || ")
    //   if !({interface_create_expr}) { return (on_completion==NoOp) & (app_id==0); }
    //   return false;
    if self.__avm_dispatch_explicit() { return true; }
    let __avm_iface_sel = avm_sdk::tx::app_arg(0);
    for iface in interfaces {
        if <Contract as iface>::__avm_interface_dispatch(self, __avm_iface_sel) {
            return true;
        }
    }
    false
    ```
  * `__avm_abi_router` (custom approval path) delegates to `__avm_dispatch_router()`;
    standard `__avm_contract_approval` calls router and returns `1`/aborts.
* Non-interface path (`generate_router` without `interfaces`) instead uses
  `emit_router_body` / `emit_grouped_abi_dispatch`; explicit methods abort on selector miss
  and `emit_grouped_abi_dispatch` does not return bool. This shape difference matters for
  bytecode preservation (see §2.6).
* `#[method]` option parsing is duplicated:
  * `interface.rs::parse_method_attrs` (~25) and
  * inline branch in `contract.rs::expand_contract_impl` (~2281-2465).
  Both should be unified/parameterized by metadata owner name (`trait_name` vs
  `display_contract_name`).

### 2.2 New hidden SDK intrinsic call sites

Target macro output (per ADR/PLAN):

```rust
// in contract impl router (no interfaces list):
let __avm_sel = avm_sdk::tx::app_arg(0);
if avm_sdk::intrinsics::__avm_contract_traits_dispatch::<Contract>(self, __avm_sel) {
    return true;
}
// create-mode branch:
if !avm_sdk::intrinsics::__avm_contract_traits_have_create::<Contract>() { ... }
```

The proc macro cannot see sibling `impl Trait for Contract` blocks, so the router must emit
these calls without knowing whether any contract traits exist; backend discovery resolves
them at crate lowering. Keep `__avm_dispatch_explicit`/`__avm_dispatch_router` shape from
`generate_interface_router` and replace the per-interface loop + `__AVM_INTERFACE_HAS_CREATE`
expression with the two intrinsic calls. Explicit `#[method]` overrides remain dispatched
first in `__avm_dispatch_explicit`.

### 2.3 Backend intrinsic recognition & call entry

`crates/rustc_codegen_avm/src/puya_backend/lower.rs`:

* `lower_call` (~3951): computes
  `func_ty = self.subst_ty(func.ty(self.body, self.tcx))`, destructures
  `ty::FnDef(callee_def_id, callee_args)`, and **before** `Instance::try_resolve`:
  ```rust
  if let Some(intrinsic_name) = attrs::intrinsic_name(self.tcx, callee_def_id) {
      return self.lower_intrinsic_call(
          &intrinsic_name,
          callee_args.skip_binder(),
          args,
          destination,
          target,
          span,
          loc,
      );
  }
  ```
  `attrs::intrinsic_name` (`crates/rustc_codegen_avm/src/attrs.rs:25`) reads
  `#[doc(alias = "__avm_intrinsic:<name>")]`; it works for generic intrinsic stubs because it
  inspects the callee `DefId`, not an `Instance`.
* `lower_intrinsic_call` signature (~3631):
  ```rust
  fn lower_intrinsic_call(
      &mut self,
      name: &str,
      callee_args: ty::GenericArgs<'tcx>,
      args: &[rustc_span::Spanned<Operand<'tcx>>],
      destination: &Place<'tcx>,
      target: &Option<MirBlock>,
      span: Span,
      loc: Option<SourceLocation>,
  ) -> LowerResult<()>
  ```
  Current arg loop calls `super::intrinsics::intrinsic_skips_arg(...)` for each arg, skips
  `is_rustc_zst(arg_ty) && !is_byte_slice_ref(arg_ty)`, calls `self.lower_operand(...)`, and
  skips any argument yielding empty values. Non-ZST multi-slot args error with
  `"intrinsic argument occupies multiple AVM slots"` unless `allow_multi_slot_args`
  (`arc4_encode_bridge` only).
* `collect_callees` (~4499) and `validate_body` (`validate.rs`) use the same
  `attrs::intrinsic_name` check to skip intrinsic stubs, so a call to a hidden intrinsic is
  not automatically added to the subroutine call graph. The dispatch target instances must
  be seeded/pre-enqueued explicitly (see §3).

### 2.4 Lowering `__avm_contract_traits_have_create`

Implement in `lower_intrinsic_call` (or `intrinsics::lower_intrinsic` if discovery data is
passed in, but simpler in `lower_intrinsic_call` which has `self.tcx` and call context):

* `callee_args.types().next()` / `callee_args.type_at(0)` gives `T` (concrete contract shell
  type after `subst_ty`; normalize via `TypingEnv::fully_monomorphized()` +
  `tcx.normalize_erasing_regions(..., ty::Unnormalized::new_wip(ty))` as existing generic
  bridge intrinsics do). Use its ADT `DefId` to find the local contract shell.
* Run shared trait discovery for that contract; `true` iff any discovered trait ABI method
  (including supertraits) has `AbiMethodAttr.create_mode` `"require"` or `"allow"` (current
  interface `has_create` semantics: `CreateMode::Require | CreateMode::Allow`). State-only
  traits / no traits -> `false`.
* Return a bool constant:
  `IrNode` with `IrNodeKind::UInt64Constant { value: 0/1, ir_type: bool_type(), teal_alias: None }`
  (`builder::bool_constant(bool, loc)` creates this). The normal `lower_intrinsic_call`
  postlude writes it to `destination` and jumps to `target`; pipeline's
  `prune_constant_branches` will fold the surrounding `if !(...)`.
* If discovery itself produced errors (e.g. non-ZST shell), emit diagnostics on `span`/
  struct span and fail lowering cleanly rather than ICE.

### 2.5 Lowering `__avm_contract_traits_dispatch`

This intrinsic needs **control flow**, not a single `IrNode`, so handle it directly in
`lower_intrinsic_call` (special-case before the normal node postlude) or a dedicated helper
called from there. Do not try to express the chain with the single-return
`intrinsics::lower_intrinsic` API.

Inputs/values:
* `args[0]` is `&mut T` (receiver; `This`/self). For a ZST contract shell, operand lowering
  yields no values (see §4), and `resolve_place` for a ZST `&mut Contract` local returns
  `ResolvedPlace::Zst` / empty. Prefer adding
  `"__avm_contract_traits_dispatch"` to `intrinsic_skips_arg` for `arg_idx == 0`, or handle
  the receiver explicitly and never require it as a slot. Also enforce ZST shell before
  lowering (otherwise multi-slot/unforwardable).
* `args[1]` is `selector: Bytes` (from macro `avm_sdk::tx::app_arg(0)`). Lower with
  `lower_operand` (or existing arg loop) to one `Value` of `bytes_type()`. It is an opaque
  `Bytes` slot (`AvmLayout::ScalarBytes`), so single slot; pass that `Value` to every
  dispatch invocation.
* `destination` is the bool result place (`ResolvedPlace::Slots` with one
  `bool_type()` slot; resolve with `self.resolve_place(destination, span)`).
* `target: &Option<MirBlock>` is the MIR continuation block (usually `Some(bb)`); if `None`
  (diverging call shape) follow `emit_fail` like normal.

Dispatch target list:
* Resolve each trait's `__avm_contract_trait_dispatch` associated item to a concrete
  `Instance`:
  ```rust
  let method_def_id = /* trait assoc fn DefId */;
  let inst = ty::Instance::try_resolve(
      tcx,
      TypingEnv::fully_monomorphized(),
      method_def_id,
      trait_ref.args, // [Self=Contract, trait generic args...]; dispatch method itself has no own generics
  )? // Result<Option<Instance>, ErrorGuaranteed>
  ```
  Do this in shared discovery / pre-enqueue (§3) and store `(Instance, trait_path)` in
  deterministic order (supertraits before derived current trait; dedup by trait `DefId`).
  `Instance::try_resolve` (`rustc_middle/src/ty/instance.rs:595`) resolves trait items via
  `rustc_ty_utils/src/instance.rs::resolve_associated_item`: it selects the concrete impl
  (override if present, otherwise trait default item) using
  `typing_env = TypingEnv::fully_monomorphized()` and returns an `Instance` whose MIR body is
  available via `tcx.instance_mir(instance.def)`. Note `tcx.instance_mir` takes
  `InstanceKind` (ignores args); `FunctionLowerer::new` instantiates local types with
  `instance.instantiate_mir_and_normalize_erasing_regions(...)`.
* Look up the subroutine id in `self.label_map` (`HashMap<Instance, String>`) or pass a
  precomputed `&[(Instance, String)]` slice in `FunctionLowerer`; missing label is an
  internal/diagnostic error (should be pre-enqueued, §3).
* Empty dispatch list (no contract traits, or all state-only): write bool `false` to
  `destination` in current block and `emit_goto(target)`; no calls/blocks.

Emission shape (mirrors old macro `if <Contract as Trait>::dispatch(self, sel) { return
true; } ... false`):
1. Current block: for each dispatch instance in order, emit:
   * `let call_value = self.fb.emit_invoke_subroutine(
       target_id,
       /*parameters_count=*/ 1,        // selector only; ZST &mut self consumes 0 slots
       /*returns_count=*/ 1,
       vec![bool_type()],
       vec![selector_value.clone()],
       loc.clone(),
     )?;`
   * `emit_invoke_subroutine` (`builder.rs:634`) returns a `Value` node; when
     `returns_count > 0` it does **not** append the node itself. Allocate a fresh bool
     register (`self.fb.allocator.fresh("dispatch_ret", bool_type(), loc.clone())`) and
     `self.fb.emit_assignment(vec![reg.clone()], call_value, loc.clone())`; condition is
     `Value::register_at(&reg, loc.clone())`.
   * Create a `true` terminal block and a `next` block using `self.fb.create_block(...)`
     (fresh IDs after MIR IDs; `create_block` auto-increments `next_block_id`, no collision
     with MIR block IDs created in `FunctionLowerer::new`).
   * `self.fb.emit_conditional_branch(cond, true_block_id, next_block_id, loc.clone())?;`
     (`append_terminator` auto-adds predecessor edges via `add_predecessor`).
   * Switch to `true_block_id`, write `bool_constant(true, loc.clone())` into `destination`
     using `self.write_resolved(&dest, vec![...], span, loc.clone())` (or if dest slots 0
     skip), then `self.emit_goto(target_bb, span, loc)` (if `target` is `None` use
     `emit_fail` semantics). Switch to `next_block_id` and continue with next trait.
   * After last trait, in the final `next` block write `bool_constant(false)` to
     `destination`, then `emit_goto(target_bb)`.
   * Return `Ok(())` directly from the special branch so the ordinary
     `lower_intrinsic_call` postlude does not overwrite/append another goto.
2. Note on bool IR values:
   * `bool_type()` = `IrType::bool_()` (`builder.rs:52`), `bool_constant` uses an
     `UInt64Constant` with `ir_type: bool_type()` and value `0`/`1` (`builder.rs:203`).
   * `layout_slot_types` maps `bool` locals/returns to `vec![bool_type()]`
     (`lower.rs:667`); `FunctionLowerer::new` gives bool return a bool slot, and
     `lower_terminator::Return` emits `read_slot` of that type. `InvokeSubroutine` return
     types `vec![bool_type()]` therefore match the dispatch method's `-> bool` return.
   * `ConditionalBranch` consumes a bool-typed `Value`; existing `SwitchInt` bool lowering
     uses `emit_conditional_branch` directly (`lower.rs:4150`-ish).
   * `write_slot` creates a fresh SSA register per block and records `self.defs[(block,
     var)]`; when the continuation block later reads the same destination local,
     `read_var_from` builds a phi over predecessors. All synthetic blocks are in
     `fb.blocks` and are sealed by `finish()`/`seal_all_blocks()`; `sort_blocks_rpo` orders
     them after lowering. No manual `add_predecessor` is needed when terminators are emitted
     through `append_terminator`/builder helpers (it wires predecessors automatically).

### 2.6 Router shape / bytecode preservation risk

Today `generate_router` has two distinct shapes:
* with `interfaces`: bool-returning `__avm_dispatch_explicit` + `__avm_dispatch_router`
  fallback chain;
* without `interfaces`: optimized `emit_router_body` + `emit_grouped_abi_dispatch`
  (single-method asserts selector and aborts on miss; no bool-returning explicit helper).

Because the proc macro cannot see sibling trait impls, every `#[contract] impl` after
removing `interfaces = [...]` must contain the trait-dispatch hook. Options:
1. Recommended per plan/ADR: always emit the bool-returning `__avm_dispatch_explicit` +
   `__avm_dispatch_router` shape and call hidden intrinsics; backend folds dispatch to
   `false` / `have_create` to constant when there are no traits. Expect TEAL deltas for
   previously no-interface contracts (baseline/diff required); interface-using contracts
   should stay close because old chain was per-interface dispatch calls.
2. Alternatively keep the old non-interface optimized shape behind a backend-visible switch
   is not possible because macro cannot know traits exist; do not try to detect sibling
   impls in the proc macro.
Keep `emit_interface_abi_dispatch`/`emit_grouped_abi_dispatch` grouped-on-completion logic
and selector emission unchanged for each trait's own generated dispatch method; backend
just chains calls to them. Compare fixture/parity TEAL against baseline and document deltas.

---

## 3. Entry selection, MIR validation, pre-enqueue & instance resolution

### 3.1 Current flow

`crates/rustc_codegen_avm/src/puya_backend/lower.rs`:

* `discover_entries` (~134): loops `tcx.hir_body_owners()`, keeps
  `DefKind::Fn | DefKind::AssocFn` with
  `!tcx.generics_of(def_id).own_requires_monomorphization()`, classifies entry by
  `codegen_fn_attrs.symbol_name` (`__avm_approval`/`approval`, `__avm_clear`/`clear`,
  `__avm_logicsig`/`logicsig`) or crate-root function names (`approval`/`clear`/`logicsig`),
  creates `Instance::mono(tcx, def_id)`.
* `compile_avm_crate_puya` (~4769): picks at most one entry per kind (last wins); logicsig
  compiles alone and returns; approval and clear compile separately via `compile_entry`;
  ARC-56 emitted after successful lowering if no errors. There is no explicit contract
  DefId passed into lowering today; `find_scratch_slots_spec` (~4543) scans local
  definitions via `attrs::contract_scratch_slots` for a struct with contract attrs, and
  `arc56::emit_arc56_json` independently scans definitions for `attrs::contract_name`.
* `compile_entry` (~4726) calls `lower_program_for_entry(tcx, entry, entry_label, kind)`,
  catches `Err(LowerError)` as `tcx.dcx().span_err(err.span, err.message)`.
* `lower_program_for_entry` (~4553):
  1. `let body = tcx.instance_mir(entry.def);`
  2. Initializes `label_map: HashMap<Instance, String>`, `short_names`, `order: Vec<Instance>`,
     `queue: VecDeque<Instance>` with `entry` labeled `"main"` / `entry_label`.
  3. BFS loop `while let Some(instance) = queue.pop_front()`:
     * `let instance_body = tcx.instance_mir(instance.def);`
     * `find_panic_blocks(...)`; `validate_body(tcx, instance, instance_body,
       &panic_blocks)` **before** callee traversal; invalidation returns `Ok(None)` (validator
       already emitted diagnostics).
     * `order.push(instance)`
     * `for (callee, item_name) in collect_callees(tcx, instance, instance_body)`:
       if not in `label_map`, assign `sanitize_label(&item_name, next_sub_id)`, insert
       maps, `queue.push_back(callee)`.
  4. Builds `ProgramBuilder` (avm_version, autosalt, scratch slots), then loops `order`,
     calls `FunctionLowerer::new(...)` + `.lower()`; `is_main = instance == entry`; sets
     main or adds subroutine. Checks `tcx.dcx().has_errors()`.
  5. `program_builder.build()`.
* `collect_callees` (~4499): iterates non-panic basic block `TerminatorKind::Call`s,
  substitutes `func.ty`, skips panicking/fmt calls and any `attrs::intrinsic_name` callee,
  resolves via `Instance::try_resolve(tcx, TypingEnv::fully_monomorphized(),
  callee_def_id, callee_args.skip_binder())`; pushes `(callee_instance,
  tcx.item_name(callee_def_id).to_string())`.
* `validate_body` (`crates/rustc_codegen_avm/src/validate.rs`) already skips intrinsic calls
  for allocation checks and validates types/calls/refs/dynamic dispatch before lowering.

### 3.2 Where/how to pre-enqueue discovered dispatch instances

In `lower_program_for_entry`, before the BFS loop (or immediately after queueing entry, only
when `kind == PuyaEntryKind::Approval`; clear/logicsig should not pull in approval dispatch):

1. Find local contract struct DefId: scan `tcx.hir_crate_items(()).definitions()` for
   `DefKind::Struct` with `attrs::contract_name(tcx, def_id).is_some()` (same pattern as
   `arc56.rs`; consider factoring a `find_local_contract_struct` helper). If multiple
   contracts in one crate, match current behavior/emit diagnostic; ordinary contract crates
   have one.
2. Validate shell layout (see §4): check `tcx.type_of(contract_did).instantiate_identity()`
   normalized -> `crate::layout::is_rustc_zst(tcx, ty)` (or `compute_layout == Zst`); if
   not, emit clear diagnostic at struct/call span and fail (`Ok(None)`/LowerError).
3. Run shared `collect_contract_traits(tcx, contract_did)` (same helper used by ARC-56 and
   `have_create`/dispatch intrinsics). It returns:
   * direct trait refs in local impl/HIR order;
   * recursive state storage/getter metadata + ABI method metadata (instantiated);
   * ordered method-bearing trait dispatch items: `TraitDispatch { trait_def_id, trait_ref,
     dispatch_def_id, dispatch_instance, methods, has_create }`.
   The helper should dedup supertraits by `DefId`, guard cycles, and order derived dispatch
   after its supertraits.
4. For each dispatch trait with a dispatch method, resolve
   `dispatch_instance = Instance::try_resolve(tcx, TypingEnv::fully_monomorphized(),
   dispatch_def_id, trait_ref.args)?`; if `Err`/`None`/`Ok(None)`, emit a clear diagnostic
   (include trait path + contract path; use `tcx.def_span(trait_did)` or impl span) and stop.
5. Enqueue each `dispatch_instance` exactly like entry callees:
   * if already in `label_map`, reuse existing label (avoid duplicate subroutines).
   * else `id = sanitize_label(&tcx.item_name(dispatch_def_id).to_string(), next_sub_id)`,
     insert `label_map`/`short_names`, `queue.push_back(dispatch_instance)`.
   Assign labels deterministically in trait dispatch order. Keeping dispatch instances in
   the initial queue means the BFS will:
   * `validate_body` their MIR bodies before lowering;
   * `collect_callees` from their bodies, discovering trait method overrides/defaults,
     state getters, helpers, and transitively reachable contract methods;
   * lower each into its own Puya `Subroutine` (so router's
     `InvokeSubroutine` target exists and `ProgramBuilder::build` target check passes).
6. Make dispatch instances available to `FunctionLowerer` for `lower_intrinsic_call`: either
   pass `&[(Instance, String)]` (or map contract DefId -> dispatch list) into
   `FunctionLowerer::new`, or have `lower_intrinsic_call` call the shared discovery helper
   and look up each instance in `self.label_map` (which was populated in step 5). Passing the
   precomputed list avoids duplicate discovery and guarantees label lookup consistency.
   Need pass through `FunctionLowerer` field; `label_map` already borrowed for `new` lifetime,
   so adding a slice/field with same `'a` is straightforward.

Also consider validating dispatch method signature/instance shape in discovery (e.g. dispatch
method present iff trait has `#[method]` metadata; ensure no duplicate trait DefIds in roots
with conflicting args; state-only trait no dispatch skip; unresolved generic args -> error).

### 3.3 Instance resolution / generic state instantiations

* Free/static method instance: `Instance::mono(tcx, def_id)` only when no type/const generics
  (it panics on type/const params; lifetimes erased) — used for entries and concrete
  non-generic helpers. For trait associated items use
  `Instance::try_resolve(tcx, typing_env, trait_method_def_id, trait_ref.args)` (or
  `Instance::expect_resolve(..., span)`); `typing_env = TypingEnv::fully_monomorphized()`.
  In generic function bodies, `collect_callees`/`lower_call` construct callee `GenericArgs`
  after `subst_ty` and resolve; `Instance::try_resolve` returns `Ok(None)` for ambiguous
  polymorphic cases (not expected in fully monomorphized contract code).
* Generic state trait getter example from `trait_contract_state_generic.rs`:
  `#[contract] trait GenericState<T> { fn g(&self) -> GlobalState<T>; }` +
  `impl GenericState<u64> for TraitStateGeneric {}`.
  Direct impl discovery yields `trait_ref.args = [TraitStateGeneric, u64]`; instantiated
  getter sig:
  ```rust
  let fn_sig = tcx.instantiate_and_normalize_erasing_regions(
      trait_ref.args, TypingEnv::fully_monomorphized(), tcx.fn_sig(getter_def_id)
  ).skip_binder();
  let ret_ty = fn_sig.output(); // GlobalState<u64, __AvmKey_GenericState_g>
  ```
  Existing `StorageMetaCollector::collect_state_trait` uses exactly this to derive
  `AVMUint64` vs `AVMString` etc. The same instantiation works for `AppId` (`BoxRef` etc.)
  variance. For method metadata, also instantiate `tcx.fn_sig(method_did)` with trait args
  when constructing ARC-56 arg/return types (currently `method_meta_from_def` uses
  `instantiate_identity`; non-generic method traits are unaffected, but doing it via trait
  args is future-proof and required if generic state trait methods are ever added).
* `FunctionLowerer::subst_ty` (`lower.rs:947`) uses
  `self.instance.instantiate_mir_and_normalize_erasing_regions(self.tcx, self.typing_env,
  EarlyBinder::bind(self.tcx, ty))`; `typing_env = TypingEnv::fully_monomorphized()` is set
  in `FunctionLowerer::new`. `collect_callees` uses the same substitution for callee
  function types. Thus dispatch default bodies using `Self`/trait methods lower against the
  concrete contract type automatically.
* Because hidden intrinsic calls have `inline(never)` stubs and backend skips them in
  `collect_callees`, dispatch bodies are reachable only if pre-enqueued as above. Do not
  rely on MIR call graph traversal to discover them through the intrinsic.

---

## 4. Contract shell `self` lowering & non-ZST survey

### 4.1 How `self`/shell values are represented

`crates/rustc_codegen_avm/src/layout.rs` (`compute_layout`, ~252):

* Rustc ZSTs (`()`, `PhantomData`, unit/empty struct, struct whose fields are all ZST) ->
  `AvmLayout::Zst`, 0 slots.
* `&T` / `&mut T`:
  ```rust
  ty::Ref(_, inner, Mut) => {
      let inner_layout = compute_layout(tcx, inner)?;
      if inner_layout.is_zst() { Ok(AvmLayout::Zst) }
      else { Ok(AvmLayout::MutRef { inner: Box::new(inner_layout) }) }
  }
  ```
  Shared refs similarly `SharedRef` / `Zst`. Byte-slice refs (`&[u8]`, `&str`,
  `&[u8; N]`) are `ScalarBytes`.
* A contract macro struct with `#[state]` handle fields: `expand_state_struct` injects
  `__AvmKey_<Contract>_<field>` ZST key marker into `GlobalState<T, Marker>`, maps, boxes,
  etc.; SDK handles store `key: Marker` (ZST) + `PhantomData<T>` (ZST). Thus every current
  contract shell is `AvmLayout::Zst`.
* `FunctionLowerer::new` (~960): computes layouts for all locals; for args, if
  `layout.is_zst()` stores `LocalStorage::Zst` and does not allocate parameter slots; return
  slots likewise none. `&mut self` in contract methods (shell ZST) therefore consumes zero
  AVM parameter slots and `lower_call` skips ZST arg layouts (`if arg_layout.is_zst() {
  continue; }`), while ZST methods still execute state ops via compile-time key markers.
* `is_rustc_zst(tcx, ty)` uses `tcx.layout_of(TypingEnv::fully_monomorphized().as_query_input(ty))`
  (`layout.rs:200`). Important nuance: `is_rustc_zst(&mut Contract)` is **false** (Rust
  layout of a reference is pointer-sized), even though `compute_layout(&mut Contract)` is
  `Zst` because `compute_layout` checks `ty::Ref` and sees pointee ZST. In
  `lower_intrinsic_call`, the skip condition uses `is_rustc_zst(arg_ty)`, so `&mut Contract`
  is not skipped by that check; instead `lower_operand` on the receiver produces empty
  `Vec<Value>` (because `ResolvedPlace::Zst`/`read_resolved` yields empty) and the arg loop
  skips it via `if values.is_empty() { continue; }`. For the new dispatch intrinsic, either
  rely on that or explicitly make `intrinsic_skips_arg` return true for arg 0; do not pass
  the receiver into `InvokeSubroutine` (dispatch method has 0-slot self, so its own
  `parameters` list contains only the selector).
* Non-ZST shell behavior: `&mut self` layout becomes `MutRef` with inner slots; normal
  `lower_call` handles `&mut` copy-in/copy-out by appending writeback slots to the call
  return and writing them after the call (`lower.rs:3951-4080`), and `mut_ref_params` in
  `FunctionLowerer::new` adds their slots to subroutine returns. A synthesized
  `InvokeSubroutine` for trait dispatch returning `bool` only has 1 return; it does not
  carry `&mut self` writebacks. Supporting non-ZST shell would require adding self slots to
  args/returns and writeback handling analogous to `lower_call`, plus handling multi-slot
  args in `lower_intrinsic_call`. Simplest and safe decision: reject non-ZST shell.

### 4.2 Inventory of existing contract shells

Scanned all `#[...contract...]`-annotated struct definitions across `tests/fixtures/`,
`tests/puya_parity/`, `crates/`, `examples/` (including macro aliases; ignoring `target/`):

* 327 contract struct definitions found (plus contract impl blocks); all are unit/empty
  (`struct X;`, `struct X {}`) or named-field structs.
* 783 fields total in named contract structs: 594 explicitly `#[state]`, 189 handle fields
  without an explicit `#[state]` attribute (still recognized by macro handle head and
  rewritten to ZST key markers; `#[state]` is only for key/type overrides).
* Every named field's type head is a supported storage handle (`GlobalState`, `GlobalMap`,
  `LocalState`, `LocalMap`, `StateBox`, `AvmBox`, `Box`, `BoxRef`, `BoxMap`, `BoxVec`),
  except one validation fixture test string:
  `crates/cargo-avm/tests/validation_errors.rs::rejects_flatten_on_contract_field_with_migration_hint`
  has `#[contract] struct BadFlattenField { #[flatten] base: LegacyBase, #[state] own:
  GlobalState<u64> }`, which the macro rejects for `#[flatten]` before backend.
* No contract struct had explicit custom key extra type arguments (all handle arg counts
  match the expected 0/1/2-arg shapes), so no `RuntimeKey`/custom-key field exists in
  contract shells. `RuntimeKey` appears only in a method return type in
  `tests/puya_parity/reti/validator_registry/src/lib.rs` (`StateBox<ValidatorInfo,
  RuntimeKey>`), not as a struct field.
* No tuple contract structs found.
* Unit/empty structs and all rewritten handle structs are ZST; therefore enforcing ZST shell
  is safe for the whole existing corpus.

Recommendation:
* Add `is_rustc_zst(tcx, contract_ty)` (or `compute_layout == Zst`) validation in the shared
  contract trait discovery/entry lowering, with a clear diagnostic on the contract struct
  span (e.g. "contract shell ... must be zero-sized; use storage-handle fields / state
  traits") and a regression fixture with a plain data field and/or explicit non-ZST custom
  key type. Also consider macro-side rejection of fields whose head is not a recognized
  storage handle so the error points at the field, but backend check is authoritative after
  macro rewrite and catches custom key types/aliases.
* Document in ADR/notes that non-ZST shell support would require explicit `&mut self`
  copy-in/copy-out slot forwarding through synthesized dispatch and is out of scope.

---

## 5. Existing macro files/functions to reuse or merge

### 5.1 `crates/avm-macros/src/contract.rs`

* Entry/dispatch:
  * `expand_contract` (~869): currently only struct/impl; add `trait` arm calling new unified
    `expand_contract_trait`. Must skip attrs/vis like current code does.
  * `expand_contract_struct` (~1333), `expand_state_struct` (~1702): keep shell metadata,
    direct `#[state]` field rewriting, ZST markers, `__avm_init`; maybe add validation for
    unsupported field kinds.
* State-trait path (fold into unified trait):
  * `expand_contract_state` (~1359), `expand_contract_state_trait` (~1435-1700):
    strict `&self`, no params/body, handle classification, marker ZST defs, metadata aliases,
    getter rewrite to `#[inline(always)]` returning `Handle::from_key`/`new`; preserve
    generic header/visibility/helper methods.
  * helpers to reuse unchanged: `parse_state_attr_options` (~927), `find_trait_fn_keyword`
    (~1401), `storage_type_head` (~973), `classify_storage_type` (~986),
    `inject_zst_key_param` (~1003), `escape_attr_string` (~1052),
    `escape_storage_key_metadata` (~1056), `zst_key_def` (~1060),
    `storage_metadata_aliases` (~1078), `rewrite_storage_handle_type` (~1108),
    `parse_outer_attr`/`parse_attr_items`/`parse_attr_kv`/`split_top_level_commas`.
* Interface/method path (fold into unified trait):
  * `crates/avm-macros/src/interface.rs::parse_method_attrs` (~25): method option parsing
    and metadata alias emission; move/extract to shared module (or make pub(crate) helper)
    and reuse from both trait expansion and `expand_contract_impl` (avoid duplicated parse
    loop at contract.rs ~2281-2465).
  * `interface.rs::expand_interface` (~175-496): trait validation, body parsing, stubs,
    marker alias `__avm_interface`, dispatch generation, `__AVM_INTERFACE_HAS_CREATE`.
    Reuse its header/generic/supertrait/where parser logic but relax generics for state-only
    traits (see plan/ADR) and reject `#[bare]`/`#[init]`/required plain helper.
  * `contract.rs::emit_interface_abi_dispatch` (~3212) plus grouped dispatch helpers:
    `emit_single_method_route_inner` (~2886), `emit_bucket_dispatch` (~2918),
    `emit_oc_group_dispatch` (~2991), `emit_special_oc_group_route` (~3119),
    `emit_grouped_abi_dispatch` (~3155), `emit_bool_dispatch_group` (~3280),
    `emit_bool_abi_router_dispatch` (~3318); support:
    `emit_single_create_check_return_false` (~2841), `emit_single_create_check_assert`
    (~2857), `emit_oc_assert` (~2828), `emit_never_return` (~2873),
    `emit_oc_condition_with_expr` (~2576), `group_abi_methods_by_oc` (~2810),
    `is_default_noop_oc` (~2806), `emit_abi_method_body` (~2626), `emit_selector_expr`
    (~2773), `emit_selector_comment` (~2784), `DispatchSelector` (~2790-ish).
    Rename/parameterize only the generated trait hidden method name
    (`__avm_interface_dispatch` -> `__avm_contract_trait_dispatch`) and metadata owner
    (`__avm_contract_trait`); trait dispatch default uses `"Self"` as contract_name for
    selector resolution (same as interface dispatch).
* Router generation:
  * `expand_contract_impl` (~2093): remove `interfaces`/`method_order` parsing (currently
    `method_order` removal in progress; add removed-option diagnostics for both); keep
    explicit methods, bare, init, custom `approval_program` parsing, contract clients.
  * `generate_interface_router` (~3503): reuse its
    `__avm_dispatch_explicit`/`__avm_dispatch_router`/`__avm_abi_router` structure; replace
    interface loop with `__avm_contract_traits_dispatch::<Contract>(self, sel)` and replace
    `interface_create_expr` with `__avm_contract_traits_have_create::<Contract>()`. Remove
    `method_order` metadata emission.
  * `generate_router` (~3694): route to new unified router shape; remove
    `__avm_contract_method_order` alias.
* Intrinsic macro: `expand_intrinsic` (~3799) unchanged (`#[inline(never)]` +
  doc alias). Keep parsing/string literal behaviour.

### 5.2 `crates/avm-macros/src/interface.rs` details

* Header checks: rejects `unsafe`/`auto`; rejects generic trait (`<` before supertrait
  colon) and `where` clauses; allows `trait Foo: State<T>` (angle brackets after colon) and
  records `has_supertraits` when a top-level `:` appears.
* Body parser walks attrs then function items; no `#[method]` attr preserves items
  unchanged, but rejects bodyless non-method functions (`must be annotated with #[method]`);
  `#[method]` requires `&self`/`&mut self` receiver; default body optional (generates
  no-op/abort stub); emits metadata aliases; collects `AbiMethodSpec`; computes `has_create`.
* Emits `__avm_interface_dispatch` and `__AVM_INTERFACE_HAS_CREATE`; emits marker
  `#[doc(alias = "__avm_interface")]` before trait tokens; appends client module if
  `!has_supertraits`.
* `expand_interface_stub_impl` (~498) to delete.

### 5.3 `crates/avm-macros/src/abi_client.rs` supertrait marker logic

Current code:
* `Target` (~17):
  * `Interface { trait_name }` selector expression:
    `avm_sdk::arc4::method_selector(<__AvmClientMarker as super::{trait_name}>::{rust_name})`
  * `Contract`: `avm_sdk::arc4::method_selector(Self::{rust_name})`
* `generate_interface_client` (~36-66) generates:
  ```rust
  {vis_prefix}mod __avm_client_<Trait> {
      use super::*;
      struct __AvmClientMarker;
      impl super::<Trait> for __AvmClientMarker {}
      // generated pub fn <method>(...) -> TypedAbiCall<...>
  }
  ```
* **Skip rule is in `interface.rs` (~483-491), not `abi_client.rs`:**
  ```rust
  // The stateless generated client marker `__AvmClientMarker` cannot satisfy arbitrary
  // supertraits (e.g. `AkitaBaseState`), so only emit the companion typed call client
  // for plain traits without supertraits.
  if !has_supertraits {
      generate_interface_client(&trait_name, &vis_prefix, &specs)...
  }
  ```
  `abi_client.rs` itself always emits `impl super::{trait_name} for __AvmClientMarker {}`;
  if the trait has a supertrait not implemented for the marker, compilation would fail,
  hence the skip. For unified traits, update this:
  * Emit empty marker impls for direct supertraits when all their methods are defaultable
    (state getter defaults + interface default methods count as defaultable); recursively
    include supertraits' marker impls; if any supertrait has required non-default items or
    generic supertrait args that cannot be satisfied by the stateless marker, either keep
    skip-with-reason or emit a clear compile-time diagnostic per plan ("extend marker impl
    generation ... or retain skip rule only if a supertrait cannot be satisfied; cover both
    with tests").
  * Selector expression path will need to reference `<__AvmClientMarker as super::Trait>::
    method` still; marker must implement all supertraits required by Rust.
  * `generate_contract_clients` (~69) unchanged for explicit contract methods.

### 5.4 `crates/avm-macros/src/lib.rs` / `crates/avm-sdk/src/lib.rs`

* Remove/reject proc macros `contract_state`, `interface`, `interface_stub_impl` exports
  and rustdoc; `contract` doc should describe trait support.
* `avm-sdk/src/lib.rs` re-exports `contract_state`, `interface`, `interface_stub_impl`
  currently in `pub use avm_macros::{...}` (~19-24) — remove after migration; keep
  `contract`, `method`, `bare`, `init`, etc.

---

## 6. SDK intrinsic declaration conventions & generic stubs

### 6.1 Existing convention (`crates/avm-sdk/src/intrinsics.rs`)

Every stub is a `pub fn` in `pub mod intrinsics`, annotated with macro and unreachable body:

```rust
#[avm_macros::intrinsic("assert")]
pub fn assert(_cond: bool) { unreachable!() }
```

`#[avm_macros::intrinsic("name")]` expands (`contract.rs::expand_intrinsic` ~3799) to:

```rust
#[inline(never)]
#[doc(alias = "__avm_intrinsic:name")]
<original item>
```

and `attrs::intrinsic_name(tcx, def_id)` (`attrs.rs:25`) scans doc aliases for prefix
`__avm_intrinsic:`. The backend intercepts calls by the **callee DefId's alias**, not by
signature, in:
* `lower_call` (`lower.rs:3951`) — before `Instance::try_resolve`;
* `collect_callees` (`lower.rs:4499`) — skips intrinsics;
* `validate.rs` — skips allocation-call check for intrinsics.
`#[inline(never)]` prevents MIR inlining so the generic stub body is never lowered as real
MIR (bodies are `unreachable!()`).

Generic intrinsics already exist and work through MIR `FnDef(def_id, GenericArgs)`:
* `pack_to_bytes<T>(T) -> Bytes`, `unpack_from_bytes<T>(Bytes) -> T`,
  `bytes_as_fixed<const N: usize>`, `fixed_as_bytes<const N: usize>`,
  `arc4_encode_bridge<T>`, `arc4_decode_bridge<T>`, `box_read_bridge<T>`, array bridges
  `arc4_array_*_bridge<A>`, `template_var_{u64,bytes}_typed<T>`,
  `template_var_raw_*_typed<T>`, `arc4_method_selector<F>(F) -> Bytes`.
* Backend `lower_intrinsic` receives `callee_args: ty::GenericArgs<'tcx>` (already
  `skip_binder()`-ed in `lower_call`) and extracts concrete type args via
  `callee_args.types().next()` / `callee_args.type_at(0)`, normalizing with
  `tcx.normalize_erasing_regions(TypingEnv::fully_monomorphized(),
  ty::Unnormalized::new_wip(ty))` (see `"arc4_encode_bridge"` in
  `puya_backend/intrinsics.rs:733`). That supports generic stubs with `T: ?Sized` too: the
  MIR call still carries `FnDef(stub_def_id, args)` where `args.type_at(0)` is the instantiated
  `T` (e.g. `Contract`), and the backend sees the stub DefId alias.

### 6.2 Recommended hidden stubs

Add to `crates/avm-sdk/src/intrinsics.rs` (or a `#[doc(hidden)] pub mod` re-exported through
`avm_sdk::intrinsics`; module already public so direct path works):

```rust
#[doc(hidden)]
#[avm_macros::intrinsic("__avm_contract_traits_dispatch")]
pub fn __avm_contract_traits_dispatch<T: ?Sized>(
    _this: &mut T,
    _selector: Bytes,
) -> bool {
    unreachable!()
}

#[doc(hidden)]
#[avm_macros::intrinsic("__avm_contract_traits_have_create")]
pub fn __avm_contract_traits_have_create<T: ?Sized>() -> bool {
    unreachable!()
}
```

(`Bytes` already imported at top of `intrinsics.rs`.) Macro can call
`avm_sdk::intrinsics::__avm_contract_traits_dispatch::<Contract>(self, sel)` and
`avm_sdk::intrinsics::__avm_contract_traits_have_create::<Contract>()`; the `T: ?Sized` bound
accepts `Contract` and gives backend a type arg. Add names to `intrinsic_name`-handled
backend paths:
* `lower_intrinsic_call` special branches (see §2.4/2.5);
* `intrinsic_skips_arg`: return `true` for `"__avm_contract_traits_dispatch"` at
  `arg_idx == 0` (receiver ZST) if using the shared arg loop; otherwise handle args manually;
* no need for `is_diverging_intrinsic`; both return values;
* `validate.rs` / `collect_callees` already skip by alias; no new recognition logic needed
  there.

Note: hidden intrinsic stubs are ordinary Rust functions with `#[inline(never)]`, so generic
instantiation and rustc MIR type checking work; `T: ?Sized` avoids unnecessary `Sized` bound
and lets macro use `&mut Contract` naturally. If macro calls the stub from generic trait
default context rather than concrete impl, backend should reject unresolved `Param` T with a
clear diagnostic/fallback; generated calls should normally be in `impl Contract` (concrete).

---

## 7. Suggested implementation order for backend spike

1. Extract `attrs::is_contract_trait` (doc alias `__avm_contract_trait`) and a shared
   `contract_traits.rs` helper returning ordered roots/supertraits + instantiated method
   metadata + dispatch instances; reuse in `arc56.rs` (replace `collect_state_traits` and
   interface discovery) and lowering. Remove canonical-path sorting of roots.
2. Add hidden SDK stubs + `intrinsic_skips_arg` entries.
3. Add shell-ZST validation + local contract struct finder; implement `have_create` constant
   lowering and dispatch chain lowering in `FunctionLowerer`; pre-enqueue dispatch instances
   in `lower_program_for_entry` before BFS (approval only), validate them through the existing
   BFS loop.
4. Wire macro `#[contract] trait` (combining state + interface code) and change
   `#[contract] impl` router to emit hidden intrinsics; test on two-trait fixture and compare
   TEAL shape/bytecode against baseline (`trait_contract_state.rs` / interface contracts).
5. Verify compile-fail diagnostics (removed macros/options, generic method trait, non-ZST
   shell, bad dispatch resolution) and add non-ZST shell regression fixture.

