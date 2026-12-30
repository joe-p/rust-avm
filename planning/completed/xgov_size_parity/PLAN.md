# xGov Size Parity: `xgov_registry_mock` / `xgov_proposal`

## 1. Summary

`xgov_registry_mock` is `+689 B` larger than its reference artifact (`8078 B` vs. `7389 B`):

- **`+377 B`** is inherited from the embedded child `Proposal` program:
  - Reference embeds Puya's `Proposal` artifact: `4096 + 121 = 4217 B` approval + `4 B` clear.
  - Rust embeds the Rust-compiled `xgov_proposal` artifact: `4096 + 498 = 4594 B` approval + `4 B` clear.
  - Both contracts are 1:1: both call `arc4_create(Proposal, proposer)` and embed the child approval/clear pages. The difference is only the child program's size (`xgov_proposal`, also `+377 B`).
- **`+312 B`** is in the outer `XgovRegistryMock` logic, mostly offset by savings in ARC-65 error handling.

`xgov_proposal` itself is `+377 B` (`4594 B` vs. `4217 B`), caused primarily by:

1. **Double conversion/validation of narrow ARC-4 integers** (`u32`/`u8`) in events/return structs (`~200 B`).
2. **Per-arm `OnCompletion` checks** in the router caused by one `DeleteApplication` method (`~64 B`, plus route-tail overhead).
3. **Minor helper/control-flow differences** (`is_quorum_*`, `is_proposer`, `assert_draft_and_proposer`, extra validation subroutine) (`~60–80 B`).

### Scope: vendored `puya/` impact

The planned fixes are primarily in rust-avm layers, not in the vendored `puya/` submodule:

- **Macro/router fixes:** `crates/avm-macros/src/{contract,interface}.rs`
- **Fixture/SDK source fixes:** `tests/puya_parity/xgov/{common.rs,proposal/src/lib.rs}`, optionally `crates/avm-sdk/`
- **Backend/gap fixes:** `crates/rustc_codegen_avm/src/puya_backend/{lower,gap,arc4_bridge}.rs` operating on rust-avm-generated `puya_ir::Program`

No vendored `puya/crates/**` changes are required for the main fixes. Only Phase 2.2 is an optional investigation that could reveal a generic issue in Puya's own passes (e.g. `puya-ir/src/builder/aggregates/arc4_codecs.rs` native-u32 overflow checks or `intrinsic_simplification.rs` late `extract_uint32` fusion); if so, prefer a minimal generic upstreamable change in `puya/` and pin/record the submodule commit, otherwise keep the fix in `rustc_codegen_avm`.

---

## 2. Detailed Analysis

### 2.1 `xgov_registry_mock`: embedded child program (`+377 B`)

`tests/puya_parity/xgov/xgov_registry_mock/src/lib.rs` uses:

```rust
avm_sdk::compile_contract!(pub struct Proposal = "proposal");
```

and `create_empty_proposal` performs:

```rust
Arc4Create::new(&Proposal::CONTRACT, Proposal::METHOD_CREATE)
    .args((proposer,))
    .submit_created()
```

Reference `XgovRegistryMock.approval.teal` lines 2252–2264 embed:

```teal
pushbytes base64(CoEBQw==)       // clear program, 4 B
pushbytes base64(CiAFAAEg...)    // approval page 1, 4096 B
pushbytes base64(i/84GDII...)    // approval page 2, 121 B
```

Rust `xgov_registry_mock.approval.teal` lines 135–140 embed:

```teal
pushbytes 0x0b200600...          // approval page 1, 4096 B
pushbytes 0x14124100...          // approval page 2, 498 B
pushbytes 0x0b810143             // clear program, 4 B
```

Both use the same `create(address)void` selector (`0xcc694eaa`) and schema
(`GlobalNumUint=27`, `GlobalNumByteSlice=3`, `ExtraProgramPages=2`).

