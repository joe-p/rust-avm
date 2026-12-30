# Inherited State Migration Plan (`rust-avm`)

Migrate the existing Akita and xGov parity contracts onto the stateful composition
primitives introduced by
[`../../completed/inheritance_ergonomics/PLAN.md`](../../completed/inheritance_ergonomics/PLAN.md):
`#[avm_sdk::contract_state]`, `#[flatten]`, generated `Deref`/`DerefMut`, and
`#[interface]` traits with `Deref` supertraits and default method bodies.

**Status:** planning / not started  
**Scope:** `tests/puya_parity/akita_*`, `tests/puya_parity/xgov`  
**Dependencies:** completed inheritance ergonomics feature
(`9d699ab`), `method_order = "explicit_first"` support in `#[contract]`

---

## 1. Goal & Non-Goals

### 1.1 Goal

Reduce duplicated storage declarations, schema bookkeeping, and base-method bodies across
the 98 Akita/xGov parity contracts by expressing the shared TypeScript/Python base classes
with the new composition primitives, **without changing any observable behavior or ABI**:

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

---

## 2. Audit Baseline

Audit of all 100 Akita/xGov sources in `tests/puya_parity` (98 contract structs + 2
passkey LogicSigs):

### 2.1 High-confidence reusable clusters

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

Per-group map:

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
| `akita_rewards` | 1 | Already migrated. Do not redo. |
| `akita_social_core` | 1 | `AkitaSocial` can adopt fee/base state for consistency only; no intra-group dedup. Optional. |
| `akita_social_other` | 5 | All 5 classic base (`update`, `updateAkitaDAO`, `opUp` identical); `InferenceNetwork` also fee-generator. |
| `akita_staking` | 5 | `Staking` + `PrizeBoxFactory` classic base; factory base; `Escrow`, `EscrowFactory`, `PrizeBox` standalone/child-only. |
| `akita_staking_pool` | 2 | `StakingPool` + `StakingPoolFactory` share fee/base state and factory base. |
| `akita_subscriptions` | 1 | `Subscriptions` fee-generator/base consistency only. Optional. |
| `xgov` | 5 | `XgovRegistry` + `XgovRegistryMock` share `XgovRegistryConfigState`; `Council`, `Proposal`, `XGovSubscriberAppMock` have no meaningful shared state. |

### 2.2 Explicitly out of scope / low value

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

## 3. Migration Conventions & Constraints

### 3.1 Where shared state/traits live

- Keep definitions **group-local** in each `akita_<group>/common.rs` for the first pass;
  contract crates already include it via `#[path = "../../common.rs"] mod common;`.
- Cross-group sharing (e.g. guild program registry, social base methods) requires a new
  shared module under `tests/puya_parity/` and explicit relative `#[path]` imports; only
  introduce one if a phase has a clear cross-group win. Otherwise duplicate the small
  state/trait wrapper per group.
- xGov shared state goes in `tests/puya_parity/xgov/common.rs` (already shared by all five
  xGov crates).

### 3.2 Required rules

1. **Preserve public state metadata.** Base struct fields keep exact Rust spelling (e.g.
   `akitaDAO`, not `akita_dao`), exact `#[state(key = ...)]` / `key_prefix` /
   `key_type` / `value_type` attrs, and field types. Field order inside state objects is
   not semantically compared, but schema totals and key/map entries are.
2. **Keep explicit `state_totals(...)`** on contracts that have it; recursive auto-counting
   must still match if totals are removed, but do not churn them in this migration.
3. **State fields must be `pub`** in shared `contract_state` structs so the contract module
   can access them via `Deref`.
4. **One `#[flatten]` field per contract** for automatic `Deref`/`DerefMut`. Compose multiple
   bases through a nested chain:
   `FactoryState { #[flatten] fee: FeeGeneratorState, ... }` and
   `FeeGeneratorState { #[flatten] akita: AkitaBaseState, ... }`.
   Trait default methods that need inherited fields should use a supertrait targeting the
   contract's outermost flatten type (`Deref<Target = FactoryState>`) and rely on Rust's
   transitive auto-deref.
