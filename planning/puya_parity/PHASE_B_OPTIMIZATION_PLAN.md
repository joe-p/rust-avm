# Phase B Optimization Plan: Closing the `rust-avm` vs. Puya `O2` Bytecode & Op-Count Gap

> **Historical note (Puya IR migration, Phase 5):** This Phase B optimization plan targeted the former `crates/avm-teal-ir` pipeline, which has been deleted. The optimizations below were implemented in that legacy path and preserved/replaced by the final Puya IR backend (`crates/rustc_codegen_avm/src/puya_backend/`, `planning/puya_ir/PLAN.md`). References to `avm-teal-ir` paths and `src/lower.rs` below are historical.


## 1. Executive Summary & Quantitative Breakdown

Across the 92 paired contracts in [`tests/puya_parity/BENCHMARKS.md`](../../tests/puya_parity/BENCHMARKS.md) after Phase B:

| Scope | Paired | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Op Delta |
|---|---:|---:|---:|---:|---:|---:|---:|
| Phase A+ | 70 | 12,865 B | 13,101 B | **-236 B (-1.8%)** | 3,643 | 3,642 | **+1 (+0.0%)** |
| Phase B | 22 | 21,122 B | 14,476 B | **+6,646 B (+45.9%)** | 12,264 | 8,741 | **+3,523 (+40.3%)** |
| **Total** | **92** | **33,987 B** | **27,577 B** | **+6,410 B (+23.2%)** | **15,907** | **12,383** | **+3,524 (+28.5%)** |

Two structural differences explain over **80%** of the entire gap:
1. **Frame slots vs. evaluation stack:** `rust-avm` emits **4,167 `frame_dig`/`frame_bury`** ops (~8.3 KB) vs. Puya's **211** (~0.4 KB), and emits **44 entry trampolines** (`callsub approval; return; proto 0 1`) vs. Puya's **4**. Puya instead keeps values on the evaluation stack (`dig`: 703 vs. 64, `bury`: 223 vs. 0, `cover`: 195 vs. 0, `uncover`: 357 vs. 117, `dup`: 788 vs. 506).
2. **Subroutine proliferation & missed interprocedural folding:** `rust-avm` emits **256 `proto` / 778 `callsub` / 422 `retsub`** vs. Puya's **40 / 156 / 58** (+1,202 ops, ~2.9 KB). This includes **43 single-callsite functions (2,195 ops)** that were never inlined and dozens of pure constant-argument calls that SCCP cannot fold across `callsub`.

### Opcode Category Delta (All 92 Paired Contracts)

| Opcode Category | `rust-avm` | Puya `O2` | Delta | Notes |
|---|---:|---:|---:|---|
| `frame_dig` / `frame_bury` | 4,167 | 211 | **+3,956** | 2 B each; 775 arg reads + 1,425 intra-block local ops + 1,958 cross-block local ops |
| `proto` / `callsub` / `retsub` | 1,456 | 254 | **+1,202** | `callsub` +622 (3 B ea), `retsub` +364 (1 B ea), `proto` +216 (3 B ea) |
| Int constants (`intc*`, `pushint`) | 2,504 | 2,275 | +229 | Driven by extra bounds checks, un-folded constant loops/arrays |
| Arithmetic & comparisons | 1,614 | 1,547 | +67 | Extra `==` (+94), `>` (+62), `assert` (+109) from redundant checks |
| Control flow (`b*`, `match`, `assert`, `return`) | 1,414 | 1,457 | -43 | `return` -128 (`rust-avm` uses `retsub`), `assert` +109 |
| Byte ops (`extract*`, `concat`, `len`, `itob`) | 1,628 | 1,717 | -89 | `len` +61, `itob` +48, `concat` +48; `extract_uint64` -80, `extract` -78 |
| Stack ops (`dup*`, `dig`, `bury`, `cover`, `uncover`, `swap`, `pop*`) | 1,545 | 2,980 | **-1,435** | Puya trades 2 B `frame_*` for 1 B `dup`/`swap` & 2 B `dig`/`bury`/`cover`/`uncover`; `rust-avm` has +187 extra `pop`s |

### Top 15 Gap Contracts (Account for >100% of Net +6,410 B Gap)

