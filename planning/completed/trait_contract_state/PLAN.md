# Trait-Based `contract_state` Prototype Plan (`rust-avm`)

## 1. Purpose

Evaluate replacing the current struct-based state composition:

```rust
#[contract_state]
pub struct AkitaBaseState {
    #[state(key = "version")]
    pub version: GlobalState<String>,
}

#[contract]
pub struct Rewards {
    #[flatten]
    akita: AkitaBaseState,
}
```

with **state traits** whose methods return storage handles:

```rust
#[avm_sdk::contract_state]
pub trait AkitaBaseState {
    #[state(key = "version")]
    fn version(&self) -> GlobalState<String>;

    #[state(key = "akita_dao")]
    fn akitaDAO(&self) -> GlobalState<AppId>;
}
```

The goal is to test whether this trait-based form is a cleaner, more idiomatic
replacement for `contract_state` structs + `#[flatten]` + generated `Deref` before
starting the Akita/xGov rollout in
[`../trait_state_rollout/PLAN.md`](../trait_state_rollout/PLAN.md).

**Status:** completed — GO (2026-12-30; no commit hash yet)
**Dependencies:** completed feature
[`../inheritance_ergonomics/PLAN.md`](../inheritance_ergonomics/PLAN.md),
`method_order = "explicit_first"` on `#[contract]` impls.

---

## Decision & outcome

**Decision: GO (2026-12-30).** Trait-based `#[avm_sdk::contract_state]` state traits are now
the standard for shared storage. Legacy struct `#[contract_state]` + `#[flatten]` + generated
`Deref`/`DerefMut` is retained temporarily as a deprecated compatibility mechanism for existing
users/fixtures; existing flatten fixtures and tests (`inheritance_ergonomics`,
`inheritance_multi_flatten`, `inheritance_nested`, `inheritance_equiv_*`) stay as legacy
coverage and are not the recommended pattern.

Evidence from the prototype and migrated reference:

- `akita_rewards` was migrated to state trait `AkitaBaseState` (`version()`, `akitaDAO()`) +
  `AkitaBase: AkitaBaseState`; `Rewards` uses an empty `impl AkitaBaseState for Rewards {}`
  and keeps its direct contract-specific fields unchanged.
- Approval/clear TEAL are byte-identical to the pre-migration struct/flatten baseline (SHA-256
  prefix: approval `9b433d85be9ad0db…`, clear `70ccadd8047b95c0…`); ARC-56 JSON is
  byte-identical (SHA-256 prefix `3f45856cc53a8bb0…`).
- `PUYA_PARITY_FILTER=akita_rewards` parity test passed; parity suite 98/98 after migration;
  `compare.py` shows no regression (`akita_rewards` 5243 B baseline vs 5127 B rust-avm, algod
  `OK`); localnet `verify_teal.sh` passed.
- New feature coverage: `tests/fixtures/trait_contract_state.rs` (all supported storage handle
  getters, raw-identifier getter, key/value overrides, helper default method, multiple state
  traits + supertrait diamond, interface supertraits with default ABI bodies, explicit
  override, explicit-first ordering, direct contract fields),
  `tests/fixtures/trait_contract_state_generic.rs` (generic state trait instantiated for
  `u64`), `crates/cargo-avm/tests/trait_contract_state.rs` (ARC-56/TEAL integration
  assertions), and compile-fail coverage in `crates/cargo-avm/tests/validation_errors.rs`
  (malformed state-trait methods/items, unsupported `#[contract_state]` item, duplicate
  key/field across direct fields and state traits).

Implementation summary:

- `crates/avm-macros/src/{contract.rs,lib.rs}`: `#[contract_state]` dispatches struct vs
  trait; trait expansion emits `pub` ZST `__AvmKey_<Trait>_<canonical_field>` `StorageKey`
  markers, `__avm_contract_state`/`__avm_storage:*`/key/value-type aliases, and
  `#[inline(always)]` default getters returning `from_key(...)` (or `new(...)` for custom-key
  handles), preserving helper defaults, visibility, docs, supertraits, generics, and raw
  identifiers; malformed getters/traits produce `compile_err` diagnostics.
