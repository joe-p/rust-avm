# ARC-56 Spec Compliance & 1:1 Port Parity Plan (`rust-avm`)

## Completion summary (2026-12-30)

Status: **complete** — all phases implemented; no runtime/opcode changes (metadata-only).

- **Reference parity:** **98/98** Akita-sc + xGov-beta-sc reference contracts match
  semantically with **0 diffs** (the 2 Akita LogicSig passkey contracts have no
  `.arc56.json` reference). Pre-fix audit and baseline diff analysis:
  [`REFERENCE_AUDIT.md`](REFERENCE_AUDIT.md) and
  [`FULL_DIFF_REPORT.md`](FULL_DIFF_REPORT.md).
- **Full parity suite:** all **445** compiled parity contracts pass, and the parity test runs
  both `tests/puya_parity/arc56_compare.py` (semantic 1:1 diff) and
  `tests/puya_parity/arc56_validate.py` (ARC-56 schema/type validator) over
  `target/test-out/puya_parity`.
- **Tests/scripts added or updated:** `tests/puya_parity/arc56_compare.py`,
  `tests/puya_parity/arc56_validate.py`, `tests/fixtures/keyword_field_names.rs`,
  `tests/fixtures/template_var_types.rs`, `crates/cargo-avm/tests/arc56_conformance.rs`,
  `crates/cargo-avm/tests/template_var_types.rs`, plus ARC-56/storage/template-var unit tests
  in `arc56.rs`, `template_vars.rs`, and `avm-macros`.
- **Snapshots:** `tests/snapshots/counter_arc4_arc56.snap` updated intentionally
  (`arcs: [22, 28]`, expanded return `type` + `"struct"`, method `recommendations`/`events`,
  native `AVMUint64` state value, always-present `templateVariables: {}`).
- **Bytecode:** metadata-only compiler changes leave TEAL/bytecode sizes unchanged. The one
  port-level dispatch-order fix (`xgov_registry_mock` matching reference method order) reduces
  approval bytecode from 7167 B to 7148 B (`1120` vs `1137` TEAL ops), verified `OK` by
  `algod`; all other `BENCHMARKS.md` rows are unchanged (total parity approval bytecode
  `-5 B`).
- **Non-goal retained:** doc-comment `desc` prose extraction remains out of scope; empty
  optional `desc` is ARC-56 compliant.

## 1. Purpose

The Akita-sc (`95` production contracts) and xGov (`5` contracts) ports exposed concrete
ARC-56 metadata compliance gaps that were previously hidden by smaller fixtures: emitted ARC-56
JSON diverges from the ARC-56 spec and from the reference `.arc56.json` artifacts for
method/event struct types, native storage value types, template-variable types, Rust keyword
field names, and contract-level metadata details.

The end-state goal of this plan is two-fold:
1. Make `rustc_codegen_avm`'s ARC-56 emission fully spec-compliant (`ARCs/arc-0056.md`).
2. Ensure **all contract ports (`akita` and `xgov`) produce a 1:1 matching ARC-56 spec**
   against their reference `.arc56.json` artifacts in `tests/references/akita-sc` and
   `tests/references/xgov-beta-sc`, enforced by automated tests.

This plan is metadata-focused and does **not** change contract runtime behavior; metadata-only
compiler changes leave emitted TEAL/bytecode sizes unchanged (one port-level interface dispatch
order alignment for `xgov_registry_mock` reduced its approval bytecode by 19 B; see the
completion summary).

**Related plans/harnesses:**
- [`../../todo/abi_ergonomics/PLAN.md`](../../todo/abi_ergonomics/PLAN.md) — typed C2C & inner-transaction
  ergonomics (independent, split out from this work)
- [`../../todo/inheritance_ergonomics/PLAN.md`](../../todo/inheritance_ergonomics/PLAN.md) — storage-aware
  contract composition (coordinate recursive storage metadata with Phase 2)
- [`../../adrs/0001-defer-interface-impl.md`](../../adrs/0001-defer-interface-impl.md) — ADR on
  explicit interface composition
