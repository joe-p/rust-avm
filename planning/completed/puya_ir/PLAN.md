# Puya IR Migration Plan (`MIR -> Puya IR -> Puya backend`)

## Status & Decisions

Replace `crates/avm-teal-ir` and its custom lowering/emission pipeline with the Rust Puya
crates vendored in the `puya/` submodule (`puya-common`, `puya-ir`, `puya-mir`, `puya-teal`,
`puya-ussemble`). **Status: complete (Phases 0–5).** Final verification and parity results are recorded below.

Decisions:

| Decision | Choice |
|---|---|
| IR granularity | Scalar Puya IR (`uint64`/`bool`/`bytes` registers) + `IrNodeKind::Intrinsic { op: AVMOp, immediates, args }` for AVM/SDK intrinsics. Keep MIR-level SROA/ARC-4/box layout in `rustc_codegen_avm`; promote selected ops to richer Puya nodes later only when beneficial. |
| Optimization policy | Always run Puya `optimization_level = 2` by default, overridable with `AVM_PUYA_OPT_LEVEL`. Run `optimize_program_ir`, `destructure_ssa`, `puya-mir`, `puya-teal`, and `puya-ussemble`. |
| Migration strategy | Completed: kept the legacy `avm-teal-ir` pipeline temporarily selectable (`AVM_TEAL_BACKEND=legacy|puya`) during bring-up, switched the default to `puya` in Phase 4, and deleted the legacy path/crate/toggle in Phase 5. |
| Final status (Phase 5) | Default and only backend is `puya` (`rustc_codegen_avm/src/puya_backend/`). `crates/avm-teal-ir/`, legacy MIR lowering (`src/lower.rs` body; shared entry/helpers remain), legacy `src/intrinsics.rs`, and `AVM_TEAL_BACKEND` selection were removed. `AVM_PUYA_OPT_LEVEL` remains (default `2`). |
| Pinned `puya` submodule | `24c0633d1054e5a8e4b8ce373dc28f19cd5e0cf8` (`git -C puya rev-parse HEAD`; clean working tree, recorded in Phase 5). |
| Puya submodule changes | Small generic additions (e.g. reusable SSA/IR builder helpers or pass APIs) are allowed on the fork branch; rustc-specific lowering stays in `rustc_codegen_avm`. |
| Entry points/scope | One `puya_ir::Program` per approval/clear/logicsig entry. Keep existing rustc MIR validation and `arc56.rs` metadata emission (template-var collection adapted). |
| Licensing note | `puya` crates are `AGPL-3.0-or-later`; linking them into `rustc_codegen_avm` changes combined distribution obligations. |

## Target Pipeline

```text
rustc MIR
  -> rustc_codegen_avm (analysis, SROA, ARC-4/box layout, intrinsic mapping)
  -> puya_ir::Program (SSA, AVMOps as Intrinsic nodes)
  -> rust-avm gap passes (ICF, crypto constant folding, ...)
  -> puya_ir::optimize::optimize_program_ir (O2)
  -> puya_ir::destructure::destructure_ssa
  -> puya_ir::validation::validate_program
  -> puya_mir::program_ir_to_mir
  -> puya_teal::mir_to_teal
  -> puya_teal::emit_teal
  -> puya_ussemble::assemble_program (debug info/source map, template vars)
```

## Parallelization Map