- `crates/rustc_codegen_avm/src/{attrs.rs,arc56.rs}`: `is_contract_state_trait` plus state
  trait discovery (`tcx.trait_impls_in_crate`) for the contract, recursive supertrait
  collection deduped by trait `DefId` (diamond-safe), getter return types instantiated with
  the impl trait-ref generic args (generic state traits supported), merged with
  direct/flattened storage, duplicate key/prefix/field diagnostics across all sources,
  explicit `state_totals(...)` authoritative, and existing constant key validation unchanged.
- Final verification gate in this run: workspace build, `avm-macros` tests,
  `rustc_codegen_avm --lib` tests, cargo-avm `trait_contract_state` /
  `inheritance_ergonomics` / `validation_errors` tests, and the full `puya_parity` suite
  passed.

Residual legacy cleanup complete (Wave 0: Phases 0–5 of
[`../trait_state_rollout/PLAN.md`](../trait_state_rollout/PLAN.md)): legacy
struct `#[contract_state]` + `#[flatten]` + generated `Deref`/`DerefMut`, backend flatten
traversal, and legacy inheritance fixtures/tests have been removed. `#[contract_state]` is
trait-only; struct and `#[flatten]` now produce actionable compile errors, while direct contract
`#[state]` fields and trait-state composition remain supported. Remaining Akita/xGov parity
rollout is tracked in the rollout plan.

## 2. Motivation & Expected Benefits

1. **No `Deref` as inheritance.** State access becomes normal method calls
   (`self.version()`, `self.akitaDAO()`), avoiding `Deref`/`DerefMut` supertraits and
   implicit field resolution.
2. **No single-`#[flatten]` limitation.** Multiple reusable state traits compose freely via
   trait impls and supertraits (`trait FactoryState: AkitaBaseState + FeeGeneratorState`);
   Rust handles diamond bounds and ambiguity.
3. **No nested zero-sized state fields / flatten traversal.** State traits carry key metadata
   and return zero-sized handles from compile-time key markers. Contract-specific storage
   remains normal `#[state]` fields on the contract struct.
4. **Cleaner separation of concerns:**
   - `contract_state` trait: reusable storage declarations + optional non-ABI helper default
     methods;
   - `#[interface]` trait: ABI methods, dispatch metadata, selectors, and default ABI bodies
     that can call state getters via a supertrait;
   - contract struct: contract-specific storage fields and explicit overrides.
5. **Possible generic state traits.** A future/optional form such as
   `AkitaBaseState<T>` could cover `GlobalState<u64>` vs `GlobalState<AppId>` variants without
   duplicating base state traits.
6. **Simpler storage metadata collection conceptually.** Backend collects marked state traits
   implemented for the contract and walks their supertraits; no flatten-field cycle detection
   is needed (Rust rejects trait cycles).

### Non-goals for the prototype

- Do not migrate the whole Akita/xGov contract set in this spike.
- Do not change runtime storage semantics, ABI method order requirements, or contract-specific
  `#[state]` direct fields.
- Do not commit a second permanent state mechanism unless the decision section explicitly
  says to keep both. The expected outcome is either a clean pivot or a documented rejection.

---

## 3. Target Syntax & Expansion

### 3.1 State trait definition

```rust
#[avm_sdk::contract_state]
pub trait AkitaBaseState {
    /// the current version of the contract
    #[state(key = "version")]
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(key = "akita_dao")]
    fn akitaDAO(&self) -> GlobalState<AppId>;

    /// optional non-ABI helper default method (no `#[state]`)
    fn get_akita_dao_wallet(&self) -> AppId {
        let dao = self.akitaDAO().value();
        // ...
    }
}
```

Rules:

- `#[state(key = ...)]`, `#[state(key_prefix = ...)]`, `key_type`, `value_type` keep the same
  parsing/classification semantics as `#[contract]` fields
  (`GlobalState`, `LocalState`, `GlobalMap`, `LocalMap`, `Box`, `StateBox`/`AvmBox`,
  `BoxRef`, `BoxMap`, `BoxVec`).
- A `#[state]` method must have a `&self` receiver (or `&mut self`? prefer `&self`; handle
  methods are immutable handles), no parameters, no body, and a supported storage-handle
  return type. Reject invalid forms with actionable compile errors.
