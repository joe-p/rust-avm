# Rust-to-AVM Direct Compiler (MIR → TEAL) — Architecture & Planning Spec

> **Migration note (Puya IR, Phase 5):** This document records the original direct MIR→TEAL architecture and its historical `avm-teal-ir` crate. The final implementation migrates `rustc_codegen_avm` to the vendored Puya IR/backend pipeline (`MIR -> puya_ir::Program -> gap passes -> Puya optimize/destructure/validate -> puya_mir -> puya_teal -> puya_ussemble`); `crates/avm-teal-ir/` and the legacy lowering path have been deleted. See [`planning/puya_ir/PLAN.md`](../puya_ir/PLAN.md) and [`planning/puya_ir/PARITY_REPORT.md`](../puya_ir/PARITY_REPORT.md). Original references below are kept for historical context.

## 1. Objective & Design Constraints
Build a pure-Rust, out-of-tree `rustc` codegen backend (`rustc_codegen_avm`) that compiles `#![no_std]` Rust directly from **MIR to Algorand AVM TEAL** (v11+), bypassing both LLVM and Puya.

### Core Goals
- **Bytecode Size Parity with Puya:** Emit compact TEAL (1–4 KB for typical contracts, well within AVM program size limits).
- **Zero Linear Memory Emulation:** Disallow `alloc` and raw pointer arithmetic. Replace `std` heap types (`String`, `Vec`, `Box`) with zero-overhead, AVM-native SDK types backed by AVM `bytes` and Box storage.
- **Idiomatic `no_std` Rust:** Retain Rust's type system, borrow checker, generics, enums, pattern matching, and `cargo` workflow.
- **AlgoKit Ecosystem Compatibility:** Emit `.approval.teal`, `.clear.teal`, ARC-56 JSON manifests, and optional VLQ source maps.

---

## 2. Workspace Layout (5-Crate Architecture)

```text
rust-avm/
├── rust-toolchain.toml          # Pinned nightly toolchain with rustc-dev & llvm-tools
├── targets/
│   └── avm-unknown-unknown.json # Custom no_std target spec
├── crates/
│   ├── cargo-avm/               # CLI build driver wrapping `cargo`
│   ├── avm-sdk/                 # no_std SDK: native types, storage, intrinsics
│   ├── avm-macros/              # Proc-macros: #[avm::contract], #[avm::method], ARC-4 router
│   ├── (removed) avm-teal-ir/   # Former pure-Rust typed TEAL IR/optimizer (superseded by puya/ crates)
│   └── rustc_codegen_avm/       # dylib implementing rustc CodegenBackend (MIR -> Puya IR -> Puya backend)
├── examples/
│   ├── hello_arith/             # Sample Phase 1 no_std arithmetic contract
│   └── counter_arc4/            # Sample Phase 3 ARC-4/56 contract (GlobalState, BoxMap, packed struct)
└── tests/
    ├── fixtures/                # Standalone #![no_std] .rs snapshot test fixtures
    ├── snapshots/               # insta TEAL output snapshot tests
    └── localnet/                # End-to-end algod compile & dryrun/execution tests
```

---

## 3. Component Specifications

### 3.1 Target Spec & Build Driver (`cargo-avm`)
- **`avm-unknown-unknown.json`:**
  - Derived from `wasm64-unknown-unknown` stripped down for AVM.
  - `os: "none"`, `env: ""`, `panic-strategy: "abort"`, `target-pointer-width: 64`, `dynamic-linking: true`, `dll-suffix: ".teal"`.
