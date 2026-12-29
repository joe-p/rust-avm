# Phase 0 Appendix — Baseline, Conformance Results & API Inventory

Linked from [`PLAN.md`](PLAN.md). This appendix records the pre-Phase-1 baseline from the
xgov port and the verified Phase 6 final state, plus the inventory of remaining puyapy
API differences.

## 1. Baseline vs. final verification

### Baseline (pre-Phase 1, commit `e2e190e`)

- `tests/puya_parity/manifest.tsv`: **347** non-comment entries.
- `PUYA_PARITY_FILTER=xgov cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture`:
  5/5 xgov contracts compiled/verified.
- `python3 tests/puya_parity/compare.py`: `347/347` contracts compiled cleanly with `algod`;
  xgov bytecode/ops deltas recorded in the plan (`xgov_registry` 5780 B / 3047 ops,
  `xgov_registry_mock` 7391 B / 1247 ops).
- `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`:
  clean host workspace baseline.
- Known workarounds: xgov omitted `#[init]` schema assertions and used raw
  `intrinsics::gtxn_application_id`, manual `itxn` creation plumbing, per-contract event
  files, a repeated mock interface stub list, and hand-extracted/embedded Proposal bytecode
  in the registry mock.

### Final (Phase 6, pinned `nightly-2026-12-27`, offline)

All commands run from the worktree root:

| Command | Result |
|---|---|
| `cargo +nightly-2026-12-27 build --offline` | Passed (`Finished dev profile ... in 6.65s`) |
| `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings` | Passed, no warnings (`Finished dev profile ... in 2.94s`) |
| `cargo +nightly-2026-12-27 test --offline` | Passed all workspace suites: **126 tests passed, 0 failed**, 2 doctests ignored (`avm-macros` 6, `avm-sdk` 1, `cargo-avm` unit 3, integration suites including `arc56_event_scoping`/`interface_stubs`/`child_contract_artifacts`/`compiled_contract_embedding`/`teal_snapshots` 18/`validation_errors` 15/`puya_parity` 1, `rustc_codegen_avm` 71) |
| `cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture` | Passed: **350 Puya parity contracts** compiled & verified (127650 B total approval bytecode, 65275 TEAL ops) |
| `PUYA_PARITY_FILTER=xgov cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture` | Passed: **5 xgov contracts** (19178 B total approval bytecode, 7217 TEAL ops) |
| `python3 tests/puya_parity/compare.py` | `Loaded 350 parity contracts (algod at http://localhost:4001: ONLINE)`; `BENCHMARKS.md` regenerated; **350/350 compiled cleanly with `algod`** |
| `cargo +nightly-2026-12-27 metadata --offline --no-deps --format-version 1 >/dev/null` | Passed |
| `target/debug/cargo-avm build --offline --manifest-path examples/counter_arc4/Cargo.toml` | Passed (`Finished release profile ... in 3.27s`) |
| `git -C puya status --short` | Clean; pin unchanged at `d975dbe0812919106931f36c09371db55671399b` |
| `cargo +nightly-2026-12-27 tree --offline -p avm-sdk -p avm-macros` | No external crates.io deps: `avm-sdk -> avm-macros` only; `avm-macros` has no dependencies |

The manifest grew from 347 to 350 entries with three Phase 1–3 regression fixtures:
`storage_box_api`, `intrinsics_txn_schema_getters`, and `abi_call_ergonomics`.

### `BENCHMARKS.md` diff summary

- Header: contracts tracked `347 -> 350`; algod verification `347/347 -> 350/350`.
- Added rows (all `algod` OK, no Puya `O2` baseline): `storage_box_api` 651 B / 422 ops,
  `intrinsics_txn_schema_getters` 781 B / 520 ops, `abi_call_ergonomics` 940 B / 496 ops.
- Paired aggregate unchanged: 85491 B / 45127 ops vs Puya `O2` 101655 B / 49338 ops.
- `reti` and other contracts unchanged.
- `xgov` legacy-baseline deltas changed (restored schema assertions in council/proposal;
  Box/BoxExt updates; embedded Proposal child contract in mock; registry keeps
  box-loaded Proposal pages 1:1 with the legacy reference):

