# Puyapy Frontend Gap Closure Plan (`rust-avm`)

## 1. Purpose

`rust-avm` already shares Puya's optimizer and TEAL backend with `puyapy`/algopy, and the
340-contract Puya parity corpus plus the 5-contract xgov port compile through the same
pipeline. The remaining differences are mostly **frontend/SDK ergonomics and compile-time
composition features** that puyapy supports directly but `rust-avm` currently requires manual
workarounds for.

This plan tracks the **addressable capability gaps** discovered while porting xgov
(`tests/references/xgov-beta-sc`), with explicit phases, exit criteria, and dependency/parallelism
notes. It does not attempt to make Rust look like Python.

**Related plans/harnesses:**
- [`../puya_parity/PLAN.md`](../puya_parity/PLAN.md) — full puyapy feature/example parity corpus
- [`../puya_ir/PLAN.md`](../puya_ir/PLAN.md) — MIR → Puya IR backend migration
- [`../bytecode_size/PLAN.md`](../bytecode_size/PLAN.md) — bytecode-size optimization work
- `tests/puya_parity/manifest.tsv` / `tests/puya_parity/compare.py` — parity + benchmark harness
- `BENCHMARKS.md` — rolling benchmark report
- [`BASELINE_AND_INVENTORY.md`](BASELINE_AND_INVENTORY.md) — Phase 0 baseline/final verification record,
  remaining API inventory, accepted non-goals, and regression-guard mapping

---

## 2. Scope

### 2.1 Non-goals (do not emulate Python)

These are inherent language/ergonomic differences; keep idiomatic Rust and document the mapping
instead:

- Python classes, multiple inheritance, MRO, `super()`, and dynamic dispatch.
- Python keyword arguments / constructor kwargs / implicit optional/default syntax.
- Python reference-semantics syntax (`obj.arr[i].field = x`) as a literal Rust syntax feature;
  provide Rust-friendly box/storage projection helpers instead.
- Python typing/mypy diagnostics; rustc type/borrow checking is the Rust equivalent.
- Exact legacy ARC-56 tuple formatting/legacy key-type labels where current Puya parity already
  accepts the current rust-avm output format.

### 2.2 Addressable gaps from the xgov port

| Gap | Current evidence/workaround | Target phase |
|---|---|---|
| Compile-time child-contract embedding (`compile_contract`, `arc4_create`) | `xgov_registry/src/lib.rs` manually passes `PROPOSAL_CLEAR_STATE_PROGRAM`; `xgov_registry_mock/src/lib.rs` embeds `proposal_approval_page1.bin`/`page2.bin` extracted from the baseline artifact | Phase 5 |
| Missing current-txn schema getters / typed `gtxn` getters | Python `__init__` schema assertions (`Txn.global_num_uint`, `global_num_byte_slice`, `local_num_*`) omitted in xgov; Proposal uses `intrinsics::gtxn_application_id` because `gtxn::Transaction::application_id` is absent | Phase 1 |
| Limited typed ABI-call helpers | `arc4.rs` had only 0–2 arg helpers; xgov added `abi_call_3`, `abi_call_3_ret`, `abi_call_0_with_fee`, `abi_call_1_payment_arg`; payment/group/fee/error-return ergonomics are still manual | Phase 2 |
| Box/StateBox API mismatch | Puyapy `Box<T>` exposes `.value`, `.exists`, `.length`, `.create(size)`, `.resize`, `.replace`, `.splice`; Rust uses `StateBox<T>`/`StateBox<Bytes>` with different names and whole-value `BoxMap` updates | Phase 3 |
| ARC-56 event scoping | Shared `common.rs` event definitions leaked all 11 xgov events into every contract’s ARC-56; worked around by splitting `proposal_events.rs` / `registry_events.rs` per contract | Phase 4A |
| Interface / ABI stub repetition | Puyapy `XGovRegistryInterface` lets mocks declare interface conformance; Rust has to repeat ~45 stub methods in `xgov_registry_mock` | Phase 4B |
| Assertion/logging/error-matching ergonomics | Puyapy `assert cond, msg` / `op.err(msg)`; Rust `assert(cond)` has no message, ARC-65 return matching is manual `is_arc65_error`/`arc65_error_tail` + comparisons | Phase 2 |
| Const-fn / aggregate ergonomics | Rust occasionally needs `const { ... }` wrappers for const-fn table builders; Python module/class constants evaluate more freely | Phase 3 (audit; defer backend changes if low value) |