- Methods without `#[state]` are preserved; they may have default bodies (helper methods) or
  be required trait methods if deliberately allowed. Reject ambiguous/malformed forms.
- Trait supertraits are preserved (e.g. `trait FactoryState: AkitaBaseState + FeeState`).
- Trait attributes/visibility/raw identifiers are preserved as today; state trait fields must
  be accessible across modules if the trait is defined in `common.rs`.

### 3.2 Expansion sketch

For `#[contract_state] pub trait AkitaBaseState { #[state(key="version")] fn version(&self) -> GlobalState<String>; }`:

```rust
#[doc(hidden)]
#[allow(non_camel_case_types)]
#[derive(Copy, Clone)]
pub struct __AvmKey_AkitaBaseState_version;

impl avm_sdk::StorageKey for __AvmKey_AkitaBaseState_version {
    #[inline(always)]
    fn key_bytes(self) -> avm_sdk::Bytes {
        avm_sdk::Bytes::from_slice(b"version")
    }
}

#[doc(alias = "__avm_contract_state")]
#[doc(alias = "__avm_storage:global:version:version")]
pub trait AkitaBaseState {
    #[inline(always)]
    fn version(&self) -> GlobalState<String, __AvmKey_AkitaBaseState_version> {
        avm_sdk::GlobalState::from_key(__AvmKey_AkitaBaseState_version)
    }

    fn get_akita_dao_wallet(&self) -> AppId { /* preserved default body */ }
}
```

Notes:

- Key marker naming stays `<StructOrTraitName>_<canonical_field_name>` (e.g.
  `__AvmKey_AkitaBaseState_version`); marker type must be `pub` when the trait is `pub` to
  avoid `private_interfaces` errors.
- Getter bodies use `from_key(...)` for key-backed handles (or `new(...)` for a custom-key
  form; mirror current struct rewrite logic). Mark getters `#[inline(always)]` so handle
  construction folds away and generated TEAL remains identical.
- Metadata aliases preserve current formats:
  `__avm_storage:<kind>:<field>:<key>`,
  `__avm_storage_key_type:<field>:<type>`,
  `__avm_storage_value_type:<field>:<type>`.
  The backend resolves the method return type by field/method name.
- No `__avm_init()` is generated for a state trait; handles are constructed by getters.
- Contract-specific fields remain direct `#[state]` struct fields and still get their current
  `__avm_init()` behavior from `#[contract]`.

### 3.3 Contract usage

```rust
#[contract(name = "Rewards")]
pub struct Rewards {
    #[state(key = "disbursement_id")]
    disbursementID: GlobalState<u64>,
    #[state(key_prefix = "d")]
    disbursements: BoxMap<u64, DisbursementDetails>,
    // ...
}

// State trait activation (empty impl; all methods have generated/default bodies).
impl AkitaBaseState for Rewards {}

#[interface]
pub trait AkitaBase: AkitaBaseState {
    #[method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akitaDAO().set(AppId(akitaDAO));
    }

    #[method(name = "opUp")]
    fn op_up(&self) {}
}

#[contract(name = "Rewards", interfaces = [AkitaBase, BaseRewards, ContractWithOptIn],
          method_order = "explicit_first")]
impl Rewards {
    // ABI methods use self.version() / self.akitaDAO() via the state trait.
    // Contract-specific direct fields use existing self.disbursementID syntax.
}

interface_stub_impl!(AkitaBase for Rewards);
```

- `#[interface]` traits can use state traits as supertraits and call `self.<getter>()` in
  default method bodies; no `Deref` bound is required.
- ABI method ordering still uses the existing `method_order = "explicit_first"` plus
  interface declaration order where inherited methods append to reference order.
- Helper state traits may be plain Rust traits (no `#[interface]`/ABI metadata); define
  `#[contract_state]` on the trait and implement it with an empty impl.

### 3.4 Multiple / generic state traits (prototype checks)

- Compose multiple state traits directly:
  `impl AkitaBaseState for Contract {}` + `impl FeeGeneratorState for Contract {}`.
- Or via state-trait inheritance:
  `#[contract_state] trait FeeGeneratorState: AkitaBaseState { ... }` and
  `impl FeeGeneratorState for Contract {}` — supersets include base state metadata; backend
  deduplicates shared supertraits.