5. **Do not put contract-specific variable-typed fields in shared state.** E.g. keep each
   gate's `registry: BoxMap<u64, GateRegistryInfo>` on the gate contract when the value
   type differs.
6. **No field-name collisions** across flattened bases + contract fields. The backend
   rejects duplicate storage field names/keys/prefixes; adjust structure, not diagnostics.
7. **Method order must match reference ARC-56.** When using interfaces, set
   `method_order = "explicit_first"` on the contract impl and order `interfaces = [...]`
   so appended interface methods match the reference’s base-method order. Methods that sit
   mid-list in the reference (e.g. `mbr` in some contracts, `create` in guild contracts)
   stay explicit or go in a separate interface ordered after/before as needed.
8. **ABI names stay unchanged.** Use `#[method(name = "...")]` in trait defaults where the
   Rust method name is snake_case but reference ABI is camelCase (and match existing
   argument/return types exactly).
9. **Do not add state supertraits to existing C2C client interface traits** (`XGovRegistryInterface`,
   `Arc58Registry`, `NfdRegistry`, `NfdInstance`, etc.): `#[interface]` currently skips
   typed-client generation for supertrait interfaces. Add new local traits for defaults.
10. **Type divergence is intentional, not normalized silently.** If a group has both
    `GlobalState<u64>` and `GlobalState<AppId>` or `Box<Bytes>` and `BoxRef`, either use
    separate state structs/traits or explicitly normalize the field and all its uses in a
    dedicated change with parity + bytecode verification.
11. **No generic `contract_state` unless added deliberately.** The macro does not support
    generic struct/trait parameters today; use concrete per-type state structs.
12. **Don't break standalone `helper` functions.** Shared trait default bodies must only
    call group `common.rs` helpers or trait methods; inherent contract helper methods are
    not visible inside a trait default body.

### 3.3 Verification per changed group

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

## 4. Phased Work Plan

### Phase 0 — Verify nested composition prerequisites

- [ ] Add/extend a fixture under `tests/fixtures/` (or extend `inheritance_nested.rs` /
      `inheritance_ergonomics.rs`) proving an `#[interface]` with a `Deref<Target = MidState>`
      supertrait can have a default `#[method]` body accessing both `MidState` fields and
      transitively auto-deref'd `BaseState` fields, including an explicit contract override.
- [ ] Verify `method_order = "explicit_first"` behavior with multiple interfaces whose
      methods append in the reference order; add a focused assertion if not already covered.
- [ ] Document the reusable per-group base-state/trait naming convention in
      `tests/puya_parity/akita_PORTING.md` (e.g. `AkitaBaseState`/`AkitaBase`,
      `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase`,
      `GateBaseState`/`GateBase`, `GuildConsensusState`/`GuildConsensusBase`).
- [ ] Confirm no changes are needed in `avm-macros`/backend for nested trait defaults; if a
      small macro fix is required, include a regression fixture/test.

**Exit criteria:** nested-state trait default fixture + explicit override + method order
all compile and pass tests before touching parity contracts.

### Phase 1 — Gate contracts (`akita_gates_a`, `akita_gates_b`)

Highest payoff: 17 sub-gates share five fields; `NFDGate` has a four-field subset.

- [ ] In each gate group `common.rs`, add a `GateBaseState`:
  - `registryCursor: GlobalState<u64>` key `registry_cursor` (17 gates only)
  - `registrationShape: GlobalState<String>` key `registration_shape`
  - `checkShape: GlobalState<String>` key `check_shape`
  - `version: GlobalState<String>` key `version`
  - `akitaDAO: GlobalState<u64>` key `akita_dao`
