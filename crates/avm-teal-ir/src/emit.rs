//! TEAL text emitter: renders a [`TealProgram`] into valid TEAL v11+ assembly text.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::ir::{TealFn, TealInst, TealOp, TealProgram};

/// Render a [`TealProgram`] as TEAL assembly text.
pub fn emit_teal(program: &TealProgram) -> String {
    let (teal, _) = emit_teal_with_pc_spans(program);
    teal
}

/// Renders `program` as TEAL assembly text while also recording `(pc, SourceSpan)` pairs
/// for every spanned instruction and the total assembled bytecode length.
pub(crate) fn emit_teal_with_pc_spans(
    program: &TealProgram,
) -> (String, (usize, Vec<(usize, crate::ir::SourceSpan)>)) {
    let mut out = String::new();
    let mut pc: usize = crate::ir::varuint_len(u64::from(program.version));
    let mut spans: Vec<(usize, crate::ir::SourceSpan)> = Vec::new();

    writeln!(out, "#pragma version {}", program.version).unwrap();
    if let Some(autosalt) = program.autosalt {
        writeln!(out, "#pragma autosalt {autosalt}").unwrap();
    }

    if !program.intc_block.is_empty() {
        let op = TealOp::IntCBlock(program.intc_block.clone());
        emit_op(&mut out, &op);
        writeln!(out).unwrap();
        pc += op.encoded_len();
    }

    if !program.bytec_block.is_empty() {
        let op = TealOp::ByteCBlock(program.bytec_block.clone());
        emit_op(&mut out, &op);
        writeln!(out).unwrap();
        pc += op.encoded_len();
    }

    let zero_intc = program.fast_intc_index(0);
    let one_intc = program.fast_intc_index(1);
    let use_trampoline = program.uses_entry_trampoline();

    if use_trampoline {
        // Emit the top-level entry trampoline so functions needing a `proto` frame
        // run inside a proper `callsub` / `proto` stack frame.
        let entry_fn = program.functions.iter().find(|f| f.name == program.entry);
        let entry_returns = entry_fn.map(|f| f.returns).unwrap_or(1);

        writeln!(out, "callsub {}", program.entry).unwrap();
        pc += 3;
        if entry_returns == 0 {
            // AVM programs must leave a truthy uint64 on top of the stack to approve.
            if let Some(idx) = one_intc {
                writeln!(out, "intc_{idx}").unwrap();
                pc += 1;
            } else {
                writeln!(out, "pushint 1").unwrap();
                pc += 2;
            }
        }
        writeln!(out, "return").unwrap();
        pc += 1;

        for func in &program.functions {
            writeln!(out).unwrap();
            emit_fn(&mut out, func, false, zero_intc, one_intc, &mut pc, &mut spans);
        }
    } else {
        // Emit entry directly at top level without `callsub`/`proto` overhead,
        // followed by any remaining helper subroutines.
        if let Some(entry_fn) = program.functions.iter().find(|f| f.name == program.entry) {
            emit_fn(&mut out, entry_fn, true, zero_intc, one_intc, &mut pc, &mut spans);
        }
        for func in &program.functions {
            if func.name == program.entry {
                continue;
            }
            writeln!(out).unwrap();
            emit_fn(&mut out, func, false, zero_intc, one_intc, &mut pc, &mut spans);
        }
    }

    (out, (pc, spans))
}