Therefore, any reduction in `xgov_proposal` automatically reduces
`xgov_registry_mock` by the same number of bytes.

### 2.2 `xgov_registry_mock`: outer router duplication

`XgovRegistryMock` uses `#[avm_sdk::contract(interfaces = [XGovRegistryInterface])]`.

Generated dispatch layers:

```text
__avm_approval
  -> __avm_dispatch_router
       -> __avm_dispatch_explicit
       -> <XgovRegistryMock as XGovRegistryInterface>::__avm_interface_dispatch
```

`generate_interface_router` in `crates/avm-macros/src/contract.rs` calls
`emit_abi_method_body(..., check_oc = true, ...)` per method and emits
`if application_id() == 0 { return false; }` for every default `CreateMode::Disallow`
method. `crates/avm-macros/src/interface.rs` also emits `check_oc = true` and the
create-mode guard inside every `__avm_interface_dispatch` arm.

Unlike `emit_router_body` (which hoists a common `OnCompletion` check and separates
create/call groups), this produces a repeated 9-byte guard in each route arm:

```teal
txn ApplicationID   ; 2 B
bz ...              ; 3 B
txn OnCompletion    ; 2 B
!                   ; 1 B
assert              ; 1 B
```

Counts:

| Pattern | Reference | Rust |
|---|---:|---:|
| `txn ApplicationID` | 3 | 49 |
| `txn OnCompletion` | 2 | 48 |
| `!` | 1 | 47 |
| `bz` | 11 | 64 |
| extra `b` branches | 5 | 55 |

- 45 duplicated guard headers × 9 B = `405 B`, versus one shared check in reference.
- Routes end in `intc_1; b main_block@247` (4 B) instead of reference `intc_0; return`
  (2 B), adding roughly `88 B` across 44 arms.

Gross routing overhead is roughly `~484 B`.

Rust is smaller elsewhere by roughly `~172 B`, mainly because
`match_arc65_error!` collapses all-abort error branches into an `ERR:` prefix check,
whereas reference materializes/matches error strings (`Unauthorized`, `Voter not found`,
`Missing Config`, `Voter already voted`, `Votes invalid`, `Voting Period Expired`).

Net outer delta: `~484 - ~172 = +312 B`.

### 2.3 `xgov_proposal`: narrow ARC-4 integer double conversion (`~200 B`)

`tests/puya_parity/xgov/proposal/src/lib.rs` defines:

```rust
fn to_u8(v: u64) -> u8 {
    arc4::UInt8::from_u64(v).as_u64() as u8
}
fn to_u32(v: u64) -> u32 {
    arc4::UInt32::from_u64(v).as_u64() as u32
}
```

Shared ABI types in `tests/puya_parity/xgov/common.rs` use native integers:

- `VotingState`: 7 × `u32`
- `Vote` event: 8 × `u32`
- `Submitted` event: 2 × `u32`
- `Opened` event: 2 × `u8`

For each field, Rust lowers:

```teal
// to_u32: UInt32::from_u64(v).as_u64() as u32
dup; bitlen; 32; <=; assert
itob; 4; extract_uint32; 0xffffffff; &

// #[arc4_struct] BytesEncode for native u32 re-encodes:
itob; dup; bitlen; 32; <=; assert; extract 4 4
```

Reference emits only one encode:

```teal
itob; dup; bitlen; 32; <=; assert; extract 4 4
```

Evidence:

| Op/pattern | Reference | Rust |
|---|---:|---:|
| `& 0xffffffff` | 0 | 17 |
| `extract_uint32` | 0 | 17 |
| `bitlen` | 20 | 39 (`+19`) |
| `<=` | 23 | 43 (`+20`) |
| `assert` | 224 | 256 (`+32`) |
| `itob` | 52 | 67 (`+15`) |
| `& 255` | 0 | 2 |