| Workstream | Depends on | Can run in parallel with | Notes |
|---|---|---|---|
| Phase 0: deps/workspace/toggle | none | `cargo-avm` test helper cleanup | Dependency wiring must land before any new code compiles. |
| Phase 1: IR builder + pipeline skeleton | Phase 0 | — | API foundation; freeze builder/trait surface before Phase 2 fans out. |
| Phase 2A: MIR scalar/place/rvalue lowering | Phase 1 | 2C (control flow), 2D (intrinsics), 2E (source spans), 2F (ARC-56 template vars) | Touches core `lower.rs` modules; split into modules if parallelizing 2A/2B/2C. |
| Phase 2B: Aggregates/layout/SROA/`&mut` | Phase 1 + 2A place API | 2D, 2F | Land incrementally as 2A APIs stabilize. |
| Phase 2C: Control flow/calls/returns/inlining | Phase 1 | 2A, 2D, 2F | Can start on block/call builder APIs before all 2A ops exist. |
| Phase 2D: `intrinsics.rs` -> `AVMOp` mapping | Phase 1 builder API | 2A, 2B, 2C, 2F | Mostly independent file/table mapping; good parallel lane. |
| Phase 2E: Source locations/comments/assert flags | Phase 1 + node emitters | 2D, 2F | Fetch/add spans as emitters land; or thread location helper centrally. |
| Phase 2F: ARC-56 template-var scan | Phase 1 / IR `TemplateVar` nodes | 2A–2E | Independent of backend pipeline internals. |
| Phase 3A: Pipeline orchestration/options/entry modes | Phase 1 | 3B, 3C, 3D, 3E | Basic runner needed to test all other Phase 3 work. |
| Phase 3B: Validation & diagnostics parity | Phase 3A | 3C, 3D, 3E, 3F | Can build synthetic-IR tests before full Phase 2 completes. |
| Phase 3C: Source map/debug info emission | Phase 3A | 3B, 3D, 3E, 3F | Can use synthetic programs and `puya_ussemble` assembled output. |
| Phase 3D: Template vars/autosalt/AVM version/ARC-56 integration | Phase 3A, 2F | 3B, 3C, 3E, 3F | Metadata-only; independent of optimization passes. |
| Phase 3E: Gap passes (ICF, crypto fold, parity fixes) | Phase 1 + 3A | 3B, 3C, 3D, 3F | Can start on synthetic IR; final tuning needs full Phase 2 corpus. |
| Phase 3F: Error/assert/panic/return semantics | Phase 3A + 2C | 3B, 3C, 3D, 3E | Verify explicit-check preservation and diagnostics. |
| Phase 4: Default cutover, snapshots, LocalNet/parity | Phases 2–3 | Snapshot regeneration by fixture group; LocalNet vs parity benchmarks vs validation fixes | Validation/parity benchmark runs are independent once default builds. |
| Phase 5: Delete `avm-teal-ir` & docs cleanup | Phase 4 | Docs/AGENTS updates vs lockfile/metadata cleanup | Final cleanup after no tests need legacy toggle. |

---

## Phase 0 — Workspace, Dependencies & Temporary Toggle

**Goal:** Wire the Puya crates into the host workspace without changing emitted output yet, and
introduce a way to select the new backend during bring-up.

**Depends on:** none  
**Parallelizable:** `cargo-avm` test-helper cleanup can proceed alongside dependency wiring.

### Tasks

- [x] Add path dependencies in `crates/rustc_codegen_avm/Cargo.toml` to:
  - [x] `puya/crates/puya-common`
  - [x] `puya/crates/puya-ir`
  - [x] `puya/crates/puya-mir`
  - [x] `puya/crates/puya-teal`
  - [x] `puya/crates/puya-ussemble`
  - [x] Do **not** add `puya-awst` or `puya-compiler`.
- [x] Add `puya` to root `Cargo.toml`'s `workspace.exclude` so the submodule's own workspace
      resolves independently; update and commit `Cargo.lock`.
- [x] Record/pin the `puya` submodule commit used for the migration (`24c0633d1054e5a8e4b8ce373dc28f19cd5e0cf8`).
- [x] Add backend selection plumbing in `rustc_codegen_avm`:
  - [x] `AVM_TEAL_BACKEND=legacy|puya` (default `legacy` during bring-up; default switched to `puya` in Phase 4, then removed entirely in Phase 5).
  - [x] `AVM_PUYA_OPT_LEVEL` (default `2`).
- [x] Create compile-ready module skeletons for the new IR builder/pipeline (details filled in
      Phases 1–3).
