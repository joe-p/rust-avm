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

    // --- Virtual locals (pre-allocation IR; lowered by `alloc::allocate_frames`) ---
    LocalGet(u32),
    LocalSet(u32),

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

/// Static stack discipline of a [`TealOp`], used by stackification and stack analyses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackEffect {
    /// Instruction with statically known stack behavior (does not transfer control).
    Normal {
        /// Minimum number of elements that must exist on the evaluation stack above any
        /// preserved value below (e.g., `Dig(n)` reads `n + 1` deep without popping).
        min_depth: usize,
        /// Number of elements popped from the stack.
        pops: usize,
        /// Number of elements pushed onto the stack.
        pushes: usize,
    },
    /// Control-flow instruction or unknown call boundary across which stack values
    /// cannot safely remain live.
    ControlFlow,
}

impl TealOp {
    /// Returns the static stack effect of this instruction.
    ///
    /// `callee_sig` resolves a `CallSub` target label to `(args, returns)`.
    pub fn stack_effect<F>(&self, callee_sig: F) -> StackEffect
    where
        F: Fn(&str) -> Option<(u8, u8)>,
    {
        match self {
            // Constants & frame/local loads: push 1
            TealOp::PushInt(_)
            | TealOp::PushBytes(_)
            | TealOp::IntC(_)
            | TealOp::ByteC(_)
            | TealOp::FrameDig(_)
            | TealOp::LocalGet(_) => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: 1,
            },

            // Declarations & comments: no stack effect
            TealOp::IntCBlock(_)
            | TealOp::ByteCBlock(_)
            | TealOp::Proto(_, _)
            | TealOp::Comment(_) => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: 0,
            },

            // Pop / store / assert: pop 1
            TealOp::Pop | TealOp::FrameBury(_) | TealOp::LocalSet(_) | TealOp::Assert => {
                StackEffect::Normal {
                    min_depth: 1,
                    pops: 1,
                    pushes: 0,
                }
            }

            // Stack manipulation
            TealOp::Dup => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 2,
            },
            TealOp::Dup2 => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 4,
            },
            TealOp::DupN(n) => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 1 + usize::from(*n),
            },
            TealOp::Swap => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 2,
            },
            TealOp::Dig(n) => StackEffect::Normal {
                min_depth: usize::from(*n) + 1,
                pops: 0,
                pushes: 1,
            },
            TealOp::Uncover(n) | TealOp::Cover(n) => {
                let d = usize::from(*n) + 1;
                StackEffect::Normal {
                    min_depth: d,
                    pops: d,
                    pushes: d,
                }
            }

            // Binary ops: pop 2, push 1
            TealOp::Add
            | TealOp::Sub
            | TealOp::Mul
            | TealOp::Div
            | TealOp::Mod
            | TealOp::BitwiseAnd
            | TealOp::BitwiseOr
            | TealOp::BitwiseXor
            | TealOp::Shl
            | TealOp::Shr
            | TealOp::Eq
            | TealOp::Ne
            | TealOp::Lt
            | TealOp::Le
            | TealOp::Gt
            | TealOp::Ge
            | TealOp::LogicalAnd
            | TealOp::LogicalOr
            | TealOp::Concat => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 1,
            },

            // Unary ops: pop 1, push 1
            TealOp::BitwiseNot
            | TealOp::LogicalNot
            | TealOp::Len
            | TealOp::Itob
            | TealOp::Btoi => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 1,
            },

            // Ternary byte ops: pop 3, push 1
            TealOp::Extract3 | TealOp::Replace3 => StackEffect::Normal {
                min_depth: 3,
                pops: 3,
                pushes: 1,
            },

            // Subroutine call
            TealOp::CallSub(label) => match callee_sig(label) {
                Some((args, returns)) => StackEffect::Normal {
                    min_depth: usize::from(args),
                    pops: usize::from(args),
                    pushes: usize::from(returns),
                },
                None => StackEffect::ControlFlow,
            },

            // Control-flow transfers
            TealOp::Branch(_)
            | TealOp::BranchZero(_)
            | TealOp::BranchNonZero(_)
            | TealOp::Switch(_)
            | TealOp::RetSub
            | TealOp::Return
            | TealOp::Err => StackEffect::ControlFlow,
        }
    }
}
