# Contract State Inheritance Ergonomics Plan (`rust-avm`)

## 1. Purpose

Akita-sc contracts rely heavily on TypeScript/PyTeal-style contract inheritance:

```ts
export class Rewards extends classes(BaseRewards, AkitaBaseContract, ContractWithOptIn) {
  disbursementID = GlobalState<uint64>({ initialValue: 1, key: ... })
  disbursements = BoxMap<...>(...)
}
```

The Rust port had to flatten `AkitaBaseContract`'s storage fields and ABI methods,
`BaseRewards`'s methods, and `ContractWithOptIn`'s methods into every contract (or group
`common.rs`). That works, but it duplicates storage declarations and base methods across the
95 Akita contracts.

Rust does **not** need Python-style classes, multiple inheritance, or C3 MRO. The existing
`#[avm_sdk::interface]` / `#[contract(interfaces = [...])]` machinery already covers stateless
method mixins with default method bodies and dispatch/override behavior. The missing piece is
**storage-aware contract composition**: base contracts need to contribute storage fields, schema
counts, and ARC-56 storage metadata in addition to methods.

This plan adds:

1. `#[avm_sdk::contract_state]` — an embeddable state-only struct macro that processes
   `#[state(...)]` fields and generates storage keys/constructors without creating a deployable
   contract entrypoint.
2. `#[flatten]` field support in `#[avm_sdk::contract]` / `#[avm_sdk::contract_state]` structs —
   embeds a base state struct, initializes it, exposes its fields through `Deref`/`DerefMut`, and
   marks it for recursive backend storage collection.
3. Recursive ARC-56 storage/schema collection in `rustc_codegen_avm` so flattened base state is
   reflected in `state.keys`, `state.maps`, schema totals, and validation diagnostics.
4. A documented composition pattern using `#[avm_sdk::interface]` traits with `Deref` supertraits
   for stateful base methods.

**Related plans:**
- [`../abi_ergonomics/PLAN.md`](../abi_ergonomics/PLAN.md) — typed C2C & inner-transaction
  ergonomics (independent)
- [`../arc56_compliance/PLAN.md`](../arc56_compliance/PLAN.md) — ARC-56 spec compliance and 1:1
  Akita/xGov spec parity (independent, but coordinate storage metadata helpers with Phase 2)
- [`../puyapy_frontend_parity/PLAN.md`](../puyapy_frontend_parity/PLAN.md) — frontend parity history
- `tests/puya_parity/akita_PORTING.md` — Akita port conventions from the 95-contract port

---

## 2. Current Baseline

### 2.1 What already works

- `#[avm_sdk::interface]` (`crates/avm-macros/src/interface.rs`):
  - supports `#[method(...)]` declarations with ABI metadata;
  - preserves default method bodies;
  - generates a hidden `__avm_interface_dispatch` fallback;
  - supports `interface_stub_impl!(Trait for Contract)` for empty default impls.
- `#[avm_sdk::contract(interfaces = [Trait, ...])]` (`crates/avm-macros/src/contract.rs`):
  - generates explicit-method-first routing with interface fallbacks;
  - merges interface ABI metadata in declaration order;
  - explicit inherent `#[method]` or `impl Trait for Contract` overrides work.
- `#[avm_sdk::contract]` on a contract struct:
  - rewrites `#[state(...)]` fields to use generated ZST key marker types
    (`__AvmKey_<Contract>_<field>` implementing `StorageKey`);
  - generates `__avm_init()` constructing storage handles (`GlobalState::from_key`, etc.);
  - attaches field-level `#[doc(alias = "__avm_storage:<kind>:<field>:<key>")]` metadata for
    ARC-56.
- `crates/rustc_codegen_avm/src/arc56.rs` currently reads storage metadata only from direct
  fields of the contract struct via `attrs::storage_attrs(tcx, contract_def_id)`.

### 2.2 What is missing

