//! Typed intermediate representation for Algorand AVM TEAL (v11+).

use std::collections::BTreeSet;

/// Optional source location metadata attached to an instruction (for source maps / debugging).
///
/// `line` is 1-based and `col` is 0-based (matching `rustc_span::Loc`).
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
    /// Optional `#pragma autosalt true|false` directive (AVM v11–v13).
    pub autosalt: Option<bool>,
    /// Name of the entry-point subroutine called from top-level PC 0.
    pub entry: String,
    /// Frequency-sorted `intcblock` constant pool emitted at program start (if non-empty).
    pub intc_block: Vec<u64>,
    /// Frequency-sorted `bytecblock` constant pool emitted at program start (if non-empty).
    pub bytec_block: Vec<Vec<u8>>,
    /// Subroutines included in this program (entry point first by convention).
    pub functions: Vec<TealFn>,
    /// Subroutine labels marked `#[inline(never)]` that the TEAL inliner must preserve.
    pub no_inline_fns: BTreeSet<String>,
}

impl TealProgram {
    pub const DEFAULT_VERSION: u32 = 11;

    pub fn new(entry: impl Into<String>, functions: Vec<TealFn>) -> Self {
        Self {
            version: Self::DEFAULT_VERSION,
            autosalt: None,
            entry: entry.into(),
            intc_block: Vec::new(),
            bytec_block: Vec::new(),
            functions,
            no_inline_fns: BTreeSet::new(),
        }
    }

