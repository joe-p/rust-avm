# Phase C Optimization Plan: Closing Remaining ARC-4, Event & Tuple Codegen Gaps

> **Historical note (Puya IR migration, Phase 5):** This Phase C optimization plan targeted the former `avm-teal-ir` crate/pipeline, which has been deleted. The current implementation uses the vendored Puya optimizer plus `crates/rustc_codegen_avm/src/puya_backend/gap.rs`; see `planning/completed/puya_ir/PLAN.md`. References to `avm-teal-ir` below are historical.


## 1. Executive Summary

After completing Phase C (46 new contracts, 149 tracked, 129 paired against Puya `out_O2`, 149/149 `algod`-verified), `rust-avm` beats Puya `O2` overall:

| Scope | Paired | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Op Delta |
|---|---:|---:|---:|---:|---:|---:|---:|
| **All Phases (A–C)** | **129** | **36,167 B** | **40,036 B** | **-3,869 B (-9.7%)** | **17,085** | **18,506** | **-1,421 (-7.7%)** |

However, a small set of Phase C contracts remain larger than Puya `O2` due to specific, high-leverage optimizer gaps in the historical `avm-teal-ir` pipeline (since removed; analogous optimizations now belong in `puya_backend/gap.rs` or Puya):

| Contract ID | `rust-avm` Bytes | Puya `O2` Bytes | Byte Delta | `rust-avm` Ops | Puya `O2` Ops | Primary Root Causes |
|---|---:|---:|---:|---:|---:|---|
| `awst_emit` | 525 B | 361 B | **+164 B (+45.4%)** | 296 | 199 | Un-inlined 1-op `concat` subroutine; no intra-block CSE for repeated payloads/concatenations; unfused `bool` decode→re-encode |
| `arc4_signature_two` | 353 B | 272 B | **+81 B (+29.8%)** | 211 | 147 | Non-adjacent `extract3` with constant offset/len not folded to `extract S L`; double `bool` `getbit`/`setbit` round-trip; dead `txnas` on unused index args |
| `arc_56` | 908 B | 879 B | **+29 B (+3.3%)** | 509 | 492 | Non-adjacent `extract3` on struct fields; tuple/struct decode→re-encode shuffles |
| `arc4_types_reference_types` | 53 B | 29 B | **+24 B (+82.8%)** | 14 | 16 | Inline 32-byte zero-address literal instead of folding `== global ZeroAddress` |
| `examples_arc_28` | 164 B | 146 B | **+18 B (+12.3%)** | 92 | 82 | Repeated `Swapped` event payload (`b || a`) recomputed 3× instead of CSE / `dup; log; log` |
| `abi_routing_custom_approval2` / `3` | 16 B / 4 B | 11 B / 2 B | **+5 B / +2 B** | 9 / 2 | 6 / 1 | `pushint 0; return` (4 B) vs. `err` (2 B) for unconditional reject |

Addressing the 5 targeted passes below is expected to reclaim **~250–300 B** across Phase C contracts (bringing `awst_emit` and `arc4_signature_two` to parity or better) and also benefit Phase B tuple/array contracts.

---

## 2. Targeted Optimizer Improvements (historical `avm-teal-ir`; superseded by Puya IR/gap passes)

### Opt 1: Always Inline Ultra-Tiny / Net-Negative Subroutines (`inline.rs`)
- **Problem:** In `awst_emit`, `arc4_encode_24` is a 1-op body (`proto 2 1; frame_dig -2; frame_dig -1; concat; retsub` — 10 B definition + 3 B per `callsub` across 7 callsites = 31 B), yet `inline.rs` keeps it out-of-line because `callsites > 1` and its pre-stackified instruction count exceeds the tiny-inline threshold. Worse, keeping `callsub arc4_encode_24` opaque blocks `"" || x -> x` folding across the call boundary, stranding dead `pushbytes ""; swap; dig 3; callsub; bury 1` shuffles at 3 callsites.
- **Fix:** Measure post-argument-elision body size in `inline.rs` (excluding `proto`, `retsub`, and single-use `frame_dig -k` parameter reads). Any non-recursive, non-`#[inline(never)]` callee whose remaining body is `<= 3 B` (i.e. at most the size of a single `callsub` instruction, such as 1-op `concat`, `extract`, `itob`, or 2-op `bytec; concat; concat` like `from_9`) is **strictly smaller or equal in size at every callsite** and should always be inlined unconditionally (both pre-alloc and post-alloc).
- **Expected Impact:** Saves ~45–60 B on `awst_emit` alone and unlocks `"" || x -> x` folding across all ARC-4 tuple encoders.

