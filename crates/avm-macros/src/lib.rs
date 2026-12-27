//! Procedural macros for Algorand AVM Rust contracts:
//! - `#[approval]` / `#[clear]`: direct entry-point markers.
//! - `#[intrinsic("...")]`: marks AVM intrinsic stubs intercepted by `rustc_codegen_avm`.
//! - `#[packed]`: marks fixed-layout packed-bytes structs for storage and ABI boundaries.
//! - `#[contract]`, `#[method]`, `#[bare]`: ARC-4/ARC-56 contract & router generation.

mod contract;
mod sha512_256;

use proc_macro::TokenStream;

/// Marks a function as the AVM approval program entry point.
#[proc_macro_attribute]
pub fn approval(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = "#[unsafe(export_name = \"__avm_approval\")]\n"
        .parse()
        .expect("valid attribute");
    out.extend(item);
    out
}

/// Marks a function as the AVM clear-state program entry point.
#[proc_macro_attribute]
pub fn clear(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = "#[unsafe(export_name = \"__avm_clear\")]\n"
        .parse()
        .expect("valid attribute");
    out.extend(item);
    out
}

/// Marks a stub function as an AVM compiler intrinsic lowered directly to TEAL opcodes
/// by `rustc_codegen_avm`.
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

/// Marks a contract `struct` (storage initialization + ARC-56 state schema) or `impl` block
/// (ARC-4 method selector dispatch router + ARC-56 method metadata).
#[proc_macro_attribute]
pub fn contract(attr: TokenStream, item: TokenStream) -> TokenStream {
    contract::expand_contract(attr, item)
}

/// Marker attribute for an ARC-4 ABI method inside `#[avm_macros::contract] impl ...`.
#[proc_macro_attribute]
pub fn method(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// Marker attribute for a bare application call handler inside `#[avm_macros::contract] impl ...`.
#[proc_macro_attribute]
pub fn bare(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}