| Contract | Byte Delta | Op Delta | `proto` (R/P) | `callsub` (R/P) | `frame_*` (R/P) | Primary Root Causes |
|---|---:|---:|---:|---:|---:|---|
| `arrays_immutable` | +1,776 B | +949 | 67 / 9 | 185 / 27 | 1,131 / 46 | 19 un-inlined 1-call fns (1,648 ops, hit `MAX_CALLER_INSTS`); monomorphized helpers; frame spills |
| `mutable_native_contract` | +993 B | +526 | 26 / 2 | 72 / 6 | 305 / 3 | 8 storage keys pushed & popped on every method; un-inlined helpers; un-folded `concat` chains |
| `tuples_nested` | +691 B | +377 | 23 / 2 | 59 / 4 | 393 / 3 | `arc4_decode`→`arc4_encode` round-trips; 6 un-inlined 1-call fns; 4 unused storage key pushes/pops |
| `arrays_static_size` | +617 B | +292 | 15 / 1 | 41 / 6 | 367 / 9 | Monomorphized `get`/`freeze`/`arc4_decode`; cross-block frame spills |
| `primitives_stubs_bytes` | +412 B | +229 | 4 / 0 | 17 / 0 | 65 / 0 | Constant-arg calls to `slice_clamped`/`slice_from_end` not evaluated by SCCP |
| `awst_native_array` | +352 B | +229 | 5 / 0 | 27 / 0 | 32 / 0 | Constant `push`/`extend`/`get` calls not folded; 8× `bnz L; err; L:` instead of `assert` |
| `mutable_native_case3` | +352 B | +189 | 7 / 1 | 24 / 6 | 131 / 2 | Redundant `box_extract; len == N; assert`, `btoi; itob`, `decode→encode`; loop frame spills |
| `mutable_native_fixed_dyn` | +322 B | +176 | 3 / 0 | 6 / 0 | 135 / 0 | Duplicate `idx < N` checks; branching `dyn_body_get`/`set` vs `select`; `decode→encode`; `full()` loop |
| `arrays_immutable_init` | +319 B | +179 | 6 / 0 | 46 / 0 | 56 / 0 | Constant `from`/`freeze`/`get` calls not folded (Puya folds entire route to `intc_2; return`) |
| `mutable_native_case2` | +307 B | +164 | 7 / 1 | 28 / 6 | 139 / 1 | Same as `case3` + struct copy/storage-key passing |
| `examples_tictactoe` | +265 B | +126 | 7 / 1 | 34 / 2 | 136 / 31 | `make_move` takes 5 constant storage keys (`proto 8 0` vs `3 0`); `app_global_get_ex` spill; `get`/`set` calls |
| `mutable_native_case1` | +235 B | +115 | 7 / 1 | 28 / 6 | 139 / 2 | Same as `case3` |
| `arrays_uint64` | +203 B | +3 | 10 / 4 | 69 / 23 | 271 / 51 | Same op count, but 3 B `callsub` + 2 B `frame_*` vs Puya's 1 B `dup`/`swap` + stack scheduling |
| `reg_numeric_encode_round_trips` | +193 B | +100 | 6 / 0 | 15 / 0 | 24 / 0 | Un-folded `btoi; & 0xffffffff; itob; extract 4 4`, `bzero(8) || itob` round-trips, un-inlined `log_return` |
| `arrays_unused_opt_allowed` | +106 B | +68 | 2 / 0 | 3 / 0 | 44 / 0 | Frame spills & redundant extract checks |

---

## 2. Categorized Root Causes & Concrete Changes

### Category 1: Interprocedural Optimization, Constant Evaluation & Inlining
**Files:** historical `crates/avm-teal-ir/src/{inline,sccp,opt}.rs` + `crates/rustc_codegen_avm/src/lower.rs` (now `crates/rustc_codegen_avm/src/puya_backend/{lower,gap}.rs` and the Puya optimizer)

1. **Unblock single-callsite inlining (`inline.rs`):**
   - Currently `MAX_CALLER_INSTS = 2500` (measured on unstackified virtual-local IR, ~2.5× larger than final TEAL) and `MAX_INLINE_ROUNDS = 8` stop inlining prematurely, leaving **43 single-callsite functions (2,195 ops)** un-inlined (19 functions / 1,648 ops in `arrays_immutable`, 6 in `tuples_nested`).
   - Inlining a `calls == 1` callee strictly **reduces** total bytecode size (removes `proto` + `callsub` + `retsub` and unlocks cross-boundary folding). Never gate `calls == 1` on `MAX_CALLER_INSTS`; only guard against approaching `MAX_LOCAL_SLOTS` (127), and raise the round cap (e.g. 64).