`ProposalTypedGlobalState.focus` already uses `arc4::UInt8` and does **not** show the
double conversion, confirming that using encoded ARC-4 wrapper field types avoids the
round-trip.

### 2.4 `xgov_proposal`: per-arm `OnCompletion` checks (`~65–85 B`)

`Proposal` has default `NoOp` methods plus one method with:

```rust
#[avm_sdk::method(allow_actions = ["DeleteApplication"])]
```

In `emit_router_body`, `common_oc` is only hoisted when **all** ABI methods have the same
`on_completions`. Because `delete` differs, `common_oc = None` and
`check_oc_per_arm = true`, causing every NoOp route to start with
`txn OnCompletion; !; assert`.

- Reference: 2 `txn OnCompletion` occurrences (shared check + delete route).
- Rust: 18 occurrences.
- ~16 duplicate 4-byte checks = `~64 B`.
- Routes also converge on shared `b main_block@106` instead of direct returns:
  `~15–20 B` additional.

### 2.5 `xgov_proposal`: minor helper / control-flow differences (`~60–80 B`)

- `is_quorum_voters_reached` / `is_weighted_quorum_votes_reached`: Rust computes an
  explicit `threshold > 0` boolean and lowers to `dup`/`>`/`select`; reference uses a
  concise truthy `&&` form.
- `is_proposer` / `assert_draft_and_proposer`: Rust emits a branchy `global_get_ex`
  fallback (`bz ...; global ZeroAddress; assert`) instead of direct
  `app_global_get_ex; assert; ==`.
- `static_array_validate_107`: extra helper subroutine emitted for `Bytes32` validation.
- Incidental semantic parity note: `Proposal::init` Rust uses `Bytes32::zero()` (`bzero
  32`), while reference initializes `committee_id` with `typ.Bytes32.from_bytes(b"")`
  (empty bytes). This should be checked separately from size work.

---

## 3. Multi-Phase Plan

### Phase 0 — Baseline and invariants (blocking bootstrap)

1. Record baselines:
   - `xgov_proposal`: `4217 → 4594 B`
   - `xgov_registry_mock`: `7389 → 8078 B`
   - Compile both TEAL outputs with `algod` to reproduce counts.
2. Record pattern baselines:
   - Proposal: `txn OnCompletion=18`, `bitlen=39`, `& 0xffffffff=19`,
     `extract_uint32=17`
   - Mock: `txn ApplicationID=49`, `txn OnCompletion=48`,
     `intc_1; b main_block@247` tails
3. Confirm invariants:
   - ARC-56 JSON method/event signatures unchanged.
   - `xgov_registry_mock` remains a 1:1 behavioral port.
   - Targeted parity tests pass and TEAL verifies with `algod`.

**Blocks:** all implementation phases.

### Phase 1 — Router / interface dispatch codegen

#### 1.1 Design grouped dispatch helper (blocking 1.2 and 1.3)

In `crates/avm-macros/src/contract.rs`:

- Generalize `emit_router_body` beyond all-or-nothing `common_oc`:
  - Group ABI methods by `(create_mode, on_completions)`.
  - Hoist the common `OnCompletion` assertion once per group.
  - Emit per-arm OC checks only for genuinely heterogeneous groups.
- Apply the same grouping to `__avm_dispatch_explicit`.
- In `crates/avm-macros/src/interface.rs`, make `__avm_interface_dispatch` grouped:
  - All interface methods share default `NoOp` / `Disallow` except `create`
    (`Require`).
  - Hoist the common `OnCompletion == NoOp` check once before the selector dispatch.
  - Split create-mode dispatch (`ApplicationID == 0` vs nonzero) once instead of per
    arm.
- Keep explicit/interface tables separate for now; contract macros cannot inspect trait
  method selectors at expansion time. Self-hoisting within each dispatcher is the
  recommended first step.

**Exit criteria:** router checks happen once per group; no per-arm duplicate
`txn OnCompletion` / `txn ApplicationID`.

