//! Lowering of `#[avm_macros::intrinsic("...")]` calls directly to TEAL v11 opcodes.

use avm_teal_ir::{TealBlock, TealOp};
use rustc_middle::mir::{Const, ConstValue, Operand};
use rustc_middle::ty::{self, Instance, TyCtxt, TypingEnv};
use rustc_span::Span;

/// Attempts to extract a constant `u64` from an operand (used for `txna ApplicationArgs K`
/// optimization when `tx::app_arg(K)` is called with a compile-time constant index).
pub fn try_const_u64<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    operand: &Operand<'tcx>,
    span: Span,
) -> Option<u64> {
    let Operand::Constant(constant) = operand else {
        return None;
    };
    let typing_env = TypingEnv::fully_monomorphized();
    let c = instance.instantiate_mir_and_normalize_erasing_regions(
        tcx,
        typing_env,
        ty::EarlyBinder::bind(tcx, constant.const_),
    );
    let val = match c {
        Const::Val(cv, _) => cv,
        Const::Unevaluated(uv, _) => tcx.const_eval_resolve(typing_env, uv, span).ok()?,
        Const::Ty(_, ct) => {
            let vt = ct.try_to_value()?;
            let leaf = vt.try_to_leaf()?;
            return u64::try_from(leaf.to_bits(leaf.size())).ok();
        }
    };
    if let ConstValue::Scalar(scalar) = val
        && let Some(bits) = scalar.to_bits(scalar.size()).discard_err()
    {
        return u64::try_from(bits).ok();
    }
    None
}

/// Emits the TEAL opcode(s) for an AVM intrinsic call.
///
/// Returns `true` if argument `arg_idx` of intrinsic `name` should NOT be pushed onto the
/// stack because it is encoded as an immediate operand (e.g. `txna ApplicationArgs K` or
/// `extract S 0`).
pub fn intrinsic_skips_arg<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    name: &str,
    args: &[rustc_span::Spanned<Operand<'tcx>>],
    arg_idx: usize,
    span: Span,
) -> bool {
    if matches!(
        name,
        "txn_app_arg"
            | "txn_accounts"
            | "txn_assets"
            | "txn_applications"
            | "scratch_store"
            | "scratch_load"
    ) && arg_idx == 0
        && let Some(arg0) = args.first()
        && let Some(idx) = try_const_u64(tcx, instance, &arg0.node, span)
        && idx <= u64::from(u8::MAX)
    {
        return true;
    }
    if name == "bytes_extract_from"
        && arg_idx == 1
        && let Some(arg1) = args.get(1)
        && let Some(start) = try_const_u64(tcx, instance, &arg1.node, span)
        && start <= u64::from(u8::MAX)
    {
        return true;
    }
    false
}

/// Returns `true` if this intrinsic diverges (`abort` -> `err`), so no return value
/// is popped and no branch to a continuation block is emitted.
pub fn is_diverging_intrinsic(name: &str) -> bool {
    name == "abort"
}

