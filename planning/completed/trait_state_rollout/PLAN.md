# Trait-State Rollout & Legacy Contract-State Cleanup Plan (`rust-avm`)

## 1. Purpose, Goal & Decision

The trait-based `#[avm_sdk::contract_state]` prototype is complete and accepted
([`../trait_contract_state/PLAN.md`](../trait_contract_state/PLAN.md)):
state getters live on `#[contract_state]` traits and are activated with an empty
`impl StateTrait for Contract {}`, with no `Deref` or nested state fields required.
`akita_rewards` is already migrated with byte-identical approval/clear TEAL and
byte-identical ARC-56 JSON versus the old struct/`#[flatten]` baseline.

This plan executes the follow-through decision:

1. **Remove** the legacy struct-based `#[contract_state]`, `#[flatten]`, `__avm_flatten`
   metadata, generated `Deref`/`DerefMut`, and backend flatten traversal.
2. **Migrate/retire** the legacy inheritance fixtures and tests to trait-state fixtures
   without losing useful coverage (multiple state traits, supertrait chains/diamonds, all
   storage handle kinds, interface defaults/overrides, and trait-vs-direct equivalence).
3. **Roll out** trait-state composition across the remaining Akita/xGov parity contracts
   (98 contract structs + 2 passkey LogicSigs), preserving all observable behavior and ABI.

**Status:** completed (2026-12-30)  
**Scope:** `crates/avm-macros`, `crates/rustc_codegen_avm`, `tests/fixtures`,
`crates/cargo-avm/tests`, active docs, and `tests/puya_parity/{akita_*,xgov}`  
**Dependencies:** completed
[`../trait_contract_state/PLAN.md`](../trait_contract_state/PLAN.md),
[`../inheritance_ergonomics/PLAN.md`](../inheritance_ergonomics/PLAN.md),
and `method_order = "explicit_first"` support in `#[contract]`; `akita_rewards` is the
migrated trait-state reference.

### 1.1 Goal (rollout)

Reduce duplicated storage declarations, schema bookkeeping, and base-method bodies across
the 98 Akita/xGov parity contracts by expressing the shared TypeScript/Python base classes
with state traits, **without changing any observable behavior or ABI**:

- identical ARC-56 JSON (semantically; see `tests/puya_parity/arc56_compare.py`);
- identical ABI method lists, selectors, and method order;
- identical storage keys, map prefixes, key/value types, schema totals, and events;
- identical runtime semantics / ARC-65 errors;
- no unexplained bytecode regressions (report deltas via `compare.py`).

### 1.2 Non-goals

- Do not add Python-style MRO/multiple inheritance semantics to the SDK or macros.
- Do not change `initialValue` semantics; explicit initialization stays in `#[init]`.
- Do not redesign standalone contracts that have no shared base storage/methods.
- Do not change contracts' public Rust field names or keys merely to force sharing.
- Do not add new contract artifacts or change manifest entries.
- Do not keep a second permanent contract-state inheritance mechanism after Phase 5.

---

## 2. Target Architecture (after cleanup)

### 2.1 Kept

- `#[avm_sdk::contract_state]` on **traits** only:
  ```rust
  #[avm_sdk::contract_state]
  pub trait AkitaBaseState {
      #[state(key = "version")]
      fn version(&self) -> GlobalState<String>;
  }

  impl AkitaBaseState for Rewards {}
  ```
  - `#[state(...)]` getters rewrite to `#[inline(always)]` default methods returning
    `Handle::from_key(__AvmKey_<Trait>_<canonical_field>)` (or `new(...)` fallback).
  - Trait `__avm_contract_state` and `__avm_storage:*` / key/value-type metadata aliases
    remain the backend contract.
  - Non-state helper default methods, supertraits, visibility/docs, raw identifiers, and
    generic state traits (`trait State<T>` / `impl State<u64> for Contract {}`) remain
    supported.
- Direct `#[state(...)]` storage fields on `#[contract]` structs, their generated ZST
  `StorageKey` markers, and `__avm_init()` on contract structs remain exactly as today.
- `#[interface]` traits may use state traits as supertraits; default `#[method]` bodies
  call `self.<getter>()`; `interface_stub_impl!` and explicit overrides are unchanged.
- Backend ARC-56/IR collection:
  - collect direct `#[contract]` fields;
  - discover local `#[contract_state]` trait impls for the contract and recursively collect
    marked state-trait supertraits (dedup by trait `DefId`);
  - instantiate getter return types with impl trait-ref generic args;
  - merge schema/keys/maps and apply duplicate key/prefix/field-name diagnostics across all
    sources; explicit `state_totals(...)` remains authoritative.

### 2.2 Removed

- `#[contract_state]` on structs (macro rejects non-trait items with a migration hint).
- `#[flatten]` fields, `validate_flatten_field_type`, `flatten`/`flatten_ty` spec fields,
  `__avm_flatten:<field>` metadata, base-type `__avm_init()` delegation, and generated
  `Deref`/`DerefMut` impls.
- Backend `attrs::flatten_fields` / `parse_flatten_alias`, flatten branches/cycles/missing
  field diagnostics in `StorageMetaCollector::collect_struct`, and any `__avm_flatten`
  handling.
- Legacy struct/flatten docs and fixtures/tests (except historical completed plans, which
  are not rewritten).

---

## 3. Complete Inventory of Legacy Code & Coverage

