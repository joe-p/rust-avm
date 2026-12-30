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
  `../../../../crates/avm-macros` and `../../../../crates/avm-sdk`).
- `src/lib.rs` starts with `#![no_std]` and a `#[panic_handler]` calling `avm_sdk::abort()`.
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
- Use the existing `avm-sdk` macros/APIs (`#[avm_sdk::contract]`, `#[avm_sdk::method]`,
  `#[state(...)]`, `GlobalState`, `BoxMap`, `StateBox`, `arc4`, `gtxn`, `tx`, `global`, `itxn`,
  `ops`, `intrinsics`, `logged_assert!`, etc.). Inspect `crates/avm-sdk/src/lib.rs` and existing
  ports in `tests/puya_parity/xgov`, `tests/puya_parity/reti`, and `tests/puya_parity/examples`.
- Prefer local helpers in your own `common.rs` over modifying shared SDK/backend code. If a port is
  blocked by a genuinely missing SDK/backend feature, record the blocker + exact compiler error in
  `tests/puya_parity/akita_<group>/BLOCKERS.md` and leave that contract out of `manifest.tsv`.

## Build / verification

Run from the repository root (use the shared prebuilt target dir so `core`/`avm-sdk` are reused):

```bash
CARGO_TARGET_DIR=$PWD/target/avm-puya-parity-target \
  target/debug/cargo-avm build --offline \
  --manifest-path tests/puya_parity/akita_<group>/<contract_id>/Cargo.toml \
  --backend $PWD/target/debug/librustc_codegen_avm.so \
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
`version`/`akita_dao`, or shared `BaseRewards` state), declare the shared storage in the group's
`common.rs` with `#[avm_sdk::contract_state]`, flatten it into each contract, and put stateful
base methods on an `#[avm_sdk::interface]` trait with a `Deref<Target = BaseState>` supertrait:

```rust
#[avm_sdk::contract_state]
pub struct AkitaBaseState {
    #[state(key = "version")]
    pub version: GlobalState<u64>,
    #[state(key = "akita_dao")]
    pub akita_dao: GlobalState<AppId>,
    // GlobalMap/LocalState/BoxMap/Box/BoxRef/BoxVec fields work the same way
}

#[avm_sdk::interface]
pub trait AkitaBase: core::ops::Deref<Target = AkitaBaseState> {
    #[method]
    fn update_akita_dao(&mut self, dao: AppId) {
        // default body accesses flattened storage through `Deref`
        self.akita_dao.set(dao);
    }

    #[method]
    fn op_up(&mut self) {}

    fn dao_wallet(&self) -> Address { /* helper using self.akita_dao */ }
}

#[avm_sdk::contract(name = "Rewards")]
pub struct Rewards {
    #[flatten]
    pub base: AkitaBaseState,
    // contract-specific #[state(...)] fields...
}

#[avm_sdk::contract(
    name = "Rewards",
    interfaces = [AkitaBase, BaseRewards],
    method_order = "explicit_first"
)]
impl Rewards {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        // initialValue is still assigned explicitly here
        self.version.set(1);
    }
}

avm_sdk::interface_stub_impl!(AkitaBase for Rewards);
```

The `method_order = "explicit_first"` option makes ARC-56 list contract-only methods before
inherited interface methods, matching Akita TS derived-first reference order; the default
(`"interfaces_first"`) matches puyapy interface-first references.

Rules of thumb for ports:

- One `#[flatten]` field gives automatic `Deref`/`DerefMut` to that base, so `self.version`,
  base helpers, and default trait methods work transparently; nested chains
  (`Rewards -> MidState -> AkitaBaseState`) auto-deref transitively.
- Multiple `#[flatten]` fields generate no `Deref` (ambiguous); access each base via its field
  name (`self.rewards_base.foo`, `self.opt_in.bar`) or nest states into one chain.
- The trait supertrait must match the contract's flatten target (`Deref<Target = AkitaBaseState>`
  when flattening `AkitaBaseState` directly; use `Deref<Target = MidState>` for a nested
  chain). Supertrait traits skip generated typed C2C clients.
- Prefer `contract_state` for shared storage structs and `#[interface]` default bodies for shared
  method behavior; there is no C3 MRO. Resolve named overrides explicitly with an inherent
  `#[method]` or `impl Trait for Contract`, and use `interface_stub_impl!` for default-only
  interfaces.
- ARC-56 keys/maps and schema counts are collected recursively in declared field order, so keep
  key strings/prefixes and field declaration order matching the TypeScript reference; explicit
  `state_totals(...)` on the contract still overrides auto-computed totals.
- Duplicate state keys/prefixes or storage field names across flattened bases fail compilation
  with backend diagnostics; rename fields/keys or share one base state struct instead.
- `akita_rewards` is the migrated reference example: `common.rs` defines `AkitaBaseState`
  (`version`, `akitaDAO`), `AkitaBase: Deref<Target = AkitaBaseState>`, `BaseRewards`, and
  `ContractWithOptIn`; `Rewards` flattens `AkitaBaseState` after its own `disbursementID` field
  (preserving ARC-56 key order) and uses `interface_stub_impl!` for the default-only traits.
  Migrate other groups incrementally with this pattern while preserving each reference artifact's
  state-key and method declaration order.

## `manifest.tsv` snippet format

Tab-separated, 6 columns (matching `tests/puya_parity/manifest.tsv`):

```text
<contract_id>	akita	akita_<group>/<contract_id>/Cargo.toml	../akita-sc/projects/akita-sc/smart_contracts/artifacts/<path>/<Name>.approval.teal	../akita-sc/projects/akita-sc/smart_contracts/artifacts/<path>/<Name>.clear.teal	<optional comma-separated required TEAL ops or ->
```

Only include contracts that compile cleanly. If a reference contract has no `clear.teal`, use `-`.