/// Emits TEAL instruction(s) for `name`. Returns `Err(msg)` if the intrinsic name is unknown.
pub fn emit_intrinsic<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    name: &str,
    callee_args: ty::GenericArgs<'tcx>,
    args: &[rustc_span::Spanned<Operand<'tcx>>],
    span: Span,
    block: &mut TealBlock,
) -> Result<(), String> {
    match name {
        // --- Control & logging ---
        "abort" => block.push(TealOp::Err),
        "assert" => block.push(TealOp::Assert),
        "log" => block.push(TealOp::Log),

        // --- Zero-cost type conversions / byte slice passthrough ---
        "identity" | "bytes_from_slice" | "bytes_from_str" => {
            // Input value is already on top of the AVM stack in the target representation.
        }
        "bytes_empty" => block.push(TealOp::PushBytes(Vec::new())),

        // --- Byte operations ---
        "bytes_len" => block.push(TealOp::Len),
        "bytes_concat" => block.push(TealOp::Concat),
        "bytes_extract3" => block.push(TealOp::Extract3),
        "bytes_extract_from" => {
            if let Some(arg1) = args.get(1)
                && let Some(start) = try_const_u64(tcx, instance, &arg1.node, span)
                && start <= u64::from(u8::MAX)
            {
                block.push(TealOp::Extract(start as u8, 0));
            } else {
                // Stack: [b, start] -> [b, start, len(b)] -> substring3
                block.push(TealOp::Dig(1));
                block.push(TealOp::Len);
                block.push(TealOp::Substring3);
            }
        }
        "bytes_replace3" => block.push(TealOp::Replace3),
        "bytes_substring3" => block.push(TealOp::Substring3),
        "bytes_getbyte" => block.push(TealOp::GetByte),
        "bytes_setbyte" => block.push(TealOp::SetByte),
        "getbit" => block.push(TealOp::GetBit),
        "setbit" => block.push(TealOp::SetBit),
        "bitlen" => block.push(TealOp::BitLen),
        "bytes_bzero" => block.push(TealOp::BZero),
        "bytes_extract_u64" => block.push(TealOp::ExtractUint64),
        "bytes_extract_u32" => block.push(TealOp::ExtractUint32),
        "bytes_extract_u16" => block.push(TealOp::ExtractUint16),
        "bytes_eq" => block.push(TealOp::Eq),
        "bytes_ne" => block.push(TealOp::Ne),
        "itob" => block.push(TealOp::Itob),
        "btoi" => block.push(TealOp::Btoi),
        "base64_decode_std" => block.push(TealOp::Base64Decode("StdEncoding".to_string())),
        "base64_decode_url" => block.push(TealOp::Base64Decode("URLEncoding".to_string())),

        // --- Uint64 math & shifts ---
        "exp" => block.push(TealOp::Exp),
        "sqrt" => block.push(TealOp::Sqrt),
        "addw" => block.push(TealOp::Addw),
        "shl" => block.push(TealOp::Shl),
        "shr" => block.push(TealOp::Shr),
        "select" => block.push(TealOp::Select),

        // --- Big-int byte arithmetic ---
        "b_add" => block.push(TealOp::BAdd),
        "b_sub" => block.push(TealOp::BSub),
        "b_mul" => block.push(TealOp::BMul),
        "b_div" => block.push(TealOp::BDiv),
        "b_mod" => block.push(TealOp::BMod),
        "b_sqrt" => block.push(TealOp::BSqrt),
        "b_lt" => block.push(TealOp::BLt),
        "b_le" => block.push(TealOp::BLe),
        "b_gt" => block.push(TealOp::BGt),
        "b_ge" => block.push(TealOp::BGe),
        "b_eq" => block.push(TealOp::BEq),
        "b_ne" => block.push(TealOp::BNe),
        "b_and" => block.push(TealOp::BAnd),
        "b_or" => block.push(TealOp::BOr),
        "b_xor" => block.push(TealOp::BXor),
        "b_not" => block.push(TealOp::BNot),

        // --- Global & Local state ---
        "app_global_get" => block.push(TealOp::AppGlobalGet),
        "app_global_get_ex" => block.push(TealOp::AppGlobalGetEx),
        "app_global_put" => block.push(TealOp::AppGlobalPut),
        "app_global_del" => block.push(TealOp::AppGlobalDel),
        "app_local_get" => block.push(TealOp::AppLocalGet),
        "app_local_get_ex" => block.push(TealOp::AppLocalGetEx),
        "app_local_put" => block.push(TealOp::AppLocalPut),
        "app_local_del" => block.push(TealOp::AppLocalDel),
        "app_opted_in" => block.push(TealOp::AppOptedIn),

        // --- Box storage ---
        "box_create" => block.push(TealOp::BoxCreate),
        "box_extract" => block.push(TealOp::BoxExtract),
        "box_replace" => block.push(TealOp::BoxReplace),
        "box_del" => block.push(TealOp::BoxDel),
        "box_len" => block.push(TealOp::BoxLen),
        "box_get" => block.push(TealOp::BoxGet),
        "box_put" => block.push(TealOp::BoxPut),
        "box_resize" => block.push(TealOp::BoxResize),
        "box_splice" => block.push(TealOp::BoxSplice),
        "app_box_put" => block.push(TealOp::AppBoxPut),

        // --- Transaction fields ---
        "txn_sender" => block.push(TealOp::Txn("Sender".to_string())),
        "txn_fee" => block.push(TealOp::Txn("Fee".to_string())),
        "txn_amount" => block.push(TealOp::Txn("Amount".to_string())),
        "txn_receiver" => block.push(TealOp::Txn("Receiver".to_string())),
        "txn_application_id" => block.push(TealOp::Txn("ApplicationID".to_string())),
        "txn_on_completion" => block.push(TealOp::Txn("OnCompletion".to_string())),
        "txn_num_app_args" => block.push(TealOp::Txn("NumAppArgs".to_string())),
        "txn_num_accounts" => block.push(TealOp::Txn("NumAccounts".to_string())),
        "txn_app_arg" => {
            if let Some(arg0) = args.first()
                && let Some(idx) = try_const_u64(tcx, instance, &arg0.node, span)
                && idx <= u64::from(u8::MAX)
            {
                block.push(TealOp::Txna("ApplicationArgs".to_string(), idx as u8));
            } else {
                block.push(TealOp::Txnas("ApplicationArgs".to_string()));
            }
        }
        "txn_accounts" => {
            if let Some(arg0) = args.first()
                && let Some(idx) = try_const_u64(tcx, instance, &arg0.node, span)
                && idx <= u64::from(u8::MAX)
            {
                block.push(TealOp::Txna("Accounts".to_string(), idx as u8));
            } else {
                block.push(TealOp::Txnas("Accounts".to_string()));
            }
        }
        "txn_assets" => {
            if let Some(arg0) = args.first()
                && let Some(idx) = try_const_u64(tcx, instance, &arg0.node, span)
                && idx <= u64::from(u8::MAX)
            {
                block.push(TealOp::Txna("Assets".to_string(), idx as u8));
            } else {
                block.push(TealOp::Txnas("Assets".to_string()));
            }
        }
        "txn_applications" => {
            if let Some(arg0) = args.first()
                && let Some(idx) = try_const_u64(tcx, instance, &arg0.node, span)
                && idx <= u64::from(u8::MAX)
            {
                block.push(TealOp::Txna("Applications".to_string(), idx as u8));
            } else {
                block.push(TealOp::Txnas("Applications".to_string()));
            }
        }
        "txn_reject_version" => block.push(TealOp::Txn("RejectVersion".to_string())),
        "txn_first_valid" => block.push(TealOp::Txn("FirstValid".to_string())),
        "txn_last_valid" => block.push(TealOp::Txn("LastValid".to_string())),
        "txn_note" => block.push(TealOp::Txn("Note".to_string())),
        "txn_group_index" => block.push(TealOp::Txn("GroupIndex".to_string())),
        "txn_type_enum" => block.push(TealOp::Txn("TypeEnum".to_string())),
        "txn_xfer_asset" => block.push(TealOp::Txn("XferAsset".to_string())),
        "txn_asset_amount" => block.push(TealOp::Txn("AssetAmount".to_string())),
        "txn_asset_receiver" => block.push(TealOp::Txn("AssetReceiver".to_string())),
        "txn_rekey_to" => block.push(TealOp::Txn("RekeyTo".to_string())),
        "txn_tx_id" => block.push(TealOp::Txn("TxID".to_string())),

        "gtxn_sender" => block.push(TealOp::Gtxns("Sender".to_string())),
        "gtxn_amount" => block.push(TealOp::Gtxns("Amount".to_string())),
        "gtxn_receiver" => block.push(TealOp::Gtxns("Receiver".to_string())),
        "gtxn_type_enum" => block.push(TealOp::Gtxns("TypeEnum".to_string())),

        // --- Global fields ---
        "global_round" => block.push(TealOp::Global("Round".to_string())),
        "global_latest_timestamp" => block.push(TealOp::Global("LatestTimestamp".to_string())),
        "global_current_application_id" => {
            block.push(TealOp::Global("CurrentApplicationID".to_string()))
        }
        "global_current_application_address" => {
            block.push(TealOp::Global("CurrentApplicationAddress".to_string()))
        }
        "global_creator_address" => block.push(TealOp::Global("CreatorAddress".to_string())),
        "global_zero_address" => block.push(TealOp::Global("ZeroAddress".to_string())),
        "global_group_size" => block.push(TealOp::Global("GroupSize".to_string())),
        "global_min_txn_fee" => block.push(TealOp::Global("MinTxnFee".to_string())),
        "global_min_balance" => block.push(TealOp::Global("MinBalance".to_string())),
        "global_opcode_budget" => block.push(TealOp::Global("OpcodeBudget".to_string())),

        // --- Inner transactions ---
        "itxn_begin" => block.push(TealOp::ItxnBegin),
        "itxn_next" => block.push(TealOp::ItxnNext),
        "itxn_submit" => block.push(TealOp::ItxnSubmit),
        "itxn_field_type_enum" => block.push(TealOp::ItxnField("TypeEnum".to_string())),
        "itxn_field_receiver" => block.push(TealOp::ItxnField("Receiver".to_string())),
        "itxn_field_amount" => block.push(TealOp::ItxnField("Amount".to_string())),
        "itxn_field_fee" => block.push(TealOp::ItxnField("Fee".to_string())),
        "itxn_field_note" => block.push(TealOp::ItxnField("Note".to_string())),
        "itxn_field_on_completion" => block.push(TealOp::ItxnField("OnCompletion".to_string())),
        "itxn_field_approval_program" => {
            block.push(TealOp::ItxnField("ApprovalProgram".to_string()))
        }
        "itxn_field_clear_state_program" => {
            block.push(TealOp::ItxnField("ClearStateProgram".to_string()))
        }
        "itxn_field_xfer_asset" => block.push(TealOp::ItxnField("XferAsset".to_string())),
        "itxn_field_asset_receiver" => block.push(TealOp::ItxnField("AssetReceiver".to_string())),
        "itxn_field_asset_amount" => block.push(TealOp::ItxnField("AssetAmount".to_string())),
        "itxn_field_application_id" => block.push(TealOp::ItxnField("ApplicationID".to_string())),
        "itxn_field_application_args" => {
            block.push(TealOp::ItxnField("ApplicationArgs".to_string()))
        }
        "itxn_field_config_asset_default_frozen" => {
            block.push(TealOp::ItxnField("ConfigAssetDefaultFrozen".to_string()))
        }
        "itxn_field_nonparticipation" => {
            block.push(TealOp::ItxnField("Nonparticipation".to_string()))
        }
        "itxn_created_application_id" => block.push(TealOp::Itxn("CreatedApplicationID".to_string())),
        "itxn_created_asset_id" => block.push(TealOp::Itxn("CreatedAssetID".to_string())),
        "itxn_last_log" => block.push(TealOp::Itxn("LastLog".to_string())),

        // --- Scratch slots ---
        "scratch_store" => {
            if let Some(arg0) = args.first()
                && let Some(slot) = try_const_u64(tcx, instance, &arg0.node, span)
                && slot <= u64::from(u8::MAX)
            {
                block.push(TealOp::Store(slot as u8));
            } else {
                block.push(TealOp::Stores);
            }
        }
        "scratch_load" => {
            if let Some(arg0) = args.first()
                && let Some(slot) = try_const_u64(tcx, instance, &arg0.node, span)
                && slot <= u64::from(u8::MAX)
            {
                block.push(TealOp::Load(slot as u8));
            } else {
                block.push(TealOp::Loads);
            }
        }

        // --- Crypto & account/asset queries ---
        "sha256" => block.push(TealOp::Sha256),
        "sha512_256" => block.push(TealOp::Sha512_256),
        "sha3_256" => block.push(TealOp::Sha3_256),
        "keccak256" => block.push(TealOp::Keccak256),
        "ed25519verify_bare" => block.push(TealOp::Ed25519VerifyBare),
        "balance" => block.push(TealOp::Balance),
        "min_balance" => block.push(TealOp::MinBalance),
        "asset_holding_balance" => {
            block.push(TealOp::AssetHoldingGet("AssetBalance".to_string()))
        }
        "asset_holding_frozen" => {
            block.push(TealOp::AssetHoldingGet("AssetFrozen".to_string()))
        }

        // --- Compile-time ARC-4 / ARC-28 selector resolution ---
        "arc4_method_selector" => {
            let Some(fn_ty) = callee_args.types().next() else {
                return Err("arc4_method_selector requires a function item type argument".to_string());
            };
            let ty::FnDef(method_def_id, method_args) = fn_ty.kind() else {
                return Err(format!(
                    "arc4_method_selector expects a method item, found `{fn_ty:?}`"
                ));
            };
            let sel = crate::arc56::compute_method_selector(
                tcx,
                method_def_id,
                method_args.skip_binder(),
            )?;
            block.push(TealOp::PushBytes(sel.to_vec()));
        }
        "arc28_event_selector" => {
            let Some(event_ty) = callee_args.types().next() else {
                return Err("arc28_event_selector requires an event struct type argument".to_string());
            };
            let sel = crate::arc56::compute_event_selector(tcx, event_ty)?;
            block.push(TealOp::PushBytes(sel.to_vec()));
        }

        other => return Err(format!("unknown AVM intrinsic `{other}`")),
    }
    Ok(())
}
