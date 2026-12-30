# Legacy ABI Helper Removal Plan (`rust-avm`)

## Completion summary (2026-12-30)

Status: **complete** — all legacy ABI compatibility helpers and re-exports removed.

- **Parity corpus migration:** 398 legacy call sites migrated across 80 `.rs` files:
  243 `abi_call*` calls -> `AbiCall`, 109 `itxn::pay` -> `AbiPayment`, 46
  `itxn::asset_transfer` -> `AbiAssetTransfer`. Non-parity: `tests/fixtures/
  sdk_storage_intrinsics.rs` migrated `itxn::pay` -> `AbiPayment`, and
  `crates/cargo-avm/tests/compiled_contract_embedding.rs` migrated from `arc4_create_app`
  to `Arc4Create::new(...).submit_created()`.
- **SDK cleanup:** deleted all 14 legacy `abi_call*` free functions from
  `crates/avm-sdk/src/{arc4,abi_txn}.rs`, `itxn::pay`/`itxn::asset_transfer` from
  `lib.rs`, and `arc4_create`/`arc4_create_app`/`arc4_create_ret` from `compiled.rs`,
  including their `arc4`/crate-root re-exports. Updated `AGENTS.md`,
  `ABI_ERGONOMICS.md`, `COMPILED_CONTRACTS.md`, `CHILD_ARTIFACTS.md`, and stale macro
  diagnostics.
- **Benchmark deltas (`BENCHMARKS.md`, algod online, 445/445 compiled cleanly):** net
  `-103 B` across 9 contracts — `akita_social_moderation` `-93 B`,
  `akita_arc58_dao` `-6 B`, `akita_abstracted_account` `-4 B`,
  `akita_subscription_gate` `-2 B`, `akita_subscription_streak_gate` `-2 B`,
  `akita_staking_power_gate` `-1 B`, `xgov_registry_mock` `-1 B`;
  `akita_abstracted_account_factory` `+3 B`, `akita_social_impact_gate` `+3 B`. No
  selector/ARC-56/state/event semantic changes.
- **Verification:** `cargo +nightly-2026-12-27 build --offline`, clippy `--workspace
  --all-targets --offline -- -D warnings`, full `cargo +nightly-2026-12-27 test --offline`
  (including all 445 `puya_parity` contracts and ARC-56 comparison/validation), and
  `python3 tests/puya_parity/compare.py` all pass.

## 1. Purpose

Follow-up to the completed [`../abi_ergonomics/PLAN.md`](../abi_ergonomics/PLAN.md)
plan. The typed builders, generated C2C clients, and inner-group APIs are now in place, and the
low-risk API trims have already been completed:

- Removed alias builder setters (`AbiPayment::with_fee`/`with_exact_fee`,
  `AbiAssetTransfer::close_to`, `AbiAssetConfig::asset`/`asset_name`,
  `AbiKeyRegistration::vote_key`/`selection_key`/`state_proof_key`,
  `AbiApplicationCall::app_id`).
- Removed unused `AbiTxnGroupBuilder` convenience aliases (`.terminal`, `.with_call`,
  `.submit_call`, `.submit_call_ret`, `.submit_typed`).
- Collapsed duplicate `AbiCallReceipt` terminal helpers into `last_log()` /
  `created_application_id()` / `created_asset_id()` / `return_value()` plus `_at(index)`.
- Merged `AbiCall::new_with_bytes` into `AbiCall::new` via `IntoAbiSelector`.
- Removed the migration-only `emit_*` escape hatches and migrated the NFD pilot group to
  canonical builders/generated clients.

This plan removes the remaining legacy compatibility helpers so there is one ABI call surface
and one low-level payment/transfer surface. It does not add new runtime behavior.

**Related plans/docs:**
- [`../../completed/abi_ergonomics/PLAN.md`](../../completed/abi_ergonomics/PLAN.md)
- [`../../../crates/avm-sdk/ABI_ERGONOMICS.md`](../../../crates/avm-sdk/ABI_ERGONOMICS.md)
- [`../../../crates/avm-sdk/COMPILED_CONTRACTS.md`](../../../crates/avm-sdk/COMPILED_CONTRACTS.md)
- `AGENTS.md` §3 typed ABI calls, ABI ergonomics, and child-contract notes
- `tests/puya_parity/manifest.tsv`, `compare.py`, `BENCHMARKS.md`

---

## 2. Current Baseline & Evidence

Remaining legacy compatibility APIs (inventoried on top of the low-risk trims):