| Area | Path | Action |
|---|---|---|
| Macro dispatch | `crates/avm-macros/src/contract.rs` (`expand_contract_state`) | Trait-only; reject struct with actionable diagnostic |
| Macro struct expansion | `crates/avm-macros/src/contract.rs` (`StorageFieldSpec`, `validate_flatten_field_type`, `expand_state_struct`) | Keep `#[contract]` direct `#[state]` fields + `__avm_init`; remove flatten parsing/metadata/init and `Deref` generation; explicitly reject `#[flatten]` |
| Macro docs | `crates/avm-macros/src/lib.rs`, docs/comments in `contract.rs`/`interface.rs` | Document traits only; remove legacy struct/`#[flatten]` claims |
| Backend attrs | `crates/rustc_codegen_avm/src/attrs.rs` | Remove flatten alias parsing/`flatten_fields` + tests; keep `__avm_contract_state` trait helper and `contract_state_totals` |
| Backend ARC-56 | `crates/rustc_codegen_avm/src/arc56.rs` (`collect_struct`, `collect_state_traits`) | Remove flatten traversal/cycle/non-state diagnostics and `stack`; keep direct fields + trait collection/DFS/merge |
| Legacy fixtures | `tests/fixtures/inheritance_ergonomics.rs`, `inheritance_nested.rs`, `inheritance_multi_flatten.rs`, `inheritance_equiv_derived.rs`, `inheritance_equiv_flat.rs` | Port useful coverage to trait fixtures, remove legacy fixtures |
| Legacy tests | `crates/cargo-avm/tests/inheritance_ergonomics.rs`; flatten cases in `crates/cargo-avm/tests/validation_errors.rs` | Replace with trait-state equivalents and compile-fail rejection checks |
| Active docs | `AGENTS.md`, `tests/puya_parity/akita_PORTING.md` | Remove legacy/deprecated compatibility wording; document trait-only rules |
| Reference example | `tests/puya_parity/akita_rewards/{common.rs,akita_rewards/src/lib.rs}` | Already trait-based; keep as reference |

Check `rustc_codegen_avm` for unrelated uses of the word `flatten` (layout SROA, box/array
fusion, template vars) and **do not remove those**—only contract-state flatten machinery.

---

## 4. Audit Baseline (Akita/xGov Rollout)

Audit of all 100 Akita/xGov sources in `tests/puya_parity` (98 contract structs + 2 passkey
LogicSigs).

### 4.1 High-confidence reusable clusters

| Cluster | Contracts | Reusable shape |
|---|---:|---|
| Classic Akita base (`version`, `akitaDAO`, `updateAkitaDAO`, `opUp`) | 53 remaining + `akita_rewards` done | 42 use `akitaDAO: GlobalState<u64>`; 11 use `akitaDAO: GlobalState<AppId>`; all `version: GlobalState<String>` |
| Fee-generator base (`akitaDAOEscrow`, `updateAkitaDAOEscrow`, `update`) | 16 (15 with methods) | Adds `akitaDAOEscrow: GlobalState<EscrowConfig>` |
| Factory contract (`childContractVersion`, `boxedContract`, `initBoxedContract`, `loadBoxedContract`, `deleteBoxedContract`, `optIn`, `optInCost`) | 7 full factories | 6 use `akitaDAO: GlobalState<u64>` + `boxedContract: Box<Bytes>`; `akita_abstracted_account_factory` uses `GlobalState<AppId>` + `BoxRef` |
| `ChildContract` (`funder`) | 6 | `funder: GlobalState<FunderInfo>` |
| `GuildConsensusBase` | 3 | `guild`, `activeBallots`, `activated`, `ballots`, `votes` + many identical helpers/defaults |
| `GuildProgramRegistry` (`programs`, `loadProgram`, `programMbr`, `programFunding`) | 2 | `GuildFactory` and `GuildConsensusFactory` |
| Gate sub-gates | 17 of 18 | `registryCursor`, `registrationShape`, `checkShape`, `version`, `akitaDAO`; all 18 except `NFDGate` share `registryCursor`; `registry` BoxMap value type varies per gate |
| xGov registry config | 2 (`XGovRegistry`, `XgovRegistryMock`) | Mock's 32 fields are an exact subset of Registry's 50 fields (same types/keys/attrs; both `key_type = "AVMBytes"`) |

### 4.2 Per-group map

| Group | Total | Recommended migration |
|---|---:|---|
| `akita_arc58_account` | 6 | Only factory uses shared factory base; others standalone/stateless. |
| `akita_arc58_dao` | 4 | No shared base storage; skip. |
| `akita_arc58_guild_consensus` | 4 | 3 consensus contracts share `GuildConsensusState` + trait; factory shares Akita/fee base and program registry. |
| `akita_arc58_guild_core` | 2 | `GuildFactory` shares Akita/fee/program-registry pieces; `Guild` has only trivial `version`/`opUp` overlap. |
| `akita_arc58_plugins_market` | 5 | 4 plugins share `version`, `akitaDAO`, `factory`, `updateAkitaDAO`, `opUp`; `AkitaDAOPlugin` standalone. |
| `akita_arc58_plugins_nfd` | 6 | `HyperSwapPlugin` Akita base only; others standalone/mocks. Optional consistency-only migration. |
| `akita_arc58_plugins_small` | 11 | Mostly standalone/stateless; `GatePlugin` is the only classic base user. Optional. |
| `akita_arc58_plugins_social` | 3 | `RevenueManagerPlugin` + `AkitaSocialPlugin` share classic base; `MetaPlugin` uses GrantPolicy `registry`. |
| `akita_arc58_plugins_staking` | 5 | 3 plugins (`rewards`, `staking`, `subscriptions`) share classic base; `StakingPoolPlugin` has `version`/`akitaDAO` but no `updateAkitaDAO`/`opUp` ABI; `GuildPlugin` standalone. |
| `akita_auction_poll` | 4 | All 4 classic base; both factories full factory base; `Auction` also fee-generator; `Auction`/`Poll` share `funder`. |
| `akita_gates_a` | 11 | 10 sub-gates share gate base; `NFDGate` smaller subset; top-level `Gate` uses classic base only. |
| `akita_gates_b` | 8 | All 8 share gate base. |
| `akita_marketplace` | 6 | `Listing`, `Marketplace`, `Meta` share fee/base storage (`Listing` lacks `update*` ABI methods); `Marketplace` is also a full factory; sunset/stub contracts standalone. |
| `akita_raffle_collectible` | 3 | `Raffle` + `RaffleFactory` share Akita/fee base methods; factory base; `CollectibleVariations` standalone. |
| `akita_rewards` | 1 | Already migrated to trait-based `AkitaBaseState` (reference example). Do not redo. |
| `akita_social_core` | 1 | `AkitaSocial` can adopt fee/base state for consistency only; no intra-group dedup. Optional. |
| `akita_social_other` | 5 | All 5 classic base (`update`, `updateAkitaDAO`, `opUp` identical); `InferenceNetwork` also fee-generator. |
| `akita_staking` | 5 | `Staking` + `PrizeBoxFactory` classic base; factory base; `Escrow`, `EscrowFactory`, `PrizeBox` standalone/child-only. |
| `akita_staking_pool` | 2 | `StakingPool` + `StakingPoolFactory` share fee/base state and factory base. |
| `akita_subscriptions` | 1 | `Subscriptions` fee-generator/base consistency only. Optional. |
| `xgov` | 5 | `XgovRegistry` + `XgovRegistryMock` share `XgovRegistryConfigState`; `Council`, `Proposal`, `XGovSubscriberAppMock` have no meaningful shared state. |