- [x] Move `decode_pc_mappings` usage out of `crates/cargo-avm/tests/teal_snapshots.rs` into a
      test-local helper (or small test utility module) so `cargo-avm` no longer needs a
      dev-dependency on `avm-teal-ir`.
- [x] Verify host build offline dependency resolution with the new path dependencies and commit
      the lockfile.

### Exit criteria

- [x] `cargo +nightly-2026-12-27 build` and `cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings` pass.
- [x] `cargo +nightly-2026-12-27 test --offline` passes with the legacy path still selected by default.
- [x] `cargo metadata` shows the Puya crates as path dependencies with no nested-workspace conflict.
- [x] `crates/cargo-avm` tests compile without depending on `avm-teal-ir`.
- [x] Pin/lockfile changes are committed and reproducible.

---

## Phase 1 — Puya IR Builder & Backend Pipeline Skeleton

**Goal:** Establish a reusable Puya IR/SSA construction layer and a complete
IR → TEAL/source-map pipeline that can be exercised on small synthetic programs and a minimal
MIR subset.

**Depends on:** Phase 0  
**Parallelizable:** none initially; freeze the builder/emitter API at the end so Phase 2 lanes can
fan out.

### Tasks

- [x] Define scalar IR type/value abstractions:
  - [x] Rust scalar/AVM slot -> `puya_ir::IrType` mapping (`uint64`, `bool`, `bytes`).
  - [x] Helpers for constants (`UInt64Constant`, `BytesConstant`, `AddressConstant`,
        `MethodConstant`, `TemplateVar`) and comments/assert flags.
  - [x] Value/register/node wrapper helpers so lowering works with values rather than a TEAL
        operand stack.
- [x] Implement generic block/SSA construction helpers (prefer a small generic addition in
      `puya-ir::builder`; otherwise keep in `rustc_codegen_avm`):
  - [x] Register/version allocation (`Register::new`, `new_register`).
  - [x] Variable read/write, phi insertion, block sealing/activation, predecessor wiring.
  - [x] `Assignment` (including multi-target results), `InvokeSubroutine`,
        `ConditionalBranch`, `Goto`, `Switch`, `GotoNth`, `SubroutineReturn`, `ProgramExit`,
        `Fail`.
- [x] Implement `puya_ir::Program` construction skeleton:
  - [x] Entry discovery and call-graph/subroutine collection.
  - [x] `ProgramKind`, `main`/subroutine parameters and explicit returns, stable IDs/labels.
  - [x] AVM version, autosalt, slot-allocation strategy/reserved scratch slots.
  - [x] Inline hints (`#[inline(always)]`/`#[inline(never)]` -> `Some(true/false)`).
- [x] Implement source-location conversion from rustc `Span` to
      `puya_common::SourceLocation` (including end line/column), while retaining the original
      remapped path string for source-map output.
- [x] Implement the Puya pipeline runner:
  - [x] Build `PuyaOptions` (`optimization_level`, `target_avm_version`, output flags off) and
        `IrCompileContext` / `ProgramMirContext` / `TealContext` / `CompileContext`.
  - [x] Run `optimize_program_ir` (plus `lower_aggregate_nodes_with_context` if needed) and
        `destructure_ssa`.
  - [x] Run `puya-ir` validation.
  - [x] Run `program_ir_to_mir`, `mir_to_teal`, `emit_teal`, and `assemble_program`.
  - [x] Map `PuyaError` and logged validator/pass errors to rustc `dcx` diagnostics with spans;
        drain logging contexts deterministically.
- [x] Port a minimal MIR lowering path sufficient for a simple scalar entry function:
  - [x] Arguments/return slots, constants, scalar binary/unary/compare/cast ops.
  - [x] `Assign`/`Use`, `Assert`, `Goto`/`Branch`/`Return`.
- [x] Add tests that construct a small `puya_ir::Program` by hand and run the entire backend
      pipeline to TEAL (plus source-map/assembly smoke checks).
