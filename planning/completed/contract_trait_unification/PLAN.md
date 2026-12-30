# Unify `contract_state` + `interface` into `#[avm_sdk::contract]` Traits

## 1. Decision & Target Model

**Decision (2026-12-30):** unify `#[avm_sdk::contract_state]` and `#[avm_sdk::interface]`
into `#[avm_sdk::contract]` on **traits**. A contract trait may declare storage getters
(`#[state]`) and/or ABI methods (`#[method]`), plus ordinary helper defaults. A concrete
Rust struct implements one or more contract traits and the compiler discovers the implemented
traits automatically; no `interfaces = [...]` list is required. `#[contract]` remains on the
concrete contract **struct** and inherent **impl** as the shell/assembly point.

After migration, delete `#[contract_state]`, `#[interface]`, and `interface_stub_impl!`;
plain `impl Trait for Struct {}` supplies default-only trait implementations, and normal
`impl Trait for Struct { ... }` overrides individual default methods.

**Ordering decision:** remove `method_order` (and do not add `trait_order` or any other method
ordering knob). ARC-56 `methods` array order is not semantically significant: compare method
objects by ABI name independent of array order, while still requiring exact equality of each
method object (including argument/return order, selectors/actions/types). The current
`method_order` support, metadata alias, and order-sensitive assertions are removed in Phase 0,
before the unified-trait migration.

This supersedes the automatic-discovery deferral in
[`../../adrs/0001-defer-interface-impl.md`](../../adrs/0001-defer-interface-impl.md); add a
follow-up ADR recording backend trait-impl discovery + runtime dispatch lowering.

### 1.1 Target source shape

```rust
#[avm_sdk::contract]
pub trait RewardsContract: BaseContract {
    #[state(key = "disbursement_id")]
    fn disbursement_id(&self) -> GlobalState<u64>;

    #[state(key_prefix = "u")]
    fn user_allocations(&self) -> BoxMap<UserAllocationKey, u64>;

    #[state(key = "version")]
    fn version(&self) -> GlobalState<String>;

    #[method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) { /* default body */ }

    #[method]
    fn claim(&mut self, id: u64) { /* default body or default stub */ }

    fn next_id(&self) -> u64 { /* non-ABI helper default */ }
}

#[avm_sdk::contract(name = "Rewards", state_totals(global_uints = 2))]
pub struct Rewards;

impl BaseContract for Rewards {}
impl RewardsContract for Rewards {}

#[avm_sdk::contract(name = "Rewards")]
impl Rewards {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.version().set(String::from_str("1"));
    }

    // Optional explicit contract-only ABI method or override.
    #[avm_sdk::method]
    pub fn extra(&self) -> u64 { 7 }
}
```

Shell/method metadata stays on the concrete shell:

- `#[contract(name = "...", key_type = "...", state_totals(...), avm_version = ..., autosalt = ...)]`
  on the struct remains responsible for shell metadata and generated `__avm_init()`.
- Direct `#[state]` fields on the contract struct remain supported and merge with trait state.
- `#[method]` / `#[bare]` / `#[init]` / `approval_program()` on the shell impl remain the
  explicit contract surface and entrypoint overrides.
- Remove `method_order` (all values) and `interfaces = [...]` from `#[contract]` impl;
  reject removed options with actionable migration diagnostics. Do not add `trait_order`.
  Emit methods in a deterministic internal order (direct contract-trait methods in discovered
  impl order, then explicit contract-only methods; explicit overrides replace the matching
  trait method object) purely for stable output, not as a parity requirement.

### 1.2 Trait item semantics