| Legacy API | Current surface | Usage |
|---|---|---|
| `abi_call_0..3`, `abi_call_*_ret`, `abi_call_0_with_fee`, `abi_call_1_payment_arg`, plus free `abi_call`/`abi_call_ret`/`abi_call_with_fee` | 14 free functions in `crates/avm-sdk/src/arc4.rs` and `crates/avm-sdk/src/abi_txn.rs` (~150+ lines) | ~285 references across ~68 `.rs` files (mostly `tests/puya_parity/**`; non-parity callers are SDK definitions and `tests/puya_parity/test_cases/abi_call_ergonomics.rs`) |
| `itxn::pay` / `itxn::asset_transfer` | 2 convenience wrappers in `crates/avm-sdk/src/lib.rs` | ~156 references across ~42 `.rs` files (`itxn::pay`: ~110 in 37 files; `itxn::asset_transfer`: ~46 in 23 files; non-parity caller is `tests/fixtures/sdk_storage_intrinsics.rs`) |
| `arc4_create`, `arc4_create_app`, `arc4_create_ret` | 3 free helpers in `crates/avm-sdk/src/compiled.rs`, re-exported from `arc4.rs` and `lib.rs` | 1 call site in `crates/cargo-avm/tests/compiled_contract_embedding.rs`; also mentioned in `AGENTS.md`, `ABI_ERGONOMICS.md`, and `COMPILED_CONTRACTS.md` |

Reference call-site counts by legacy function (approximate, from `rg`):

- `abi_call_1_ret`: 58; `abi_call_ret`: 82; `abi_call_1`: 52
- `abi_call_0_ret`: 26; `abi_call_2_ret`: 9; `abi_call_0`: 5; `abi_call_2`: 4
- `abi_call_3_ret`: 3; `abi_call_3`: 3
- `abi_call_0_with_fee`, `abi_call_1_payment_arg`, `abi_call_with_fee`, `abi_call`: 2–4 each

Name caution: some parity contract methods are named `abi_call_fields`, `abi_call_pages`, etc.
Those are contract ABI method names/selectors, not SDK helper calls — do **not** rename them.

---

## 3. Scope & Non-Goals

### Goals

- Migrate every call site of the legacy `abi_call*` family to `AbiCall` / generated typed
  clients, then delete the legacy free functions and their re-exports/docs.
- Migrate every `itxn::pay` / `itxn::asset_transfer` call to `AbiPayment` / `AbiAssetTransfer`
  `.submit()`, then delete the two convenience wrappers from `itxn`.
- Migrate `arc4_create*` callers to `Arc4Create` builder methods, then delete the free helpers
  and re-exports/docs.
- Update docs (`AGENTS.md`, `ABI_ERGONOMICS.md`, `COMPILED_CONTRACTS.md`) and regenerate
  `BENCHMARKS.md` if bytecode sizes shift.
- Remove stale legacy imports/reexports and ensure clippy/full tests stay clean.

### Non-Goals

- No replacement of `AbiCall`, `AbiPayment`, `AbiAssetTransfer`, `Arc4Create`, or generated
  typed clients.
- No removal of raw `itxn::begin`/`next`/`field_*`/`submit` wrappers, `selector!`, or
  `interface_stub_impl!` (still required for low-level/manual inner transactions and
  external/interface compatibility).
- No wholesale rewrite of the other Akita groups' raw `itxn::field_*` emission helpers;
  migrate only the symbols in §2.
- No semantic changes to ABI encoding, selectors, return decoding, state keys, events,
  transaction ordering, or contract behavior.
- No `puya/` submodule changes.

---

## 4. Migration Mapping

