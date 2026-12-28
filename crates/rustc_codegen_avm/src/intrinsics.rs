//! Lowering of `#[avm_macros::intrinsic("...")]` calls directly to TEAL v11–v13 opcodes.

use avm_teal_ir::{TealBlock, TealOp};
use rustc_middle::mir::interpret::GlobalAlloc;
use rustc_middle::mir::{Const, ConstValue, Operand};
use rustc_middle::ty::{self, Instance, TyCtxt, TypingEnv};
use rustc_span::Span;

/// Attempts to extract a constant `u64` from an operand (used for `txna ApplicationArgs K`
/// and immediate-variant op selection when an index is a compile-time constant).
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

/// Attempts to extract a compile-time `&str` literal from an operand (used for `template_var`).
pub fn try_const_str<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    operand: &Operand<'tcx>,
    span: Span,
) -> Option<String> {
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
        Const::Ty(_, _) => return None,
    };
    if let ConstValue::Slice { alloc_id, meta } = val
        && let GlobalAlloc::Memory(mem) = tcx.global_alloc(alloc_id)
    {
        let bytes = mem
            .inner()
            .inspect_with_uninit_and_ptr_outside_interpreter(0..meta as usize);
        return std::str::from_utf8(bytes).ok().map(str::to_string);
    }
    None
}

fn txn_scalar_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "sender" => "Sender",
        "fee" => "Fee",
        "first_valid" => "FirstValid",
        "first_valid_time" => "FirstValidTime",
        "last_valid" => "LastValid",
        "note" => "Note",
        "lease" => "Lease",
        "receiver" => "Receiver",
        "amount" => "Amount",
        "close_remainder_to" => "CloseRemainderTo",
        "vote_pk" | "vote_key" => "VotePK",
        "selection_pk" | "selection_key" => "SelectionPK",
        "vote_first" => "VoteFirst",
        "vote_last" => "VoteLast",
        "vote_key_dilution" => "VoteKeyDilution",
        "type" | "type_bytes" => "Type",
        "type_enum" => "TypeEnum",
        "xfer_asset" => "XferAsset",
        "asset_amount" => "AssetAmount",
        "asset_sender" => "AssetSender",
        "asset_receiver" => "AssetReceiver",
        "asset_close_to" => "AssetCloseTo",
        "group_index" => "GroupIndex",
        "tx_id" | "txn_id" => "TxID",
        "application_id" | "app_id" => "ApplicationID",
        "on_completion" => "OnCompletion",
        "num_app_args" => "NumAppArgs",
        "num_accounts" => "NumAccounts",
        "approval_program" => "ApprovalProgram",
        "clear_state_program" => "ClearStateProgram",
        "rekey_to" => "RekeyTo",
        "config_asset" => "ConfigAsset",
        "config_asset_total" | "total" => "ConfigAssetTotal",
        "config_asset_decimals" | "decimals" => "ConfigAssetDecimals",
        "config_asset_default_frozen" | "default_frozen" => "ConfigAssetDefaultFrozen",
        "config_asset_unit_name" | "unit_name" => "ConfigAssetUnitName",
        "config_asset_name" | "asset_name" => "ConfigAssetName",
        "config_asset_url" | "url" => "ConfigAssetURL",
        "config_asset_metadata_hash" | "metadata_hash" => "ConfigAssetMetadataHash",
        "config_asset_manager" | "manager" => "ConfigAssetManager",
        "config_asset_reserve" | "reserve" => "ConfigAssetReserve",
        "config_asset_freeze" | "freeze" => "ConfigAssetFreeze",
        "config_asset_clawback" | "clawback" => "ConfigAssetClawback",
        "freeze_asset" => "FreezeAsset",
        "freeze_asset_account" | "freeze_account" => "FreezeAssetAccount",
        "freeze_asset_frozen" | "frozen" => "FreezeAssetFrozen",
        "num_assets" => "NumAssets",
        "num_applications" | "num_apps" => "NumApplications",
        "global_num_uint" => "GlobalNumUint",
        "global_num_byte_slice" => "GlobalNumByteSlice",
        "local_num_uint" => "LocalNumUint",
        "local_num_byte_slice" => "LocalNumByteSlice",
        "extra_program_pages" => "ExtraProgramPages",
        "nonparticipation" | "non_participation" => "Nonparticipation",
        "num_logs" => "NumLogs",
        "created_asset_id" => "CreatedAssetID",
        "created_application_id" => "CreatedApplicationID",
        "last_log" => "LastLog",
        "state_proof_pk" | "state_proof_key" => "StateProofPK",
        "num_approval_program_pages" => "NumApprovalProgramPages",
        "num_clear_state_program_pages" => "NumClearStateProgramPages",
        "reject_version" => "RejectVersion",
        _ => return None,
    })
}