### 2.3 Already landed during the xgov port

Keep these as the baseline; do not regress:

- [x] Added `avm_sdk::arc4::abi_call_3` / `abi_call_3_ret`.
- [x] Added `avm_sdk::arc4::abi_call_0_with_fee`.
- [x] Added `avm_sdk::arc4::abi_call_1_payment_arg` (payment + app-call inner group).
- [x] Ported all five xgov contracts and added `xgov` manifest entries.
- [x] Added shared xgov types/constants/errors/selectors in `tests/puya_parity/xgov/common.rs`.
- [x] Split xgov events into `proposal_events.rs` / `registry_events.rs` to keep ARC-56 event
      lists clean (later folded back into shared `common.rs` once Phase 4A scoped events by
      contract).
- [x] `PUYA_PARITY_FILTER=xgov` passes; `compare.py` reports 347/347 `algod` OK.

---

## 3. Workstream Dependencies & Parallelism Map

| Workstream | Depends on | Blocks | Can run in parallel with | Primary files/areas |
|---|---|---|---|---|
| **Phase 0**: Baseline & conformance guards | none | final acceptance | all phases | `tests/puya_parity/`, docs |
| **Phase 1**: Txn/GTxn & low-level SDK accessors | none | xgov schema-assertion restoration, final parity | 2, 3, 4A, 5A | `crates/avm-sdk/src/{lib,intrinsics,types}.rs`, `crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs` |
| **Phase 2**: ABI-call / error / assertion ergonomics | none | Phase 5B (`arc4_create` ergonomics) | 1, 3, 4A, 5A | `crates/avm-sdk/src/arc4.rs`, assertion helpers, xgov registry/mock call sites |
| **Phase 3**: Box/storage API parity & mutation helpers | none | Phase 4B (shared macro file), final xgov cleanup | 1, 2, 4A, 5A | `crates/avm-sdk/src/storage.rs`, `crates/avm-macros/src/contract.rs`, large-box/state fixtures |
| **Phase 4A**: ARC-56 event scoping | none | xgov event-file simplification | all phases | `crates/rustc_codegen_avm/src/arc56.rs` |
| **Phase 4B**: Interface/stub macro | Phase 3 macro API frozen (or coordinate macro edits) | final xgov mock cleanup | 1, 2, 4A, 5A | `crates/avm-macros/src/contract.rs`, `xgov_registry_mock`, interface fixtures |
| **Phase 5A**: `cargo-avm` child-contract artifact pipeline | none (design can start immediately) | Phase 5B, 5C | 1, 2, 3, 4A | `crates/cargo-avm/src/`, manifest/build artifact plumbing |
| **Phase 5B**: `compile_contract!` / `arc4_create` SDK/macro API | Phase 5A + Phase 2 | Phase 5C | Phase 1, 3, 4 | `crates/avm-sdk`, `crates/avm-macros`, `crates/cargo-avm` |
| **Phase 5C**: Migrate xgov parent/mock to real child embedding | Phase 5A + 5B | final xgov cleanup/phase 6 | docs/other fixtures | `xgov_registry`, `xgov_registry_mock`, new factory parity fixture |
| **Phase 6**: Conformance, docs, rollout | Phases 1–5 (incremental checks may land earlier) | plan completion | independent doc/test lanes | full test/parity/benchmark suite, `AGENTS.md` |

