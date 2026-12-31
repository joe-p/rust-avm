# Rename `rust-avm` to `puya-rs` Plan

**Status:** completed (2026-12-30) — rename landed in commit `26ab8bb`; workspace builds, Cargo metadata validates, and the active-tree sweep for old crate/env/marker/target names is clean (only intentional AVM-domain names from §2.5 remain).  
**Scope:** workspace crates/binaries, target spec, manifest metadata, environment variables,
generated/internal identifiers, active tests/fixtures/parity corpus, and active documentation.  
**Non-goal:** no compiler behavior, ABI, artifact schema, or bytecode changes.

## 1. Decisions

The following decisions were agreed during consultation. This is a clean rename with no
backward-compatibility aliases for old crate names, env vars, or manifest metadata.

| Area | Decision |
|---|---|
| Project/repository name | `rust-avm` → `puya-rs` in active docs, benchmark labels, comments, and test descriptions. GitHub repo rename and local checkout directory rename are handled by the user. |
| Crate names | `rustc_codegen_avm` → `rustc_codegen_puya`; `cargo-avm` → `cargo-puya`; `avm-sdk` → `puya-sdk`; `avm-macros` → `puya-macros`. |
| Target spec | `targets/avm-unknown-unknown.json` → `targets/puya-unknown-unknown.json`; default target name becomes `puya-unknown-unknown`. |
| Cargo manifest metadata | `[package.metadata.avm]` and `[package.metadata.avm.child_contracts]` → `[package.metadata.puya]` and `[package.metadata.puya.child_contracts]`. |
| Generated dirs | `avm-children` → `puya-children`; `avm-template-variants` → `puya-template-variants`; test target dirs `avm-snapshot-target` → `puya-snapshot-target`, `avm-puya-parity-target` → `puya-parity-target`. |
| Environment variables | All internal `AVM_*` env vars become `PUYA_*` (see mapping in §2.3). |
| Generated/wire identifiers | `__avm_*` → `__puya_*`, `__Avm*` → `__Puya*`, internal `__AVM_*` consts → `__PUYA_*` (see mapping in §2.4). |
| Internal backend identifiers | `validate_rust_avm_program` → `validate_puya_rs_program`; generated helper IDs `_rust_avm.*` → `_puya_rs.*`; benchmark/test labels `rust-avm` → `puya-rs`. |
| Historical documentation | Leave `planning/completed/**` and `planning/adrs/**` untouched as historical records. |
| Submodule | Keep the vendored `puya/` submodule and its `puya-*` crates unchanged and clean. |

### 1.1 Naming collision note

The vendored `puya/` submodule already contains `puya-common`, `puya-ir`, `puya-mir`,
`puya-teal`, `puya-ussemble`, `puya-awst`, `puya-compiler`, and `puya`. The new workspace
names (`puya-sdk`, `puya-macros`, `cargo-puya`, `rustc_codegen_puya`) do not collide at the
Cargo package level, but comments/docs should keep "project `puya-rs`" distinct from "the
vendored Puya compiler/submodule" when ambiguity is possible.

## 2. Exact Rename Mappings

### 2.1 Crates, packages, and paths

| Current | New |
|---|---|
| `crates/rustc_codegen_avm` (package `rustc_codegen_avm`, dylib `librustc_codegen_avm.so`) | `crates/rustc_codegen_puya` (package `rustc_codegen_puya`, dylib `librustc_codegen_puya.so`) |
| `crates/cargo-avm` (package/binary `cargo-avm`) | `crates/cargo-puya` (package/binary `cargo-puya`; CLI invocation `cargo puya build ...`) |
| `crates/avm-sdk` (package/import `avm-sdk` / `avm_sdk`) | `crates/puya-sdk` (package/import `puya-sdk` / `puya_sdk`) |
| `crates/avm-macros` (package/import `avm-macros` / `avm_macros`) | `crates/puya-macros` (package/import `puya-macros` / `puya_macros`) |
| `crates/avm-sdk/ABI_ERGONOMICS.md` | `crates/puya-sdk/ABI_ERGONOMICS.md` |
| `crates/avm-sdk/COMPILED_CONTRACTS.md` | `crates/puya-sdk/COMPILED_CONTRACTS.md` |
| `crates/cargo-avm/CHILD_ARTIFACTS.md` | `crates/cargo-puya/CHILD_ARTIFACTS.md` |
| `CARGO_BIN_EXE_cargo-avm` | `CARGO_BIN_EXE_cargo-puya` |
| `targets/avm-unknown-unknown.json` | `targets/puya-unknown-unknown.json` |
| `target/debug/librustc_codegen_avm.{so,dylib}` / `rustc_codegen_avm.dll` | `librustc_codegen_puya.{so,dylib}` / `rustc_codegen_puya.dll` |
| CLI dispatch token `"avm"` (`cargo avm ...`) | `"puya"` (`cargo puya ...`) |