2. **Interprocedural Constant Evaluation (IPCE) in SCCP (`sccp.rs`):**
   - Currently `sccp_fn` treats every `CallSub` as returning `AbsVal::Unknown`, so pure helpers called with constant arguments (`slice_clamped_1`, `push_3`, `extend_6`, `get_7`, `from_4`, `freeze_5`, `compare_biguints_0`, `with_variable_condition_0`) are never folded.
   - Add a bounded, side-effect-checked abstract interpreter for pure callees (`no txn/global/app_*/box_*/itxn_*/log/scratch`, bounded fuel, strict AVM trap preservation): when all `A` stack args at a `CallSub` are concrete `AbsVal::Int`/`AbsVal::Bytes`, evaluate the callee abstractly. If it terminates cleanly without trapping and returns concrete constants (or `0` returns with all `assert`s proven true), replace the `CallSub` directly with the constant results.
   - *Immediate wins:* `primitives_stubs_bytes` (~-412 B), `awst_native_array` (~-352 B), `arrays_immutable_init` (~-319 B), `primitives_stubs_biguint` (~-76 B), `cf_conditional_expressions_literals` (~-59 B), `reg_bytes_slice_negative_start` (~-59 B), `reg_tuple_slice_end` (~-11 B), plus constant array builders inside `arrays_immutable` / `arrays_static_size`.
3. **Interprocedural Dead Argument Elimination (DAE) & Constant Argument Propagation (IPCP):**
   - Analyze every non-entry subroutine across all its callsites:
     - **DAE:** If argument slot `-k` is never read in the callee, drop it from `callee.args` and emit `Pop` (or delete the pure push via DPE) at every callsite.
     - **IPCP:** If every callsite passes the same constant (`PushInt(c)` / `PushBytes(b)`) for argument `-k` (e.g., storage keys in `examples_tictactoe::make_move_10` `proto 8 0` → `proto 3 0`, `mutable_native_case3::add_tup_7` / `check_owner_21`), materialize that constant inside the callee and remove the argument from `proto` and every callsite.
4. **Two-phase inlining with exact size cost model (`lower.rs`, `inline.rs`):**
   - Run lightweight pre-alloc `sccp` or re-run inlining after post-alloc `sccp` + `icf` using an exact bytecode-delta heuristic:
     `calls * inlined_body_bytes <= calls * (3 + arg_shuffle) + (3 + callee_body_bytes + 1)`
   - Catches tiny post-SCCP helpers (`get`, `set`, `push`, `log_return`, `arc4_decode`, `arc4_encode`, `from_bytes`) that exceed rough pre-SCCP thresholds.

**Estimated Category 1 savings:** **~2,200–2,800 B**, **~1,200–1,600 ops**.

---

### Category 2: Expanded Intra-Block & Post-Optimization Stackification
**Files:** historical `crates/avm-teal-ir/src/{stackify,opt}.rs` (now Puya stack allocation/optimizer)

Out of 3,383 local frame ops (`frame_dig >= 0` / `frame_bury >= 0`), **1,425 ops (42%, ~2.85 KB)** are **purely intra-block** yet still spilled to frame slots.

1. **Re-run intra-block stackification AFTER `sccp` + `fold_diamonds_to_select` + `reorder_and_clean_blocks`:**
   - Currently `stackify_program` runs **once** before `allocate_frames`. When `cfg::fold_diamonds_to_select` collapses an `if`/`else` into `select` (e.g., `basics_log`, `mutable_native_fixed_dyn`, `examples_tictactoe`) or `sccp` folds dead branches and `reorder_and_clean_blocks` merges blocks, previously cross-block locals become purely intra-block yet stay trapped in `frame_bury`/`frame_dig`.
   - Add a `demote_intra_block_frame_slots` pass inside `optimize_fn` (using exact per-instruction liveness from `eval_block_liveness_backwards`) that stackifies any physical `FrameBury(s) .. FrameDig(s)` chain that is completely dead after its last intra-block read.
