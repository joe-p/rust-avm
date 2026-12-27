//! Pure-Rust typed TEAL IR, frame allocator, peephole optimizer, and text emitter.
//!
//! This crate has zero dependencies on `rustc_private` so it can be unit-tested
//! quickly and independently of the compiler driver.

pub mod alloc;
pub mod emit;
pub mod ir;
pub mod stackify;

pub use alloc::{FrameAllocError, MAX_LOCAL_SLOTS, allocate_fn_frames, allocate_frames};
pub use emit::emit_teal;
pub use ir::{SourceSpan, StackEffect, TealBlock, TealFn, TealInst, TealOp, TealProgram};
pub use stackify::{stackify_fn, stackify_program};
