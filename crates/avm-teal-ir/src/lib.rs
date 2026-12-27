//! Pure-Rust typed TEAL IR, frame allocator, peephole optimizer, and text emitter.
//!
//! This crate has zero dependencies on `rustc_private` so it can be unit-tested
//! quickly and independently of the compiler driver.

pub mod emit;
pub mod ir;

pub use emit::emit_teal;
pub use ir::{SourceSpan, TealBlock, TealFn, TealInst, TealOp, TealProgram};
