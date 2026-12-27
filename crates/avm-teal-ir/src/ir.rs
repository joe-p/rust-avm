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
    Extract(u8, u8),
    Extract3,
    ExtractUint16,
    ExtractUint32,
    ExtractUint64,
    Replace3,
    Substring3,
    GetByte,
    SetByte,
    Concat,
    Len,
    BitLen,
    BZero,
    Itob,
    Btoi,

    // --- Arbitrary-precision byte arithmetic & bitwise (UInt512 / big-int) ---
    BAdd,
    BSub,
    BMul,
    BDiv,
    BMod,
    BLt,
    BLe,
    BGt,
    BGe,
    BEq,
    BNe,
    BAnd,
    BOr,
    BXor,
    BNot,

    // --- Logging ---
    Log,

    // --- Global & Local state ---
    AppGlobalGet,
    AppGlobalGetEx,
    AppGlobalPut,
    AppGlobalDel,
    AppLocalGet,
    AppLocalGetEx,
    AppLocalPut,
    AppLocalDel,
    AppOptedIn,

    // --- Box storage (AVM v8+) ---
    BoxCreate,
    BoxExtract,
    BoxReplace,
    BoxDel,
    BoxLen,
    BoxGet,
    BoxPut,
    BoxResize,
    BoxSplice,

    // --- Transaction & Global fields ---
    Txn(String),
    Txna(String, u8),
    Txnas(String),
    Gtxn(u8, String),
    Gtxns(String),
    Gtxnsa(String, u8),
    Gtxnsas(String),
    Global(String),

    // --- Inner transactions ---
    ItxnBegin,
    ItxnField(String),
    ItxnNext,
    ItxnSubmit,
    Itxn(String),
    Itxna(String, u8),

    // --- Crypto & Account/Asset/App params ---
    Sha256,
    Sha512_256,
    Keccak256,
    Ed25519VerifyBare,
    Balance,
    MinBalance,
    AcctParamsGet(String),
    AssetHoldingGet(String),
    AssetParamsGet(String),
    AppParamsGet(String),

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
            // Constants, frame/local loads, and 0-arg field reads: push 1
            TealOp::PushInt(_)
            | TealOp::PushBytes(_)
            | TealOp::IntC(_)
            | TealOp::ByteC(_)
            | TealOp::FrameDig(_)
            | TealOp::LocalGet(_)
            | TealOp::Txn(_)
            | TealOp::Txna(_, _)
            | TealOp::Gtxn(_, _)
            | TealOp::Global(_)
            | TealOp::Itxn(_)
            | TealOp::Itxna(_, _) => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: 1,
            },

            // Declarations, comments, and 0-pop/0-push inner-txn markers: no stack effect
            TealOp::IntCBlock(_)
            | TealOp::ByteCBlock(_)
            | TealOp::Proto(_, _)
            | TealOp::Comment(_)
            | TealOp::ItxnBegin
            | TealOp::ItxnNext
            | TealOp::ItxnSubmit => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: 0,
            },

            // Pop / store / assert / 1-arg sinks: pop 1, push 0
            TealOp::Pop
            | TealOp::FrameBury(_)
            | TealOp::LocalSet(_)
            | TealOp::Assert
            | TealOp::Log
            | TealOp::AppGlobalDel
            | TealOp::ItxnField(_) => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 0,
            },

            // 2-arg sinks: pop 2, push 0
            TealOp::AppGlobalPut
            | TealOp::AppLocalDel
            | TealOp::BoxPut
            | TealOp::BoxResize => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 0,
            },

            // 3-arg sinks: pop 3, push 0
            TealOp::AppLocalPut | TealOp::BoxReplace => StackEffect::Normal {
                min_depth: 3,
                pops: 3,
                pushes: 0,
            },

            // 4-arg sinks: pop 4, push 0
            TealOp::BoxSplice => StackEffect::Normal {
                min_depth: 4,
                pops: 4,
                pushes: 0,
            },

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
            | TealOp::Concat
            | TealOp::ExtractUint16
            | TealOp::ExtractUint32
            | TealOp::ExtractUint64
            | TealOp::GetByte
            | TealOp::BAdd
            | TealOp::BSub
            | TealOp::BMul
            | TealOp::BDiv
            | TealOp::BMod
            | TealOp::BLt
            | TealOp::BLe
            | TealOp::BGt
            | TealOp::BGe
            | TealOp::BEq
            | TealOp::BNe
            | TealOp::BAnd
            | TealOp::BOr
            | TealOp::BXor
            | TealOp::AppLocalGet
            | TealOp::AppOptedIn
            | TealOp::BoxCreate
            | TealOp::Gtxnsas(_) => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 1,
            },

            // Unary ops: pop 1, push 1
            TealOp::BitwiseNot
            | TealOp::LogicalNot
            | TealOp::Extract(_, _)
            | TealOp::Len
            | TealOp::BitLen
            | TealOp::BZero
            | TealOp::Itob
            | TealOp::Btoi
            | TealOp::BNot
            | TealOp::AppGlobalGet
            | TealOp::BoxDel
            | TealOp::Txnas(_)
            | TealOp::Gtxns(_)
            | TealOp::Gtxnsa(_, _)
            | TealOp::Sha256
            | TealOp::Sha512_256
            | TealOp::Keccak256
            | TealOp::Balance
            | TealOp::MinBalance => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 1,
            },

            // 1-in, 2-out ops: pop 1, push 2
            TealOp::BoxLen
            | TealOp::BoxGet
            | TealOp::AcctParamsGet(_)
            | TealOp::AssetParamsGet(_)
            | TealOp::AppParamsGet(_) => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 2,
            },

            // 2-in, 2-out ops: pop 2, push 2
            TealOp::AppGlobalGetEx | TealOp::AssetHoldingGet(_) => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 2,
            },

            // 3-in, 2-out ops: pop 3, push 2
            TealOp::AppLocalGetEx => StackEffect::Normal {
                min_depth: 3,
                pops: 3,
                pushes: 2,
            },

            // Ternary ops: pop 3, push 1
            TealOp::Extract3
            | TealOp::Replace3
            | TealOp::Substring3
            | TealOp::SetByte
            | TealOp::BoxExtract
            | TealOp::Ed25519VerifyBare => StackEffect::Normal {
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
