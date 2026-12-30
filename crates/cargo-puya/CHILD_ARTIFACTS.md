# `cargo-puya` Child-Contract Artifacts (Phase 5A contract)

This document is the stable contract consumed by Phase 5B's `compile_contract!` /
`Arc4Create` SDK/macro APIs and Phase 5C's xgov migrations.

## Declaring children

A parent contract declares child contract crates in its `Cargo.toml`:

```toml
[package.metadata.puya.child_contracts]
proposal = "../proposal"
other = "../other_contract/Cargo.toml"
```

The inline table form is also accepted:

```toml
[package.metadata.puya]
child_contracts = { proposal = "../proposal" }
```

Rules:
- Aliases are `[A-Za-z_][A-Za-z0-9_-]*`; they are uppercased with `-` -> `_` for env vars.
- Paths are resolved relative to the parent manifest directory (directories append
  `Cargo.toml`; a direct `Cargo.toml` path is accepted).
- `cargo-puya build` builds every child (recursively, children first) before the parent.
- Dependency cycles are rejected with the full alias/path cycle chain.
- Missing child manifests or a child crate with no compiled program artifact are rejected
  with actionable diagnostics.
- Each child crate is built with the same target spec, backend, profile, offline vendor
  config, toolchain, and `CARGO_TARGET_DIR` as the parent.

## Artifact directory layout

For profile `release` (default) or `debug` (`--debug`), and target file stem
`<target-stem>` (normally `puya-unknown-unknown`):

```text
<CARGO_TARGET_DIR or <parent-manifest-dir>/target>/<target-stem>/<profile>/puya-children/<alias>/
```

If `CARGO_TARGET_DIR` is unset, the parent manifest directory's `target/` is used and
shared by all children.

Files use the child crate/lib name `<crate>`:

- `<crate>.approval.teal` — emitted approval TEAL
- `<crate>.approval.teal.map` — VLQ source map for the approval TEAL
- `<crate>.approval.bin` — assembled AVM approval bytecode (raw bytes)
- `<crate>.clear.teal`, `<crate>.clear.teal.map`, `<crate>.clear.bin` — optional clear program
- `<crate>.lsig.teal`, `<crate>.lsig.teal.map`, `<crate>.lsig.bin` — LogicSig children
- `<crate>.arc56.json` — optional ARC-56 metadata (methods/signatures, schema totals,
  template variables, state keys/maps, events)
- `artifact.json` — versioned manifest (see below)
- `.artifact.stamp` — internal content hash used for parent cache invalidation

Children must define a `#[contract]` approval entry or a `#[logicsig]` entry. Raw
bytecode `.bin` artifacts are emitted by `rustc_codegen_puya` alongside TEAL/maps.

## `artifact.json` (schemaVersion 1)

```json
{
  "schemaVersion": 1,
  "alias": "proposal",
  "envPrefix": "PUYA_CHILD_PROPOSAL",
  "packageName": "proposal",
  "crateName": "proposal",
  "manifest": "/abs/path/to/proposal/Cargo.toml",
  "approvalProgram": "proposal.approval.bin",
  "clearStateProgram": "proposal.clear.bin",
  "logicsigProgram": null,
  "approvalTeal": "proposal.approval.teal",
  "clearStateTeal": "proposal.clear.teal",
  "logicsigTeal": null,
  "arc56": "proposal.arc56.json",
  "approvalProgramBytes": 123,
  "clearStateProgramBytes": 10,
  "logicsigProgramBytes": null,
  "files": ["proposal.approval.bin", "..."],
  "contentHash": "<32 hex chars FNV-1a-128 over sorted names+bytes>"
}
```

File fields are relative to the artifact directory and `null` when the artifact was not
emitted. `<crate>.arc56.json` is authoritative for schema totals, method signatures,
template variables, and storage metadata.

## Environment variables exposed to the parent compilation

All variables are absolute paths/strings and are visible to rustc/proc-macro expansion
during the parent build (`cargo-puya` removes inherited `PUYA_CHILD_*` variables first):

- `PUYA_CHILD_ARTIFACT_ROOT` — `.../puya-children` root directory
- `PUYA_CHILD_ALIASES` — comma-separated aliases in declaration order
- `PUYA_CHILD_<ALIAS>_DIR` — child artifact directory
- `PUYA_CHILD_<ALIAS>_CRATE` — child crate/lib name
- `PUYA_CHILD_<ALIAS>_ALIAS` — original alias
- `PUYA_CHILD_<ALIAS>_ARTIFACT_JSON` — path to `artifact.json`
- `PUYA_CHILD_<ALIAS>_APPROVAL_BIN` — path to `<crate>.approval.bin` when present
- `PUYA_CHILD_<ALIAS>_CLEAR_BIN` — path to `<crate>.clear.bin` when present
- `PUYA_CHILD_<ALIAS>_LOGICSIG_BIN` — path to `<crate>.lsig.bin` when present
- `PUYA_CHILD_<ALIAS>_ARC56` — path to `<crate>.arc56.json` when present

Example for alias `proposal`:

```rust
// Phase 5B macro expansion can use include_bytes!/include_str! with these paths so
// rustc dep-info tracks the child artifacts as inputs.
const APPROVAL: &[u8] =
    include_bytes!(concat!(env!("PUYA_CHILD_PROPOSAL_DIR"), "/proposal.approval.bin"));
```

## Caching and invalidation

- Parent crate `.fingerprint/<pkg>-*`, `build/<pkg>`, and top-level artifacts are
  invalidated when any child's artifact content hash changes (or its artifact directory
  was missing/repaired), and recompiled against the new `include_bytes!` content.
- If a child rebuilds but produces byte-identical artifacts, the artifact directory is
  left untouched (preserving mtimes) and the parent is not invalidated.
- A per-profile `.puya_backend_stamp` tracks backend path/len/mtime. When the codegen
  backend changes, `cargo-puya` invalidates `puya-sdk`/`puya-macros` and each contract
  crate being built (`.fingerprint/<crate>-*` + `build/<crate>`), leaving `core` cached,
  matching the parity/snapshot harness rules in `AGENTS.md`.
- Child source changes are detected by Cargo's normal fingerprints; the child is rebuilt
  first, and the content-hash comparison drives parent invalidation.

## Consumption via `compile_contract!` (Phase 5B)

See `crates/puya-sdk/COMPILED_CONTRACTS.md` for the SDK/macro API. `puya_sdk::compile_contract!`
reads these variables and expands `include_bytes!` against the staged approval/clear
bytecode plus parsed `<crate>.arc56.json` metadata (schema totals, method selectors,
template variables). Template-variable substitution (`compile_contract!(..., template_vars = {...})`)
uses the exported `PUYA_BUILD_*` build context to build a cached child variant under
`<CARGO_TARGET_DIR>/puya-template-variants/<ALIAS>/<hash>/`, passing the overrides to
`rustc_codegen_puya` through `PUYA_TEMPLATE_CONSTANTS_FILE`.