fn txn_array_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "app_arg" | "application_args" | "app_args" => "ApplicationArgs",
        "accounts" => "Accounts",
        "assets" => "Assets",
        "applications" | "apps" => "Applications",
        "logs" => "Logs",
        "approval_program_pages" => "ApprovalProgramPages",
        "clear_state_program_pages" => "ClearStateProgramPages",
        _ => return None,
    })
}

fn global_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "min_txn_fee" => "MinTxnFee",
        "min_balance" => "MinBalance",
        "max_txn_life" => "MaxTxnLife",
        "zero_address" => "ZeroAddress",
        "group_size" => "GroupSize",
        "logic_sig_version" => "LogicSigVersion",
        "round" => "Round",
        "latest_timestamp" => "LatestTimestamp",
        "current_application_id" => "CurrentApplicationID",
        "creator_address" => "CreatorAddress",
        "current_application_address" => "CurrentApplicationAddress",
        "group_id" => "GroupID",
        "opcode_budget" => "OpcodeBudget",
        "caller_application_id" => "CallerApplicationID",
        "caller_application_address" => "CallerApplicationAddress",
        "asset_create_min_balance" => "AssetCreateMinBalance",
        "asset_opt_in_min_balance" => "AssetOptInMinBalance",
        "genesis_hash" => "GenesisHash",
        "payouts_enabled" => "PayoutsEnabled",
        "payouts_go_online_fee" => "PayoutsGoOnlineFee",
        "payouts_percent" => "PayoutsPercent",
        "payouts_min_balance" => "PayoutsMinBalance",
        "payouts_max_balance" => "PayoutsMaxBalance",
        _ => return None,
    })
}

fn block_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "seed" => "BlkSeed",
        "timestamp" => "BlkTimestamp",
        "proposer" => "BlkProposer",
        "fees_collected" => "BlkFeesCollected",
        "bonus" => "BlkBonus",
        "branch" => "BlkBranch",
        "fee_sink" => "BlkFeeSink",
        "protocol" => "BlkProtocol",
        "txn_counter" => "BlkTxnCounter",
        "proposer_payout" => "BlkProposerPayout",
        "branch512" => "BlkBranch512",
        "sha512_256_txn_commitment" => "BlkSha512_256TxnCommitment",
        "sha256_txn_commitment" => "BlkSha256TxnCommitment",
        "sha512_txn_commitment" => "BlkSha512TxnCommitment",
        _ => return None,
    })
}

fn acct_params_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "balance" => "AcctBalance",
        "min_balance" => "AcctMinBalance",
        "auth_addr" => "AcctAuthAddr",
        "total_num_uint" => "AcctTotalNumUint",
        "total_num_byte_slice" => "AcctTotalNumByteSlice",
        "total_extra_app_pages" => "AcctTotalExtraAppPages",
        "total_apps_created" => "AcctTotalAppsCreated",
        "total_apps_opted_in" => "AcctTotalAppsOptedIn",
        "total_assets_created" => "AcctTotalAssetsCreated",
        "total_assets" => "AcctTotalAssets",
        "total_boxes" => "AcctTotalBoxes",
        "total_box_bytes" => "AcctTotalBoxBytes",
        "incentive_eligible" => "AcctIncentiveEligible",
        "last_proposed" => "AcctLastProposed",
        "last_heartbeat" => "AcctLastHeartbeat",
        _ => return None,
    })
}