- [`../puyapy_frontend_parity/PLAN.md`](../puyapy_frontend_parity/PLAN.md) — prior frontend gap plan
- [`../puya_parity/PLAN.md`](../puya_parity/PLAN.md) — parity corpus and harness
- `tests/puya_parity/manifest.tsv` / `tests/puya_parity/compare.py` / `BENCHMARKS.md`
- `tests/puya_parity/akita_PORTING.md` — conventions from the 95-contract Akita port

---

## 2. Current Baseline & Evidence

Current ARC-56 emission is in `crates/rustc_codegen_avm/src/arc56.rs`; template-variable
collection is in `crates/rustc_codegen_avm/src/puya_backend/template_vars.rs`.

Reference `.arc56.json` artifacts for all ported contracts live alongside their reference TEAL
in `tests/references/akita-sc/projects/akita-sc/smart_contracts/artifacts/**/*.arc56.json`
(`95` contracts) and
`tests/references/xgov-beta-sc/smart_contracts/artifacts/**/*.arc56.json` (`5` contracts).
The target bar is **1:1 ARC-56 spec parity across all `akita` and `xgov` contract ports**
(matching `name`, `arcs`, `methods`, `bareActions`, `structs`, `state`, `events`, and
`templateVariables` against the reference specs).

Known deviations from the ARC-56 spec (`ARCs/arc-0056.md`) and reference artifacts:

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
6. **Port-level & remaining structural diffs across Akita and xGov:** beyond the four compiler
   gaps above, enforcing a 1:1 diff against every Akita and xGov reference `.arc56.json` may
   surface additional compiler-level or port-level discrepancies (e.g. `name`, `arcs`,
   method/arg names, `readonly`, `actions`, `bareActions`, `defaultValue`, `events` scoping,
   struct names/fields, storage key/map names/prefixes/schema counts, or template variable
   entries) that must be reconciled.
7. **Consumers to keep in sync:** `crates/avm-macros/src/compiled.rs` reads child ARC-56
   `templateVariables` and currently maps non-`AVMUint64` types to `AVMBytes`
   (`TemplateVarKind`); `tests/snapshots/counter_arc4_arc56.snap`,
   `crates/cargo-avm/tests/puya_parity.rs` (`check_arc56` patterns),
   `crates/cargo-avm/tests/teal_snapshots.rs`, and `compile_contract!` validation messages may
   need updates. The existing `counter_arc4_arc56` snapshot intentionally records the old
   output and will change.

---

## 3. Scope & Non-Goals

### 3.1 Goals

- Make ARC-56 output spec-compliant for methods/events, storage keys/maps, template variables,
  and renamed fields, with regression tests and updated snapshots.
- Achieve a **1:1 matching ARC-56 spec for all contract ports (`akita` and `xgov`)** against
  their reference `.arc56.json` artifacts in `tests/references/akita-sc` and
  `tests/references/xgov-beta-sc`, verified automatically in the test/parity suite (matching all
  semantic ARC-56 fields: `name`, `arcs`, `methods`, `bareActions`, `structs`, `state`,
  `events`, and `templateVariables`; excluding only compiler/build-specific fields such as
  `byteCode`, `source`, `sourceInfo`, `compilerInfo`, JSON key order, and optional `desc`
  prose).
- Keep emitted TEAL and bytecode sizes unchanged (metadata-only compiler changes; any
  port-level fixes must preserve `algod` validity and avoid bytecode regressions).
- Keep `avm-sdk`/`avm-macros` free of external dependencies and compatible with `cargo-avm
  build --offline`.
- Avoid vendored `puya/` changes unless an upstreamable generic issue is proven; keep `puya/`
  clean and record any new pin.

### 3.2 Non-goals

- No C2C / inner-transaction builder or typed call-client ergonomics work (tracked separately
  in [`../../todo/abi_ergonomics/PLAN.md`](../../todo/abi_ergonomics/PLAN.md)).
- No replacement of `Arc4Codec`, existing ABI encoding/routing, or the `compile_contract!`
  artifact pipeline.
- No new AVM opcodes or runtime semantic changes.
- No requirement to match build/compiler-specific ARC-56 fields (`byteCode`, `source`,
  `sourceInfo`, `compilerInfo`), exact JSON key order, or extract doc-comment `desc` text in
  this plan.

---

## 4. Implementation Phases

### Phase 1 — Structured ARC-56 type rendering (methods, returns, events)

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