**Suggested execution waves (agent-parallelizable):**

1. **Wave 1 (up to 5 parallel lanes):** Phase 1, Phase 2, Phase 3, Phase 4A, Phase 5A.
   These are largely file-disjoint. Avoid simultaneous edits to `avm-macros/src/contract.rs`
   until Phase 3’s macro surface is settled.
2. **Wave 2:** Phase 4B, Phase 5B, xgov schema-assertion restoration (Phase 1 consumer), and new
   regression fixtures. Phase 4B and Phase 5B can run in parallel once their prerequisites land.
3. **Wave 3:** Phase 5C migrations, full parity/localnet verification, Phase 6 documentation and
   benchmark refresh.

---

## 4. Phases

### Phase 0 — Baseline, Inventory & Conformance Guards

**Goal:** Lock in the current xgov/parity baseline and add lightweight assertions so later phases
can prove they reduce workarounds without changing contract behavior.

> Baseline/final verification results, the remaining API inventory, accepted non-goals, and the
> regression-guard mapping are recorded in [`BASELINE_AND_INVENTORY.md`](BASELINE_AND_INVENTORY.md).
> Pre-Phase-1 baseline: 347 manifest entries / 347/347 `algod` OK. Final Phase 6: 350 contracts /
> 350/350 `algod` OK (three new regression fixtures).

**Depends on:** none  
**Blocks:** final acceptance only  
**Parallelizable:** with all phases

#### Tasks

- [x] Record current baseline commands/results in this doc or a linked appendix:
  - [x] `PUYA_PARITY_FILTER=xgov cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture`
  - [x] `python3 tests/puya_parity/compare.py` (record 347/347 `algod` OK and xgov deltas)
  - [x] `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`
- [x] Add/identify regression assertions needed for the gaps (may be added incrementally in each
      phase rather than all in Phase 0):
  - [x] Txn/GTxn schema getters fixture or xgov `#[init]` assertions.
  - [x] ABI-call helper fixture covering 3+ args, payment argument, custom fee, and error return.
  - [x] `Box<T>`/`BoxMap` mutation fixture.
  - [x] ARC-56 event-scoping assertions for xgov (council/mock/subscriber `events: []`, proposal
        5 events, registry 6 events).
  - [x] Parent→child contract factory fixture for `compile_contract`/`arc4_create`.
- [x] Inventory remaining puyapy `op`/`Txn`/`GTxn`/`itxn`/storage APIs not exposed by `avm-sdk`
      (start from wrappers/enums already in `crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs`
      and `crates/avm-sdk/src/intrinsics.rs`).

#### Exit criteria

- [x] Baseline numbers and known workarounds are documented in this plan.
- [x] Each later phase has at least one planned regression fixture/assertion.
- [x] No existing parity/benchmark baseline is changed accidentally.

---

### Phase 1 — Txn/GTxn Schema & Low-Level SDK Accessors

**Goal:** Close the direct-SDK accessor gaps that forced xgov to omit schema assertions or use
raw `intrinsics::*` calls.

**Depends on:** none  
**Blocks:** xgov schema-assertion restoration; final parity/cleanup  
**Parallelizable:** with Phases 2, 3, 4A, 5A (avoid concurrent edits with Phase 2/3 in shared
`avm-sdk/src/lib.rs` exports)

#### Tasks

- [x] Add typed current-transaction schema getters and intrinsics:
  - [x] `tx::global_num_uint()` / `tx::global_num_byte_slice()`
  - [x] `tx::local_num_uint()` / `tx::local_num_byte_slice()`
  - [x] Confirm backend intrinsic mapping/lowering (`GlobalNumUint`, `GlobalNumByteSlice`,
        `LocalNumUint`, `LocalNumByteSlice`) and add unit/parity coverage.