### 4.3 Explicitly out of scope / low value

- `akita_arc58_dao` contracts, `AkitaDAOTypes`, `AkitaDAOProposalValidator`.
- `AkitaDAOPlugin`, `AbstractedAccountBalanceReader`, `AbstractedAccountMBR`,
  `Arc58AgentProbePlugin`, `Arc58AgentRevoker`.
- NFD mocks, HaystackRouterPlugin, most `plugins_small` flow plugins, passkey LogicSigs.
- `Escrow`, `EscrowFactory`, `PrizeBox` (standalone storage; `PrizeBox` has one `funder`
  field but no base methods).
- `CollectibleVariations`, `SunsetContract`, `WalletFactorySunsetContract`,
  `AbstractedAccountUpdateStub`.
- `xgov/council`, `xgov/proposal`, `xgov/xgov_subscriber_app_mock` (only trivial shared
  helpers/`op_up`; not worth interface dispatch overhead).
- `akita_arc58_plugins_small/akita_update_akita_dao_plugin`: has `version`/`akitaDAO`
  fields but a different ABI surface; leave standalone unless a reusable state proves
  useful.

---

## 5. Migration Conventions & Constraints

### 5.1 Where shared state/traits live

- Keep definitions **group-local** in each `akita_<group>/common.rs` for the first pass;
  contract crates already include it via `#[path = "../../common.rs"] mod common;`.
- Cross-group sharing (e.g. guild program registry, social base methods) requires a new
  shared module under `tests/puya_parity/` and explicit relative `#[path]` imports; only
  introduce one if a phase has a clear cross-group win. Otherwise duplicate the small
  state/trait wrapper per group.
- xGov shared state goes in `tests/puya_parity/xgov/common.rs` (already shared by all five
  xGov crates).

### 5.2 Required rules

1. **Preserve public state metadata.** Base state trait getters (and any direct contract
   fields) keep exact Rust spelling (e.g. `akitaDAO`, not `akita_dao`), exact
   `#[state(key = ...)]` / `key_prefix` / `key_type` / `value_type` attrs, and return/field
   types. Field order inside state objects is not semantically compared, but schema totals and
   key/map entries are.
2. **Keep explicit `state_totals(...)`** on contracts that have it; recursive auto-counting
   must still match if totals are removed, but do not churn them in this migration.
3. **State trait getters are public trait methods.** The macro emits `pub` ZST key markers, so
   shared state traits in `common.rs` can be implemented from contract modules without
   visibility errors; direct contract `#[state]` fields remain on the contract struct as before.
4. **Compose via multiple state trait impls and/or trait supertraits.** There is no
   one-`#[flatten]` limit and no outer-target `Deref` required: implement each reusable state
   trait on the contract (`impl AkitaBaseState for Contract {}`) or inherit through state-trait
   supertraits (`trait FactoryState: AkitaBaseState + FeeState`). Trait default bodies call
   `self.<getter>()` (e.g. `self.version()`).
5. **Do not put contract-specific variable-typed fields in shared state.** E.g. keep each
   gate's `registry: BoxMap<u64, GateRegistryInfo>` on the gate contract when the value
   type differs.
6. **No field-name collisions** across state traits/supertraits + direct contract fields. The
   backend rejects duplicate storage field names/keys/prefixes across all sources; adjust
   structure, not diagnostics.
7. **Method order must match reference ARC-56.** When using interfaces, set
   `method_order = "explicit_first"` on the contract impl and order `interfaces = [...]`
   so appended interface methods match the reference’s base-method order. Methods that sit
   mid-list in the reference (e.g. `mbr` in some contracts, `create` in guild contracts)
   stay explicit or go in a separate interface ordered after/before as needed.
8. **ABI names stay unchanged.** Use `#[method(name = "...")]` in trait defaults where the
   Rust method name is snake_case but reference ABI is camelCase (and match existing
   argument/return types exactly).
9. **Do not add state supertraits to existing C2C client interface traits** (`XGovRegistryInterface`,
   `Arc58Registry`, `NfdRegistry`, `NfdInstance`, etc.): `#[interface]` skips typed-client
   generation for supertrait interfaces. Add new local traits for defaults.
10. **Type divergence is intentional, not normalized silently.** If a group has both
    `GlobalState<u64>` and `GlobalState<AppId>` or `Box<Bytes>` and `BoxRef`, either use
    separate state traits or explicitly normalize the getter and all its uses in a
    dedicated change with parity + bytecode verification.
11. **Generic state traits are supported when type variance is intentional.** A
    `#[avm_sdk::contract_state] trait State<T>` can be implemented as
    `impl State<u64> for Contract {}` (the backend instantiates getter return types with the
    impl trait-ref args); still keep concrete per-group traits where they are clearer, and
    avoid generics only for cosmetic deduplication.
12. **Don't break standalone `helper` functions.** Shared trait default bodies may call trait
    helper/state-getter methods and group `common.rs` helpers; inherent contract helper methods
    are not visible inside a trait default body.

### 5.3 Verification per changed group

Run after each group migration:

```bash
cargo +nightly-2026-12-27 build --offline
PUYA_PARITY_FILTER=<group> cargo +nightly-2026-12-27 test --offline \
  -p cargo-avm --test puya_parity -- --nocapture
python3 tests/puya_parity/compare.py
```

The parity harness runs `arc56_compare.py` (semantic ARC-56 + method order) and
`arc56_validate.py`; `compare.py` reports bytecode deltas. For groups with local algod,
run `tests/localnet/verify_teal.sh` on representative changed approval/clear TEAL.

