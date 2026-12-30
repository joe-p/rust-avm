# Typed C2C & Inner-Transaction Ergonomics Plan (`rust-avm`)

## Completion summary (2026-12-30)

Status: **complete** — all four phases implemented; no AVM opcode/runtime semantic changes.

- **SDK (`crates/avm-sdk/src/abi_txn.rs`, `compiled.rs`):** typed builders for all six inner
  transaction kinds (`AbiPayment`, `AbiAssetTransfer`, `AbiAssetConfig`, `AbiAssetFreeze`,
  `AbiKeyRegistration`, `AbiApplicationCall`) implementing `AbiTxnSpec`; `InnerTxnFee`
  pooling/exact semantics; `AbiProgramPages`/`AbiRefList`; `AbiCall` app-call fields/resources
  and `AbiCallReceipt`; `TypedAbiCall`/`AbiVoid`/`AbiPackedTailArgs`; composable
  `AbiTxnGroupBuilder`/`AbiGroup` static/counted/dynamic groups with terminal
  `AbiCall`/`TypedAbiCall`/`Arc4Create` composition; `Arc4Create`/`GroupedArc4Create` share
  field/page emitters; creation/update/delete helpers.
- **Generated clients (`crates/avm-macros/src/abi_client.rs` + interface/contract macros):**
  `#[interface]` emits `__avm_client_<Trait>` (marker-impl selector resolution through backend
  `arc4_method_selector`), `#[contract]` emits `Contract::__avm_call_<method>`; supports
  transaction-vs-ABI argument split, declaration-order preceding transactions, `name`/`abi`
  overrides (including backend `__avm_abi_override` alias fix), `resource_encoding = "index"`,
  >15 ABI argument packed tail (up to 26), cross-crate clients, and clear unsupported-construct
  diagnostics. `arc56.rs` now discovers cross-crate interface traits implemented by local
  contracts.
- **Tests/fixtures:** `tests/fixtures/abi_txn_builders*.rs` +
  `crates/cargo-avm/tests/abi_txn_builders.rs` (byte-identical typed vs low-level TEAL);
  `tests/fixtures/typed_abi_clients*.rs` + `typed_abi_clients.rs` (9 tests including
  cross-crate usage and compile-fail diagnostics); `tests/fixtures/abi_group_builder*.rs` +
  `abi_group_builder.rs` (static/dynamic groups, router txn order, grouped `Arc4Create`, struct
  returns); `compiled_contract_embedding.rs` grouped child creation. Existing suite green.
- **Pilot migration:** Akita NFD group (`tests/puya_parity/akita_arc58_plugins_nfd`, 6
  contracts) moved off local raw `itxn`/`emit_*` helpers to SDK builders + generated clients
  (`Arc58Registry`, `NfdRegistry`, `NfdInstance`), and the migration-only `emit_*` compatibility
  escape hatches were removed from the SDK. All selectors/ARC-56 semantics remain unchanged.
  Canonical field order makes approval bytecode 11334 B → 11590 B (+256 B: NFD plugin 4709 B,
  Haystack 897 B, Inference 3290 B, HyperSwap 1489 B; mocks unchanged).
- **Docs:** [`crates/avm-sdk/ABI_ERGONOMICS.md`](../../../crates/avm-sdk/ABI_ERGONOMICS.md)
  (API surface, Puya-TS `abiCall`/`itxnCompose` mapping, limitations), `AGENTS.md` §3 bullet;
  `BENCHMARKS.md` updated.
- **Verification:** build, clippy `-D warnings`, full `cargo test --offline`, `puya_parity`
  (98/98 semantic reference comparisons, full corpus), `compare.py` (algod online; 445
  contracts), and `verify_teal.sh` on migrated NFD TEAL all pass.
- **Limitations documented:** inner `Lease` field is not emit-able (bundled Puya `itxn_field`
  immediate set), max 15 txn params / 26 ABI args for generated clients (resource refs max 8
  per kind), `default_args` metadata is not synthesized, resource index classification is
  syntactic, and `gitxn` indices must be compile-time constants.