    /// Returns `true` when the program must emit a top-level `callsub <entry>; return`
    /// trampoline (required whenever `<entry>` uses a `proto` frame for arguments/locals
    /// or is invoked recursively via `callsub`).
    ///
    /// When `false`, `<entry>` executes directly at top level with `retsub` lowered to
    /// `return`, saving 7 bytes (`callsub` + `return` + `proto`).
    pub fn uses_entry_trampoline(&self) -> bool {
        let Some(entry_fn) = self.functions.iter().find(|f| f.name == self.entry) else {
            return true;
        };
        if entry_fn.args != 0 || entry_fn.locals != 0 {
            return true;
        }
        for func in &self.functions {
            for block in &func.blocks {
                for inst in &block.insts {
                    if matches!(&inst.op, TealOp::CallSub(t) if t == &self.entry) {
                        return true;
                    }
                    if func.name == self.entry
                        && matches!(inst.op, TealOp::FrameDig(_) | TealOp::FrameBury(_))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Returns the `intcblock` pool index for `value` if it is pooled in the top 4
    /// 1-byte `intc_0..3` slots.
    pub fn fast_intc_index(&self, value: u64) -> Option<u8> {
        self.intc_block
            .iter()
            .take(4)
            .position(|&v| v == value)
            .map(|idx| idx as u8)
    }
}

/// Returns the number of bytes required to encode `n` as an AVM unsigned varint (LEB128).
pub fn varuint_len(mut n: u64) -> usize {
    let mut len = 1;
    while n >= 0x80 {
        n >>= 7;
        len += 1;
    }
    len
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
    PushInts(Vec<u64>),
    PushBytes(Vec<u8>),
    PushBytess(Vec<Vec<u8>>),
    IntC(u8),
    ByteC(u8),
    IntCBlock(Vec<u64>),
    ByteCBlock(Vec<Vec<u8>>),
    TemplateInt(String),
    TemplateBytes(String),

    // --- Stack manipulation ---
    Pop,
    PopN(u8),
    Dup,
    Dup2,
    DupN(u8),
    Swap,
    Dig(u8),
    Bury(u8),
    Uncover(u8),
    Cover(u8),

    // --- Frame / locals (AVM v8+) & scratch slots ---
    Proto(u8, u8),
    FrameDig(i8),
    FrameBury(i8),
    Load(u8),
    Store(u8),
    Loads,
    Stores,

    // --- Virtual locals (pre-allocation IR; lowered by `alloc::allocate_frames`) ---
    LocalGet(u32),
    LocalSet(u32),

    // --- Uint64 arithmetic & bitwise ---
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Exp,
    Sqrt,
    Addw,
    Mulw,
    Expw,
    Divmodw,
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
    Select,

    // --- Byte operations ---
    Extract(u8, u8),
    Extract3,
    ExtractUint16,
    ExtractUint32,
    ExtractUint64,
    Replace2(u8),
    Replace3,
    Substring(u8, u8),
    Substring3,
    GetByte,
    SetByte,
    GetBit,
    SetBit,
    Concat,
    Len,
    BitLen,
    BZero,
    Itob,
    Btoi,
    Base64Decode(String),

    // --- Arbitrary-precision byte arithmetic & bitwise (UInt512 / big-int) ---
    BAdd,
    BSub,
    BMul,
    BDiv,
    BMod,
    BSqrt,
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

    // --- Box storage (AVM v8+ & AVM v13 app_box_*) ---
    BoxCreate,
    BoxExtract,
    BoxReplace,
    BoxDel,
    BoxLen,
    BoxGet,
    BoxPut,
    BoxResize,
    BoxSplice,
    AppBoxCreate,
    AppBoxDel,
    AppBoxExtract,
    AppBoxGet,
    AppBoxLen,
    AppBoxPut,
    AppBoxReplace,
    AppBoxResize,
    AppBoxSplice,

    // --- Transaction, Group & Global fields ---
    Txn(String),
    Txna(String, u8),
    Txnas(String),
    Gtxn(u8, String),
    Gtxns(String),
    Gtxna(u8, String, u8),
    Gtxnas(u8, String),
    Gtxnsa(String, u8),
    Gtxnsas(String),
    Gaid(u8),
    Gaids,
    Gload(u8, u8),
    Gloads(u8),
    Gloadss,
    Global(String),
    Block(String),
    Arg(u8),
    Args,

    // --- Inner transactions ---
    ItxnBegin,
    ItxnField(String),
    ItxnNext,
    ItxnSubmit,
    Itxn(String),
    Itxna(String, u8),
    Itxnas(String),
    Gitxn(u8, String),
    Gitxna(u8, String, u8),
    Gitxnas(u8, String),

    // --- Crypto & Account/Asset/App/Voter params (AVM v1–v13) ---
    Sha256,
    Sha512_256,
    Sha3_256,
    Keccak256,
    Sha512,
    Ed25519Verify,
    Ed25519VerifyBare,
    EcdsaVerify(String),
    EcdsaPkDecompress(String),
    EcdsaPkRecover(String),
    VrfVerify(String),
    EcAdd(String),
    EcScalarMul(String),
    EcPairingCheck(String),
    EcMultiScalarMul(String),
    EcSubgroupCheck(String),
    EcMapTo(String),
    OnlineStake,
    Mimc(String),
    FalconVerify,
    Poseidon2(String),
    Balance,
    MinBalance,
    AcctParamsGet(String),
    AssetHoldingGet(String),
    AssetParamsGet(String),
    AppParamsGet(String),
    AppParamsSet(String),
    VoterParamsGet(String),

    // --- Control flow ---
    Branch(String),
    BranchZero(String),
    BranchNonZero(String),
    Switch(Vec<String>),
    Match(Vec<String>),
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
            | TealOp::TemplateInt(_)
            | TealOp::TemplateBytes(_)
            | TealOp::IntC(_)
            | TealOp::ByteC(_)
            | TealOp::FrameDig(_)
            | TealOp::LocalGet(_)
            | TealOp::Load(_)
            | TealOp::Txn(_)
            | TealOp::Txna(_, _)
            | TealOp::Gtxn(_, _)
            | TealOp::Gtxna(_, _, _)
            | TealOp::Gaid(_)
            | TealOp::Gload(_, _)
            | TealOp::Global(_)
            | TealOp::Arg(_)
            | TealOp::OnlineStake
            | TealOp::Itxn(_)
            | TealOp::Itxna(_, _)
            | TealOp::Gitxn(_, _)
            | TealOp::Gitxna(_, _, _) => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: 1,
            },

            // Multi-constant pushes
            TealOp::PushInts(vals) => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: vals.len(),
            },
            TealOp::PushBytess(vals) => StackEffect::Normal {
                min_depth: 0,
                pops: 0,
                pushes: vals.len(),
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
            | TealOp::Store(_)
            | TealOp::Assert
            | TealOp::Log
            | TealOp::AppGlobalDel
            | TealOp::ItxnField(_)
            | TealOp::AppParamsSet(_) => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 0,
            },

            // 2-arg sinks: pop 2, push 0
            TealOp::AppGlobalPut
            | TealOp::AppLocalDel
            | TealOp::BoxPut
            | TealOp::BoxResize
            | TealOp::Stores => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 0,
            },

            // 3-arg sinks: pop 3, push 0
            TealOp::AppLocalPut
            | TealOp::BoxReplace
            | TealOp::AppBoxPut
            | TealOp::AppBoxResize => StackEffect::Normal {
                min_depth: 3,
                pops: 3,
                pushes: 0,
            },

            // 4-arg sinks: pop 4, push 0
            TealOp::BoxSplice | TealOp::AppBoxReplace => StackEffect::Normal {
                min_depth: 4,
                pops: 4,
                pushes: 0,
            },

            // 5-arg sinks: pop 5, push 0
            TealOp::AppBoxSplice => StackEffect::Normal {
                min_depth: 5,
                pops: 5,
                pushes: 0,
            },

            // Stack manipulation
            TealOp::PopN(n) => StackEffect::Normal {
                min_depth: usize::from(*n),
                pops: usize::from(*n),
                pushes: 0,
            },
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
            TealOp::Bury(n) => {
                let d = usize::from(*n);
                StackEffect::Normal {
                    min_depth: d + 1,
                    pops: d + 1,
                    pushes: d,
                }
            }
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
            | TealOp::Exp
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
            | TealOp::Replace2(_)
            | TealOp::ExtractUint16
            | TealOp::ExtractUint32
            | TealOp::ExtractUint64
            | TealOp::GetByte
            | TealOp::GetBit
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
            | TealOp::AppBoxDel
            | TealOp::Gtxnsas(_)
            | TealOp::Gloadss
            | TealOp::EcAdd(_)
            | TealOp::EcScalarMul(_)
            | TealOp::EcPairingCheck(_)
            | TealOp::EcMultiScalarMul(_) => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 1,
            },