- [x] Add missing typed `gtxn` getters:
  - [x] `gtxn::Transaction::application_id()` (verify backend already has
        `gtxn_application_id`; remove xgov Proposal’s raw-intrinsic use).
  - [x] Audit other field getters present in puyapy `GTxn`/`Txn` but absent from `avm-sdk`.
- [x] Add any missing helper wrappers identified in Phase 0 inventory (e.g. direct
      `AppGlobal.get_ex_*` convenience if still missing; keep existing `StateValue` APIs).
- [x] Restore xgov `__init__` schema assertions in `council`, `proposal`, and `xgov_registry`
      `#[init]` functions (or document why a specific assertion cannot be ported).
- [x] Add a small parity fixture exercising all new getters and compile it through `algod`.

#### Exit criteria

- [x] All new getters compile in contract builds and emit expected TEAL fields; verified via
      parity fixture + `algod`.
- [x] xgov `#[init]` schema assertions match the baseline contract preconditions.
- [x] `PUYA_PARITY_FILTER=xgov`, workspace `cargo build`, `cargo clippy -- -D warnings`, and
      relevant tests pass.
- [x] No regression in existing parity bytecode/ops unless documented.

---

### Phase 2 — Typed ABI Calls, Payment/Inner-Txn Groups, Error & Assertion Helpers

**Goal:** Make cross-contract ARC-4 calls and ARC-65 error handling match puyapy ergonomics
without hand-written `itxn` sequences.

**Depends on:** none  
**Blocks:** Phase 5B (`arc4_create` convenience)  
**Parallelizable:** with Phase 1, 3, 4A, 5A

#### Tasks

- [x] Generalize `arc4` inner-call helpers beyond fixed arities:
  - [x] Keep existing `abi_call_0`..`abi_call_3` / `*_ret` APIs compatible.
  - [x] Add a macro/trait-based variadic ABI call API (or `abi_call_n!`) that encodes a
        selector + arbitrary ARC-4 arguments and decodes an optional return value.
  - [x] Support accompanying inner transactions/payment arguments in a typed way (building on
        `abi_call_1_payment_arg`, generalizing to multiple payment args/group indices if needed).
  - [x] Support custom fee, fee pooling, and multi-inner-txn groups without requiring callers to
        drop to manual `itxn::begin/next/submit`.
  - [x] Provide a typed call-result shape when the callee returns ARC-65 error strings (error
        inspection + optional created-app/tx metadata), or at minimum a standard
        `match_arc65_error!` helper.
- [x] Add ARC-65 error-handling ergonomics:
  - [x] Helper/macro to match `is_arc65_error`/`arc65_error_tail` against common `ERR_*`
        constants with explicit abort/default behavior.
  - [x] Refactor xgov registry/mock error handling to use it where behavior is identical.
- [x] Add assertion/logging ergonomics:
  - [x] Investigate puyapy assertion-message encoding (comment-only vs logged) and add an
        equivalent Rust macro/helper (e.g. `assert_msg!` / retained source comment metadata)
        without changing runtime semantics for plain `assert`.
  - [x] Keep `logged_assert!`/`logged_err!` as the runtime-logged path.
- [x] Add parity fixture(s) covering: >3 ABI args, payment argument group, custom fee, return
      decoding, ARC-65 error path; verify with `algod`/LocalNet if available.

#### Exit criteria

- [x] xgov registry/mock call sites no longer require custom/manual `itxn` plumbing for normal
      ARC-4 calls, and emitted behavior/bytecode is equivalent or smaller.
- [x] Existing `abi_call_*` users and all 347 parity contracts still pass.
- [x] New fixture exercises every new helper and compiles cleanly with `algod`.
- [x] `cargo build`, `cargo clippy --workspace --all-targets --offline -- -D warnings`, and
      relevant tests pass.

---

### Phase 3 — Box/Storage API Parity & Mutation Helpers

**Goal:** Reduce the value-semantics friction when reading/mutating boxes and structs, and align
the Rust `Box` API surface with puyapy’s model.