### Opt 2: SCCP Folding of Non-Adjacent Constant `extract3` / `substring3` / `replace3` (`sccp.rs`)
- **Problem:** In `arc4_signature_two` (`test_tuple`), `arc_56`, and `avm_types_in_abi`, stackification / L-Stack frequently places `dig` or `swap` between constant `start`/`len` pushes and `extract3`:
  ```teal
  pushint 16
  dig 4
  swap
  pushint 24
  extract3
  ```
  Because `opt.rs` only folds *adjacent* `PushInt(s); PushInt(l); Extract3 -> Extract(s, l)`, these stay as 7–9 B sequences instead of 3 B `extract 16 24` (requiring 2 B `dig 4` + 3 B `extract 16 24` = 5 B total, saving 3–4 B per struct/tuple field).
- **Fix:** In `sccp.rs`'s rewrite pass, whenever `Extract3` sees constant `start <= 255` and `1 <= len <= 255` (never `len == 0`, since `extract S 0` means "to end"), emit `Extract(start, len)` and pop/drop the dead constant operands (or let DPE eliminate the dead constant pushes once `Extract3` is replaced with `pop; pop; extract S L` / stack-isolated rewrite). Apply the same rule to `Substring3` (`0 <= start <= end <= 255`) → `Substring(start, end)` and `Replace3` (`0 <= start <= 255`) → `Replace2(start)`.
- **Expected Impact:** Saves ~30–40 B on `arc4_signature_two` (`test_tuple` has 5 static fields) and reduces struct/tuple decoders across Phases B and C.

### Opt 3: Intra-Block Common Subexpression Elimination (CSE) & Duplicate `log` Folding (`opt.rs` / `sccp.rs`)
- **Problem:** In `awst_emit` and `examples_arc_28`, pure byte expressions (`b || a`, `0x0002 || b || a`) and identical ARC-28 event payloads (`Swapped`, `Swapped6`, `Custom`) are recomputed multiple times inside the same basic block. Puya's SSA GVN computes `b || a` once, reuses it across 9 events via `dig`/`dup`, and emits repeated logs as `dup; log; log`.
- **Fix:**
  1. **Symbolic expression value-numbering in `sccp.rs`:** Extend `AbsVal` (or a lightweight intra-block expression table after inlining) to track pure `Concat(id_a, id_b)` and `PushBytes`/`ArgSlot` value IDs. When an identical pure expression is already live on the evaluation stack (depth `<= 16`) or in a frame slot, materialize it via `dup`/`dig d` (1–2 B) instead of re-emitting the producing sequence when net bytecode shrinks.
  2. **Duplicate `log` peephole:** When two identical pure-value logs occur consecutively (no intervening side effects), emit `dup; log; log` (saves re-materializing prefix + payload + `concat`).
- **Expected Impact:** Saves ~80–100 B on `awst_emit` and ~18 B on `examples_arc_28`.

### Opt 4: Fuse Validated ARC-4 `bool` Decode → Re-Encode Round-Trips (`sccp.rs`)
- **Problem:** In `awst_emit` (`emit_custom`) and `arc4_signature_two` (`test_tuple`):
  - `bool` ABI decode runs `len == 1; assert; pushint 0; getbyte; pushint 0; !=` (or `getbit`), and `arc4_encode` immediately runs `pushbytes 0x00; pushint 0; uncover 2; setbit` — emitting 10–14 B per encode (2× in `emit_custom`, and a double `setbit`→`getbit`→`setbit` in `test_tuple`!).