- No way for a reusable struct to own storage fields/maps and be embedded into a contract.
- No macro handling for base state fields:
  - `#[avm_sdk::contract]` only parses storage fields declared directly on the contract struct.
  - a nested field `base: AkitaBaseState` falls through to `core::default::Default::default()`,
    is not counted in schema totals, and is not visible in ARC-56 `state.keys` / `state.maps`.
- Trait default methods cannot conveniently use inherited storage without either:
  - repeating fields on every contract, or
  - manually writing accessor/helper plumbing, or
  - passing fields as arguments to free functions.
- No automatic access path from a derived contract to base-state fields/methods.

### 2.3 Akita mapping target

For a contract like `Rewards`:

| Akita TS concept | Rust target |
|---|---|
| `AkitaBaseContract` storage (`version`, `akitaDAO`) | `#[avm_sdk::contract_state] struct AkitaBaseState` |
| `AkitaBaseContract` methods (`updateAkitaDAO`, `opUp`, helper) | `#[avm_sdk::interface] trait AkitaBase: Deref<Target = AkitaBaseState>` with default method bodies |
| `BaseRewards`, `ContractWithOptIn` | plain `#[avm_sdk::interface]` traits with default methods |
| `Rewards extends classes(...)` | `#[avm_sdk::contract(interfaces = [...])] struct Rewards { #[flatten] akita: AkitaBaseState, ... }` |
| `this.version` / base helpers | field/method access through generated `Deref`/`DerefMut` or explicit base field |
| `GlobalState({ initialValue })` | explicit contract `#[init]` assignment (out of scope below) |

---

## 3. Target API & Semantics

### 3.1 `#[avm_sdk::contract_state]`

Applied to a plain struct containing storage handles and/or nested flattened state structs:

```rust
#[avm_sdk::contract_state]
pub struct AkitaBaseState {
    #[state(key = "version")]
    pub version: GlobalState<String>,
    #[state(key = "akita_dao")]
    pub akita_dao: GlobalState<AppId>,
}
```

Expansion behavior:

- Processes `#[state(...)]` fields with the same logic as contract struct expansion:
  - classifies `GlobalState`, `LocalState`, `GlobalMap`, `LocalMap`, `Box`, `StateBox`,
    `BoxRef`, `BoxMap`, `BoxVec`;
  - injects a ZST `StorageKey` marker using a base-specific name
    (`__AvmKey_<StateStruct>_<field>`);
  - rewrites field types with the key marker and initializes via
    `GlobalState::from_key(...)`, etc.;
  - attaches `__avm_storage:<kind>:<field>:<key>` metadata aliases on the state struct.
- Emits `#[doc(alias = "__avm_contract_state")]` (or equivalent marker) on the state struct.
- Emits `pub fn __avm_init() -> Self` to construct all storage handles and nested flattened
  state structs. Marker types/functions must be `pub` so `contract_state` structs can live in a
  shared module/crate.
- Does **not** emit:
  - `__avm_approval` / `__avm_clear` entrypoints;
  - ARC-4 router/dispatch;
  - `__avm_contract:<name>` metadata (so it is not treated as a deployable contract).
- Supports nested `#[flatten]` fields recursively.

### 3.2 `#[flatten]` fields

Recognized on fields inside `#[avm_sdk::contract]` and `#[avm_sdk::contract_state]` structs:

```rust
#[avm_sdk::contract(state_totals(...))]
pub struct Rewards {
    #[flatten]
    akita: AkitaBaseState,

    #[state(key = "disbursement_id")]
    disbursementID: GlobalState<u64>,
    ...
}
```

Rules:

- A `#[flatten]` field must not also be a storage-handle field (`GlobalState`, `BoxMap`, etc.);
  reject with a clear diagnostic.
- `__avm_init()` initializes it with `<FieldType>::__avm_init()`.
- Metadata records the flattened field (e.g. a struct-level/field-level doc alias
  `__avm_flatten:<field>`) so backend metadata collection can recurse.