- **Toolchain:** Pinned to `nightly-2026-12-27` (`rustc 1.103.0-nightly`) in `rust-toolchain.toml` (`components = ["rustc-dev", "rust-src", "llvm-tools", "rustfmt", "clippy"]`) since `rustc_private` APIs are unstable.
- **Driver (`cargo-avm build`):**
  - Invokes `cargo build --target targets/avm-unknown-unknown.json -Z build-std=core -Z json-target-spec` with `RUSTUP_TOOLCHAIN` pinned to the configured nightly.
  - Sets `RUSTFLAGS="-Z codegen-backend=<path/to/librustc_codegen_avm.so> -Z always-encode-mir -Z unstable-options"` (plus `-Z inline-mir=yes` in release builds, since `opt-level = "z"` disables MIR inlining by default).
  - Enforces release size profile: `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` (or `--debug` for dev profile).
  - Supports `--offline` (automatically wiring `rust-src`'s vendored std dependencies) and `--out-dir` for collecting emitted `.approval.teal`, `.clear.teal`, `.teal.map`, and `.arc56.json` files.

### 3.2 `no_std` SDK & Proc-Macros (`avm-sdk`, `avm-macros`)
- **AVM-Native Types:**
  - `avm::Bytes`, `avm::String`, `avm::Address`, `avm::UInt512`: Opaque handles recognized by the backend as native AVM `bytes` stack values.
  - `avm::AssetId`, `avm::AppId`: Newtypes over `u64`.
  - `avm::Vec<T>` / `Arc4Vec<T>`: Packed `bytes` slice (≤ 4 KB) using `extract3` / `replace3`.
  - `avm::GlobalState<T>`, `avm::LocalState<T>`, `avm::BoxMap<K, V>`, `avm::BoxVec<T>`: Backed by AVM state/box opcodes.
- **Intrinsics:**
  - `#[inline(never)]` stub functions tagged with a custom tool attribute (e.g., `#[avm::intrinsic("app_global_put")]`, `#[avm::intrinsic("txn_sender")]`, `#[avm::intrinsic("itxn_submit")]`).
  - Function bodies contain `unreachable!()`; the backend intercepts calls to these symbols in MIR and emits the corresponding TEAL opcodes directly.
- **Macros (`avm-macros`):**
  - `#[avm::contract]`, `#[avm::approval]`, `#[avm::clear]`, `#[avm::method]`, `#[avm::bare]`.
  - Generates the ARC-4 method-selector dispatch router (`txna ApplicationArgs 0` → `match` on 4-byte selectors) and marks entry points for the backend.

### 3.3 `rustc` Codegen Backend (`rustc_codegen_avm`)
Compiled as a `dylib` implementing `rustc_codegen_ssa::traits::CodegenBackend`. Consume `tcx` MIR directly inside `codegen_crate` (do **not** implement LLVM-oriented `BuilderMethods`).

1. **Reachability-Only Mono-Item Collection:**
   - Query `tcx.collect_and_partition_mono_items(())`.
   - Walk the call graph starting *only* from `#[avm::approval]` and `#[avm::clear]` entry points to automatically dead-strip unused `core` functions.
2. **MIR Validation Pass:**
   - Emit clear compile-time diagnostics (`tcx.dcx().span_err`) rejecting unsupported constructs:
     - Raw pointer arithmetic (`*const T`, `*mut T`) and `alloc`.
     - Dynamic dispatch (`dyn Trait`) and function pointers (unless statically devirtualizable).
     - Floating-point types (`f32`, `f64`).
     - References stored inside structs.
3. **Type & Borrow Lowering:**
   - **Scalars:** `u64` maps 1-to-1 to AVM `uint64`. Sub-64-bit ints (`u8`, `u16`, `u32`) and `bool` map to `uint64` with masking on narrowing casts/overflow.
   - **ZSTs:** `()`, unit structs, and `PhantomData` emit 0 opcodes and use 0 frame slots.
   - **SROA (Scalar Replacement of Aggregates):** Flatten local structs/tuples into individual frame slots when they do not escape to storage or ABI boundaries.
   - **Packed Bytes:** Lower storage/ABI structs into fixed-offset `extract3` / `replace3` operations on a single `bytes` value.
   - **Copy-in / Copy-out `&mut`:** Lower `&mut self` and `&mut T` parameters by passing the value on the stack and returning the mutated value alongside the function's normal return value.
4. **Panic & Overflow Fusing (Critical for Bytecode Size):**
   - Intercept *all* calls to `core::panicking::*` in MIR and emit a single `err` opcode (dropping all panic strings and `core::fmt`).
   - Fuse `u64` `CheckedAdd`, `CheckedSub`, and `CheckedMul` + `Assert` terminators directly into native AVM `+`, `-`, and `*` opcodes (which trap on overflow natively).

### 3.4 Typed TEAL IR, Frame Allocator & Optimizer (historical `avm-teal-ir`; superseded)
The original design kept this crate completely independent of `rustc_private` for fast unit testing. It has been replaced by the vendored Puya crates (`puya-ir`/`puya-mir`/`puya-teal`/`puya-ussemble`) plus `crates/rustc_codegen_avm/src/puya_backend/` gap passes; the remaining text describes the historical pipeline.

- **IR Structures:**
  - `TealProgram` → `Vec<TealFn>` → `Vec<TealBlock>` → `Vec<TealOp>` (with optional `Span` metadata).
- **Stackification (Pre-Allocation):**
  - Merge untargeted fallthrough blocks (exposed by MIR `Call` / fused `Assert` terminators), convert dead write-only virtual locals to `Pop`, and identify single-use MIR temporaries assigned and consumed in LIFO order within the same basic block; keep them on the AVM evaluation stack instead of allocating frame slots.
- **Liveness-Based Frame Allocator:**
  - Prune unreachable blocks and compute exact backward dataflow liveness across the CFG (including loop back-edges) for remaining virtual locals (`LocalGet`/`LocalSet`).
  - Build an instruction-level interference graph with conservative copy coalescing and greedy coloring to reuse frame slots (`0..127`) for non-overlapping locals (and eliminate self-copies).
  - Emit `proto A R` and zero-initializers for used local slots; map return place `_0` to top-of-stack before `retsub`.
  - Fail cleanly (`FrameAllocError` -> `span_err`) if simultaneously live locals exceed 127.
- **Peephole & Size Optimization Passes (Fixed-Point Loop):**
  0. **Pre-Allocation CFG Cleanup (`cfg.rs`):** Prune unreachable blocks, thread trampolines, reorder MIR-inlined chains, and merge linear blocks *before* stackification so straight-line temporaries stay on the evaluation stack.
  1. **Store-Load Forwarding & Intra-Block Copy/Constant Propagation:** Forward `frame_dig src; frame_bury dst` copies (eliminating dead slots) and rewrite `frame_bury N; frame_dig N` → `dup; frame_bury N` (or elide entirely if dead afterward).
  2. **Dead Store Elimination & Slot Compaction:** Exact reverse-instruction CFG liveness turns dead `frame_bury N` into `pop` (dropping `pure_push; pop`) and compacts surviving local slots down to `0..new_locals`.
  3. **Constant Folding & Identity Elimination:** Fold non-trapping constant arithmetic/bytes; strip `pushint 0; +`, `pushint 1; *`, `dup; pop`, `swap; swap`, and `pushint 0; ==` → `!`.
  4. **Branch Inversion & Error Folding:** `!; bz L` → `bnz L`, negated comparisons, branch-over-branch inversion, and `bz/bnz <err>` → `assert` / `!; assert`.
  5. **CFG Block Reordering, Jump Threading, Tail-Folding & Fallthrough Elimination:** Collapse trampoline/empty blocks, tail-fold small `retsub`/`err` epilogues (≤ 3 B), lay out blocks via greedy trace scheduling, and remove redundant `b next_block`.
  6. **Pure 1-Arg Identity Call Elimination & Identical Code Folding (ICF):** Strip no-op `proto 1 1; frame_dig -1; retsub` wrappers and iteratively hash/merge identical monomorphized subroutines (e.g., `AssetId` vs. `AppId` helpers).
  7. **Byte-Exact Constant Pooling (`constpool.rs`):** Sort integer and byte constants by exact AVM v11 bytecode savings into `intcblock` and `bytecblock` so the top 4 use 1-byte `intc_0..3` / `bytec_0..3` opcodes, omitting pools unless savings strictly exceed header cost.

### 3.5 Artifact Emission
In `CodegenBackend::link` (or `join_codegen`):
- Emit `<contract>.approval.teal` and `<contract>.clear.teal`.
- Emit `<contract>.arc56.json` directly from `tcx` type metadata on `#[avm::method]` and storage items.
- (Optional) Emit VLQ source maps linking TEAL PCs to Rust source spans for the AlgoKit AVM Debugger.

---

## 4. Verification & Testing Strategy
1. **Unit Tests (historically `avm-teal-ir`; now `rustc_codegen_avm`/Puya crates):** Test lowering, Puya IR gap passes (ICF/constant folding/validation), and pipeline behavior directly on constructed IR.
2. **Snapshot Tests (`tests/snapshots`):** Compile small Rust fixtures and `insta`-snapshot the emitted TEAL to catch regressions in code size or stack handling.
3. **LocalNet Integration Tests (`tests/localnet`):** Compile emitted `.teal` via `algod` (`/v2/teal/compile`), execute against AlgoKit LocalNet, and assert return values, state mutations, bytecode size, and opcode budget.

---

## 5. Phased Implementation Roadmap

### Phase 1: End-to-End Skeleton ("Hello World")
- [x] Set up 5-crate workspace, `rust-toolchain.toml` (`nightly-2026-12-27`), and `targets/avm-unknown-unknown.json`.
- [x] Implement `cargo-avm` CLI wrapper (`build`, release size profile, `--debug`, `--offline`, `--out-dir`).
- [x] Implement minimal `rustc_codegen_avm` (`CodegenBackend`) + historical `avm-teal-ir` text emitter (later replaced by the Puya backend).
- [x] Compile a `u64` arithmetic contract (`examples/hello_arith`, `fn approval() -> u64`) to valid TEAL v11 and verify with `algod` (`/v2/teal/compile`).
- [x] Add `insta` TEAL output snapshot tests in `tests/snapshots/` (`hello_arith_release`, `hello_arith_debug`, `branching_arith`).

### Phase 2: Control Flow, Locals & Size Basics
- [x] Lower `SwitchInt` (`bz`/`bnz`/`switch`), loops, and internal `callsub`/`proto` subroutines.
- [x] Implement panic-to-`err` collapsing and `u64` overflow fusing (`CheckedAdd`/`Sub`/`Mul`).
- [x] Implement single-use stackification and CFG liveness-based frame allocation.
- [x] Add MIR validation pass rejecting unsupported Rust features with span errors.

### Phase 3: AVM SDK, Structs & ARC-4/56
- [x] Implement `avm-sdk` opaque types (`Bytes`, `Address`, `GlobalState`, `BoxMap`) and `#[avm::intrinsic]` lowering.
- [x] Implement SROA for local structs, packed-bytes lowering for storage/ABI structs, and copy-in/copy-out `&mut` lowering.
- [x] Implement `avm-macros` (`#[avm::contract]`, `#[avm::method]`, ARC-4 router) and ARC-56 JSON emission.

### Phase 4: Optimizer & Production Polish
- [x] Implement full peephole optimization loop (store-load forwarding, dead stores, constant folding, branch inversion, CFG block reordering/jump threading, fallthrough removal).
- [x] Implement Identical Code Folding (ICF) and frequency-sorted `intcblock`/`bytecblock` constant pooling.
- [x] Add PC-indexed Source Map v3 (Base64-VLQ) `.teal.map` emission and automated AVM bytecode size benchmarks (`crates/cargo-avm/tests/bytecode_benchmarks.rs`; `counter_arc4` approval compiles to 377 B).

### Next Steps / Future Polish
- [ ] Run live apples-to-apples `algod` compile & execution benchmarks comparing `rust-avm` against real `puyapy`/`puyats` outputs on LocalNet/TestNet.
- [ ] Const-inline `GlobalState` / `LocalState` / `BoxMap` storage keys (zero-cost keys instead of passing through frame slots) and inline tiny 1–2 op helper subroutines (`arc4_encode`, `log_return`) to push `counter_arc4` below ~300 B.