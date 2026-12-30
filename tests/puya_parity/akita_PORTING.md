# Porting Akita smart contracts to `tests/puya_parity`

Reference sources + precompiled Puya-TS artifacts are in the `tests/references/akita-sc` submodule:

- TypeScript sources: `tests/references/akita-sc/projects/akita-sc/smart_contracts/**/*.algo.ts`
- Shared TS utils/types/constants: `tests/references/akita-sc/projects/akita-sc/smart_contracts/utils/**`
- Reference artifacts (approval/clear TEAL, `*.arc56.json`, `*.puya.map`):
  `tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/**`

Each subagent owns exclusively one directory:

```text
tests/puya_parity/akita_<group>/
  common.rs              # optional group-local shared constants/types/helpers (not shared across agents)
  <contract_id>/Cargo.toml
  <contract_id>/src/lib.rs
  <contract_id>/Cargo.lock
  manifest.tsv           # 6-column TSV snippet for this group's completed contracts
```

Do **not** edit any shared file (`tests/puya_parity/manifest.tsv`, `BENCHMARKS.md`,
`tests/puya_parity/compare.py`, `crates/**`, `tests/puya_parity/akita_PORTING.md`) or another
agent's `akita_<group>/` directory. The parent session merges each group's `manifest.tsv` and
regenerates the benchmark report.

## Crate conventions

- Contract IDs are snake_case and prefixed with `akita_` (e.g. `akita_rewards`). The Cargo package
  name must exactly equal the contract ID; the parity harness looks for
  `target/.../build/<contract_id>/<contract_id>.approval.teal`, `.clear.teal`, `.arc56.json`.
- Use a standalone per-contract crate with `[workspace]` and `crate-type = ["cdylib"]` (copy
  `tests/puya_parity/xgov/council/Cargo.toml`; the relative SDK paths are the same depth:
  `../../../../crates/puya-macros` and `../../../../crates/puya-sdk`).
- `src/lib.rs` starts with `#![no_std]` and a `#[panic_handler]` calling `puya_sdk::abort()`.
- If a group uses `common.rs`, include it from each contract with:
  ```rust
  #[path = "../../common.rs"]
  mod common;
  use common::*;
  ```
- Port the contract faithfully: match method names/signatures/selectors, ARC-4 structs/fields,
  state keys and schema totals, box key prefixes, error messages, and control flow. Cross-check the
  reference `*.arc56.json` and approval TEAL in the submodule. Preserve `#pragma version` / AVM
  semantics where relevant (most Akita contracts target AVM 11; factories with big programs may
  target 12/13 — inspect reference TEAL).
- Use the existing `puya-sdk` macros/APIs (`#[puya_sdk::contract]`, `#[puya_sdk::method]`,
  `#[state(...)]`, `GlobalState`, `BoxMap`, `StateBox`, `arc4`, `gtxn`, `tx`, `global`, `itxn`,
  `ops`, `intrinsics`, `logged_assert!`, etc.). Inspect `crates/puya-sdk/src/lib.rs` and existing
  ports in `tests/puya_parity/xgov`, `tests/puya_parity/reti`, and `tests/puya_parity/examples`.
- Prefer local helpers in your own `common.rs` over modifying shared SDK/backend code. If a port is
  blocked by a genuinely missing SDK/backend feature, record the blocker + exact compiler error in
  `tests/puya_parity/akita_<group>/BLOCKERS.md` and leave that contract out of `manifest.tsv`.

## Build / verification

Run from the repository root (use the shared prebuilt target dir so `core`/`puya-sdk` are reused):

```bash
CARGO_TARGET_DIR=$PWD/target/puya-parity-target \
  target/debug/cargo-puya build --offline \
  --manifest-path tests/puya_parity/akita_<group>/<contract_id>/Cargo.toml \
  --backend $PWD/target/debug/librustc_codegen_puya.so \
  --out-dir $PWD/target/akita-work/<contract_id>
```

Artifacts land in `target/akita-work/<contract_id>/<contract_id>.{approval,clear}.teal` and
`.arc56.json`. Cargo serializes access to a shared target dir; if contention is slow, use a unique
`CARGO_TARGET_DIR` for your own group (e.g. `target/akita-<group>-target`) and wait for the initial
`core` build. Compare emitted selectors/state keys/method list with the reference `.arc56.json`;
where local algod is reachable (`http://localhost:4001`) you may also run
`tests/localnet/verify_teal.sh <teal>`.

## Storage-aware contract composition

For Akita groups whose contracts share base storage (for example `AkitaBaseContract`'s
`version`/`akita_dao`, or shared `BaseRewards` state), declare shared traits annotated with
`#[puya_sdk::contract]` in the group's `common.rs`. A contract trait may declare `#[state]`
getters, `#[method]` ABI methods (declarations or default bodies), plain non-ABI helper defaults,
and supertraits; implement the trait with an ordinary empty impl on each contract
(`impl AkitaBase for Rewards {}`) or override methods with a normal trait impl. The backend
discovers implemented contract traits automatically; there is no trait-list attribute on the
contract impl:

```rust
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    #[state(key = "version")]
    fn version(&self) -> GlobalState<u64>;

    /// the app ID of the Akita DAO
    #[state(key = "akita_dao")]
    fn akitaDAO(&self) -> GlobalState<AppId>;
    // GlobalMap/LocalState/BoxMap/Box/BoxRef/BoxVec getters work the same way:
    // `#[state(key = "...")]` / `#[state(key_prefix = "...")] fn getter(&self) -> Handle;`
}

#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        // default bodies call state getters directly
        self.akitaDAO().set(AppId(akitaDAO));
    }

    #[method]
    fn opUp(&self) {}

    /// non-state helper default methods can call getters too
    fn dao_id(&self) -> AppId {
        self.akitaDAO().get()
    }
}

#[puya_sdk::contract(name = "Rewards")]
pub struct Rewards {
    // contract-specific #[state(...)] fields stay direct on the contract struct
    #[state(key = "disbursement_id")]
    disbursementID: GlobalState<u64>,
}

impl AkitaBaseState for Rewards {}
impl AkitaBase for Rewards {}
impl BaseRewards for Rewards {}

#[puya_sdk::contract(name = "Rewards")]
impl Rewards {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        // initialValue is still assigned explicitly here
        self.version().set(1);
    }
}
```

ARC-56 method array order is not semantically significant: the comparator matches complete
method objects by ABI name, and emission uses deterministic trait/impl declaration order with
contract-only explicit methods appended. There is no ordering option on `#[contract]`; supplying
a legacy ordering option is rejected.

Rules of thumb for ports:

- Define shared storage on `#[puya_sdk::contract]` traits in `common.rs`; each `#[state]` getter
  takes only `&self`, has no parameters/body, and returns a supported storage handle
  (`GlobalState`, `LocalState`, `GlobalMap`, `LocalMap`, `Box`/`StateBox`/`AvmBox`, `BoxRef`,
  `BoxMap`, `BoxVec`). `key`, `key_prefix`, `key_type`, and `value_type` attributes keep the same
  semantics as contract fields. Non-state helper default methods, visibility, supertraits, and
  generic state-only traits (e.g. `trait State<T>`) are preserved; malformed state declarations
  and generic method-bearing traits fail compilation.
- Implement each trait with an empty impl (`impl AkitaBaseState for Rewards {}`) or override
  individual default methods with a normal trait impl. Compose multiple traits directly via
  multiple impls and/or via trait supertraits (`trait FactoryState: AkitaBaseState + FeeState`).
  Backend discovery dedupes trait `DefId`s across supertrait chains/diamonds, so shared state and
  methods appear once. Legacy `#[flatten]`, generated `Deref`/`DerefMut`, and non-zero-sized
  contract shells are rejected. Trait default bodies and contract methods call storage getters
  directly as `self.version()` / `self.akitaDAO()`.
- ABI methods live on the same `#[puya_sdk::contract]` traits as `#[method]` items; default bodies
  call `self.<getter>()` and helper defaults. Trait declarations without bodies receive the
  default stub. Prefer contract traits for shared storage and default method behavior; there is
  no C3 MRO. Resolve named overrides explicitly with a trait impl method or an inherent
  `#[method]` (inherent explicit methods take precedence over trait methods at runtime and in
  ARC-56 metadata).
- ARC-56 keys/maps and schema counts are aggregated across direct contract `#[state]` fields plus
  all implemented contract traits and their supertraits (deduped by trait DefId, so diamonds count
  once). Keep key strings/prefixes, field names, and declaration order matching the TypeScript
  reference; explicit `state_totals(...)` on the contract still overrides auto-computed totals.
  Duplicate state keys/prefixes or storage field names across direct fields and trait storage fail
  compilation with backend diagnostics. Constant-key validation still applies to trait getters.
- Raw-identifier getters (e.g. `r#type`) canonicalize to `type` for key/field names.
- Shared base-state / method trait naming convention for new per-group migrations:
  `AkitaBaseState` / `AkitaBase`, `FeeGeneratorState` / `FeeGeneratorBase`,
  `FactoryState` / `FactoryBase`, `GateBaseState` / `GateBase`, and
  `GuildConsensusState` / `GuildConsensusBase` (state traits plus derived method traits, both
  defined group-local in `common.rs`).
- `akita_rewards` is the migrated reference example: `common.rs` defines trait `AkitaBaseState`
  (`version()`, `akitaDAO()`), `AkitaBase: AkitaBaseState`, `BaseRewards`, and
  `ContractWithOptIn`; `Rewards` implements them with empty impls and keeps its direct contract
  fields unchanged (`disbursementID`, `disbursements`, `userAllocations`). Its migration produced
  byte-identical approval/clear TEAL and byte-identical ARC-56 JSON across the original trait
  rollout. Migrate other groups incrementally with this pattern while preserving each reference
  artifact's state-key names and method signatures; declaration order stays deterministic but
  ARC-56 method array order is not semantically significant.