- Optional generic state trait spike: verify whether
  `#[contract_state] trait AkitaBaseState<T> { fn version(&self) -> GlobalState<String>;
  fn akitaDAO(&self) -> GlobalState<T>; }` compiles with default getter bodies and can be
  implemented as `impl AkitaBaseState<u64> for Contract {}` / `impl AkitaBaseState<AppId> ...`.
  If `GlobalState<T>` bounds block generic `from_key` bodies, either add bounds or defer
  generic support; concrete state traits must still work.

---

## 4. Backend / ARC-56 Changes

### 4.1 Metadata & trait collection

In `crates/rustc_codegen_avm/src/{attrs.rs,arc56.rs}`:

- Generalize `attrs::is_contract_state` to accept trait `DefId`s (marker
  `__avm_contract_state` on the trait; fields/methods with metadata).
- Add helpers to read storage metadata from a state trait and resolve its state methods:
  - Map `__avm_storage:<kind>:<field>:<key>` entries to trait methods by method/field name
    (including raw-identifier canonical names, e.g. `r#type` → `type`).
  - Resolve each method's return type through `tcx`:
    use `fn_sig` / `type_of` instantiated with the trait implementation's generic args
    (`impl_trait_ref.args`), then normalize with the contract typing environment.
    For non-generic traits this reduces to the current `instantiate_identity` behavior.
  - Extract value/key types from the return type (`ty::Adt` generic args) using the existing
    `is_avm_uint_storage` / `Arc56TypeCtx` logic.
- Discover state traits implemented for the contract struct:
  - scan local trait impls in the crate (e.g. `tcx.trait_impls_in_crate(LOCAL_CRATE)`),
    select impls whose self type resolves to the contract `DefId` and whose trait is marked
    `__avm_contract_state`;
  - recursively collect supertraits of those state traits, deduping by trait `DefId`
    (diamond inheritance should not double-count schema/fields);
  - keep deterministic ordering where practical (ARC-56 object key order is semantically
    ignored, but counts/entries must be complete);
  - emit clear diagnostics if a marked state trait has malformed storage metadata / unsupported
    return types, or if a declared storage method cannot be resolved.
- Keep direct contract `#[state]` struct fields working exactly as today. Combined state
  consists of direct fields + state-trait storage (and supertraits), with duplicate key/prefix
  and duplicate field-name diagnostics applied across all of them.
- Keep explicit `state_totals(...)` on the contract authoritative after recursive auto-count.
- Existing duplicate-key/prefix/field-name diagnostics and constant key-length validation in
  `puya_backend/validation.rs` should reuse the same emitted metadata and IR lowering; verify
  base-state keys still get constant-key validation.
- If the trait approach is adopted permanently, decide whether to remove flatten-field
  traversal and struct `contract_state` support in cleanup (only `akita_rewards` and fixtures
  currently use it), or retain them temporarily for comparison during the spike.

### 4.2 Macro work (`crates/avm-macros`)

- In `contract.rs`:
  - refactor existing storage field classification/key injection/ctor selection into shared
    helpers usable for both struct fields and trait method return types;
  - add `expand_contract_state_trait` (or split `expand_contract_state` by item kind) handling
    trait parsing, `#[state]` method transformation, generated default bodies, key marker defs,
    metadata aliases, preserved helper defaults/supertraits/visibility/docs;
  - reject malformed forms with `compile_err`: non-trait items if policy is trait-only,
    `#[state]` with params/body/unsupported return type, missing return type, invalid key
    attrs, private marker interfaces (emit `pub` markers).
- Export `#[contract_state]` from `avm-macros/src/lib.rs` unchanged; `avm-sdk` re-export
  unchanged.
- `interface.rs` already preserves supertraits and skips typed clients for supertrait
  interfaces; confirm no further change is needed for state-trait supertraits.

---

## 5. Prototype Phases

### Phase 0 — Baseline capture & spike fixtures

- [x] Capture current baseline from the struct/flatten implementation for `akita_rewards`
      and the inheritance fixtures: approval/clear TEAL, assembled `.bin`, ARC-56 JSON, state
      keys/maps/schema, method order, bytecode sizes. Store as test expectations or a temporary
      baseline directory outside git or in test assertions.
