# Puya IR Backend Parity & Benchmark Report (Phase 3E / 4)

> **Status note (Phase 5 cleanup):** The benchmark tables below were captured after the Phase 3E gap passes and before the final Phase 4 cutover tweaks; they are retained as the migration parity record. Two actionable findings listed below (inline policy and `bytes_eq`/`bytes_ne`) were subsequently resolved in Phase 4/5: `puya_backend/builder.rs::inline_hint` now maps `InlineAttr::None | Hint -> None` (only `Never -> Some(false)`), and `puya_backend/intrinsics.rs` maps `bytes_eq`/`bytes_ne` to `AVMOp::Eq`/`AVMOp::Neq`. The final default is Puya-only; the legacy `avm-teal-ir` crate and `AVM_TEAL_BACKEND` toggle have been removed.

Generated from a pinned copy of `target/debug/librustc_codegen_avm.so` after the latest
Phase 3E gap passes, using an isolated `CARGO_TARGET_DIR` and per-contract output
directories to avoid concurrent-agent races. All 340 parity contracts in
`tests/puya_parity/manifest.tsv` compiled to TEAL with the updated manifest and passed
required-op checks. The official full workspace test (`/tmp/final-test4.log`) also
passed (`puya_parity` 391s; `bytecode_benchmarks` 0.55s).

## Parity Failure Categories Observed During Bring-up

1. **Stale required-op assertions (test-only, not backend bugs).** Earlier runs failed
   manifests that required legacy optimizer output:
   - `match` on ARC4 routers (Puya emits/folds dense dispatch differently; now also
     explicitly folded by the new gap pass).
   - `err`, `bzero`, `b~`, `global ZeroAddress`, `gtxns VotePK`, literal selector hashes,
     and `getbyte` that legacy either kept or did not constant-fold.
   - `arc4_encode_decode` previously required `getbyte`; with the new constant folding
     pass the whole program folds to assertions and no `getbyte` remains (the cutover
     agent updated this manifest entry to `assert,extract_uint16`).
2. **Early ICEs since resolved outside gap.rs.** The first broad runs ICE'd on 14
   contracts (e.g. `tuples_nested`, `arrays_immutable`, `devportal_arc4_types`,
   `abi_routing_contract`, `arc4_signature_two`, `arc4_validation`, `arc_56`,
   `avm_types_in_abi`, `lsig_args_complex*`, `typed_abi_call_*`,
   `awst_itxn_compose_hello`) with `attempt to add with overflow` at
   `puya/crates/puya-ir/src/validation/statically_failing_op.rs:217`, and
   `arc4_types_tuples` at `intrinsic_simplification.rs:1623`. Current backend snapshot:
   0 build failures.
3. **Concurrent harness interference (not backend).** Two simultaneous parity runs share
   `target/avm-puya-parity-target` and `target/test-out/puya_parity/<id>`; also
   `cargo-avm`'s `collect_teal_outputs` copies every matching artifact from the shared
   profile dir into each out-dir, making concurrent runs race on missing TEAL. Use an
   isolated target/out-dir or serialize runs.
4. **Current status:** 340/340 compiled, 0 manifest failures under the current manifest;
   the latest cutover full test passed. Our gap changes intentionally optimize away some
   legacy-shaped required ops (see above), so old assertions must stay updated.

## Benchmark Results

### Bytecode benchmark integration test (`bytecode_benchmarks.rs`, current tree)

| Contract / Fixture | rust-avm Bytes | TEAL Ops | Budget | Puya Est (~B) |
|---|---:|---:|---:|---:|
| `hello_arith` | 24 B | 12 | <= 40 B | ~35 B |
| `counter_arc4` | 188 B | 94 | <= 550 B | ~430 B |
| `while_loop_sum` | 35 B | 18 | <= 65 B | ~55 B |
| `packed_struct` | 112 B | 67 | <= 250 B | ~230 B |
| `sdk_storage_intrinsics` | 84 B | 47 | <= 230 B | ~220 B |
| `mut_ref_copy_in_out` | 104 B | 46 | <= 160 B | ~150 B |
| `icf_monomorph` | 33 B | 15 | <= 45 B | ~45 B |

All 7 benchmark fixtures pass their size budgets.

### Full parity corpus (340 contracts; 296 with Puya `out_O2` `.stats.txt`)

| Metric | rust-avm (current) | Puya O2 (paired 296) | rust-avm legacy baseline | Notes |
|---|---:|---:|---:|---|
| All 340 approval bytes | 119,281 B | — | 96,120 B | +23,161 B vs legacy |
| All 340 TEAL ops | 64,970 | — | 50,718 | +14,252 ops vs legacy |
| Paired bytes (296) | 105,302 B | 101,782 B | 84,447 B | **+3,520 B / +3.5% vs Puya** (legacy was −17,335 B / −17.1% vs Puya) |
| Paired TEAL ops (296) | 57,309 | 49,338 | 44,394 | **+7,971 / +16.2% vs Puya** |

