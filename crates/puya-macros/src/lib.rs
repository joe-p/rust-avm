//! Procedural macros for Algorand AVM Rust contracts:
//! - `#[approval]` / `#[clear]`: direct entry-point markers.
//! - `#[intrinsic("...")]`: marks AVM intrinsic stubs intercepted by `rustc_codegen_puya`.
//! - `#[packed]`: marks fixed-layout packed-bytes structs for storage and ABI boundaries.
//! - `#[contract]`, `#[method]`, `#[bare]`: ARC-4/ARC-56 contract & router generation.

mod abi_client;
mod compiled;
mod contract;
mod literals;
mod sha512_256;

use proc_macro::TokenStream;

/// Marks a function as the AVM approval program entry point.
#[proc_macro_attribute]
pub fn approval(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = "#[unsafe(export_name = \"__puya_approval\")]\n"
        .parse()
        .expect("valid attribute");
    out.extend(item);
    out
}

/// Marks a function as the AVM clear-state program entry point.
#[proc_macro_attribute]
pub fn clear(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = "#[unsafe(export_name = \"__puya_clear\")]\n"
        .parse()
        .expect("valid attribute");
    out.extend(item);
    out
}

/// Marks a function as a standalone AVM LogicSig program (`<crate>.teal`).
///
/// Options:
/// - `name = "..."`
/// - `avm_version = 11 | 12 | 13`
/// - `autosalt = true | false` (defaults to `true` for LogicSigs)
/// - `validate_encoding = "args" | "unsafe_disabled"` (defaults to `"args"`)
#[proc_macro_attribute]
pub fn logicsig(attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_logicsig(attr, item)
}

/// Marks a stub function as an AVM compiler intrinsic lowered directly to TEAL opcodes
/// by `rustc_codegen_puya`.
#[proc_macro_attribute]
pub fn intrinsic(attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_intrinsic(attr, item)
}

/// Marks a struct for packed-bytes representation (`extract`/`replace3` on a single AVM
/// `bytes` stack value) and generates `Packable`, `StateValue`, and `Arc4Codec` impls.
#[proc_macro_attribute]
pub fn packed(_attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_packed(item)
}

/// Marks a struct as an ARC-4 encoded struct (supporting fixed fields, bit-packed consecutive
/// `bool`s, dynamic fields with head/tail offset tables, and large-box field offset constants).
#[proc_macro_attribute]
pub fn arc4_struct(_attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_arc4_struct(item)
}

/// Marks a struct as an ARC-28 event (generates `Arc4Codec`, `Arc28Event`, and ARC-56 event metadata).
#[proc_macro_attribute]
pub fn event(attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_event(attr, item)
}