## Trait-state rollout outcome

All shared storage/base-method rollouts use group-local `#[puya_sdk::contract]` traits with
`#[state]` getters and `#[method]` defaults. No contract uses legacy split trait attributes,
`#[flatten]`, or generated `Deref` forms, and ARC-56 methods are compared order-insensitively by
name.

| Group(s) | Shared state/method traits |
|---|---|
| `akita_gates_a`, `akita_gates_b` | `AkitaBaseState`/`AkitaBase`, `GateBaseState`/`GateBase` (17 sub-gates; `NFDGateState` for the 4-field NFD subset), `Gate` uses `AkitaBaseState`/`AkitaBase` |
| `akita_arc58_guild_consensus` | `GuildConsensusState`/`GuildConsensusBase`, `AkitaBaseState`/`AkitaBase`, `ProgramRegistryState`/`ProgramRegistryBase` |
| `akita_arc58_guild_core` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase`, `ProgramRegistryState`/`ProgramRegistryBase` |
| `akita_social_other` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase` (InferenceNetwork) |
| `akita_social_core` | `AkitaBaseState`/`AkitaBase` (consistency migration for `akita_social`) |
| `akita_arc58_plugins_market` | `AkitaBaseState`/`AkitaBase` (four plugins; `factory` keys differ per plugin and stay direct) |
| `akita_arc58_plugins_social` | `AkitaBaseState`/`AkitaBase` (two plugins; `meta_plugin` untouched) |
| `akita_arc58_plugins_staking` | `AkitaBaseState`/`AkitaBase` (rewards/staking/subscriptions plugins) |
| `akita_subscriptions` | `FeeGeneratorState`/`FeeGeneratorBase` |
| `akita_auction_poll` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase` |
| `akita_marketplace` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase` |
| `akita_raffle_collectible` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase` |
| `akita_staking` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase` |
| `akita_staking_pool` | `AkitaBaseState`/`AkitaBase`, `FeeGeneratorState`/`FeeGeneratorBase`, `FactoryState`/`FactoryBase` |
| `xgov` | `XgovRegistryConfigState` (32 shared getters for `XGovRegistry` + `XgovRegistryMock`; `XGovRegistryInterface` stays a separate method trait) |

Factory traits are defined group-locally in each group's `common.rs` (`FactoryState:
FeeGeneratorState` with `childContractVersion` + `boxedContract` getters and `FactoryBase`
defaults for `initBoxedContract`/`loadBoxedContract`/`deleteBoxedContract`/`optIn`/
`optInCost`/base update methods), composed with existing fee/base state traits. The six
matching factories use them: `akita_auction_factory`, `akita_poll_factory`,
`akita_marketplace`, `akita_raffle_factory`, `akita_prize_box_factory`, and
`akita_staking_pool_factory`.

Explicit outliers/standalone contracts (no shared factory trait):
- `akita_abstracted_account_factory` keeps its intentional `GlobalState<AppId>` /
  `BoxRef` types instead of normalizing to the factory shape.
- `akita_guild_consensus_factory` has only `AkitaBaseState` + `ProgramRegistryState`
  (no boxed-contract/fee fields); `akita_arc58_guild_factory` stores programs in
  `programs: BoxMap` with guild-specific boxed-contract handlers, so neither adopts the
  generic `FactoryState`.
- `akita_wallet_factory_sunset_contract`, `akita_update_akita_dao_plugin`, and
  `akita_arc58_guild` stay standalone.
- Optional consistency-only groups `akita_arc58_plugins_nfd/akita_hyper_swap_plugin` and
  `akita_arc58_plugins_small/akita_gate_plugin` were left as-is; `xgov/{council,proposal,
  xgov_subscriber_app_mock}`, `akita_arc58_dao`, `akita_arc58_plugins_small` flows,
  `akita_collectible_variations`, `escrow`/`escrow_factory`/`prize_box`, and sunset/update
  stubs have no shared state trait (only trivial or no shared storage).

ARC-56 comparison and validation pass for all 100 Akita/xGov entries. Bytecode deltas are
recorded per contract in `BENCHMARKS.md`; approval deltas are dominated by trait-dispatch
overhead (shared method bodies are emitted once as trait defaults, while the generated router
adds selector routing), and clear programs are unchanged on migrated contracts (preserved
119/96-byte programs). No semantic/ABI drift was accepted.

## `manifest.tsv` snippet format

Tab-separated, 6 columns (matching `tests/puya_parity/manifest.tsv`):

```text
<contract_id>	akita	akita_<group>/<contract_id>/Cargo.toml	../akita-sc/projects/akita-sc/smart_contracts/artifacts/<path>/<Name>.approval.teal	../akita-sc/projects/akita-sc/smart_contracts/artifacts/<path>/<Name>.clear.teal	<optional comma-separated required TEAL ops or ->
```

Only include contracts that compile cleanly. If a reference contract has no `clear.teal`, use `-`.
