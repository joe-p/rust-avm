# Rust MIR Bytecode Size Excess: Analysis & Optimization Plan

## 1. Executive Summary

`BENCHMARKS.md` compares `rust-avm` (Rust MIR → Puya IR → TEAL) with Puya `O2`
(Python → AWST → Puya IR → TEAL). Aggregately, `rust-avm` is **4.5% smaller**
(97,055 B vs. 101,655 B), but size is concentrated in the wrong places:

- **108 of 296 paired contracts** are larger than Puya `O2`, for a total excess of
  **12,961 B**.
- The **top 5 contracts account for 40.9%** of that excess, the **top 10 for 57.1%**,
  and the **top 20 for 75.0%**.
- The largest offenders are dominated by ARC-4/tuple/array/box contracts:
  `large_box_nested_item` (+1,459 B), `tuples_nested` (+1,270 B),
  `mutable_call_me` (+918 B), `arrays_immutable` (+876 B),
  `arc4_dynamic_arrays` (+775 B), and `arrays_static_size` (+588 B).

The root causes fall into nine categories. The most important are:

1. **Rust lowers aggregate/ARC-4/array/box operations to raw AVM intrinsics, not to
   Puya's high-level aggregate IR nodes.** Puya's `O2` pipeline has passes that only
   match `BytesEncode`/`DecodeBytes`, `ArrayConcat`/`ArrayPop`/`ExtractValue`/`ReplaceValue`,
   and `BoxRead`/`BoxWrite`. `rustc_codegen_avm` currently constructs none of those nodes,
   so those optimizations are dead code for Rust programs.
2. **Value semantics cause eager ARC-4 decode → re-encode round-trips** at ABI/storage
   boundaries. A stored or received value is decoded into native Rust fields, then
   re-encoded even when it is returned/stored unchanged.
3. **Generic ARC-4 decoding re-validates fixed fields and tail bounds** that the parent
   length check, `extract3`, and `substring3` already enforce.
4. **Rust's typed casts insert redundant integer masks** (`& 0xffff`, `& 0xff`), mostly
   because SDK intrinsics are declared returning `u64` and immediately cast to `u8/u16/u32`.
5. **Constant AVM byte/array operations are materialized at runtime** because `rustc`
   cannot const-evaluate `#[avm_macros::intrinsic]` calls and the gap passes only fold a
   narrow set of byte operations.
6. **Inlining policy is mismatched**: `cargo-avm` forces rustc's MIR inliner on, causing
   unannotated helpers to be duplicated at callsites, while large `#[inline(always)]` SDK
   methods expand at callsites instead of sharing Puya-style subroutines.

This plan proposes a phased approach: low-risk mechanical reductions (masks, redundant
validation, trait overrides), inlining/helper-sharing cleanup, sound constant folding and
branch-to-`select` lowering, and then a high-leverage bridge from Rust lowering to Puya's
high-level aggregate IR so the existing Puya optimizer can perform encode/decode pair
elimination and box/aggregate forwarding.

**Target:** eliminate at least **50–60% of the 12,961 B excess** (≈6.5–7.5 KB) by
completing Phases 1–4, with no regressions on currently smaller-than-Puya contracts.

---

## 2. Baseline & Measurement Method

- Source: `BENCHMARKS.md` (296 paired contracts; sizes from `algod /v2/teal/compile`,
  340/340 compiled cleanly).
- Rust artifacts inspected from `target/test-out/puya_parity/<id>/*.approval.teal` /
  `*.lsig.teal`; Puya baselines from `tests/references/puya/**/out_O2/*.teal`.
- Metrics computed by parsing the benchmark table and counting executable TEAL ops
  (ignoring comments, labels, and `#pragma` lines), plus per-contract opcode histograms
  and subroutine/block sizes.

### 2.1 Excess by category (only contracts where `rust > puya`)

| Category | Contracts larger | Excess bytes |
|---|---:|---:|
| `arrays` | 9 | 2,325 |
| `arc4` | 12 | 1,804 |
| `large_box` | 7 | 1,623 |
| `tuples` | 3 | 1,426 |
| `c2c_f` | 6 | 1,407 |
| `storage` | 8 | 1,016 |
| `logicsig` | 3 | 687 |
| `examples` | 8 | 524 |
| `awst` | 4 | 520 |
| `regression` | 9 | 476 |
| all others | 39 | 1,153 |
| **Total** | **108** | **12,961** |

### 2.2 Aggregate opcode excess across the 108 larger contracts

Summing `(rust_op_count - puya_op_count)` over those contracts gives:

| Opcode | Excess | Opcode | Excess |
|---|---:|---|---:|
| `dup` | +1,111 | `assert` | +908 |
| `&` | +750 | `dig` | +600 |
| `swap` | +574 | `pushint` | +555 |
| `len` | +413 | `uncover` | +409 |
| `cover` | +389 | `==` | +382 |
| `intc_0` | +349 | `extract` | +349 |
| `b` | +340 | `bury` | +314 |
| `>=` | +287 | `intc_1` | +273 |
| `intc_3` | +270 | `concat` | +269 |
| `bz` | +256 | `intc_2` | +215 |
| `itob` | +172 | `frame_dig` | +171 |
| `extract_uint16` | +153 | `>` | +148 |
| `!` | +115 | `callsub` | +114 |

The profile is clear:

- **Stack shuffling** (`dup`/`dig`/`swap`/`cover`/`uncover`/`bury`: ≈3,400 excess ops)
  is the single largest symptom. It comes from extra live values, branchy/phi-heavy
  MIR CFGs, and large inlined aggregate expression trees.
- **Validation and masks** (`assert` + `&` + comparison/setup ops: ≈2,500 excess ops)
  are directly reducible without changing program semantics.
- **Generic byte manipulation** (`extract`/`concat`/`itob`/`len`/`bzero`: ≈1,500 excess
  ops) comes from Rust SDK implementations of ARC-4 encode/decode and array helpers.

### 2.3 Top positive deltas

| Contract | Reprod. category | Rust B | Puya B | Delta | Primary/cross-cutting causes |
|---|---|---:|---:|---:|---|
| `large_box_nested_item` | large_box | 2852 | 1393 | +1459 | Whole-box get/mutate/set; strict nested decode/re-encode; no `BoxRead`/`BoxWrite` high-level IR; masks/asserts |
| `tuples_nested` | tuples | 2661 | 1391 | +1270 | ARC-4 macro decode/re-encode; per-field checks; masks; stack shuffles |
| `mutable_call_me` | c2c_f | 1332 | 414 | +918 | State/ABI decode→re-encode round-trips (esp. `log_it`); per-field validation; masks |
| `arrays_immutable` | arrays | 5111 | 4235 | +876 | Generic array helpers vs Puya `_puya_lib`; masks/asserts; duplicate helper variants |
| `arc4_dynamic_arrays` | arc4 | 1839 | 1064 | +775 | Inline strict nested decode in methods; masks/tail asserts; no high-level array IR |
| `arrays_static_size` | arrays | 1794 | 1206 | +588 | rustc MIR inlining of `xtra` at 3 callsites; masks/asserts; generic array helpers |
| `storage_state_mutations` | storage | 1069 | 650 | +419 | Array helper implementation + masks/asserts; state decode/encode |
| `lsig_args_complex` | logicsig | 1248 | 858 | +390 | Per-field length revalidation of typed args; masks; inline unchecked decode |
| `awst_native_array` | awst | 469 | 93 | +376 | Constant array construction at runtime; helper call overhead; no constant folding |
| `arc4_types_mutation` | arc4 | 1385 | 1055 | +330 | Runtime constant array ops; inlined bool array push/pop; masks/asserts |
| `arc_56` | arc4 | 1187 | 869 | +318 | Per-field validation (`FixedArray<UInt64,2>` rechecks each `u64` len); masks/tail asserts |
| `lsig_args_complex_no_val` | logicsig | 935 | 645 | +290 | Same as `lsig_args_complex` (explicit unchecked round-trips + masks/asserts) |
| `reg_box_read_forwarding` | regression | 1175 | 923 | +252 | Whole-value box/array mutations not transformed by Puya box passes; masks/asserts |
| `storage_global_map_account_struct` | storage | 496 | 296 | +200 | Decode→re-encode of fixed `Data`; duplicate `Bytes4` length assert; branches vs `select` |
| `reg_numeric_encode_round_trips` | regression | 508 | 317 | +191 | `bitlen`/slice conversion paths; re-implementation of Puya numeric round-trip simplifications |
| `reg_leftover_branch` | reg_g | 568 | 391 | +177 | Accessor-level element revalidation (`static_array_validate_9`) and masks |
| `examples_struct_in_box` | examples | 298 | 152 | +146 | Whole dynamic struct decode/re-encode instead of trusting raw box bytes |
| `arc4_types_mutable_params` | arc4 | 139 | 4 | +135 | Runtime assertions/value checks in a contract Puya reduces to constant return |