- [x] Refactor `ty_to_arc56` into structured/context-aware functions; preserve struct
      disambiguation and cross-module naming (`sub::StructTwo` etc.).
- [x] Render `"struct": "<Name>"` alongside expanded `"type"` for methods/returns/events.
- [x] Add unit tests in `arc56`/core fixtures for:
  - [x] direct struct arg/return;
  - [x] tuple/array containing struct;
  - [x] nested `#[arc4_struct]` and `#[packed]` structs;
  - [x] type alias to struct;
  - [x] >15 ABI argument packing behavior unaffected (selectors computed from canonical types
        remain identical).
- [x] Verify selectors and TEAL remain byte-for-byte unchanged for all existing fixtures
      (metadata-only change).

**Exit criteria:**
- Emitted method/event JSON validates against the ARC-56 schema rules (add a small test helper
  that checks `struct` presence and expanded `type` against the `structs` table).
- `tests/snapshots/counter_arc4_arc56.snap` updated intentionally (`set_user` returns
  `(uint64,uint64)` + `"struct": "UserInfo"`).

---

### Phase 2 — Storage key/map type audit and native AVM type emission

**Goal:** Emit correct ARC-56 storage type labels for both raw AVM state and ARC-4-encoded
storage values.

**Primary files:**
- `crates/rustc_codegen_avm/src/arc56.rs`

**Tasks:**

- [x] Build an explicit table of storage encodings for `GlobalState`, `LocalState`, `Box`,
      `BoxMap`, `GlobalMap`, `LocalMap`, `BoxVec`, `BoxRef`:
  - [x] raw uint64-slot values (`u64`, `bool`, maybe `u8`-classification audit) → `AVMUint64`
        (or preserve ABI type only when Puya/reference expects encoded/narrow type — confirm
        against reference `out_O2`/Akita/xGov ARC-56 artifacts);
  - [x] native `String` → `AVMString`, native `Bytes`/`Address`/raw byte storage →
        `AVMBytes` or static `address`/`byte[N]` where spec/reference requires and encoding is
        identical;
  - [x] ARC-4 encoded structs/arrays/tuples → struct names / expanded ABI types per ARC-56
        storage rules;
  - [x] box/map keys: native key bytes vs ARC-4 encoded keys (audit `storage.rs` key encoding
        and match reference/Akita/xGov conventions).
- [x] Add `storage_type_to_arc56` (or context parameter) rather than reusing method/abi type
      rendering blindly; keep `keyType`/`valueType`/`prefix` rendering consistent.
- [x] Add fixtures covering `GlobalState<String>`, `GlobalState<u64>`, `GlobalState<Address>`,
      `GlobalState<Arc4Struct>`, `BoxMap<Address, u64>`, `LocalMap<u64, String>`,
      `Box<Bytes>`, `BoxVec<T>`, and raw vs ARC-4 encoded values.
- [x] Update existing expectations in `crates/cargo-avm/tests/puya_parity.rs`
      (`storage_local_map_uint64`, `storage_global_map_account_struct`, etc.) and
      `tests/snapshots/counter_arc4_arc56.snap` only after validating the mapping against
      reference semantics.

**Exit criteria:**
- Storage metadata matches ARC-56 type rules and reference/Puya outputs for the audited
  fixture matrix; no unintended changes to generated TEAL/bytecode size.

---

### Phase 3 — Typed template-variable metadata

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

- [x] Implement typed capture and thread into `TemplateVars` / ARC-56 emission.
- [x] Audit `Address`, `String`, `FixedBytes<N>`, `Bytes`, `bool`, `u64`, `AppId`, `AssetId`,
      `BigUInt`, struct/ARC4 template vars against reference Akita/xGov/Puya metadata.
- [x] Add fixtures with `template_var::<Address>`, `template_var::<String>`,
      `template_var::<u64>`, `template_var::<FixedBytes<...>>`, and ARC-4 template vars.
- [x] Update `deploy_template_variables` checks and `compiled_contract_embedding` tests.
      (Existing checks remain valid; added `avm-macros` unit tests for typed classification and
      `crates/cargo-avm/tests/template_var_types.rs` compilation coverage.)

**Exit criteria:**
- `SUNSET_CALLER`-style `template_var::<Address>` emits `"address"` (or whatever exact
  reference/spec type is confirmed); all other typed template vars preserve their concrete
  types; `compile_contract!` substitution behavior unchanged.