- [x] Wire `AVM_TEAL_BACKEND=puya` to the new runner while keeping `legacy` default.

### Exit criteria

- [x] Synthetic Puya IR test program passes optimize → destructure → MIR → TEAL → assemble in
      unit/integration tests.
- [x] `AVM_TEAL_BACKEND=puya` compiles at least one simple fixture (e.g.
      `examples/hello_arith` or a minimal `tests/fixtures/*` entry) to TEAL accepted by `algod`.
- [x] Errors from Puya passes become rustc diagnostics with a source span; no panics on malformed
      IR paths covered by tests.
- [x] Legacy path remains default with existing snapshots unchanged.
- [x] Build, clippy, and tests pass with the new module skeleton integrated.

---

## Phase 2 — Full MIR → Puya IR Lowering

**Goal:** Port all existing MIR lowering behavior to value-based Puya IR SSA emission, preserving
layouts, SROA, ARC-4/storage/box semantics, and diagnostics.

**Depends on:** Phase 1 (builder API frozen)  
**Parallelizable:** after Phase 1, split into lanes:
- **2A** (core scalar/place/rvalue lowering),
- **2B** (aggregates/layout/SROA/`&mut`),
- **2C** (control flow/calls/returns),
- **2D** (`intrinsics.rs` AVMOp mapping — mostly independent),
- **2E** (source spans/comments/assert flags),
- **2F** (ARC-56 template-var scan — independent).

### Tasks

#### 2A — Core MIR statements, rvalues, operands, places

- [x] Port `FnLowerCtx` place resolution (`resolve_place`, borrow-alias expansion, SROA field
      slicing, enum downcasts, packed-field offsets, byte-index places) to value-based
      emission.
- [x] Port read/write helpers (`emit_operand`, `emit_read_resolved`,
      `emit_write_resolved_from_stack`) to consume/produce Puya IR values/registers.
- [x] Lower MIR statements: `Assign`, `SetDiscriminant`, `Intrinsic(Assume)`, ignored storage/nop
      statements.
- [x] Lower MIR rvalues/operands: `Use`, `BinaryOp`, `UnaryOp`, checked arithmetic,
      `Cast`, `Ref`/`AddressOf`/`Borrow` aliases, aggregate construction, repeats, constants
      (including niche-packed/enum/promoted constants).
- [x] Lower MIR terminators covered by 2A: `Return`, `Unreachable`, `Assert`, `Drop`, panics.

#### 2B — Layouts, aggregates, borrows, `&mut`

- [x] Preserve SROA aggregate, enum, packed-struct, transparent-newtype, and scalar-byte layouts.
- [x] Preserve checked-arithmetic tuple fusion and flag/assert elision.
- [x] Preserve panic-doomed block collapsing.
- [x] Preserve `&T` borrow aliases and `&mut` copy-in/copy-out lowering across calls, including
      nested field/element mutations.
- [x] Preserve constant byte slices / promoted `&'static T` / packed constant layout decoding.
- [x] Preserve static-byte/ARC-4/storage/box intrinsic sequences that are currently emitted as
      small multi-op lowering patterns.

#### 2C — Control flow, calls, subroutines

- [x] Lower `Goto`, `SwitchInt` (dense `Switch` table, sparse comparisons, bool/zero fast paths),
      and `Branch` lowering to Puya blocks/terminators.
- [x] Lower direct Rust calls to `InvokeSubroutine`:
  - [x] Call graph discovery/labels/sanitization and stable subroutine IDs.
  - [x] Argument slot passing, normal return + `&mut` copy-out ordering/writebacks.
  - [x] Recursion and `#[inline(always)]`/`#[inline(never)]` semantics.
  - [x] Panicking/fmt-helper calls and diverging calls.
  - [x] Intrinsic calls (see 2D).
- [x] Preserve explicit/implicit return ordering expected by `puya-mir` and `puya-teal`.

#### 2D — SDK intrinsics (parallel once Phase 1 API exists)