The gap passes in this task reduced the earlier snapshot from **128,406 B / 68,331 ops**
(paired: 113,863 B / 60,031 ops, +11.9% bytes / +21.7% ops vs Puya) to the current
**119,281 B / 64,970 ops** — a net **−9,125 B / −3,361 ops** across the corpus.

### Representative contracts

| Contract | rust-avm Bytes | rust-avm Ops | Puya O2 Bytes | Puya O2 Ops | Legacy Bytes |
|---|---:|---:|---:|---:|---:|
| `reg_concat_fold_overflow` | 47 | 28 | 5026 | 17 | 45 |
| `reg_op_variant_extract` | 4 | 2 | 4 | 2 | 4 |
| `reg_op_variant_substring` | 4 | 2 | 4 | 2 | 4 |
| `reg_op_variant_replace` | 4 | 2 | 539 | 9 | 4 |
| `arc4_encode_decode` | 101 | 45 | 4 | 2 | 9 |
| `tuples_nested` | 2770 | 1753 | 1391 | 766 | 1656 |
| `arc4_dynamic_arrays` | 2247 | 1178 | 1064 | 443 | 872 |
| `large_box_nested_item` | 2493 | 1607 | 1393 | 852 | 1910 |
| `arrays_immutable` | 5233 | 3295 | 4235 | 2598 | 4549 |
| `mutable_call_me` | 1418 | 869 | 414 | 204 | 718 |
| `arrays_static_size` | 1818 | 1236 | 1206 | 794 | 1608 |
| `examples_box_storage` | 3864 | 2301 | 3292 | 2051 | 3579 |
| `awst_native_array` | 568 | 306 | 93 | 25 | 90 |
| `arc4_numeric_comparisons` | 302 | 165 | 4 | 2 | 4 |
| `primitives_stubs_bytes` | 305 | 172 | 49 | 12 | 49 |
| `typed_abi_call_logger` | 1856 | 1157 | 1430 | 878 | 1425 |
| `arc4_types_tuples` | 272 | 149 | 4 | 2 | 4 |
| `arc4_types_mutable_params` | 275 | 167 | 4 | 2 | 4 |
| `abi_routing_contract` | 1641 | 979 | 1838 | 1153 | 1485 |
| `arc4_types_array` | 624 | 372 | 465 | 237 | 367 |
| `examples_calculator` | 229 | 114 | 247 | 126 | 225 |

Notable gap-pass wins: `reg_concat_fold_overflow` −4,979 B vs Puya O2 (and legacy-parity
45→47 B), `reg_op_variant_extract/substring` 310→4 B, `reg_op_variant_replace`
539→4 B, plus ~20–100 B reductions on ARC4 routers/tuples/arrays from `match` folding.

## Remaining Regressions — Actionable Findings (outside gap.rs)

1. **Forced `inline = Some(false)` for every non-annotated function (RESOLVED in
   Phase 4/5 cutover).**
   - File: `crates/rustc_codegen_avm/src/puya_backend/lower.rs`, around line 1067
     (`let inline = match inline_hint(tcx.codegen_fn_attrs(instance.def_id()).inline) { Some(true) => Some(true), _ => Some(false) };`).
   - Every `InlineAttr::None | Hint` function is marked `inline = Some(false)`, which
     disables Puya's inliner and interprocedural constant propagation. Legacy only
     populated `no_inline_fns` for `InlineAttr::Never`.
   - Evidence: `arc4_types_tuples` (272 B vs Puya 4 B) still emits `callsub eq_6` /
     `eq_8` on all-constant arguments; `arc4_numeric_comparisons` (302 vs 4 B) emits
     `callsub check_*`; `awst_native_array` (568 vs 93 B) emits `callsub
     static_array_push_14/concat_6/pop_23`; `primitives_stubs_bytes` (305 vs 49 B) and
     `arc4_types_mutable_params` (275 vs 4 B) show the same pattern. These are also the
     bulk of top regressions (`tuples_nested`, `arc4_dynamic_arrays`,
     `large_box_nested_item`, `arrays_immutable`, `mutable_call_me`,
     `examples_box_storage`).
   - Resolution: `inline_hint` now maps `InlineAttr::None | Hint` to `None` (Puya
     auto-inline heuristic), keeping `Some(false)` only for `InlineAttr::Never`.
2. **`bytes_eq` / `bytes_ne` intrinsic op mapping changed semantics (RESOLVED in
   Phase 4/5 cutover).**
   - File: `crates/rustc_codegen_avm/src/puya_backend/intrinsics.rs` lines 704–705 map
     `"bytes_eq"`/`"bytes_ne"` to `AVMOp::EqBytes`/`NeqBytes` (`b==`/`b!=`, BigUint
     numeric ≤64-byte), whereas legacy `src/intrinsics.rs` lines 472–473 emitted
     `TealOp::Eq`/`TealOp::Ne` (polymorphic exact `==`/`!=`).
   - Effects: >64-byte `Bytes` comparisons produce statically-failing-op warnings
     (`biguint constant operand exceeds 512 bits`) and trap at runtime if reached;
     variable-length byte numeric equality also differs from exact byte equality.
     `reg_op_variant_extract`/`substring`/`replace` were only rescued by gap constant
     folding; non-constant >64-byte byte comparisons remain wrong.
   - Resolution: map `bytes_eq` → `AVMOp::Eq`, `bytes_ne` → `AVMOp::Neq`; explicit
     `b_eq`/`b_ne` intrinsic mappings remain on `EqBytes`/`NeqBytes`.