(Full top-25 list in Appendix A.)

---

## 3. Root-Cause Categories

### C1. Missing high-level aggregate IR nodes (largest architectural cause)

**Observed:** `rustc_codegen_avm` lowers ARC-4, arrays, boxes, and aggregate
accesses into raw AVM `Intrinsic` nodes (`box_get`, `box_put`, `extract3`, `substring3`,
`concat`, `bzero`, …). A grep of `crates/rustc_codegen_avm/src` finds no construction of
`IrNodeKind::{BytesEncode, DecodeBytes, ArrayLength, ArrayPop, ArrayConcat, ExtractValue,
ReplaceValue, BoxRead, BoxWrite}`.

**Why it costs bytes:**
- The Puya IR optimizer in `puya/crates/puya-ir/src/optimize/` includes passes that only
  match those high-level nodes:
  - `EncodeDecodePairElimination` (`assignments::encode_decode_pair_elimination`)
  - `ReplaceAggregateBoxOps` (`add_box_extract_replace::replace_aggregate_box_ops`)
  - `MergeChainedAggregateReads` (`repeated_aggregate_reads_merge`)
  - `MinimizeBoxExistAsserts` (`eliminate_box_asserts`)
  - `ConstantReadsAndUnobservedWritesElimination` (`repeated_loads_elimination`)
- `lower_aggregate_nodes_with_context` maps high-level array/encode/decode/box nodes to
  the canonical shared `_puya_lib` implementations, choosing specialized variants by
  `Encoding` (fixed-size vs byte-length-head vs dynamic-element vs bit-packed). Rust's
  SDK instead emits its own Rust implementations (`dyn_body_set`, `dyn_array_concat`,
  `static_array_push`, `box_dynamic_array_concat_fixed`, …), which differ in size and
  are less amenable to sharing/folding.
- The pipeline order is: gap prepasses → `ssa.opt` (where aggregate passes run) →
  `lower_aggregate_nodes_with_context` → `ssa.array.opt`. Because Rust IR has no
  high-level nodes at `ssa.opt`, all those optimizations are skipped.

**Evidence:**
- `large_box_nested_item` (`nested_arr_append`/`nested_arr_pop`): whole `box_.get()` →
  decode/mutate → `box_.set(root)` remains a whole-box read/re-encode/write path; Puya
  lowers the same source to box field extraction/array helpers and in-place updates.
- `storage_global_map_account_struct`: Rust `Data` fixed struct is decoded and re-encoded
  for every get/set/return; Puya emits raw `app_global_get_ex`/`app_global_put`/`concat`.
- `arc4_types_mutation`: Rust keeps custom `dyn_body_set_74` (53 ops),
  `dyn_array_concat_17` (39 ops), `dyn_body_pop_82` (25 ops), and inlines bool array
  logic into a 383-op method block; Puya uses shared `dynamic_array_*` helpers and folds
  more constant array expressions.

**Fix direction:** Bridge Rust SDK operations to high-level Puya IR nodes in a later
phase (Phase 4). This is the highest-leverage change and also lets Puya's selector choose
the best `_puya_lib` routine per encoding.

---

### C2. Eager typed decode → re-encode at ABI/storage boundaries

**Observed:** The Rust SDK represents ARC-4 values as native Rust fields (e.g.
`UserStruct { name: String, id: UInt64, ... }`), so every boundary eagerly decodes and
re-encodes:
- `GlobalState<T>::value()/get()`/`StateBox<T>::get()` decode into `T`; later
  `.set()`/ABI return/log encodes `T` again.
- `#[arc4_struct]` generates `arc4_encode` / `arc4_decode` that walk fields individually,
  concatenating head/tail at runtime.
- Arguments are decoded into native fields at router entry even when they are immediately
  stored again unchanged.

**Evidence:**
- `mutable_call_me`, `log_it`: Rust is **259 ops** across blocks versus Puya's **27 ops**
  (`5 × app_global_get_ex; assert; log`). Rust decodes each fixed/nested/dynamic/fixed
  array/native array state value and re-encodes it just to log it.
- `mutable_call_me`, `dynamic_struct_arg`: Rust `main_block@227` has 95 ops and
  `main_block@131` 56 ops for decode/validate/re-encode; Puya `dynamic_struct_arg_route`
  validates the raw argument and stores the original bytes (`app_global_put`), 58 ops.
- `examples_struct_in_box`: Rust `read_from_box` decodes `UserStruct` (including per-field
  checks) and `get_user` re-encodes it before returning; Puya emits `box_get; assert;
  concat; log` (raw bytes). `add_user` likewise decodes and re-encodes the ABI input;
  Puya validates raw tuple bytes and `box_put`s them directly.
- `storage_global_map_account_struct`: Rust `get` decodes `Data` and re-encodes it; Puya
  returns raw stored bytes. `set` validates `Data` outer length and then rechecks the
  `Bytes4` field and reconstitutes `extract 0 8` + `extract 8 4` before storing; Puya
  stores the raw ABI bytes.
- `arc_56` and `lsig_args_complex`: Rust decodes tuple/struct args and re-encodes them for
  echoes/comparisons; Puya keeps original slices/shapes where possible.

**Fix direction:**
- Short term: introduce SDK/backend "raw-backed value" fast paths for pass-through
  storage/ABI values (especially logging, getters, setters, and unchanged field returns)
  or detect `encode(decode(x))` in a lightweight IR pass.
- Long term: emit `BytesEncode`/`DecodeBytes` high-level nodes so Puya's
  `EncodeDecodePairElimination` and constant/aggregate passes remove these round-trips.

---

### C3. Redundant ARC-4 validation (per-field and subsumed bounds checks)

**Observed:** The generic decode machinery re-validates conditions already established by
an enclosing check or by AVM op trap behavior.

- `Arc4Codec::arc4_decode_at` default (`crates/avm-sdk/src/arc4.rs:65`) extracts exactly
  `Self::FIXED_LEN` bytes and then calls `Self::arc4_decode`, which re-asserts
  `len == FIXED_LEN`. For fixed types (`UInt<BITS>`, `UFixed`, `FixedBytes<N>`, `Address`,
  `Arc4UInt128`, fixed arrays/tuples/structs) this is tautological.
- `#[arc4_struct]` decode/validate expansions (`crates/avm-macros/src/contract.rs:529–610`)
  call strict `arc4_decode_at` for fixed fields after already asserting the parent’s
  exact/at-least head length. It also emits `assert(start <= total_len)` and
  `assert(e >= start && e <= total_len)`; the subsequent `substring3` already traps on
  `start > end` / `end > total_len`.
- The tuple `Arc4Codec` macro in `crates/avm-sdk/src/arc4.rs:2148–2156`, `2223–2231`
  emits the same redundant dynamic-tail bounds checks.
- Container accessors (`Array::get`, `FixedArray::get`, dynamic array `get`) call strict
  `arc4_decode`/`arc4_decode_at` on slices that are already bounds-checked and exact-sized
  by `extract`/`substring3`, re-asserting element lengths each access.

**Evidence (TEAL):**
- `lsig_args_complex`: `SimpleStruct` total length `16` is checked, then Rust checks
  `extract 0 8; dup; len; 8 ==; assert` and the same for field 2. Puya checks only total
  `16`.
- `arc_56`: `FixedArray<UInt64, 2>` outer length `16` is checked, then each `UInt64`
  field is separately checked `len == 8`.
- `storage_global_map_account_struct`: `Data` outer length `12` is checked, then the
  `Bytes4` field rechecks `len == 4`.
- Across the 108 larger contracts: **908 excess `assert` ops**, **287 excess `>=`**,
  **241 `len == N; assert` guards**, plus supporting `extract_uint16`/comparison setup.
  Some are legitimate outer checks, but a large fraction are duplicate nested checks.

**Fix direction:**
- Override `arc4_decode_at`/`arc4_decode_at_unchecked` for fixed-length value types whose
  only strict check is length, using exact extraction + `arc4_decode_unchecked`.
- In `#[arc4_struct]` and tuple macros, decode fixed fields with width exactly known from
  the validated head using the unchecked accessor; keep strict checks only where they
  validate value-level constraints (e.g. canonical bool bytes) or nested dynamic shapes.
- Remove dynamic-tail `<= total_len`/`>= start` asserts and rely on documented
  `substring3` trapping behavior, retaining the meaningful `start == expected_tail`
  contiguity check and final exact length checks.
- Container accessors should use unchecked element decode after `extract`/bounds check
  (storage/ABI-owned containers are already validated at boundary).

**Guardrails:** Preserve ABI rejection semantics; add negative tests for malformed ARC-4
inputs (OOB tails, non-monotonic tails, truncated fixed fields, extra trailing bytes).

---

### C4. Narrow-integer truncation masks from typed Rust casts