Final gate:

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
python3 tests/puya_parity/compare.py
```

---

## 6. Execution Phases

### Phase 0 — Freeze trait-state baseline & close coverage gaps

- [x] Capture current trait-state outputs for `tests/fixtures/trait_contract_state.rs`,
      `trait_contract_state_generic.rs`, and `akita_rewards` (ARC-56, approval/clear TEAL,
      assembled `.bin`) to compare after legacy removal. Existing `trait_contract_state`
      and `akita_rewards` artifacts/parity checks are the baseline.
- [x] Confirm the trait fixtures cover every useful legacy behavior before deleting old
      fixtures:
  - [x] all storage handle kinds (`GlobalState`, `LocalState`, `GlobalMap`, `LocalMap`,
        `Box`, `BoxRef`, `BoxMap`, `BoxVec`), including raw identifiers and key/value type
        overrides;
  - [x] non-ABI helper default methods calling getters;
  - [x] multiple state traits composed directly and via a multi-level supertrait chain/diamond
        (transitive storage collected once);
  - [x] `#[interface]` trait with state-trait supertrait (`trait Base: BaseState`;
        `#[interface] trait BaseOps: FactoryState`) and default `#[method]` bodies accessing
        multiple state traits, explicit contract override, and
        `method_order = "explicit_first"` with multiple interfaces;
  - [x] generic state trait instantiation (`State<u64>` and, if cheap, an `AppId`/`BoxRef`
        variance case);
  - [x] trait-state contract vs equivalent direct-field contract: byte-identical ARC-56,
        approval/clear TEAL, and assembled bytecode.
- [x] Add any missing assertions/fixtures now (see Phase 2 migration mapping). Confirm no
      `avm-macros`/backend fix is needed; if one is found, include a regression fixture/test.
- [x] Document the reusable per-group base-state/trait naming convention in
      `tests/puya_parity/akita_PORTING.md` (e.g. `AkitaBaseState`/`AkitaBase`,
      `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase`,
      `GateBaseState`/`GateBase`, `GuildConsensusState`/`GuildConsensusBase`).

### Phase 1 — Remove legacy macro support

- [x] `expand_contract_state`:
  - accept only `trait` items (keep no-arg check);
  - reject `struct` with a clear migration error such as:
    `#[avm_sdk::contract_state] can only be applied to a trait; declare a state trait with #[state] getters and implement it for the contract`;
  - update `#[contract_state]` rustdoc in `crates/avm-macros/src/lib.rs`.
- [x] `expand_state_struct` (now used only by `#[contract]`):
  - remove `flatten`/`flatten_ty` from `StorageFieldSpec`, `validate_flatten_field_type`,
    flatten branch/init handling, `__avm_flatten:*` aliases, and `Deref`/`DerefMut` emission;
  - detect `#[flatten]` on a contract field and emit an actionable compile error explaining
    that shared storage must be a `#[contract_state]` trait implemented for the contract
    (do not leave it as an unexplained unknown attribute);
  - preserve direct `#[state]` field parsing, key masks, ZST markers, metadata aliases,
    contract struct `__avm_init()`, and unit-struct handling.
- [x] Clean stale comments in `contract.rs` / `interface.rs` / `lib.rs` that describe
      struct `contract_state` or `Deref` supertraits (supertrait support itself stays for
      state traits).
- [x] Build and run macro unit tests.

### Phase 2 — Migrate/retire legacy fixtures & tests

Port unique coverage into trait-state tests, then delete the legacy fixtures/tests:
- [x] `inheritance_ergonomics` (all handles, stateful interface defaults, explicit override):
      ensure all assertions are represented in `tests/fixtures/trait_contract_state.rs` /
      `crates/cargo-avm/tests/trait_contract_state.rs`; then delete
      `tests/fixtures/inheritance_ergonomics.rs` and
      `crates/cargo-avm/tests/inheritance_ergonomics.rs` (or keep only a compact trait-based
      all-handles fixture if it adds distinct coverage not in `trait_contract_state`).
- [x] `inheritance_nested` (transitive storage through nested chain): replace with a
      multi-level supertrait chain / diamond case in `trait_contract_state` assertions, then
      delete `tests/fixtures/inheritance_nested.rs`.
- [x] `inheritance_multi_flatten` (multiple bases + empty state struct): covered by multiple
      state traits + direct contract fields; add an empty state trait implementation/assertion
      if needed, then delete `tests/fixtures/inheritance_multi_flatten.rs`.
- [x] `inheritance_equiv_derived` / `inheritance_equiv_flat` (flatten-vs-hand-flattened
      equivalence): create a trait-state vs direct-field equivalence pair (e.g.
      `tests/fixtures/trait_state_equiv_trait.rs` + `trait_state_equiv_direct.rs`) with
      identical methods/storage and an integration test in `trait_contract_state.rs`
      asserting identical ARC-56, approval/clear TEAL, and assembled bytecode; delete the old
      equivalence fixtures.
- [x] `crates/cargo-avm/tests/validation_errors.rs`:
  - remove flatten-specific tests (`rejects_flatten_*`,
    `rejects_ambiguous_deref_access_with_multiple_flatten_fields`,
    `rejects_duplicate_*_across_flattened_base`);
  - remove/replace `rejects_contract_state_on_unsupported_item` with explicit cases:
    - `#[contract_state]` on a struct rejected with the new trait-only diagnostic;
    - `#[flatten]` on a contract field rejected with the migration hint diagnostic;
  - keep malformed state-trait method tests and duplicate key/field diagnostics across
    direct contract fields + state traits.
- [x] Ensure `cargo-avm` tests/helpers no longer reference deleted fixture names.

### Phase 3 — Remove legacy backend support

- [x] `crates/rustc_codegen_avm/src/attrs.rs`:
  - remove `parse_flatten_alias`, `flatten_fields`, and their unit tests;
  - keep `is_contract_state_trait` (and marker/alias metadata parsing); simplify/rename
    `is_contract_state` if it is only used by trait checks.
- [x] `crates/rustc_codegen_avm/src/arc56.rs`:
  - remove `flatten_fields`/`found_flatten`, flatten field branch, base `__avm_init`/cycle
    checks, missing-flatten diagnostics, and `stack` traversal parameter from
    `collect_struct`; rename/document it as direct contract-field collection if helpful;
  - keep direct field storage attr recording, `collect_state_traits`/`collect_state_trait`
    recursion (marked supertraits only, dedup by `DefId`, generic arg instantiation),
    duplicate key/prefix/field-name diagnostics across direct fields + traits, and
    `state_totals(...)` overrides.
- [x] Update/remove backend unit tests that only covered flatten metadata; keep/add tests
      for trait metadata and direct-field collection.

### Phase 4 — Documentation and grep gate

- [x] Update `AGENTS.md`: state traits are the only `contract_state` form; remove legacy
      struct/`#[flatten]`/`Deref` compatibility wording; keep direct contract fields note.