| Trait item | Meaning |
|---|---|
| `#[state(...)] fn getter(&self) -> Handle;` | Storage getter. Macro validates `&self`, no params/body, supported storage handle; emits `pub` ZST `StorageKey` marker (`__AvmKey_<Trait>_<field>`), storage metadata aliases, and rewrites getter into `#[inline(always)]` default method returning `Handle::from_key(marker)`/`new(...)`. No ABI method/client/dispatch entry. |
| `#[method(...)] fn abi(&self or &mut self, ...) [-> Ret] { ... }` or declaration | ABI method metadata using the same options as current contract/interface methods; declaration with no body gets the current default stub (unit => no-op, value/never => `abort()`). Included in trait client and trait dispatch. |
| Plain `fn helper(&self/&mut self, ...) [-> Ret] { ... }` | Non-ABI default helper; callable from defaults and overrides; no metadata/client/dispatch entry. |
| Plain required `fn helper(...);` | Reject with actionable diagnostic (helpers must have default bodies; use `#[method]` or `#[state]` for declarations). |
| `#[bare]` / `#[init]` in trait | Reject with actionable diagnostic (keep on concrete contract impl). |
| Supertraits | Allowed; contract traits may extend state/call-method/helper contract traits. Backend recursively collects state + methods, dedup by trait `DefId` (diamond-safe, cycle-safe). |
| Generics | Preserve generic **state-only** contract traits (`trait State<T>` / `impl State<u64> for Contract {}`). Initially reject `#[method]` in generic traits with a clear diagnostic (typed clients/ARC-56 trait method instantiation is currently non-generic), unless implementation turns out cheap. |
| Raw identifiers, docs, visibility | Preserve existing raw-id canonicalization (`r#type` -> `type` key/field), docs, and visibility behavior. |

### 1.3 Concrete trait implementation & discovery

- `impl Trait for Contract {}` is a complete default-only implementation.
- Overrides are ordinary Rust trait impl methods; explicit inherent `#[method]` methods on
  `#[contract] impl Contract` remain highest-precedence explicit contract methods/overrides,
  matching current override precedence and runtime dispatch precedence.
- A contract may implement multiple contract traits and state traits; Rust enforces supertrait
  impl obligations. Backend discovery collects all implemented `#[contract]` traits for the
  local contract struct plus their marked supertraits.
- **Deterministic discovery order:** direct implemented traits are discovered in impl item
  source/HIR order; supertraits are traversed deterministically (state collection DFS; method
  collection emits base/supertrait methods before derived-trait methods and dedups by `DefId`).
  This order is used only for deterministic codegen/dispatch iteration; ARC-56 consumers and
  the comparison harness ignore method array order. No user-facing ordering option is
  provided. Duplicate/conflicting ABI method names or selectors across traits/shell methods
  still produce deterministic override or diagnostic behavior per §2.2.
- Typed call clients: generate `__avm_client_<Trait>` for non-generic contract traits with
  `#[method]` items. Extend marker impl generation to satisfy direct supertraits with empty
  impls when all their methods are defaultable, or retain the current skip-with-reason rule
  only if a supertrait cannot be satisfied; cover both with tests. Contract inherent
  `Contract::__avm_call_*` clients continue to cover explicit contract methods.

Non-goals:

- No Python MRO/linearization or dynamic dispatch; no user-facing method ordering option and
  no order-sensitive ARC-56 method comparison.
- No redesign of `#[bare]`, `#[init]`, custom `approval_program()` semantics.
- No new ABI/state metadata semantics; all ARC-56 output and runtime behavior must remain
  semantically identical for existing parity contracts.
- No generic method-bearing contract traits in the first pass (state-only generics preserved).

---

## 2. Architecture

### 2.1 Macro layer (`crates/avm-macros`)

1. Extend `expand_contract` to dispatch on item kind: struct (existing shell expansion + state
   fields), inherent impl (existing explicit methods/router/init/clients), and trait (new
   unified `expand_contract_trait`).
2. Fold the current `expand_contract_state_trait` state-getter handling and the
   `expand_interface` method/dispatch/client handling into the trait path:
   - Parse trait header/supertraits/generics/visibility; preserve docs/attrs.
   - Walk items in declaration order:
     * `#[state]`: reuse strict state getter rewrite, marker ZSTs, `__avm_storage:*` metadata
       aliases, raw-id canonicalization, key/value-type overrides.
     * `#[method]`: reuse interface method option parsing/validation, emit
       `__avm_abi_method:<TraitName>:...` metadata aliases (trait-owned, no fixed contract
       name), default stubs for declarations, collect specs.
     * `#[bare]`/`#[init]`: compile error recommending shell impl.
     * unannotated fn: keep default body as helper; reject required non-method helper.
   - Reject `#[state]` + `#[method]` on same item and malformed state/method signatures with
     existing/new diagnostics.
   - No `method_order` option or trait-order metadata is accepted/emitted.
   - Emit hidden trait dispatch method (renamed `__avm_contract_trait_dispatch(&mut self,
     selector: Bytes) -> bool`) using existing grouped dispatch emitter for traits with ABI
     methods. State-only traits may omit dispatch; keep a hidden marker/a const only if useful
     to clients/backend.
   - Emit a single trait marker alias `__avm_contract_trait` (replacing `__avm_interface` and
     `__avm_contract_state`).
   - Preserve/generate typed client module for method-bearing non-generic traits; updated
     supertrait marker impl handling as above.