---

### Phase 4 — Keyword field-name fidelity (`type_` vs `type`)

**Goal:** Let ARC-4 structs preserve field names that are Rust keywords, at minimum via raw
identifiers or an explicit rename attribute.

**Primary files:**
- `crates/avm-macros/src/contract.rs` (`arc4_struct` expansion/metadata)
- `crates/rustc_codegen_avm/src/arc56.rs` (field name extraction)
- `crates/avm-sdk` / test fixtures

**Tasks:**

- [x] Check whether `pub r#type: u8` works through `#[arc4_struct]` and ARC-56 emission;
      if yes, document and migrate `StakingPoolState`/fixtures to use `r#type` while preserving
      key/ARC-56 field name `"type"`.
- [x] If raw identifiers are not supported by the macro token paths (selector generation, field
      accessors), add explicit field metadata support, e.g.
      `#[arc4_field(name = "type")]` (and/or `#[arc4_struct(field(...))]`), and make the
      selector/encoder/accessors/ARC-56 use the overridden name.
      *Not needed:* raw identifiers are supported end-to-end, so no rename attribute was added.
- [x] Add a regression fixture with a struct field named `type` and verify: ARC-56 struct field
      is `"type"`, selectors match reference signature expansion, field accessors/mutation work,
      and no generated code uses the Rust keyword illegally.
- [x] Update `tests/puya_parity/akita_staking_pool` (and any other `type_` occurrences across
      Akita and xGov ports) once the rename mechanism is adopted.

**Exit criteria:**
- No client-visible ARC-56 field name drift for Rust-keyword fields; existing generated code
  unaffected.

---

### Phase 5 — Conformance suite, 1:1 Akita/xGov ARC-56 parity, snapshots, and rollout

**Goal:** Lock in ARC-56 compliance and **1:1 matching ARC-56 specs across all `akita` and
`xgov` contract ports** with automated regression checks, and update all consumers.

**Tasks:**

- [x] Add/expand JSON-based ARC-56 validation in `crates/cargo-avm/tests/` (avoid brittle
      substring checks for new assertions where possible):
  - [x] every `Method.args[]/returns` and `Event.args[]` `type` must be a valid ABIType string
        (expanded, no bare struct names), and `"struct"` must reference an entry in `structs`;
  - [x] storage `valueType`/`keyType` obey the audited AVM/ABI/struct rules;
  - [x] template variables preserve declared types;
  - [x] optional fields (`desc`, `readonly`, `events`, etc.) remain spec-shaped.
- [x] Add an automated **1:1 ARC-56 parity check** (in `crates/cargo-avm/tests/puya_parity.rs`
      and/or a dedicated verification script/test) comparing every compiled **Akita** and
      **xGov** contract port's emitted `.arc56.json` against its reference `.arc56.json` in
      `tests/references/akita-sc` and `tests/references/xgov-beta-sc`:
  - [x] compare all semantic ARC-56 fields 1:1: `name`, `arcs`, `methods` (name, arg
        `name`/`type`/`struct`/`defaultValue`, return `type`/`struct`, `actions`, `readonly`,
        `events`), `bareActions`, `structs` (names and ordered field `name`/`type`), `state`
        (`schema`, `keys`, `maps`), `events`, and `templateVariables`;
  - [x] ignore only compiler/build-specific fields (`byteCode`, `source`, `sourceInfo`,
        `compilerInfo`), JSON key ordering, and optional `desc` text;
  - [x] audit and resolve every remaining compiler-level or port-level diff across all Akita
        (`95`) and xGov (`5`) contracts so every ported contract achieves a clean 1:1 match.
- [x] Update intentional snapshot changes:
  - [x] `tests/snapshots/counter_arc4_arc56.snap`
  - [x] `crates/cargo-avm/tests/teal_snapshots.rs` assertions (verified; unchanged)
  - [x] `crates/cargo-avm/tests/puya_parity.rs` `check_arc56` expected patterns
        (`storage_local_map_uint64`, `storage_global_map_account_struct`,
        `devportal_abimethod_options`, `arc_56`, etc.)
  - [x] `crates/cargo-avm/tests/interface_stubs.rs`, `arc56_event_scoping.rs`,
        `compiled_contract_embedding.rs` if affected (verified; unaffected)