- [x] Replace `TealBlock`/`TealOp` emission in `intrinsics.rs` with Puya IR
      `Intrinsic { op: AVMOp, immediates, args }` construction.
- [x] Map every existing intrinsic name to `puya_ir::AVMOp` + `IntrinsicImmediate`:
  - [x] txn/gtxn/gaid/global/block/arg/template ops
  - [x] byte/bit/int/biguint/arithmetic/crypto ops
  - [x] state/local/box/app_box/optimized ops
  - [x] inner transaction ops and itxn field aliases
  - [x] abi/helper/substring/extract special sequences
- [x] Preserve multi-return intrinsic assignment lists (e.g. `app_global_get_ex`,
      `divmodw`, `asset_holding_get`).
- [x] Preserve `intrinsic_skips_arg`, diverging intrinsic handling, constant-argument folding
      helpers (e.g. immediate `txna`/`extract` selection, template vars).
- [x] Ensure intrinsic result types match `AVMOp` variant signatures or provide explicit types
      where rust-avm uses an AVM overload.

#### 2E — Spans, comments, explicit checks (parallel once emitters exist)

- [x] Attach source locations/comments to all emitted Puya IR nodes and terminators consistently
      with existing lowering spans.
- [x] Preserve `Assert`/`Fail` `explicit` flags and messages so Puya passes keep the
      explicit-check invariant.
- [x] Ensure deterministic block/register ordering for reproducible TEAL/snapshots.

#### 2F — ARC-56 template variables (parallel)

- [x] Replace `TealOp::TemplateInt/Bytes` scanning in `collect_template_vars` with Puya IR
      `TemplateVar` node scanning (or shared metadata) while keeping ARC-56 JSON identical.
- [x] Verify template var types (`AVMUint64`/`AVMBytes`) and key prefix strips (`TMPL_`).

### Exit criteria

- [x] All existing snapshot fixtures and examples compile with `AVM_TEAL_BACKEND=puya` (except
      documented intentionally changed output/unsupported paths).
- [x] Legacy vs Puya backend semantic parity verified on structs, enums, packed structs, loops,
      recursion, `&mut`, storage/box/ARC-4 fixtures, and SDK intrinsics.
- [x] No legacy stack-manipulation (`Dig`/`Swap`/`Cover` etc.) emission remains in MIR lowering;
      such operations are generated solely by the Puya backend.
- [x] `#[inline(always)]`, `#[inline(never)]`, recursion, panic collapsing, and `Assert` messages
      behave correctly.
- [x] `cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings` and
      `cargo +nightly-2026-12-27 test --offline` pass (with legacy default or puya selected).

---

## Phase 3 — Puya Backend Integration & Parity Features

**Goal:** Make the Puya backend feature-complete for rust-avm output: validation, source maps,
template metadata, inline/entry behavior, and gap passes replacing lost `avm-teal-ir` features.

**Depends on:** Phase 1 for pipeline/synthetic tests; full Phase 2 for corpus verification  
**Parallelizable:** 3B, 3C, 3D, 3E, 3F can run largely in parallel once Phase 3A runner exists
(using synthetic IR where full lowering is not ready).

### Tasks

#### 3A — Pipeline orchestration/options

- [x] Finalize `PuyaOptions` mapping: O2 default, `AVM_PUYA_OPT_LEVEL`, AVM version per
      contract/logicsig, `optimizations_override` hook if a Puya pass needs disabling.
- [x] Map approval/clear/logicsig entries to `ProgramKind`, `main`, and mode-specific behavior.
- [x] Verify entry/trampoline behavior, `return` lowering, `autosalt` pragma behavior for
      AVM v11–v13, and reserved scratch slot propagation.
- [x] Run required Puya stages in the correct order:
      optimize → (aggregate lowering if used) → optimize → destructure → validate → MIR → TEAL →
      assemble.

#### 3B — Validation & diagnostics parity