| Legacy call | Replacement |
|---|---|
| `abi_call_0(app, sel)` | `AbiCall::new(app, sel).submit()` |
| `abi_call_0_ret::<R>(app, sel)` | `AbiCall::new(app, sel).submit_ret::<R>()` |
| `abi_call_1(app, sel, a)` / `abi_call_2(...)` / `abi_call_3(...)` | `AbiCall::new(app, sel).args((a,)).submit()` / `.args((a, b)).submit()` / `.args((a, b, c)).submit()` |
| `abi_call_1_ret::<A, R>(...)` / `2_ret` / `3_ret` | `AbiCall::new(app, sel).args((...)).submit_ret::<R>()` (preserve explicit return type; drop unused leading type args or use inference) |
| `abi_call_0_with_fee(app, sel, fee)` | `AbiCall::new(app, sel).exact_fee(fee).submit()` |
| `abi_call_1_payment_arg(app, sel, arg, pay_receiver, pay_amount)` | `AbiCall::new(app, sel).args((arg,)).txns((AbiPayment::new(pay_receiver, pay_amount),)).submit()` |
| `abi_call(app, sel, args)` | `AbiCall::new(app, sel).args(args).submit()` |
| `abi_call_ret(app, sel, args)` | `AbiCall::new(app, sel).args(args).submit_ret::<R>()` |
| `abi_call_with_fee(app, sel, args, fee)` | `AbiCall::new(app, sel).args(args).fee(fee).submit()` |
| `itxn::pay(receiver, amount)` | `AbiPayment::new(receiver, amount).submit()` |
| `itxn::asset_transfer(asset, receiver, amount)` | `AbiAssetTransfer::new(asset, receiver, amount).submit()` |
| `arc4_create(&contract, sel, args)` | `Arc4Create::new(&contract, sel).args(args).submit_receipt()` |
| `arc4_create_app(&contract, sel, args)` | `Arc4Create::new(&contract, sel).args(args).submit_created()` |
| `arc4_create_ret::<C, A, R>(&contract, sel, args)` | `Arc4Create::new(&contract, sel).args(args).submit_ret_receipt::<R>()` |

Notes:
- `itxn::pay` / `itxn::asset_transfer` emit only required fields plus Fee 0; canonical
  `AbiPayment` / `AbiAssetTransfer` with no optional fields should be byte-equivalent, but
  verify via map/algod.
- `AbiCall` uses canonical field order (`ApplicationID`, `ApplicationArgs`, optional fields,
  `TypeEnum`, `Fee`) instead of the old helpers' `TypeEnum`-first order. Expect small TEAL
  size/order deltas in affected contracts; semantics/selectors must not change.
- For `abi_call_*_ret::<A, R>` / `abi_call_ret::<A, R>`, map the return type `R` into
  `.submit_ret::<R>()`; use `let x: T = ...submit_ret()` if type inference is cleaner.
- Keep generated-client callers where already available; only convert legacy calls.
- Remove now-unused imports (`use avm_sdk::arc4::abi_call_*`, `Arc4Codec` if only used for
  removed helpers, `itxn` if no raw calls remain) to satisfy `-D warnings`.

---

## 5. Implementation Phases

### Phase 1 — Baseline capture & non-parity migrations

- [x] Capture baseline NFD/parity artifacts or run `compare.py` for size deltas before edits
      (current `BENCHMARKS.md` already reflects the low-risk trim).
- [x] Migrate non-parity callers/fixtures:
  - [x] `tests/fixtures/sdk_storage_intrinsics.rs`: `itxn::pay` -> `AbiPayment`.
  - [x] `tests/puya_parity/test_cases/abi_call_ergonomics.rs`: replace legacy free-function
        exercises with `AbiCall` equivalents while preserving contract methods/selectors/ops.
  - [x] `crates/cargo-avm/tests/compiled_contract_embedding.rs`: `arc4_create_app` ->
        `Arc4Create::new(...).args(...).submit_created()`.
  - [x] Any `crates/**` tests/examples still referencing the legacy APIs.
- [x] Run focused tests for migrated fixtures and `cargo check`/clippy on SDK/macros.

### Phase 2 — Parity corpus migration (`tests/puya_parity/**`)

Fan out across disjoint directory groups (can be parallelized with subagents):

- [x] Akita groups (`tests/puya_parity/akita_*` and their `common.rs` files).
- [x] xGov (`tests/puya_parity/xgov/**`), reti (`tests/puya_parity/reti/**`), devportal
      (`tests/puya_parity/devportal/**`).
- [x] Test cases/examples (`tests/puya_parity/test_cases/**`,
      `tests/puya_parity/examples/**`, other parity crates).
- [x] For each group: migrate `abi_call*` -> `AbiCall`, `itxn::pay`/`asset_transfer` ->
      `AbiPayment`/`AbiAssetTransfer`, remove stale imports; compile group with
      `PUYA_PARITY_FILTER=<group>` and confirm no remaining legacy symbols.
- [x] Do not touch `manifest.tsv` or contract ABI method names; keep required ops satisfied.

### Phase 3 — Remove legacy SDK APIs & update docs

- [x] Delete legacy `abi_call*` functions from `crates/avm-sdk/src/arc4.rs` and
      `crates/avm-sdk/src/abi_txn.rs` (including free `abi_call`, `abi_call_ret`,
      `abi_call_with_fee`).
- [x] Delete `itxn::pay` and `itxn::asset_transfer` from `crates/avm-sdk/src/lib.rs`.
- [x] Delete `arc4_create`, `arc4_create_app`, `arc4_create_ret` from
      `crates/avm-sdk/src/compiled.rs`; remove re-exports from `arc4.rs`/`lib.rs`.