fn emit_fn(
    out: &mut String,
    func: &TealFn,
    is_top_level_entry: bool,
    zero_intc: Option<u8>,
    one_intc: Option<u8>,
    pc: &mut usize,
    spans: &mut Vec<(usize, crate::ir::SourceSpan)>,
) {
    writeln!(out, "{}:", func.name).unwrap();
    if !is_top_level_entry {
        writeln!(out, "    proto {} {}", func.args, func.returns).unwrap();
        *pc += 3;

        // Zero-initialize local frame slots (0..func.locals) so `frame_dig` / `frame_bury`
        // are always in-bounds relative to the frame pointer. Use `dupn` when compact.
        if func.locals > 0 {
            let use_dupn = if zero_intc.is_some() {
                func.locals >= 4
            } else {
                func.locals >= 3
            };
            if use_dupn {
                if let Some(idx) = zero_intc {
                    writeln!(out, "    intc_{idx}").unwrap();
                    *pc += 1;
                } else {
                    writeln!(out, "    pushint 0").unwrap();
                    *pc += 2;
                }
                writeln!(out, "    dupn {}", func.locals - 1).unwrap();
                *pc += 2;
            } else {
                for _ in 0..func.locals {
                    if let Some(idx) = zero_intc {
                        writeln!(out, "    intc_{idx}").unwrap();
                        *pc += 1;
                    } else {
                        writeln!(out, "    pushint 0").unwrap();
                        *pc += 2;
                    }
                }
            }
        }
    }

    // Only emit basic-block labels that are actually targeted by a branch/switch.
    let mut referenced_labels: HashSet<&str> = HashSet::new();
    for block in &func.blocks {
        for inst in &block.insts {
            match &inst.op {
                TealOp::Branch(l) | TealOp::BranchZero(l) | TealOp::BranchNonZero(l) => {
                    referenced_labels.insert(l.as_str());
                }
                TealOp::Switch(ls) | TealOp::Match(ls) => {
                    for l in ls {
                        referenced_labels.insert(l.as_str());
                    }
                }
                _ => {}
            }
        }
    }

    for block in &func.blocks {
        if referenced_labels.contains(block.label.as_str()) {
            writeln!(out, "{}:", block.label).unwrap();
        }
        for inst in &block.insts {
            if is_top_level_entry && matches!(inst.op, TealOp::RetSub) {
                if func.returns == 0 {
                    if let Some(idx) = one_intc {
                        if let Some(span) = &inst.span {
                            spans.push((*pc, span.clone()));
                        }
                        writeln!(out, "    intc_{idx}").unwrap();
                        *pc += 1;
                    } else {
                        if let Some(span) = &inst.span {
                            spans.push((*pc, span.clone()));
                        }
                        writeln!(out, "    pushint 1").unwrap();
                        *pc += 2;
                    }
                }
                if let Some(span) = &inst.span {
                    spans.push((*pc, span.clone()));
                }
                writeln!(out, "    return").unwrap();
                *pc += 1;
                continue;
            }
            let len = inst.op.encoded_len();
            if len > 0
                && let Some(span) = &inst.span
            {
                spans.push((*pc, span.clone()));
            }
            emit_inst(out, inst);
            *pc += len;
        }
    }
}

fn emit_inst(out: &mut String, inst: &TealInst) {
    if let TealOp::Comment(text) = &inst.op {
        writeln!(out, "    // {text}").unwrap();
        return;
    }

    write!(out, "    ").unwrap();
    emit_op(out, &inst.op);
    if let Some(comment) = &inst.comment {
        write!(out, " // {comment}").unwrap();
    }
    writeln!(out).unwrap();
}