## 1. Purpose

The Akita-sc port (`95` production contracts, `445` tracked contracts total, `445/445`
`algod` OK) exposed concrete contract-to-contract (C2C) and inner-transaction ergonomics gaps
that were previously hidden by smaller Python-Puya and xGov/reti ports:

- Complex contracts fall back to hand-written selectors and raw `intrinsics::itxn_field_*` /
  `itxn_begin` / `itxn_next` / `itxn_submit` helpers instead of typed builders like Puya-TS
  `abiCall<typeof ...>` and `itxnCompose.begin/next`.

This plan defines the SDK and proc-macro work required to give `rust-avm` zero-overhead,
type-safe inner-transaction builders, generated typed C2C call clients, and composable
multi-transaction inner groups. It does **not** change contract runtime behavior or add new AVM
operations.

**Related plans/harnesses:**
- [`../arc56_compliance/PLAN.md`](../arc56_compliance/PLAN.md) — ARC-56 spec compliance and 1:1
  Akita/xGov spec parity (independent, split out from this work)
- [`../../todo/inheritance_ergonomics/PLAN.md`](../../todo/inheritance_ergonomics/PLAN.md) — storage-aware
  contract composition
- [`../../adrs/0001-defer-interface-impl.md`](../../adrs/0001-defer-interface-impl.md) — ADR on
  explicit interface composition
- [`../puyapy_frontend_parity/PLAN.md`](../puyapy_frontend_parity/PLAN.md) — prior frontend gap plan
- [`../xgov_size_parity/PLAN.md`](../xgov_size_parity/PLAN.md) — xGov size parity analysis
- [`../puya_parity/PLAN.md`](../puya_parity/PLAN.md) — parity corpus and Phase F C2C coverage
- `tests/puya_parity/manifest.tsv` / `tests/puya_parity/compare.py` / `BENCHMARKS.md`
- `tests/puya_parity/akita_PORTING.md` — conventions from the 95-contract Akita port

---

## 2. Current Baseline & Evidence

Existing SDK support (`crates/avm-sdk/src/arc4.rs` and `crates/avm-sdk/src/compiled.rs`):

- `Arc4Codec` / `AbiCallArgs` (tuples 1..=16)
- `AbiCall<A, X>` with `.args(...)`, `.txns(...)`, `.fee(...)`, `.exact_fee(...)`,
  `.submit()`, `.submit_ret::<R>()`, `.submit_receipt()`, `.submit_ret_receipt::<R>()`
- `AbiTxnGroup` (tuples 1..=8) and `AbiTxnSpec`
- `AbiPayment` + `InnerTxnFee`
- `AbiCallReceipt` (`app_call_group_index`, `group_size`, created IDs, `return_value::<R>()`)
- legacy `abi_call`, `abi_call_ret`, `abi_call_with_fee`, `abi_call_0..3`, `abi_call_*_ret`
- `Arc4Create` in `compiled.rs` already has `.extra_program_pages`, `.schema`, `.on_completion`,
  `.txns`, `.fee`, and `submit_created*` helpers
- compile-time selector resolution: `arc4::method_selector(F)` /
  `intrinsics::arc4_method_selector(F)` resolved by the backend from the method `DefId`
  (`crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs`), plus `selector!("...")` literals
- interface/contract metadata: `#[avm_sdk::interface]` in
  `crates/avm-macros/src/interface.rs`, and method/txn parameter classification in
  `crates/avm-macros/src/contract.rs`

Concrete gaps exposed by Akita:

- `AbiTxnSpec` is implemented **only** for `AbiPayment`; no typed builders for `axfer`, `acfg`,
  `afrz`, `keyreg`, or `appl` inner transactions.
- `AbiCall` cannot set application-call fields such as `sender`, `rekey_to`, `on_completion`,
  approval/clear program pages, extra pages, schema totals, or note; `Arc4Create` has some of
  these but does not share a builder.
