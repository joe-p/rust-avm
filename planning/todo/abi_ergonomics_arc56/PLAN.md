# ABI Ergonomics & ARC-56 Compliance Plan (`rust-avm`)

## 1. Purpose

The Akita-sc port (`95` production contracts, `445` tracked contracts total, `445/445`
`algod` OK) exposed two concrete gaps that were previously hidden by smaller Python-Puya and
xGov/reti ports:

1. **Typed C2C / inner-transaction ergonomics:** complex contracts fall back to hand-written
   selectors and raw `intrinsics::itxn_field_*` / `itxn_begin` / `itxn_next` / `itxn_submit`
   helpers instead of typed builders like Puya-TS `abiCall<typeof ...>` and
   `itxnCompose.begin/next`.
2. **ARC-56 metadata compliance:** emitted ARC-56 JSON diverges from the ARC-56 spec for
   method/event struct types, native storage value types, and template-variable types.

This plan defines two independent, parallelizable workstreams (A and B) with concrete APIs,
files, tests, and exit criteria. It does **not** change contract runtime behavior or add new
AVM operations; both tracks are primarily frontend/SDK/macro and metadata work.

**Related plans/harnesses:**
- [`../completed/puyapy_frontend_parity/PLAN.md`](../completed/puyapy_frontend_parity/PLAN.md) — prior frontend gap plan
- [`../completed/xgov_size_parity/PLAN.md`](../completed/xgov_size_parity/PLAN.md) — xGov size parity analysis
- [`../completed/puya_parity/PLAN.md`](../completed/puya_parity/PLAN.md) — parity corpus and Phase F C2C coverage
- `tests/puya_parity/manifest.tsv` / `tests/puya_parity/compare.py` / `BENCHMARKS.md`
- `tests/puya_parity/akita_PORTING.md` — conventions from the 95-contract Akita port

---

## 2. Current Baseline & Evidence

### 2.1 Workstream A: typed C2C / inner-txn ergonomics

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

### 2.2 Workstream B: ARC-56 metadata compliance

Current ARC-56 emission is in `crates/rustc_codegen_avm/src/arc56.rs`; template-variable
collection is in `crates/rustc_codegen_avm/src/puya_backend/template_vars.rs`.

Known deviations from the ARC-56 spec (`ARCs/arc-0056.md`):

1. **Method/event struct types:** ARC-56 requires `Method.args[].type`,
   `Method.returns.type`, and `Event.args[].type` to be an `ABIType` (expanded canonical ABI
   type), with the struct name in a separate optional `"struct": "StructName"` field. Currently
   `ty_to_arc56()` returns a bare struct name for `#[arc4_struct]`/`#[packed]` types and the
   renderer emits no `"struct"` field.
   - Akita survey: `1,281` methods total, `252` method arg/return occurrences currently emit a
     bare struct name as `"type"` (e.g. `EscrowConfig`, `SubscriptionKey`, `GateCtx`).
2. **Native storage value types:** `GlobalState`/`LocalState` raw values are not ARC-4
   length-prefixed. The spec uses `AVMUint64` / `AVMString` / `AVMBytes` for native AVM storage
   values. Currently `ty_to_arc56()` is reused for storage and emits ABI labels such as
   `uint64`, `string`, `byte[]`, `uint8` (Akita emitted global/local key valueTypes include
   `246` `uint64`, `119` `string`, `25` `address`, `18` `byte[]`, `13` `bool`, etc.). Struct
   names and ARC-4-encoded aggregate types are valid where storage actually stores ARC-4
   encoded values, so this needs an encoding audit rather than a blanket conversion.
3. **Template-variable types:** `TemplateVars` is `BTreeMap<String, &'static str>` and
   `template_vars.rs` collapses everything to AVM slot type `AVMUint64`/`AVMBytes` based on
   `gather_template_variables` from TEAL. ARC-56 allows `ABIType | AVMType | StructName`, and
   Puya preserves concrete types (e.g. `template_var::<Address>("SUNSET_CALLER")` should emit
   `"address"`, not `"AVMBytes"`; `AVMString`/`AVMBytes`/`AVMUint64` for raw native values).