fn asset_params_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "total" => "AssetTotal",
        "decimals" => "AssetDecimals",
        "default_frozen" => "AssetDefaultFrozen",
        "unit_name" => "AssetUnitName",
        "name" => "AssetName",
        "url" => "AssetURL",
        "metadata_hash" => "AssetMetadataHash",
        "manager" => "AssetManager",
        "reserve" => "AssetReserve",
        "freeze" => "AssetFreeze",
        "clawback" => "AssetClawback",
        "creator" => "AssetCreator",
        _ => return None,
    })
}

fn app_params_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "approval_program" => "AppApprovalProgram",
        "clear_state_program" => "AppClearStateProgram",
        "global_num_uint" => "AppGlobalNumUint",
        "global_num_byte_slice" => "AppGlobalNumByteSlice",
        "local_num_uint" => "AppLocalNumUint",
        "local_num_byte_slice" => "AppLocalNumByteSlice",
        "extra_program_pages" => "AppExtraProgramPages",
        "creator" => "AppCreator",
        "address" => "AppAddress",
        "version" => "AppVersion",
        "size_sponsor" => "AppSizeSponsor",
        "foreign_box_reads" => "AppForeignBoxReads",
        "family_box_access" => "AppFamilyBoxAccess",
        _ => return None,
    })
}

fn voter_params_field(snake: &str) -> Option<&'static str> {
    Some(match snake {
        "balance" => "VoterBalance",
        "incentive_eligible" => "VoterIncentiveEligible",
        _ => return None,
    })
}

fn is_const_u8<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    args: &[rustc_span::Spanned<Operand<'tcx>>],
    idx: usize,
    span: Span,
) -> Option<u8> {
    let arg = args.get(idx)?;
    let val = try_const_u64(tcx, instance, &arg.node, span)?;
    u8::try_from(val).ok()
}