**Depends on:** none  
**Blocks:** Phase 4B (shared `avm-macros/src/contract.rs` coordination), final storage cleanup  
**Parallelizable:** with Phase 1, 2, 4A, 5A — coordinate macro edits with Phase 4B

#### Tasks

- [x] Add/align single-box storage API:
  - [x] Provide `Box<T>` (alias/newtype over `StateBox<T>`) with puyapy-like methods:
        `.value()`, `.get()`, `.exists()`, `.length()`, `.create(size)`, `.resize(new_size)`,
        `.replace(start, val)`, `.splice(start, del_len, val)`, `.delete()`, and bytes helpers.
  - [x] Ensure `Box<Bytes>` (xgov `proposal_approval_program`, Proposal `metadata`) works with
        these methods and emits the same box opcodes as current manual `StateBox` calls.
  - [x] Provide migration/compat aliases so existing `StateBox` fixtures keep compiling.
- [x] Improve `BoxMap` field/nested mutation ergonomics:
  - [x] Add closure-style mutation helpers (`modify`/`update` read-modify-write) that avoid
        repeated key/prefix construction and make dynamic-overwrite semantics explicit.
  - [x] Extend `#[arc4_struct]` BoxExt/BoxView generated helpers if needed for nested field
        mutation and dynamic resize hooks; document field-level vs whole-box tradeoffs.
  - [x] Audit xgov `xgov_box`/`proposer_box`/`request_box` field updates and use BoxExt/modify
        helpers where equivalent/better; remove unnecessary full get/set round-trips when the
        generated path is clearer.
- [x] Audit const-fn/aggregate ergonomics (`const { ... }` requirements); only make backend
      changes if a common pattern is cheap to support, otherwise document the Rust idiom.
- [x] Verify against `large_box_*` / `state_mutations` / `box_bool_array_append_read` parity
      fixtures and xgov.

#### Exit criteria

- [x] `Box<T>`/`StateBox<T>` API documented in `avm-sdk` and covered by fixture tests.
- [x] xgov box-backed fields use the new helpers where they reduce manual code without
      increasing bytecode or changing semantics; xgov parity passes.
- [x] Large-box/state parity tests compile and match expected behavior; no new TEAL validation
      errors.
- [x] Workspace build/clippy/tests pass.

---

### Phase 4 — ARC-56 Event Scoping & Interface/Stub Support

**Goal:** Eliminate per-contract event leakage in ARC-56 and reduce repeated interface/mock method
boilerplate.

**Depends on:** Phase 3 for 4B macro coordination; 4A has no dependency  
**Blocks:** xgov event-file/mock simplification; final cleanup  
**Parallelizable:** 4A with all phases; 4B with 1, 2, 4A, 5A after Phase 3 macro surface freezes

#### Phase 4A — ARC-56 event scoping

- [x] Define how ARC-56 determines contract events:
  - [x] Use `#[method(events = [...])]` metadata where present.
  - [x] For methods without explicit `events`, infer from emitted event types/reachable calls if
        feasible, or add an explicit contract-level `events = [...]` option.
  - [x] Keep existing `examples_arc_28`/`devportal_events` behavior intact.
- [x] Add ARC-56 assertions for xgov contracts (council/mock/subscriber `events: []`, proposal 5
      events, registry 6 events) in the parity harness or a dedicated test.
- [x] If scoping works cleanly, consider folding `proposal_events.rs`/`registry_events.rs` back
      into shared `common.rs` (or keep per-contract modules if they remain cleaner).
- [x] Verify existing `tests/references/puya` ARC-56/output parity tests and snapshots.

#### Phase 4B — Interface / ABI stub macro