4. **Rust keyword field names:** ARC-4 struct fields named `type` are emitted as `type_` in
   ARC-56 (e.g. `StakingPoolState`). The selector/encoding still use the canonical tuple
   expansion, but the client-visible field name diverges from the reference `"type"`. We should
   either support raw identifiers cleanly or support an explicit ARC-4 field rename attribute.
5. **Optional metadata:** `desc` is optional in ARC-56, so empty descriptions are compliant;
   preserving doc-comment descriptions is a future enhancement, not a compliance blocker.
6. **Consumers to keep in sync:** `crates/avm-macros/src/compiled.rs` reads child ARC-56
   `templateVariables` and currently maps non-`AVMUint64` types to `AVMBytes`
   (`TemplateVarKind`); `tests/snapshots/counter_arc4_arc56.snap`,
   `crates/cargo-avm/tests/puya_parity.rs` (`check_arc56` patterns),
   `crates/cargo-avm/tests/teal_snapshots.rs`, and `compile_contract!` validation messages may
   need updates. The existing `counter_arc4_arc56` snapshot intentionally records the old
   output and will change.

---

## 3. Scope & Non-Goals

### 3.1 Goals

- Provide typed, ergonomic, `no_std`/zero-runtime-overhead builders for all inner transaction
  kinds and C2C ABI calls.
- Generate typed call clients from `#[avm_sdk::interface]` (and contract declarations where
  practical) so selectors, arguments, transaction-parameter ordering, and return types are
  derived from the Rust method signature instead of handwritten selector strings.
- Make ARC-56 output spec-compliant for methods/events, storage keys/maps, template variables,
  and renamed fields, with regression tests and updated snapshots.
- Preserve or improve existing bytecode sizes; no new runtime abstraction/closure/array should
  survive into emitted TEAL. Builders must inline to the same AVM op sequences.
- Keep `avm-sdk`/`avm-macros` free of external dependencies and compatible with `cargo-avm
  build --offline`.
- Avoid vendored `puya/` changes unless an upstreamable generic issue is proven; keep `puya/`
  clean and record any new pin.

### 3.2 Non-goals

- No Python-style classes/multiple inheritance/MRO or dynamic dispatch.
- No replacement of `Arc4Codec`, existing ABI encoding/routing, or the `compile_contract!`
  artifact pipeline.
- No new AVM opcodes or semantic changes to transaction decoding/submission.
- No requirement to preserve exact JSON key order or add `desc` text extraction in this plan.
- No automatic rewrite of all existing `abi_call_*` call sites; compatibility helpers remain.

---

## 4. Workstream A: Typed C2C & Inner-Transaction Ergonomics

### Phase A1 — Complete inner-transaction builders and `AbiCall` fields

**Goal:** Let callers express any single inner transaction and any ARC-4 app-call group with
typed builders, with no need for local `emit_payment` / `emit_app_call` helpers.

**Primary files:**
- `crates/avm-sdk/src/arc4.rs` (or split a new `crates/avm-sdk/src/abi_call.rs` re-exported
  from `arc4`/`lib.rs` if size becomes unwieldy)
- `crates/avm-sdk/src/compiled.rs` (share field/builder logic with `Arc4Create`)
- `crates/avm-sdk/src/lib.rs` (`itxn` field wrappers remain the low-level source)

**Tasks:**

- [ ] Design a reusable transaction builder layer (generic `AbiTxnSpec` impls + structs) for all
      six AVM transaction types:
  - [ ] `AbiPayment` (existing; add `.sender()`, `.rekey_to()`, `.close_remainder_to()`,
        `.note()`, `.lease()` as needed, keeping existing constructors/semantics)
  - [ ] `AbiAssetTransfer` (asset, receiver, amount, sender, asset_sender/close_to/rekey, fee)
  - [ ] `AbiAssetConfig` (config asset, total, decimals, default frozen, unit/name/url/metadata
        hash, manager/reserve/freeze/clawback, rekey/fee)
  - [ ] `AbiAssetFreeze` (freeze asset/account/frozen, sender/rekey/fee)
  - [ ] `AbiKeyRegistration` (vote/selection keys, first/last/dilution, nonparticipation, fee)
  - [ ] `AbiApplicationCall` (app id, on-completion, approval/clear program or pages, extra
        pages, schema totals, accounts/assets/apps, reject version, sender/rekey/fee)