- If the enclosing struct has **exactly one** `#[flatten]` field, generate:
  ```rust
  impl core::ops::Deref for Rewards {
      type Target = AkitaBaseState;
      fn deref(&self) -> &AkitaBaseState { &self.akita }
  }
  impl core::ops::DerefMut for Rewards {
      fn deref_mut(&mut self) -> &mut AkitaBaseState { &mut self.akita }
  }
  ```
  This makes `self.version`, `self.akita_dao`, and base inherent/helper methods work directly
  from contract code and from interface trait default bodies with a
  `Deref<Target = AkitaBaseState>` supertrait.
- If there are multiple `#[flatten]` fields, automatic `Deref` is ambiguous: either require
  nesting state structs into one chain (recommended for shared stateful bases), or leave the
  extra bases accessible via their field names / explicit accessor helpers. Do not silently pick
  one.
- For nested chains (`Derived -> Mid -> AkitaBaseState`), standard Rust auto-deref should reach
  fields transitively; verify in fixtures.

### 3.3 Stateful methods via interface traits

Existing interface traits become sufficient once `Deref` is available:

```rust
#[avm_sdk::interface]
pub trait AkitaBase: core::ops::Deref<Target = AkitaBaseState> {
    #[method]
    fn updateAkitaDAO(&self, akita_dao: u64) {
        logged_assert!(
            tx::sender() == self.dao_wallet_address(),
            "errNdao"
        );
        self.akita_dao.set(AppId(akita_dao));
    }

    #[method]
    fn opUp(&self) {}

    fn dao_wallet_address(&self) -> Address { /* uses self.akita_dao */ }
}

#[avm_sdk::interface]
pub trait BaseRewards {
    #[method(readonly)]
    fn mbr(&self, title: String, note: String) -> RewardsMBRData { ... }
}

#[avm_sdk::contract(interfaces = [AkitaBase, BaseRewards, ContractWithOptIn])]
pub struct Rewards { ... }

#[avm_sdk::contract(interfaces = [AkitaBase, BaseRewards, ContractWithOptIn])]
impl Rewards { ... }

interface_stub_impl!(AkitaBase for Rewards);
interface_stub_impl!(BaseRewards for Rewards);
```

- Trait default method bodies can access base state through `self` because `Self: Deref<Target =
  AkitaBaseState>`.
- Explicit overrides remain:
  - inherent `#[method]` in `impl Rewards` takes precedence over interfaces;
  - `impl Trait for Rewards` overrides individual default methods.
- No C3 MRO/ordering emulation: interface order is the existing declared dispatch order; method
  name collisions should be resolved by an explicit override (add diagnostics/docs for
  ambiguous names if practical).
- Optional future sugar: `#[avm_sdk::contract_state]`/`#[base_contract]` on an `impl` block to
  bundle inherent base methods, but not required for this plan.

### 3.4 `initialValue` (out of scope for this plan)

Akita's `GlobalState({ initialValue: 1 })` is independent of inheritance. Contracts can set
initial state in `#[avm_sdk::init]` as today. A future enhancement could support
`#[state(key = "...", initial = ...)]` by injecting assignments into the create-only init path,
not into `__avm_init()`.

---

## 4. Backend / ARC-56 Changes

### 4.1 Recursive storage metadata collection

Current code:
- `crates/avm-macros/src/contract.rs` emits `__avm_storage` aliases on direct contract struct
  fields.
- `crates/rustc_codegen_avm/src/arc56.rs` iterates
  `attrs::storage_attrs(tcx, contract_def_id)` only for the contract struct.

Required changes in `crates/rustc_codegen_avm/src/attrs.rs` and
`crates/rustc_codegen_avm/src/arc56.rs`:

- Detect flattened fields on a contract/state struct via macro-emitted metadata alias (or field
  type marked `__avm_contract_state`).