/// Returns `true` if argument `arg_idx` of intrinsic `name` should NOT be pushed onto the
/// stack because it is encoded as an immediate operand (e.g. `txna ApplicationArgs K`,
/// `gtxn T Field`, `gtxna T Field I`, `extract S 0`, `template_var_*`).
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
        "template_var_u64"
            | "template_var_bytes"
            | "template_var_raw_u64"
            | "template_var_raw_bytes"
    ) && arg_idx == 0
    {
        return true;
    }
    if name == "bytes_extract_from" && arg_idx == 1 {
        return is_const_u8(tcx, instance, args, 1, span).is_some();
    }
    if matches!(name, "scratch_store" | "scratch_load" | "gaid" | "lsig_arg") && arg_idx == 0 {
        return is_const_u8(tcx, instance, args, 0, span).is_some();
    }
    if name == "gload" {
        let t_u8 = is_const_u8(tcx, instance, args, 0, span);
        let i_u8 = is_const_u8(tcx, instance, args, 1, span);
        // Only `gload T I` (both u8) or `gloads I` (I u8, T on stack) exist on AVM.
        if arg_idx == 0 {
            return t_u8.is_some() && i_u8.is_some();
        }
        if arg_idx == 1 {
            return i_u8.is_some();
        }
    }
    if let Some(rest) = name.strip_prefix("txn_")
        && txn_array_field(rest).is_some()
        && arg_idx == 0
    {
        return is_const_u8(tcx, instance, args, 0, span).is_some();
    }
    if let Some(rest) = name.strip_prefix("gtxn_")
        && txn_scalar_field(rest).is_some()
        && arg_idx == 0
    {
        return is_const_u8(tcx, instance, args, 0, span).is_some();
    }
    if let Some(rest) = name.strip_prefix("gtxna_")
        && txn_array_field(rest).is_some()
    {
        if arg_idx == 0 {
            return is_const_u8(tcx, instance, args, 0, span).is_some();
        }
        if arg_idx == 1 {
            return is_const_u8(tcx, instance, args, 1, span).is_some();
        }
    }
    if let Some(rest) = name.strip_prefix("itxna_")
        && txn_array_field(rest).is_some()
        && arg_idx == 0
    {
        return is_const_u8(tcx, instance, args, 0, span).is_some();
    }
    if let Some(rest) = name.strip_prefix("gitxn_")
        && txn_scalar_field(rest).is_some()
        && arg_idx == 0
    {
        return is_const_u8(tcx, instance, args, 0, span).is_some();
    }
    if let Some(rest) = name.strip_prefix("gitxna_")
        && txn_array_field(rest).is_some()
    {
        if arg_idx == 0 {
            return is_const_u8(tcx, instance, args, 0, span).is_some();
        }
        if arg_idx == 1 {
            return is_const_u8(tcx, instance, args, 1, span).is_some();
        }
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

        // --- Template variables ---
        "template_var_u64" => {
            let Some(arg0) = args.first() else {
                return Err("template_var_u64 requires a string literal name".to_string());
            };
            let raw = try_const_str(tcx, instance, &arg0.node, span)
                .ok_or_else(|| "template_var name must be a compile-time string literal".to_string())?;
            let tmpl = if raw.starts_with("TMPL_") {
                raw
            } else {
                format!("TMPL_{raw}")
            };
            block.push(TealOp::TemplateInt(tmpl));
        }
        "template_var_bytes" => {
            let Some(arg0) = args.first() else {
                return Err("template_var_bytes requires a string literal name".to_string());
            };
            let raw = try_const_str(tcx, instance, &arg0.node, span)
                .ok_or_else(|| "template_var name must be a compile-time string literal".to_string())?;
            let tmpl = if raw.starts_with("TMPL_") {
                raw
            } else {
                format!("TMPL_{raw}")
            };
            block.push(TealOp::TemplateBytes(tmpl));
        }
        "template_var_raw_u64" => {
            let Some(arg0) = args.first() else {
                return Err("template_var_raw_u64 requires a string literal name".to_string());
            };
            let raw = try_const_str(tcx, instance, &arg0.node, span)
                .ok_or_else(|| "template_var name must be a compile-time string literal".to_string())?;
            block.push(TealOp::TemplateInt(raw));
        }
        "template_var_raw_bytes" => {
            let Some(arg0) = args.first() else {
                return Err("template_var_raw_bytes requires a string literal name".to_string());
            };
            let raw = try_const_str(tcx, instance, &arg0.node, span)
                .ok_or_else(|| "template_var name must be a compile-time string literal".to_string())?;
            block.push(TealOp::TemplateBytes(raw));
        }
        "lsig_arg" => {
            if let Some(idx) = is_const_u8(tcx, instance, args, 0, span) {
                block.push(TealOp::Arg(idx));
            } else {
                block.push(TealOp::Args);
            }
        }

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
            if let Some(start) = is_const_u8(tcx, instance, args, 1, span) {
                block.push(TealOp::Extract(start, 0));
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
        "mulw" => block.push(TealOp::Mulw),
        "expw" => block.push(TealOp::Expw),
        "divmodw" => block.push(TealOp::Divmodw),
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

        // --- Box storage & AVM v13 app_box_* ---
        "box_create" => block.push(TealOp::BoxCreate),
        "box_extract" => block.push(TealOp::BoxExtract),
        "box_replace" => block.push(TealOp::BoxReplace),
        "box_del" => block.push(TealOp::BoxDel),
        "box_len" => block.push(TealOp::BoxLen),
        "box_get" => block.push(TealOp::BoxGet),
        "box_put" => block.push(TealOp::BoxPut),
        "box_resize" => block.push(TealOp::BoxResize),
        "box_splice" => block.push(TealOp::BoxSplice),
        "app_box_create" => block.push(TealOp::AppBoxCreate),
        "app_box_del" => block.push(TealOp::AppBoxDel),
        "app_box_extract" => block.push(TealOp::AppBoxExtract),
        "app_box_get" => block.push(TealOp::AppBoxGet),
        "app_box_len" => block.push(TealOp::AppBoxLen),
        "app_box_put" => block.push(TealOp::AppBoxPut),
        "app_box_replace" => block.push(TealOp::AppBoxReplace),
        "app_box_resize" => block.push(TealOp::AppBoxResize),
        "app_box_splice" => block.push(TealOp::AppBoxSplice),

        // --- Group IDs & cross-txn scratch loads ---
        "gaid" => {
            if let Some(t) = is_const_u8(tcx, instance, args, 0, span) {
                block.push(TealOp::Gaid(t));
            } else {
                block.push(TealOp::Gaids);
            }
        }
        "gload" => {
            let t_u8 = is_const_u8(tcx, instance, args, 0, span);
            let i_u8 = is_const_u8(tcx, instance, args, 1, span);
            match (t_u8, i_u8) {
                (Some(t), Some(i)) => block.push(TealOp::Gload(t, i)),
                (None, Some(i)) => block.push(TealOp::Gloads(i)),
                _ => block.push(TealOp::Gloadss),
            }
        }

        // --- Inner transaction control ---
        "itxn_begin" => block.push(TealOp::ItxnBegin),
        "itxn_next" => block.push(TealOp::ItxnNext),
        "itxn_submit" => block.push(TealOp::ItxnSubmit),

        // --- Scratch slots ---
        "scratch_store" => {
            if let Some(slot) = is_const_u8(tcx, instance, args, 0, span) {
                block.push(TealOp::Store(slot));
            } else {
                block.push(TealOp::Stores);
            }
        }
        "scratch_load" => {
            if let Some(slot) = is_const_u8(tcx, instance, args, 0, span) {
                block.push(TealOp::Load(slot));
            } else {
                block.push(TealOp::Loads);
            }
        }

        // --- Crypto (AVM v1–v13) ---
        "sha256" => block.push(TealOp::Sha256),
        "sha512_256" => block.push(TealOp::Sha512_256),
        "sha3_256" => block.push(TealOp::Sha3_256),
        "keccak256" => block.push(TealOp::Keccak256),
        "sha512" => block.push(TealOp::Sha512),
        "ed25519verify" => block.push(TealOp::Ed25519Verify),
        "ed25519verify_bare" => block.push(TealOp::Ed25519VerifyBare),
        "ecdsa_verify_secp256k1" => block.push(TealOp::EcdsaVerify("Secp256k1".to_string())),
        "ecdsa_verify_secp256r1" => block.push(TealOp::EcdsaVerify("Secp256r1".to_string())),
        "ecdsa_pk_decompress_secp256k1" => {
            block.push(TealOp::EcdsaPkDecompress("Secp256k1".to_string()))
        }
        "ecdsa_pk_decompress_secp256r1" => {
            block.push(TealOp::EcdsaPkDecompress("Secp256r1".to_string()))
        }
        "ecdsa_pk_recover_secp256k1" => {
            block.push(TealOp::EcdsaPkRecover("Secp256k1".to_string()))
        }
        "vrf_verify_algorand" => block.push(TealOp::VrfVerify("VrfAlgorand".to_string())),
        "ec_add_bn254g1" => block.push(TealOp::EcAdd("BN254g1".to_string())),
        "ec_add_bn254g2" => block.push(TealOp::EcAdd("BN254g2".to_string())),
        "ec_add_bls12_381g1" => block.push(TealOp::EcAdd("BLS12_381g1".to_string())),
        "ec_add_bls12_381g2" => block.push(TealOp::EcAdd("BLS12_381g2".to_string())),
        "ec_scalar_mul_bn254g1" => block.push(TealOp::EcScalarMul("BN254g1".to_string())),
        "ec_scalar_mul_bn254g2" => block.push(TealOp::EcScalarMul("BN254g2".to_string())),
        "ec_scalar_mul_bls12_381g1" => block.push(TealOp::EcScalarMul("BLS12_381g1".to_string())),
        "ec_scalar_mul_bls12_381g2" => block.push(TealOp::EcScalarMul("BLS12_381g2".to_string())),
        "ec_pairing_check_bn254g1" => block.push(TealOp::EcPairingCheck("BN254g1".to_string())),
        "ec_pairing_check_bls12_381g1" => {
            block.push(TealOp::EcPairingCheck("BLS12_381g1".to_string()))
        }
        "ec_multi_scalar_mul_bn254g1" => {
            block.push(TealOp::EcMultiScalarMul("BN254g1".to_string()))
        }
        "ec_multi_scalar_mul_bn254g2" => {
            block.push(TealOp::EcMultiScalarMul("BN254g2".to_string()))
        }
        "ec_multi_scalar_mul_bls12_381g1" => {
            block.push(TealOp::EcMultiScalarMul("BLS12_381g1".to_string()))
        }
        "ec_multi_scalar_mul_bls12_381g2" => {
            block.push(TealOp::EcMultiScalarMul("BLS12_381g2".to_string()))
        }
        "ec_subgroup_check_bn254g1" => block.push(TealOp::EcSubgroupCheck("BN254g1".to_string())),
        "ec_subgroup_check_bn254g2" => block.push(TealOp::EcSubgroupCheck("BN254g2".to_string())),
        "ec_subgroup_check_bls12_381g1" => {
            block.push(TealOp::EcSubgroupCheck("BLS12_381g1".to_string()))
        }
        "ec_subgroup_check_bls12_381g2" => {
            block.push(TealOp::EcSubgroupCheck("BLS12_381g2".to_string()))
        }
        "ec_map_to_bn254g1" => block.push(TealOp::EcMapTo("BN254g1".to_string())),
        "ec_map_to_bn254g2" => block.push(TealOp::EcMapTo("BN254g2".to_string())),
        "ec_map_to_bls12_381g1" => block.push(TealOp::EcMapTo("BLS12_381g1".to_string())),
        "ec_map_to_bls12_381g2" => block.push(TealOp::EcMapTo("BLS12_381g2".to_string())),
        "online_stake" => block.push(TealOp::OnlineStake),
        "mimc_bn254mp110" => block.push(TealOp::Mimc("BN254Mp110".to_string())),
        "mimc_bls12_381mp111" => block.push(TealOp::Mimc("BLS12_381Mp111".to_string())),
        "falcon_verify" => block.push(TealOp::FalconVerify),
        "poseidon2_bn254t2" => block.push(TealOp::Poseidon2("BN254t2".to_string())),
        "poseidon2_bls12_381t2" => block.push(TealOp::Poseidon2("BLS12_381t2".to_string())),

        // --- Account & Asset holding queries ---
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
                return Err(
                    "arc4_method_selector requires a function item type argument".to_string(),
                );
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
                return Err(
                    "arc28_event_selector requires an event struct type argument".to_string(),
                );
            };
            let sel = crate::arc56::compute_event_selector(tcx, event_ty)?;
            block.push(TealOp::PushBytes(sel.to_vec()));
        }

        // --- Prefix-dispatched field families ---
        other => {
            if let Some(rest) = other.strip_prefix("txn_") {
                if let Some(field) = txn_array_field(rest) {
                    if let Some(idx) = is_const_u8(tcx, instance, args, 0, span) {
                        block.push(TealOp::Txna(field.to_string(), idx));
                    } else {
                        block.push(TealOp::Txnas(field.to_string()));
                    }
                    return Ok(());
                }
                if let Some(field) = txn_scalar_field(rest) {
                    block.push(TealOp::Txn(field.to_string()));
                    return Ok(());
                }
            }
            if let Some(rest) = other.strip_prefix("gtxn_")
                && let Some(field) = txn_scalar_field(rest)
            {
                if let Some(t) = is_const_u8(tcx, instance, args, 0, span) {
                    block.push(TealOp::Gtxn(t, field.to_string()));
                } else {
                    block.push(TealOp::Gtxns(field.to_string()));
                }
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("gtxna_")
                && let Some(field) = txn_array_field(rest)
            {
                let t_u8 = is_const_u8(tcx, instance, args, 0, span);
                let i_u8 = is_const_u8(tcx, instance, args, 1, span);
                match (t_u8, i_u8) {
                    (Some(t), Some(i)) => block.push(TealOp::Gtxna(t, field.to_string(), i)),
                    (Some(t), None) => block.push(TealOp::Gtxnas(t, field.to_string())),
                    (None, Some(i)) => block.push(TealOp::Gtxnsa(field.to_string(), i)),
                    (None, None) => block.push(TealOp::Gtxnsas(field.to_string())),
                }
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("itxn_field_")
                && let Some(field) = txn_scalar_field(rest).or_else(|| txn_array_field(rest))
            {
                block.push(TealOp::ItxnField(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("itxna_")
                && let Some(field) = txn_array_field(rest)
            {
                if let Some(i) = is_const_u8(tcx, instance, args, 0, span) {
                    block.push(TealOp::Itxna(field.to_string(), i));
                } else {
                    block.push(TealOp::Itxnas(field.to_string()));
                }
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("itxn_")
                && let Some(field) = txn_scalar_field(rest)
            {
                block.push(TealOp::Itxn(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("gitxn_")
                && let Some(field) = txn_scalar_field(rest)
            {
                let t = is_const_u8(tcx, instance, args, 0, span).ok_or_else(|| {
                    "gitxn group index must be a compile-time constant <= 255".to_string()
                })?;
                block.push(TealOp::Gitxn(t, field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("gitxna_")
                && let Some(field) = txn_array_field(rest)
            {
                let t = is_const_u8(tcx, instance, args, 0, span).ok_or_else(|| {
                    "gitxna group index must be a compile-time constant <= 255".to_string()
                })?;
                if let Some(i) = is_const_u8(tcx, instance, args, 1, span) {
                    block.push(TealOp::Gitxna(t, field.to_string(), i));
                } else {
                    block.push(TealOp::Gitxnas(t, field.to_string()));
                }
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("global_")
                && let Some(field) = global_field(rest)
            {
                block.push(TealOp::Global(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("block_")
                && let Some(field) = block_field(rest)
            {
                block.push(TealOp::Block(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("acct_params_")
                && let Some(field) = acct_params_field(rest)
            {
                block.push(TealOp::AcctParamsGet(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("asset_params_")
                && let Some(field) = asset_params_field(rest)
            {
                block.push(TealOp::AssetParamsGet(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("app_params_get_")
                && let Some(field) = app_params_field(rest)
            {
                block.push(TealOp::AppParamsGet(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("app_params_set_")
                && let Some(field) = app_params_field(rest)
            {
                block.push(TealOp::AppParamsSet(field.to_string()));
                return Ok(());
            }
            if let Some(rest) = other.strip_prefix("voter_params_")
                && let Some(field) = voter_params_field(rest)
            {
                block.push(TealOp::VoterParamsGet(field.to_string()));
                return Ok(());
            }
            return Err(format!("unknown AVM intrinsic `{other}`"));
        }
    }
    Ok(())
}