- [ ] Add `GateBase: Deref<Target = GateBaseState>` interface trait with default bodies
  for methods whose bodies are identical across the gates:
  - `#[method(name = "updateAkitaDAO")] fn update_akita_dao(&self, akitaDAO: u64)`
    (keep gate-specific outliers explicit if any; `AssetGate`/`Gate` currently differ
    cosmetically or in helper use)
  - `#[method(name = "opUp")] fn op_up(&self) {}`
  - helper `fn new_registry_id(&self) -> u64` (17 gates; not on `NFDGate`)
  - keep `create` explicit where init differences/order require it; keep
    `getRegistrationShape`, `getEntry`, `cost`, `register`, `check` explicit because
    signatures/registry types vary per gate.
- [ ] Flatten `GateBaseState` into the 17 sub-gates; keep `registry: BoxMap<...>` direct
      on each contract (value type differs). `NFDGate` gets a smaller shared state
      (`registrationShape`, `checkShape`, `version`, `akitaDAO`) or stays standalone.
- [ ] Migrate top-level `Gate` using classic `AkitaBaseState { version, akitaDAO }` +
      `AkitaBase` trait for `update_akita_dao`/`op_up`; keep its `gateCursor`,
      `legacyCutoff`, `importsSealed`, `gateRegistry`, `subGates` direct.
- [ ] Set `method_order = "explicit_first"` and order `interfaces = [GateBase]` (plus any
      extra trait) to preserve reference method order; check `create`/`getEntry` positions.
- [ ] Run filtered parity and compare bytecode deltas for both gate groups; verify one
      gate with algod.

**Exit criteria:** all 19 gate contracts semantically match ARC-56 (including method order
and state keys), compile cleanly, and have documented bytecode deltas.

### Phase 2 — Guild consensus & guild factories (`akita_arc58_guild_consensus`, `akita_arc58_guild_core`)

- [ ] In `akita_arc58_guild_consensus/common.rs`, add `GuildConsensusState`:
  - `guild: GlobalState<AppId>` key `guild`
  - `activeBallots: GlobalState<u64>` key `active_ballots`
  - `activated: GlobalState<bool>` key `activated`
  - `ballots: BoxMap<u64, GuildConsensusBallot>` key_prefix `ballots`
  - `votes: BoxMap<GuildVoteKey, GuildVote>` key_prefix `votes`
- [ ] Add `GuildConsensusBase: Deref<Target = GuildConsensusState>` interface trait with
      default bodies for the identical shared methods/helpers across the three consensus
      contracts (e.g. `bind_guild`, `get_ballot`, `has_voted`, `vote_mbr`,
      `consensus_action_mbr`, `resolve_proposal`, `op_up`, `initialize_consensus`,
      `require_guild`, `guild_settings`, `demonstrated_approvals`, `vote_with_power`,
      `validate_guild_settings`); leave variant-specific methods explicit
      (`configure`, `open_proposal`, `proposal_power`, `vote`, `cleanup_ballot`,
      `validate_settings`/`validate_configuration` where bodies differ) or move only once
      they can call trait-visible hooks.
- [ ] Flatten `GuildConsensusState` into `FixedSignerGuildConsensus`,
      `LockedTokenGuildConsensus`, and `SubscriptionGuildConsensus`; keep variant-specific
      fields direct.
- [ ] Add `AkitaBaseState` (`version`, `akitaDAO: GlobalState<AppId>`) +
      `AkitaBase` trait defaults for `GuildConsensusFactory`; add `AkitaBaseState`/trait to
      `GuildFactory` as well (via a `FeeGeneratorState` if Phase 4 has already landed or
      awaiting it).
- [ ] Factor shared `ProgramRegistryState` (`programs: BoxMap<String, Bytes>`) +
      `ProgramRegistryBase` trait defaults (`load_program`, `program_mbr`,
      `program_funding`) for `GuildFactory` and `GuildConsensusFactory`; decide shared
      module vs duplicate group-local definitions and pick one.
- [ ] Set `method_order = "explicit_first"` for all guild contracts; check reference order
      of `create` and consensus base methods.

**Exit criteria:** 3 consensus contracts + both guild factories parity-clean; no ABI/state
drift; bytecode deltas documented.

### Phase 3 — Classic Akita base across remaining multi-contract groups