#### 1.2 Non-interface router changes (fixes `Proposal`)

- Update `emit_router_body` and `emit_abi_dispatch_group` in `contract.rs` to use grouped
  guards.
- One `DeleteApplication` method plus N `NoOp` methods should produce one shared NoOp
  check and one delete-route check, matching reference.

**Blocked by:** 1.1.  
**Parallel with:** 1.3 after shared helper API is frozen.

#### 1.3 Interface router changes (fixes `xgov_registry_mock` outer contract)

- Update `interface.rs` to emit grouped guards and avoid per-arm
  `if application_id() == 0 { return false; }`.
- Update `generate_interface_router` in `contract.rs` so `__avm_dispatch_explicit`
  also hoists shared checks.

**Blocked by:** 1.1.  
**Conflict note:** mostly separate files (`interface.rs` vs `contract.rs`), but shared
helper changes in `contract.rs` must land first; snapshot updates must serialize.

#### 1.4 Route epilogue / bool-return tail optimization

- Proposal arms branch to shared `intc_1; return` via `b main_block@106`; reference
  returns directly.
- Mock interface arms emit `intc_1; b main_block@247` through the
  `__avm_dispatch_router() -> bool` layer.
- Options:
  - Restructure interface dispatch to avoid returning `bool` through multiple layers.
  - Add a Puya-IR/backend CFG cleanup that sinks constant returns into unconditional
    branch predecessors.

Can be prototyped in parallel with 1.2/1.3 in `crates/rustc_codegen_avm`, but finalize
after the router shape is settled.

### Phase 2 — Narrow ARC-4 integer double conversion

Can start **immediately in parallel with Phase 1**; files are disjoint.

#### 2.1 Use encoded ARC-4 wrapper fields in shared xGov types (`~200 B`)

Files:

- `tests/puya_parity/xgov/common.rs`
- `tests/puya_parity/xgov/proposal/src/lib.rs`

Changes:

- Change ABI/event field types to encoded ARC-4 wrappers:
  - `VotingState`: 7 × `u32` → `arc4::UInt32`
  - `Vote`: 8 × `u32` → `arc4::UInt32`
  - `Submitted`: 2 × `u32` → `arc4::UInt32`
  - `Opened`: 2 × `u8` → `arc4::UInt8`
- Change `to_u32` / `to_u8` to return wrappers directly:
  ```rust
  fn to_u32(v: u64) -> arc4::UInt32 { arc4::UInt32::from_u64(v) }
  fn to_u8(v: u64) -> arc4::UInt8 { arc4::UInt8::from_u64(v) }
  ```
- Verify ARC-56 signatures remain `uint32` / `uint8` and event signatures are
  unchanged.
- Audit other users of `VotingState` / events for direct field access.

**Expected result:** `bitlen` count returns near reference (~20), `& 0xffffffff` → 0,
`extract_uint32` → 0.

#### 2.2 General backend / bridge hardening (optional, parallel with 2.1)

Files:

- `crates/rustc_codegen_avm/src/puya_backend/arc4_bridge.rs`
- `crates/rustc_codegen_avm/src/puya_backend/lower.rs`
- `crates/rustc_codegen_avm/src/puya_backend/gap.rs`

Tasks:

- Investigate why narrowing casts emit `& 0xffffffff` after `btoi(extract ...4)` is fused
  to `extract_uint32` later in the Puya optimizer; either recognize ARC-4
  `UInt<N>::as_u64()` as bounded or remove redundant masks after late fusion.
- Evaluate whether native Rust `u32`/`u8` `BytesEncode` needs its extra
  `bitlen <= width` assertion; add focused tests before changing behavior.

Can run alongside 2.1; merge after 2.1 and measure separately.

#### 2.3 Validate Proposal changes

- Rebuild backend and `xgov_proposal`.
- Confirm size reduction toward `4217 B` and inspect TEAL pattern counts.
- Run ARC-56 diff and `algod` verification.