- [x] Design a Rust interface/stub mechanism that matches puyapy use cases without emulating
      Python inheritance:
  - [x] e.g. `#[avm_sdk::interface]` trait or `interface_stub_impl!(Trait for Contract)` macro
        generating `#[method]` stubs/AST metadata for unimplemented methods.
  - [x] Preserve exact method selectors, arg names/types, readonly/actions, and ARC-56 metadata.
  - [x] Ensure generic Rust traits/default methods don’t conflict with existing `#[contract]`
        macro expansion.
- [x] Prototype on `XGovRegistryInterface` and refactor `xgov_registry_mock` to use it for the
      no-op/stub methods while keeping custom logic explicit.
- [x] Add a small fixture/test for interface composition and confirm method/schema/selector parity.

#### Exit criteria

- [x] ARC-56 event lists match desired contract-specific sets without leaking unrelated events;
      xgov ARC-56 assertions pass.
- [x] Existing ARC-28/ARC-56 tests pass.
- [x] Interface/stub macro prototype compiles and is used by at least one xgov mock contract (or
      documented if design proves not worthwhile).
- [x] Workspace build/clippy/tests + xgov parity pass.

---

### Phase 5 — Compile-Time Child Contracts (`compile_contract` / `arc4_create`)

**Goal:** Match puyapy’s ability to compile and embed a child contract’s approval/clear bytecode
and deployment metadata at parent build time, removing hardcoded artifact bytes.

**Depends on:** 5A has none; 5B depends on 5A + Phase 2; 5C depends on 5A + 5B  
**Blocks:** removal of xgov hardcoded Proposal program bytes/clear constant; final cleanup  
**Parallelizable:** 5A can start immediately and run with Phases 1–4; 5B then 5C

#### Phase 5A — `cargo-avm` child-artifact build pipeline

- [x] Design an offline-friendly contract dependency/artifact mechanism:
  - [x] Build child contract crate(s) before parent and expose their compiled artifacts via a
        deterministic environment/OUT_DIR path (no network, no external crates).
  - [x] Handle caching/invalidation when child source or backend changes (same fingerprint rules
        as parity fixtures).
  - [x] Reject/diagnose dependency cycles and missing child artifacts clearly.
  - [x] Decide API surface: e.g. manifest metadata, `cargo-avm` build flag, or
        `compile_contract!("path")` macro that reads an `OUT_DIR` artifact.
- [x] Add a minimal parent+child fixture demonstrating build ordering and artifact discovery.

#### Phase 5B — SDK/macro embedding and `arc4_create` API

- [x] Introduce a macro/SDK representation for compiled child contracts:
  - [x] `CompiledContract`/`EmbeddedContract` constants for approval pages, clear program, schema
        totals, template variables, and selector metadata.
  - [x] `compile_contract!` (or equivalent) producing the embedded contract value from child
        build output; page splitting >4096 B handled deterministically.
  - [x] Typed `arc4_create`/factory-call helper that sets approval/clear pages, extra pages,
        schema totals, method args/selector, fee, and returns created app ID/result metadata
        (building on Phase 2 helpers).
  - [x] Support template-variable substitution/parameterization if needed by child contracts.
- [x] Document usage and limitations (e.g. child must be a Rust contract crate built by
      `cargo-avm`; external/legacy artifacts remain manual).
- [x] Add a parity fixture that deploys/creates a child contract and asserts parent/child
      selectors and schema.

#### Phase 5C — Migrate xgov to embedded child contracts

- [x] Replace `XgovRegistry.open_proposal`’s manual `PROPOSAL_CLEAR_STATE_PROGRAM` usage with the
      embedded Proposal contract clear program (and approval pages from Proposal build output).
- [x] Replace `XgovRegistryMock.create_empty_proposal`’s `proposal_approval_page1.bin`/
      `proposal_approval_page2.bin` with the embedded Proposal child contract.
- [x] Remove or clearly mark any obsolete binary files/constants in xgov common/contracts.
- [x] Verify changing Proposal source is reflected in parent builds and re-run xgov parity/
      `algod` checks.