| Contract | Bytes (old -> new) | Ops (old -> new) | Delta vs legacy baseline |
|---|---|---|---|
| `xgov_council` | 604 -> 621 | 339 -> 352 | +1 B (+0.2%), +1 op (+0.3%) |
| `xgov_proposal` | 4574 -> 4594 | 2345 -> 2359 | +377 B (+8.9%), +252 ops (+12.0%) |
| `xgov_registry` | 5780 -> 5730 | 3047 -> 3027 | -50 B (-0.9%), -20 ops (-0.7%) |
| `xgov_registry_mock` | 7391 -> 8078 | 1247 -> 1398 | +689 B (+9.3%), +208 ops (+17.5%) |
| `xgov_subscriber_app_mock` | 156 -> 156 | 81 -> 81 | -1 B (-0.6%), 0 ops |

`xgov_registry` mirrors the legacy reference's `open_proposal`: it loads the Proposal
approval pages from the deploy-time-populated `proposal_approval_program` box and embeds
only the 4-byte clear-state program (plus schema totals and create selector), avoiding the
~4.6 KB Proposal child bytecode that Phase 5C's `compile_contract!` + `Arc4Create` would
add to the parent. `xgov_registry_mock` continues to embed the Proposal child via
`compile_contract!` + `Arc4Create`, matching its reference's `arc4.arc4_create`.

## 2. Remaining API inventory

### Exposed parity surface (Phases 1–5)

- `tx` current-transaction getters (including `global_num_uint`/`global_num_byte_slice`/
  `local_num_uint`/`local_num_byte_slice`, program pages, logs, gaid/gload) and complete
  typed `gtxn::Transaction`/concrete group-txn handles (including `application_id()` and
  puyapy-style aliases).
- `itxn` field/result accessors, `AbiCall`/`AbiCallArgs`/`AbiPayment`/`AbiTxnSpec`/
  `AbiCallReceipt`/`InnerTxnFee`, `abi_call*` helpers, ARC-65 helpers and
  `match_arc65_error!`, `assert_msg!`, `Box<T>` over `StateBox<T>`, `BoxMap::modify`/
  `update`, `BoxExt` field helpers, ARC-56 event scoping, interface/stub macros, and
  `cargo-avm` child artifacts + `compile_contract!`/`Arc4Create`.
- `GlobalState`/`LocalState`/`GlobalMap`/`LocalMap`/`BoxRef`/`Box`/`BoxMap`/`BoxVec`/
  `BoxView` and `app_box::*` cover puyapy storage/box operations.

### Remaining low-level `op` gaps

- `op.divw` (AVM 6 128-bit / 64-bit division): no `avm_sdk::ops::divw` wrapper or backend
  intrinsic mapping yet; `ops::divmodw` is available.
- `op.sumhash512` (AVM 14): not mapped; contract `avm_version` currently accepts 10..=13.
- `op.exit`: no wrapper; use Rust early `return` or `abort()` (idiomatic mapping, accepted).
- `op.err`: covered by `logged_err!` (emits `ERR:code[:message]` then aborts) and
  `arc4::arc65_error` for returned errors; there is no runtime `op::err` function.
- `op` static namespaces (`AppGlobal`, `AppLocal`, `AppBox`, `AssetParamsGet`,
  `AppParamsGet`, `AssetHoldingGet`, `AcctParamsGet`) are mapped to Rust methods on
  `GlobalState`/`LocalState`/`app_box`/`AppId`/`AssetId`/`Address` plus raw
  `intrinsics::*_get` tuples. Several type methods assert on `exists` (e.g.
  `AppId::approval_program`, `Address::total_*`); callers needing `(value, exists)` use
  the public `intrinsics::*` functions or the `*_maybe` methods where provided.

### `Txn` / `GTxn` / inner-transaction differences

- `tx` uses canonical names (`application_id`, `num_applications`, `created_application_id`,
  `config_asset_*`, `vote_pk`, `nonparticipation`, etc.) and does not provide every puyapy
  alias (`app_id`, `vote_key`, `selection_key`, `state_proof_key`, `non_participation`,
  `num_apps`, `created_app`, `total`, `decimals`, ...). `gtxn::Transaction` and concrete
  group-txn handles expose both naming styles.