- [x] Run existing rust-avm MIR validation plus `puya-ir` `validate_program`.
- [x] Port any validation checks that currently live only in `avm-teal-ir/validate.rs`
      (e.g. static mode restrictions and box/state key length checks) into rust-avm IR/MIR
      validation if Puya validators do not cover them.
- [x] Map Puya validator logs/errors (run mode, min AVM version, itxn result fields,
      slot reservation, infinite loops, statically failing ops) to rustc diagnostics with
      spans and expected substrings.
- [x] Keep `crates/cargo-avm/tests/validation_errors.rs` passing for both backends during the
      transition.

#### 3C — Source maps / debug info

- [x] Emit `.teal.map` from `puya_ussemble::assemble_program` debug info (PC-indexed Source Map
      v3 Base64-VLQ) instead of `avm-teal-ir` PC-span scanning.
- [x] Preserve expected `"file"`, `"sources"`, line/column encoding, and remapped/relative path
      format (`src/lib.rs` style) or update tests intentionally.
- [x] Update `teal_snapshots` source map assertions/decoder for the new emission.
- [x] Verify debug info matches assembled bytecode PCs for v11–v13 op widths.

#### 3D — Template variables, autosalt, AVM version, ARC-56

- [x] Gather template vars/types from IR `TemplateVar` nodes or assembled output for ARC-56.
- [x] Preserve AVM version and autosalt selection per entry; verify `#pragma` output.
- [x] Keep ARC-56 JSON byte-for-byte/structurally identical for all fixtures.

#### 3E — Gap passes for lost `avm-teal-ir` features (parallel)

- [x] Add an ICF pass on `puya_ir::Subroutine`s (canonical structural comparison, target rewrite,
      preserve `#[inline(never)]`) so `icf_monomorph` still folds identical monomorphizations.
- [x] Adapt `crypto_fold` (constant `Sha256`/`Sha512_256`/`Sha3_256`/`Keccak256`, comparison-only
      `Sha512`, preserving `Itob`/`BZero`/literal concat origins) as a Puya IR prepass or small
      `puya-ir` addition.
- [x] Use parity/bytecode benchmarks to identify remaining optimizer gaps previously handled by
      `avm-teal-ir` (symbolic slice reconstruction/SCCP, box/global-state CSE, entry trampoline,
      etc.) and implement only the needed targeted passes/hooks.
- [x] Document any Puya `optimizations_override` exclusions required for correctness or size (none required; all Puya passes run with the configured optimization level).

#### 3F — Error/assert/panic/return semantics (parallel)

- [x] Verify `Fail`/`Err`, `Assert`, `ProgramExit`, panic collapsing, and diverging intrinsic
      paths.
- [x] Ensure explicit condition checks are never removed by Puya optimization/destructuring/TEAL
      passes (mirror existing invariant checks).
- [x] Confirm recursion/`no_inline` subroutine retention across Puya passes.

### Exit criteria

- [x] `AVM_TEAL_BACKEND=puya` builds all fixtures/examples and emits TEAL accepted by `algod`.
- [x] `.teal.map` files are valid Source Map v3 with expected source/line mappings.
- [x] ARC-56 outputs match legacy output across fixtures.
- [x] `validation_errors` pass under both backends during transition.
- [x] ICF/crypto-fold/parity regressions are fixed or documented with benchmark evidence.
- [x] Explicit checks preserved; inline/no-inline behavior matches expectations.
- [x] Build/clippy/tests pass with `AVM_TEAL_BACKEND=puya` used in local runs.

---

## Phase 4 — Default Cutover, Snapshots & Verification

**Goal:** Make Puya the default backend, regenerate expected outputs, and validate correctness and
size parity against `algod`/LocalNet and Puya `O2`.

**Depends on:** Phases 2 and 3  
**Parallelizable:** once default builds, split snapshot regeneration by fixture group, LocalNet
verification, validation/error test fixes, and parity/bytecode benchmark runs.

### Tasks

