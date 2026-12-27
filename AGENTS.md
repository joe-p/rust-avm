# AGENTS.md — Developer & Agent Guidelines for `rust-avm`

This repository implements `rustc_codegen_avm`, an out-of-tree `rustc` codegen backend that compiles `#![no_std]` Rust MIR directly to Algorand AVM TEAL (v11+). See `planning/initial_plan/PLAN.md` for the core architecture and `planning/puya_parity/PLAN.md` for the phased Puya parity roadmap.

## 1. Toolchain, Build & Test Commands

- **Pinned nightly toolchain:** `rust-toolchain.toml` pins `nightly-2026-12-27` (`rustc 1.103.0-nightly`) with `rustc-dev`, `rust-src`, and `llvm-tools`.
- **Override `RUSTUP_TOOLCHAIN`:** Some shell environments export `RUSTUP_TOOLCHAIN` (e.g. stable), which overrides `rust-toolchain.toml`. Always pass `+nightly-2026-12-27` when invoking `cargo` or `rustc` directly, and keep `cargo-avm` explicitly setting `RUSTUP_TOOLCHAIN`.
- **Build backend before running tests:** Integration and snapshot tests load `target/debug/librustc_codegen_avm.so` directly. Whenever `rustc_codegen_avm` or `avm-teal-ir` changes, run `build` before `test`:
  ```bash
  cargo +nightly-2026-12-27 build
  cargo +nightly-2026-12-27 clippy --workspace --all-targets -- -D warnings
  cargo +nightly-2026-12-27 test --offline
  ```
- **Offline contract builds & zero external deps in SDK/macros:** Use `cargo-avm build --offline`, which wires Cargo to `<sysroot>/lib/rustlib/src/rust/library/vendor` so `-Z build-std=core` works with zero network access:
  ```bash
  target/debug/cargo-avm build --offline --manifest-path examples/counter_arc4/Cargo.toml
  ```
  Keep `avm-sdk` and `avm-macros` completely free of external `crates.io` dependencies (pure `core`/`std`/`proc_macro`) so `--offline` contract builds never fail looking for non-std crates in `library/vendor`.
- **TEAL snapshot tests (`insta`) & Puya parity suite:** Snapshot fixture sources live as standalone `.rs` files in `tests/fixtures/` and their `.snap` outputs live in `tests/snapshots/`, driven by `crates/cargo-avm/tests/teal_snapshots.rs` using a shared `CARGO_TARGET_DIR` (`target/avm-snapshot-target`) so `core` builds once and fixtures compile in ~50ms. Update snapshots intentionally with:
  ```bash
  INSTA_UPDATE=always cargo +nightly-2026-12-27 test --offline -p cargo-avm --test teal_snapshots
  ```
  Always inspect the generated `.snap` diff carefully before accepting. For fast targeted iteration on `tests/puya_parity/` (`crates/cargo-avm/tests/puya_parity.rs`), filter by contract ID or category with `PUYA_PARITY_FILTER=<substr>`:
  ```bash
  PUYA_PARITY_FILTER=tictactoe cargo +nightly-2026-12-27 test --offline -p cargo-avm --test puya_parity -- --nocapture
  ```
- **Cargo fingerprint cache vs. backend edits:** Cargo does not track `librustc_codegen_avm.so`'s mtime in its crate fingerprints. Integration and snapshot tests automatically invalidate `.fingerprint/<crate>-*` and `build/<crate>` (leaving `core` cached); when running `cargo-avm` manually on an example after modifying the backend, touch `src/lib.rs` or clean the contract crate so Cargo actually re-invokes the updated backend.
- **Workspace separation:** Keep `#![no_std]` target contract crates (e.g. `examples/*`) in `workspace.exclude` with their own `[workspace]` table so host `cargo test` / `clippy` builds only host crates.

## 2. `rustc 1.103.0-nightly` (`rustc_private`) Gotchas

