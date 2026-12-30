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

## `manifest.tsv` snippet format

Tab-separated, 6 columns (matching `tests/puya_parity/manifest.tsv`):

```text
<contract_id>	akita	akita_<group>/<contract_id>/Cargo.toml	../akita-sc/projects/akita-sc/smart_contracts/artifacts/<path>/<Name>.approval.teal	../akita-sc/projects/akita-sc/smart_contracts/artifacts/<path>/<Name>.clear.teal	<optional comma-separated required TEAL ops or ->
```

Only include contracts that compile cleanly. If a reference contract has no `clear.teal`, use `-`.