Add per-group `AkitaBaseState` (`version`, `akitaDAO`) + `AkitaBase` trait with default
`updateAkitaDAO`/`opUp` (and `update` where identical), appending `method_order =
"explicit_first"` and mapping snake_case Rust names to camelCase ABI names via
`#[method(name = "...")]`. Keep field types exact per group (`u64` or `AppId`).

- [ ] `akita_social_other` (5): all five (`hyper_swap`, `inference_network`,
      `social_graph`, `social_impact`, `social_moderation`); `update` default identical.
      Keep `InferenceNetwork`'s `akitaDAOEscrow` handling for Phase 4.
- [ ] `akita_arc58_plugins_market` (4): `auction_plugin`, `marketplace_plugin`,
      `poll_plugin_contract`, `raffle_plugin` share `version`, `akitaDAO`, `factory`.
      Include `factory` in `PluginBaseState` (all same key/type) or keep direct; defaults
      for `updateAkitaDAO`/`opUp`.
- [ ] `akita_arc58_plugins_staking` (3): `rewards_plugin`, `staking_plugin`,
      `subscriptions_plugin` use `AkitaBaseState` with `GlobalState<u64>`; leave
      `staking_pool_plugin`/`guild_plugin` as-is.
- [ ] `akita_arc58_plugins_social` (2): `revenue_manager_plugin`, `social_plugin`
      (`GlobalState<AppId>`); `meta_plugin` unchanged.
- [ ] `akita_auction_poll` (4): all classic base fields/methods; `auction`/`poll` also have
      `funder`; factories handled with Phase 5.
- [ ] `akita_marketplace` (3): `listing`, `marketplace`, `meta` share
      `version`/`akitaDAO`/`akitaDAOEscrow`; `Listing` has no `update*` ABI methods, so use
      a smaller trait or keep its methods explicit where needed.
- [ ] `akita_raffle_collectible` (2): `raffle`, `raffle_factory` share Akita/fee base;
      factory Phase 5.
- [ ] `akita_staking_pool` (2): `staking_pool`, `staking_pool_factory` share fee/base.
- [ ] `akita_staking` (2): `staking`, `prize_box_factory` share `version`/`akitaDAO` +
      `update`/`update_akita_dao`/`op_up`; factory Phase 5.
- [ ] Optional consistency-only (single-contract groups): `akita_subscriptions`,
      `akita_social_core/akita_social`, `akita_arc58_plugins_nfd/akita_hyper_swap_plugin`,
      `akita_arc58_plugins_small/akita_gate_plugin`, `akita_arc58_account/akita_abstracted_account_factory`.
      Only do these if they share a base struct imported from a shared module or if
      readability is desired; otherwise skip.

**Exit criteria:** all listed multi-contract groups use shared `AkitaBaseState` +
`AkitaBase` defaults; full parity and bytecode report updated.

### Phase 4 — Fee-generator & child state composition

Introduce per-group `FeeGeneratorState` (`version`, `akitaDAO`, `akitaDAOEscrow`) with
default methods `updateAkitaDAO`, `updateAkitaDAOEscrow`, `update`, `opUp` (and
`optIn`/`optInCost` via stateless `ContractWithOptIn` where applicable), plus
`FeeGeneratorBase: Deref<Target = FeeGeneratorState>` defaults. For contracts that also
need child/base storage, compose via nested flatten chains and define trait supertraits
against the outermost state.

- [ ] `akita_auction_poll`: `FeeGeneratorState` for `auction`, `auction_factory` (and
      factories in Phase 5); `Poll` keeps plain `AkitaBaseState` (no `akitaDAOEscrow` ABI
      methods but has funder; check field set) or includes direct `akitaDAOEscrow` if
      present in its reference; add `FunderState` nesting only if worthwhile.
- [ ] `akita_marketplace`: `FeeGeneratorState` for `listing`, `marketplace`, `meta`;
      `Listing` uses base-only trait because it lacks `update`/`updateAkitaDAOEscrow` ABI.