- **Read installed `rustc-src` directly:** Full compiler source is installed under `<sysroot>/lib/rustlib/rustc-src/rust/compiler/` (`rustc +nightly-2026-12-27 --print sysroot`). Check exact trait/struct definitions there instead of guessing unstable APIs.
- **Never call `tcx.def_path_str` or `Display`-format `Ty<'tcx>` outside diagnostics, and don't match prefixes against `def_path_debug_str`:** Calling `tcx.def_path_str(def_id)` or formatting `Ty<'tcx>` via `{ty}` queries `trimmed_def_paths`, causing `rustc` to panic at exit if no diagnostic was emitted (for example, inside fallible/speculative helpers like `compute_layout` whose `Err` is ignored for dead panic-formatting locals). Meanwhile, `tcx.def_path_debug_str(def_id)` embeds a 4-hex-digit crate hash (`core[xxxx]::panicking::...`), so `starts_with("core::panicking::")` will silently fail to match. Use `lower::canonical_def_path(tcx, def_id)` (`format!("{}{}", tcx.crate_name(def_id.krate), tcx.def_path(def_id).to_string_no_crate_verbose())`) for all compiler-internal path matching (e.g. `core::panicking::*`, `core::fmt::*`, `core::alloc::*`).
- **Cross-crate compiler markers & opaque types:**
  - Encode cross-crate markers (`#[intrinsic]`, `#[packed]`, opaque `bytes` types, `#[contract]`, `#[method]`, `#[bare]`, storage fields) as `#[doc(alias = "__avm_...")]` attributes and read them via `rustc_attr_ir::find_attr!(tcx, def_id, Doc(doc) => &doc.aliases)` (works across crates and on generic items without `unsafe` or nightly features in user contracts, and avoids deprecated `tcx.get_all_attrs`).
  - Opaque AVM `bytes` handles (`Bytes`, `Address`, `String`, `UInt512`) must wrap a non-ZST field (e.g., private `u64` with `#[repr(transparent)]`) so `rustc` MIR optimizations do not eliminate them as ZSTs before codegen.