- Ports repeatedly reimplemented group-local raw helpers (`emit_payment` / `emit_app_call` in
  multiple Akita group `common.rs` files) and called `intrinsics::itxn_field_*` directly
  (`98` occurrences across the Akita ports).
- Selectors are still written as hand-typed strings in many places (`598` `selector!`
  occurrences across the Akita ports), which is verbose and easy to drift from the target
  method signature.
- Transaction-typed ABI parameters (`pay`/`axfer`) are decoded by generated routers and must be
  emitted in the correct preceding transaction order by callers; the SDK has no generated
  source-of-truth client that maps Rust method arguments to preceding inner transactions.

---

## 3. Scope & Non-Goals

### 3.1 Goals

- Provide typed, ergonomic, `no_std`/zero-runtime-overhead builders for all inner transaction
  kinds and C2C ABI calls.
- Generate typed call clients from `#[avm_sdk::interface]` (and contract declarations where
  practical) so selectors, arguments, transaction-parameter ordering, and return types are
  derived from the Rust method signature instead of handwritten selector strings.
- Provide `itxnCompose`-style ergonomics for multi-transaction inner groups without runtime
  array allocations.
- Preserve or improve existing bytecode sizes; no new runtime abstraction/closure/array should
  survive into emitted TEAL. Builders must inline to the same AVM op sequences.
- Keep `avm-sdk`/`avm-macros` free of external dependencies and compatible with `cargo-avm
  build --offline`.
- Avoid vendored `puya/` changes unless an upstreamable generic issue is proven; keep `puya/`
  clean and record any new pin.

### 3.2 Non-goals

- No ARC-56 metadata compliance or 1:1 spec parity work (tracked separately in
  [`../arc56_compliance/PLAN.md`](../arc56_compliance/PLAN.md)).
- No Python-style classes/multiple inheritance/MRO or dynamic dispatch.
- No replacement of `Arc4Codec`, existing ABI encoding/routing, or the `compile_contract!`
  artifact pipeline.
- No new AVM opcodes or semantic changes to transaction decoding/submission.
- No automatic rewrite of all existing `abi_call_*` call sites; compatibility helpers remain.

---

## 4. Implementation Phases

### Phase 1 — Complete inner-transaction builders and `AbiCall` fields

**Goal:** Let callers express any single inner transaction and any ARC-4 app-call group with
typed builders, with no need for local `emit_payment` / `emit_app_call` helpers.

**Primary files:**
- `crates/avm-sdk/src/arc4.rs` (or split a new `crates/avm-sdk/src/abi_call.rs` re-exported
  from `arc4`/`lib.rs` if size becomes unwieldy)
- `crates/avm-sdk/src/compiled.rs` (share field/builder logic with `Arc4Create`)
- `crates/avm-sdk/src/lib.rs` (`itxn` field wrappers remain the low-level source)

**Tasks:**

- [x] Design a reusable transaction builder layer (generic `AbiTxnSpec` impls + structs) for all
      six AVM transaction types:
  - [x] `AbiPayment` (existing; add `.sender()`, `.rekey_to()`, `.close_remainder_to()`,
        `.note()`, `.lease()` as needed, keeping existing constructors/semantics)
  - [x] `AbiAssetTransfer` (asset, receiver, amount, sender, asset_sender/close_to/rekey, fee)
  - [x] `AbiAssetConfig` (config asset, total, decimals, default frozen, unit/name/url/metadata
        hash, manager/reserve/freeze/clawback, rekey/fee)
  - [x] `AbiAssetFreeze` (freeze asset/account/frozen, sender/rekey/fee)
  - [x] `AbiKeyRegistration` (vote/selection keys, first/last/dilution, nonparticipation, fee)
  - [x] `AbiApplicationCall` (app id, on-completion, approval/clear program or pages, extra
        pages, schema totals, accounts/assets/apps, reject version, sender/rekey/fee)