2. **Lift `stackify.rs` depth/use-count caps & add `cover` / `bury` synthesis:**
   - Replace the hard `chain_uses.len() <= 3` cap with a byte-cost-driven check (e.g. up to 8 uses when `dup`/`dig` beats `frame_bury + k * frame_dig`, especially when `h == 0` gives 1-byte `dup`).
   - Allow `uncover h` for `h <= 6` and `dig h` for `h <= 6` (cost 2 B, same as `frame_dig`, while eliminating the 2 B `frame_bury` and potentially eliminating the frame slot + `proto` trampoline).
   - Synthesize `cover k` when a produced value needs to be tucked under `k` existing stack values (common in `app_global_put`, `box_replace`, `replace3`, `substring3`), and `bury 1` (or `swap; pop`) for `frame_bury s; pop; frame_dig s` (e.g., `app_global_get_ex` / `box_get` / `box_len` keeping only the `exists` flag).
3. **Multi-use cheap constant forwarding (`opt.rs` / `sccp.rs`):**
   - Currently `propagate_block_frame_copies_and_consts` only inlines single-use constants from frame slots (e.g., in `basics_log`, `bytec_3` is stored in slot 0 and read 3× via `frame_dig 0`: 8 B vs. 3 B).
   - Forward any pooled/small constant (`PushInt(v)` with `v < 128`, `IntC(0..=3)`, `ByteC(0..=3)`, or `PushBytes(b)` with `b.len() <= 1`) across **all** uses when forwarding is byte-neutral or smaller.

**Estimated Category 2 savings:** **~1,200–1,600 B**, **~600–850 ops**.

---

### Category 3: Cross-Block Evaluation-Stack Allocation (L-Stack Scheduling)
**Files:** historical `crates/avm-teal-ir/src/{alloc,lstack,emit}.rs` (now Puya `puya-mir`/`puya-teal`)

The remaining **1,958 local frame ops (58%, ~3.9 KB)** are genuinely live across branches and loops (`examples_merkle`, `arrays_immutable`, `arrays_uint64`, `mutable_native_case1/2/3`, `mutable_native_fixed_dyn`, `cf_nested_loops`, `examples_tictactoe`), and force **44/92 contracts** to emit a 7-byte entry trampoline (`callsub approval; return; approval: proto 0 1`) + local zero-inits.

1. **Phase 3A — Evaluation-Stack Base-Slot Lowering for `entry` (`approval`) & Non-Recursive Small-Slot Functions:**
   - In AVM, `dig N` / `bury N` work at PC 0 **without** `proto` or a trampoline.
   - For `approval` (and any function where `locals > 0` and stack height is statically known at every point), lower physical slots `0..L-1` to **bottom-of-stack evaluation slots** accessed via `dig (h + slot)` / `bury (h + slot)` (where `h` is the verified expression stack height above the `L` base slots):
     - Immediately eliminates `callsub approval; return; proto 0 1` (7 B) in ~40 contracts and converts `retsub` → `return` (AVM `return` takes top-of-stack and ignores deeper values, requiring no cleanup `popn`).
     - Whenever a slot is at top (`h + slot == 0`), `dig 0` → `dup` (1 B).
     - For `approval` methods routed via `match`, each ABI route arm can lazily allocate only the stack slots *that arm* uses instead of initializing `dupn 15` at entry for all routes combined.
2. **Phase 3B — CFG Phi-Web / Loop-Carried Stack Scheduling (Puya-style L-Stack):**
   - Assign a per-block **stack-top layout** keeping hot loop-carried variables (`i`, `len`, `arr`, `acc`) near stack top `0..2` so reads become 1 B `dup`/`swap`/`dup2` and updates happen in-place without `bury`.
   - Insert minimal edge permutations (`swap`, `cover`, `uncover`, `pop`) on cold loop-entry/exit edges so hot loop bodies stay compact.
   - Compare exact assembled byte size against frame allocation and fall back to `frame_dig`/`frame_bury` whenever a function has deep/high-live-count shuffles where frame slots are smaller.

**Estimated Category 3 savings:** **~1,800–2,500 B**, **~900–1,300 ops** (plus ~40 trampolines eliminated).

---

### Category 4: SCCP Known-Length/Range Propagation, Peepholes & Bytecode Packing
**Files:** historical `crates/avm-teal-ir/src/{sccp,opt,cfg}.rs` (now `crates/rustc_codegen_avm/src/puya_backend/gap.rs` + Puya optimizer)