- [ ] `akita_raffle_collectible`: `FeeGeneratorState` for `raffle` (and factory).
- [ ] `akita_staking_pool`: `FeeGeneratorState` for `staking_pool` (and factory).
- [ ] `akita_subscriptions`: `FeeGeneratorState` for `subscriptions` (consistency-only).
- [ ] `akita_staking`: `FeeGeneratorState` for `staking` / `prize_box_factory` as applicable.
- [ ] `akita_social_core`, `akita_social_other/akita_inference_network`: `FeeGeneratorState`
      where the contract exposes `update`/`updateAkitaDAOEscrow`/`optIn`; nested with
      `AkitaBaseState` if both are split (or keep one combined fee state).
- [ ] `akita_arc58_guild_core/guild_factory`: reuse `FeeGeneratorState` with
      `ProgramRegistryState`.
- [ ] Keep `ChildContract` `funder` direct unless a group has a multi-field child base;
      add a nested child state only where it removes real duplication without breaking
      `Deref` trait bounds.
- [ ] Update `AGENTS.md` / `tests/puya_parity/akita_PORTING.md` with the fee/child
      composition example if it differs from the existing `AkitaBaseState` example.

**Exit criteria:** fee-generator storage and default methods are shared where bodies are
equivalent; per-group parity passes; bytecode deltas reported.

### Phase 5 — Factory contracts

- [ ] Define the factory base state shape in a shared/group module:
  - `version: GlobalState<String>`
  - `akitaDAO: GlobalState<u64>` (or AppId variant for `abstracted_account_factory`)
  - `akitaDAOEscrow: GlobalState<EscrowConfig>`
  - `childContractVersion: GlobalState<String>`
  - `boxedContract: Box<Bytes>` (or `BoxRef` variant)
- [ ] Define `FactoryBase: Deref<Target = FactoryState>` trait with default bodies (and
      ABI names) for:
  - `initBoxedContract`, `loadBoxedContract`, `deleteBoxedContract`
  - `optIn`, `optInCost`
  - `updateAkitaDAOEscrow`, `update`, `updateAkitaDAO`, `opUp`
  - helper methods for approval chunks/pages/refunds currently duplicated.
- [ ] Migrate the six matching factories first:
      `auction_factory`, `poll_factory`, `marketplace`,
      `raffle_factory`, `prize_box_factory`, `staking_pool_factory`.
  - Use `method_order = "explicit_first"` and order extra interfaces (`BaseAuction`,
    `BaseRaffle`, `BaseStakingPool`) so `mbr` appears in the reference position.
  - Normalize differing helper names/bodies inside the factory trait defaults while
    preserving error strings, payment checks, and bytecode behavior.
- [ ] Handle `akita_abstracted_account_factory` separately:
  - prefer keeping its `GlobalState<AppId>` / `BoxRef` types if normalizing changes any
    codegen/layout or tests; otherwise normalize to the shared factory shape in a dedicated
    commit with full parity + algod verification.
- [ ] Migrate `akita_arc58_guild_factory` and `akita_guild_consensus_factory` using the
      factory base plus `ProgramRegistryState` where their state matches (they differ in
      `boxedContract`/`programs` and store programs instead of a child boxed program).
- [ ] Leave `akita_wallet_factory_sunset_contract` and `akita_update_akita_dao_plugin`
      standalone unless a shared partial factory/child state is clearly beneficial.
- [ ] Re-run full parity suite + `compare.py` and report bytecode deltas for every
      factory.

**Exit criteria:** matching factories share state/default methods with byte-identical or
documented-delta behavior; outlier decision recorded in this plan/commit message.

### Phase 6 — xGov registry state reuse

- [ ] In `tests/puya_parity/xgov/common.rs`, define
      `#[avm_sdk::contract_state] pub struct XgovRegistryConfigState` containing the exact
      32 fields shared by `XGovRegistry` and `XgovRegistryMock` (same names, types, keys,
      `value_type` overrides; fields grouped logically but name/key semantics unchanged).