**Observed:** AVM values are 64-bit, but Rust MIR has real `u8`/`u16`/`u32` types and
inserts truncating casts. `lower.rs:3187–3220` faithfully lowers `CastKind::IntToInt` to
`& 0xff` / `& 0xffff` / `& 0xffff_ffff`.

The dominant source is the SDK intrinsic signatures:

```rust
// crates/avm-sdk/src/intrinsics.rs
pub fn bytes_getbyte(...) -> u64
pub fn bytes_extract_u16(...) -> u64
pub fn bytes_extract_u32(...) -> u64

// crates/avm-sdk/src/types.rs
intrinsics::bytes_getbyte(self, idx) as u8        // -> & 0xff
intrinsics::bytes_extract_u16(self, offset) as u16 // -> & 0xffff
intrinsics::bytes_extract_u32(self, offset) as u32 // -> & 0xffff_ffff
```

Every ARC-4 head/length/element read therefore emits `intc // 65535; &`.

**Evidence:**
- Positive-delta contracts contain **≈633 `& 65535`**, **55 `& 255`**, and
  **6 `& 0xffffffff`** mask sequences (693 mask lines across 68 contracts).
- Examples: `tuples_nested` (51 `&` excess), `large_box_nested_item` (50), `arc4` structs,
  `storage_state_mutations` (28), `arc4_dynamic_arrays` (46), `arc4_types_mutation` (37),
  `lsig_args_complex` (21).
- Around 2–3 bytes per mask sequence (constant pool entry + `&`), or **≈1.3–1.8 KB** total
  recoverable across positive contracts alone.

**Fix direction:**
- Change internal intrinsic return types to `u8`/`u16`/`u32` and remove casts in
  `types.rs` (the backend result type for a scalar `u8/u16/u32` MIR destination is still
  an AVM `uint64` slot; no mask is needed because the producing AVM op is known bounded).
- Add a sound backend range analysis/peephole:
  - `And(ExtractUint16(_), 0xffff) → ExtractUint16(_)`
  - `And(Getbyte(_), 0xff) → Getbyte(_)`
  - `And(ExtractUint32(_), 0xffffffff) → ExtractUint32(_)`
  - Drop narrowing masks when the source operand is already a value with known upper
    bound (`len`, `bitlen`, `getbit`, `#`-byte constants, etc.).
- Also avoid narrowing after widening casts in MIR (`u8 as u64` does not need a mask, while
  the backend correctly emits none; ensure upstream casts don't insert redundant
  truncation pairs).

---

### C5. Runtime materialization of compile-time constants

**Observed:** Rust `rustc` cannot evaluate `#[avm_macros::intrinsic]` bodies (they are
`unreachable!()`), and the Rust backend runs no MIR-level constant interpreter for bytes
intrinsics. Constant ARC-4/array/string expressions therefore remain runtime bytecode,
whereas Puya folds them before/with the shared optimizer.

**Evidence:**
- `awst_native_array` (469 B / 246 ops vs Puya 93 B / 25 ops): `buildArray` is lowered as
  four `static_array_push` calls; Puya emits the fully encoded constant
  `pushbytes 0x151f7c7500040000...`. `doThings` constructs/concatenates constant arrays at
  runtime instead of using folded literals.
- `arc4_encode_decode`: Rust leaves a residual constant equality/branch sequence
  (`pushint 1; dup; ==; bz ...`), Puya emits `pushint 1; return`.
- `arc4_types_mutation`: intermediate constant array concats/pushes remain runtime helper
  calls and byte ops; Puya folds many to `pushbytes` literals.
- `arc4_types_tuples`: Rust emits runtime `setbyte`/comparison; Puya folds to
  `pushint 1; return`.
- `basics_literals`: constant substring/equality checks remain branches in Rust; Puya
  folds the final assertions.
- `primitives_stubs_biguint`: Rust keeps `compare_biguints` subroutine with runtime `b<`,
  `b<=`, etc., while Puya folds the constant comparisons and removes assertions/calls.

**Fix direction:**
- Extend the existing sound constant evaluator in `gap.rs` (`ConstEvaluator`,
  currently used by `fold_crypto_intrinsics`) with pure AVM byte/integer operations:
  `extract`/`extract3`/`substring3`/`extract_uint*`/`getbyte`/`getbit`/`setbyte`/`setbit`/
  `replace2/3`/`itob`/`btoi`/`concat`/`bzero`/`len`, with existing caps and trap-safety
  rules (never fold trapping OOB/overflow/oversized ops; cap literal concat at 4096 B;
  never expand symbolic origins).
- Route constant folding through high-level aggregate nodes (Phase 4) so array/encode
  patterns are folded using Puya's canonical semantics instead of reimplementing all of
  ARC-4 in the gap pass.
- Keep zero-key literals untouched (keys are still validated as literals), per existing
  `rewrite_zero_constants_to_bzero` rule.

---

### C6. Inlining and subroutine-sharing mismatch

**Observed:**
- `cargo-avm` adds `-Z inline-mir=yes` for release builds
  (`crates/cargo-avm/src/main.rs:270–276`) to ensure thin `#[inline(always)]` wrappers
  inline before lowering (needed for constant-index folding such as `txna`). But rustc's
  MIR inliner also uses its default heuristics (`inline-mir-threshold=50`,
  `inline-mir-hint-threshold=100`) and inlines unannotated helpers.
- Worse, large SDK methods marked `#[inline(always)]` (e.g. array/box accessors and
  container append/pop) expand substantial logic at each callsite, whereas Puya uses
  compact shared subroutines.
- Non-generic Rust SDK helpers (`bool_array_push/pop`, `dyn_body_*`, etc.) are not marked
  `#[inline(never)]`, so rustc sometimes inlines them and sometimes not, producing
  inconsistent sharing.

**Evidence:**
- `arrays_static_size`: Rust contains only one helper subroutine (`more_51`), while Puya
  keeps `xtra` and `more`; Rust inlined `xtra` at all 3 callsites (each builds a full
  `Xtra` with `UInt512`, etc.), contributing to the +588 B delta.
- `arc4_types_mutation`: Rust helper `bool_array_concat_13` is shared, but bool
  push/pop/set paths are inlined into the 383-op method block; Puya calls shared
  `dynamic_array_pop_bit`/`dynamic_array_concat_bits`.
- `arrays_immutable`: Rust has 14 helper subroutines vs Puya 9, with separate
  `dyn_array_concat`, `static_array_validate`, `dyn_body_validate_elem`,
  `static_array_push`, `dyn_array_push`, `dyn_array_get`, `dyn_array_pop`,
  `static_array_pop` variants.
- `large_box_nested_item` / `examples_box_storage`: `BoxView`/`BoxExt` field chains are
  `#[inline(always)]` and recompute keys/offsets/hook updates at each nested level.

**Fix direction:**
- Tune rustc MIR inlining so `#[inline(always)]`/`#[inline]` wrappers still inline, while
  unannotated functions are left as MIR calls for Puya's size-based inliner:
  e.g. lower `-Z inline-mir-threshold` (and/or `inline-mir-forwarder-threshold`) while
  keeping a high `-Z inline-mir-hint-threshold`; verify constant `txna`/index folding
  still works.
- Mark deliberate shared SDK helpers `#[inline(never)]` (or a dedicated internal
  attribute) so they are emitted once and shared; avoid `#[inline(always)]` on large
  container mutations, leaving Puya to inline or share.
- Add shared non-generic helpers for repeated box-field/offset/key computations where
  appropriate.
- Verify that rustc stripping `#[inline]` attributes still leaves `inline_hint` accurate
  for Puya IR (`inline = Some(true/false)` only for explicit attributes).

---

### C7. Branches instead of `select`; phi/live-range stack shuffles

**Observed:**
- Rust MIR lowers `if` expressions and short-circuit-like value selection to
  `SwitchInt` diamonds with phi merges. Puya AWST lowers pure value conditionals to
  `select`, avoiding blocks and branch ops.
- More live SSA values across branches and larger expression trees force the stack
  scheduler to emit `dup/dig/swap/cover/uncover/bury`.

**Evidence:**
- `basics_log` (145 B vs 115 B): Rust emits branch blocks for conditional byte values;
  Puya emits `bytec_0; bytec_1; txn NumAppArgs; select`. Rust also lowers `log_many!`
  concatenation with `if` branches repeated.
- `storage_global_map_account_struct`: Rust `get_with_default` and `maybe` build branch
  diamonds with phis/default `bzero` blocks; Puya emits `select` in `get_with_default`.
- `cf_loop_else` (+54 B): Rust lowers `while`/`for`-`else` semantics with extra flag
  variables, loop-header branches, and `bury` updates; Puya's `O2` collapses the loop
  structure more aggressively.
- Aggregate excess shuffles across positive contracts: `dup` +1,111, `dig` +600,
  `swap` +574, `cover` +389, `uncover` +409, `bury` +314.