3. Update `#[contract]` impl expansion:
   - Remove `interfaces` and `method_order` parsing (reject removed options with migration
     guides); do not add `trait_order`.
   - Replace listed-interface dispatch and `__AVM_INTERFACE_HAS_CREATE` OR expression with
     hidden SDK intrinsics resolved by the backend:
     * `__avm_contract_traits_dispatch::<Contract>(self, selector) -> bool`
     * `__avm_contract_traits_have_create::<Contract>() -> bool`
   - Keep explicit `__avm_dispatch_explicit`, bare/default-create handling, init/clear/custom
     approval paths, and explicit contract client generation.
4. Delete `#[contract_state]` and `#[interface]` proc macros and `interface_stub_impl!` from
   `avm-macros` and re-exports in `crates/avm-sdk/src/lib.rs`; move any shared parsing helpers
   into common macro modules; update macro rustdoc.

### 2.2 Backend metadata & trait discovery (`crates/rustc_codegen_avm`)

1. `attrs.rs`: replace `is_interface_trait` + `is_contract_state_trait` with
   `is_contract_trait` reading `__avm_contract_trait` via doc aliases (works cross-crate).
   Keep `contract_name`, `contract_state_totals`, state metadata alias parsing, and method
   alias parsers.
2. Add a shared contract-trait collection helper (e.g. `contract_traits.rs` or module under
   `attrs`/`arc56`) used by both `arc56.rs` and lowering:
   - Input: contract struct `DefId` + typing env.
   - Scan local trait impls for the contract ADT; select traits marked `is_contract_trait`;
     order direct impls deterministically by impl item/HIR order.
   - Recursively collect supertraits (cycle guard, `DefId` dedup, diamond-safe) and
     instantiate getter/method signatures with the impl trait-ref generic args.
   - Separate/track state getters and ABI method metadata in deterministic order; expose
     dispatch method `DefId`/`Instance` and `has_create` (`Require|Allow` present) per trait.
   - Apply duplicate state key/prefix/field-name diagnostics across direct shell fields +
     all trait/supertrait storage as today.
3. `arc56.rs`:
   - Remove separate interface-method discovery and state-trait discovery paths; use unified
     collection for both state and method metadata.
   - Keep explicit contract methods overriding trait methods by ABI name (replacing the
     trait method object), contract `state_totals` overrides, event scoping, and struct
     filtering. No `method_order` behavior or `__avm_contract_method_order` alias remains.
   - Trait method metadata owner remains the trait name; contract filtering for explicit
     methods stays by contract name. Add diagnostics for duplicate/unresolved method names
     consistent with current behavior.
   - Contract shell direct fields continue to collect first (or according to current merge
     order), then trait storage; schema/key/map output unchanged semantically.
4. Cross-crate tests: trait defined in one crate implemented for local contract must be
   discovered and routed/metadata-emitted; generic state trait impls instantiate value types;
   marker aliases survive rmeta round-trip.
5. ARC-56 comparison (`tests/puya_parity/arc56_compare.py`): methods are compared as
   name-keyed complete objects independent of the `methods` array order. Missing, extra, or
   duplicate method names are diagnostics; method argument/return ordering and struct field
   ordering remain strict because they are ABI-significant. All other fields retain current
   semantic comparison rules.

### 2.3 Backend runtime dispatch lowering (`crates/rustc_codegen_avm/src/puya_backend`)

The proc macro cannot see sibling trait impls, so runtime dispatch is resolved during crate
lowering:

1. Add hidden intrinsic stubs in `avm-sdk` (`#[doc(hidden)]`):
   - `__avm_contract_traits_dispatch<T: ?Sized>(this: &mut T, selector: Bytes) -> bool`
   - `__avm_contract_traits_have_create<T: ?Sized>() -> bool`
   (Marked `#[intrinsic("...")]`; excluded from normal call-graph callee collection like other
   intrinsics.)