- `itxn` exposes `begin`/`next`/`submit`, field setters, result getters, and Phase 2 typed
  `AbiCall*` helpers; puyapy staged inner-transaction builder objects (`itxn.Payment`,
  `itxn.ApplicationCall`, `submit_staged`, `submit_txns`) are not emulated. Multi-inner-txn
  groups use `AbiTxnGroup` tuples or manual `itxn` sequencing.
- `GITxn`/inner-result convenience getters in `avm_sdk::itxn` are a subset (`group_tx_id`,
  `group_amount`, `group_note`, `group_created_*`, `group_last_log`, `group_log`,
  `group_num_app_args`, `group_app_arg`) compared with puyapy's full GITxn field list;
  equivalent outer group fields are on `gtxn::Transaction`.

### Storage and compile-time embedding differences

- puyapy property/index syntax (`box.value = x`, `box.value`, `map[k] = v`, `del map[k]`,
  `in`) maps to Rust methods (`set`, `value`/`get`, `set`/`get`, `delete`, `exists`).
  `Box::ref()` maps to `as_ref_box()`, `BoxMap::box(key)` to `box_at(key)`.
  `BoxMap::modify`/`update` are Rust additions (use `move` closures when capturing outer
  values).
- `compile_contract!` covers Rust `#[contract]` child crates only; puyapy
  `compile_logicsig` / `CompiledLogicSig` embedding is not supported (LogicSig children are
  not discovered by `compile_contract!`). External/legacy artifacts such as the TEALScript
  `StakingPool.clearProgram()` constant in `reti` remain manually embedded.
- Schema/extra-page overrides are applied on `Arc4Create` (`.schema()`,
  `.extra_program_pages()`) rather than as `compile_contract!` arguments; template-variable
  overrides are supported at macro expansion time.
- ARC-56 always emits an `"events"` array (including `[]`); lists are scoped per contract
  via `#[method(events = [...])]`, reachable event inference, and struct-level
  `#[contract(events = [...])]`. The counter snapshot was updated for the always-emitted
  `"events": []`.

### Accepted non-goals (from PLAN.md)

- Python classes, multiple inheritance, MRO, `super()`, dynamic dispatch.
- Python kwargs / constructor defaults / implicit optional syntax.
- Python reference-semantics syntax as literal Rust syntax (use `BoxView`/`BoxExt`/storage
  methods instead).
- Python typing/mypy diagnostics (rustc type/borrow checking instead).
- Exact legacy ARC-56 formatting/key labels where current Puya parity accepts rust-avm output.
- The `reti` validator registry's manual 4-byte clear program is intentionally retained to
  stay byte-identical to the external TEALScript baseline.

## 3. Regression guard mapping

| Gap | Coverage |
|---|---|
| Txn/GTxn schema getters | `tests/puya_parity/test_cases/txn_schema_getters.rs` (`intrinsics_txn_schema_getters`) + xgov `#[init]` assertions |
| ABI calls, payments, fee pooling, ARC-65, assert_msg | `tests/puya_parity/test_cases/abi_call_ergonomics.rs` + xgov registry/mock |
| `Box<T>`/`BoxMap` mutation | `tests/puya_parity/test_cases/box_api.rs` (`storage_box_api`) + xgov box updates |
| ARC-56 event scoping | `tests/fixtures/arc56_event_scoping.rs`, `crates/cargo-avm/tests/arc56_event_scoping.rs`, xgov ARC-56 assertions, `counter_arc4_arc56.snap` |
| Interface/stub macro | `tests/fixtures/interface_stubs.rs`, `crates/cargo-avm/tests/interface_stubs.rs`, xgov mock |
| Child artifact pipeline | `crates/cargo-avm/tests/child_contract_artifacts.rs` |
| `compile_contract!` / `Arc4Create` | `crates/cargo-avm/tests/compiled_contract_embedding.rs` + xgov registry/mock |