- [x] Decide and document the common builder trait (`AbiTxnSpec`) contract: field emission order
      must match existing `itxn::*` lowering and preserve AVM field constraints/aliasing
      (`Type`/`TypeEnum` ordering, program vs program-pages, etc.).
- [x] Extend `AbiTxnGroup` arity if needed (currently 1..=8); keep tuple impls macro-generated
      and zero-cost.
- [x] Extend `AbiCall` with application-call fields/setters:
  - [x] `.sender(Address)`, `.rekey_to(Address)`, `.on_completion(OnCompletion)`
  - [x] `.approval_program(Bytes)` / `.approval_program_pages(...)` and clear equivalents
  - [x] `.extra_program_pages(u64)`, `.schema(...)` / individual schema setters
  - [x] `.note(Bytes)`, `.lease(Bytes)`, resource references (`.accounts(...)`, `.assets(...)`,
        `.applications(...)`) where needed
  - [x] Ensure default behavior for `on_completion`/program pages matches existing no-field
        emission and does not add ops when unset.
- [x] Refactor `Arc4Create` to reuse the same field-emission helpers/schema/on-completion logic
      where possible, avoiding two diverging implementations.
- [x] Keep legacy `abi_call*` helpers and `AbiCall::new(app_id, selector)` source-compatible;
      add `#[inline(always)]` to all builder forwarding methods and document usage examples.

**Exit criteria:**
- New builder types compile in `no_std` and appear in `avm-sdk` docs/tests without external
  dependencies.
- New fixture contract(s) under `tests/fixtures/` exercise all transaction kinds + app-call
  fields; generated TEAL matches the equivalent low-level `itxn` sequence byte-for-byte (or
  smaller due to existing optimizer passes).
- Existing `typed_abi_call*`, `devportal/inner_transactions`, `itxn_compose` parity tests still
  pass with unchanged or smaller artifacts.
- No local `emit_payment`/`emit_app_call` needed for a pilot Akita plugin/common rewrite.

---

### Phase 2 — Generated typed call clients from `#[avm_sdk::interface]` / contract declarations

**Goal:** Make interface/contract method declarations the source of truth for selectors,
argument encoding, preceding transaction args, and return types.

**Primary files:**
- `crates/avm-macros/src/interface.rs`
- `crates/avm-macros/src/contract.rs` (method metadata / param classification)
- `crates/avm-macros/src/lib.rs` (export new macro(s) if needed)
- `crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs` /
  `crates/rustc_codegen_avm/src/arc56.rs` only if selector-resolution plumbing needs extension
- `crates/avm-sdk/src/lib.rs` / `arc4.rs` re-exports

**Design constraints / proposed approach:**

- Do **not** hash syntactic Rust type tokens inside the proc macro: type aliases, `Rc`/struct
  paths, and ARC-4 expansion require `tcx` resolution. Reuse the existing backend selector
  resolver (`arc4_method_selector` / `compute_method_selector`) so generated calls resolve the
  exact canonical selector from the method `DefId`/signature, including explicit `abi = "..."`
  overrides.
- Generate one typed call constructor per ABI method, e.g. an interface trait `Foo` with
  `#[method] fn bar(&self, x: u64) -> MyStruct` produces a client surface similar to:
  ```rust
  // Name/shape finalized in implementation; illustrative:
  let result: MyStruct = FooCalls::bar(app_id, (x,))
      .fee(InnerTxnFee::Pooled)
      .submit_ret::<MyStruct>();
  ```
  or an equivalent `Trait::call_bar(app_id, ...)` / generated companion type. Ensure the name
  avoids collisions with contract structs and supports cross-crate use.
- Generated argument list must enforce the declared parameter types (including `resource_encoding
  = "index"` vs `"value"` where the generated client passes ARC-4 values, and `default_args`
  metadata where relevant).
- Split transaction-typed parameters from ABI value parameters using existing
  `classify_param_kind`: generated call methods accept typed inner-transaction builders for
  `pay`/`axfer`/... parameters and automatically emit them in the required preceding order
  before the application call, while ABI value params are encoded as `ApplicationArgs`. This
  mirrors `abiCall<typeof Foo.prototype.bar>({ args: [payTxn, value] })`.
