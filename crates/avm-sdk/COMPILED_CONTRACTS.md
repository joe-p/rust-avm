# Compile-time child contracts (`compile_contract!` / `arc4_create`)

Phase 5B adds compile-time embedding of child contracts built by `cargo-avm`. A parent
contract declares its children in `Cargo.toml` (Phase 5A; see
`crates/cargo-avm/CHILD_ARTIFACTS.md`), builds with `cargo-avm`, and embeds the staged
child bytecode/metadata with `avm_sdk::compile_contract!`.

```toml
# parent/Cargo.toml
[package.metadata.avm.child_contracts]
proposal = "../proposal"
```

```rust
#![no_std]
use avm_sdk::{arc4::Arc4Create, AppId, String};

// Item form: generates a zero-sized descriptor type plus per-method selector constants.
avm_sdk::compile_contract!(pub struct Proposal = "proposal");

#[avm_sdk::contract]
pub struct Registry;

#[avm_sdk::contract]
impl Registry {
    #[avm_sdk::method]
    pub fn open_proposal(&self, title: String) -> AppId {
        // Use the descriptor's constants directly, or use the expression form:
        let child = avm_sdk::compile_contract!("proposal");
        Arc4Create::new(&child, Proposal::METHOD_CREATE)
            .args((title,))
            .submit_created()
    }
}
```

Build the parent (and children) offline with
`target/debug/cargo-avm build --offline --manifest-path parent/Cargo.toml`.

## Generated descriptor

`compile_contract!` reads the child's `AVM_CHILD_<ALIAS>_*` environment variables and
generates a zero-sized marker type implementing `avm_sdk::compiled::CompiledContract`
(and `EmbeddedContract<C>` is a zero-sized handle carrying the marker type):

- `ALIAS`, `CRATE_NAME`
- `APPROVAL_PROGRAM` (full bytes), `APPROVAL_PROGRAM_LEN`,
  `APPROVAL_PROGRAM_PAGE_0..3`, `APPROVAL_PROGRAM_PAGE_COUNT`
- `CLEAR_STATE_PROGRAM` (full bytes), `CLEAR_STATE_PROGRAM_LEN`,
  `CLEAR_STATE_PROGRAM_PAGE_0..3`, `CLEAR_STATE_PROGRAM_PAGE_COUNT`
- `EXTRA_PROGRAM_PAGES`
- `GLOBAL_UINTS`, `GLOBAL_BYTES`, `LOCAL_UINTS`, `LOCAL_BYTES` (from ARC-56 schema totals)
- `METHOD_METADATA`: newline-separated
  `name<TAB>signature<TAB>selector-hex<TAB>create-actions<TAB>call-actions<TAB>readonly`
- `TEMPLATE_VARIABLES`: semicolon-separated `NAME:AVMUint64|AVMBytes`
- `method_selector(name)` / `template_variable_kind(name)` lookups
- Item form only: `METHOD_<UPPER_SNAKE>` per-method `&'static [u8; 4]` selector constants
  and `CONTRACT: EmbeddedContract<Self>`.

Expressions use `include_bytes!` (so Cargo/rustc dep-info tracks the staged child artifacts
and parent invalidation follows child content changes). Page slicing is deterministic and
matches AVM/Puya semantics:

- each approval/clear program page value is at most `4096` bytes (`MAX_PROGRAM_PAGE_BYTES`),
  up to `4` pages per program;
- combined approval + clear program size is at most `16384` bytes;
- `EXTRA_PROGRAM_PAGES = (approval_len + clear_len - 1) / 2048` (0 for empty), matching
  Puya's `calculate_extra_program_pages` / AVM's 2048-byte app-page budget.

The full `APPROVAL_PROGRAM`/`CLEAR_STATE_PROGRAM` constants are available for inspection,
but AVM stack values are limited to 4096 bytes: use the page constants (as `Arc4Create`
does) to materialize/deploy large programs.

## Typed creation (`madefactory`/`arc4_create`)

`avm_sdk::compiled::Arc4Create` (re-exported as `avm_sdk::Arc4Create` and
`avm_sdk::arc4::Arc4Create`) builds on the Phase 2 `AbiCallArgs`, `AbiTxnGroup`,
`InnerTxnFee`, and `AbiCallReceipt` helpers and sets all creation fields:

- approval/clear program pages (only non-empty pages are emitted);
- `ExtraProgramPages` (omitted when zero);
- schema totals `GlobalNumUint` / `GlobalNumByteSlice` / `LocalNumUint` / `LocalNumByteSlice`
  (omitted when zero), with optional per-call overrides via
  `.global_uints()`, `.global_bytes()`, `.local_uints()`, `.local_bytes()`,
  `.schema(...)`, `.extra_program_pages(...)`;
- ARC-4 selector + encoded tuple args (`.args(...)`), optional preceding inner transactions
  (`.txns(...)`), fee (`.fee(InnerTxnFee)` / `.exact_fee(u64)`), and optional
  `.on_completion(OnCompletion)`.

Submission returns `AbiCallReceipt` metadata (`created_application_id()`,
`return_value::<R>()`, group index/size), or use convenience methods:
`submit()`, `submit_receipt()`, `submit_created() -> AppId`,
`submit_ret::<R>()`, `submit_created_ret::<R>() -> (AppId, R)`,
`submit_ret_receipt::<R>()`. Free helpers `avm_sdk::arc4_create`,
`arc4_create_app`, and `arc4_create_ret` wrap the common paths.

## Template variables

Children using `template_var::<T>("NAME")` / `template_var_raw::<T>("FULL_NAME")` can be
parameterized at parent compile time:

```rust
let child = avm_sdk::compile_contract!(
    "proposal",
    template_vars = { "GREETING": "hey", "NUM": 5u64 },
);
// For a custom prefix (e.g. template_var_raw("PRFX_GREETING")):
let child = avm_sdk::compile_contract!(
    "proposal",
    template_vars = { "GREETING": "hi" },
    template_vars_prefix = "PRFX_",
);
```

Template values must be compile-time literals (`"..."`, `b"..."`, or integer literals);
runtime expressions cannot be substituted at compile time. The macro validates names and
`AVMUint64`/`AVMBytes` kinds against the child's ARC-56 `templateVariables` metadata, then
uses `cargo-avm` to build/cache a child variant under
`<CARGO_TARGET_DIR>/avm-template-variants/<ALIAS>/<hash>/` (passing the literal values via
`AVM_TEMPLATE_CONSTANTS_FILE` to `rustc_codegen_avm`). Variants are cached by child artifact
content hash, template assignment set, and backend identity. Unspecified template variables
keep the assembler defaults (0 / empty).

## Limitations

- The child must be a Rust `#[contract]` crate built by `cargo-avm` and declared under
  `[package.metadata.avm.child_contracts]`. LogicSig children are not supported by
  `compile_contract!` / `arc4_create`.
- External, legacy, or TEALScript artifacts (e.g. manually extracted `.bin`/TEAL pages)
  are not discoverable by `compile_contract!`; continue embedding them manually
  (`include_bytes!`, `base64!`, or a hand-written `CompiledContract` impl) and deploy with
  `Arc4Create` or the lower-level `itxn` helpers.
- Building a parent that uses `compile_contract!` requires `cargo-avm build` environment
  variables (`AVM_CHILD_*`, and for templates `AVM_BUILD_*`/`AVM_CARGO_AVM_BIN`).
- Template-variable substitution rebuilds a child variant in a cached nested `cargo-avm`
  target directory on first use (subsequent builds reuse the cached variant).