            // Unary ops: pop 1, push 1
            TealOp::Sqrt
            | TealOp::BSqrt
            | TealOp::BitwiseNot
            | TealOp::LogicalNot
            | TealOp::Extract(_, _)
            | TealOp::Substring(_, _)
            | TealOp::Len
            | TealOp::BitLen
            | TealOp::BZero
            | TealOp::Itob
            | TealOp::Btoi
            | TealOp::Base64Decode(_)
            | TealOp::BNot
            | TealOp::Loads
            | TealOp::AppGlobalGet
            | TealOp::BoxDel
            | TealOp::Txnas(_)
            | TealOp::Gtxns(_)
            | TealOp::Gtxnas(_, _)
            | TealOp::Gtxnsa(_, _)
            | TealOp::Itxnas(_)
            | TealOp::Gitxnas(_, _)
            | TealOp::Gaids
            | TealOp::Gloads(_)
            | TealOp::Block(_)
            | TealOp::Args
            | TealOp::Sha256
            | TealOp::Sha512_256
            | TealOp::Sha3_256
            | TealOp::Keccak256
            | TealOp::Sha512
            | TealOp::EcSubgroupCheck(_)
            | TealOp::EcMapTo(_)
            | TealOp::Mimc(_)
            | TealOp::Poseidon2(_)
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
            | TealOp::AppParamsGet(_)
            | TealOp::VoterParamsGet(_)
            | TealOp::EcdsaPkDecompress(_) => StackEffect::Normal {
                min_depth: 1,
                pops: 1,
                pushes: 2,
            },

            // 2-in, 2-out ops: pop 2, push 2
            TealOp::Addw
            | TealOp::Mulw
            | TealOp::Expw
            | TealOp::AppGlobalGetEx
            | TealOp::AssetHoldingGet(_)
            | TealOp::AppBoxGet
            | TealOp::AppBoxLen => StackEffect::Normal {
                min_depth: 2,
                pops: 2,
                pushes: 2,
            },

            // 4-in, 4-out ops: pop 4, push 4
            TealOp::Divmodw => StackEffect::Normal {
                min_depth: 4,
                pops: 4,
                pushes: 4,
            },