- Keep selectors resolvable for interface traits (including default/overridden methods) and for
  contract inherent `#[method]` functions. Prototype the selector path first (small fixture with
  `#[interface]`, cross-module use, and struct/type-alias args) before generating broad APIs.
- Support `#[method(name = "...")]` and `abi = "..."` overrides in generated callers
  automatically by reusing the same metadata aliases.

**Tasks:**

- [x] Prototype hidden selector metadata / client generation using existing
      `arc4_method_selector` plumbing; verify selector bytes against reference `.arc56.json`
      and approval TEAL for interface methods with `Address`, struct, dynamic array, and
      type-alias arguments.
- [x] Implement interface generated call constructors (all interfaces used by parity/real
      contracts, cross-crate).
- [x] Extend to contract declarations (`#[contract] impl` inherent `#[method]` functions) or
      provide `abi_call!(Contract::method, app_id, args...)` fallback for generated clients.
- [x] Add ergonomic `submit_*` forwarding on the generated builder type:
      `.submit()`, `.submit_ret::<R>()`, `.submit_receipt()`, `.submit_ret_receipt::<R>()`,
      `.fee(...)`, `.txns(...)`, and transaction-vs-value argument helpers.
- [x] Add compile-fail/UI diagnostics for unsupported constructs (generic ABI methods, >15 ABI
      args where the existing 15-arg packing rule applies, ambiguous defaults) with actionable
      messages rather than silent selector drift.

**Exit criteria:**
- A fixture with `#[avm_sdk::interface]` methods taking `pay` + normal args, struct returns,
  and type aliases compiles through generated typed clients; emitted selectors/arguments match
  the existing `selector!`-based call byte-for-byte.
- Cross-crate interface client usage works (trait defined in a common crate, called from a
  contract crate).
- Existing interface/router tests (`tests/fixtures/interface_stubs.rs`,
  `crates/cargo-avm/tests/interface_stubs.rs`) remain green and ARC-56 metadata is unchanged.

---

### Phase 3 — `itxnCompose`-style group ergonomics and txn-parameter mapping

**Goal:** Make multi-transaction inner groups as concise as Puya-TS `itxnCompose.begin/next` and
ensure transaction-typed ABI parameters are hard to mis-order.

**Primary files:**
- `crates/avm-sdk/src/arc4.rs` / `compiled.rs` (group builder)
- generated client macros in `crates/avm-macros/src/{interface,contract}.rs`
- `crates/avm-sdk/src/intrinsics.rs` only if typed wrappers need new intrinsics

**Tasks:**

- [x] Add a composable inner-group builder (name TBD, e.g. `AbiTxnGroupBuilder` /
      `itxn_compose!`) supporting:
  - [x] begin with a transaction, append `next` transactions, append a terminal ARC-4 app call
        (with args/return decode), and submit;
  - [x] optional return decode from the final app call (`itxn LastLog`) and created IDs;
  - [x] dynamic/branch-selected transaction groups without allocating runtime arrays.
- [x] Ensure generated typed callers for methods with multiple txn parameters document/emit the
      exact preceding-txn order expected by the router (`txn_indices` reverse order logic in
      `emit_abi_method_body`).
- [x] Add convenience constructors for common patterns (`itxn::payment` / `itxn::asset_transfer`
      equivalents as typed builders; fee pooling rules; `fee = 0` vs `MinTxnFee`).
- [x] Add builder support for `on_completion` create/update/delete calls and program-page
      creation matching `Arc4Create` conventions.
- [x] Write regression fixtures with:
  - [x] `pay` + args C2C call;
  - [x] multiple txn args (`pay`, `axfer`) in one method;
  - [x] dynamic group with conditional middle txn;
  - [x] inner app call that creates an app (created app ID receipt) and one that calls a
        normal method returning a struct.

