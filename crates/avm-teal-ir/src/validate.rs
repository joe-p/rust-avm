//! Static TEAL program validation (mode-specific opcodes & compile-time key bounds).

use crate::ir::{StackEffect, TealOp, TealProgram};

/// Execution mode of an AVM TEAL program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramMode {
    Contract,
    LogicSig,
}

/// A static validation error found in a lowered/optimized TEAL program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TealValidationError {
    pub fn_name: String,
    pub message: String,
}

impl std::fmt::Display for TealValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

/// Validates a `TealProgram` for AVM mode violations (LogicSig-only ops in contracts,
/// contract-only ops in LogicSigs) and statically invalid constant box/state key sizes.
pub fn validate_program(
    program: &TealProgram,
    mode: ProgramMode,
) -> Result<(), Vec<TealValidationError>> {
    let mut errors = Vec::new();

    for func in &program.functions {
        for block in &func.blocks {
            // Lightweight per-block constant-bytes stack tracker for box/state key checks.
            let mut stack: Vec<Option<usize>> = Vec::new();
            for inst in &block.insts {
                let op = &inst.op;

                // 1. Mode-specific opcode checks.
                match mode {
                    ProgramMode::Contract => {
                        if let Some(name) = logicsig_only_op_name(op) {
                            errors.push(TealValidationError {
                                fn_name: func.name.clone(),
                                message: format!(
                                    "operation `{name}` is only allowed in logic signatures"
                                ),
                            });
                        }
                    }
                    ProgramMode::LogicSig => {
                        if let Some(name) = contract_only_op_name(op) {
                            errors.push(TealValidationError {
                                fn_name: func.name.clone(),
                                message: format!(
                                    "operation `{name}` is only allowed in smart contracts (not logic signatures)"
                                ),
                            });
                        }
                    }
                }

                // 2. Static constant box/state key length validation.
                if let Some(key_depth) = box_key_stack_depth(op)
                    && let Some(Some(key_len)) = stack_peek_depth(&stack, key_depth)
                    && (key_len == 0 || key_len > 64)
                {
                    errors.push(TealValidationError {
                        fn_name: func.name.clone(),
                        message: format!(
                            "box key constant has invalid length {key_len} (must be 1-64 bytes)"
                        ),
                    });
                }
                if let Some(key_depth) = state_key_stack_depth(op)
                    && let Some(Some(key_len)) = stack_peek_depth(&stack, key_depth)
                    && key_len > 64
                {
                    errors.push(TealValidationError {
                        fn_name: func.name.clone(),
                        message: format!(
                            "state key constant has length {key_len} (exceeds 64-byte AVM limit)"
                        ),
                    });
                }

                // 3. Advance lightweight byte-length stack model.
                step_const_len_stack(&mut stack, op, &program.bytec_block);
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn logicsig_only_op_name(op: &TealOp) -> Option<&'static str> {
    match op {
        TealOp::Arg(_) => Some("arg"),
        TealOp::Args => Some("args"),
        _ => None,
    }
}

fn contract_only_op_name(op: &TealOp) -> Option<&'static str> {
    match op {
        TealOp::Log => Some("log"),
        TealOp::AppGlobalGet => Some("app_global_get"),
        TealOp::AppGlobalGetEx => Some("app_global_get_ex"),
        TealOp::AppGlobalPut => Some("app_global_put"),
        TealOp::AppGlobalDel => Some("app_global_del"),
        TealOp::AppLocalGet => Some("app_local_get"),
        TealOp::AppLocalGetEx => Some("app_local_get_ex"),
        TealOp::AppLocalPut => Some("app_local_put"),
        TealOp::AppLocalDel => Some("app_local_del"),
        TealOp::AppOptedIn => Some("app_opted_in"),
        TealOp::BoxCreate => Some("box_create"),
        TealOp::BoxDel => Some("box_del"),
        TealOp::BoxExtract => Some("box_extract"),
        TealOp::BoxGet => Some("box_get"),
        TealOp::BoxLen => Some("box_len"),
        TealOp::BoxPut => Some("box_put"),
        TealOp::BoxReplace => Some("box_replace"),
        TealOp::BoxResize => Some("box_resize"),
        TealOp::BoxSplice => Some("box_splice"),
        TealOp::AppBoxCreate => Some("app_box_create"),
        TealOp::AppBoxDel => Some("app_box_del"),
        TealOp::AppBoxExtract => Some("app_box_extract"),
        TealOp::AppBoxGet => Some("app_box_get"),
        TealOp::AppBoxLen => Some("app_box_len"),
        TealOp::AppBoxPut => Some("app_box_put"),
        TealOp::AppBoxReplace => Some("app_box_replace"),
        TealOp::AppBoxResize => Some("app_box_resize"),
        TealOp::AppBoxSplice => Some("app_box_splice"),
        TealOp::ItxnBegin => Some("itxn_begin"),
        TealOp::ItxnNext => Some("itxn_next"),
        TealOp::ItxnSubmit => Some("itxn_submit"),
        TealOp::ItxnField(_) => Some("itxn_field"),
        TealOp::Itxn(_) => Some("itxn"),
        TealOp::Itxna(_, _) => Some("itxna"),
        TealOp::Itxnas(_) => Some("itxnas"),
        TealOp::Gitxn(_, _) => Some("gitxn"),
        TealOp::Gitxna(_, _, _) => Some("gitxna"),
        TealOp::Gitxnas(_, _) => Some("gitxnas"),
        TealOp::Gaid(_) => Some("gaid"),
        TealOp::Gaids => Some("gaids"),
        TealOp::Gload(_, _) => Some("gload"),
        TealOp::Gloads(_) => Some("gloads"),
        TealOp::Gloadss => Some("gloadss"),
        TealOp::Balance => Some("balance"),
        TealOp::MinBalance => Some("min_balance"),
        TealOp::OnlineStake => Some("online_stake"),
        TealOp::AcctParamsGet(_) => Some("acct_params_get"),
        TealOp::AssetHoldingGet(_) => Some("asset_holding_get"),
        TealOp::AssetParamsGet(_) => Some("asset_params_get"),
        TealOp::AppParamsGet(_) => Some("app_params_get"),
        TealOp::VoterParamsGet(_) => Some("voter_params_get"),
        _ => None,
    }
}

fn box_key_stack_depth(op: &TealOp) -> Option<usize> {
    match op {
        TealOp::BoxDel
        | TealOp::BoxGet
        | TealOp::BoxLen
        | TealOp::AppBoxDel
        | TealOp::AppBoxGet
        | TealOp::AppBoxLen => Some(0),
        TealOp::BoxCreate
        | TealOp::BoxPut
        | TealOp::BoxResize
        | TealOp::AppBoxCreate
        | TealOp::AppBoxPut
        | TealOp::AppBoxResize => Some(1),
        TealOp::BoxExtract
        | TealOp::BoxReplace
        | TealOp::AppBoxExtract
        | TealOp::AppBoxReplace => Some(2),
        TealOp::BoxSplice | TealOp::AppBoxSplice => Some(3),
        _ => None,
    }
}

fn state_key_stack_depth(op: &TealOp) -> Option<usize> {
    match op {
        TealOp::AppGlobalGet
        | TealOp::AppGlobalGetEx
        | TealOp::AppGlobalDel
        | TealOp::AppLocalGet
        | TealOp::AppLocalGetEx
        | TealOp::AppLocalDel => Some(0),
        TealOp::AppGlobalPut | TealOp::AppLocalPut => Some(1),
        _ => None,
    }
}

fn stack_peek_depth(stack: &[Option<usize>], depth: usize) -> Option<Option<usize>> {
    if depth < stack.len() {
        Some(stack[stack.len() - 1 - depth])
    } else {
        None
    }
}

fn step_const_len_stack(stack: &mut Vec<Option<usize>>, op: &TealOp, byte_pool: &[Vec<u8>]) {
    match op {
        TealOp::PushBytes(b) => stack.push(Some(b.len())),
        TealOp::PushBytess(bs) => {
            for b in bs {
                stack.push(Some(b.len()));
            }
        }
        TealOp::ByteC(i) => {
            stack.push(byte_pool.get(*i as usize).map(Vec::len));
        }
        TealOp::Dup => {
            let v = stack.last().copied().flatten();
            stack.push(v);
        }
        TealOp::Dup2 => {
            let len = stack.len();
            let a = if len >= 2 { stack[len - 2] } else { None };
            let b = if len >= 1 { stack[len - 1] } else { None };
            stack.push(a);
            stack.push(b);
        }
        TealOp::DupN(n) => {
            let v = stack.last().copied().flatten();
            for _ in 0..*n {
                stack.push(v);
            }
        }
        TealOp::Swap => {
            let len = stack.len();
            if len >= 2 {
                stack.swap(len - 1, len - 2);
            } else {
                stack.clear();
            }
        }
        TealOp::Dig(n) => {
            let d = *n as usize;
            let v = stack_peek_depth(stack, d).flatten();
            stack.push(v);
        }
        TealOp::Bury(n) => {
            let d = *n as usize;
            if let Some(top) = stack.pop() {
                if d < stack.len() {
                    let idx = stack.len() - 1 - d;
                    stack[idx] = top;
                } else {
                    stack.clear();
                }
            }
        }
        TealOp::Cover(n) => {
            let d = *n as usize;
            if d > 0 {
                if stack.len() > d {
                    let top = stack.pop().unwrap();
                    let insert_pos = stack.len() - d;
                    stack.insert(insert_pos, top);
                } else {
                    stack.clear();
                }
            }
        }
        TealOp::Uncover(n) => {
            let d = *n as usize;
            if d > 0 {
                if stack.len() > d {
                    let remove_pos = stack.len() - 1 - d;
                    let val = stack.remove(remove_pos);
                    stack.push(val);
                } else {
                    stack.clear();
                }
            }
        }
        TealOp::Pop => {
            stack.pop();
        }
        TealOp::PopN(n) => {
            for _ in 0..*n {
                stack.pop();
            }
        }
        TealOp::CallSub(_) | TealOp::Branch(_) | TealOp::Return | TealOp::RetSub | TealOp::Err => {
            stack.clear();
        }
        other => match other.stack_effect(|_| None) {
            StackEffect::Normal { pops, pushes, .. } => {
                if stack.len() < pops {
                    stack.clear();
                } else {
                    stack.truncate(stack.len() - pops);
                }
                for _ in 0..pushes {
                    stack.push(None);
                }
            }
            StackEffect::ControlFlow => stack.clear(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{TealBlock, TealFn};

    fn make_prog(b: TealBlock) -> TealProgram {
        TealProgram::new(
            "main",
            vec![TealFn {
                name: "main".to_string(),
                args: 0,
                returns: 1,
                locals: 0,
                blocks: vec![b],
            }],
        )
    }

    #[test]
    fn rejects_arg_in_contract_and_log_in_logicsig() {
        let mut b = TealBlock::new("main");
        b.push(TealOp::Arg(0));
        b.push(TealOp::Btoi);
        b.push(TealOp::Return);
        let prog = make_prog(b);
        assert!(validate_program(&prog, ProgramMode::LogicSig).is_ok());
        let err = validate_program(&prog, ProgramMode::Contract).unwrap_err();
        assert!(err[0].message.contains("only allowed in logic signatures"));

        let mut b2 = TealBlock::new("main");
        b2.push(TealOp::PushBytes(b"hi".to_vec()));
        b2.push(TealOp::Log);
        b2.push(TealOp::PushInt(1));
        b2.push(TealOp::Return);
        let prog2 = make_prog(b2);
        assert!(validate_program(&prog2, ProgramMode::Contract).is_ok());
        let err2 = validate_program(&prog2, ProgramMode::LogicSig).unwrap_err();
        assert!(err2[0].message.contains("only allowed in smart contracts"));
    }

    #[test]
    fn rejects_invalid_box_and_state_key_lengths() {
        let mut b = TealBlock::new("main");
        b.push(TealOp::PushBytes(vec![]));
        b.push(TealOp::PushInt(10));
        b.push(TealOp::BoxCreate);
        b.push(TealOp::Return);
        let prog = make_prog(b);
        let err = validate_program(&prog, ProgramMode::Contract).unwrap_err();
        assert!(err[0].message.contains("box key constant has invalid length 0"));

        let mut b2 = TealBlock::new("main");
        b2.push(TealOp::PushBytes(vec![b'k'; 65]));
        b2.push(TealOp::AppGlobalGet);
        b2.push(TealOp::Return);
        let prog2 = make_prog(b2);
        let err2 = validate_program(&prog2, ProgramMode::Contract).unwrap_err();
        assert!(err2[0].message.contains("state key constant has length 65"));
    }
}
