# ADR-0002: Unify `contract_state` + `interface` into `#[avm_sdk::contract]` Traits

- **Status:** Accepted
- **Date:** 2026-12-30
- **Supersedes:** the automatic-discovery deferral in
  [`0001-defer-interface-impl.md`](0001-defer-interface-impl.md)
- **Related:**
  - [`../completed/contract_trait_unification/PLAN.md`](../completed/contract_trait_unification/PLAN.md)
  - [`../completed/trait_state_rollout/PLAN.md`](../completed/trait_state_rollout/PLAN.md)
  - [`../completed/inheritance_ergonomics/PLAN.md`](../completed/inheritance_ergonomics/PLAN.md)

## Context

The ecosystem currently has two overlapping trait mechanisms:

- `#[avm_sdk::contract_state]` on traits: `#[state(...)] fn getter(&self) -> Handle;`
  declarations become `#[inline(always)]` default storage getters with generated ZST
  `StorageKey` markers and storage metadata aliases; activated with
  `impl StateTrait for Contract {}`.
- `#[avm_sdk::interface]` on traits: `#[method(...)]` declarations/defaults become ARC-4 ABI
  methods plus a hidden `__avm_interface_dispatch` and `__AVM_INTERFACE_HAS_CREATE`; their
  typed C2C client is generated as `__avm_client_<Trait>`. Contracts must repeat the trait in
  `#[avm_sdk::contract(interfaces = [Trait, ...])]` on the inherent `impl`, and
  `interface_stub_impl!(Trait for Contract);` supplies default-only impls.

This split caused several problems:

1. Stateful base behavior and ABI methods cannot live in one composable trait; contracts must
   combine state traits, interface traits, and explicit `interfaces = [...]` lists.
2. The proc macro cannot see sibling `impl Trait for Contract` blocks, so the explicit
   `interfaces = [...]` list is a second source of truth. A local interface impl omitted from
   the list can appear in ARC-56 metadata without being routed at runtime.
3. `method_order` exists only to force macro-generated method ordering to mirror reference
   artifacts, even though ARC-56 method array order is not semantically significant.
4. The two marker/storage/dispatch paths duplicate validation, metadata aliasing, client
   generation, and backend discovery logic.

The proc-macro/backend boundary is the reason ADR-0001 deferred automatic discovery. The
backend already has access to `tcx`, local trait impls, trait metadata doc aliases, and full
MIR for lowering, so moving dispatch discovery to the backend is feasible and lets trait
composition be a single mechanism.

## Decision

### 1. One trait attribute: `#[avm_sdk::contract]`

`#[avm_sdk::contract]` applies to **traits** as well as concrete contract structs and inherent
impls. A contract trait may contain:

- **`#[state(...)] fn getter(&self) -> Handle;`** — storage getter declaration. The macro
  validates `&self`, no parameters/body, and supported storage handles; generates a `pub` ZST
  `StorageKey` marker (`__AvmKey_<Trait>_<field>`), storage metadata aliases, and rewrites the
  getter to an `#[inline(always)]` default method returning `Handle::from_key(marker)` /
  `new(...)`. Storage getters do not become ABI methods, typed-client entries, or dispatch
  entries.
- **`#[method(...)] fn ...`** — ABI method using the same options/metadata/selector rules as
  existing contract/interface methods. A declaration without a body receives the existing
  default stub (unit return: no-op; value/never return: `abort()`). Included in trait client
  and trait dispatch.
- **Plain `fn helper(...) { ... }`** — non-ABI default helper callable from trait defaults and
  overrides; no metadata, client, or dispatch entry. Required (bodyless) non-`#[method]`
  helpers are rejected with an actionable diagnostic.
- **Supertraits** — allowed and recursively collected by the backend (state + methods), deduped
  by trait `DefId` with cycle protection (diamond-safe). State collection and method collection
  traverse deterministically and dedupe by `DefId`.
- **Raw identifiers, docs, visibility** — preserve existing raw-identifier canonicalization
  (`r#type` -> `type` in keys/fields/ABI names), docs, and visibility behavior.

Rejected in a contract trait with actionable diagnostics:

- `#[bare]` and `#[init]` (kept on the concrete contract `impl`).
- `#[state]` and `#[method]` on the same item, malformed state/method signatures, and
  required non-method helper functions.
- Generic method-bearing traits in the initial implementation (clear diagnostic); generic
  **state-only** traits (`trait State<T>` with `impl State<u64> for Contract {}`) remain
  preserved and instantiate getter types normally. Method-bearing generic traits may be added
  later once typed-client/ARC-56 instantiation is designed.

The macro emits a single trait marker alias `__avm_contract_trait` (replacing
`__avm_interface` and `__avm_contract_state`) and, for traits with ABI methods, a hidden
`__avm_contract_trait_dispatch(&mut self, selector: Bytes) -> bool`. State-only traits may
omit dispatch. The macro emits no `interfaces = [...]` list or order metadata.

### 2. Concrete contract shell and implementations

- `#[avm_sdk::contract(...)]` remains on the concrete contract **struct** (shell metadata
  `name`, `key_type`, `state_totals`, `avm_version`, `autosalt`, direct `#[state]` fields,
  generated `__avm_init()`) and on the inherent **impl** (explicit contract methods, router,
  init, approval overrides).
- Implementations are ordinary Rust:
  - `impl Trait for Contract {}` for all-default traits (replaces `interface_stub_impl!`).
  - `impl Trait for Contract { fn ... }` to override individual default methods.
  - Explicit inherent `#[method]` items on `#[avm_sdk::contract] impl Contract` remain the
    highest-precedence contract-only methods/overrides, matching current runtime and metadata
    precedence.
- `interfaces = [...]` and `method_order` (all values) are removed from `#[contract]` impl
  parsing. Supplying either produces an actionable migration diagnostic. No `trait_order` or
  other user-facing ordering option is added.
- The contract impl expands hidden SDK intrinsics resolved by the backend:
  - `__avm_contract_traits_dispatch::<Contract>(self, selector) -> bool`
  - `__avm_contract_traits_have_create::<Contract>() -> bool`

### 3. Backend trait-impl discovery and metadata

The backend (`crates/rustc_codegen_avm`) performs shared discovery for both ARC-56 and
lowering:

- Scan local trait impls for the local contract struct; select traits marked by
  `__avm_contract_trait` via cross-crate doc aliases.
- Order direct implemented traits deterministically by local impl/item source order; collect
  supertraits with a deterministic DFS (base/supertrait methods before derived-trait methods,
  dedup by `DefId`, cycle-safe). This internal order is only for deterministic codegen/output,
  not a parity requirement.
- Instantiate state getters and method metadata with impl trait-ref generic arguments so
  generic state-only traits keep concrete value types (`u64`, `AppId`, `BoxRef`, etc.).
- Merge trait storage with direct contract fields and preserve existing duplicate
  key/prefix/field-name diagnostics, `state_totals` override semantics, explicit method
  override by ABI name, event scoping, and struct filtering.
- Track per-trait method create modes (`Allow` / `Require`) for the `has_create` intrinsic.
  Empty trait lists yield constant `false`; state-only traits contribute no dispatch entry.
- Keep explicit contract method metadata scoped/filtered by contract name; trait method
  metadata remains owned by the trait. Pre-enqueue discovered trait dispatch instances in the
  call-graph traversal so their MIR bodies, overrides, helper calls, and state getter lowering
  are validated and emitted.

### 4. Runtime dispatch lowering and `has_create`

In `FunctionLowerer`:

- `__avm_contract_traits_have_create::<Contract>()` lowers to a compile-time const computed
  from discovered trait method create modes, folded into the router condition.
- `__avm_contract_traits_dispatch::<Contract>(self, selector)` lowers to a sequential chain
  over discovered traits (in deterministic internal order): invoke each trait's instantiated
  `__avm_contract_trait_dispatch` with the selector; if it returns true, jump to the
  dispatch-true result; otherwise continue; after all traits return false. This mirrors the
  previous macro-generated `if <Contract as Trait>::dispatch(self, sel) { return true; }`
  chain closely enough to keep approval bytecode essentially unchanged. When the discovered
  dispatch list is empty, the intrinsic folds to constant `false` without lowering the
  selector operand.