- [x] Switch the default backend to `puya` (keep legacy toggle only for the final comparison
      window).
- [x] Regenerate `tests/snapshots/*.snap` intentionally:
  - [x] Inspect representative diffs before accepting.
  - [x] Update tests that encode legacy optimizer shape (e.g. ICF/subroutine naming/instruction
        counts) where the new output is correct.
  - [x] Update source-map fixture helper/assertions.
- [x] Run `cargo +nightly-2026-12-27 test --offline` across all workspace tests.
- [x] Run LocalNet/`algod` verification on emitted TEAL (at minimum representative contract,
      struct/box/ARC-4 fixtures, and logicsigs) via `tests/localnet/verify_teal.sh` and
      `/v2/teal/compile`.
- [x] Run full Puya parity comparison (`cargo test -p cargo-avm --test puya_parity`, or
      `PUYA_PARITY_FILTER=...` first; the former `compare.py` script was removed in Phase 5) and
      record assembled bytecode size, instruction count, and LocalNet opcode budget versus
      `tests/references/puya/**/out_O2/*.teal`.
- [x] Fix any high-impact parity regressions surfaced by benchmarks (loop back to Phase 3E).
- [x] Verify debug/release and `cargo-avm build --offline` contract builds.
- [x] Document new backend env vars/pipeline in `AGENTS.md` and relevant planning docs.

### Exit criteria

- [x] Default backend is `puya`; `cargo +nightly-2026-12-27 build`,
      `cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings`, and
      `cargo +nightly-2026-12-27 test --offline` all pass.
- [x] All generated `.teal` passes `algod` compilation; LocalNet execution checks pass.
- [x] Puya parity benchmark results are recorded; no unexplained major size/runtime regressions.
- [x] Snapshots regenerated and reviewed; deterministic outputs.
- [x] ARC-56 output preserved; template vars/source maps verified.
- [x] Legacy backend is no longer needed by default tests (`AVM_TEAL_BACKEND` was only used for
      the temporary comparison window and was removed in Phase 5).

---

## Phase 5 — Remove Custom TEAL IR & Cleanup

**Goal:** Delete `avm-teal-ir` and the legacy pipeline, clean references, and verify the final
architecture.

**Depends on:** Phase 4  
**Parallelizable:** docs/AGENTS updates can run alongside lockfile/metadata cleanup and optional
upstreaming of Puya helpers.

### Tasks

- [x] Delete `crates/avm-teal-ir/` and remove it from root workspace members and dependencies
      (`rustc_codegen_avm`, `cargo-avm`).
- [x] Remove the legacy lowering/emission path and obsolete `AVM_TEAL_BACKEND` switch (or leave
      only a no-op/puya-only setting if documented).
- [x] Remove stale references in `AGENTS.md`, `planning/completed/puya_parity/*`, `planning/completed/initial_plan/*`,
      and any docs/comments describing `avm-teal-ir`.
- [x] Ensure `avm-sdk`/`avm-macros` remain free of external crates and `--offline` contract
      builds still work.
- [x] Update `Cargo.lock`; verify `cargo metadata` and pinned `puya` submodule state.
- [x] If generic helpers/pass APIs were added to the `puya` submodule, ensure they are committed
      cleanly on the fork branch and record the commit (pinned at `24c0633d1054e5a8e4b8ce373dc28f19cd5e0cf8`; working tree clean).
- [x] Run final verification suite.

### Exit criteria

- [x] No `avm-teal-ir` references remain in workspace build config/code.
- [x] Final architecture is `MIR -> Puya IR -> Puya backend` per docs/AGENTS.
- [x] Build, clippy, `cargo test --offline`, and `cargo-avm build --offline` examples pass.
- [x] `algod`/LocalNet verification and parity benchmarks pass on the final tree.
- [x] Working tree/docs are consistent and ready for review/commit.

## Final Verification & Parity (Phase 5 — complete)