1. **Known-length propagation (`sccp.rs`):**
   - Propagate `AbsVal::KnownLen(N)` for:
     - `BoxExtract` with constant `len = N` (AVM traps on OOB)
     - `Extract3` with constant `len = N`
     - `Extract(s, l)` with `l > 0`
     - `Substring3` with constant `start, end` (`end >= start`)
     - `Replace2` / `Replace3` (preserves target `KnownLen`)
     - `Concat` of two `KnownLen`s → `KnownLen(l1 + l2)`
   - *Immediate win:* Eliminates **46 redundant `dup; len; N; ==; assert` sequences** (~320 B, ~230 ops).
2. **Numeric & Byte Round-Trip Folding (`sccp.rs` & `opt.rs`):**
   - `btoi` on `KnownLen(k)` (`1 <= k <= 8`) produces `AbsVal::MaxVal(u64::MAX >> (64 - 8*k))` → folds `& 0xffffffff` on 4-byte inputs and `bitlen <= 64; assert` on `u64`s.
   - `btoi; itob` on `KnownLen(8)` → **no-op**.
   - `itob; btoi` → **no-op**.
   - `bzero(N); b|` on `KnownLen(N)` → **no-op**.
   - `bzero(8) || itob(x)` → track symbolic `PaddedU64(x)` in SCCP so `bitlen <= 64; assert` folds to true and `extract_uint64(8)` folds back to `x` (`reg_numeric_encode_round_trips`).
   - `"" || x` and `x || ""` across `swap` / `frame_dig` → `x`.
   - **Associative constant `concat` folding:** `((x || C1) || C2)` → `x || (C1 || C2)`.
3. **Stack-Level Dead Pure-Push Elimination (DPE) (`opt.rs`):**
   - Add an intra-block symbolic stack-provenance pass: track the producing instruction index of each stack slot; whenever `Pop` pops a slot whose producer is pure (`PushInt`, `PushBytes`, `IntC`, `ByteC`, `FrameDig`, `Txn`, `Global`) and never `dup`/`dig`-copied, delete both the producer and the `Pop` (eliminates unused `self` storage keys pushed at method entry and `pop`ped at method exit).
   - Eliminate `<non-trapping op>; pop` (e.g., `len; + 10; pop` when SCCP proves `MaxVal <= 4096`).
4. **Control-Flow & Bytecode Packing (`cfg.rs`, `opt.rs`):**
   - `bnz L; err; L:` → **`assert`** (4 B → 1 B, -1 op).
   - `bz L; err; L:` → **`!; assert`** (4 B → 2 B).
   - `pack_bytecode`: pack **3+ consecutive `Pop` → `PopN(k)`** (saves 109 B across 26 runs).
   - Constant `itob` + `concat` pooling when the combined literal is reused (`basics_log`).

**Estimated Category 4 savings:** **~700–1,000 B**, **~450–650 ops**.

---

### Category 5: SDK & Proc-Macro Codegen Improvements
**Files:** [`crates/avm-sdk/src/arrays.rs`](../../crates/avm-sdk/src/arrays.rs), [`crates/avm-sdk/src/storage.rs`](../../crates/avm-sdk/src/storage.rs), [`crates/avm-macros/src/contract.rs`](../../crates/avm-macros/src/contract.rs)

1. **Zero-Cost Static Storage Handles (`avm-macros` + `avm-sdk`):**
   - Parameterize `GlobalState<T, K = RuntimeKey>`, `LocalState<T, K = RuntimeKey>`, `StateBox<T, K = RuntimeKey>`, `BoxMap<K, V, P = RuntimeKey>`, `BoxVec<T, K = RuntimeKey>` by a `StorageKey` trait.
   - In `#[avm::contract]`, generate ZST key marker types (e.g., `struct __AvmKey_game; impl StorageKey for __AvmKey_game { ... }`) and rewrite contract storage field types transparently so user syntax (`pub game: GlobalState<...>`) stays unchanged while `self` occupies **0 AVM stack slots**, `__avm_init()` emits **0 ops**, `&self` methods pass **0 storage-key args**, and keys materialize only at the exact storage op site.
   - Combined with Wave 1 IPCP/DAE/DPE, both static contract fields and dynamic/manual keys are optimal.
