//! Typed intermediate representation for Algorand AVM TEAL (v11+).

/// Optional source location metadata attached to an instruction (for source maps / debugging).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SourceSpan {
    pub file: String,
    pub line: u32,
    pub col: u32,
}

/// A complete TEAL program (e.g., an approval or clear-state program).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TealProgram {
    /// TEAL pragma version (default: 11).
    pub version: u32,
    /// Name of the entry-point subroutine called from top-level PC 0.
    pub entry: String,
    /// Subroutines included in this program (entry point first by convention).
    pub functions: Vec<TealFn>,
}

impl TealProgram {
    pub const DEFAULT_VERSION: u32 = 11;

    pub fn new(entry: impl Into<String>, functions: Vec<TealFn>) -> Self {
        Self {
            version: Self::DEFAULT_VERSION,
            entry: entry.into(),
            functions,
        }
    }
}

/// A single TEAL subroutine lowered from a MIR body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TealFn {
    /// Unique sanitized TEAL label name for this subroutine.
    pub name: String,
    /// Number of stack arguments (`proto A R` -> `A`).
    pub args: u8,
    /// Number of stack return values (`proto A R` -> `R`).
    pub returns: u8,
    /// Number of local frame slots (`0..locals`) zero-initialized after `proto`.
    pub locals: u8,
    /// Basic blocks in layout order.
    pub blocks: Vec<TealBlock>,
}

/// A basic block inside a [`TealFn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TealBlock {
    /// Unique label within the program (e.g. `approval_bb0`).
    pub label: String,
    /// Instructions in execution order.
    pub insts: Vec<TealInst>,
}

impl TealBlock {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            insts: Vec::new(),
        }
    }

    pub fn push(&mut self, op: TealOp) {
        self.insts.push(TealInst::new(op));
    }

    pub fn push_with_comment(&mut self, op: TealOp, comment: impl Into<String>) {
        self.insts.push(TealInst {
            op,
            span: None,
            comment: Some(comment.into()),
        });
    }
}

/// A single TEAL instruction with optional source span and human-readable comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TealInst {
    pub op: TealOp,
    pub span: Option<SourceSpan>,
    pub comment: Option<String>,
}

impl TealInst {
    pub fn new(op: TealOp) -> Self {
        Self {
            op,
            span: None,
            comment: None,
        }
    }
}

/// Typed Algorand AVM TEAL v11 opcodes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TealOp {
    // --- Constants ---
    PushInt(u64),
    PushBytes(Vec<u8>),
    IntC(u8),
    ByteC(u8),
    IntCBlock(Vec<u64>),
    ByteCBlock(Vec<Vec<u8>>),

    // --- Stack manipulation ---
    Pop,
    Dup,
    Dup2,
    DupN(u8),
    Swap,
    Dig(u8),
    Uncover(u8),
    Cover(u8),

    // --- Frame / locals (AVM v8+) ---
    Proto(u8, u8),
    FrameDig(i8),
    FrameBury(i8),

    // --- Uint64 arithmetic & bitwise ---
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    BitwiseNot,
    Shl,
    Shr,

    // --- Comparisons & boolean logic ---
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LogicalAnd,
    LogicalOr,
    LogicalNot,

    // --- Byte operations ---
    Extract3,
    Replace3,
    Concat,
    Len,
    Itob,
    Btoi,

    // --- Control flow ---
    Branch(String),
    BranchZero(String),
    BranchNonZero(String),
    Switch(Vec<String>),
    CallSub(String),
    RetSub,
    Return,
    Assert,
    Err,

    // --- Non-emitting comment line ---
    Comment(String),
}