- [x] Update `tests/puya_parity/akita_PORTING.md`: remove legacy/deprecation notes; keep
      trait-state example/rules and `akita_rewards` reference.
- [x] Record cleanup in `planning/completed/trait_contract_state/PLAN.md` (residual legacy
      section now notes removal completed and links this plan) when Phases 0–4 land.
- [x] Grep gate from repo root:
  ```bash
  rg -n "contract_state|flatten|Deref<Target|__avm_flatten" crates tests AGENTS.md \
    --glob '!target/**'
  ```
  Remaining matches must be only trait-state code/docs, direct `#[contract]` field support,
  unrelated layout/iterator `.flatten()` / fusion naming, historical completed plans, and
  compile-fail tests expecting rejection of legacy syntax.

### Phase 5 — Verification gate after cleanup (before parity rollout)

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
python3 tests/puya_parity/compare.py
```
- [x] Confirm trait fixture outputs (`trait_contract_state`, generic, equivalence pair) and
      `akita_rewards` TEAL/ARC-56 unchanged vs Phase 0 baseline.
- [x] Run `tests/localnet/verify_teal.sh` on representative trait-state approval/clear TEAL
      (at minimum `akita_rewards` and the trait fixture) if local algod is available.
- [x] No diff in `BENCHMARKS.md` beyond expected; document any approved delta.
- [x] Phase 5 exit: legacy macro/backend paths deleted; legacy struct/`#[flatten]` rejected
      with actionable diagnostics; direct fields and all trait-state features/tests green.

### Phase 6 — Gate contracts (`akita_gates_a`, `akita_gates_b`)

Highest payoff: 17 sub-gates share five fields; `NFDGate` has a four-field subset.

- [x] In each gate group `common.rs`, add a `#[avm_sdk::contract_state] trait GateBaseState`:
  - `#[state(key = "registry_cursor")] fn registryCursor(&self) -> GlobalState<u64>;` (17 gates only)
  - `#[state(key = "registration_shape")] fn registrationShape(&self) -> GlobalState<String>;`
  - `#[state(key = "check_shape")] fn checkShape(&self) -> GlobalState<String>;`
  - `#[state(key = "version")] fn version(&self) -> GlobalState<String>;`
  - `#[state(key = "akita_dao")] fn akitaDAO(&self) -> GlobalState<u64>;`
- [x] Add `GateBase: GateBaseState` interface trait with default bodies
  for methods whose bodies are identical across the gates:
  - `#[method(name = "updateAkitaDAO")] fn update_akita_dao(&self, akitaDAO: u64)`
    (keep gate-specific outliers explicit if any; `AssetGate`/`Gate` currently differ
    cosmetically or in helper use)
  - `#[method(name = "opUp")] fn op_up(&self) {}`
  - helper `fn new_registry_id(&self) -> u64` (17 gates; not on `NFDGate`)
  - keep `create` explicit where init differences/order require it; keep
    `getRegistrationShape`, `getEntry`, `cost`, `register`, `check` explicit because
    signatures/registry types vary per gate.
- [x] Add empty `impl GateBaseState for <Gate> {}` (and any supertrait impls) to the 17
      sub-gates; keep `registry: BoxMap<...>` direct on each contract (value type differs).
      `NFDGate` gets a smaller shared state trait (`registrationShape`, `checkShape`, `version`,
      `akitaDAO` getters) or stays standalone.
- [x] Migrate top-level `Gate` using classic `AkitaBaseState` state trait (`version`, `akitaDAO`
      getters) + `AkitaBase` trait for `update_akita_dao`/`op_up`; keep its `gateCursor`,
      `legacyCutoff`, `importsSealed`, `gateRegistry`, `subGates` direct.
- [x] Set `method_order = "explicit_first"` and order `interfaces = [GateBase]` (plus any
      extra trait) to preserve reference method order; check `create`/`getEntry` positions.
- [x] Run filtered parity and compare bytecode deltas for both gate groups; verify one
      gate with algod.

**Exit criteria:** all 19 gate contracts semantically match ARC-56 (including method order
and state keys), compile cleanly, and have documented bytecode deltas.

### Phase 7 — Guild consensus & guild factories (`akita_arc58_guild_consensus`, `akita_arc58_guild_core`)

- [x] In `akita_arc58_guild_consensus/common.rs`, add a
      `#[avm_sdk::contract_state] trait GuildConsensusState`:
  - `#[state(key = "guild")] fn guild(&self) -> GlobalState<AppId>;`
  - `#[state(key = "active_ballots")] fn activeBallots(&self) -> GlobalState<u64>;`
  - `#[state(key = "activated")] fn activated(&self) -> GlobalState<bool>;`
  - `#[state(key_prefix = "ballots")] fn ballots(&self) -> BoxMap<u64, GuildConsensusBallot>;`
  - `#[state(key_prefix = "votes")] fn votes(&self) -> BoxMap<GuildVoteKey, GuildVote>;`
- [x] Add `GuildConsensusBase: GuildConsensusState` interface trait with
      default bodies for the identical shared methods/helpers across the three consensus
      contracts (e.g. `bind_guild`, `get_ballot`, `has_voted`, `vote_mbr`,
      `consensus_action_mbr`, `resolve_proposal`, `op_up`, `initialize_consensus`,
      `require_guild`, `guild_settings`, `demonstrated_approvals`, `vote_with_power`,
      `validate_guild_settings`); leave variant-specific methods explicit
      (`configure`, `open_proposal`, `proposal_power`, `vote`, `cleanup_ballot`,
      `validate_settings`/`validate_configuration` where bodies differ) or move only once
      they can call trait-visible hooks.
- [x] Add empty `impl GuildConsensusState for FixedSignerGuildConsensus {}`,
      `impl GuildConsensusState for LockedTokenGuildConsensus {}`, and
      `impl GuildConsensusState for SubscriptionGuildConsensus {}`; keep variant-specific
      fields direct.
- [x] Add `AkitaBaseState` state trait (`version`, `akitaDAO: GlobalState<AppId>` getters) +
      `AkitaBase` trait defaults for `GuildConsensusFactory`; add `AkitaBaseState`/trait impls
      to `GuildFactory` as well (via a `FeeGeneratorState` supertrait or multiple impl if
      Phase 9 has already landed or awaiting it).