- Recursively visit base state struct fields and collect:
  - global/local/box keys (`StorageKeyMeta`)
  - global/local/box maps (`StorageMapMeta`)
  - schema totals (`global_ints`, `global_bytes`, `local_ints`, `local_bytes`)
  - field names / keys / prefixes for ARC-56 rendering
- Preserve base field names/keys in ARC-56 `state.keys` / `state.maps`.
- Count base fields toward auto-computed schema totals; keep explicit `state_totals(...)` on the
  contract authoritative as today.
- Detect and report:
  - duplicate global/local/box keys or map prefixes across base + derived fields;
  - duplicate contract-visible field names in ARC-56 metadata;
  - flattened field type cycles/unsupported flattened field types (defensive; Rust itself may
    reject recursive non-Box structs, but macro/backend should still report clearly);
  - `#[flatten]` combined with a storage-handle type.
- `crates/rustc_codegen_avm/src/puya_backend/validation.rs` key-length/validation behavior can
  remain IR-based, but verify base-state keys still get the same constant key validation.

### 4.2 Codegen / lowering

- No new MIR/Puya lowering semantics are intended. `GlobalState<T, K>`, `BoxMap<K, V, P>`, etc.
  with ZST `StorageKey` markers are zero-sized; a nested `#[flatten]` state struct is also
  zero-sized and should optimize away.
- Add a codegen equivalence test confirming a `#[flatten]` contract produces the same selectors,
  state keys, storage schema, and TEAL as its hand-flattened counterpart.
- Check `rustc_codegen_avm` layout/SROA handling for nested zero-sized fields and `Deref`
  projections in `&self`/`&mut self` methods. If any MIR shape causes casts/extra ops, ensure it
  optimizes out or special-case ZST storage projection cleanly; do not change runtime storage
  behavior.

### 4.3 Other consumers

- `crates/avm-sdk/src/lib.rs` re-exports the new macro.
- `crates/avm-macros/src/lib.rs` exports `contract_state`.
- `AGENTS.md` / SDK docs should document:
  - `contract_state` + `#[flatten]` + `Deref`;
  - `#[interface]` trait supertrait pattern for stateful base methods;
  - no MRO semantics; explicit overrides;
  - `initialValue` still explicit in `#[init]`.
- `compile_contract!` / child ARC-56 metadata automatically benefits once ARC-56 emission
  includes base-state fields; no new artifact format required.

---

## 5. Phases & Tasks

### Phase 1 — Macro: `#[avm_sdk::contract_state]`

**Primary files:** `crates/avm-macros/src/{lib.rs,contract.rs}` (optional new module),
`crates/avm-sdk/src/lib.rs`

- [x] Refactor `expand_contract_struct` storage-field processing into a reusable helper:
  - field classification/rewrite
  - ZST key marker generation (parameterized by struct name)
  - `__avm_storage` doc alias emission
  - `__avm_init()` generation
- [x] Add `expand_contract_state` using that helper with mode differences:
  - marker `__avm_contract_state` (not `__avm_contract`)
  - no router/approval/clear entrypoint generation
  - `pub` marker/init visibility for cross-module/crate use
- [x] Add `#[avm_sdk::contract_state]` proc macro export and SDK re-export.
- [x] Add compile tests/fixtures for standalone contract state structs, including nested field
  types and all storage handle kinds.

**Exit criteria:** base state struct expands to a compiling zero-sized state container with
`__avm_init`, storage key markers, and metadata aliases.

### Phase 2 — Macro: `#[flatten]` fields + `Deref` generation

**Primary files:** `crates/avm-macros/src/contract.rs`

- [x] Extend contract/base-state struct field parsing to recognize/consume `#[flatten]`.
- [x] Reject `#[flatten]` on storage-handle fields or on non-struct/unsupported types with
  actionable diagnostics.
- [x] In `__avm_init()`, initialize flattened fields with `<Ty>::__avm_init()`.
- [x] Emit flatten metadata alias (e.g. `__avm_flatten:<field>`) on the enclosing struct.
- [x] Generate `Deref`/`DerefMut` when the struct has exactly one `#[flatten]` field; document
  and implement explicit field access semantics for multiple flattened bases.