- [x] Update docs:
  - [x] `AGENTS.md` §3 typed ABI calls bullet (remove legacy helper compatibility wording),
        §3 child-contract bullet (remove free `arc4_create*` mention).
  - [x] `crates/avm-sdk/ABI_ERGONOMICS.md` (remove legacy helpers/free creation helpers
        sections; keep `AbiCall`/`Arc4Create` builder examples).
  - [x] `crates/avm-sdk/COMPILED_CONTRACTS.md` (headings/examples that mention
        `arc4_create`/`arc4_create_app`/`arc4_create_ret`).
  - [x] Any doc examples/comments still referencing removed APIs.
- [x] `rg` audit for zero remaining references to all removed symbol names.

### Phase 4 — Full verification

- [x] `cargo +nightly-2026-12-27 build --offline`
- [x] `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`
- [x] `cargo +nightly-2026-12-27 test --offline`
- [x] `cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity`
- [x] `python3 tests/puya_parity/compare.py` (algod online if available; updates
      `BENCHMARKS.md`) — inspect all size deltas, confirm no unintended regressions and record
      intentional canonical-order deltas.
- [x] Spot-check migrated TEAL with `tests/localnet/verify_teal.sh` where relevant.
- [x] Confirm selectors/state/events/ARC-56 are unchanged in parity report; update this plan
      or completion summary with final counts and benchmark deltas.

---

## 6. Dependencies & Parallelization

| Phase | Depends on | Blocks | Primary files |
|---|---|---|---|
| Phase 1 non-parity fixtures | none | Phase 3 | `tests/fixtures/**`, `tests/puya_parity/test_cases/abi_call_ergonomics.rs`, `crates/cargo-avm/tests/**` |
| Phase 2 parity groups | Phase 1 mapping decisions | Phase 3 | `tests/puya_parity/<group>/**` (disjoint directories; parallelizable) |
| Phase 3 SDK deletion/docs | Phases 1–2 complete | Phase 4 | `crates/avm-sdk/src/{arc4,abi_txn,lib,compiled}.rs`, docs/AGENTS |
| Phase 4 verification | Phases 1–3 | release | all |

Do not delete the SDK helper functions until all migration branches/groups land; call sites
compile against them until migrated. Avoid two agents editing the same shared `common.rs` or
SDK file concurrently.

---

## 7. Risks & Mitigations

- **Bytecode size/order drift:** `AbiCall` canonical field order differs from legacy helpers;
  NFD precedent showed a modest increase when moving from legacy-order compatibility to
  canonical builders. Mitigation: capture `compare.py` baseline, accept/review intentional
  deltas, confirm `algod` compile/OK and parity selectors/state/events unchanged.
- **Return-type/generic inference breakage:** `abi_call_*_ret` type parameter order differs
  from `submit_ret::<R>()`. Mitigation: compile-driven migration; use explicit turbofish or
  annotated `let` bindings; run clippy/full test.
- **Group ordering/fee semantics:** `abi_call_1_payment_arg` must emit payment before app call;
  `abi_call_0_with_fee` must preserve explicit fee value. Mitigation: follow §4 mapping and
  verify a representative fixture's TEAL/ops.
- **Missed dynamic/import uses:** many parity crates include shared `common.rs` via `#[path]`.
  Mitigation: migrate shared `common.rs` first per group, then run `rg` audit and full
  workspace compile.
- **Contract method-name collisions:** names like `abi_call_fields` are ABI method names, not
  legacy helpers. Mitigation: only replace actual `avm_sdk::arc4::abi_call*`/`itxn::pay`/
  `itxn::asset_transfer`/`arc4_create*` symbols; never rename contract methods/selectors.
- **Docs/reexport leftovers:** top-level `avm_sdk::arc4_create*` re-exports can keep symbols
  alive after deleting definitions. Mitigation: grep `arc4_create`, `abi_call_`, `itxn::pay`,
  `itxn::asset_transfer` across all `crates/`, `tests/`, and docs before final verification.

---

## 8. Exit Criteria

- No references to removed legacy helpers anywhere in `crates/`, `tests/`, `examples/`, or
  docs.
- SDK exports only the builder/group/client APIs for ABI calls, payment/asset transfers, and
  child-contract creation.
- Build, clippy `-D warnings`, full workspace tests, full `puya_parity` (all selected parity
  contracts + 98/98 reference ARC-56 comparisons), and `compare.py` pass.
- `BENCHMARKS.md` is intentionally regenerated and any size deltas are understood/documented.