**Fix direction:**
- In MIR lowering or a gap/prepass, recognize simple side-effect-free diamonds where each
  arm computes one value and a merge phi selects between them; lower to branchless
  `select` when both arms are already evaluated or cheap/pure. Be careful: AVM `select`
  evaluates both arms eagerly, so do not duplicate trapping/side-effecting arm code.
- For `Option`/`get_or`/default patterns and `log_many!` macro conditionals, generate
  branchless `select` where valid (or reduce macro expansion duplication).
- Reduce unnecessary live values across blocks/aggregate construction (e.g. source-order
  concat chains, avoid intermediate `Bytes::empty()` overwrite patterns, use high-level
  array ops from C1).

---

### C8. Generic array/box helper implementations, box-view offsets, and copy-in/copy-out

**Observed:**
- Rust SDK array helpers are reimplemented in Rust MIR (`dyn_body_get/set/push/pop/concat`,
  `static_array_*`, `bool_array_*`) and are generic/looped; Puya's `_puya_lib` has
  specialized shared implementations selected by encoding and reused across contracts.
- Box field chains via `BoxView` (`field_*`, `at`, `at_dyn`) inline offset arithmetic and
  hook updates at every nested access; whole-value `box_.get()`/`set()` patterns are not
  converted to in-place field/array box ops because no `BoxRead`/`BoxWrite` high-level IR
  reaches Puya's `ReplaceAggregateBoxOps`.
- `&mut T` parameters lower through copy-in/copy-out (extra hidden return slots); large
  struct/tuple callees produce extra shuffles at callsites.

**Evidence:**
- `arc4_dynamic_arrays`: Rust `main_block@16` (~232 ops) inlines nested strict decode and
  uses `dyn_array_set_37`/`dyn_array_pop_41`; Puya uses shared
  `dynamic_array_read/replace/pop/concat` helpers.
- `large_box_nested_item`: Rust helpers `box_dynamic_array_concat_fixed_49`,
  `box_update_offset_inc_82`, `dyn_body_set_91`, `dyn_body_push_80` plus full dynamic
  struct decode/encode; Puya emits compact helper calls and field-level box ops.
- `reg_leftover_branch`: Rust `calculate` calls `static_array_validate_9` and rechecks
  `extract3; len == 8; assert` on every dynamic element access; Puya validates outer
  array shape once and uses index-access extraction.
- `large_box_nested_item`, `examples_box_storage`, `mutable_call_me`: large nested
  dynamic structs trigger `arc4_decode_unchecked` strict decode for storage reads
  (`arc4_struct` macro delegates dynamic unchecked decode to strict `arc4_decode`).

**Fix direction:**
- Prefer high-level array/box IR nodes (C1) so Puya selects the canonical helper variant
  and shares/folds it.
- Split strict validation from structural decoding: allow a trusted storage/ABI-validated
  decode path for dynamic structs/arrays, or make the high-level `DecodeBytes` node
  carry validation mode so strict ABI checks and unchecked storage reads can share code
  without revalidating every nested field.
- Cache box key/offset calculations in `BoxView` chains or emit direct `BoxRead`/`BoxWrite`
  nodes; avoid `box_del; box_put` for fixed-length resizes where Puya's box passes can
  use `box_replace`/`box_splice`/`box_resize` (preserve >4 KB resize-before/after splice
  semantics).
- Review copy-in/copy-out expansion for large mutable aggregates (only copy back mutated
  slots; reduce hidden return arity where possible).

---

### C9. Startup/router/boilerplate overhead (minor)

Small contracts show fixed frontend differences (e.g. `examples_hello_world_arc4` +2 B,
`avm_types_in_abi` +76 B, `arc4_types_address` +2 B): route dispatch framing, extra
`txn OnCompletion`/`ApplicationID` assertions, constant `bzero`/`to_bool` sequences, and
small-helper differences. This is low priority relative to C1–C8, but check it when
optimizing tiny contracts with high percentages.

---

## 4. Representative Contract Diagnoses

| Contract | Dominant mechanism seen in TEAL/MIR | Categories |
|---|---|---|
| `large_box_nested_item` | Whole-box `get()`/`set()` on nested dynamic struct; strict decode + re-encode; custom `box_dynamic_array_*`/`dyn_body_*` helpers; masks/asserts | C1, C2, C3, C4, C8 |
| `tuples_nested` | ARC-4 macro nested tuple decode/encode; per-field `len ==` checks; `extract_uint16; & 0xffff`; tail-bound asserts; stack shuffles | C2, C3, C4, C7 |
| `mutable_call_me` | `log_it` decodes/re-encodes 5 state values (259 ops vs 27); `dynamic_struct_arg` decodes/re-encodes instead of raw store; fixed/native array decode paths | C1, C2, C3, C4 |
| `arrays_immutable` | 14 generic helper subs vs 9; repeated validation/masks; `xtra`-style inlining; array encode/decode on constants | C1, C3, C4, C6, C8 |
| `arc4_dynamic_arrays` | Inline strict nested dynamic decode in methods; custom `dyn_array_*` helpers; masks/tail asserts; high-level `ArrayConcat/ExtractValue` absent | C1, C3, C4, C8 |
| `arrays_static_size` | `xtra` inlined at 3 callsites (rustc MIR inline), per-field/array checks, masks; custom array helper variants | C3, C4, C6, C8 |
| `lsig_args_complex` | Typed arg decoding rechecks fixed field lengths (`SimpleStruct` 16 B then two `len == 8`); masks; explicit round-trip checks in fixture | C2, C3, C4 |
| `awst_native_array` | Constant `buildArray` built via runtime pushes; `doThings` constructs/comparisons at runtime; helper call overhead | C1, C5, C6 |
| `arc4_types_mutation` | Runtime constant array ops; bool push/pop inlined; custom helper sizes; masks/asserts | C1, C4, C5, C6, C8 |
| `storage_global_map_account_struct` | Fixed `Data` decode→re-encode for get/set/return; duplicate `Bytes4` field length check; branchy default selection | C1, C2, C3, C7 |
| `reg_leftover_branch` | Per-access element revalidation and masks in `calculate`; custom array decode/access | C1, C3, C4, C8 |
| `examples_struct_in_box` | Full dynamic `UserStruct` decode/re-encode on box read/write; Puya keeps raw bytes | C1, C2, C3, C4 |
| `reg_numeric_encode_round_trips` | `Arc4UInt::from_biguint` bitlen/branch slice path; decode/encode round-trip not simplified; masks | C2, C4, C5 |

---

## 5. Phased Optimization Plan

### 5.1 Parallelism, Dependency Graph & Sequencing

Phase numbers describe the recommended landing order for measurement, **not** a strict
serial dependency chain. Several workstreams are independent and can be developed in
parallel:

```text
Phase 0 (diagnostics + baseline fixtures)  [no deps; do first or in parallel with design]
  │
  ├─ Track A: Phase 1.1  (C4 masks: SDK intrinsic types + cast folding)
  ├─ Track B: Phase 1.2  (C3 redundant ARC-4 validation + trait decode_at overrides)
  ├─ Track C: Phase 2    (C6 inlining policy + shared helper hygiene)
  ├─ Track D: Phase 3.1  (C5 sound constant folding in gap/ConstEvaluator)
  └─ Track E: Phase 3.2  (C7 simple diamonds → select)
          │
          └─ Phase 4.1 (bridge intrinsics + type-derived Puya IR encoding metadata)
                ├─ Phase 4.2 (encode/decode round-trip elimination; needs 4.1)
                ├─ Phase 4.3 (box/array read-write fusion; needs 4.1)
                └─ Phase 4.4 (strict/unchecked decode modes; needs 4.1 + 1.2 design)
                         │
                         └─ Phase 5 (residual audit after all tracks merge)
```