### 2.2 Manifest metadata and generated directories

| Current | New |
|---|---|
| `[package.metadata.avm.child_contracts]` | `[package.metadata.puya.child_contracts]` |
| `[package.metadata.avm] child_contracts = {...}` | `[package.metadata.puya] child_contracts = {...}` |
| `<CARGO_TARGET_DIR>/<target-stem>/<profile>/avm-children/<alias>/` | `.../puya-children/<alias>/` |
| `<CARGO_TARGET_DIR>/avm-template-variants/<ALIAS>/<hash>/` | `<CARGO_TARGET_DIR>/puya-template-variants/<ALIAS>/<hash>/` |
| test dirs `target/avm-snapshot-target`, `target/avm-puya-parity-target` | `target/puya-snapshot-target`, `target/puya-parity-target` |

The `artifact.json` schema version and field names stay unchanged; only the embedded
`envPrefix` string follows the env-var rename (`PUYA_CHILD_<ALIAS>`).

### 2.3 Environment variables

| Current | New |
|---|---|
| `AVM_PUYA_OPT_LEVEL` | `PUYA_OPT_LEVEL` |
| `AVM_TEMPLATE_CONSTANTS_FILE` | `PUYA_TEMPLATE_CONSTANTS_FILE` |
| `AVM_TARGET_SPEC` | `PUYA_TARGET_SPEC` |
| `AVM_CODEGEN_BACKEND` | `PUYA_CODEGEN_BACKEND` |
| `AVM_CHILD_ARTIFACT_ROOT` | `PUYA_CHILD_ARTIFACT_ROOT` |
| `AVM_CHILD_ALIASES` | `PUYA_CHILD_ALIASES` |
| `AVM_CHILD_<ALIAS>_{DIR,CRATE,ALIAS,ARTIFACT_JSON,APPROVAL_BIN,CLEAR_BIN,LOGICSIG_BIN,ARC56}` | `PUYA_CHILD_<ALIAS>_{DIR,CRATE,ALIAS,ARTIFACT_JSON,APPROVAL_BIN,CLEAR_BIN,LOGICSIG_BIN,ARC56}` |
| `AVM_CARGO_AVM_BIN` | `PUYA_CARGO_PUYA_BIN` |
| `AVM_BUILD_BACKEND` | `PUYA_BUILD_BACKEND` |
| `AVM_BUILD_TARGET_SPEC` | `PUYA_BUILD_TARGET_SPEC` |
| `AVM_BUILD_TOOLCHAIN` | `PUYA_BUILD_TOOLCHAIN` |
| `AVM_BUILD_DEBUG` | `PUYA_BUILD_DEBUG` |
| `AVM_BUILD_OFFLINE` | `PUYA_BUILD_OFFLINE` |
| `AVM_BUILD_TARGET_ROOT` | `PUYA_BUILD_TARGET_ROOT` |

### 2.4 Generated and internal identifiers