- [ ] Flatten `XgovRegistryConfigState` into both `XGovRegistry` and `XgovRegistryMock`:
  - `XGovRegistry` keeps its 18 remaining fields direct; both contracts retain
    `key_type = "AVMBytes"` and explicit `state_totals(...)`.
  - `XgovRegistryMock` methods in `impl XGovRegistryInterface for XgovRegistryMock` access
    fields via generated `Deref` (`self.xgov_council`, etc.).
- [ ] Leave `Council`, `Proposal`, and `XGovSubscriberAppMock` untouched (no meaningful
      shared state).
- [ ] Verify xGov parity + `compare.py`; check mock contract bytecode and mode behavior on
      debug/release contract builds.

**Exit criteria:** registry + registry mock share one config state without schema/key/mode
drift; all five xGov contracts still pass parity.

### Phase 7 — Final cleanup & rollout decision

- [ ] Remove unused fields/imports/helper duplicates left behind in migrated `lib.rs` files
      (clippy `-D warnings` must pass).
- [ ] Update `tests/puya_parity/akita_PORTING.md` with per-group base-state/trait notes and
      the migration matrix/outcome.
- [ ] Update `AGENTS.md` with any new reusable patterns/conventions (nested state chains,
      `method_order = "explicit_first"` for Akita base-method order, per-group common.rs
      rules, no generic `contract_state` yet).
- [ ] Record bytecode delta summary in `BENCHMARKS.md` via `compare.py`; ensure no
      unexplained regressions (report exact deltas for changed contracts).
- [ ] Run the full verification gate in §3.3; update this plan's checkboxes and move the
      file to `planning/completed/inheritance_ergonomics_migration/PLAN.md` with relative
      links fixed.
- [ ] Decide follow-up rollout for optional groups (single-contract groups, xGov
      council/proposal) and record the decision here.

---

## 5. Risks & Mitigations

| Risk | Mitigation |
|---|---|
| ARC-56 method order changes when moving methods into interfaces | Set `method_order = "explicit_first"`, order `interfaces` to match reference base-method order, keep mid-list methods explicit; comparator enforces order. |
| Method-body normalization changes semantics or error codes | Share only verified-equivalent bodies; keep differing variants explicit/override; run full parity + ARC-56 comparison + algod on changed groups. |
| `AppId` vs `u64`, `BoxRef` vs `Box<Bytes>`, helper-name differences | Keep separate state/trait variants per group; don't normalize types silently; if normalizing, verify bytecode/ABI explicitly. |
| Multiple base states cannot all be `Deref` targets | Use nested `contract_state` chains with one outer `#[flatten]` per contract and traits targeting the outer state; transitive auto-deref for fields. |
| Trait default bodies cannot call inherent contract helpers | Call free/common helpers or trait methods; `#[interface]` preserves non-method helper defaults; override via `impl Trait for Contract` when needed. |
| Duplicate field names/keys after flattening | Keep contract-specific fields (like per-gate `registry`) direct; rely on backend duplicate diagnostics in compile-fail tests. |
| Existing C2C client traits lose generated clients if given supertraits | Only create new group-local stateful traits; never add supertraits to existing client traits. |
| Interface router adds bytecode overhead | Measure every group with `compare.py`; keep interface defaults limited to shared methods and compare against baseline; document deltas. |
| Concurrent edits across groups/group common files | Assign one group directory per subagent; central files (`manifest.tsv`, `BENCHMARKS.md`, docs) merged by parent only. |

---

## 6. Suggested Waves

1. **Wave A:** Phase 0 fixture/prereq verification; Phase 1 gates; Phase 2 guild
   consensus/guild factories.
2. **Wave B:** Phase 3 classic base clusters (social_other, plugins_market,
   plugins_staking, plugins_social, auction_poll, marketplace, raffle, staking_pool,
   staking).
3. **Wave C:** Phase 4 fee-generator/child nesting; Phase 5 factories; Phase 6 xGov;
   Phase 7 cleanup/final verification.

Each wave should leave `cargo test --offline`, filtered parity, `compare.py`, and
algod checks green before starting the next wave.