2. In `lower_program_for_entry` / entry compilation:
   - Identify the local contract shell (`attrs::contract_name`), run unified trait discovery,
     resolve each trait's instantiated dispatch method (`<Contract as Trait>::
     __avm_contract_trait_dispatch`), and enqueue those instances in the call-graph BFS before
     lowering so their MIR bodies and reachable contract methods are validated/lowered.
   - Validate monomorphization/generic args and produce clear diagnostics if a trait method
     dispatch instance cannot be resolved.
3. In `FunctionLowerer::lower_intrinsic_call` (or a dedicated lowering branch):
   - `__avm_contract_traits_have_create`: produce a `bool`/uint64 constant computed from
     discovered trait method create modes (folded into router condition).
   - `__avm_contract_traits_dispatch`: lower selector operand and emit the sequential
     dispatch chain directly in the router function:
     for each discovered trait in order, `InvokeSubroutine` its dispatch instance with the
     selector; if true branch to result-true, otherwise continue; after all traits return
     false. Write the bool destination and goto the original target block.
   - Empty trait list => constant false; state-only traits have no dispatch entry.
   - Keep generated shape close to the previous macro-generated chain
     (`if <Contract as Trait>::dispatch(self, sel) { return true; }` repeated) so approval
     bytecode stays essentially unchanged.
   - Contract shells are normally zero-sized (storage handles use ZST key markers); either
     forward non-ZST shell slots if already representable or add an explicit diagnostic/check
     requiring shell fields to be zero-sized storage handles, with a regression fixture.
4. Because dispatch method bodies are ordinary trait default methods with MIR, existing
   generic monomorphization/callee traversal (`collect_callees`) handles method calls,
   helper calls, and state getter lowering. Ensure `collect_callees` still discovers callees
   reached from injected dispatch instances and validates their bodies.

---

## 3. Migration & Test Inventory

Current repository usage to migrate (baseline count):

- `#[contract_state]`, `#[interface]`, `interface_stub_impl!`: ~83 source files / ~183
  occurrences across `tests/fixtures`, `tests/puya_parity`, and `crates/cargo-avm/tests`.
- `interfaces = [...]` on `#[contract]` impls: ~67 occurrences.
- Active docs/examples: `AGENTS.md`, `tests/puya_parity/akita_PORTING.md`, macro docs, fixture
  comments, and completed rollout references where forward-looking wording is needed.
- Existing ADR `planning/adrs/0001-defer-interface-impl.md` stays historical; add a new ADR
  for this decision.

Mechanical migration rules:

1. `#[contract_state]` / `#[interface]` on traits -> `#[contract]`.
2. `interface_stub_impl!(Trait for Contract);` -> `impl Trait for Contract {}`.
3. Remove `interfaces = [...]` and `method_order = "..."` from `#[contract]` impl blocks.
   Trait impl source order remains deterministic for internal dispatch/emission; no
   `trait_order` or ordering override is needed, and the ARC-56 comparator ignores method
   order.
4. Convert existing generic state traits and stateful interface supertraits to unified
   `#[contract]` traits; keep state getter bodies declarations (macro still generates default
   methods).
5. Update compile-fail validation tests: remove/replace tests that referenced removed proc
   macros; add unified diagnostics (trait-only malformed state/method, `#[bare]`/`#[init]` in
   trait, required non-method helper, generic method trait, duplicate storage across direct +
   trait, `interfaces` removal hint, non-ZST shell field if enforced).
6. Keep a `#[contract]` trait-only state example, method-only example, combined example, and
   trait impl override/auto-discovery coverage in fixtures.

New focused fixtures/tests to add (or extend existing `trait_contract_state*`,
`interface_stubs`, `typed_abi_clients*`):

- Unified trait with state + methods + helper default + explicit inherent method; no
  `interfaces` list; ARC-56/TEAL/selectors verified with methods compared order-insensitively.
- Multiple contract traits with default dispatch order, supertrait chain/diamond, state
  diamond dedup, and explicit overrides (`impl Trait for Contract { ... }` and inherent
  `#[method]` override positioning).
- Automatic discovery of cross-crate trait definition + local impl; generic state-only trait
  instantiated for `u64`/`AppId`/`BoxRef` variance.
- Trait with `#[method(create = "require"|"allow")]` + shell default bare-create behavior;
  custom `approval_program()` (`__avm_abi_router`) path; init still runs on create.
- Method-yielding supertrait client generation or documented skip behavior.
- Trait-state vs direct-field equivalence pair preserved byte-identical after migration.
- Compile-fail tests for all new malformed forms and removed legacy attrs/unknown options.
- Algod verification on representative changed TEAL programs (gates, guild, factory,
  xgov mock, unified fixture) after removing parity `interfaces` lists.