- Macro-generated / cross-crate wire names:
  - `__avm_*` → `__puya_*` (exports `__avm_approval`/`__avm_clear`, markers such as
    `__avm_contract`, `__avm_contract_trait`, `__avm_contract_traits_dispatch`,
    `__avm_contract_traits_have_create`, `__avm_contract_trait_dispatch`, `__avm_storage:*`,
    `__avm_init`, `__avm_arc4_struct`, `__avm_client_*`, `__avm_call_*`, etc.).
  - `__AvmKey_*` → `__PuyaKey_*`; `__AvmClientMarker` → `__PuyaClientMarker`;
    `__AvmCompiledContract` → `__PuyaCompiledContract`; `__AvmBoxHook_*` → `__PuyaBoxHook_*`.
  - Internal generated consts `__AVM_SPECS`, `__AVM_LAYOUT`, `__AVM_NEXT_DYN`,
    `__AVM_IS_FIRST_DYN`, `__AVM_APPROVAL_SOURCE`, `__AVM_CLEAR_SOURCE` → `__PUYA_*`.
- Backend helpers/symbols:
  - `validate_rust_avm_program` → `validate_puya_rs_program`.
  - `_rust_avm.array_push_fixed` / `_rust_avm.array_extend_fixed` → `_puya_rs.array_push_fixed` /
    `_puya_rs.array_extend_fixed`.
  - Local variables/comment text mentioning `rust_avm`/`rust-avm` in active source/tests →
    `puya_rs`/`puya-rs`.
  - Benchmark tables/columns and report titles `rust-avm` → `puya-rs` in `BENCHMARKS.md`,
    `tests/puya_parity/compare.py`, and `crates/cargo-puya/tests/bytecode_benchmarks.rs`.

### 2.5 Names that intentionally stay

Terms that describe the Algorand AVM target/domain rather than this project keep their names:

- SDK/ABI domain labels and public types: `AVMUint64`, `AVMString`, `AVMBytes`, `AvmBox`,
  `AVM_BYTE_ARRAY_LENGTH`, `MAX_AVM_BYTE_ARRAY_LENGTH`, `AVM_TYPES`.
- ARC-56 / compiler concepts: `avm_version`, `avmVersion`, `AVM` version pragmas, opcode/AVM
  vocabulary in docs and tests.
- `#[contract(avm_version = ...)]`, `#[state]` types, and AVM semantics in backend code.
- `tests/references/**` and `puya/**` submodule contents.
- Historical docs under `planning/completed/**` and `planning/adrs/**`.

## 3. Implementation Steps

### Phase 1 — Crates and workspace

1. `git mv` the four crate directories to their new names.
2. Update each `Cargo.toml` package/lib/bin name and description wording where needed.
3. Update root `Cargo.toml` workspace members, `[profile.dev.package.rustc_codegen_avm]` →
   `rustc_codegen_puya`, and `examples/*/Cargo.toml` path/package dependencies.
4. Update all test/parity fixture `Cargo.toml` files (`avm-sdk`/`avm-macros` dependencies and
   paths) and all Rust imports (`avm_sdk::` → `puya_sdk::`, `avm_macros::` → `puya_macros::`).
5. Regenerate `Cargo.lock` offline via the normal build/metadata flow.

### Phase 2 — Target spec, CLI, config, and env vars

1. Rename target JSON file; update `cargo-puya` discovery, default target name, usage/help,
   error text, and test harness target strings (`puya-unknown-unknown`).
2. Rename CLI binary/help text and invocation dispatch (`cargo puya`).
3. Update `[package.metadata.puya*]` parsing/error text and all affected tests/docs.
4. Rename env vars across `cargo-puya`, `puya-macros`, and `rustc_codegen_puya`; rename output
   and test directories (`puya-children`, `puya-template-variants`, `puya-snapshot-target`,
   `puya-parity-target`).
5. Update all tests that load `librustc_codegen_puya.{so,dylib}`/`.dll`, `CARGO_BIN_EXE_cargo-puya`,
   and fingerprint-invalidation paths/package names.

### Phase 3 — SDK, macros, and backend internals

1. Rename generated marker identifiers in `puya-macros` and update all backend consumers in
   `rustc_codegen_puya` (`attrs.rs`, `lower.rs`, `puya_backend/*`, `arc56.rs`, etc.) in lockstep
   so cross-crate marker discovery and dispatch still match.
2. Update fixture/test references to generated identifiers (`__puya_client_*`, `__puya_call_*`,
   `__PuyaKey_*`, etc.).