**Exit criteria:**
- The fixtures produce `algod`-valid TEAL and compile in the parity harness.
- For the same semantics as hand-written `itxn` sequences, assembled bytecode is equal or
  smaller (check snapshots/size harness).
- No un-inlined closure/array runtime helpers remain in emitted TEAL.

---

### Phase 4 — Pilot migration & ergonomics measurement

**Goal:** Validate the new API on real Akita/xGov patterns and quantify reduction in hand-written
boilerplate without changing artifacts unexpectedly.

**Tasks:**

- [x] Migrate one Akita plugin group (e.g.
      `tests/puya_parity/akita_arc58_plugins_nfd/**` or
      `tests/puya_parity/akita_arc58_plugins_market/**`) from local `emit_payment`/
      `emit_app_call` helpers to SDK typed builders.
- [x] Migrate representative `selector!`-based C2C calls to generated typed clients where the
      target interface/contract is declared in the same crate/common module.
- [x] Before/after check: `PUYA_PARITY_FILTER=<group>` passes, selectors/state/events unchanged,
      `compare.py` sizes do not regress (ideally shrink by removing duplicated helper wrappers).
- [x] Document the ergonomic mapping (Puya-TS `abiCall`/`itxnCompose` ↔ Rust typed caller/group
      builder) in `AGENTS.md` and/or `crates/avm-sdk/README` docs.
- [x] Run full verification:
  ```bash
  cargo +nightly-2026-12-27 build --offline
  cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
  cargo +nightly-2026-12-27 test --offline
  cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
  python3 tests/puya_parity/compare.py
  ```

**Exit criteria:** at least one real Akita group migrated cleanly; local helper duplication
reduced; full workspace + parity suite green with no size regressions.

---

## 5. Dependencies & Sequencing

| Phase | Depends on | Blocks | Primary files |
|---|---|---|---|
| **Phase 1** Inner-txn builders + `AbiCall` fields | none | Phase 2 / Phase 3 | `avm-sdk/src/{arc4,compiled}.rs` |
| **Phase 2** Typed clients from interfaces/contracts | Phase 1 (builder surface) + selector prototype | Phase 3 / Phase 4 | `avm-macros/src/{interface,contract}.rs`, `rustc_codegen_avm/src/puya_backend/intrinsics.rs` |
| **Phase 3** `itxnCompose` group builder + txn-param mapping | Phase 1, Phase 2 | Phase 4 | `avm-sdk/src/arc4.rs`, `avm-macros/src/*` |
| **Phase 4** Pilot Akita/xGov migration + docs | Phases 1–3 | final ergonomics acceptance | Akita group `common.rs`/contracts, docs |

This plan can execute completely in parallel with
[`../arc56_compliance/PLAN.md`](../arc56_compliance/PLAN.md) (no shared files except if Phase 2
touches selector plumbing in `crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs`).

---

## 6. Risks & Mitigations

- **Selector drift / macro-time type resolution:** cannot reliably resolve Rust type aliases or
  `arc4_struct` expansions inside a proc macro. Mitigation: resolve selectors through backend
  `arc4_method_selector`/`compute_method_selector` from method `DefId`; prototype across
  modules/aliases before broad codegen.
- **Bytecode size or op-count regressions:** builders must inline and expand to identical
  `itxn`/`intrinsics` sequences. Mitigation: `#[inline(always)]`, compare generated TEAL/byte
  sizes on C2C fixtures before/after, keep runtime helpers generic-free and avoid closures/arrays
  in emitted code.
- **API naming/collisions:** generated client names/modules must not collide with contract
  structs or user modules. Mitigation: use a reserved hidden namespace/companion type and
  document naming in the macro crate; test cross-crate imports.
- **Arc4Create vs AbiCall divergence:** two builders with overlapping fields can drift.
  Mitigation: share low-level field-emission helpers and unit-test field ordering.
- **Vendored `puya/` scope:** keep implementation in rust-avm SDK/macros/backend; if a generic
  Puya issue is found, make a minimal upstreamable change and record the pinned `puya/` commit.