- [ ] Decide and document the common builder trait (`AbiTxnSpec`) contract: field emission order
      must match existing `itxn::*` lowering and preserve AVM field constraints/aliasing
      (`Type`/`TypeEnum` ordering, program vs program-pages, etc.).
- [ ] Extend `AbiTxnGroup` arity if needed (currently 1..=8); keep tuple impls macro-generated
      and zero-cost.
- [ ] Extend `AbiCall` with application-call fields/setters:
  - [ ] `.sender(Address)`, `.rekey_to(Address)`, `.on_completion(OnCompletion)`
  - [ ] `.approval_program(Bytes)` / `.approval_program_pages(...)` and clear equivalents
  - [ ] `.extra_program_pages(u64)`, `.schema(...)` / individual schema setters
  - [ ] `.note(Bytes)`, `.lease(Bytes)`, resource references (`.accounts(...)`, `.assets(...)`,
        `.applications(...)`) where needed
  - [ ] Ensure default behavior for `on_completion`/program pages matches existing no-field
        emission and does not add ops when unset.
- [ ] Refactor `Arc4Create` to reuse the same field-emission helpers/schema/on-completion logic
      where possible, avoiding two diverging implementations.
- [ ] Keep legacy `abi_call*` helpers and `AbiCall::new(app_id, selector)` source-compatible;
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

### Phase A2 — Generated typed call clients from `#[avm_sdk::interface]` / contract declarations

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

- [ ] Prototype hidden selector metadata / client generation using existing
      `arc4_method_selector` plumbing; verify selector bytes against reference `.arc56.json`
      and approval TEAL for interface methods with `Address`, struct, dynamic array, and
      type-alias arguments.
- [ ] Implement interface generated call constructors (all interfaces used by parity/real
      contracts, cross-crate).
- [ ] Extend to contract declarations (`#[contract] impl` inherent `#[method]` functions) or
      provide `abi_call!(Contract::method, app_id, args...)` fallback for generated clients.
- [ ] Add ergonomic `submit_*` forwarding on the generated builder type:
      `.submit()`, `.submit_ret::<R>()`, `.submit_receipt()`, `.submit_ret_receipt::<R>()`,
      `.fee(...)`, `.txns(...)`, and transaction-vs-value argument helpers.