            // 3-in, 2-out ops: pop 3, push 2
            TealOp::AppLocalGetEx | TealOp::VrfVerify(_) => StackEffect::Normal {
                min_depth: 3,
                pops: 3,
                pushes: 2,
            },

            // 4-in, 2-out ops: pop 4, push 2
            TealOp::EcdsaPkRecover(_) => StackEffect::Normal {
                min_depth: 4,
                pops: 4,
                pushes: 2,
            },

            // Ternary ops: pop 3, push 1
            TealOp::Select
            | TealOp::Extract3
            | TealOp::Replace3
            | TealOp::Substring3
            | TealOp::SetByte
            | TealOp::SetBit
            | TealOp::BoxExtract
            | TealOp::AppBoxCreate
            | TealOp::Ed25519Verify
            | TealOp::Ed25519VerifyBare
            | TealOp::FalconVerify => StackEffect::Normal {
                min_depth: 3,
                pops: 3,
                pushes: 1,
            },

            // 4-in, 1-out ops: pop 4, push 1
            TealOp::AppBoxExtract => StackEffect::Normal {
                min_depth: 4,
                pops: 4,
                pushes: 1,
            },

            // 5-in, 1-out ops: pop 5, push 1
            TealOp::EcdsaVerify(_) => StackEffect::Normal {
                min_depth: 5,
                pops: 5,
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
            | TealOp::Match(_)
            | TealOp::RetSub
            | TealOp::Return
            | TealOp::Err => StackEffect::ControlFlow,
        }
    }

    /// Returns true if this instruction unconditionally terminates execution of the
    /// current basic block without falling through.
    pub fn is_unconditional_terminator(&self) -> bool {
        matches!(
            self,
            TealOp::Branch(_) | TealOp::RetSub | TealOp::Return | TealOp::Err
        )
    }

    /// Returns true if this instruction pushes exactly 1 value with zero side effects
    /// and can never trap on AVM.
    pub fn is_pure_push(&self) -> bool {
        matches!(
            self,
            TealOp::PushInt(_)
                | TealOp::PushBytes(_)
                | TealOp::TemplateInt(_)
                | TealOp::TemplateBytes(_)
                | TealOp::IntC(_)
                | TealOp::ByteC(_)
                | TealOp::FrameDig(_)
                | TealOp::Txn(_)
                | TealOp::Global(_)
                | TealOp::OnlineStake
        )
    }

    /// Returns the exact AVM TEAL v11 assembled bytecode size in bytes for this instruction.
    pub fn encoded_len(&self) -> usize {
        match self {
            TealOp::Comment(_) => 0,

            // Variable-length constants & pools
            TealOp::PushInt(n) => 1 + varuint_len(*n),
            TealOp::PushInts(vals) => {
                1 + varuint_len(vals.len() as u64)
                    + vals.iter().map(|&v| varuint_len(v)).sum::<usize>()
            }
            TealOp::PushBytes(b) => 1 + varuint_len(b.len() as u64) + b.len(),
            TealOp::PushBytess(vals) => {
                1 + varuint_len(vals.len() as u64)
                    + vals
                        .iter()
                        .map(|b| varuint_len(b.len() as u64) + b.len())
                        .sum::<usize>()
            }
            TealOp::Arg(i) => {
                if *i <= 3 {
                    1
                } else {
                    2
                }
            }
            TealOp::IntC(i) => {
                if *i <= 3 {
                    1
                } else {
                    2
                }
            }
            TealOp::ByteC(i) => {
                if *i <= 3 {
                    1
                } else {
                    2
                }
            }
            TealOp::IntCBlock(vals) => {
                1 + varuint_len(vals.len() as u64)
                    + vals.iter().map(|&v| varuint_len(v)).sum::<usize>()
            }
            TealOp::ByteCBlock(vals) => {
                1 + varuint_len(vals.len() as u64)
                    + vals
                        .iter()
                        .map(|b| varuint_len(b.len() as u64) + b.len())
                        .sum::<usize>()
            }

            // 1-byte opcodes (no immediates)
            TealOp::Pop
            | TealOp::Dup
            | TealOp::Dup2
            | TealOp::Swap
            | TealOp::Add
            | TealOp::Sub
            | TealOp::Mul
            | TealOp::Div
            | TealOp::Mod
            | TealOp::Exp
            | TealOp::Sqrt
            | TealOp::Addw
            | TealOp::Mulw
            | TealOp::Expw
            | TealOp::Divmodw
            | TealOp::BitwiseAnd
            | TealOp::BitwiseOr
            | TealOp::BitwiseXor
            | TealOp::BitwiseNot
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
            | TealOp::LogicalNot
            | TealOp::Select
            | TealOp::Extract3
            | TealOp::ExtractUint16
            | TealOp::ExtractUint32
            | TealOp::ExtractUint64
            | TealOp::Replace3
            | TealOp::Substring3
            | TealOp::GetByte
            | TealOp::SetByte
            | TealOp::GetBit
            | TealOp::SetBit
            | TealOp::Concat
            | TealOp::Len
            | TealOp::BitLen
            | TealOp::BZero
            | TealOp::Itob
            | TealOp::Btoi
            | TealOp::BAdd
            | TealOp::BSub
            | TealOp::BMul
            | TealOp::BDiv
            | TealOp::BMod
            | TealOp::BSqrt
            | TealOp::BLt
            | TealOp::BLe
            | TealOp::BGt
            | TealOp::BGe
            | TealOp::BEq
            | TealOp::BNe
            | TealOp::BAnd
            | TealOp::BOr
            | TealOp::BXor
            | TealOp::BNot
            | TealOp::Loads
            | TealOp::Stores
            | TealOp::Log
            | TealOp::AppGlobalGet
            | TealOp::AppGlobalGetEx
            | TealOp::AppGlobalPut
            | TealOp::AppGlobalDel
            | TealOp::AppLocalGet
            | TealOp::AppLocalGetEx
            | TealOp::AppLocalPut
            | TealOp::AppLocalDel
            | TealOp::AppOptedIn
            | TealOp::BoxCreate
            | TealOp::BoxExtract
            | TealOp::BoxReplace
            | TealOp::BoxDel
            | TealOp::BoxLen
            | TealOp::BoxGet
            | TealOp::BoxPut
            | TealOp::BoxResize
            | TealOp::BoxSplice
            | TealOp::Gaids
            | TealOp::Gloadss
            | TealOp::Args
            | TealOp::ItxnBegin
            | TealOp::ItxnNext
            | TealOp::ItxnSubmit
            | TealOp::Sha256
            | TealOp::Sha512_256
            | TealOp::Sha3_256
            | TealOp::Keccak256
            | TealOp::Sha512
            | TealOp::Ed25519Verify
            | TealOp::Ed25519VerifyBare
            | TealOp::OnlineStake
            | TealOp::FalconVerify
            | TealOp::Balance
            | TealOp::MinBalance
            | TealOp::RetSub
            | TealOp::Return
            | TealOp::Assert
            | TealOp::Err => 1,

            // 2-byte opcodes (1-byte op + 1-byte immediate or 2-byte AVM v13 app_box_*)
            TealOp::TemplateInt(_)
            | TealOp::TemplateBytes(_)
            | TealOp::PopN(_)
            | TealOp::DupN(_)
            | TealOp::Dig(_)
            | TealOp::Bury(_)
            | TealOp::Uncover(_)
            | TealOp::Cover(_)
            | TealOp::FrameDig(_)
            | TealOp::FrameBury(_)
            | TealOp::Load(_)
            | TealOp::Store(_)
            | TealOp::LocalGet(_)
            | TealOp::LocalSet(_)
            | TealOp::Replace2(_)
            | TealOp::Base64Decode(_)
            | TealOp::AppBoxCreate
            | TealOp::AppBoxDel
            | TealOp::AppBoxExtract
            | TealOp::AppBoxGet
            | TealOp::AppBoxLen
            | TealOp::AppBoxPut
            | TealOp::AppBoxReplace
            | TealOp::AppBoxResize
            | TealOp::AppBoxSplice
            | TealOp::Txn(_)
            | TealOp::Txnas(_)
            | TealOp::Gtxns(_)
            | TealOp::Gtxnsas(_)
            | TealOp::Gaid(_)
            | TealOp::Gloads(_)
            | TealOp::Global(_)
            | TealOp::Block(_)
            | TealOp::ItxnField(_)
            | TealOp::Itxn(_)
            | TealOp::Itxnas(_)
            | TealOp::EcdsaVerify(_)
            | TealOp::EcdsaPkDecompress(_)
            | TealOp::EcdsaPkRecover(_)
            | TealOp::VrfVerify(_)
            | TealOp::EcAdd(_)
            | TealOp::EcScalarMul(_)
            | TealOp::EcPairingCheck(_)
            | TealOp::EcMultiScalarMul(_)
            | TealOp::EcSubgroupCheck(_)
            | TealOp::EcMapTo(_)
            | TealOp::Mimc(_)
            | TealOp::Poseidon2(_)
            | TealOp::AcctParamsGet(_)
            | TealOp::AssetHoldingGet(_)
            | TealOp::AssetParamsGet(_)
            | TealOp::AppParamsGet(_)
            | TealOp::AppParamsSet(_)
            | TealOp::VoterParamsGet(_) => 2,

            // 3-byte opcodes (1-byte op + 2-byte immediate or int16 relative target)
            TealOp::Proto(_, _)
            | TealOp::Extract(_, _)
            | TealOp::Substring(_, _)
            | TealOp::Txna(_, _)
            | TealOp::Gtxn(_, _)
            | TealOp::Gtxnas(_, _)
            | TealOp::Gtxnsa(_, _)
            | TealOp::Gload(_, _)
            | TealOp::Itxna(_, _)
            | TealOp::Gitxn(_, _)
            | TealOp::Gitxnas(_, _)
            | TealOp::Branch(_)
            | TealOp::BranchZero(_)
            | TealOp::BranchNonZero(_)
            | TealOp::CallSub(_) => 3,

            // 4-byte opcodes (1-byte op + 3 uint8 immediates)
            TealOp::Gtxna(_, _, _) | TealOp::Gitxna(_, _, _) => 4,

            // Switch / Match: 1-byte op + 1-byte target count + 2-byte relative offset per label
            TealOp::Switch(labels) | TealOp::Match(labels) => 2 + 2 * labels.len(),
        }
    }
}