fn emit_op(out: &mut String, op: &TealOp) {
    match op {
        TealOp::PushInt(n) => write!(out, "pushint {n}").unwrap(),
        TealOp::PushInts(vals) => {
            write!(out, "pushints").unwrap();
            for v in vals {
                write!(out, " {v}").unwrap();
            }
        }
        TealOp::PushBytes(bytes) => {
            if bytes.is_empty() {
                write!(out, "pushbytes \"\"").unwrap();
            } else {
                write!(out, "pushbytes 0x").unwrap();
                for b in bytes {
                    write!(out, "{b:02x}").unwrap();
                }
            }
        }
        TealOp::PushBytess(vals) => {
            write!(out, "pushbytess").unwrap();
            for bytes in vals {
                if bytes.is_empty() {
                    write!(out, " \"\"").unwrap();
                } else {
                    write!(out, " 0x").unwrap();
                    for b in bytes {
                        write!(out, "{b:02x}").unwrap();
                    }
                }
            }
        }
        TealOp::IntC(i) => match i {
            0..=3 => write!(out, "intc_{i}").unwrap(),
            _ => write!(out, "intc {i}").unwrap(),
        },
        TealOp::ByteC(i) => match i {
            0..=3 => write!(out, "bytec_{i}").unwrap(),
            _ => write!(out, "bytec {i}").unwrap(),
        },
        TealOp::IntCBlock(vals) => {
            write!(out, "intcblock").unwrap();
            for v in vals {
                write!(out, " {v}").unwrap();
            }
        }
        TealOp::ByteCBlock(vals) => {
            write!(out, "bytecblock").unwrap();
            for bytes in vals {
                if bytes.is_empty() {
                    write!(out, " \"\"").unwrap();
                } else {
                    write!(out, " 0x").unwrap();
                    for b in bytes {
                        write!(out, "{b:02x}").unwrap();
                    }
                }
            }
        }
        TealOp::TemplateInt(name) => write!(out, "pushint {name}").unwrap(),
        TealOp::TemplateBytes(name) => write!(out, "pushbytes {name}").unwrap(),

        TealOp::Pop => write!(out, "pop").unwrap(),
        TealOp::PopN(n) => write!(out, "popn {n}").unwrap(),
        TealOp::Dup => write!(out, "dup").unwrap(),
        TealOp::Dup2 => write!(out, "dup2").unwrap(),
        TealOp::DupN(n) => write!(out, "dupn {n}").unwrap(),
        TealOp::Swap => write!(out, "swap").unwrap(),
        TealOp::Dig(n) => write!(out, "dig {n}").unwrap(),
        TealOp::Bury(n) => write!(out, "bury {n}").unwrap(),
        TealOp::Uncover(n) => write!(out, "uncover {n}").unwrap(),
        TealOp::Cover(n) => write!(out, "cover {n}").unwrap(),

        TealOp::Proto(a, r) => write!(out, "proto {a} {r}").unwrap(),
        TealOp::FrameDig(i) => write!(out, "frame_dig {i}").unwrap(),
        TealOp::FrameBury(i) => write!(out, "frame_bury {i}").unwrap(),
        TealOp::Load(i) => write!(out, "load {i}").unwrap(),
        TealOp::Store(i) => write!(out, "store {i}").unwrap(),
        TealOp::Loads => write!(out, "loads").unwrap(),
        TealOp::Stores => write!(out, "stores").unwrap(),
        TealOp::LocalGet(v) | TealOp::LocalSet(v) => {
            panic!("virtual local {v} must be lowered by allocate_frames before emit_teal")
        }

        TealOp::Add => write!(out, "+").unwrap(),
        TealOp::Sub => write!(out, "-").unwrap(),
        TealOp::Mul => write!(out, "*").unwrap(),
        TealOp::Div => write!(out, "/").unwrap(),
        TealOp::Mod => write!(out, "%").unwrap(),
        TealOp::Exp => write!(out, "exp").unwrap(),
        TealOp::Sqrt => write!(out, "sqrt").unwrap(),
        TealOp::Addw => write!(out, "addw").unwrap(),
        TealOp::Mulw => write!(out, "mulw").unwrap(),
        TealOp::Expw => write!(out, "expw").unwrap(),
        TealOp::Divmodw => write!(out, "divmodw").unwrap(),
        TealOp::BitwiseAnd => write!(out, "&").unwrap(),
        TealOp::BitwiseOr => write!(out, "|").unwrap(),
        TealOp::BitwiseXor => write!(out, "^").unwrap(),
        TealOp::BitwiseNot => write!(out, "~").unwrap(),
        TealOp::Shl => write!(out, "shl").unwrap(),
        TealOp::Shr => write!(out, "shr").unwrap(),

        TealOp::Eq => write!(out, "==").unwrap(),
        TealOp::Ne => write!(out, "!=").unwrap(),
        TealOp::Lt => write!(out, "<").unwrap(),
        TealOp::Le => write!(out, "<=").unwrap(),
        TealOp::Gt => write!(out, ">").unwrap(),
        TealOp::Ge => write!(out, ">=").unwrap(),
        TealOp::LogicalAnd => write!(out, "&&").unwrap(),
        TealOp::LogicalOr => write!(out, "||").unwrap(),
        TealOp::LogicalNot => write!(out, "!").unwrap(),
        TealOp::Select => write!(out, "select").unwrap(),

        TealOp::Extract(start, len) => write!(out, "extract {start} {len}").unwrap(),
        TealOp::Extract3 => write!(out, "extract3").unwrap(),
        TealOp::ExtractUint16 => write!(out, "extract_uint16").unwrap(),
        TealOp::ExtractUint32 => write!(out, "extract_uint32").unwrap(),
        TealOp::ExtractUint64 => write!(out, "extract_uint64").unwrap(),
        TealOp::Replace2(start) => write!(out, "replace2 {start}").unwrap(),
        TealOp::Replace3 => write!(out, "replace3").unwrap(),
        TealOp::Substring(start, end) => write!(out, "substring {start} {end}").unwrap(),
        TealOp::Substring3 => write!(out, "substring3").unwrap(),
        TealOp::GetByte => write!(out, "getbyte").unwrap(),
        TealOp::SetByte => write!(out, "setbyte").unwrap(),
        TealOp::GetBit => write!(out, "getbit").unwrap(),
        TealOp::SetBit => write!(out, "setbit").unwrap(),
        TealOp::Concat => write!(out, "concat").unwrap(),
        TealOp::Len => write!(out, "len").unwrap(),
        TealOp::BitLen => write!(out, "bitlen").unwrap(),
        TealOp::BZero => write!(out, "bzero").unwrap(),
        TealOp::Itob => write!(out, "itob").unwrap(),
        TealOp::Btoi => write!(out, "btoi").unwrap(),
        TealOp::Base64Decode(enc) => write!(out, "base64_decode {enc}").unwrap(),

        TealOp::BAdd => write!(out, "b+").unwrap(),
        TealOp::BSub => write!(out, "b-").unwrap(),
        TealOp::BMul => write!(out, "b*").unwrap(),
        TealOp::BDiv => write!(out, "b/").unwrap(),
        TealOp::BMod => write!(out, "b%").unwrap(),
        TealOp::BSqrt => write!(out, "bsqrt").unwrap(),
        TealOp::BLt => write!(out, "b<").unwrap(),
        TealOp::BLe => write!(out, "b<=").unwrap(),
        TealOp::BGt => write!(out, "b>").unwrap(),
        TealOp::BGe => write!(out, "b>=").unwrap(),
        TealOp::BEq => write!(out, "b==").unwrap(),
        TealOp::BNe => write!(out, "b!=").unwrap(),
        TealOp::BAnd => write!(out, "b&").unwrap(),
        TealOp::BOr => write!(out, "b|").unwrap(),
        TealOp::BXor => write!(out, "b^").unwrap(),
        TealOp::BNot => write!(out, "b~").unwrap(),

        TealOp::Log => write!(out, "log").unwrap(),

        TealOp::AppGlobalGet => write!(out, "app_global_get").unwrap(),
        TealOp::AppGlobalGetEx => write!(out, "app_global_get_ex").unwrap(),
        TealOp::AppGlobalPut => write!(out, "app_global_put").unwrap(),
        TealOp::AppGlobalDel => write!(out, "app_global_del").unwrap(),
        TealOp::AppLocalGet => write!(out, "app_local_get").unwrap(),
        TealOp::AppLocalGetEx => write!(out, "app_local_get_ex").unwrap(),
        TealOp::AppLocalPut => write!(out, "app_local_put").unwrap(),
        TealOp::AppLocalDel => write!(out, "app_local_del").unwrap(),
        TealOp::AppOptedIn => write!(out, "app_opted_in").unwrap(),

        TealOp::BoxCreate => write!(out, "box_create").unwrap(),
        TealOp::BoxExtract => write!(out, "box_extract").unwrap(),
        TealOp::BoxReplace => write!(out, "box_replace").unwrap(),
        TealOp::BoxDel => write!(out, "box_del").unwrap(),
        TealOp::BoxLen => write!(out, "box_len").unwrap(),
        TealOp::BoxGet => write!(out, "box_get").unwrap(),
        TealOp::BoxPut => write!(out, "box_put").unwrap(),
        TealOp::BoxResize => write!(out, "box_resize").unwrap(),
        TealOp::BoxSplice => write!(out, "box_splice").unwrap(),
        TealOp::AppBoxCreate => write!(out, "app_box_create").unwrap(),
        TealOp::AppBoxDel => write!(out, "app_box_del").unwrap(),
        TealOp::AppBoxExtract => write!(out, "app_box_extract").unwrap(),
        TealOp::AppBoxGet => write!(out, "app_box_get").unwrap(),
        TealOp::AppBoxLen => write!(out, "app_box_len").unwrap(),
        TealOp::AppBoxPut => write!(out, "app_box_put").unwrap(),
        TealOp::AppBoxReplace => write!(out, "app_box_replace").unwrap(),
        TealOp::AppBoxResize => write!(out, "app_box_resize").unwrap(),
        TealOp::AppBoxSplice => write!(out, "app_box_splice").unwrap(),

        TealOp::Txn(field) => write!(out, "txn {field}").unwrap(),
        TealOp::Txna(field, idx) => write!(out, "txna {field} {idx}").unwrap(),
        TealOp::Txnas(field) => write!(out, "txnas {field}").unwrap(),
        TealOp::Gtxn(idx, field) => write!(out, "gtxn {idx} {field}").unwrap(),
        TealOp::Gtxns(field) => write!(out, "gtxns {field}").unwrap(),
        TealOp::Gtxna(idx, field, arr) => write!(out, "gtxna {idx} {field} {arr}").unwrap(),
        TealOp::Gtxnas(idx, field) => write!(out, "gtxnas {idx} {field}").unwrap(),
        TealOp::Gtxnsa(field, idx) => write!(out, "gtxnsa {field} {idx}").unwrap(),
        TealOp::Gtxnsas(field) => write!(out, "gtxnsas {field}").unwrap(),
        TealOp::Gaid(idx) => write!(out, "gaid {idx}").unwrap(),
        TealOp::Gaids => write!(out, "gaids").unwrap(),
        TealOp::Gload(txn_idx, slot) => write!(out, "gload {txn_idx} {slot}").unwrap(),
        TealOp::Gloads(slot) => write!(out, "gloads {slot}").unwrap(),
        TealOp::Gloadss => write!(out, "gloadss").unwrap(),
        TealOp::Global(field) => write!(out, "global {field}").unwrap(),
        TealOp::Block(field) => write!(out, "block {field}").unwrap(),
        TealOp::Arg(i) => match i {
            0..=3 => write!(out, "arg_{i}").unwrap(),
            _ => write!(out, "arg {i}").unwrap(),
        },
        TealOp::Args => write!(out, "args").unwrap(),

        TealOp::ItxnBegin => write!(out, "itxn_begin").unwrap(),
        TealOp::ItxnField(field) => write!(out, "itxn_field {field}").unwrap(),
        TealOp::ItxnNext => write!(out, "itxn_next").unwrap(),
        TealOp::ItxnSubmit => write!(out, "itxn_submit").unwrap(),
        TealOp::Itxn(field) => write!(out, "itxn {field}").unwrap(),
        TealOp::Itxna(field, idx) => write!(out, "itxna {field} {idx}").unwrap(),
        TealOp::Itxnas(field) => write!(out, "itxnas {field}").unwrap(),
        TealOp::Gitxn(idx, field) => write!(out, "gitxn {idx} {field}").unwrap(),
        TealOp::Gitxna(idx, field, arr) => write!(out, "gitxna {idx} {field} {arr}").unwrap(),
        TealOp::Gitxnas(idx, field) => write!(out, "gitxnas {idx} {field}").unwrap(),

        TealOp::Sha256 => write!(out, "sha256").unwrap(),
        TealOp::Sha512_256 => write!(out, "sha512_256").unwrap(),
        TealOp::Sha3_256 => write!(out, "sha3_256").unwrap(),
        TealOp::Keccak256 => write!(out, "keccak256").unwrap(),
        TealOp::Sha512 => write!(out, "sha512").unwrap(),
        TealOp::Ed25519Verify => write!(out, "ed25519verify").unwrap(),
        TealOp::Ed25519VerifyBare => write!(out, "ed25519verify_bare").unwrap(),
        TealOp::EcdsaVerify(curve) => write!(out, "ecdsa_verify {curve}").unwrap(),
        TealOp::EcdsaPkDecompress(curve) => write!(out, "ecdsa_pk_decompress {curve}").unwrap(),
        TealOp::EcdsaPkRecover(curve) => write!(out, "ecdsa_pk_recover {curve}").unwrap(),
        TealOp::VrfVerify(param) => write!(out, "vrf_verify {param}").unwrap(),
        TealOp::EcAdd(group) => write!(out, "ec_add {group}").unwrap(),
        TealOp::EcScalarMul(group) => write!(out, "ec_scalar_mul {group}").unwrap(),
        TealOp::EcPairingCheck(group) => write!(out, "ec_pairing_check {group}").unwrap(),
        TealOp::EcMultiScalarMul(group) => write!(out, "ec_multi_scalar_mul {group}").unwrap(),
        TealOp::EcSubgroupCheck(group) => write!(out, "ec_subgroup_check {group}").unwrap(),
        TealOp::EcMapTo(group) => write!(out, "ec_map_to {group}").unwrap(),
        TealOp::OnlineStake => write!(out, "online_stake").unwrap(),
        TealOp::Mimc(cfg) => write!(out, "mimc {cfg}").unwrap(),
        TealOp::FalconVerify => write!(out, "falcon_verify").unwrap(),
        TealOp::Poseidon2(cfg) => write!(out, "poseidon2 {cfg}").unwrap(),
        TealOp::Balance => write!(out, "balance").unwrap(),
        TealOp::MinBalance => write!(out, "min_balance").unwrap(),
        TealOp::AcctParamsGet(field) => write!(out, "acct_params_get {field}").unwrap(),
        TealOp::AssetHoldingGet(field) => write!(out, "asset_holding_get {field}").unwrap(),
        TealOp::AssetParamsGet(field) => write!(out, "asset_params_get {field}").unwrap(),
        TealOp::AppParamsGet(field) => write!(out, "app_params_get {field}").unwrap(),
        TealOp::AppParamsSet(field) => write!(out, "app_params_set {field}").unwrap(),
        TealOp::VoterParamsGet(field) => write!(out, "voter_params_get {field}").unwrap(),

        TealOp::Branch(label) => write!(out, "b {label}").unwrap(),
        TealOp::BranchZero(label) => write!(out, "bz {label}").unwrap(),
        TealOp::BranchNonZero(label) => write!(out, "bnz {label}").unwrap(),
        TealOp::Switch(labels) => {
            write!(out, "switch").unwrap();
            for label in labels {
                write!(out, " {label}").unwrap();
            }
        }
        TealOp::Match(labels) => {
            write!(out, "match").unwrap();
            for label in labels {
                write!(out, " {label}").unwrap();
            }
        }
        TealOp::CallSub(label) => write!(out, "callsub {label}").unwrap(),
        TealOp::RetSub => write!(out, "retsub").unwrap(),
        TealOp::Return => write!(out, "return").unwrap(),
        TealOp::Assert => write!(out, "assert").unwrap(),
        TealOp::Err => write!(out, "err").unwrap(),

        TealOp::Comment(_) => unreachable!("handled in emit_inst"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::TealBlock;

    #[test]
    fn emits_minimal_arithmetic_approval_program() {
        let mut bb0 = TealBlock::new("approval_bb0");
        bb0.push(TealOp::PushInt(10));
        bb0.push(TealOp::FrameBury(1));
        bb0.push(TealOp::PushInt(32));
        bb0.push(TealOp::FrameBury(2));
        bb0.push(TealOp::FrameDig(1));
        bb0.push(TealOp::FrameDig(2));
        bb0.push(TealOp::Add);
        bb0.push(TealOp::FrameBury(0));
        bb0.push(TealOp::FrameDig(0));
        bb0.push(TealOp::RetSub);

        let func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 3,
            blocks: vec![bb0],
        };

        let program = TealProgram::new("approval", vec![func]);
        let teal = emit_teal(&program);

        let expected = "\
#pragma version 11
callsub approval
return

approval:
    proto 0 1
    pushint 0
    dupn 2
    pushint 10
    frame_bury 1
    pushint 32
    frame_bury 2
    frame_dig 1
    frame_dig 2
    +
    frame_bury 0
    frame_dig 0
    retsub
";
        assert_eq!(teal, expected);
    }

    #[test]
    fn emits_void_entry_with_implicit_approve() {
        let mut bb0 = TealBlock::new("clear");
        bb0.push(TealOp::RetSub);

        let func = TealFn {
            name: "clear".to_string(),
            args: 0,
            returns: 0,
            locals: 0,
            blocks: vec![bb0],
        };

        let program = TealProgram::new("clear", vec![func]);
        let teal = emit_teal(&program);

        assert_eq!(teal, "#pragma version 11\nclear:\n    pushint 1\n    return\n");
        assert_eq!(crate::ir::estimate_bytecode_size(&program), 4);
    }

    #[test]
    fn emits_pushbytes_and_constant_pool_ops() {
        let mut bb0 = TealBlock::new("approval");
        bb0.push(TealOp::PushBytes(vec![0xde, 0xad, 0xbe, 0xef]));
        bb0.push(TealOp::Len);
        bb0.push(TealOp::RetSub);

        let func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        let teal = emit_teal(&TealProgram::new("approval", vec![func]));
        assert!(teal.contains("    pushbytes 0xdeadbeef\n"));
        assert!(teal.contains("    len\n"));
    }

    #[test]
    fn emits_phase3_state_box_txn_and_empty_bytes_ops() {
        let mut bb0 = TealBlock::new("approval");
        bb0.push(TealOp::PushBytes(vec![]));
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::Txn("Sender".to_string()));
        bb0.push(TealOp::Txna("ApplicationArgs".to_string(), 0));
        bb0.push(TealOp::Global("Round".to_string()));
        bb0.push(TealOp::Itob);
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::BoxPut);
        bb0.push(TealOp::Pop);
        bb0.push(TealOp::ItxnBegin);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::ItxnField("TypeEnum".to_string()));
        bb0.push(TealOp::ItxnSubmit);
        bb0.push(TealOp::PushInt(1));
        bb0.push(TealOp::RetSub);

        let func = TealFn {
            name: "approval".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };

        let teal = emit_teal(&TealProgram::new("approval", vec![func]));
        assert!(teal.contains("    pushbytes \"\"\n"));
        assert!(teal.contains("    txn Sender\n"));
        assert!(teal.contains("    txna ApplicationArgs 0\n"));
        assert!(teal.contains("    global Round\n"));
        assert!(teal.contains("    box_put\n"));
        assert!(teal.contains("    itxn_begin\n"));
        assert!(teal.contains("    itxn_field TypeEnum\n"));
        assert!(teal.contains("    itxn_submit\n"));
    }

    #[test]
    fn emits_logicsig_args_and_autosalt_pragma() {
        let mut bb0 = TealBlock::new("main");
        bb0.push(TealOp::Arg(0));
        bb0.push(TealOp::Arg(3));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Arg(4));
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Txn("NumAppArgs".to_string()));
        bb0.push(TealOp::Args);
        bb0.push(TealOp::Concat);
        bb0.push(TealOp::Len);
        bb0.push(TealOp::RetSub);

        let func = TealFn {
            name: "main".to_string(),
            args: 0,
            returns: 1,
            locals: 0,
            blocks: vec![bb0],
        };
        let mut prog = TealProgram::new("main", vec![func]);
        prog.version = 13;
        prog.autosalt = Some(true);

        let teal = emit_teal(&prog);
        assert!(teal.starts_with("#pragma version 13\n#pragma autosalt true\n"));
        assert!(teal.contains("    arg_0\n"));
        assert!(teal.contains("    arg_3\n"));
        assert!(teal.contains("    arg 4\n"));
        assert!(teal.contains("    args\n"));
        assert_eq!(TealOp::Arg(0).encoded_len(), 1);
        assert_eq!(TealOp::Arg(3).encoded_len(), 1);
        assert_eq!(TealOp::Arg(4).encoded_len(), 2);
        assert_eq!(TealOp::Args.encoded_len(), 1);
    }
}