| Work item | Hard dependencies | Can proceed in parallel with | Notes |
|---|---|---|---|
| Phase 0 | None | All design/prototyping and fixture work | Diagnostic script + snapshot tests should exist before merging optimizations; baseline can be generated once and reused. |
| Phase 1.1 (C4 masks) | Phase 0 | 1.2, 2, 3.1, 3.2 | Touches `avm-sdk/src/{intrinsics,types}.rs`, `rustc_codegen_avm/src/puya_backend/{lower,gap}.rs`. Coordinate with 3.1 if cast/mask folding lives in `gap.rs`. |
| Phase 1.2 (C3 validation) | Phase 0 | 1.1, 2, 3.1, 3.2 | Touches `avm-sdk/src/{arc4,arrays}.rs`, `avm-macros/src/contract.rs`; design of unchecked fixed-field decode also feeds Phase 4.4. |
| Phase 2 (C6 inlining/helpers) | Phase 0 | 1.1, 1.2, 3.1, 3.2 | Touches `cargo-avm/src/main.rs` and SDK `#[inline]` attributes; overlaps SDK files with 1.2, so ideally branch from a shared SDK cleanup or merge small changes sequentially. |
| Phase 3.1 (C5 constant folding) | Phase 0 | 1.1, 1.2, 2, 3.2 | Mainly `puya_backend/gap.rs`; split from 1.1's cast folding into distinct passes if developed concurrently. |
| Phase 3.2 (C7 select) | Phase 0 | 1.1, 1.2, 2, 3.1 | Mainly MIR→IR lowering (`lower.rs`) or a gap prepass; independent of SDK changes. |
| Phase 4.1 (bridge IR/metadata) | Design can start immediately; landing should follow 1.2's decode-mode interface and 2's inlining decision | Prototype alongside 1–3 | **Hard prerequisite** for 4.2/4.3/4.4: defines the SDK internal bridge intrinsics, Rust-type→`Encoding`/`IrType` metadata derivation, and high-level `IrNodeKind` emission. |
| Phase 4.2 (encode/decode elimination) | 4.1; benefits from 1.2 + 2 | 4.3, 4.4 (after 4.1) | First high-level-node payoff; targets `mutable_call_me`, `examples_struct_in_box`, `storage_global_map_*`. |
| Phase 4.3 (box/array fusion) | 4.1; coordinate with 2's helper-sharing decisions | 4.2, 4.4 (after 4.1) | Activates Puya `ReplaceAggregateBoxOps`; needs >4 KB box and onchain tests. May touch same lowering/intrinsic registry as 4.2, so land registry/dispatch first. |
| Phase 4.4 (strict/unchecked decode modes) | 4.1 + 1.2's validation split design | 4.2, 4.3 (after 4.1) | Needed so dynamic storage decode can share structure without revalidating every nested field. |
| Phase 5 (residual audit) | All landed phases | — | Re-baseline `BENCHMARKS.md` after each merged track, then audit remaining top-20 deltas. |

**Critical path:** `Phase 0 → Phase 4.1 → {Phase 4.2, 4.3, 4.4} → Phase 5`.
Phases 1, 2, and 3 are independent parallel tracks that can land in any order and provide
the early byte reductions while Phase 4 is being designed. Phase 4.1 should not wait for
all of Phases 1–3 to finish, but its metadata/intrinsic interface should be reviewed with
the 1.2 validation design and the 2 inlining policy so bridge intrinsics are recognized
regardless of whether SDK wrappers inline or become subroutines.

**Merge/conflict notes:** several tracks touch the same files (`avm-sdk/src/arc4.rs`,
`arrays.rs`, `storage.rs`, `rustc_codegen_avm/src/puya_backend/lower.rs`, `gap.rs`) and
shared artifacts (snapshots, `BENCHMARKS.md`). Develop on separate small branches/PRs,
freeze shared interfaces (e.g. 4.1 intrinsic registry and encoding metadata types) before
parallel 4.2/4.3/4.4 work, and regenerate/compare `BENCHMARKS.md` after merges rather than
concurrently.

### Phase 0 — Instrumentation & Guardrails (no behavior change)

**Depends on:** none. **Parallelizable with:** all other phases (diagnostics/fixture work).

**Goal:** Make per-category progress measurable and prevent regressions.

- Add/extend a diagnostic script (e.g. `tests/puya_parity/analyze_size.py` or extend
  `compare.py` output) reporting per-contract:
  - `rust - puya` byte/op delta,
  - excess opcode counts,
  - occurrences of `& 65535`/`& 255`, per-field `extract ...; len == ...; assert`
    patterns, `assert`-heavy blocks, helper subroutine counts, and inlining call counts.
- Add focused snapshot/unit fixtures for the patterns targeted below (can reuse existing
  TEAL snapshot infrastructure) and assert:
  - no runtime `& 65535` after `extract_uint16`,
  - no per-field `len == N; assert` after a validated fixed outer header,
  - `mutable_call_me` `log_it` does not re-encode unchanged state bytes,
  - `large_box_nested_item`/`storage_global_map_account_struct` use raw/field-level box
    ops rather than whole-value re-encode where semantically safe.
- Record baseline metrics in this document/PR description: 108 larger contracts,
  12,961 B excess, opcode profile above.

**Acceptance:** diagnostic runs offline against existing artifacts; no diff in generated
TEAL.

---

### Phase 1 — Mechanical ARC-4 / Cast / Validation Cleanup (C3, C4)

**Depends on:** Phase 0 baseline/guardrails. **Parallelizable:** 1.1 (C4 masks) and 1.2
(C3 validation) are independent of each other and of Phases 2/3; 1.3 follows 1.1/1.2.

**Expected impact:** ≈1.5–2.5 KB across positive contracts; improves nearly every
ARC-4/tuple/array/storage/logicsig contract.

#### 1.1 Remove redundant narrow-integer masks (C4)

- Change internal intrinsic return types in `crates/avm-sdk/src/intrinsics.rs`:
  - `bytes_getbyte -> u8`
  - `bytes_extract_u16 -> u16`
  - `bytes_extract_u32 -> u32`
- Update `crates/avm-sdk/src/types.rs` wrappers to return the intrinsic result directly
  (remove `as u8/u16/u32` casts).
- Add backend cast/mask simplification in `lower.rs` or a gap prepass for known-bounded
  producers (`ExtractUint16`/`ExtractUint32`/`Getbyte`/`Len`/`Bitlen`/`Getbit`/masked
  constants) and fold `And(x, mask)` when `x` already fits.
- Keep layout/result types consistent: scalar `u8/u16/u32` MIR destinations still map to
  AVM `uint64` slots; no runtime narrowing is required for bounded AVM outputs.

**Tests:** verify `extract_u16` call sites no longer emit `& 65535`; test casts from
arbitrary `u64 as u16` still mask correctly; ensure `get_byte`/`set_byte` tests pass.

#### 1.2 Remove redundant per-field and subsumed validation (C3)

- Override `Arc4Codec::arc4_decode_at` / `arc4_decode_at_unchecked` for fixed-length
  scalar-ish types (`UInt<BITS>`, `UFixed`, `FixedBytes<N>`, `Address`, `Arc4UInt128`,
  `u8/u16/u32/u64`, `AppId`, `AssetId`, etc.) to extract exactly `FIXED_LEN` and decode
  unchecked (their strict check is only the length check).
- In `#[arc4_struct]` generated code (`crates/avm-macros/src/contract.rs`):
  - In strict decode/validate, fixed fields use `arc4_decode_at_unchecked` after the
    parent head/total length check (both static and dynamic structs).
  - Dynamic tail decode/validate drops `assert(start <= total_len)` and
    `assert(e >= start && e <= total_len)`; rely on `substring3` trapping, keep
    `assert(start == expected_tail)` and final exact length checks.
- Apply the same rule in the tuple macro (`crates/avm-sdk/src/arc4.rs:2148–2156`,
  `2223–2231`) for `arc4_decode`/`arc4_validate`.
- Update container accessors (`Array`, `FixedArray`, `ImmutableArray`,
  `ReferenceArray`, etc.) to use unchecked element decode when the slice is already
  exact-sized/bounds-checked.

**Tests:** add negative tests for malformed ABI inputs (truncated struct, OOB/non-monotonic
dynamic tail, extra bytes) to prove rejection behavior is unchanged; check
`arc4_validation` contract parity; inspect `lsig_args_complex`, `arc_56`,
`storage_global_map_account_struct` snapshots.

#### 1.3 Small helper cleanup

- Audit `#[arc4_struct]` generated `arc4_validate`/`arc4_encode` for tautological
  assertions and constant conditions (`if __has_bool_byte` etc.) that can fold once
  masks/checks are removed.
- In `arc4::UInt::from_biguint`/numeric conversion paths, prefer byte-length checks and
  avoid variable `bitlen` branch/slice code where a bounded slice suffices (revisit
  `reg_numeric_encode_round_trips` after C1/C2 too).

---

### Phase 2 — Inlining Policy & Shared Helper Hygiene (C6, part of C8)

**Depends on:** Phase 0; coordinate SDK file edits with Phase 1.2. **Parallelizable with:**
Phase 1 and Phase 3 (separate `cargo-avm` flag + SDK attribute changes). Final policy
should be settled before Phase 4 bridge placement/measurement.

**Expected impact:** ≈0.8–1.5 KB, mostly `arrays_static_size`, `arrays_immutable`,
`arc4_types_mutation`, storage/box helper contracts.

- Tune `cargo-avm` release `RUSTFLAGS`:
  - Keep `-Z inline-mir=yes` (needed for `#[inline(always)]` wrappers and constant-index
    intrinsic folding), but lower `-Z inline-mir-threshold` (e.g. 0–10) and
    `inline-mir-forwarder-threshold` so unannotated ordinary functions stay as calls.
  - Keep/adjust `-Z inline-mir-hint-threshold` high enough that SDK `#[inline(always)]`
    wrappers still inline (verify `txna ApplicationArgs K` remains immediate, not `txnas`).
  - Add a targeted test for `arrays_static_size`-style helper (`xtra`) remaining a
    subroutines/no duplicated definition, and for `txna` constant-index wrappers.