3. **Router / equality dispatch chain folding is now handled by gap.rs, but keep it
   reviewed.** `fold_eq_chains_to_match` converts the lowered
   `const block -> compare block -> conditional branch` chains into
   `IrNodeKind::Switch` (Puya emits `match` + `pushbytess`/`pushints`). It handles the
   MIR-lowering 3-block shape and preserves state-key validation; for `EqBytes` (`b==`)
   chains it only folds 4-byte method-selector constants to avoid changing BigUint
   numeric-equality semantics. If `bytes_eq` is fixed to `Eq` in item 2, the pass will
   automatically fold those chains via exact `Eq`.
4. **Remaining non-inline-related gaps to re-check after item 1:** `lsig_args_complex`
   (1271 vs 858 B), `arc_56` (1254 vs 879 B), `storage_state_mutations` (965 vs 650 B),
   `storage_local_map_account_struct` (639 vs 364 B), `reg_box_read_forwarding`
   (1197 vs 923 B). These likely mix non-inlined SDK helpers with Puya optimizer
   differences; after fixing inline hints, re-run `compare.py` and only add new gap
   passes if regressions persist.
5. **Entry trampoline / ICF / crypto:** no major remaining regression attributable to
   entry trampoline in the benchmark fixtures (`hello_arith` 24 B, etc.); ICF unit tests
   and crypto fold are active, and `pipeline.rs:249` already calls
   `super::gap::run_gap_passes(program)` before the first `optimize_program_ir`.
   Optional hook request: if future inlining exposes additional `Sha512` comparisons or
   `Itob`/`Bzero`/`Concat` hash origins after Puya's first optimize pass, call
   `gap::fold_crypto_intrinsics(program)` once after the first
   `optimize_program_ir` (Puya itself folds `Sha256`/`Sha512_256`/`Sha3_256`/`Keccak256`
   on literal constants after inlining, so this is only an optimization hook, not
   required for correctness).

## Changes in `gap.rs` (Phase 3E)

All functions are pure over `puya_ir::Program` and already wired through
`run_gap_passes` (no `pipeline.rs` edit needed):

- **Constant folding expanded** (`fold_crypto_intrinsics` / `ConstEvaluator`):
  - Retains SHA-256/SHA-512-256/SHA3-256/Keccak-256 folding, standalone `Sha512`
    preservation, comparison-only `Sha512` folding, and `Itob`/`Bzero` origin
    preservation.
  - Added safe constant folding for `Concat` (literal origins only), `Extract`,
    `Extract3`, `Substring`, `Substring3`, `Replace2`, `Replace3`, `Len`, `Getbyte`,
    `Getbit`, `ExtractUint16/32/64`, and `Btoi`, with trap/bounds guards and
    `literal`-origin tracking so `Itob`/`Bzero` bytes are never expanded into wide
    literals. Integer-result ops (`Len`, `Getbyte`, `Getbit`, `ExtractUint*`, `Btoi`)
    fold even from `Itob`/`Bzero` origins.
  - Def resolution now uses unique-definition sites only (avoids unsound folding on
    coalesced/reassigned registers).
- **Zero-byte constant recovery** (`rewrite_zero_constants_to_bzero`):
  rewrites all-zero `BytesConstant` length 2..=4096 into `AVMOp::Bzero(len)` so Puya
  does not materialize huge zero buffers into bytecode; recursively skips state/box
  key positions and key-defining registers so constant-key validation still works.
- **Equality chain → `Switch`/`match` folding** (`fold_eq_chains_to_match`):
  folds single-predecessor `scrutinee == const` dispatch chains (handling the lowered
  3-block constant/compare/test shape and direct literal compare blocks) into a
  `Switch` terminator, preserves CFG predecessors, skips phis, duplicate cases, shared
  blocks, and `EqBytes` chains whose constants are not 4-byte selectors.
- **ICF** (`fold_identical_subroutines`) unchanged in behavior, still useful and
  tested for inline/no-inline and recursive alpha-equivalence.
- **Tests:** 15 gap unit tests pass (added zero-bzero/key-preservation, constant
  slicing/replace/comparison folding, integer folds on Bzero/Itob origins,
  non-unique-def rejection, and equality-chain match folding). `cargo test --offline
  -p rustc_codegen_avm` passes 47/47; clippy `-p rustc_codegen_avm --all-targets -D
  warnings` is clean.