- [x] Update `AGENTS.md` ARC-56 notes and any docs that describe storage/type metadata.
- [x] Run full verification:
  ```bash
  cargo +nightly-2026-12-27 build --offline
  cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
  cargo +nightly-2026-12-27 test --offline
  cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
  python3 tests/puya_parity/compare.py
  ```
- [x] Confirm bytecode sizes are unchanged in `compare.py` (metadata-only changes should not
      alter TEAL).

**Exit criteria:** full workspace + parity suite green; **100% of `akita` and `xgov` contract
ports produce a 1:1 matching ARC-56 spec** against their reference `.arc56.json` artifacts
(enforced by automated tests); `BENCHMARKS.md` unchanged except for intentional benchmark
updates; no ARC-56 compliance violations in generated fixtures.

---

## 5. Dependencies, Parallelism & Suggested Waves

| Phase | Depends on | Blocks | Primary files |
|---|---|---|---|
| **Phase 1** Structured ARC-56 type rendering | none | Phases 2, 3, 5 | `rustc_codegen_avm/src/arc56.rs` |
| **Phase 2** Storage type encoding audit | Phase 1 type context | Phase 5 | `arc56.rs`, fixtures/tests |
| **Phase 3** Typed template-variable metadata | none (can prototype in parallel with Phase 1) | Phase 5 | `avm-sdk` intrinsics/types, `puya_backend/{intrinsics,template_vars,lower}.rs`, `arc56.rs`, `avm-macros/src/compiled.rs` |
| **Phase 4** Keyword field rename | none (macro/arc56 coordination) | Phase 5 | `avm-macros/src/contract.rs`, `arc56.rs` |
| **Phase 5** Conformance tests, 1:1 Akita/xGov ARC-56 parity, snapshots, docs | Phases 1–4 | rollout | tests/snapshots/AGENTS, Akita & xGov ports |

**Suggested parallel waves:**
1. **Wave 1 (parallel):** Phase 1 (ARC-56 structured type refactor), Phase 3 (typed
   template-var capture prototype), Phase 4 (keyword field-name experiment).
2. **Wave 2 (after Phase 1 API freeze):** Phase 2 (storage type audit), Phase 3 completion,
   Phase 4 completion. Avoid simultaneous edits to `crates/rustc_codegen_avm/src/arc56.rs`;
   Phases 2 and 3 consume Phase 1's helper API.
3. **Wave 3:** Phase 5 automated 1:1 Akita/xGov ARC-56 diff harness, fixing any remaining
   compiler-level or port-level diffs, snapshots, docs, and full workspace/parity verification.

---

## 6. Risks & Mitigations

- **ARC-56 storage semantics:** blindly switching all storage labels to AVMType could break
  ARC-4-encoded structs/arrays/box values. Mitigation: encoding audit table + fixture matrix +
  compare against Puya/Akita/xGov reference artifacts; update snapshots intentionally.
- **Template variable typing across inlining/assembly:** generic wrapper inlining may erase the
  declared Rust type. Mitigation: capture at monomorphized lowering/intrinsic boundary or add a
  typed intrinsic; keep AVM kind separate from ARC-56 display type and preserve fallback.
- **1:1 ARC-56 drift across Akita/xGov ports:** subtle discrepancies in contract/method/arg/
  struct names, `readonly`/`actions`/`bareActions`, `defaultValue`, `events`, or storage
  keys/prefixes may exist between the Rust ports and reference contracts beyond the four
  compiler-level issues. Mitigation: run the automated 1:1 ARC-56 diff across all Akita (`95`)
  and xGov (`5`) contracts as soon as Phases 1–4 land to separate remaining compiler fixes from
  port-level fixes early.
- **Consumer compatibility:** `compile_contract!`/child artifact parsers, `compare.py`, and
  downstream snapshots assume current metadata. Mitigation: update `avm-macros/src/compiled.rs`
  and tests in the same wave; keep metadata parser tolerant of additional ABI type strings.
- **Vendored `puya/` scope:** keep implementation in rust-avm SDK/macros/backend; if a generic
  Puya issue is found, make a minimal upstreamable change and record the pinned `puya/` commit.