/// Computes the exact assembled AVM bytecode size in bytes for `program`.
pub fn estimate_bytecode_size(program: &TealProgram) -> usize {
    let mut size = varuint_len(u64::from(program.version));

    if !program.intc_block.is_empty() {
        size += TealOp::IntCBlock(program.intc_block.clone()).encoded_len();
    }
    if !program.bytec_block.is_empty() {
        size += TealOp::ByteCBlock(program.bytec_block.clone()).encoded_len();
    }

    let entry_returns = program
        .functions
        .iter()
        .find(|f| f.name == program.entry)
        .map(|f| f.returns)
        .unwrap_or(1);

    let one_bytes = if program.fast_intc_index(1).is_some() {
        1
    } else {
        2
    };
    let use_trampoline = program.uses_entry_trampoline();

    if use_trampoline {
        // Top-level trampoline: `callsub <entry>`, optional `pushint 1`/`intc_i`, `return`.
        size += 3; // callsub
        if entry_returns == 0 {
            size += one_bytes;
        }
        size += 1; // return
    }

    let zero_in_fast_pool = program.fast_intc_index(0).is_some();

    for func in &program.functions {
        let is_top_level_entry = !use_trampoline && func.name == program.entry;
        if !is_top_level_entry {
            size += 3; // proto A R
            size += local_zero_init_bytes(func.locals, zero_in_fast_pool);
        }
        for block in &func.blocks {
            for inst in &block.insts {
                if is_top_level_entry && matches!(inst.op, TealOp::RetSub) {
                    if func.returns == 0 {
                        size += one_bytes;
                    }
                    size += 1; // return
                } else {
                    size += inst.op.encoded_len();
                }
            }
        }
    }

    size
}

fn local_zero_init_bytes(locals: u8, zero_in_fast_pool: bool) -> usize {
    if locals == 0 {
        return 0;
    }
    if zero_in_fast_pool {
        if locals >= 4 {
            3 // intc_i (1) + dupn (2)
        } else {
            usize::from(locals)
        }
    } else if locals >= 3 {
        4 // pushint 0 (2) + dupn (2)
    } else {
        usize::from(locals) * 2
    }
}