2. **Dynamic & Fixed Array Helper Tightening (`avm-sdk/src/arrays.rs`):**
   - **Remove duplicate bounds checks:** Eliminate double `idx < N` / `idx < count` assertions between `FixedArray::get`/`set` and `dyn_body_get`/`dyn_body_set`.
   - **Branchless `dyn_body_get` & `dyn_body_set`:**
     - Replace `if new_len > old_len { cur + (new - old) } else { cur - (old - new) }` inside `dyn_body_set`'s offset loop with branchless `(cur + new_len) - old_len` (guaranteed trap-free since `cur, new_len <= 4096` and `cur >= end >= old_len`).
     - Use branchless `select` where safe in `dyn_body_get` / `dyn_body_set` (verifying edge case where last dynamic element is empty `""`).
   - **Deduplicate shared runtime helpers:** Keep `dyn_body_push`, `dyn_body_pop`, `dyn_body_concat`, `dyn_body_set`, `bool_body_concat`, and fixed-width push/pop as non-generic shared helpers so all array element types share one bytecode subroutine per contract.
   - **Unchecked internal storage reads:** Use `from_bytes_unchecked` in `StateValue::global_get` / `local_get` for contract-owned arrays/structs (matching Puya — AVM `extract3`/`box_extract` still traps on OOB, while external ABI `Arc4Codec::arc4_decode` retains full strict validation).
   - **Unroll small `FixedArray::full` (`N <= 4`):** Avoid emitting a 6-frame-slot runtime `while` loop for tiny static arrays like `FixedArray::<_, 3>::full(val)`.

**Estimated Category 5 savings:** **~900–1,300 B**, **~500–750 ops**.

---

### Category 6: ARC-4 Decode/Encode Passthrough Elimination
**Files:** historical `crates/avm-teal-ir/src/{sccp,opt}.rs`, [`crates/avm-sdk/src/arc4.rs`](../../crates/avm-sdk/src/arc4.rs) (now `crates/rustc_codegen_avm/src/puya_backend/gap.rs` + Puya optimizer)

1. **Symbolic Byte-Slice Reconstruction in SCCP (`sccp.rs`):**
   - Track symbolic provenance `AbsVal::SliceOf { base_id, start, len }` (plus `ExtractUint64 { base_id, off }`, `ExtractUint16 { base_id, off }`, `GetByte { base_id, off }`, `GetBit { base_id, bit }`):
     - `itob(ExtractUint64(b, off))` → `SliceOf(b, off, 8)`
     - `concat(SliceOf(b, s, l1), SliceOf(b, s + l1, l2))` → `SliceOf(b, s, l1 + l2)`
     - When `SliceOf(b, 0, L)` matches `KnownLen(b) == L`, replace the reconstructed byte expression directly with `b` (preserving all validation `assert`s from `arc4_decode` while eliminating 100% of dead re-encoding).
2. **Phase C Synergy — Byte-Backed `arc4::Tuple` / `#[arc4_struct]`:**
   - Represent explicit Phase C ARC-4 types (`arc4::Tuple`, `#[avm::arc4_struct]`, `arc4::DynamicArray`) as single-slot `Bytes` wrappers (like `FixedArray` and `#[packed]`) so passthroughs, storage, and returns incur zero decode/encode overhead by construction.

**Estimated Category 6 savings:** **~600–1,000 B**, **~350–550 ops**.

---

## 3. Phased Execution Roadmap (4 Waves)

```text
Wave 1 (Cat 1 + Cat 4: Interprocedural, IPCE, KnownLen, Peepholes)  ~ -2.8 to -3.6 KB
   ↓
Wave 2 (Cat 5: ZST Storage Keys & Tight SDK Array Primitives)       ~ -0.9 to -1.3 KB
   ↓
Wave 3 (Cat 2 + Cat 3: Post-Opt Stackify & Cross-Block L-Stack)     ~ -2.2 to -3.2 KB
   ↓
Wave 4 (Cat 6: Symbolic Byte-Slice Reconstruction / ARC-4 Fusion)   ~ -0.5 to -0.9 KB
```