- [x] Support recursively flattened state chains (`Contract -> StateA -> StateB`).
- [x] Verify interface macro preserves `Deref` supertraits and default bodies compile against
  flattened state fields; add a focused macro/fixture test (may be a small light-touch change in
  `interface.rs` if token preservation or dispatch generation needs adjustment).

**Exit criteria:** target `Rewards`-style contract compiles with `self.version`/`self.akita_dao`
access and default interface methods using base state.

### Phase 3 — Backend recursive storage collection

**Primary files:** `crates/rustc_codegen_avm/src/{attrs.rs,arc56.rs}`

- [x] Add recursive flattened-storage traversal helper in `attrs.rs` / `arc56.rs`:
  - resolve flatten fields from metadata;
  - resolve each flattened field's ADT `DefId`;
  - collect `storage_attrs` and descendant flattened fields;
  - track visited state types/fields to avoid duplicates/cycles;
  - produce flat ordered lists of keys/maps with source field names and kinds.
- [x] Update `arc56.rs` storage emission:
  - use recursive key/map lists for `state.keys` / `state.maps`;
  - auto-count schema `global`/`local` ints/bytes across flattened fields;
  - keep explicit `state_totals` override behavior;
  - validate duplicate keys/prefixes/field names and emit actionable diagnostics.
- [x] Confirm max key length / box key validation still runs through normal IR/validation paths.
- [x] Add unit/backend tests for metadata order, totals, duplicates, nested flatten, and empty
  base states.

**Exit criteria:** emitted ARC-56 for a flattened contract matches the hand-flattened contract
for state schema, keys, maps, and TEAL selectors/entrypoints.

### Phase 4 — Fixtures, docs, and equivalence tests

**Primary files:** `tests/fixtures/`, `crates/cargo-avm/tests/`, `AGENTS.md` / SDK docs

- [x] Add a fixture/equivalence test with:
  - `#[contract_state]` base with `GlobalState`, `LocalState`, `GlobalState`+`GlobalMap`,
    `BoxMap`, `Box` fields;
  - contract with `#[flatten]` base + own storage fields;
  - nested flatten chain;
  - `#[interface]` trait with `Deref<Target = BaseState>` supertrait and default method bodies;
  - explicit `#[method]` override and `interface_stub_impl!`.
- [x] Verify fixture ARC-56 state keys/maps/schema/ABI methods and compare emitted
  approval/clear TEAL against an equivalent hand-flattened contract (selectors, storage ops,
  sizes).
- [x] Add compile-fail/UI tests for:
  - `#[flatten]` on a storage handle;
  - duplicate base/contract state key or field;
  - ambiguous multiple `#[flatten]` behavior (at minimum documented/diagnostic).
- [x] Update `AGENTS.md` (contract/interface rules) and `tests/puya_parity/akita_PORTING.md`
  with the new composition pattern.
- [x] Update any snapshots/ARC-56 checks affected by base state metadata changes.

**Exit criteria:** all new fixtures pass `algod` compilation/parity harness; existing tests
unaffected.

### Phase 5 — Migrate representative Akita contracts

**Primary files:** selected `tests/puya_parity/akita_*/**` (e.g.
`akita_rewards`, `akita_gates_a`, or an Arc-58 plugin group)

- [x] Extract `AkitaBaseState` / shared base traits into the relevant group `common.rs`.
- [x] Convert one representative group (start with `akita_rewards` or a gate group) to use
  `#[contract_state]` + `#[flatten]` + `#[interface]` default methods.