- [x] Add a transient/spike fixture pair under `tests/fixtures/` (or temporary target staging)
      modeled on `inheritance_ergonomics.rs`:
      - state trait with `GlobalState`, `LocalState`, `GlobalMap`, `LocalMap`, `Box`,
        `BoxRef`, `BoxMap`, `BoxVec` getters and helper default method;
      - contract with direct contract-specific `#[state]` fields + empty `impl State for C {}`;
      - `#[interface]` trait `Base: StateTrait` with default `#[method]` bodies using
        `self.<getter>()`;
      - explicit contract override/interface override;
      - multiple state traits and a supertrait chain/diamond;
      - optional generic state trait form (`State<u64>` / `State<AppId>`).
- [x] Add compile-fail cases for malformed state traits (body on `#[state]` method, bad return
      type, params, duplicate key/name diagnostics across direct fields + state traits).

**Exit criteria:** fixture source and expected failure diagnostics defined; baseline artifacts
recorded for equivalence checks.

### Phase 1 — Macro: `#[contract_state]` on traits

- [x] Refactor storage type classification and key marker injection into reusable helpers.
- [x] Implement trait expansion:
  - parse trait items, preserve non-`#[state]` helper methods and supertraits;
  - transform `#[state(...)] fn name(&self) -> Handle;` into a default method returning
    `Handle::from_key(marker)` (or custom-key `new(...)` where applicable), with
    `#[inline(always)]`;
  - emit `pub` ZST `StorageKey` marker types named `__AvmKey_<Trait>_<field>`;
  - emit `__avm_contract_state` and `__avm_storage:*`/key/value-type aliases;
  - keep struct-based `contract_state`/`#[flatten]` compiling during the spike for direct
    comparison;
  - validate unsupported forms with clear `compile_err` messages.
- [x] Add macro unit/compile tests for trait expansion and diagnostics.
- [x] Verify a state trait + interface supertrait compiles and routes calls with
      `method_order = "explicit_first"`.

**Exit criteria:** state trait fixture compiles, expands correctly (`-Zunpretty=expanded`),
and `impl StateTrait for Contract {}` satisfies interface supertrait bounds.

### Phase 2 — Backend: recursive trait storage collection

- [x] Add trait marker/state metadata helpers in `attrs.rs` / `arc56.rs`.
- [x] Implement trait-impl discovery for the contract, supertrait DFS/dedup, method return type
      instantiation (including generic trait args if Phase 3 generic spike succeeds), and reuse
      the existing storage metadata/schema/key/map collector logic.
- [x] Merge direct struct storage + state-trait storage; preserve existing ordering guarantees
      and `state_totals(...)` override behavior.
- [x] Keep duplicate key/prefix/field-name diagnostics across both sources; add diagnostics for
      malformed/unresolvable state trait metadata.
- [x] Confirm constant key-length validation still catches invalid state keys/box keys from
      trait methods via normal IR validation.
- [x] Add backend unit tests where practical (metadata parsing/instantiation helpers) and
      integration coverage through the spike fixture.

**Exit criteria:** ARC-56 emitted for the trait-state fixture includes state schema, keys/maps,
types, and explicit state totals matching the expected metadata; existing struct/flatten tests
still pass.

### Phase 3 — Equivalence & ergonomics evaluation

- [x] Migrate the spike fixture and `akita_rewards` to the trait-based form (state trait +
      empty impl + `self.<getter>()` calls); keep the existing flatten fixture/baseline for
      comparison.
- [x] Verify:
  - semantic ARC-56 equality (method order/args/returns, state keys/maps/schema, events);
  - approval/clear TEAL and `.bin` equality (or document exact diff if only non-semantic);
  - `PUYA_PARITY_FILTER=akita_rewards` parity test passes;
  - `compare.py` reports no unexplained bytecode regression;
  - local algod compiles changed TEAL via `tests/localnet/verify_teal.sh`;
  - multiple state traits, supertrait diamond, helper default methods, explicit overrides,
    and generic state traits (if implemented) work.
- [x] Evaluate ergonomics vs flatten:
  - getter call syntax (`self.version()`) vs field syntax;
  - empty trait impl boilerplate (`impl State for Contract {}`);
  - method/getter name collisions and diagnostics;
  - generic state trait support for `AppId`/`u64` and `BoxRef`/`Box<Bytes>` variance.