- Mark deliberate non-generic shared SDK helpers `#[inline(never)]`:
  - array helpers (`bool_array_*`, `dyn_body_*`, `static_array_*`, `dyn_array_*`),
  - box helpers (`box_dynamic_array_*`, `box_update_offset_*`, `box_extract_clamped`),
  - any other helper that should be one shared subroutine.
  Note: `inline_hint` will emit `inline=Some(false)`; confirm this matches desired
  sharing (no forced Puya inlining) and does not regress contracts where Puya's heuristic
  would have shared/inlined better.
- Audit `#[inline(always)]` on large container/box methods (`Array::get/set/push/pop/extend`,
  `BoxView::at/at_dyn/append/pop`, `Packable`/`Arc4Codec` methods): keep tiny accessors
  inlineable, but route multi-block logic through non-generic shared helpers.
- Add shared helpers for repeated `BoxView`/`BoxExt` offset/hook calculations; check
  whether `#[inline(never)]` on field hook methods reduces nested-chain bloat in
  `large_box_nested_item`/`examples_box_storage`.

**Acceptance:** no increase in any contract with negative delta; `arrays_static_size`
delta reduced materially; no `txnas` regressions for immediate arg ops.

---

### Phase 3 — Constant Folding & Branch/Select Cleanup (C5, C7)

**Depends on:** Phase 0. **Parallelizable with:** Phases 1–2; 3.1 (constant folding) and
3.2 (select lowering) are independent of each other. If 1.1 places cast/mask folding in
`gap.rs`, coordinate merge order with 3.1.

**Expected impact:** ≈1–2 KB, especially `awst_native_array`, `arc4_types_mutation`,
`arc4_encode_decode`, `arc4_types_tuples`, `basics_literals`, `primitives_stubs_biguint`,
and small `if`/`get_or` contracts.

#### 3.1 Sound byte/intrinsic constant folding (C5)

- Extend `gap.rs`'s `ConstEvaluator` and `fold_crypto_intrinsics` (or add a new
  `fold_constant_avm_ops` gap prepass, wired before `ssa.opt`) with pure, non-trapping
  cases:
  - `Extract`/`Extract3`/`Substring3` when constant bounds are in range and len rules
    respect the `extract S 0` special case; `ExtractUint16/32/64` when sufficient bytes;
  - `Getbyte`/`Setbyte`/`Getbit`/`Setbit` within bounds; `Replace2/3` within bounds;
  - `Itob`/`Btoi`; `Concat`/`Bzero`/`Len`; `Eq`/`Neq` on constant bytes and numeric
    comparisons when both operands are constant;
  - equality-chain/mask simplifications (`x & 0xffff` when `x` known bounded).
- Respect existing guardrails:
  - never fold trapping ops (OOB index, overflow, div/mod by zero, shift > 63,
    >64-byte BigUint arithmetic/bitwise);
  - never expand symbolic origins or oversized literals; cap constant concat at 4096 B;
  - skip state/box key positions and key-defining registers so constant-key validation
    still sees literals;
  - only use unique definition sites for registers (same rule as
    `collect_unique_defs`).
- Prefer folding through high-level aggregate nodes once Phase 4 lands; avoid
  reimplementing ARC-4 encoding in `gap.rs` where Puya's encode/decode lowering already
  knows constants.

#### 3.2 Simple diamonds → `select` (C7)

- In MIR lowering (or a gap prepass over Puya IR), detect side-effect-free CFG diamonds
  where each arm produces one value and merge via phi; rewrite to `select` only when both
  arm values are pure/already materialized (respect AVM eager evaluation: never duplicate
  trapping ops or side effects).
- Target common patterns:
  - conditional `Bytes`/`String`/`u64` expressions (`basics_log`),
  - `get_or`/`maybe` defaults and Option/Result defaults that currently create `bzero`
    blocks (`storage_global_map_account_struct`),
  - macro-generated `if` arms in `log_many!` (also audit macro expansion for duplicate
    concatenation/condition evaluation).
- Review `cf_loop_else`-style loop `else` lowering: reduce auxiliary flag/phi variables
  and redundant loop-header branches where the CFG can be simplified. Avoid changing
  observable trapping/order semantics.
- Use existing `prune_constant_branches`/`fold_eq_chains_to_match`; extend only for
  general boolean constant conditions if validated by existing tests.

**Tests:** unit tests in `gap.rs`/lowering for each fold type and safety exclusion;
snapshot checks for `basics_log`, `arc4_encode_decode`, `awst_native_array`;
run `tests/puya_parity` suite + `algod` verification.

---

### Phase 4 — High-Level Puya IR Bridge & Aggregate/Box Optimizations (C1, C2, C8)

**Depends on:** 4.1 is the prerequisite for 4.2/4.3/4.4; 4.4 also depends on 1.2's
validation split design, and 4.3 should align with Phase 2 helper decisions. **Parallelizable:**
4.1 design/prototyping can start alongside Phases 1–3; after 4.1 lands, 4.2/4.3/4.4 can
proceed in parallel once their shared intrinsic registry/encoding metadata interface is
frozen.

**Expected impact:** largest gain, ≈4–7 KB; specifically targets `mutable_call_me`,
`large_box_nested_item`, `tuples_nested`, `storage_*`, `examples_struct_in_box`,
`reg_box_read_forwarding`, `arc4_dynamic_arrays`, `storage_global_map_*`,
`mutable_call_*`, and more.

This phase restores the missing frontend-to-Puya-IR contract that Puya `O2` is designed
around.

#### 4.1 Introduce bridge intrinsics / type-driven lowering

- Add internal SDK intrinsics (kept out of public API) for high-level operations, or
  teach the backend to recognize existing SDK trait entry points before/at MIR inline
  time:
  - `arc4 encode/decode` → `IrNodeKind::BytesEncode` / `DecodeBytes` with Rust-type-derived
    `Encoding`/`IrType`; strict vs unchecked maps to validation flags/error messages.
  - `Array`/`DynamicArray`/`FixedArray`/`ImmutableArray`/`ReferenceArray` ops →
    `ArrayLength`/`ArrayConcat`/`ArrayPop`/`ExtractValue`/`ReplaceValue` with proper
    `Encoding` metadata (fixed/dynamic/bit-packed/byte-length-head).
  - `StateBox`/`BoxView`/`BoxRef`/`BoxMap` read/write → `BoxRead`/`BoxWrite` (with
    `value_type`, `exists_assertion_message`, `declared_num_bytes`, `delete_first`).
  - Keep raw intrinsic fallbacks for cases where type metadata cannot be derived.
- Derive encoding metadata from existing Rust layout/ARC-4 const metadata
  (`Arc4Codec::IS_DYNAMIC`, `FIXED_LEN`, `IS_BOOL`, `#[arc4_struct]` layout consts,
  `compute_arc4_head_layout`, etc.) during lowering; add unit tests asserting exact
  `Encoding`/`IrType` emitted for tuples, structs, arrays, bool-packed arrays, dynamic
  bytes/strings, `UInt<BITS>`, and nested structs.
- Ensure pipeline ordering is preserved: high-level nodes must exist during `ssa.opt`
  (`optimize_program_ir("ssa.opt")`), then `lower_aggregate_nodes_with_context`,
  then `ssa.array.opt` (per `pipeline.rs:377–392`). Do not lower them in gap prepasses
  prematurely.

#### 4.2 Wire encode/decode round-trip elimination (C2)

- With `BytesEncode`/`DecodeBytes` emitted, Puya's `EncodeDecodePairElimination` should
  remove `encode(decode(raw))` at ABI echo/log/return and storage get/set boundaries.
- Verify strictness: ABI inputs still validate according to `arc4_validate` semantics;
  storage reads use unchecked decode; `error_message_override`/location preserved for
  diagnostics.
- Expected early wins: `mutable_call_me` `log_it` (259 → near 27 ops), `dynamic_struct_arg`
  (store raw after validation), `examples_struct_in_box`, `storage_global_map_account_struct`
  get/set/get_via_state, `arc_56` echo paths, `mutable_native_contract`.

#### 4.3 Wire box read/write and array mutation fusion (C8)

- Emit `BoxRead`/`BoxWrite` for `StateBox`/`BoxView` whole-value get/set and field-level
  operations; emit `ExtractValue`/`ReplaceValue`/`ArrayConcat`/`ArrayPop` for SDK
  `Array`/struct mutations.
