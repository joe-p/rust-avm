//! Pure-Rust typed TEAL IR, frame allocator, peephole optimizer, ICF, constant pooling,
//! VLQ source maps, and text emitter.
//!
//! This crate has zero dependencies on `rustc_private` so it can be unit-tested
//! quickly and independently of the compiler driver.

pub mod alloc;
pub mod cfg;
pub mod constpool;
pub mod crypto_fold;
pub mod cse;
pub mod emit;
pub mod icf;
pub mod inline;
pub mod ipa;
pub mod ir;
pub mod lstack;
pub mod opt;
pub mod sccp;
pub mod sourcemap;
pub mod stackify;
pub mod validate;

pub use alloc::{FrameAllocError, MAX_LOCAL_SLOTS, allocate_fn_frames, allocate_frames};
pub use constpool::pool_constants;
pub use emit::emit_teal;
pub use icf::fold_identical_functions;
pub use inline::inline_program;
pub use ir::{
    SourceSpan, StackEffect, TealBlock, TealFn, TealInst, TealOp, TealProgram,
    estimate_bytecode_size, varuint_len,
};
pub use opt::{compact_local_slots, optimize_fn, optimize_pre_alloc, optimize_program};
pub use sourcemap::{decode_pc_mappings, decode_vlq, emit_teal_with_sourcemap, encode_vlq};
pub use stackify::{stackify_fn, stackify_program};
pub use validate::{ProgramMode, TealValidationError, validate_program};