**Blocked by:** 2.1 (and 1.2 for combined measurement).

### Phase 3 — Proposal helper / control-flow cleanup (blocked by 2.1)

All tasks touch `proposal/src/lib.rs` or shared helpers; run after 2.1 to avoid file
conflicts.

1. **Simplify quorum helpers:** rewrite `is_quorum_voters_reached` /
   `is_weighted_quorum_votes_reached` to match reference's concise truthy `&&` shape
   where safe.
2. **Simplify `StateValue` / `GlobalState::value()` fallback lowering:** investigate the
   `bz ...; global ZeroAddress; assert` shape in `is_proposer` /
   `assert_draft_and_proposer`; fix in SDK/backend if general, otherwise document.
3. **Re-evaluate `static_array_validate` helper:** keep only if smaller or required.
4. **Fix incidental `committee_id` init parity issue:** reconcile
   `Bytes32::zero()` (32 zero bytes) vs reference `from_bytes(b"")` (empty bytes),
   separately from size changes.
5. **Optional route epilogue follow-up** if 1.4 was deferred.

### Phase 4 — Integrated verification and benchmark update

Blocked by Phase 1 + Phase 2 (+ selected Phase 3).

- Build/lint/test:
  ```bash
  cargo +nightly-2026-12-27 build --offline
  cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
  cargo +nightly-2026-12-27 test --offline
  ```
- Targeted parity:
  ```bash
  PUYA_PARITY_FILTER=xgov_proposal cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture
  PUYA_PARITY_FILTER=xgov_registry_mock cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture
  ```
- Recompile TEAL through `algod`, compare sizes, and verify:
  - `xgov_proposal` recovers narrow-int and router overhead.
  - `xgov_registry_mock` drops from both the smaller embedded `Proposal` and outer
    interface-router cleanup.
  - ARC-56 output and xgov parity tests remain green.
- If 2.2 touches generic backend/encoding, run numeric/ARC-4 snapshots and broader xgov
  parity (`xgov_registry`, `xgov_council`, `xgov_subscriber_app_mock`).
- Update `BENCHMARKS.md` intentionally after inspecting snapshot diffs.

---

## 4. Parallelization Map

| Workstream | Files | Can start | Blocked by | Blocks |
|---|---|---|---|---|
| Phase 1.1 router design | `avm-macros/src/contract.rs` | Now | Phase 0 | 1.2, 1.3 |
| Phase 1.2 non-interface router | `contract.rs` | After 1.1 | 1.1 | Final router validation |
| Phase 1.3 interface router | `interface.rs`, `contract.rs` helper | After 1.1; parallel with 1.2 if helper API frozen | 1.1 | Mock outer byte savings |
| Phase 1.4 return-tail optimization | `rustc_codegen_avm` / macro | Investigate parallel with 1.2/1.3 | Finalize after 1.2/1.3 | Mock/Proposal tail bytes |
| Phase 2.1 ARC-4 wrapper fields | `xgov/common.rs`, `proposal/src/lib.rs` | Immediately, parallel with Phase 1 | Phase 0 only | 2.3, Phase 3, embedded child shrink |
| Phase 2.2 backend mask/bridge hardening | `rustc_codegen_avm/src/puya_backend/*` | Immediately, parallel with 1.x and 2.1 | Phase 0 only | Broader ARC-4/numeric contracts |
| Phase 3 helper cleanup | `proposal/src/lib.rs`, SDK | After 2.1 | 2.1 | Phase 4 |
| Phase 4 verification | all | After 1 + 2 (+ selected 3) | 1, 2, 3 | Release/benchmark update |

Recommended fastest path: start **Phase 2.1 immediately** in parallel with **Phase 1.1 →
1.2/1.3**, because Phase 2.1 is independent and removes the largest single `Proposal`
contributor, while Phase 1 addresses both routers.