- [x] Reassess `reti` manual constant (`STAKING_POOL_CLEAR_PROGRAM`): keep manual if its baseline
      is TEALScript and byte-identical external artifact embedding is required, but document the
      comparison and whether the new mechanism can still compile a Rust child. Decision: keep the
      4-byte constant manually embedded because the reti parity baseline is an external TEALScript
      artifact (`StakingPool.clearProgram()`) and must remain byte-identical; `compile_contract!`
      only embeds `cargo-avm`-built Rust contract children. Documented in
      `tests/puya_parity/reti/validator_registry/src/lib.rs` and
      [`BASELINE_AND_INVENTORY.md`](BASELINE_AND_INVENTORY.md).

#### Exit criteria

- [x] Parent contract builds can embed a compiled child artifact deterministically and offline;
      cycle/missing-artifact errors are actionable.
- [x] `arc4_create` helper emits correct `ApprovalProgramPages`/`ClearStateProgramPages`/schema/
      args and passes `algod` compile + LocalNet/parity checks.
- [x] xgov registry and registry mock no longer contain manually hardcoded Proposal program
      bytes/clear constants and still pass xgov parity.
- [x] Workspace build/clippy/tests and full parity suite pass.

---

### Phase 6 — Conformance, Documentation & Rollout

**Goal:** Close the plan with durable tests, updated guidance, and verified benchmark/parity
status.

**Depends on:** Phases 1–5  
**Blocks:** plan completion  
**Parallelizable:** doc updates vs full test/parity runs; can start once each phase lands

#### Tasks

- [x] Add/retain regression coverage for every gap:
  - [x] txn/gtxn schema getters + xgov restored assertions
  - [x] ABI-call variadic/payment/fee/error/assertion helpers
  - [x] `Box<T>`/storage mutation helpers
  - [x] ARC-56 event scoping + interface macro
  - [x] parent→child `compile_contract`/`arc4_create` fixture
- [x] Run full verification:
  - [x] `cargo +nightly-2026-12-27 build --offline`
  - [x] `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`
  - [x] `cargo +nightly-2026-12-27 test --offline`
  - [x] `cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture`
  - [x] `python3 tests/puya_parity/compare.py` (algod/offline as available) and review
        `BENCHMARKS.md` diff.
  - [x] Verify `--offline` contract builds still work and no external crates were added to
        `avm-sdk`/`avm-macros`.
- [x] Update docs:
  - [x] `AGENTS.md` with new SDK/macros/`cargo-avm` APIs and gotchas.
  - [x] Mark checklist/status in this plan; link from related plans if appropriate.
  - [x] Update xgov contract comments/workarounds to reference the new mechanisms.
- [x] Review any remaining puyapy differences and explicitly record accepted non-goals in this doc.

#### Exit criteria

- [x] All Phase 1–5 exit criteria are checked.
- [x] Full workspace build, clippy, and test suite pass offline.
- [x] Full parity suite passes and `algod` compiles all tracked contracts cleanly.
- [x] xgov no longer relies on hardcoded Proposal child bytecode/clear program workarounds; ARC-56
      event lists are contract-scoped.
- [x] New APIs are documented in `AGENTS.md` and covered by fixtures/tests.
- [x] No new external dependencies in `avm-sdk`/`avm-macros`; `puya` submodule remains clean.

---

## 5. Overall Plan Exit Checklist

- [x] Phase 0 baseline/conformance guards complete.
- [x] Phase 1 txn/gtxn & SDK accessors complete; xgov schema assertions restored.
- [x] Phase 2 typed ABI-call/error/assertion ergonomics complete.
- [x] Phase 3 `Box`/storage mutation ergonomics complete.
- [x] Phase 4 ARC-56 event scoping and interface/stub support complete.
- [x] Phase 5 compile-time child-contract embedding + xgov migration complete.
- [x] Phase 6 full verification, docs, and benchmark review complete.