- [x] Factor shared `ProgramRegistryState` state trait (`programs: BoxMap<String, Bytes>`
      getter) with empty `impl ProgramRegistryState for ... {}` on both factories +
      `ProgramRegistryBase` trait defaults (`load_program`, `program_mbr`,
      `program_funding`) for `GuildFactory` and `GuildConsensusFactory`; decide shared
      module vs duplicate group-local definitions and pick one.
- [x] Set `method_order = "explicit_first"` for all guild contracts; check reference order
      of `create` and consensus base methods.

**Exit criteria:** 3 consensus contracts + both guild factories parity-clean; no ABI/state
drift; bytecode deltas documented.

### Phase 8 — Classic Akita base across remaining multi-contract groups

Add per-group `#[avm_sdk::contract_state] trait AkitaBaseState` (`version`, `akitaDAO` getters)
+ `AkitaBase` trait with default `updateAkitaDAO`/`opUp` (and `update` where identical),
appending `method_order = "explicit_first"` and mapping snake_case Rust names to camelCase ABI
names via `#[method(name = "...")]`. Keep getter return types exact per group (`u64` or
`AppId`), and add empty `impl AkitaBaseState for <Contract> {}` (or a state-trait supertrait
where a larger per-group state trait composes it).

- [x] `akita_social_other` (5): all five (`hyper_swap`, `inference_network`,
      `social_graph`, `social_impact`, `social_moderation`); `update` default identical.
      Keep `InferenceNetwork`'s `akitaDAOEscrow` handling for Phase 9.
- [x] `akita_arc58_plugins_market` (4): `auction_plugin`, `marketplace_plugin`,
      `poll_plugin_contract`, `raffle_plugin` share `version`, `akitaDAO`, `factory`.
      Include `factory` in the `PluginBaseState` state trait (all same key/type) or keep
      direct; empty impls plus defaults for `updateAkitaDAO`/`opUp`.
- [x] `akita_arc58_plugins_staking` (3): `rewards_plugin`, `staking_plugin`,
      `subscriptions_plugin` use `AkitaBaseState` with `GlobalState<u64>`; leave
      `staking_pool_plugin`/`guild_plugin` as-is.
- [x] `akita_arc58_plugins_social` (2): `revenue_manager_plugin`, `social_plugin`
      (`GlobalState<AppId>`); `meta_plugin` unchanged.
- [x] `akita_auction_poll` (4): all classic base fields/methods; `auction`/`poll` also have
      `funder`; factories handled with Phase 10.
- [x] `akita_marketplace` (3): `listing`, `marketplace`, `meta` share
      `version`/`akitaDAO`/`akitaDAOEscrow`; `Listing` has no `update*` ABI methods, so use
      a smaller trait or keep its methods explicit where needed.
- [x] `akita_raffle_collectible` (2): `raffle`, `raffle_factory` share Akita/fee base;
      factory Phase 10.
- [x] `akita_staking_pool` (2): `staking_pool`, `staking_pool_factory` share fee/base.
- [x] `akita_staking` (2): `staking`, `prize_box_factory` share `version`/`akitaDAO` +
      `update`/`update_akita_dao`/`op_up`; factory Phase 10.
- [x] Optional consistency-only (single-contract groups): `akita_subscriptions`,
      `akita_social_core/akita_social`, `akita_arc58_plugins_nfd/akita_hyper_swap_plugin`,
      `akita_arc58_plugins_small/akita_gate_plugin`, `akita_arc58_account/akita_abstracted_account_factory`.
      Only do these if they share a base state trait imported from a shared module or if
      readability is desired; otherwise skip.

**Exit criteria:** all listed multi-contract groups use shared `AkitaBaseState` +
`AkitaBase` defaults; full parity and bytecode report updated.

### Phase 9 — Fee-generator & child state composition

Introduce per-group `#[avm_sdk::contract_state] trait FeeGeneratorState` (`version`,
`akitaDAO`, `akitaDAOEscrow` getters) with default methods `updateAkitaDAO`,
`updateAkitaDAOEscrow`, `update`, `opUp` (and `optIn`/`optInCost` via stateless
`ContractWithOptIn` where applicable), plus `FeeGeneratorBase: FeeGeneratorState` defaults.
For contracts that also need child/base storage, compose via multiple state-trait impls and/or
trait supertraits (e.g. `FeeGeneratorState: AkitaBaseState`); trait defaults call
`self.<getter>()`.

- [x] `akita_auction_poll`: `FeeGeneratorState` for `auction`, `auction_factory` (and
      factories in Phase 10); `Poll` keeps plain `AkitaBaseState` state trait (no
      `akitaDAOEscrow` ABI methods but has funder; check field set) or includes direct
      `akitaDAOEscrow` if present in its reference; add `FunderState` via multiple impl or
      supertrait only if worthwhile.
- [x] `akita_marketplace`: `FeeGeneratorState` for `listing`, `marketplace`, `meta`;
      `Listing` uses base-only trait because it lacks `update`/`updateAkitaDAOEscrow` ABI.
- [x] `akita_raffle_collectible`: `FeeGeneratorState` for `raffle` (and factory).
- [x] `akita_staking_pool`: `FeeGeneratorState` for `staking_pool` (and factory).
- [x] `akita_subscriptions`: `FeeGeneratorState` for `subscriptions` (consistency-only).
- [x] `akita_staking`: `FeeGeneratorState` for `staking` / `prize_box_factory` as applicable.
- [x] `akita_social_core`, `akita_social_other/akita_inference_network`: `FeeGeneratorState`
      where the contract exposes `update`/`updateAkitaDAOEscrow`/`optIn`; compose with
      `AkitaBaseState` via supertrait or multiple impls if both are split (or keep one combined
      fee state).
- [x] `akita_arc58_guild_core/guild_factory`: reuse `FeeGeneratorState` with
      `ProgramRegistryState`.
- [x] Keep `ChildContract` `funder` direct unless a group has a multi-field child base;
      add a shared child `FunderState` state trait only where it removes real duplication
      without forcing trait bounds.
- [x] Update `AGENTS.md` / `tests/puya_parity/akita_PORTING.md` with the fee/child
      composition example if it differs from the existing `AkitaBaseState` example.

**Exit criteria:** fee-generator storage and default methods are shared where bodies are
equivalent; per-group parity passes; bytecode deltas reported.

### Phase 10 — Factory contracts