**Exit criteria:** trait-state `akita_rewards` produces semantically identical ARC-56 and
byte-identical TEAL (or a documented, understood diff), with all parity/validation checks
green.

### Phase 4 — Decision & cleanup

Decide **go / no-go** and record the rationale in this plan/commit:

- **Go:** trait-based `contract_state` is the standard (selected).
  - Update the rollout plan
    ([`../trait_state_rollout/PLAN.md`](../trait_state_rollout/PLAN.md))
    to use state traits/supertraits instead of `#[flatten]`/`Deref`/nested flatten chains
    and to remove the legacy struct/flatten implementation.
  - Migrate remaining in-repo user `akita_rewards` to the trait form; keep legacy
    struct/flatten fixtures and tests for backward-compatibility coverage.
  - Decide whether to remove `#[flatten]`/`Deref`/struct `contract_state` support and the
    backend flatten traversal, or keep them temporarily deprecated with a compatibility note.
    Decision: keep them temporarily deprecated with a compatibility note.
  - Update `AGENTS.md`, `tests/puya_parity/akita_PORTING.md`, and SDK docs.
- **No-go:** struct + `#[flatten]` remains the rollout mechanism (not selected).
  - Remove spike-only dead code/tests or isolate helpers; keep the trait prototype notes/risks
    in this plan for future reference.
  - Do not change the existing migration plan.

- [x] Run the final verification gate (see §6) after any permanent landing.
- [x] Mark checkboxes in this plan and update/move the plan as appropriate.

---

## 6. Verification Gates

Per implementation phase:

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline -p avm-macros
cargo +nightly-2026-12-27 test --offline -p rustc_codegen_avm --lib
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test inheritance_ergonomics \
  --test validation_errors --test arc56_conformance --test teal_snapshots
```

For the migrated prototype contract/group:

```bash
PUYA_PARITY_FILTER=akita_rewards cargo +nightly-2026-12-27 test --offline \
  -p cargo-avm --test puya_parity -- --nocapture
python3 tests/puya_parity/compare.py
tests/localnet/verify_teal.sh target/test-out/<crate>/<crate>.approval.teal
```

Final gate if the prototype lands permanently:

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
python3 tests/puya_parity/compare.py
```

**Completed 2026-12-30:** workspace build, `avm-macros` tests, `rustc_codegen_avm --lib`
tests, cargo-avm `trait_contract_state` / `inheritance_ergonomics` / `validation_errors`
tests, and the full `puya_parity` suite passed.

---

## 7. Risks & Mitigations

| Risk | Mitigation |
|---|---|
| Getter-returned ZST handles add ops / change TEAL | Mark generated getters `#[inline(always)]`; compare approval/clear TEAL and `.bin` against baseline; fix lowering/macro if handles aren't constant-folded. |
| Backend trait method return type resolution (`Self`/generic args) is wrong | Keep non-generic traits first; instantiate method signatures with the impl trait ref args; add unit tests for normalized return types; verify semantic ARC-56. |
| Generic state traits fail due to handle trait bounds on `T` | Keep concrete per-group traits as fallback; add minimal required bounds on generic state trait methods; document if generics are deferred. |
| Getter name collisions with ABI/inherent methods or across state traits | Use field name = getter name convention; clear compiler/backend duplicate name diagnostics; allow trait qualification where needed; test collision compile-fails. |
| Existing C2C client traits accidentally get state supertraits | Only new state traits get storage metadata; existing interface/client traits unchanged; typed clients still skipped for supertrait interfaces. |
| Two mechanisms (struct `contract_state` + trait `contract_state`) diverge | Time-box spike; if go, pivot and remove/deprecate old mechanism rather than maintaining both permanently. |
| State trait impl discovery misses cross-crate/generic impls | Scan local trait impls with marker check; verify external trait def + local contract impl; fallback explicit state list if discovery proves fragile. |
| ABI method order changes during prototype migration | Keep `method_order = "explicit_first"` and reference interface ordering; `arc56_compare.py` must pass. |
| Raw-identifier state fields (`r#type`) | Reuse existing canonical field-name handling; add fixture/compile test for state trait raw identifier getter. |