---

## 4. Execution Phases

**Status:** completed (2026-12-30)  
**Scope:** `crates/avm-macros`, `crates/avm-sdk`, `crates/rustc_codegen_avm`, `tests/fixtures`,
`crates/cargo-avm/tests`, active docs/ADRs, `tests/puya_parity/**`  
**Dependencies:** completed `trait_state_rollout`, `trait_contract_state`, and
`inheritance_ergonomics`.

### Phase 0 — Baseline, method-order removal, comparator & backend spike

- [x] Remove `method_order` before unified-trait work: delete option parsing in
      `#[contract]` impl and reject supplied `method_order` with a clear removed-option
      diagnostic; remove `__avm_contract_method_order` metadata alias and backend
      `explicit_first` ARC-56 branching; delete `method_order` attributes from fixtures and
      parity contracts; update active docs.
- [x] Make `tests/puya_parity/arc56_compare.py` method-order-insensitive: compare the
      `methods` list as a name-keyed collection of complete method objects (match by ABI
      method name; exact recursive equality of every method field, still order-sensitive for
      method `args`/`returns` and struct fields). Report missing/extra/duplicate names and
      field diffs by method name, never `methods[order]`; report duplicate method names in
      either JSON document as errors rather than silently overwriting entries.
      Update comparator help/docstring and remove order-sensitive Rust test assertions
      (`crates/cargo-avm/tests/trait_contract_state.rs`, `interface_stubs.rs`,
      `typed_abi_clients.rs`, etc.) to compare method maps/objects or member presence.
- [x] Add a small comparator self-check/fixture proving two ARC-56 objects with reordered
      `methods` compare equal while changed method objects still fail.
- [x] Capture pre-change baseline artifacts/hashes for:
  `tests/fixtures/trait_contract_state.rs`, `trait_contract_state_generic.rs`,
  `trait_contract_state_variance.rs`, `trait_state_equiv_{trait,direct}.rs`,
  `interface_stubs.rs`, `typed_abi_clients*.rs`, all parity `akita_*`/`xgov` artifacts, and
  representative snapshots under `target/baseline-contract-trait-unify/`.
- [x] Add ADR documenting unified `#[contract]` traits, implicit trait-impl discovery,
  backend intrinsic dispatch lowering, ordering rules, and removal of `contract_state` /
  `interface` / `interface_stub_impl!`.
- [x] Spike backend intrinsic lowering on one simple two-trait fixture (macro-shaped router +
  backend-discovered dispatch instances) and verify `cargo test -p cargo-avm --test
  trait_contract_state`-style fixture compiles and matches old TEAL shape. Confirm trait impl
  order API (`tcx.trait_impls_in_crate` vs local definition order) is deterministic and
  matches source impl order.
- [x] Confirm/decide non-ZST contract shell behavior (likely forbid non-ZST shell fields with
  clear diagnostic) and generic method trait diagnostics; record in ADR.

### Phase 1 — Unified macro trait expansion

- [x] Extend `#[contract]` to traits, combining `expand_contract_state_trait` + interface
  trait behavior; add `__avm_contract_trait` marker and `__avm_contract_trait_dispatch`.
- [x] Implement validation/rewriting for `#[state]` + `#[method]` + helpers + supertraits,
  raw identifiers, generics rules, and typed client generation with supertrait marker impls.
- [x] Update `#[contract]` inherent impl expansion: reject `interfaces` and `method_order`,
  emit backend dispatch/has_create intrinsics, keep explicit/bare/init/clear/custom approval
  behavior and clients.
- [x] Add hidden SDK intrinsic stubs and remove `contract_state`, `interface`,
  `interface_stub_impl!` exports/macros.
- [x] Update macro unit tests and compile-fail diagnostics.

### Phase 2 — Backend discovery, ARC-56 & runtime dispatch

- [x] Replace attrs markers with `is_contract_trait`; implement shared trait-impl discovery
  (local + cross-crate, supertrait DFS/dedup/cycle guard, generic state instantiation,
  deterministic internal traversal order).
- [x] Rework `arc56.rs` method/state/event collection onto shared discovery; preserve explicit
  overrides, schema totals/keys/maps, event scoping, struct filtering; drop all
  `method_order`/`__avm_contract_method_order` handling.