- The macro emits the previous inline non-interface router shape (inline explicit-method
  dispatch in `__avm_contract_approval` / `__avm_abi_router`) with the hidden intrinsic as
  the selector-miss fallback and default bare-create guard; this keeps no-trait contract
  TEAL equivalent to the baseline (instruction sequence unchanged, label/slot numbering may
  shift from the folded fallback blocks).
- Dispatch/validation failures (unresolvable instance, bad generic args) produce clear
  compiler diagnostics with spans.

### 5. Non-ZST contract shell policy

Contract dispatch synthesizes calls through `self` while storage getters are stateless ZST
handle values derived from key markers. A survey of existing fixtures and parity contracts
found that every `#[contract]` shell is either unit/empty or contains only storage-handle
fields (whose default forms the macro rewrites to ZST key-marker parameters), and no existing
contract uses non-storage fields or explicit non-ZST custom key arguments.

**Decision:** enforce zero-sized contract shells. A contract shell with any non-ZST field
(after macro expansion/rewriting, including arbitrary data fields or explicit non-ZST custom
handle key types) is rejected by the backend with a clear diagnostic, plus a regression
fixture. If a future contract genuinely requires non-ZST shell state, that is a new design
that must add explicit slot forwarding for synthesized trait dispatch and be documented in a
follow-up ADR.

### 6. Method ordering and ARC-56 comparison

- Remove `method_order` support, the `__avm_contract_method_order` metadata alias, and backend
  `explicit_first`/interface-first ARC-56 branching.
- Emit methods in a deterministic internal order (direct contract-trait methods in discovered
  impl order, then explicit contract-only methods; explicit overrides replace the matching
  trait method object) purely for stable output.
- Make `tests/puya_parity/arc56_compare.py` compare the `methods` array as a name-keyed
  collection of complete method objects:
  - match methods by ABI `name`, independent of array order;
  - require exact recursive equality of each method object, with argument/return order and
    struct field order still strict (ABI-significant);
  - report missing/extra methods and field-level diffs by method name, never by
    `methods[order]`;
  - support distinct same-name ABI overloads by comparing them as an order-insensitive
    multiset of complete method objects (matching baseline Akita contracts such as
    `newRaffle`/`newPrizeBoxRaffle` overloads); report overload count mismatches and
    identical/colliding duplicate method objects in either JSON document as errors instead of
    silently overwriting entries.
- Update Rust tests to compare method maps/objects or member presence instead of array order.

### 7. Typed clients

- Generate `__avm_client_<Trait>` for non-generic contract traits with `#[method]` items
  (same selector/arg/packing/resource/fee/txn semantics as current interface clients).
- Traits without supertraits keep a local `__AvmClientMarker` impl; method-bearing traits
  with supertraits resolve selectors via `<dyn Trait as Trait>::method` so transitive
  defaultable supertrait chains need no marker impls (traits with supertraits must remain
  object-safe, which the macro validates/diagnoses). Cover both forms with tests.
- Continue generating inherent `Contract::__avm_call_*` clients for explicit contract
  methods.

### 8. Remove legacy mechanisms

Delete `#[contract_state]`, `#[interface]`, and `interface_stub_impl!` from `avm-macros`
and SDK re-exports. Shared parsing helpers move into common macro modules. After migration,
`#[contract]` on traits is the only contract-state/interface trait mechanism.

## Consequences

### Positive

- One composable trait model for storage getters, ABI methods, and helpers with supertrait
  composition and automatic backend discovery; no duplicated trait lists or metadata/runtime
  mismatch from omitted `interfaces = [...]` entries.
- No user-facing ordering knobs or order-sensitive ARC-56 comparison; deterministic output
  order is an implementation detail.
- Removes `contract_state`/`interface` split, `interface_stub_impl!`, and `method_order`
  maintenance burden; ARC-56 and dispatch share one discovery source.
- Keeps bytecode shape close to the existing macro router by lowering the same sequential
  dispatch chain and create flag in the backend.

### Negative / Risks

- Touches the proc-macro/backend boundary: backend must discover trait impls robustly across
  crates, supertrait diamonds, generics, and overrides, and pre-enqueue dispatch instances in
  call-graph lowering.