### Wave 1 — Interprocedural Optimization, IPCE, KnownLen & Local Peepholes
- [x] Remove `MAX_CALLER_INSTS` cap on `calls == 1` in `inline.rs`, bump `MAX_INLINE_ROUNDS`, add post-SCCP/post-ICF re-inlining pass with exact byte-size heuristic.
- [x] Implement bounded pure-callee **IPCE** in `sccp.rs` + **DAE / IPCP** across callsites.
- [x] Add `KnownLen` propagation for `BoxExtract`/`Extract3`/`Extract`/`Substring3`/`Replace*`, numeric round-trip folding (`btoi; itob`, `MaxVal` from `KnownLen`, `bzero; b|`, `PaddedU64`), associative `concat`, `"" || x`, `bnz/bz L; err; L:` → `assert`, `PopN` packing, and stack-level **DPE**.
- **Target after Wave 1:** +23.2% → **~+10–12%** (~-3,000 B / -1,700 ops), 103/103 `algod` OK. *(Achieved: **+8.0% bytes** / **-4,207 B**, **+6.4% ops** / **-2,735 ops**, **103/103 `algod` OK**.)*

### Wave 2 — SDK & Proc-Macro Zero-Cost Storage & Tight Array Primitives
- [x] Implement ZST `StorageKey` handles with `K = RuntimeKey` default in `avm-sdk/src/storage.rs` and `#[avm::contract]` macro generation in `avm-macros/src/contract.rs`.
- [x] Tighten `avm-sdk/src/arrays.rs`: deduplicate bounds checks, branchless `(cur + new_len) - old_len` & `select` in `dyn_body_*`, shared non-generic runtime helpers, unchecked internal `StateValue` reads, small `FixedArray::full` unrolling.
- **Target after Wave 2:** **~+6–8%** (~-1,000 B / -550 ops), 103/103 `algod` OK. *(Achieved: **+4.2% bytes** / **-1,044 B**, **+1.7% ops** / **-581 ops**, **103/103 `algod` OK**.)*

### Wave 3 — Post-Opt Intra-Block Stackification & Cross-Block L-Stack Allocation
- [x] Expand `stackify.rs` (cost-driven multi-use, deeper `dig`/`uncover`, `cover`/`bury` synthesis, `frame_bury; pop; frame_dig` → `bury 1`), add post-SCCP/post-`select` intra-block frame demotion in `opt.rs`, and forward cheap multi-use constants.
- [x] Implement `crates/avm-teal-ir/src/lstack.rs` (historical) for evaluation-stack base-slot lowering (eliminating `proto 0 1` + entry trampoline in ~40 contracts) followed by CFG loop-carried stack scheduling.
- **Target after Wave 3:** **~-1% to +2%** (~-2,400 B / -1,200 ops), 103/103 `algod` OK. *(Achieved: **-4.4% bytes** / **-2,372 B**, **-4.9% ops** / **-809 ops**, **103/103 `algod` OK**.)*

### Wave 4 — Symbolic Byte-Slice Reconstruction (`arc4_decode` → `arc4_encode` Fusion)
- [x] Add `SliceOf` / `ExtractUint*` symbolic reconstruction in `sccp.rs` to collapse `decode → encode` passthroughs back to validated input `Bytes`.
- [x] Re-run full `compare.py` against `algod` and update `tests/puya_parity/BENCHMARKS.md`.
- **Target after Wave 4:** **~-2% to -5% vs. Puya `O2`** across the full Phase A+B suite. *(Achieved: **-6.0% bytes** / **-437 B** in Wave 4, **-1,650 B** vs. Puya `O2`; **-7.4% ops** / **-313 ops** in Wave 4, **-914 ops** vs. Puya `O2`; **103/103 `algod` OK**.)*

---

## 4. Confirmed Architectural Decisions

1. **Zero-cost storage keys (`avm-macros` / `avm-sdk` + `avm-teal-ir`):** Use **both** ZST const-key handles (`StorageKey` with `K = RuntimeKey` default generated by `#[avm::contract]`) **and** compiler-level IPCP/DAE/DPE in the historical `avm-teal-ir` pipeline (now handled by the Puya optimizer + `puya_backend/gap.rs`).
2. **Internal storage read validation (`StateValue::*_get`):** Match Puya by using unchecked byte decoding (`from_bytes_unchecked`) on contract-owned `StateValue` reads while keeping strict length/header validation on external ABI `Arc4Codec::arc4_decode` inputs.
3. **Verification bar for every wave:**
   ```bash
   cargo +nightly-2026-12-27 build
   cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings
   cargo +nightly-2026-12-27 test --offline
   ALGOD_URL=https://testnet-api.algonode.cloud python3 tests/puya_parity/compare.py
   ```