- [x] Define the factory base state shape as a `#[avm_sdk::contract_state] trait FactoryState`
      in a shared/group module with `#[state]` getters for:
  - `version` -> `GlobalState<String>` (key `version`)
  - `akitaDAO` -> `GlobalState<u64>` (key `akita_dao`; or AppId variant for
    `abstracted_account_factory`)
  - `akitaDAOEscrow` -> `GlobalState<EscrowConfig>`
  - `childContractVersion` -> `GlobalState<String>`
  - `boxedContract` -> `Box<Bytes>` (or `BoxRef` variant)
- [x] Define `FactoryBase: FactoryState` trait with default bodies (and
      ABI names) for:
  - `initBoxedContract`, `loadBoxedContract`, `deleteBoxedContract`
  - `optIn`, `optInCost`
  - `updateAkitaDAOEscrow`, `update`, `updateAkitaDAO`, `opUp`
  - helper methods for approval chunks/pages/refunds currently duplicated.
- [x] Migrate the six matching factories first:
      `auction_factory`, `poll_factory`, `marketplace`,
      `raffle_factory`, `prize_box_factory`, `staking_pool_factory`.
  - Add empty `impl FactoryState for <Factory> {}` (or a composed state-trait supertrait
    impl) for each factory.
  - Use `method_order = "explicit_first"` and order extra interfaces (`BaseAuction`,
    `BaseRaffle`, `BaseStakingPool`) so `mbr` appears in the reference position.
  - Normalize differing helper names/bodies inside the factory trait defaults while
    preserving error strings, payment checks, and bytecode behavior.
- [x] Handle `akita_abstracted_account_factory` separately:
  - prefer keeping its `GlobalState<AppId>` / `BoxRef` types if normalizing changes any
    codegen/layout or tests; otherwise normalize to the shared factory shape in a dedicated
    commit with full parity + algod verification.
- [x] Migrate `akita_arc58_guild_factory` and `akita_guild_consensus_factory` using the
      factory base state trait plus `ProgramRegistryState` impls where their state matches
      (they differ in `boxedContract`/`programs` and store programs instead of a child boxed
      program).
- [x] Leave `akita_wallet_factory_sunset_contract` and `akita_update_akita_dao_plugin`
      standalone unless a shared partial factory/child state trait is clearly beneficial.
- [x] Re-run full parity suite + `compare.py` and report bytecode deltas for every
      factory.

**Exit criteria:** matching factories share state/default methods with byte-identical or
documented-delta behavior; outlier decision recorded in this plan/commit message.

### Phase 11 — xGov registry state reuse

- [x] In `tests/puya_parity/xgov/common.rs`, define a
      `#[avm_sdk::contract_state] trait XgovRegistryConfigState` with `#[state]` getters for
      the exact 32 fields shared by `XGovRegistry` and `XgovRegistryMock` (same names, return
      types, keys, `value_type` overrides; getters grouped logically but name/key semantics
      unchanged).
- [x] Add empty `impl XgovRegistryConfigState for XGovRegistry {}` and
      `impl XgovRegistryConfigState for XgovRegistryMock {}`:
  - `XGovRegistry` keeps its 18 remaining fields direct; both contracts retain
    `key_type = "AVMBytes"` and explicit `state_totals(...)`.
  - `XgovRegistryMock` methods in `impl XGovRegistryInterface for XgovRegistryMock` access
    fields via trait getters (`self.xgov_council()`, etc.).
- [x] Leave `Council`, `Proposal`, and `XGovSubscriberAppMock` untouched (no meaningful
      shared state).
- [x] Verify xGov parity + `compare.py`; check mock contract bytecode and mode behavior on
      debug/release contract builds.

**Exit criteria:** registry + registry mock share one config state trait without schema/key/mode
drift; all five xGov contracts still pass parity.

### Phase 12 — Final cleanup & closeout

- [x] Remove unused fields/imports/helper duplicates left behind in migrated `lib.rs` files
      (clippy `-D warnings` must pass).
- [x] Update `tests/puya_parity/akita_PORTING.md` with per-group base-state/trait notes and
      the migration matrix/outcome.
- [x] Update `AGENTS.md` with any new reusable patterns/conventions (state-trait/supertrait
      composition, `method_order = "explicit_first"` for Akita base-method order, per-group
      common.rs rules, generic state traits supported).
- [x] Record bytecode delta summary in `BENCHMARKS.md` via `compare.py`; ensure no
      unexplained regressions (report exact deltas for changed contracts).
- [x] Run the full verification gate in §5.3; update checkboxes in this plan and move it to
      `planning/completed/trait_state_rollout/PLAN.md` with relative links fixed.
- [x] Decide follow-up rollout for optional groups (single-contract groups, xGov
      council/proposal) and record the decision here.

---

## 7. Verification Gates & Exit Criteria

### Cleanup gate (Phase 5)

- [x] Legacy macro/backend paths deleted; `#[contract_state]` struct and `#[flatten]` produce
      actionable compile errors; direct `#[contract]` fields and all trait-state features
      work.
- [x] Legacy fixtures/tests replaced by trait-state coverage including a trait-vs-direct
      bytecode/ARC-56 equivalence test; validation tests pass.
- [x] `cargo build`, workspace `clippy -D warnings`, full `cargo test`, parity suite,
      `compare.py`, and representative `verify_teal.sh` are green with no unexplained
      `BENCHMARKS.md` changes.
- [x] Active docs use trait-state terminology only; grep gate clean.

### Rollout gate (final)

- [x] All migrated groups semantically match reference ARC-56/validation; only documented
      bytecode deltas; no parity regressions.
- [x] Plan checkboxes marked and plan moved/updated appropriately.

---

## 8. Risks & Mitigations