- [x] Implement backend intrinsic lowering for trait dispatch chain and `has_create`
  constant; pre-enqueue dispatch instances in call-graph lowering/validation.
- [x] Add unit/integration coverage for dispatch order, fallthrough, overrides, create modes,
  custom approval, and cross-crate/generic cases; verify TEAL shape/bytecode closeness against
  baseline fixtures.

### Phase 3 — Migrate fixtures, tests, docs and parity contracts

- [x] Migrate all `tests/fixtures/**`, `crates/cargo-avm/tests/**`, and `tests/puya_parity/**`
  from `#[contract_state]`/`#[interface]`/`interface_stub_impl!`/`interfaces = [...]`.
- [x] Remove all parity `method_order` attributes and run parity with the order-insensitive
  ARC-56 comparator; no trait-order adjustments are required for parity, though impl order
  can remain as-authored for deterministic dispatch/emission.
- [x] Update active docs (`AGENTS.md`, `tests/puya_parity/akita_PORTING.md`, macro rustdoc,
  fixture comments) to the unified trait model; keep historical completed plans unchanged
  except where links/status require note.
- [x] Update validation tests for removed attrs/options and new diagnostics; grep gate for
  `contract_state|interface_stub_impl|interfaces =|method_order|trait_order|__avm_interface|__avm_contract_state|__avm_contract_method_order`
  (only historical plans/reference or intentional migration-error text allowed).

### Phase 4 — Verification & closeout

- [x] `cargo +nightly-2026-12-27 build --offline`
- [x] `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`
- [x] `cargo +nightly-2026-12-27 test --offline`
- [x] `cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity`
- [x] `python3 tests/puya_parity/compare.py`
- [x] Compare all baseline fixture/parity ARC-56 JSON and TEAL/bin artifacts: semantic ARC-56
  equivalence required; TEAL/bin should be identical or documented minimal diffs explained by
  backend dispatch lowering/order; no ABI or state drift.
- [x] `tests/localnet/verify_teal.sh` on representative unified trait, parity gate, guild,
  factory, and xGov artifacts if algod reachable.
- [x] Record bytecode delta summary in `BENCHMARKS.md` via `compare.py` and update/move this
  plan to `planning/completed/contract_trait_unification/PLAN.md` with checkboxes and links
  fixed.

---

## 5. Risks & Mitigations

| Risk | Mitigation |
|---|---|
| Backend intrinsic dispatch lowering diverges from macro router and changes bytecode/behavior. | Keep dispatch chain shape equivalent to old `<Contract as Trait>::dispatch` calls; precollect/validate all dispatch instances; compare fixture/parity TEAL and bytecode before accepting; algod check. |
| Proc macro cannot see sibling impls, so router/metadata mismatch. | Single backend discovery shared by ARC-56 and lowering; ensure macro never emits interface lists; add tests for plain `impl Trait for Contract` and overrides. |
| Method ordering no longer matches reference order. | Remove `method_order`; make `arc56_compare.py` compare complete method objects order-insensitively by ABI name; keep output/deterministic traversal order internal only and remove Rust order assertions. |
| Generic traits/methods instantiation breaks monomorphization/ARC-56. | Preserve existing generic state-only trait tests; reject generic method traits initially with clear diagnostic; extend only with tests if needed. |
| Supertrait method/state diamonds duplicate entries or dispatch twice. | Dedup by trait `DefId` during discovery; test diamond state + method traits; duplicate key/field diagnostics across all sources. |
| Non-ZST contract shell `self` cannot be forwarded through synthesized dispatch calls. | Verify contract shells are zero-sized storage handles; add explicit validation/diagnostic and fixture if enforcing; otherwise implement slot forwarding with tests. |
| Cross-crate trait impls/markers fail after removing old marker aliases. | Use doc alias marker on trait; cross-crate integration fixture in `cargo-avm` tests; verify rmeta metadata round-trip. |
| Removing old macros breaks broad parity/fixtures. | Phased migration with baseline capture; mechanical codemod + compiler diagnostics; full gate before moving plan to completed. |
| Typed clients for traits with state supertraits cannot satisfy supertrait bounds. | Generate empty marker impls for defaultable supertraits or document/retain skip rule; cover with tests. |
| Interface-dispatch bytecode overhead/regressions. | Keep backend dispatch inline equivalent to current router; compare baseline `BENCHMARKS.md`; no unexplained deltas. |

