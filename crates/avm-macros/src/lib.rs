//! Procedural macros for Algorand AVM Rust contracts.
//!
//! Phase 1 provides lightweight entry-point marker attributes (`#[approval]`, `#[clear]`)
//! that export unmangled entry-point symbols recognized by `rustc_codegen_avm`.
//! Full ARC-4/56 contract & method routing macros will be added in Phase 3.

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