- All existing fixtures, tests, parity contracts, and active docs require a mechanical
  migration (`#[contract_state]`/`#[interface]` -> `#[contract]`, remove `interfaces`/
  `method_order`, replace `interface_stub_impl!` with empty impls).
- Generic method-bearing contract traits are not supported initially; users needing generic
  generic ABI methods must wait or use non-generic wrappers.
- Any missed ARC-56/dispatch divergence could change selectors/router behavior; mitigated by
  baseline artifact hashes, semantic comparator, TEAL binary diffs, and algod verification on
  representative contracts.
- Non-ZST shell rejection is a behavior change for unsupported shell layouts; no existing
  contract was found to rely on it.

### Neutral

- ARC-56 `methods` array order can change between compilers/versions; downstream consumers
  must not rely on array order, matching the semantic model adopted here.
- Internal dispatch/emission order depends on impl/declaration order, but parity does not.

## Alternatives Considered

1. **Introduce `#[interface_impl]` while keeping `#[interface]` and `#[contract_state]`
   separate.** Rejected: solves only registration friction, leaves two trait mechanisms and
   the `interfaces = [...]` duplication; superseded by unified `#[contract]` traits.
2. **Keep `interfaces = [...]` and add traits to it.** Rejected: preserves the second source
   of truth and macro/backend visibility split; backend discovery removes the list entirely.
3. **Move the entire approval router generation into the backend.** Not adopted now: larger
   rewrite of ABI arg decoding/return logging/routing semantics than needed; this ADR only
   lowers the trait dispatch call chain and `has_create` while keeping macro-generated router
   structure.
4. **Keep `method_order` or add `trait_order`.** Rejected: order is not semantically
   significant in ARC-56 method collections and adds parity-only complexity; order-insensitive
   complete-object comparison is strictly better and removes knobs.
5. **Allow non-ZST contract shells and forward slots through synthesized dispatch.**
   Rejected initially: no existing contracts need it, and it complicates dispatch lowering;
   can be added later with explicit forwarding tests if required.
6. **Make public trait methods ABI by default.** Rejected: trait helper defaults must remain
   non-ABI and `#[method]` stays explicit for metadata/options and validation clarity.
7. **Support generic method-bearing traits immediately.** Rejected initially to bound scope:
   typed clients/ARC-56 method instantiation for generic traits needs separate design; generic
   state-only traits remain supported.

## Migration Rules

1. Replace `#[avm_sdk::contract_state]` and `#[avm_sdk::interface]` on traits with
   `#[avm_sdk::contract]`.
2. Replace `interface_stub_impl!(Trait for Contract);` with `impl Trait for Contract {}`.
3. Remove `interfaces = [...]` and `method_order = "..."` from `#[avm_sdk::contract]` impl
   blocks. Trait impl source order remains deterministic for internal dispatch/emission; no
   `trait_order` exists.
4. Convert generic state traits and stateful interface supertraits to unified `#[contract]`
   traits; keep state getter declarations (the macro still generates default bodies).
5. Update compile-fail tests to cover removed attributes/options (`interfaces`,
   `method_order`, old macros) and new diagnostics: malformed state/method in trait,
   `#[bare]`/`#[init]` in trait, required non-method helper, generic method-bearing trait,
   duplicate storage across direct + trait fields, non-ZST shell field.
6. Keep/add focused fixtures covering trait-only state, method-only, combined state+methods+
   helper defaults, explicit overrides (trait impl and inherent `#[method]`), multiple traits/
   supertraits/diamonds, cross-crate trait definition + local impl, generic state-only trait
   variance, create modes/custom approval, and the state-trait vs direct-field equivalence
   pair (ARC-56/TEAL byte-identical after migration).
7. Update active docs (`AGENTS.md` in Phase 3, macro rustdoc, parity porting docs, fixture
   comments) after code migration; historical completed plans and ADR-0001 remain historical.
8. Run the full verification gates after migration: offline build, clippy, `cargo test`,
   `puya_parity`, `compare.py`, baseline artifact/bytecode comparison, and algod
   `verify_teal.sh` on representative changed contracts (gates, guild, factory, xgov mock,
   unified fixture).