- [x] Confirm:
  - selectors, method lists, state keys/maps, schema totals, events, and ARC-65 error codes
    unchanged;
  - `PUYA_PARITY_FILTER=<group>` passes;
  - `compare.py` bytecode sizes do not regress (report exact delta).
  - Migrated `akita_rewards`: all selectors/methods/state keys/schema unchanged and ARC-56
    semantic parity passes; Rust approval bytecode `5028 B -> 5127 B` (`+99 B`, `+2.0%`;
    still `116 B` smaller than Puya-TS `5243 B`). Added `method_order = "explicit_first"` for
    Akita TS's derived-methods-first ARC-56 ordering and grouped explicit-method OC/create
    guards in the interface router.
- [x] Decide whether to migrate remaining groups incrementally (optional follow-up; not required
  for feature completion). Decision: keep remaining Akita/xGov groups as-is for now and migrate
  them incrementally with the documented pattern as follow-up work; Phase 5's pilot group is
  complete.

**Exit criteria:** at least one real Akita group migrated cleanly with no semantic/ABI/state
drift; migration pattern documented for other groups.

---

## 6. Dependencies, Parallelism & Verification

| Phase | Depends on | Blocks | Primary files |
|---|---|---|---|
| 1. `contract_state` macro | none | 2, 3 (marker convention) | `avm-macros/{lib,contract}.rs`, `avm-sdk/src/lib.rs` |
| 2. `#[flatten]` + `Deref` | 1 | 4, 5 | `avm-macros/src/contract.rs`, `interface.rs` |
| 3. Backend recursive metadata | 1 marker convention (can prototype in parallel) | 4, 5 | `rustc_codegen_avm/src/{attrs,arc56}.rs` |
| 4. Fixtures/docs/equivalence | 1–3 | 5 | `tests/fixtures`, `cargo-avm/tests`, docs |
| 5. Akita pilot migration | 1–4 | rollout | `tests/puya_parity/akita_*` |

**Suggested waves:**
1. **Wave 1 (parallel):** Phase 1 macro refactor + Phase 3 backend recursive metadata design/test.
2. **Wave 2:** Phase 2 macro flatten/Deref + interface supertrait verification.
3. **Wave 3:** Phase 4 fixtures/equivalence/docs.
4. **Wave 4:** Phase 5 Akita pilot migration + full verification.

**Every phase verification:**
```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
python3 tests/puya_parity/compare.py
```
Plus `algod` verification (`tests/localnet/verify_teal.sh`) on new flattened fixtures where
storage/key handling changes.

---

## 7. Risks & Mitigations

- **Proc-macro cannot inspect other structs' fields:** don't try to copy fields from
  `contract_state` into the derived contract at macro time; embed the state struct as a
  zero-sized field and generate `Deref`/accessors. Use backend `tcx` metadata walking for ARC-56
  storage/schema collection.
- **`Deref` ambiguity with multiple flattened bases:** generate `Deref` only for a single
  flatten target; require nested state chains for shared bases or explicit field names/accessors
  for additional bases. Document and test.
- **Nested ZST storage handles in codegen:** verify MIR lowering/SROA/Puya stackification handles
  nested flattened ZST projections identically to direct fields; add a TEAL equivalence test.
  If any unexpected projection ops appear, fix at the lowering/SROA boundary without changing
  runtime storage semantics.
- **Key/marker collisions:** use base-struct-qualified ZST marker names and validate duplicate
  state keys/map prefixes across flattened fields during ARC-56 collection.
- **Trait default bodies and `Deref` supertraits:** confirm `#[interface]` preserves supertraits
  and generated dispatch code compiles for traits with `Self: Deref<Target = ...>`. If trait
  supertraits need a small macro adjustment, keep it minimal and covered by an interface fixture.
- **ARC-56 metadata interaction with the ARC-56 compliance plan:** this plan should collect
  recursive storage metadata; if
  [`arc56_compliance`](../arc56_compliance/PLAN.md) Phase 2 lands first, reuse its
  storage-type rendering helpers instead of duplicating `ty_to_arc56` logic.
- **Backward compatibility:** existing `#[contract]` structs without `#[flatten]` must expand and
  emit identical TEAL/ARC-56 metadata; no changes to existing generated key marker names or init
  behavior.