- **API details specific to `rustc 1.103`:**
  - `#![feature(box_patterns)]` was removed in 1.100.0; dereference boxed MIR nodes with `&**`.
  - `Rvalue::Use(op, _)` has 2 fields (`Operand`, `WithRetag`), and `Rvalue::Reborrow(Ty, Mutability, Place)` must be handled in exhaustive matches.
  - `StatementKind::Retag` does not exist; `StatementKind::StorageAlloc(Local)` and `StatementKind::BackwardIncompatibleDropHint { .. }` exist.
  - `BasicBlockData.terminator` is a field, not a method.
  - `TerminatorKind::Goto { target, .. }` includes `loop_hint_attrs`.
  - `ty::EarlyBinder::bind(tcx, value)` takes 2 arguments (`cx`, `value`).
  - `ty::GenericArgs<'tcx>` (not `ty::GenericArgsRef<'tcx>`), and `rustc_span::Spanned` (not `rustc_span::source_map::Spanned`).
  - `FieldDef::ty(tcx, args)` returns `Unnormalized<TyCtxt, Ty>`; pass it directly to `tcx.normalize_erasing_regions(typing_env, ...)`, or call `.skip_normalization()` before `instantiate_mir_and_normalize_erasing_regions`.
  - `TagEncoding::Niche.niche_variants` is `std::range::RangeInclusive` with fields `.start` / `.last` (not `.start()`/`.end()`), and `TyAndLayout::for_variant` requires `&LayoutCx::new(tcx, typing_env)` (not `&tcx`).
  - `rustc_span::def_id::DefId` implements `Hash + Eq` but not `Ord`; use `HashMap<DefId, ...>` (or key `BTreeMap` by canonical path string) for cross-module type tracking (e.g. struct disambiguation in `arc56.rs`).
  - **Multi-slot `ConstValue::Scalar(Scalar::Int)` & promoted `Scalar::Ptr`:** `rustc` packs niche-encoded multi-slot enums (`Option<Ordering>`, `Option<bool>`) and small multi-field tuples/structs into a single `ConstValue::Scalar(Scalar::Int)` rather than `ConstValue::Indirect`. Pushing a single `PushInt` causes an AVM stack-height underflow on `algod`; always decode `Scalar::Int` through `emit_scalar_bytes_layout` when `avm_layout` is `Enum`/`SroaAggregate`/`PackedStruct`, and decode promoted `&'static T` aggregates in `Scalar::Ptr` through `emit_indirect_layout`.
  - **Force compile-time evaluation of `const fn` table builders with `const { ... }`:** Calling a `const fn` that uses dynamic array indexing (`specs[i]`) from a regular `let` binding causes `rustc` to lower it at runtime and hit AVM's dynamic-index rejection. Always wrap such calls (e.g. `compute_arc4_head_layout` in `Arc4Codec` impls) in inline `const { ... }` blocks or associated `const` items.
  - `TyKind::View(AdtDef, GenericArgs, Ty)` must be handled in exhaustive `TyKind` matches; use `adt_def.is_phantom_data()` to skip `PhantomData` when walking ADT fields.
  - `func_ty.kind()` returns `TyKind` by value; `ty::FnDef(def_id, args)` yields a `Binder` requiring `args.skip_binder()`.
  - `Operand::RuntimeChecks(checks)` must be handled (`checks.value(tcx.sess)`).
  - `Scalar::to_bits(size).discard_err()` (`InterpResult.res` is private).
  - `core::convert::From` for integer widenings (e.g. `u64::from(u8)`) emits `debug_assert!` comparisons with `u128`/`i128` casts when `debug_assertions` is enabled; use `as u64` in debug-mode contracts/fixtures until `u128` or constant-folded `debug_assert!` support is added.
  - `rustc_span::SourceMap::lookup_char_pos(span.lo())` yields `Loc` with 1-based `line`, 0-based `col.0`, and `loc.file.name.prefer_remapped_unconditionally()` (not `prefer_remapped`).
  - Use `CodegenFnAttrs.symbol_name` (not `export_name`), `tcx.codegen_fn_attrs(def_id).inline == rustc_attr_ir::InlineAttr::Never` for `#[inline(never)]`, `EncodedMetadata::full()` / `stub_or_full()` (not `raw_data()`), `rustc_session::output::OutputType`, and `rustc_structures::CrateType` (via `crate_info.crate_types`, not `sess.crate_types()`).

## 3. Codegen Backend & Target Spec Rules