- **Fix:**
  1. In `sccp.rs` / `opt.rs`, fold `pushbytes 0x00; intc_0; <b: 0|1>; setbit; intc_0; getbit` → `<b>` (eliminates the double `Bool::arc4_decode` → `Bool::arc4_encode` in `test_tuple`).
  2. Track `BitZeroOf(base)` in `AbsVal` when `getbit(base, 0)` is extracted from a 1-byte slice known to be canonical ARC-4 bool (`0x00`/`0x80`) or when `setbit(0x00, 0, getbit(base, 0))` reconstructs a 1-byte ARC-4 `Bool` (note: for `bool::arc4_decode`, `getbyte 0 != 0` maps any nonzero byte to `0x80`, so only fuse `setbit(0x00, 0, getbit(base, 0))` directly to `base` when `base` is known to have `len == 1` and only MSB can be set, or canonicalize `bool::arc4_decode` to check `b == 0x00 || b == 0x80` / `getbit(0)`).
- **Expected Impact:** Saves ~20–30 B on `awst_emit` and ~14 B on `arc4_signature_two`.

### Opt 5: Dead Foreign-Array Lookup Elimination & Unconditional Reject Compaction (`opt.rs` / `emit.rs`)
- **Problem:**
  1. In `arc4_signature_two` (`reference_types_index`), unused `resource_encoding = "index"` parameters still emit `intc_1; getbyte; txnas Assets` / `txnas Accounts` / `txnas Applications` followed by `popn 3` (even though Puya only validates `len == 1` when the resolved resource is unused — wait: `txnas` can trap on OOB index, so only elide `txnas` if ABI validation semantics permit; keep `txnas` if bounds-checking the foreign array index is desired, or compare with Puya's `test_cases/arc4_signature/out_O2/ContractTwo.approval.teal` which elides unused `txnas`).
  2. In `abi_routing_custom_approval3`, `return 0` compiles to `pushint 0; return` (3 B + 1 B version = 4 B), whereas Puya emits `err` (1 B + 1 B version = 2 B).
  3. In `arc4_types_reference_types`, `pushbytes 0x0000...0000` (34 B literal for 32 zero bytes) can be compacted to `global ZeroAddress` (2 B) or `pushint 32; bzero` (3 B) in `constpool.rs` / `pack_bytecode` whenever a 32-byte all-zero literal is pushed (and more generally, any `N >= 4`-byte all-zero `PushBytes` literal can be lowered to `PushInt(N); BZero` — 3 B instead of `2 + N` B — as long as it's not pooled in `bytecblock` for cheaper reuse!).
- **Expected Impact:**
  - All-zero `PushBytes(0u8; N)` → `pushint N; bzero` (or `global ZeroAddress` for `N == 32`): saves **32 B** on `arc4_types_reference_types` (beating Puya `O2`!) and shrinks any contract pushing zero addresses or zero buffers.
  - `pushint 0; return` → `err` at top-level approval exit: saves 2 B on unconditional-reject contracts (`abi_routing_custom_approval2/3`).

---

## 3. Recommended Execution Order & Verification

1. **Wave 1 (Quick, zero-risk wins — ~100 B):**
   - Opt 1: Always inline `<= 3 B` post-arg-elision callees in `inline.rs`.
   - Opt 5b/5c: Lower `PushBytes([0; 32])` → `global ZeroAddress` / `PushBytes([0; N >= 5])` → `pushint N; bzero` in `opt.rs`/`constpool.rs`, and `pushint 0; return` → `err` on top-level entry.
   - Opt 4a: Fold `pushbytes 0x00; pushint 0; <x>; setbit; pushint 0; getbit` → `<x>`.
2. **Wave 2 (SCCP immediate extraction & CSE — ~180 B):**
   - Opt 2: Constant-operand `Extract3` → `Extract(s, l)` / `Substring3` → `Substring(s, e)` / `Replace3` → `Replace2(s)` in `sccp.rs`.
   - Opt 3: Intra-block pure-expression CSE (`Concat` + event payloads) and consecutive duplicate `log` → `dup; log; log`.
3. **Verification:**
   - Add targeted unit tests in `crates/rustc_codegen_avm/src/puya_backend/gap.rs` (or historically `avm-teal-ir`) for each pass (especially `extract S 0` guard, CSE across side effects, and `bzero` vs `ZeroAddress` sizing).
   - Run `cargo +nightly-2026-12-27 build && cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings && cargo +nightly-2026-12-27 test --offline`.
   - Re-verify all 149 contracts against live `algod` via `tests/localnet/verify_teal.sh` on representative programs (the functionality is now covered by the parity test harness and per-program `algod` checks).