| Risk | Mitigation |
|---|---|
| Removing flatten loses unique coverage (all handles, nested storage, equivalence) | Port assertions to trait fixtures in Phase 2 **before** deleting legacy tests; verify byte-identical TEAL/ARC-56 for trait-vs-direct equivalence. |
| Removing `#[flatten]` breaks `#[contract]` direct field expansion accidentally | Keep direct `#[contract]` field expansion + `__avm_init`; only remove flatten branch and `Deref`; cover with existing direct-field tests. |
| Users get cryptic unknown-attribute errors for `#[flatten]` / struct `#[contract_state]` | Emit explicit `compile_err` migration diagnostics in the macro; assert them in `validation_errors.rs`. |
| Stale cross-crate markers or docs reference `__avm_flatten` | Backend cleanup removes metadata handling; grep gate excludes historical plans only; rebuild all test crates after changes. |
| ARC-56 method order changes when moving methods into interfaces | Set `method_order = "explicit_first"`, order `interfaces` to match reference base-method order, keep mid-list methods explicit; comparator enforces order. |
| Method-body normalization changes semantics or error codes | Share only verified-equivalent bodies; keep differing variants explicit/override; run full parity + ARC-56 comparison + algod on changed groups. |
| `AppId` vs `u64`, `BoxRef` vs `Box<Bytes>`, helper-name differences | Keep separate state/trait variants per group; don't normalize types silently; if normalizing, verify bytecode/ABI explicitly. |
| Trait default bodies cannot call inherent contract helpers | Call free/common helpers or trait methods; `#[interface]` preserves non-method helper defaults; override via `impl Trait for Contract` when needed. |
| Duplicate field names/keys after combining state traits | Keep contract-specific fields (like per-gate `registry`) direct; rely on backend duplicate diagnostics across direct fields and state traits/supertraits in compile-fail tests. |
| Existing C2C client traits lose generated clients if given supertraits | Only create new group-local stateful traits; never add supertraits to existing client traits. |
| Interface router adds bytecode overhead | Measure every group with `compare.py`; keep interface defaults limited to shared methods and compare against baseline; document deltas. |
| Rollout bytecode/size or ABI/method-order drift | Per-group `PUYA_PARITY_FILTER` + `arc56_compare.py` + `compare.py` + algod verification; preserve `method_order = "explicit_first"` and reference key/field types. |
| Concurrent edits across parity groups/central files | Assign one group directory per subagent; central files (`manifest.tsv`, `BENCHMARKS.md`, docs, shared planning files) merged by parent only. |

---

## 9. Suggested Waves

1. **Wave 0 (cleanup):** Phases 0–5 — freeze baseline, remove legacy macro/backend code,
   migrate/retire legacy fixtures/tests, update docs, and pass the full cleanup verification
   gate.
2. **Wave A:** Phase 6 gates; Phase 7 guild consensus/guild factories.
3. **Wave B:** Phase 8 classic base clusters (`social_other`, `plugins_market`,
   `plugins_staking`, `plugins_social`, `auction_poll`, `marketplace`, `raffle`,
   `staking_pool`, `staking`).
4. **Wave C:** Phase 9 fee-generator/child composition; Phase 10 factories; Phase 11 xGov;
   Phase 12 cleanup/final verification.

Each wave should leave `cargo test --offline`, filtered parity, `compare.py`, and algod
checks green before starting the next wave.

---

## 10. Completion Record (2026-12-30)

All phases 0–12 landed in the working tree. Cleanup and rollout verification gates are green:

- `cargo +nightly-2026-12-27 build --offline`, workspace `clippy -D warnings`, full
  `cargo test --offline`, `cargo test --offline -p cargo-avm --test puya_parity` (all 100
  Akita/xGov entries + 295 artifact validations), and `python3 tests/puya_parity/compare.py`
  (algod LocalNet online) all pass.
- Trait fixtures (`trait_contract_state`, `trait_contract_state_generic`,
  `trait_contract_state_variance`, `trait_state_equiv_{trait,direct}`) and `akita_rewards`
  are byte-identical to their pre-cleanup baseline for ARC-56 and approval/clear TEAL/bin;
  the equivalence pair is byte-identical between trait-state and direct-field forms.
- Legacy `#[contract_state]` on structs and `#[flatten]` on contract fields are rejected with
  actionable macro diagnostics asserted in `crates/cargo-avm/tests/validation_errors.rs`;
  legacy inheritance fixtures/tests and backend flatten traversal/attributes are deleted.
- All 19 gate contracts, 4 guild contracts (3 consensus + 2 factories, with `akita_arc58_guild`
  unchanged), `social_other` + `social_core`, market/social/staking plugin groups,
  `auction_poll`, `marketplace`, `raffle_collectible`, `staking`, `staking_pool`,
  `subscriptions`, and xGov registry/mock are migrated to trait-state composition using
  group-local traits in each `common.rs`. `akita_rewards` remains the reference example.
- Phase 10 six matching factories (`akita_auction_factory`, `akita_poll_factory`,
  `akita_marketplace`, `akita_raffle_factory`, `akita_prize_box_factory`,
  `akita_staking_pool_factory`) share group-local `FactoryState: FeeGeneratorState` +
  `FactoryBase`; explicit outliers are `akita_guild_consensus_factory` and
  `akita_arc58_guild_factory` (program-registry/guild-specific state, no boxedContract),
  `akita_abstracted_account_factory` (keeps intentional `GlobalState<AppId>`/`BoxRef`), and
  standalone `akita_wallet_factory_sunset_contract`/`akita_update_akita_dao_plugin`.

### Optional/follow-up decisions

- Executed optional consistency migration for `akita_subscriptions` and
  `akita_social_core/akita_social`.
- Left optional single-contract `akita_arc58_plugins_nfd/akita_hyper_swap_plugin` and
  `akita_arc58_plugins_small/akita_gate_plugin` standalone; left `xgov/council`,
  `xgov/proposal`, `xgov_subscriber_app_mock`, `akita_arc58_dao`, plugin-flow contracts,
  `collectible_variations`, `escrow`/`escrow_factory`/`prize_box`, and sunset/update stubs
  unchanged (no meaningful shared state or would only add dispatch overhead).

### Bytecode delta summary

Exact per-contract assembled approval-byte deltas are recorded in `BENCHMARKS.md` by
`compare.py` (no artifact checksum/validation failures; clear programs are unchanged).
Approval deltas are explained by switching from hand-duplicated explicit methods to
`#[interface]` trait defaults + generated interface fallback dispatch/router overhead and
grouping shared subroutines. Representative deltas (baseline → current bytes): migrated
contracts typically grew by ~50–165 B; the largest increases are
`akita_subscription_guild_consensus` +164 B, `akita_fixed_signer_guild_consensus` +159 B,
`akita_arc58_guild_factory` +157 B, `akita_staking_pool_factory` +137 B,
`akita_raffle_factory` +126 B, and `akita_poll_factory` +123 B, while factory sharing
reduced `akita_marketplace` by 18 B. Untouched contracts are byte-identical. No
unexplained ABI/semantic changes.