- This activates Puya's `ReplaceAggregateBoxOps` (`add_box_extract_replace.rs`):
  - `BoxRead` + `ExtractValue`/`ArrayLength` → `box_extract` / direct offsets,
  - `BoxWrite` + `ReplaceValue`/`ArrayConcat`/`ArrayPop` → `box_replace`/`box_splice`/
    `box_resize` with correct head-offset updates,
  - box existence assertions minimized,
  - repeated aggregate reads merged,
  - constant reads/unobserved writes eliminated.
- Preserve >4 KB box semantics documented in AGENTS:
  - dynamic box overwrite `box_del` before `box_put`,
  - growth `box_resize` before `box_splice`, shrinkage `box_splice` before `box_resize`,
  - bit-packed bool and dynamic-offset struct handling (trailing dynamic offsets).
- Expected wins: `large_box_nested_item`, `large_box_paths`, `storage_state_mutations`,
  `reg_box_read_forwarding`, `examples_box_storage`, `examples_struct_in_box`,
  `arc4_dynamic_arrays`, `arrays_immutable`, `tuples_storage`.

#### 4.4 Split strict validation from trusted structural views

- Where `arc4_decode_unchecked` currently delegates to strict `arc4_decode` for dynamic
  tuples/structs (to share decoders), introduce a high-level decode mode that shares the
  decoder structure while gating validation checks; keep strict ABI validation in
  `BytesEncode`/`DecodeBytes` with validation enabled and allow trusted storage path to
  skip per-field checks (Phase 1 already removes most redundant checks).
- Ensure malformed-input negative tests still reject in strict mode.

**Acceptance criteria for Phase 4:**
- `large_box_nested_item`, `mutable_call_me`, `tuples_nested`, `arrays_immutable`,
  `arc4_dynamic_arrays`, `storage_global_map_account_struct` each reduced by ≥30–50%
  of their excess (or to parity/better).
- No contract regressions >2%; all 340 contracts compile via `algod`; onchain parity tests
  pass.
- High-level nodes present in IR dumps for representative fixtures (add unit tests).

---

### Phase 5 — Residual Audit & Clean-up

**Depends on:** all preceding phases (or at least all tracks that have landed).

- Re-run the full benchmark and diagnostics; inspect remaining top 20 positive deltas.
- Address residual items:
  - helper variants that still duplicate despite ICF (check `fold_identical_subroutines`
    keys/opaque source locations; verify `inline`/`pure` flags match),
  - `BoxView` field chain offset caching / hook helpers,
  - copy-in/copy-out hidden-slot shuffles for large `&mut` aggregates,
  - small-contract router overhead (C9) if worthwhile.
- Update `BENCHMARKS.md` and record before/after category table in this plan.

---

## 6. Expected Impact Summary

| Phase | Categories | Expected recovered bytes | Confidence | Dependencies / parallelization |
|---|---|---:|---|---|
| 0 | measurement/test guardrails | 0 (enables all) | high | No deps; parallel with all |
| 1 | C3, C4 | ≈1.5–2.5 KB | high (mechanical, directly counted) | After Phase 0; 1.1/1.2 parallel with 2/3 |
| 2 | C6, C8 (partial) | ≈0.8–1.5 KB | medium–high | After Phase 0; parallel with 1/3 |
| 3 | C5, C7 | ≈1–2 KB | medium (depends on pattern coverage) | After Phase 0; 3.1/3.2 parallel with 1/2 |
| 4 | C1, C2, C8 (main) | ≈4–7 KB | high leverage, higher implementation effort | 4.1 before 4.2/4.3/4.4; 4.2–4.4 parallel after 4.1 |
| 5 | residual | remaining | — | After phases 1–4 |

- **Goal:** reduce the 12,961 B positive excess by ≥50–60% (≈6.5–7.5 KB) and reduce the
  count of contracts larger than Puya from 108 toward <80, without regressing contracts
  where `rust-avm` is already smaller (net aggregate currently −4.5% bytes; recovering
  ~7 KB moves it toward ≈−11%).
- **Day-one quick wins (Phase 1)** alone should flip many small/medium ARC-4 contracts
  (e.g. `lsig_args_complex`, `arc_56`, `storage_global_map_account_struct`,
  `arc4_types_mutation` margins) substantially closer to parity.

---

## 7. Verification & Guardrails

For every phase, before declaring complete:

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity
# with algod/LocalNet available:
ALGOD_URL=http://localhost:4001 python3 tests/puya_parity/compare.py
```

Additional checks:
- **Semantics/validation:** preserve strict ARC-4 ABI validation and negative malformed
  input tests; never remove a check unless subsumed by a trapping op or exact extraction,
  and test that the trapping op does trap for each removed condition.
- **Trap/eager-evaluation safety:** any `select` conversion must not duplicate side
  effects or trapping operations; any constant folding must follow existing soundness
  rules (no OOB/short shift/>64-byte BigUint/oversized literal expansion; preserve
  constant state/box key literals for validation).
- **>4 KB box invariants:** verify all large-box fixtures (`large_box_*`) and LocalNet
  tests after Phase 4 box changes; keep `box_resize`/`box_splice` ordering rules.
- **Inlining:** verify `txna ApplicationArgs K` immediate selection and `#[inline(never)]`
  preservation; check no regression in snapshot fixtures; keep `puya/` submodule clean
  and record any upstreamable Puya changes/pins per AGENTS.
- **SDK/macros dependency rules:** no external crates in `avm-sdk`/`avm-macros`;
  offline parity builds must continue to work.
- **Benchmark gate:** after each phase, compare per-contract deltas against baseline;
  investigate any contract that grows by >2% or any currently-negative contract that
  regresses.

---

## 8. Risks and Non-Goals

- **Do not “optimize” away required ARC-4 validation** to match Puya if Puya is more
  permissive; instead move checks to cheaper/lower-bytecode forms and rely on AVM trap
  behavior only where equivalent.
- **Do not break the Puya pipeline invariants** documented in `AGENTS.md` (stage order,
  constant-branch pruning before optimization, gap-pass safety, box key validation,
  >4 KB box resize/splice ordering, `#[inline(never)]` semantics).
- **Do not over-inline SDK helpers** when moving to select/branchless/high-level IR; use
  Puya's size-based inliner or shared non-generic helpers instead.
- **Minimal/upstreamable Puya changes:** prefer adding Rust-side frontend/bridge logic over
  modifying vendored `puya/`; if Puya changes are needed, keep them small/upstreamable and
  record the pinned commit.
- **Not all negative deltas are irrelevant:** certain contracts (e.g. `reg_concat_fold_overflow`,
  `primitives_unary`, `arc4_conversions`) are dramatically smaller because of Rust-specific
  folding/simplification; preserve those behaviors.

---

## Appendix A — Top 25 Positive Deltas (baseline)

| Contract | Category | Rust B | Puya B | Delta |
|---|---|---:|---:|---:|
| `large_box_nested_item` | large_box | 2852 | 1393 | +1459 |
| `tuples_nested` | tuples | 2661 | 1391 | +1270 |
| `mutable_call_me` | c2c_f | 1332 | 414 | +918 |
| `arrays_immutable` | arrays | 5111 | 4235 | +876 |
| `arc4_dynamic_arrays` | arc4 | 1839 | 1064 | +775 |
| `arrays_static_size` | arrays | 1794 | 1206 | +588 |
| `storage_state_mutations` | storage | 1069 | 650 | +419 |
| `lsig_args_complex` | logicsig | 1248 | 858 | +390 |
| `awst_native_array` | awst | 469 | 93 | +376 |
| `arc4_types_mutation` | arc4 | 1385 | 1055 | +330 |
| `arc_56` | arc4 | 1187 | 869 | +318 |
| `lsig_args_complex_no_val` | logicsig | 935 | 645 | +290 |
| `reg_box_read_forwarding` | regression | 1175 | 923 | +252 |
| `examples_voting` | examples_g | 1632 | 1397 | +235 |
| `mutable_native_contract` | arrays | 1243 | 1011 | +232 |
| `typed_abi_call_logger` | c2c_f | 1650 | 1430 | +220 |
| `storage_global_map_account_struct` | storage | 496 | 296 | +200 |
| `arrays_uint64` | arrays | 1811 | 1619 | +192 |
| `storage_local_map_account_struct` | storage | 556 | 364 | +192 |
| `reg_numeric_encode_round_trips` | regression | 508 | 317 | +191 |
| `examples_box_storage` | examples | 3482 | 3292 | +190 |
| `reg_leftover_branch` | reg_g | 568 | 391 | +177 |
| `mutable_native_case3` | arrays | 828 | 657 | +171 |
| `examples_struct_in_box` | examples | 298 | 152 | +146 |
| `arc4_types_mutable_params` | arc4 | 139 | 4 | +135 |

## Appendix B — Reproduction Notes

- Compute positive delta list from `BENCHMARKS.md` rows where
  `rust_bytes > puya_bytes`.