- **`dylib`, not `cdylib`:** `crates/rustc_codegen_avm/Cargo.toml` must stay `crate-type = ["dylib"]` so it links dynamically against `librustc_driver`.
- **Delegate `.rlib` linking to `rustc_codegen_ssa`:** For `CrateType::Rlib` crates (`core`, `compiler_builtins`, `avm-sdk`), call `rustc_codegen_ssa::back::link::link_binary(..., &ArArchiveBuilderBuilder, ...)` instead of hand-writing `.rlib` archives. `rustc`'s `DefaultMetadataLoader` expects wrapper metadata and `RmetaLink` entries produced by `link_rlib`.
- **Keep `-Z always-encode-mir` and release `-Z inline-mir=yes` in `RUSTFLAGS`:** `-Z always-encode-mir` makes cross-crate MIR from `core` and `avm-sdk` available to `tcx.instance_mir`. Because `opt-level = "z"` (`OptLevel::SizeMin`) disables `rustc`'s MIR `Inline` pass by default (assuming LLVM will inline later), `cargo-avm` passes `-Z inline-mir=yes` for release builds, and thin `avm-sdk` wrappers should use `#[inline(always)]` so they inline before lowering (enabling `txna ApplicationArgs K` constant-index folding and eliminating 1-op wrapper `callsub`s).
- **SDK generic `Bytes` wrappers & zero-reference iterators:** Generic `Bytes`-backed containers (`Array<T>`, `FixedArray<T, N>`, `ImmutableArray<T>`, `ReferenceArray<T>`) must implement `Copy`/`Clone` manually (avoiding `#[derive]`'s spurious `T: Copy`/`T: Clone` bounds) and expose value-based iterators storing `(Bytes, idx, len)` so `for` loops compile without references in structs or raw pointers.
- **Cargo artifact notifications & build-dir layout:** Emit `sess.dcx().emit_artifact_notification(&out_path, "link")` in `CodegenBackend::link` when `sess.opts.json_artifact_notifications` is set. Cargo places per-crate outputs in `target/<triple>/<profile>/build/<crate>/<hash>/out/`; `cargo-avm` recursively collects `*.approval.teal`, `*.approval.teal.map`, `*.clear.teal`, `*.clear.teal.map`, and `*.arc56.json` and respects `CARGO_TARGET_DIR`.
- **Target spec (`targets/avm-unknown-unknown.json`):**
  - `target-pointer-width` must be integer `64` (not `"64"`).
  - `arch: "wasm64"` requires both `"is-like-wasm": true` and `"target-family": ["wasm"]` (otherwise `rustc` rejects the spec or `core_arch` fails to compile `mod wasm64`).
  - `"dynamic-linking": true` is required for `crate-type = ["cdylib"]` contracts.
  - Custom JSON targets require `-Z json-target-spec` (Cargo) and `-Z unstable-options` (`rustc`).

## 4. TEAL v11 Conventions & Verification

- **Crate boundary:** Keep `avm-teal-ir` completely free of `rustc_private` dependencies so IR passes (stackification, liveness frame allocation, peephole optimizations, ICF, constant pooling) remain fast to unit-test in isolation.
- **Entry trampoline & stack frames:**
  - AVM execution starts at PC 0, where `proto`, `retsub`, and `frame_dig`/`frame_bury` are illegal. When `entry` needs a frame (`args > 0`, `locals > 0`, frame ops) or is called recursively (`program.uses_entry_trampoline()`), emit a top-level trampoline: optional `intcblock` / `bytecblock`, `callsub <entry>`, optional `pushint 1` (or `intc_i`) if `returns == 0`, then `return`. When `!program.uses_entry_trampoline()` (zero-local non-recursive entry), emit `entry` directly at PC 0 with `retsub` lowered to `return` (preceded by `pushint 1`/`intc_i` if `returns == 0`), saving 7 bytes.
  - `proto A R` places arguments at negative offsets `-A .. -1` relative to the frame pointer.
  - Local frame slots `0 .. L-1` must be pushed/initialized on the stack before `frame_dig` / `frame_bury` can address them (max 127 live slots); `emit.rs` compacts `locals >= 4` (with `intc_0..3`) or `>= 3` (without) using `dupn (L - 1)`.
  - `retsub` returns the **top `R`** stack values and automatically pops the `A` arguments and local slots.
  - Empty byte literals must emit `pushbytes ""` (and `""` in `bytecblock` / `pushbytess`), not `0x`.
  - **`extract S 0` vs. `extract3` with `len == 0`:** Immediate `extract S 0` slices from `S` **to the end** of the byte slice, whereas `extract3` with stack `len == 0` returns `""`. Only fold `pushint S; pushint L; extract3` → `extract S L` when `1 <= L <= 255` (never when `L == 0`).
- **Optimizer, liveness, constant pooling & source map invariants:**
  - **Mid-block branch liveness:** TEAL basic blocks can contain mid-block conditional branches (`bz`, `bnz`, `switch`, `match`). Liveness analyses (`alloc.rs`, `opt.rs`) must walk instructions backward and union `live_in[target]` at each mid-block branch so stores live across an early branch are never falsely eliminated when overwritten later in the same block.
  - **Pass ordering & router inlining:** Run `optimize_pre_alloc` → `inline_program` → `optimize_pre_alloc` → `stackify_program` → `allocate_frames` → `optimize_program`. Inlining on virtual locals before stackification lets inlined argument `LocalSet`/`LocalGet` pairs stackify away immediately. Keep `LocalSet`/`LocalGet` allowed in `inline.rs`'s `is_const_only` check and decode ABI args **before** calling `Contract::__avm_init()` in `avm-macros` routers—otherwise storage keys spill across `callsub arc4_decode` and cannot constant-propagate into `bytecblock`. Inside `stackify.rs`, exhaust exact-LIFO (`h == 0`) candidates before allowing non-LIFO `swap`/`uncover 2`/`dup`/`dig` so nested operands don't emit redundant `swap; swap` pairs. Inside `liveness_frame_opt`, run intra-block copy propagation (`frame_dig src; frame_bury dst`) **before** store-load forwarding (`frame_bury s; frame_dig s` → `dup; frame_bury s`). Run `fold_eq_chains_to_match` **after** the inner `liveness_frame_opt` + peephole loop converges so all arms are cleaned before matching (otherwise chains fragment into 2-arm `match` ops). Inside `optimize_program`'s fixed-point loop (`sccp`+IPCE, ICF, `ipa` IPCP/DAE, `inline_post_alloc`), post-allocation inlining must guard `caller.locals + callee.args + callee.locals <= MAX_LOCAL_SLOTS` (127) and explicitly zero-initialize any non-negative callee local that is live-in at `callee.blocks[0]` (`compute_frame_liveness(callee)[0]`) so callsites inside loops remain sound.
  - **Safe folding & no bloat:** Never constant-fold trapping AVM ops (`u64` overflow, div/mod by 0, shift `> 63`, >64-byte BigUInt arithmetic or byte-bitwise `b~`/`b&`/`b|`/`b^`, OOB byte/bit indexing), standalone `pushint x; itob` (3 B → 10 B), or `bzero` into `pushbytes`. In `sccp.rs`, preserve symbolic `CompactOrigin` (`Literal` vs. `Itob` vs. `BZero`) through `Concat`/`BNot` so folding `bzero(16); b~; concat` never expands into a 34-byte literal, while literal-only `Concat` still folds up to 4096 B. Because `rustc` lints `#[deny(arithmetic_overflow)]` and wraps constant integer arithmetic in release MIR before backend lowering, verify AVM overflow/trap folding guards directly in `avm-teal-ir` unit tests in addition to parity contracts. Never place small ints (`< 128`) in `intcblock` slots `>= 4` (`intc i` + pool byte > `pushint`).
  - **Stack-height isolation for DPE & DAE direct-delete:** Deleting a pure push (or `dup`) paired with a later `pop` (`eliminate_dead_pure_pushes` in `opt.rs`) or dead `callsub` argument (`find_callsite_arg_producers` in `ipa.rs`) is only sound when every intervening instruction has `height - min_depth > slot` (never reads, writes, or indexes across that slot via `dig`/`swap`/`cover`/`uncover`).
  - **Preserve `#[inline(never)]` functions:** Propagate `#[inline(never)]` into `TealProgram::no_inline_fns` and honor it across **all** interprocedural passes (`inline_program`, `inline_post_alloc`, IPCE purity in `sccp::IpceContext`, and IPCP/DAE in `ipa.rs`) so pinned subroutines keep their callsites and `proto A R` signatures intact for snapshot/e2e tests (ICF may still fold identical copies).
  - **Keep `TealOp::encoded_len` exact:** Whenever adding or changing TEAL opcodes or entry/local-init layout (`popn`, `dupn`, `uses_entry_trampoline`, `match` `2 + 2 * N` with uint8 count, `pushints`/`pushbytess` with varuint count), update `TealOp::encoded_len` and `estimate_bytecode_size` in `avm-teal-ir/src/ir.rs`, `emit_teal_with_pc_spans` in `emit.rs`, and `pool_ints` in `constpool.rs` together—both PC-indexed Source Map v3 (`*.teal.map`) and `compare.py` rely on exact AVM v11 byte widths.
- **Verify against `algod`:** Run `tests/localnet/verify_teal.sh <path/to/program.teal>` (or `ALGOD_URL=https://testnet-api.algonode.cloud python3 tests/puya_parity/compare.py` across the full parity suite) against AlgoKit LocalNet (`http://localhost:4001`, default) or TestNet whenever changing emitted opcodes, constant lowering, or frame layout—real `algod` catches stack-height mismatches that offline tests can miss.