3. Rename `validate_rust_avm_program`, `_rust_avm.*` helper IDs, remaining `rust_avm`/`rust-avm`
   comments and local names in active source/tests.
4. Update SDK docs and crate-level doc examples (`puya_sdk::`, `puya_macros::`).

### Phase 4 — Tests, fixtures, snapshots, parity corpus

1. Bulk-update fixture and parity contract sources (`tests/fixtures/**`, `tests/puya_parity/**`,
   `tests/puya_parity/*/Cargo.toml`, examples).
2. Update snapshot source headers (`crates/cargo-puya/tests/teal_snapshots.rs`); regenerate with
   `INSTA_UPDATE=always ... -p cargo-puya --test teal_snapshots` only if required.
3. Verify TEAL bodies remain byte-identical; only expected metadata/path lines may change.
4. Update parity comparison/validation scripts and docs (`compare.py`, `arc56_validate.py`,
   `akita_PORTING.md`, etc.).

### Phase 5 — Active documentation

1. Update `AGENTS.md` comprehensively (crate paths, commands, dylib name, target spec, env vars,
   generated marker names, docs paths).
2. Update `mise.toml` task descriptions/commands (`-p cargo-puya`, benchmark labels).
3. Update `BENCHMARKS.md`/`compare.py` labels (regenerate report only if compiled artifacts are
   available; otherwise keep generated headings consistent with the generator).
4. Leave `planning/completed/**` and `planning/adrs/**` untouched.

## 4. Verification

Run from the workspace root:

```bash
cargo +nightly-2026-12-27 build --offline
cargo +nightly-2026-12-27 clippy --workspace --all-targets --offline -- -D warnings
cargo +nightly-2026-12-27 test --offline
```

Checks after the above pass:

- `cargo +nightly-2026-12-27 metadata --offline --no-deps --format-version 1 >/dev/null`
- Confirm `Cargo.lock` has the new package names and no `avm-*`/`rustc_codegen_avm` packages.
- `rg` sweep for `rust-avm`, `rust_avm`, `AVM_`, `__avm`, `__Avm`, `avm-sdk`, `avm_sdk`,
  `avm-macros`, `avm_macros`, `cargo-avm`, `rustc_codegen_avm`, and `metadata.avm` across active
  paths, excluding:
  - `planning/completed/**`, `planning/adrs/**` (historical),
  - `planning/todo/rename_puya_rs/PLAN.md` (this plan),
  - `tests/references/**`, `puya/**` (submodules),
  - `target/**` (build output),
  - intentional AVM-domain matches listed in §2.5.
- Inspect all snapshot diffs for unintended TEAL changes; any TEAL body difference requires
  investigation before accepting.
- Confirm parity/ARC-56 conformance tests pass unchanged (semantic output identical).

## 5. Risks and Mitigations

| Risk | Mitigation |
|---|---|
| Missed `__avm_*`/`__PuyaKey_*` rename breaks macro↔backend cross-crate detection. | Rename macros and backend consumers together, sweep with `rg`, and rely on full workspace/snapshot/parity tests. |
| Stale `target/` artifacts include old naming (`librustc_codegen_puya.so` already exists from an earlier layout) and confuse manual runs. | Rebuild after changes; if a stale artifact is picked up, remove the specific stale file or rebuild with a clean target dir and re-run tests. |
| Bulk fixture rename (~650 files) misses a path/dependency entry. | Use deterministic scripted replacements, compile all fixtures through workspace/parity tests, and finish with `rg` sweep. |
| Snapshot changes hide unintended codegen drift. | Regenerate only after build; inspect diffs and confirm TEAL bodies byte-identical apart from source-path metadata. |
| Historical docs still contain the old name. | Explicitly exclude `planning/completed/**` and `planning/adrs/**` from sweep; document that this is intentional. |
| Crate name `puya-*` confused with vendored `puya/` crates. | Keep path dependencies explicit under `puya/crates/`, keep `puya/` clean, and avoid ambiguous prose in docs. |
| Partial rename leaves workspace uncompilable mid-change. | Land in phases (crates/workspace → CLI/config → internals → fixtures → docs) and compile after each phase. |