/// Marker attribute for an ARC-4 contract `__init__` method inside `#[puya_macros::contract] impl ...`
/// (runs automatically on `ApplicationID == 0`).
#[proc_macro_attribute]
pub fn init(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// Computes the 4-byte ARC-4 method/event selector (`SHA-512/256(sig)[..4]`) as a `&'static [u8; 4]`.
#[proc_macro]
pub fn selector(input: TokenStream) -> TokenStream {
    contract::expand_selector(input)
}

/// Unified contract attribute for contract shells, explicit contract impls, and contract
/// traits.
///
/// - On a `struct`: declares the concrete contract shell (storage initialization, direct
///   `#[state]` fields, ARC-56 state schema, generated `__puya_init()`, and shell metadata
///   options `name`, `key_type`, `state_totals(...)`, `avm_version`, `autosalt`,
///   `scratch_slots`, and `events`).
/// - On an inherent `impl`: declares explicit contract methods (`#[method]`), bare handlers
///   (`#[bare]`), initialization (`#[init]`), custom `approval_program()`, the ARC-4 router,
///   and inherent typed call clients. Implemented contract traits are discovered automatically;
///   the removed `interfaces = [...]` and `method_order` options are rejected with migration
///   diagnostics.
/// - On a `trait`: declares a unified contract trait combining storage getters
///   (bodyless methods returning a storage handle are inferred as getters; `#[state]` /
///   `#[state(...)]` overrides options, rewritten to default getters plus `pub` ZST
///   `__PuyaKey_<Trait>_<field>` markers and `__puya_storage:*` metadata), ARC-4 ABI methods
///   (`#[method]`, with default bodies or default stubs), and ordinary helper defaults. Traits
///   may extend supertraits (including generic state-only supertraits), preserve docs,
///   visibility, raw identifiers, and state-only generics, and receive the
///   `__puya_contract_trait` marker alias, a hidden `__puya_contract_trait_dispatch` method when
///   they have ABI methods, and a `__puya_client_<Trait>` typed call client. `#[bare]`,
///   `#[init]`, required non-ABI helpers, generic method-bearing traits, and `unsafe`/`auto`
///   traits are rejected with diagnostics.
///
/// The legacy `#[contract_state]`, `#[interface]`, and `interface_stub_impl!` macros were
/// removed; use `#[puya_sdk::contract]` on the trait and `impl Trait for Contract {}` for
/// default-only trait implementations.
#[proc_macro_attribute]
pub fn contract(attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_contract(attr, item)
}

/// Marker attribute for an ARC-4 ABI method inside `#[puya_macros::contract] impl ...`.
#[proc_macro_attribute]
pub fn method(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// Marker attribute for a bare application call handler inside `#[puya_macros::contract] impl ...`.
#[proc_macro_attribute]
pub fn bare(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// Embeds a compiled child contract produced by `cargo-puya`'s child-contract pipeline
/// (`[package.metadata.puya.child_contracts]`, see `crates/cargo-puya/CHILD_ARTIFACTS.md`).
///
/// Expression form returns a zero-sized `EmbeddedContract<C>` handle:
/// `let child = puya_sdk::compile_contract!("child_alias");`
///
/// Item form generates a named descriptor type (plus `METHOD_<NAME>` selector constants and
/// `CONTRACT` handle):
/// `puya_sdk::compile_contract!(pub struct Child = "child_alias");`
///
/// Optional arguments (expression and item forms):
/// - `template_vars = { "GREETING": "hey", "NUM": 5u64 }`
/// - `template_vars_prefix = "PRFX_"` (default `"TMPL_"`)
///
/// Template values must be string/byte-string/integer literals; the macro validates names and
/// kinds against the child ARC-56 metadata and builds a cached child variant via
/// `cargo-puya`. See `crates/puya-sdk/COMPILED_CONTRACTS.md` for generated constants, page
/// splitting/extra-page rules, `Arc4Create`, and limitations.
#[proc_macro]
pub fn compile_contract(input: TokenStream) -> TokenStream {
    compiled::expand_compile_contract(input)
}

/// Decodes a compile-time hexadecimal string literal into a `&'static [u8; N]` byte literal.
#[proc_macro]
pub fn hex(input: TokenStream) -> TokenStream {
    literals::expand_hex(input)
}

/// Decodes a compile-time RFC 4648 base32 string literal into a `&'static [u8; N]` byte literal.
#[proc_macro]
pub fn base32(input: TokenStream) -> TokenStream {
    literals::expand_base32(input)
}

/// Decodes a compile-time RFC 4648 base64 string literal into a `&'static [u8; N]` byte literal.
#[proc_macro]
pub fn base64(input: TokenStream) -> TokenStream {
    literals::expand_base64(input)
}

/// Decodes and checksum-validates a 58-character Algorand address into a `&'static [u8; 32]` byte literal.
#[proc_macro]
pub fn address_bytes(input: TokenStream) -> TokenStream {
    literals::expand_address_bytes(input)
}

/// Decodes and checksum-validates a 58-character Algorand address into an `puya_sdk::Address`.
#[proc_macro]
pub fn address(input: TokenStream) -> TokenStream {
    literals::expand_address(input)
}

/// Computes the 32-byte Algorand LogicSig address (`SHA-512/256("Program" || bytecode)`)
/// at compile time from a hex string literal (or `base64 = "..."`) and returns an `puya_sdk::Address`.
#[proc_macro]
pub fn logicsig_address(input: TokenStream) -> TokenStream {
    literals::expand_logicsig_address(input)
}

/// Encodes a compile-time decimal literal into a `&'static [u8; BITS / 8]` ARC-4 `ufixed` byte literal.
#[proc_macro]
pub fn ufixed_bytes(input: TokenStream) -> TokenStream {
    literals::expand_ufixed_bytes(input)
}

/// Encodes a compile-time decimal literal into an `puya_sdk::arc4::UFixed<BITS, M>`.
#[proc_macro]
pub fn ufixed(input: TokenStream) -> TokenStream {
    literals::expand_ufixed(input)
}

/// ARC-65 logged assertion: when `cond` is false, logs `"{prefix}:{code}"` or
/// `"{prefix}:{code}:{message}"` (default `prefix = "ERR"`) and aborts (`err`).
/// Validates at compile time that neither `prefix`, `code`, nor `message` contains `:`.
#[proc_macro]
pub fn logged_assert(input: TokenStream) -> TokenStream {
    contract::expand_logged_assert(input)
}

/// ARC-65 unconditional logged error: logs `"{prefix}:{code}"` or
/// `"{prefix}:{code}:{message}"` (default `prefix = "ERR"`) and aborts (`err`).
/// Validates at compile time that neither `prefix`, `code`, nor `message` contains `:`.
#[proc_macro]
pub fn logged_err(input: TokenStream) -> TokenStream {
    contract::expand_logged_err(input)
}

/// Matches an ARC-65 error string (`"ERR:"` prefix) against expected message constants with an
/// explicit default branch and optional `ok => ...` branch for non-ARC-65 results.
///
/// Syntax: `match_arc65_error!(error, PATTERN => ACTION, ..., _ => DEFAULT [, ok => ACTION])`.
#[proc_macro]
pub fn match_arc65_error(input: TokenStream) -> TokenStream {
    contract::expand_match_arc65_error(input)
}
