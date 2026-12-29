//! Puya IR backend integration (MIR -> Puya IR -> Puya MIR/TEAL/ussemble).
//!
//! Pipeline: `rustc_codegen_avm` lowers MIR to a `puya_ir::Program` (value-based
//! SSA, AVM/SDK intrinsics as `Intrinsic` nodes), runs rust-avm gap passes (ICF,
//! constant/crypto folding, equality-chain match folding), then Puya's
//! `optimize_program_ir`/`destructure_ssa`/`validate_program` ->
//! `puya_mir` -> `puya_teal` -> `puya_ussemble` (TEAL + source map/template vars).
//!
//! Puya optimization level is controlled by `AVM_PUYA_OPT_LEVEL` (default `2`).

pub mod aggregate_cleanup;
pub mod arc4_bridge;
pub mod builder;
pub mod diamond_select;
pub mod gap;
pub mod intrinsics;
pub mod lower;
pub mod pipeline;
pub mod puya_lib;
pub mod span;
pub mod struct_box_fusion;
pub mod template_vars;
pub mod validation;

/// Returns the Puya optimization level from `AVM_PUYA_OPT_LEVEL` (default: `2`).
#[allow(dead_code)]
pub fn puya_opt_level() -> u32 {
    std::env::var("AVM_PUYA_OPT_LEVEL")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2)
}