- Rust TEAL lives under `target/test-out/puya_parity/<contract_id>/` after running
  `PUYA_PARITY_FILTER=... cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity`
  (or the full parity test). Puya `out_O2` paths are in `tests/puya_parity/manifest.tsv`.
- Useful spot checks:
  - `awk`/Python histogram of TEAL opcodes comparing Rust vs Puya for a contract.
  - Block/subroutine size breakdown of `*.approval.teal` (labels ending in `:`).
  - Count `& 65535` / `& 255` masks and `len; ==; assert` sequences directly in Rust TEAL.
- Key implementation points referenced above:
  - `crates/rustc_codegen_avm/src/puya_backend/lower.rs` (IntToInt masks, aggregate
    lowering, intrinsic dispatch)
  - `crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs` (raw AVM op mapping)
  - `crates/rustc_codegen_avm/src/puya_backend/pipeline.rs` and `gap.rs` (stage order,
    gap passes)
  - `crates/avm-sdk/src/arc4.rs`, `arrays.rs`, `storage.rs`, `types.rs`, `intrinsics.rs`
  - `crates/avm-macros/src/contract.rs` (`#[arc4_struct]` encode/decode generation)
  - `crates/cargo-avm/src/main.rs` (`-Z inline-mir=yes` release flags)
  - `puya/crates/puya-ir/src/optimize/{mod.rs,add_box_extract_replace.rs,assignments.rs,...}`

---

## 9. Implementation Results (Phases 0–5)

Completed on `main` with isolated worktrees per track. All verification commands pass:
`cargo +nightly-2026-12-27 build --offline`,
`cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings`,
`cargo +nightly-2026-12-27 test --offline` (including new `arc4_bridge`,
`arc4_validation`, `box_array_fusion`, `inlining_policy`, `box_array_fusion`, and
snapshot suites), `PUYA_PARITY_FILTER`/full `puya_parity` (340/340 contracts), and
`ALGOD_URL=http://localhost:4001 python3 tests/puya_parity/compare.py` (340/340
compiled via algod).

### Headline outcome (296 paired contracts, algod bytecode)

| Metric | Baseline | Final | Change |
|---|---:|---:|---:|
| Contracts larger than Puya | 108 | 72 | -36 |
| Positive byte excess | 12,961 B | 3,237 B | **-9,724 B (-75.0%)** |
| Total approval bytecode | 97,055 B | 85,482 B | -11,573 B |
| Aggregate delta vs Puya `O2` | -4,600 B (-4.5%) | -16,173 B (-15.9%) | ~3.5x smaller |
| Total approval TEAL ops | 53,374 | 45,120 | -8,254 |

The 50–60% excess-reduction target was exceeded (**75.0%** eliminated), and no
baseline-negative contract became positive. The only absolute >2% increase is
`arc4_types_dynamic_bytes` (102 → 128 B), which remains 17 B smaller than Puya
(baseline margin -43 B → -17 B).

### Excess by category (contracts larger than Puya)

| Category | Baseline contracts / excess | Final contracts / excess |
|---|---|---|
| `arrays` | 9 / 2,325 B | 7 / 669 B |
| `arc4` | 12 / 1,804 B | 10 / 327 B |
| `large_box` | 7 / 1,623 B | 1 / 15 B |
| `tuples` | 3 / 1,426 B | 0 / 0 B |
| `c2c_f` | 6 / 1,407 B | 3 / 180 B |
| `storage` | 8 / 1,016 B | 8 / 419 B |
| `logicsig` | 3 / 687 B | 2 / 267 B |
| `examples` | 8 / 524 B | 5 / 210 B |
| `awst` | 4 / 520 B | 3 / 431 B |
| `regression` | 9 / 476 B | 6 / 194 B |
| all other categories | combined 1,153 B | combined ~525 B |

### Largest per-contract improvements

| Contract | Baseline | Final | Byte delta | Delta vs Puya |
|---|---:|---:|---:|---|
| `large_box_nested_item` | 2,852 B | 1,333 B | -1,519 B | +1,459 → -60 B |
| `tuples_nested` | 2,661 B | 1,356 B | -1,305 B | +1,270 → -35 B |
| `mutable_call_me` | 1,332 B | 503 B | -829 B | +918 → +89 B |
| `arc4_dynamic_arrays` | 1,839 B | 1,093 B | -746 B | +775 → +29 B |
| `arrays_immutable` | 5,111 B | 4,372 B | -739 B | +876 → +137 B |
| `arrays_static_size` | 1,794 B | 1,470 B | -324 B | +588 → +264 B |
| `storage_state_mutations` | 1,069 B | 781 B | -288 B | +419 → +131 B |
| `arc_56` | 1,187 B | 905 B | -282 B | +318 → +36 B |
| `lsig_args_complex` | 1,248 B | 1,058 B | -190 B | +390 → +200 B |

### Landed work by phase

- **Phase 0:** `tests/puya_parity/analyze_size.py` offline diagnostic (per-contract
  byte/op deltas, excess opcode histograms, narrow masks, `len == N; assert`
  guards, assert-heavy blocks, helpers/callsubs, JSON export); guardrail tests added
  alongside later phases (`arc4_validation`, `arc4_bridge`, `box_array_fusion`,
  `inlining_policy`).
- **Phase 1.1:** `bytes_getbyte`/`bytes_extract_u16`/`bytes_extract_u32` return
  native widths; backend range/bound tracking drops provably redundant narrowing
  masks while keeping arbitrary `u64 as u16` masking.
- **Phase 1.2/1.3:** fixed-type `arc4_decode_at` overrides; fixed fields decode
  unchecked after parent length validation; redundant dynamic-tail asserts removed
  relying on `substring3` trapping; container accessors use unchecked decode;
  malformed-input interpreter test covers truncated/OOB/non-monotonic/extra-byte
  cases.
- **Phase 2:** release MIR inlining policy tuned (`inline-mir-threshold=5`,
  `inline-mir-forwarder-threshold=15`, `inline-mir-hint-threshold=100`,
  `cross-crate-inline-threshold=20`) so unannotated helpers stay calls for Puya's
  inliner while explicit inline hints (`txna ApplicationArgs K`) still inline;
  shared helper audit plus `box_dynamic_field_offset`; inline hints retained on
  thin bridged wrappers where needed for fusion.
- **Phase 3.1:** sound `gap.rs` constant folding for byte/extract/replace/bit/itob/
  btoi/concat/bzero/len/comparison/arithmetic ops with trap/OOB/overflow/oversize/
  key-position/unique-def guardrails, plus bounded-mask elimination.
- **Phase 3.2:** `diamond_select.rs` Puya IR prepass folds pure straight-line CFG
  diamonds with phis into branchless `select`, rejecting trapping/effectful arms.
- **Phase 4.1/4.2:** `arc4_bridge.rs` type→`Encoding`/`IrType` metadata; private
  `arc4_encode_bridge`/`arc4_decode_bridge` intrinsics lower to Puya
  `BytesEncode`/`DecodeBytes`; `#[arc4_struct]`/tuple macros and storage checked
  getters wire strict validation separately from structural bridge decode, enabling
  Puya `EncodeDecodePairElimination` (e.g. `mutable_call_me` `log_it`, raw storage
  log/return, ABI echo).
- **Phase 4.3:** `BoxRead`/`BoxWrite` and `ExtractValue`/`ReplaceValue`/
  `ArrayConcat`/`ArrayPop`/`ArrayLength` bridges for box/array paths; embedded
  minimal `_puya_lib` subroutines with >4 KB resize-before-splice /
  splice-before-resize ordering; post-`ssa.opt` unfused aggregate cleanup and
  same-block boxed-struct field/array update fusion.
- **Phase 4.4:** strict validation is kept separate (`validate` then structural
  decode) so elimination cannot remove required ABI checks; storage/trusted reads
  use unchecked bridge decode without changing strict malformed-input rejection.
  No changes were required in the vendored `puya/` submodule (pin unchanged).
- **Phase 5:** residual audit, snapshot update (`packed_struct.snap`, direct
  `box_extract` for fused field read), and `BENCHMARKS.md` regeneration.

### Known limitations / residual opportunities

- Dynamic-element arrays (`Array<T>` where `T::IS_DYNAMIC`) and bit-packed
  `Array<bool>` push/pop/extend still use Rust helper fallbacks (no embedded
  dynamic-element `_puya_lib`); remaining excess is concentrated in `arrays` and
  `awst` (constant array construction) categories.
- Boxed-struct fusion is same-block; cross-block/cross-subroutine patterns (e.g.
  `examples_struct_in_box`'s separate read/write helpers) remain unfused.
- `StateBox<Bytes>`/`DynamicBytes`/`String` reads intentionally stay on raw
  `box_get + assert` to avoid a `BoxRead + Len` fusion regression; writes use
  `BoxWrite`.