- **Pinned `puya` submodule:** `24c0633d1054e5a8e4b8ce373dc28f19cd5e0cf8` (`git -C puya rev-parse HEAD`), `git -C puya status --short` clean (no submodule modifications needed for Phase 5).
- **Legacy removal:** `crates/avm-teal-ir/` deleted; removed from root workspace members and `rustc_codegen_avm` dependencies; `Cargo.lock` regenerated offline with no `avm-teal-ir` package; legacy `crates/rustc_codegen_avm/src/intrinsics.rs` deleted; `crates/rustc_codegen_avm/src/lower.rs` reduced to shared `CompiledAvmCrate`/`canonical_def_path`/`codegen_avm_crate` delegating directly to `puya_backend::lower::compile_avm_crate_puya`; `AVM_TEAL_BACKEND`/`TealBackend` selection removed (`AVM_PUYA_OPT_LEVEL` remains, default 2). No `avm-teal-ir` references remain in workspace code/build config; only intentional historical/migration notes remain in planning docs and `AGENTS.md`.
- **Final verification commands (all passing):**
  - `cargo +nightly-2026-12-27 build --offline` — passed.
  - `cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings` — passed (no warnings).
  - `cargo +nightly-2026-12-27 test --offline` — passed: `avm-macros` 4 tests, `cargo-avm` `bytecode_benchmarks` 1, `end_to_end` 1, `puya_parity` 1 (all 340 manifest contracts, 70.32s), `teal_snapshots` 18, `validation_errors` 15, `rustc_codegen_avm` unit tests 47 (gap/builder/intrinsics/pipeline/span/template_vars/validation), no failures.
  - `cargo +nightly-2026-12-27 metadata --offline --no-deps --format-version 1` — passed; `rustc_codegen_avm` depends only on path deps `puya-common`, `puya-ir`, `puya-mir`, `puya-teal`, `puya-ussemble`; workspace members are `rustc_codegen_avm`, `cargo-avm`, `avm-sdk`, `avm-macros`; `puya` excluded independently (no nested-workspace conflict).
  - `target/debug/cargo-avm build --offline` fresh builds of `examples/hello_arith` (approval TEAL + source map) and `examples/counter_arc4` (approval/clear TEAL + source maps + `arc56.json`) — passed. LogicSig emission (`*.lsig.teal` + `*.lsig.teal.map`) verified by parity contracts (e.g. `lsig_args_simple`).
  - **TestNet `algod` verification** (`ALGOD_URL=https://testnet-api.algonode.cloud tests/localnet/verify_teal.sh <teal>`) — all HTTP 200 compile OK: `counter_arc4.approval.teal`, `counter_arc4.clear.teal`, `packed_struct.approval.teal`, `sroa_structs_enums.approval.teal`, `sdk_storage_intrinsics.approval.teal`, `bytes_eq_long.approval.teal`, and Logicsig `lsig_args_simple.lsig.teal`.
  - **SDK/macros offline check:** `avm-sdk` depends only on path `avm-macros`; `avm-macros` has zero external dependencies; fresh `--offline` contract builds succeeded for both examples (and all parity/snapshot fixtures).
- **Parity results:** 340/340 parity contracts compiled with 0 manifest failures; across the 296 contracts paired against Puya `O2`, assembled approval bytecode was 97,040 B vs. Puya 101,782 B (−4.7%) with 53,374 vs. 49,338 TEAL ops (+8.2%). Inline hints use standard `InlineAttr` semantics (`None`/`Hint` → `None`, `Always` → `Some(true)`, `Never` → `Some(false)`), and `bytes_eq`/`bytes_ne` lower to polymorphic `AVMOp::Eq`/`Neq`.
- **Puya performance fixes:** `551421f0` replaces quadratic brute-force rotation search with meet-in-the-middle matching (same output) and uses `HashSet` lookups in SSA validation.
- **Further optimization:** 24c0633d removes the per-subroutine whole-`Program` clone in `optimize_program_ir` via a `SubroutineLookup` view (same output; cuts cold parity to ~10.5s).