---

## 6. Verification Gates

Per-phase gate after backend/macro changes:

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
```

Parity gate after migrations:

```bash
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
python3 tests/puya_parity/compare.py
```

Exit criteria:

- `#[contract]` on traits is the only contract-state/interface trait mechanism; old attributes
  and `interface_stub_impl!` are removed and rejected/absent across crates/tests.
- Concrete structs implement contract traits automatically discovered by backend; no
  `interfaces = [...]` lists remain.
- State getters, ABI methods, helpers, supertraits, generic state traits, explicit overrides,
  clients, ARC-56 JSON (methods compared order-insensitively, objects equal), and runtime
  dispatch all pass tests/parity/algod; no `method_order`/`trait_order` option or legacy
  ordering metadata remains.
- Trait-state yet identical behavior for existing parity contracts; only documented bytecode
  deltas.

---

## Completion Notes (2026-12-30)

- Implemented unified `#[avm_sdk::contract]` traits (state getters + ABI methods + helper defaults + supertraits) with automatic backend discovery in `crates/rustc_codegen_avm/src/contract_traits.rs` shared by ARC-56 and lowering; removed `#[contract_state]`, `#[interface]`, `interface_stub_impl!`, `interfaces = [...]`, and `method_order`.
- Hidden dispatch intrinsics `__avm_contract_traits_dispatch` / `__avm_contract_traits_have_create` lower to sequential trait-dispatch calls / create-mode folding; no-trait contracts fold the fallback to the baseline router instruction stream.
- Typed clients for methods on supertrait traits use `<dyn Trait as Trait>::method` selector resolution (no marker impls required for transitive supertraits); plain traits keep `__AvmClientMarker`.
- Comparator (`tests/puya_parity/arc56_compare.py`) is method-order-insensitive by ABI name and supports distinct same-name ABI overloads as complete-object multisets while still rejecting identical/ambiguous duplicates, overload count mismatches, missing/extra methods, and field diffs by method name. `--self-check` covers 16 cases.
- Verification executed:
  - `cargo +nightly-2026-12-27 build --offline` — pass
  - `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings` — pass
  - `cargo +nightly-2026-12-27 test --offline` — pass (including `puya_parity` 445 contracts, 98/98 ARC-56 compare, 2 skipped no-reference LogicSigs; focused trait/interface/client/validation tests; 18 snapshots; 80 backend unit tests)
  - `python3 tests/puya_parity/arc56_compare.py --self-check` — 16/16 pass; parity summary 98 compared / 98 passed / 0 diffs
  - `ALGOD_URL=http://localhost:4001 python3 tests/puya_parity/compare.py` — regenerated `BENCHMARKS.md`; algod `445/445` compiled cleanly
  - `tests/localnet/verify_teal.sh` — pass on `trait_contract_unified`, `trait_contract_create_custom_approval`, `akita_gate`, `akita_arc58_guild_factory`, and `xgov_registry_mock` approval TEAL
- Baseline comparison (`target/baseline-contract-trait-unify/` captured before changes):
  - ARC-56 semantic equality: 295/295 parity and 8/8 focused fixture documents unchanged (0 diffs).
  - Parity clear TEAL: 424/424 byte-identical.
  - Parity approval TEAL: 190 byte-identical, 157 label-numbering-only diffs, 11 operand-only (constant-pool/stack-slot renumbering) diffs, 66 trait-bearing-contract diffs from backend-discovered dispatch lowering/ordering; no ABI or state drift. No-trait contracts keep the same opcode class sequence; full-size deltas are recorded in `BENCHMARKS.md` (algod-verified).
  - `trait_state_equiv_{trait,direct}` pair remains byte-identical in test checks.
- Representative/edge coverage added: `tests/fixtures/trait_contract_unified.rs`, `trait_contract_supertrait_client.rs`, `trait_contract_create_custom_approval.rs`, `trait_contract_default_bare_create.rs`, `non_zst_contract_shell.rs`, plus cross-crate trait discovery/generic-state tests and compile-fail diagnostics in `crates/cargo-avm/tests/{trait_contract_state,typed_abi_clients,validation_errors}.rs`.
- ADR: `planning/adrs/0002-unified-contract-traits.md`; spike details: `planning/completed/contract_trait_unification/SPIKE_NOTES.md`.