- [ ] Add compile-fail/UI diagnostics for unsupported constructs (generic ABI methods, >15 ABI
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

### Phase A3 — `itxnCompose`-style group ergonomics and txn-parameter mapping

**Goal:** Make multi-transaction inner groups as concise as Puya-TS `itxnCompose.begin/next` and
ensure transaction-typed ABI parameters are hard to mis-order.

**Primary files:**
- `crates/avm-sdk/src/arc4.rs` / `compiled.rs` (group builder)
- generated client macros in `crates/avm-macros/src/{interface,contract}.rs`
- `crates/avm-sdk/src/intrinsics.rs` only if typed wrappers need new intrinsics

**Tasks:**

- [ ] Add a composable inner-group builder (name TBD, e.g. `AbiTxnGroupBuilder` /
      `itxn_compose!`) supporting:
  - [ ] begin with a transaction, append `next` transactions, append a terminal ARC-4 app call
        (with args/return decode), and submit;
  - [ ] optional return decode from the final app call (`itxn LastLog`) and created IDs;
  - [ ] dynamic/branch-selected transaction groups without allocating runtime arrays.
- [ ] Ensure generated typed callers for methods with multiple txn parameters document/emit the
      exact preceding-txn order expected by the router (`txn_indices` reverse order logic in
      `emit_abi_method_body`).
- [ ] Add convenience constructors for common patterns (`itxn::payment` / `itxn::asset_transfer`
      equivalents as typed builders; fee pooling rules; `fee = 0` vs `MinTxnFee`).
- [ ] Add builder support for `on_completion` create/update/delete calls and program-page
      creation matching `Arc4Create` conventions.
- [ ] Write regression fixtures with:
  - [ ] `pay` + args C2C call;
  - [ ] multiple txn args (`pay`, `axfer`) in one method;
  - [ ] dynamic group with conditional middle txn;
  - [ ] inner app call that creates an app (created app ID receipt) and one that calls a
        normal method returning a struct.

**Exit criteria:**
- The fixtures produce `algod`-valid TEAL and compile in the parity harness.
- For the same semantics as hand-written `itxn` sequences, assembled bytecode is equal or
  smaller (check snapshots/size harness).
- No un-inlined closure/array runtime helpers remain in emitted TEAL.

---

### Phase A4 — Pilot migration & ergonomics measurement

**Goal:** Validate the new API on real Akita/xGov patterns and quantify reduction in hand-written
boilerplate without changing artifacts unexpectedly.

**Tasks:**

- [ ] Migrate one Akita plugin group (e.g.
      `tests/puya_parity/akita_arc58_plugins_nfd/**` or
      `tests/puya_parity/akita_arc58_plugins_market/**`) from local `emit_payment`/
      `emit_app_call` helpers to SDK typed builders.
- [ ] Migrate representative `selector!`-based C2C calls to generated typed clients where the
      target interface/contract is declared in the same crate/common module.
- [ ] Before/after check: `PUYA_PARITY_FILTER=<group>` passes, selectors/state/events unchanged,
      `compare.py` sizes do not regress (ideally shrink by removing duplicated helper wrappers).
- [ ] Document the ergonomic mapping (Puya-TS `abiCall`/`itxnCompose` ↔ Rust typed caller/group
      builder) in `AGENTS.md` and/or `crates/avm-sdk/README` docs.

**Exit criteria:** at least one real Akita group migrated cleanly; local helper duplication
reduced; no shared-regression in parity/benchmarks.

---

## 5. Workstream B: ARC-56 Compliance & Metadata Fidelity

### Phase B1 — Structured ARC-56 type rendering (methods, returns, events)

**Goal:** Emit spec-compliant method/event/return type metadata: expanded `ABIType` in `type`,
separate optional `"struct"` field for named structs.

**Primary files:**
- `crates/rustc_codegen_avm/src/arc56.rs`

**Design:**

Introduce a structured renderer instead of `ty_to_arc56(...) -> String` everywhere, e.g.:
```rust
struct Arc56Type {
    /// Fully expanded canonical ARC-4 ABI type, e.g. "(uint64,uint64)" or "uint64[]".
    abi_type: String,
    /// Top-level named struct name, when the declared type is a named struct.
    struct_name: Option<String>,
}
```
Use context-aware helpers:
- **Method args / returns / event args:** `type = arc56.abi_type`,
  `"struct": struct_name` when present. Recursively expand nested structs inside tuples/arrays
  to canonical ABI tuple syntax; keep the top-level struct marker only when applicable per
  ARC-56.
- **`structs` table fields:** `type` may be `ABIType | StructName | StructField[]` per spec;
  retain struct names/nested field definitions as appropriate and de-duplicate/disambiguate
  names consistently (`contract_parent` logic remains).
- Update `MethodMeta` / `MethodArgMeta` / `EventMeta` / event arg structs from single
  `arc56_ty: String` to `Arc56Type` fields; update JSON rendering for method args, method
  returns, event args, and `defaultValue` if needed.

**Tasks:**

- [ ] Refactor `ty_to_arc56` into structured/context-aware functions; preserve struct
      disambiguation and cross-module naming (`sub::StructTwo` etc.).
- [ ] Render `"struct": "<Name>"` alongside expanded `"type"` for methods/returns/events.
- [ ] Add unit tests in `arc56`/core fixtures for:
  - [ ] direct struct arg/return;
  - [ ] tuple/array containing struct;
  - [ ] nested `#[arc4_struct]` and `#[packed]` structs;
  - [ ] type alias to struct;
  - [ ] >15 ABI argument packing behavior unaffected (selectors computed from canonical types
        remain identical).
- [ ] Verify selectors and TEAL remain byte-for-byte unchanged for all existing fixtures
      (metadata-only change).

**Exit criteria:**
- Emitted method/event JSON validates against the ARC-56 schema rules (add a small test helper
  that checks `struct` presence and expanded `type` against the `structs` table).
- `tests/snapshots/counter_arc4_arc56.snap` updated intentionally (`set_user` returns
  `(uint64,uint64)` + `"struct": "UserInfo"`).

---

### Phase B2 — Storage key/map type audit and native AVM type emission

**Goal:** Emit correct ARC-56 storage type labels for both raw AVM state and ARC-4-encoded
storage values.

**Primary files:**
- `crates/rustc_codegen_avm/src/arc56.rs`

**Tasks:**

- [ ] Build an explicit table of storage encodings for `GlobalState`, `LocalState`, `Box`,
      `BoxMap`, `GlobalMap`, `LocalMap`, `BoxVec`, `BoxRef`:
  - [ ] raw uint64-slot values (`u64`, `bool`, maybe `u8`-classification audit) → `AVMUint64`
        (or preserve ABI type only when Puya/reference expects encoded/narrow type — confirm
        against reference `out_O2`/Akita ARC-56 artifacts);
  - [ ] native `String` → `AVMString`, native `Bytes`/`Address`/raw byte storage →
        `AVMBytes` or static `address`/`byte[N]` where spec/reference requires and encoding is
        identical;
  - [ ] ARC-4 encoded structs/arrays/tuples → struct names / expanded ABI types per ARC-56
        storage rules;
  - [ ] box/map keys: native key bytes vs ARC-4 encoded keys (audit `storage.rs` key encoding
        and match reference/Akita conventions).
- [ ] Add `storage_type_to_arc56` (or context parameter) rather than reusing method/abi type
      rendering blindly; keep `keyType`/`valueType`/`prefix` rendering consistent.
- [ ] Add fixtures covering `GlobalState<String>`, `GlobalState<u64>`, `GlobalState<Address>`,
      `GlobalState<Arc4Struct>`, `BoxMap<Address, u64>`, `LocalMap<u64, String>`,
      `Box<Bytes>`, `BoxVec<T>`, and raw vs ARC-4 encoded values.
- [ ] Update existing expectations in `crates/cargo-avm/tests/puya_parity.rs`
      (`storage_local_map_uint64`, `storage_global_map_account_struct`, etc.) and
      `tests/snapshots/counter_arc4_arc56.snap` only after validating the mapping against
      reference semantics.

**Exit criteria:**
- Storage metadata matches ARC-56 type rules and reference/Puya outputs for the audited
  fixture matrix; no unintended changes to generated TEAL/bytecode-size.

---

### Phase B3 — Typed template-variable metadata

**Goal:** Preserve concrete source type information for template variables in ARC-56 instead of
collapsing all bytes-like variables to `AVMBytes`.

**Primary files:**
- `crates/avm-sdk/src/types.rs` / `crates/avm-sdk/src/intrinsics.rs` (typed template-var
  loading path if needed)
- `crates/rustc_codegen_avm/src/puya_backend/{intrinsics,template_vars,lower,pipeline}.rs`
- `crates/rustc_codegen_avm/src/arc56.rs`
- `crates/avm-macros/src/compiled.rs` (child ARC-56 parser/classification)

**Design notes:**

- Today `template_var::<T>` generic wrappers inline to `template_var_bytes`/`template_var_u64`
  intrinsics; by the time TEAL metadata is scanned, only `AVMUint64`/`AVMBytes` remains.
- Capture the declared Rust type at lowering time by either:
  1. adding a typed/monomorphized template-var intrinsic or direct lowering of
     `template_var::<T>` where `T` is visible to `ty_to_arc56`, while preserving the existing
     `template_var_u64`/`template_var_bytes` intrinsics for raw compatibility; or
  2. recording a side table of template-var name → declared type during MIR lowering and
     threading it through pipeline/entry metadata into `emit_arc56_json`.
- Keep AVM execution type (`uint64` vs `bytes` slots) separate from ARC-56 display type:
  `address`, `string`, `byte[N]`, `uint64`, `bool`, `AVMString`, `AVMBytes`, etc. For
  `compile_contract!`/`cargo-avm` template substitution, `TemplateVarKind::{Uint64, Bytes}`
  remains the replacement encoding; update `crates/avm-macros/src/compiled.rs` to classify any
  non-`AVMUint64` string as bytes and report the actual type in diagnostics.
- Fallback missing type info to current AVMType behavior so raw/assembled programs still work.

**Tasks:**

- [ ] Implement typed capture and thread into `TemplateVars` / ARC-56 emission.
- [ ] Audit `Address`, `String`, `FixedBytes<N>`, `Bytes`, `bool`, `u64`, `AppId`, `AssetId`,
      `BigUInt`, struct/ARC4 template vars against reference Akita/Puya metadata.
- [ ] Add fixtures with `template_var::<Address>`, `template_var::<String>`,
      `template_var::<u64>`, `template_var::<FixedBytes<...>>`, and ARC-4 template vars.
- [ ] Update `deploy_template_variables` checks and `compiled_contract_embedding` tests.

**Exit criteria:**
- `SUNSET_CALLER`-style `template_var::<Address>` emits `"address"` (or whatever exact
  reference/spec type is confirmed); all other typed template vars preserve their concrete
  types; `compile_contract!` substitution behavior unchanged.

---

### Phase B4 — Keyword field-name fidelity (`type_` vs `type`)

**Goal:** Let ARC-4 structs preserve field names that are Rust keywords, at minimum via raw
identifiers or an explicit rename attribute.

**Primary files:**
- `crates/avm-macros/src/contract.rs` (`arc4_struct` expansion/metadata)
- `crates/rustc_codegen_avm/src/arc56.rs` (field name extraction)
- `crates/avm-sdk` / tests fixtures

**Tasks:**

- [ ] Check whether `pub r#type: u8` works through `#[arc4_struct]` and ARC-56 emission;
      if yes, document and migrate `StakingPoolState`/fixtures to use `r#type` while preserving
      key/ARC-56 field name `"type"`.
- [ ] If raw identifiers are not supported by the macro token paths (selector generation, field
      accessors), add explicit field metadata support, e.g.
      `#[arc4_field(name = "type")]` (and/or `#[arc4_struct(field(...))]`), and make the
      selector/encoder/accessors/ARC-56 use the overridden name.
- [ ] Add a regression fixture with a struct field named `type` and verify: ARC-56 struct field
      is `"type"`, selectors match reference signature expansion, field accessors/mutation work,
      and no generated code uses the Rust keyword illegally.
- [ ] Update `tests/puya_parity/akita_staking_pool` (and any other `type_` occurrences) if the
      rename mechanism is adopted for parity.

**Exit criteria:**
- No client-visible ARC-56 field name drift for Rust-keyword fields; existing generated code
  unaffected.

---

### Phase B5 — Conformance suite, snapshots, and rollout

**Goal:** Lock in ARC-56 compliance with automated regression checks and update all consumers.

**Tasks:**

- [ ] Add/expand JSON-based ARC-56 validation in `crates/cargo-avm/tests/` (avoid brittle
      substring checks for new assertions where possible):
  - [ ] every `Method.args[]/returns` and `Event.args[]` `type` must be a valid ABIType string
        (expanded, no bare struct names), and `"struct"` must reference an entry in `structs`;
  - [ ] storage `valueType`/`keyType` obey the audited AVM/ABI/struct rules;
  - [ ] template variables preserve declared types;
  - [ ] optional fields (`desc`, `readonly`, `events`, etc.) remain spec-shaped.
- [ ] Update intentional snapshot changes:
  - [ ] `tests/snapshots/counter_arc4_arc56.snap`
  - [ ] `crates/cargo-avm/tests/teal_snapshots.rs` assertions
  - [ ] `crates/cargo-avm/tests/puya_parity.rs` `check_arc56` expected patterns
        (`storage_local_map_uint64`, `storage_global_map_account_struct`,
        `devportal_abimethod_options`, `arc_56`, etc.)
  - [ ] `crates/cargo-avm/tests/interface_stubs.rs`, `arc56_event_scoping.rs`,
        `compiled_contract_embedding.rs` if affected
- [ ] Update `AGENTS.md` ARC-56 notes and any docs that describe storage/type metadata.
- [ ] Run full verification:
  ```bash
  cargo +nightly-2026-12-27 build --offline
  cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
  cargo +nightly-2026-12-27 test --offline
  cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
  python3 tests/puya_parity/compare.py
  ```
- [ ] Confirm bytecode sizes are unchanged in `compare.py` (metadata-only changes should not
      alter TEAL).

**Exit criteria:** full workspace + parity suite green; `BENCHMARKS.md` unchanged except for
intentional benchmark updates; no ARC-56 compliance violations in generated fixtures.

---

## 6. Dependencies, Parallelism & Suggested Waves

| Phase | Depends on | Blocks | Primary files |
|---|---|---|---|
| **A1** Inner-txn builders + `AbiCall` fields | none | A2/A3 migration | `avm-sdk/src/{arc4,compiled}.rs` |
| **A2** Typed clients from interfaces/contracts | A1 (builder surface) + selector prototype | A3/A4 | `avm-macros/src/{interface,contract}.rs`, `rustc_codegen_avm/src/puya_backend/intrinsics.rs` |
| **A3** `itxnCompose` group builder + txn-param mapping | A1, A2 | A4 | `avm-sdk/src/arc4.rs`, `avm-macros/src/*` |
| **A4** Pilot Akita/xGov migration + docs | A1–A3 | final ergonomics acceptance | Akita group `common.rs`/contracts, docs |
| **B1** Structured ARC-56 type rendering | none | B2/B3/B5 tests | `rustc_codegen_avm/src/arc56.rs` |
| **B2** Storage type encoding audit | B1 type context | B5 | `arc56.rs`, fixtures/tests |
| **B3** Typed template-variable metadata | none (can prototype in parallel with B1) | B5 | `avm-sdk` intrinsics/types, `puya_backend/{intrinsics,template_vars,lower}.rs`, `arc56.rs`, `avm-macros/src/compiled.rs` |
| **B4** Keyword field rename | none (macro/arc56 coordination) | B5 | `avm-macros/src/contract.rs`, `arc56.rs` |
| **B5** Conformance tests, snapshots, docs | B1–B4 | rollout | tests/snapshots/AGENTS |

**Suggested parallel waves:**
1. **Wave 1 (parallel):** A1 (SDK txn builders), B1 (ARC-56 structured type refactor), B3
   (typed template-var capture prototype), B4 (keyword field-name experiment). A1 and B1 do not
   share files except possibly `avm-sdk` vs `rustc_codegen_avm`; coordinate only if selector
   plumbing needs changes.
2. **Wave 2 (parallel after A1/B1 API freeze):** A2 (typed clients), B2 (storage type audit),
   B3 completion, B4 completion. Avoid simultaneous edits to
   `crates/rustc_codegen_avm/src/arc56.rs`; B2/B3 consume B1’s helper API.
3. **Wave 3:** A3 (compose/group ergonomics), B5 tests/snapshots/docs, then A4 pilot migration.
4. **Wave 4:** full workspace/clippy/parity/compare verification and final cleanup.

---

## 7. Risks & Mitigations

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
- **ARC-56 storage semantics:** blindly switching all storage labels to AVMType could break
  ARC-4-encoded structs/arrays/box values. Mitigation: encoding audit table + fixture matrix +
  compare against Puya/Akita reference artifacts; update snapshots intentionally.
- **Template variable typing across inlining/assembly:** generic wrapper inlining may erase the
  declared Rust type. Mitigation: capture at monomorphized lowering/intrinsic boundary or add a
  typed intrinsic; keep AVM kind separate from ARC-56 display type and preserve fallback.
- **Consumer compatibility:** `compile_contract!`/child artifact parsers, `compare.py`, and
  downstream snapshots assume current metadata. Mitigation: update `avm-macros/src/compiled.rs`
  and tests in the same wave; keep metadata parser tolerant of additional ABI type strings.
- **Vendored `puya/` scope:** keep implementation in rust-avm SDK/macros/backend; if a generic
  Puya issue is found, make a minimal upstreamable change and record the pinned `puya/` commit.
