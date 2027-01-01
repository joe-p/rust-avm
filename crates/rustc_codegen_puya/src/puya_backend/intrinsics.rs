//! Lowering of `#[puya_macros::intrinsic]` calls to Puya IR nodes.
//!
//! FROZEN INTERFACE (Phase 2D): `lower_intrinsic` maps an intrinsic name + already-lowered
//! non-skipped argument values to a Puya IR `IrNode` (usually an `Intrinsic { op: AVMOp, .. }`,
//! or a constant/TemplateVar/Assert/passthrough node for special cases). Void ops return a
//! node with empty `value_types`; lower.rs appends it as an op. Multi-return ops return a
//! node whose `value_types` are the return types in stack order; lower.rs assigns them to
//! destination slots. Special/intrinsic-specific result types may be supplied via
//! `result_types`.

#![allow(dead_code)]

use puya_common::{AvmBytesEncoding, SourceLocation};
use puya_ir::avm_ops::AVMOp;
use puya_ir::models::{Encoding, IndexValue, IntrinsicImmediate, IrNode, IrNodeKind, IrType};
use rustc_middle::mir::interpret::GlobalAlloc;
use rustc_middle::mir::{Const, ConstValue, Operand};
use rustc_middle::ty::{self, Instance, TyCtxt, TypingEnv};
use rustc_span::Span;

use super::template_vars::{
    TemplateVarTypes, strip_tmpl_prefix, template_var_display_type,
};

/// Attempts to extract a constant `u64` from an operand.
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

/// Attempts to extract a compile-time `&str` literal from an operand.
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

/// Returns `true` if argument `arg_idx` of intrinsic `name` is encoded as an immediate
/// and therefore omitted from `resolved_args`.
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
        "__puya_contract_traits_dispatch" | "__puya_contract_traits_dispatch_checked"
    ) && arg_idx == 0
    {
        // Receiver is `&mut Contract` for a zero-sized contract shell; never forwarded as an
        // AVM slot to the synthesized trait dispatch calls.
        return true;
    }
    if matches!(
        name,
        "template_var_u64"
            | "template_var_bytes"
            | "template_var_raw_u64"
            | "template_var_raw_bytes"
            | "template_var_u64_typed"
            | "template_var_bytes_typed"
            | "template_var_raw_u64_typed"
            | "template_var_raw_bytes_typed"
    ) && arg_idx == 0
    {
        return true;
    }
    if name == "assert_msg" && arg_idx == 1 {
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

/// Returns `true` if this intrinsic diverges (`abort` -> `err`/`Fail`).
pub fn is_diverging_intrinsic(name: &str) -> bool {
    name == "abort"
}

// ---------------------------------------------------------------------------
// Intrinsic construction helpers
// ---------------------------------------------------------------------------

fn imm_str(value: &str) -> IntrinsicImmediate {
    IntrinsicImmediate::Str(value.to_string())
}

fn imm_u8(value: u8) -> IntrinsicImmediate {
    IntrinsicImmediate::Int(i128::from(value))
}

fn intrinsic_node(
    loc: Option<SourceLocation>,
    op: AVMOp,
    immediates: Vec<IntrinsicImmediate>,
    args: Vec<IrNode>,
    result_types: Option<Vec<IrType>>,
) -> Result<IrNode, String> {
    // Validate dynamic immediates eagerly: `IrNode::intrinsic` falls back to an empty
    // signature on unknown immediates, which would hide mapping bugs until lowering.
    op.get_variant(&immediates)?;
    Ok(IrNode::intrinsic(
        loc,
        op,
        immediates,
        args,
        None,
        result_types,
    ))
}

fn void_intrinsic(
    loc: Option<SourceLocation>,
    op: AVMOp,
    immediates: Vec<IntrinsicImmediate>,
    args: Vec<IrNode>,
) -> Result<IrNode, String> {
    intrinsic_node(loc, op, immediates, args, None)
}

fn template_var_name(raw: &str, raw_name: bool) -> String {
    if raw_name || raw.starts_with("TMPL_") {
        raw.to_string()
    } else {
        format!("TMPL_{raw}")
    }
}

fn txna_op(field: &str, index: Option<u8>) -> (AVMOp, Vec<IntrinsicImmediate>) {
    match index {
        Some(idx) => (AVMOp::Txna, vec![imm_str(field), imm_u8(idx)]),
        None => (AVMOp::Txnas, vec![imm_str(field)]),
    }
}

fn itxna_op(field: &str, index: Option<u8>) -> (AVMOp, Vec<IntrinsicImmediate>) {
    match index {
        Some(idx) => (AVMOp::Itxna, vec![imm_str(field), imm_u8(idx)]),
        None => (AVMOp::Itxnas, vec![imm_str(field)]),
    }
}

fn gtxna_op(
    field: &str,
    group: Option<u8>,
    index: Option<u8>,
) -> (AVMOp, Vec<IntrinsicImmediate>) {
    match (group, index) {
        (Some(t), Some(i)) => (
            AVMOp::Gtxna,
            vec![imm_u8(t), imm_str(field), imm_u8(i)],
        ),
        (Some(t), None) => (AVMOp::Gtxnas, vec![imm_u8(t), imm_str(field)]),
        (None, Some(i)) => (AVMOp::Gtxnsa, vec![imm_str(field), imm_u8(i)]),
        (None, None) => (AVMOp::Gtxnsas, vec![imm_str(field)]),
    }
}

fn gitxna_op(
    field: &str,
    group: u8,
    index: Option<u8>,
) -> (AVMOp, Vec<IntrinsicImmediate>) {
    match index {
        Some(i) => (
            AVMOp::Gitxna,
            vec![imm_u8(group), imm_str(field), imm_u8(i)],
        ),
        None => (AVMOp::Gitxnas, vec![imm_u8(group), imm_str(field)]),
    }
}

fn gload_op(group: Option<u8>, slot: Option<u8>) -> (AVMOp, Vec<IntrinsicImmediate>) {
    match (group, slot) {
        (Some(t), Some(i)) => (AVMOp::Gload, vec![imm_u8(t), imm_u8(i)]),
        (None, Some(i)) => (AVMOp::Gloads, vec![imm_u8(i)]),
        _ => (AVMOp::Gloadss, vec![]),
    }
}

#[allow(clippy::too_many_arguments)]
fn template_var_node<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    raw_args: &[rustc_span::Spanned<Operand<'tcx>>],
    span: Span,
    label: &str,
    raw_name: bool,
    ir_type: IrType,
    loc: Option<SourceLocation>,
    result_types: Option<Vec<IrType>>,
) -> Result<IrNode, String> {
    let Some(arg0) = raw_args.first() else {
        return Err(format!("{label} requires a string literal name"));
    };
    let raw = try_const_str(tcx, instance, &arg0.node, span)
        .ok_or_else(|| "template_var name must be a compile-time string literal".to_string())?;
    let name = template_var_name(&raw, raw_name);
    let kind = IrNodeKind::TemplateVar {
        name,
        ir_type: ir_type.clone(),
    };
    Ok(match result_types {
        Some(types) => IrNode::new_with_types(loc, kind, types),
        None => IrNode::new(loc, kind),
    })
}

fn record_typed_template_var<'tcx>(
    tcx: TyCtxt<'tcx>,
    callee_args: ty::GenericArgs<'tcx>,
    node: &IrNode,
    out: &mut TemplateVarTypes,
) {
    let Some(ty) = callee_args.types().next() else {
        return;
    };
    let Some(display_type) = template_var_display_type(tcx, ty) else {
        return;
    };
    if let IrNodeKind::TemplateVar { name, .. } = &node.kind {
        out.insert(strip_tmpl_prefix(name), display_type);
    }
}

fn bytes_constant_node(
    value: Vec<u8>,
    encoding: AvmBytesEncoding,
    loc: Option<SourceLocation>,
    result_types: Option<Vec<IrType>>,
) -> IrNode {
    let kind = IrNodeKind::BytesConstant {
        value,
        encoding,
        ir_type: IrType::bytes(),
    };
    match result_types {
        Some(types) => IrNode::new_with_types(loc, kind, types),
        None => IrNode::new(loc, kind),
    }
}

/// Lowers an intrinsic call to a Puya IR node.
///
/// `raw_args` are all MIR call arguments (`Spanned<Operand>`); `resolved_args` are the
/// already-lowered value nodes for arguments that were NOT skipped by `intrinsic_skips_arg`
/// (in original argument order). `result_types` optionally overrides the node's result
/// types with the destination slot types inferred by the MIR lowerer.
#[allow(clippy::too_many_arguments)]
pub fn lower_intrinsic<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    name: &str,
    callee_args: ty::GenericArgs<'tcx>,
    raw_args: &[rustc_span::Spanned<Operand<'tcx>>],
    resolved_args: Vec<IrNode>,
    result_types: Option<Vec<IrType>>,
    span: Span,
    location: Option<SourceLocation>,
    template_var_types: &mut TemplateVarTypes,
) -> Result<IrNode, String> {
    let loc = location;
    match name {
        // --- Control & logging ---
        "abort" => Ok(IrNode::new(
            loc,
            IrNodeKind::Fail {
                error_message: None,
                explicit: true,
            },
        )),
        "assert" => {
            let condition = resolved_args.first().cloned().ok_or_else(|| {
                "assert intrinsic requires one argument".to_string()
            })?;
            Ok(IrNode::new(
                loc,
                IrNodeKind::Assert {
                    condition: Box::new(condition),
                    message: None,
                    explicit: true,
                },
            ))
        }
        "assert_msg" => {
            let condition = resolved_args.first().cloned().ok_or_else(|| {
                "assert_msg intrinsic requires a condition argument".to_string()
            })?;
            let msg_arg = raw_args.get(1).ok_or_else(|| {
                "assert_msg intrinsic requires a message argument".to_string()
            })?;
            let message = try_const_str(tcx, instance, &msg_arg.node, span)
                .ok_or_else(|| "assert_msg message must be a compile-time string literal".to_string())?;
            Ok(IrNode::new(
                loc,
                IrNodeKind::Assert {
                    condition: Box::new(condition),
                    message: Some(message),
                    explicit: true,
                },
            ))
        }
        "log" => void_intrinsic(loc, AVMOp::Log, vec![], resolved_args),

        // --- Template variables ---
        "template_var_u64" => template_var_node(
            tcx,
            instance,
            raw_args,
            span,
            "template_var_u64",
            false,
            IrType::uint64(),
            loc,
            result_types,
        ),
        "template_var_bytes" => template_var_node(
            tcx,
            instance,
            raw_args,
            span,
            "template_var_bytes",
            false,
            IrType::bytes(),
            loc,
            result_types,
        ),
        "template_var_raw_u64" => template_var_node(
            tcx,
            instance,
            raw_args,
            span,
            "template_var_raw_u64",
            true,
            IrType::uint64(),
            loc,
            result_types,
        ),
        "template_var_raw_bytes" => template_var_node(
            tcx,
            instance,
            raw_args,
            span,
            "template_var_raw_bytes",
            true,
            IrType::bytes(),
            loc,
            result_types,
        ),
        "template_var_u64_typed" => {
            let node = template_var_node(
                tcx,
                instance,
                raw_args,
                span,
                "template_var_u64_typed",
                false,
                IrType::uint64(),
                loc,
                result_types,
            )?;
            record_typed_template_var(tcx, callee_args, &node, template_var_types);
            Ok(node)
        }
        "template_var_bytes_typed" => {
            let node = template_var_node(
                tcx,
                instance,
                raw_args,
                span,
                "template_var_bytes_typed",
                false,
                IrType::bytes(),
                loc,
                result_types,
            )?;
            record_typed_template_var(tcx, callee_args, &node, template_var_types);
            Ok(node)
        }
        "template_var_raw_u64_typed" => {
            let node = template_var_node(
                tcx,
                instance,
                raw_args,
                span,
                "template_var_raw_u64_typed",
                true,
                IrType::uint64(),
                loc,
                result_types,
            )?;
            record_typed_template_var(tcx, callee_args, &node, template_var_types);
            Ok(node)
        }
        "template_var_raw_bytes_typed" => {
            let node = template_var_node(
                tcx,
                instance,
                raw_args,
                span,
                "template_var_raw_bytes_typed",
                true,
                IrType::bytes(),
                loc,
                result_types,
            )?;
            record_typed_template_var(tcx, callee_args, &node, template_var_types);
            Ok(node)
        }
        "lsig_arg" => {
            if let Some(idx) = is_const_u8(tcx, instance, raw_args, 0, span) {
                intrinsic_node(loc, AVMOp::Arg, vec![imm_u8(idx)], vec![], result_types)
            } else {
                intrinsic_node(loc, AVMOp::Args, vec![], resolved_args, result_types)
            }
        }

        // --- High-level ARC-4 encode/decode bridge ---
        "arc4_encode_bridge" => {
            let ty = callee_args.types().next().ok_or_else(|| {
                "arc4_encode_bridge requires a type argument".to_string()
            })?;
            let ty = tcx.normalize_erasing_regions(
                TypingEnv::fully_monomorphized(),
                ty::Unnormalized::new_wip(ty),
            );
            let (encoding, ir_type) =
                super::arc4_bridge::derive_bridge_type(tcx, ty)?;
            let kind = IrNodeKind::BytesEncode {
                encoding: encoding.clone(),
                values: resolved_args,
                values_type: ir_type,
                error_message_override: None,
            };
            let types = result_types.unwrap_or_else(|| vec![IrType::bytes()]);
            Ok(IrNode::new_with_types(loc, kind, types))
        }
        "arc4_decode_bridge" => {
            let ty = callee_args.types().next().ok_or_else(|| {
                "arc4_decode_bridge requires a type argument".to_string()
            })?;
            let ty = tcx.normalize_erasing_regions(
                TypingEnv::fully_monomorphized(),
                ty::Unnormalized::new_wip(ty),
            );
            let (encoding, ir_type) =
                super::arc4_bridge::derive_bridge_type(tcx, ty)?;
            let value = resolved_args.into_iter().next().ok_or_else(|| {
                "arc4_decode_bridge requires a bytes argument".to_string()
            })?;
            let types = result_types.unwrap_or_else(|| ir_type.flatten());
            let kind = IrNodeKind::DecodeBytes {
                encoding,
                value: Box::new(value),
                ir_type,
                error_message_override: None,
            };
            Ok(IrNode::new_with_types(loc, kind, types))
        }

        // --- High-level box read/write bridge ---
        "box_read_bridge" => {
            let declared_num_bytes = callee_args
                .types()
                .next()
                .and_then(|ty| super::arc4_bridge::derive_static_num_bytes(tcx, ty));
            let key = resolved_args.into_iter().next().ok_or_else(|| {
                "box_read_bridge requires a bytes argument".to_string()
            })?;
            let kind = IrNodeKind::BoxRead {
                key: Box::new(key),
                value_type: IrType::bytes(),
                exists_assertion_message: String::new(),
                declared_num_bytes,
            };
            let types = result_types.unwrap_or_else(|| vec![IrType::bytes()]);
            Ok(IrNode::new_with_types(loc, kind, types))
        }
        "box_write_bridge" | "box_write_dynamic_bridge" => {
            let mut args = resolved_args.into_iter();
            let key = args.next().ok_or_else(|| {
                format!("intrinsic `{name}` requires a key argument")
            })?;
            let value = args.next().ok_or_else(|| {
                format!("intrinsic `{name}` requires a value argument")
            })?;
            let kind = IrNodeKind::BoxWrite {
                key: Box::new(key),
                value: Box::new(value),
                delete_first: name == "box_write_dynamic_bridge",
            };
            Ok(IrNode::new(loc, kind))
        }

        // --- High-level ARC-4 array aggregate bridge ---
        "arc4_array_extract_bridge"
        | "arc4_array_body_extract_bridge"
        | "arc4_bool_array_extract_bridge"
        | "arc4_array_replace_bridge"
        | "arc4_bool_array_replace_bridge"
        | "arc4_array_concat_bridge"
        | "arc4_array_pop_bridge" => {
            let ty = callee_args.types().next().ok_or_else(|| {
                format!("intrinsic `{name}` requires a type argument")
            })?;
            let ty = tcx.normalize_erasing_regions(
                TypingEnv::fully_monomorphized(),
                ty::Unnormalized::new_wip(ty),
            );
            let (encoding, _ir_type) =
                super::arc4_bridge::derive_bridge_type(tcx, ty)?;
            let array_encoding = match encoding {
                Encoding::Array { .. } => encoding,
                other => {
                    return Err(format!(
                        "intrinsic `{name}` requires an array encoding, got {}",
                        other.name()
                    ));
                }
            };
            let Encoding::Array {
                element: element_encoding,
                ..
            } = &array_encoding
            else {
                unreachable!()
            };
            let element_encoding = (**element_encoding).clone();
            match name {
                "arc4_array_extract_bridge"
                | "arc4_array_body_extract_bridge"
                | "arc4_bool_array_extract_bridge" => {
                    let is_bool = name == "arc4_bool_array_extract_bridge";
                    let mut args = resolved_args.into_iter();
                    let data = args.next().ok_or_else(|| {
                        format!("intrinsic `{name}` requires a bytes argument")
                    })?;
                    let idx = args.next().ok_or_else(|| {
                        format!("intrinsic `{name}` requires an index argument")
                    })?;
                    let extracted_type = if is_bool {
                        if !element_encoding.is_bit() {
                            return Err(
                                "arc4_bool_array_extract_bridge requires a bit-packed bool element"
                                    .to_string(),
                            );
                        }
                        IrType::bool_()
                    } else {
                        IrType::encoded(element_encoding)
                    };
                    let base_encoding = if name == "arc4_array_body_extract_bridge" {
                        match array_encoding.clone() {
                            Encoding::Array { element, size, .. } => Encoding::Array {
                                element,
                                size,
                                length_header: false,
                            },
                            other => other,
                        }
                    } else {
                        array_encoding
                    };
                    let kind = IrNodeKind::ExtractValue {
                        base: Box::new(data),
                        base_type: IrType::encoded(base_encoding),
                        indexes: vec![IndexValue::Value(Box::new(idx))],
                        check_bounds: false,
                        ir_type: extracted_type,
                    };
                    let types = result_types.unwrap_or_else(|| {
                        if is_bool {
                            vec![IrType::bool_()]
                        } else {
                            vec![IrType::bytes()]
                        }
                    });
                    Ok(IrNode::new_with_types(loc, kind, types))
                }
                "arc4_array_replace_bridge" | "arc4_bool_array_replace_bridge" => {
                    let is_bool = name == "arc4_bool_array_replace_bridge";
                    let mut args = resolved_args.into_iter();
                    let data = args.next().ok_or_else(|| {
                        format!("intrinsic `{name}` requires a bytes argument")
                    })?;
                    let idx = args.next().ok_or_else(|| {
                        format!("intrinsic `{name}` requires an index argument")
                    })?;
                    let value = args.next().ok_or_else(|| {
                        format!("intrinsic `{name}` requires a value argument")
                    })?;
                    if is_bool && !element_encoding.is_bit() {
                        return Err(
                            "arc4_bool_array_replace_bridge requires a bit-packed bool element"
                                .to_string(),
                        );
                    }
                    let kind = IrNodeKind::ReplaceValue {
                        base: Box::new(data),
                        base_type: IrType::encoded(array_encoding),
                        indexes: vec![IndexValue::Value(Box::new(idx))],
                        value: Box::new(value),
                    };
                    let types = result_types.unwrap_or_else(|| vec![IrType::bytes()]);
                    Ok(IrNode::new_with_types(loc, kind, types))
                }
                "arc4_array_concat_bridge" => {
                    let mut args = resolved_args.into_iter();
                    let base = args.next().ok_or_else(|| {
                        "arc4_array_concat_bridge requires a base argument".to_string()
                    })?;
                    let items = args.next().ok_or_else(|| {
                        "arc4_array_concat_bridge requires an items argument".to_string()
                    })?;
                    let num_items = args.next().ok_or_else(|| {
                        "arc4_array_concat_bridge requires a num_items argument".to_string()
                    })?;
                    let kind = IrNodeKind::ArrayConcat {
                        base: Box::new(base),
                        base_type: IrType::encoded(array_encoding.clone()),
                        array_encoding,
                        items: Box::new(items),
                        item_encoding: element_encoding,
                        num_items: Box::new(num_items),
                    };
                    let types = result_types.unwrap_or_else(|| vec![IrType::bytes()]);
                    Ok(IrNode::new_with_types(loc, kind, types))
                }
                "arc4_array_pop_bridge" => {
                    let base = resolved_args.into_iter().next().ok_or_else(|| {
                        "arc4_array_pop_bridge requires a base argument".to_string()
                    })?;
                    let kind = IrNodeKind::ArrayPop {
                        base: Box::new(base),
                        base_type: IrType::encoded(array_encoding.clone()),
                        array_encoding,
                    };
                    let types = result_types.unwrap_or_else(|| vec![IrType::bytes()]);
                    Ok(IrNode::new_with_types(loc, kind, types))
                }
                _ => unreachable!(),
            }
        }

        // --- Zero-cost type conversions / byte slice passthrough ---
        "identity" | "bytes_from_slice" | "bytes_from_str" => {
            resolved_args.into_iter().next().ok_or_else(|| {
                format!("intrinsic `{name}` requires an argument")
            })
        }
        "bytes_empty" => Ok(bytes_constant_node(
            Vec::new(),
            AvmBytesEncoding::Unknown,
            loc,
            result_types,
        )),

        // --- Byte operations ---
        "bytes_len" => intrinsic_node(loc, AVMOp::Len, vec![], resolved_args, result_types),
        "bytes_concat" => intrinsic_node(loc, AVMOp::Concat, vec![], resolved_args, result_types),
        "bytes_extract3" => {
            intrinsic_node(loc, AVMOp::Extract3, vec![], resolved_args, result_types)
        }
        "bytes_extract_from" => {
            if let Some(start) = is_const_u8(tcx, instance, raw_args, 1, span) {
                let b = resolved_args
                    .into_iter()
                    .next()
                    .ok_or_else(|| "bytes_extract_from requires a bytes argument".to_string())?;
                intrinsic_node(
                    loc,
                    AVMOp::Extract,
                    vec![imm_u8(start), imm_u8(0)],
                    vec![b],
                    result_types,
                )
            } else {
                let mut args = resolved_args.into_iter();
                let b = args
                    .next()
                    .ok_or_else(|| "bytes_extract_from requires a bytes argument".to_string())?;
                let start = args
                    .next()
                    .ok_or_else(|| "bytes_extract_from requires a start argument".to_string())?;
                // Stack: [b, start] -> [b, start, len(b)] -> substring3
                let len = IrNode::intrinsic(
                    loc.clone(),
                    AVMOp::Len,
                    vec![],
                    vec![b.clone()],
                    None,
                    None,
                );
                intrinsic_node(
                    loc,
                    AVMOp::Substring3,
                    vec![],
                    vec![b, start, len],
                    result_types,
                )
            }
        }
        "bytes_replace3" => {
            intrinsic_node(loc, AVMOp::Replace3, vec![], resolved_args, result_types)
        }
        "bytes_substring3" => {
            intrinsic_node(loc, AVMOp::Substring3, vec![], resolved_args, result_types)
        }
        "bytes_getbyte" => intrinsic_node(loc, AVMOp::Getbyte, vec![], resolved_args, result_types),
        "bytes_setbyte" => intrinsic_node(loc, AVMOp::Setbyte, vec![], resolved_args, result_types),
        "getbit" => intrinsic_node(loc, AVMOp::Getbit, vec![], resolved_args, result_types),
        "setbit" => intrinsic_node(loc, AVMOp::Setbit, vec![], resolved_args, result_types),
        "bitlen" => intrinsic_node(loc, AVMOp::Bitlen, vec![], resolved_args, result_types),
        "bytes_bzero" => intrinsic_node(loc, AVMOp::Bzero, vec![], resolved_args, result_types),
        "bytes_extract_u64" => {
            intrinsic_node(loc, AVMOp::ExtractUint64, vec![], resolved_args, result_types)
        }
        "bytes_extract_u32" => {
            intrinsic_node(loc, AVMOp::ExtractUint32, vec![], resolved_args, result_types)
        }
        "bytes_extract_u16" => {
            intrinsic_node(loc, AVMOp::ExtractUint16, vec![], resolved_args, result_types)
        }
        "bytes_eq" => intrinsic_node(loc, AVMOp::Eq, vec![], resolved_args, result_types),
        "bytes_ne" => intrinsic_node(loc, AVMOp::Neq, vec![], resolved_args, result_types),
        "itob" => intrinsic_node(loc, AVMOp::Itob, vec![], resolved_args, result_types),
        "btoi" => intrinsic_node(loc, AVMOp::Btoi, vec![], resolved_args, result_types),
        "base64_decode_std" => intrinsic_node(
            loc,
            AVMOp::Base64Decode,
            vec![imm_str("StdEncoding")],
            resolved_args,
            result_types,
        ),
        "base64_decode_url" => intrinsic_node(
            loc,
            AVMOp::Base64Decode,
            vec![imm_str("URLEncoding")],
            resolved_args,
            result_types,
        ),

        // --- Uint64 math & shifts ---
        "exp" => intrinsic_node(loc, AVMOp::Exp, vec![], resolved_args, result_types),
        "sqrt" => intrinsic_node(loc, AVMOp::Sqrt, vec![], resolved_args, result_types),
        "addw" => intrinsic_node(loc, AVMOp::Addw, vec![], resolved_args, result_types),
        "mulw" => intrinsic_node(loc, AVMOp::Mulw, vec![], resolved_args, result_types),
        "expw" => intrinsic_node(loc, AVMOp::Expw, vec![], resolved_args, result_types),
        "divmodw" => intrinsic_node(loc, AVMOp::Divmodw, vec![], resolved_args, result_types),
        "shl" => intrinsic_node(loc, AVMOp::Shl, vec![], resolved_args, result_types),
        "shr" => intrinsic_node(loc, AVMOp::Shr, vec![], resolved_args, result_types),
        "select" => intrinsic_node(loc, AVMOp::Select, vec![], resolved_args, result_types),

        // --- Big-int byte arithmetic ---
        "b_add" => intrinsic_node(loc, AVMOp::AddBytes, vec![], resolved_args, result_types),
        "b_sub" => intrinsic_node(loc, AVMOp::SubBytes, vec![], resolved_args, result_types),
        "b_mul" => intrinsic_node(loc, AVMOp::MulBytes, vec![], resolved_args, result_types),
        "b_div" => {
            intrinsic_node(loc, AVMOp::DivFloorBytes, vec![], resolved_args, result_types)
        }
        "b_mod" => intrinsic_node(loc, AVMOp::ModBytes, vec![], resolved_args, result_types),
        "b_sqrt" => intrinsic_node(loc, AVMOp::Bsqrt, vec![], resolved_args, result_types),
        "b_lt" => intrinsic_node(loc, AVMOp::LtBytes, vec![], resolved_args, result_types),
        "b_le" => intrinsic_node(loc, AVMOp::LteBytes, vec![], resolved_args, result_types),
        "b_gt" => intrinsic_node(loc, AVMOp::GtBytes, vec![], resolved_args, result_types),
        "b_ge" => intrinsic_node(loc, AVMOp::GteBytes, vec![], resolved_args, result_types),
        "b_eq" => intrinsic_node(loc, AVMOp::EqBytes, vec![], resolved_args, result_types),
        "b_ne" => intrinsic_node(loc, AVMOp::NeqBytes, vec![], resolved_args, result_types),
        "b_and" => {
            intrinsic_node(loc, AVMOp::BitwiseAndBytes, vec![], resolved_args, result_types)
        }
        "b_or" => {
            intrinsic_node(loc, AVMOp::BitwiseOrBytes, vec![], resolved_args, result_types)
        }
        "b_xor" => {
            intrinsic_node(loc, AVMOp::BitwiseXorBytes, vec![], resolved_args, result_types)
        }
        "b_not" => {
            intrinsic_node(loc, AVMOp::BitwiseNotBytes, vec![], resolved_args, result_types)
        }

        // --- Global & Local state ---
        "app_global_get" => {
            intrinsic_node(loc, AVMOp::AppGlobalGet, vec![], resolved_args, result_types)
        }
        "app_global_get_ex" => {
            intrinsic_node(loc, AVMOp::AppGlobalGetEx, vec![], resolved_args, result_types)
        }
        "app_global_put" => void_intrinsic(loc, AVMOp::AppGlobalPut, vec![], resolved_args),
        "app_global_del" => void_intrinsic(loc, AVMOp::AppGlobalDel, vec![], resolved_args),
        "app_local_get" => {
            intrinsic_node(loc, AVMOp::AppLocalGet, vec![], resolved_args, result_types)
        }
        "app_local_get_ex" => {
            intrinsic_node(loc, AVMOp::AppLocalGetEx, vec![], resolved_args, result_types)
        }
        "app_local_put" => void_intrinsic(loc, AVMOp::AppLocalPut, vec![], resolved_args),
        "app_local_del" => void_intrinsic(loc, AVMOp::AppLocalDel, vec![], resolved_args),
        "app_opted_in" => {
            intrinsic_node(loc, AVMOp::AppOptedIn, vec![], resolved_args, result_types)
        }

        // --- Box storage & AVM v13 app_box_* ---
        "box_create" => intrinsic_node(loc, AVMOp::BoxCreate, vec![], resolved_args, result_types),
        "box_extract" => {
            intrinsic_node(loc, AVMOp::BoxExtract, vec![], resolved_args, result_types)
        }
        "box_replace" => void_intrinsic(loc, AVMOp::BoxReplace, vec![], resolved_args),
        "box_del" => intrinsic_node(loc, AVMOp::BoxDel, vec![], resolved_args, result_types),
        "box_len" => intrinsic_node(loc, AVMOp::BoxLen, vec![], resolved_args, result_types),
        "box_get" => intrinsic_node(loc, AVMOp::BoxGet, vec![], resolved_args, result_types),
        "box_put" => void_intrinsic(loc, AVMOp::BoxPut, vec![], resolved_args),
        "box_resize" => void_intrinsic(loc, AVMOp::BoxResize, vec![], resolved_args),
        "box_splice" => void_intrinsic(loc, AVMOp::BoxSplice, vec![], resolved_args),
        "app_box_create" => {
            intrinsic_node(loc, AVMOp::AppBoxCreate, vec![], resolved_args, result_types)
        }
        "app_box_del" => {
            intrinsic_node(loc, AVMOp::AppBoxDel, vec![], resolved_args, result_types)
        }
        "app_box_extract" => {
            intrinsic_node(loc, AVMOp::AppBoxExtract, vec![], resolved_args, result_types)
        }
        "app_box_get" => {
            intrinsic_node(loc, AVMOp::AppBoxGet, vec![], resolved_args, result_types)
        }
        "app_box_len" => {
            intrinsic_node(loc, AVMOp::AppBoxLen, vec![], resolved_args, result_types)
        }
        "app_box_put" => void_intrinsic(loc, AVMOp::AppBoxPut, vec![], resolved_args),
        "app_box_replace" => void_intrinsic(loc, AVMOp::AppBoxReplace, vec![], resolved_args),
        "app_box_resize" => void_intrinsic(loc, AVMOp::AppBoxResize, vec![], resolved_args),
        "app_box_splice" => void_intrinsic(loc, AVMOp::AppBoxSplice, vec![], resolved_args),

        // --- Group IDs & cross-txn scratch loads ---
        "gaid" => {
            if let Some(group) = is_const_u8(tcx, instance, raw_args, 0, span) {
                intrinsic_node(
                    loc,
                    AVMOp::Gaid,
                    vec![imm_u8(group)],
                    vec![],
                    result_types,
                )
            } else {
                intrinsic_node(loc, AVMOp::Gaids, vec![], resolved_args, result_types)
            }
        }
        "gload" => {
            let group = is_const_u8(tcx, instance, raw_args, 0, span);
            let slot = is_const_u8(tcx, instance, raw_args, 1, span);
            let (op, immediates) = gload_op(group, slot);
            intrinsic_node(loc, op, immediates, resolved_args, result_types)
        }

        // --- Inner transaction control ---
        "itxn_begin" => void_intrinsic(loc, AVMOp::ItxnBegin, vec![], resolved_args),
        "itxn_next" => void_intrinsic(loc, AVMOp::ItxnNext, vec![], resolved_args),
        "itxn_submit" => void_intrinsic(loc, AVMOp::ItxnSubmit, vec![], resolved_args),

        // --- Scratch slots ---
        "scratch_store" => {
            if let Some(slot) = is_const_u8(tcx, instance, raw_args, 0, span) {
                void_intrinsic(loc, AVMOp::Store, vec![imm_u8(slot)], resolved_args)
            } else {
                void_intrinsic(loc, AVMOp::Stores, vec![], resolved_args)
            }
        }
        "scratch_load" => {
            if let Some(slot) = is_const_u8(tcx, instance, raw_args, 0, span) {
                intrinsic_node(
                    loc,
                    AVMOp::Load,
                    vec![imm_u8(slot)],
                    vec![],
                    result_types,
                )
            } else {
                intrinsic_node(loc, AVMOp::Loads, vec![], resolved_args, result_types)
            }
        }

        // --- Crypto (AVM v1-v13) ---
        "sha256" => intrinsic_node(loc, AVMOp::Sha256, vec![], resolved_args, result_types),
        "sha512_256" => {
            intrinsic_node(loc, AVMOp::Sha512256, vec![], resolved_args, result_types)
        }
        "sha3_256" => intrinsic_node(loc, AVMOp::Sha3256, vec![], resolved_args, result_types),
        "keccak256" => {
            intrinsic_node(loc, AVMOp::Keccak256, vec![], resolved_args, result_types)
        }
        "sha512" => intrinsic_node(loc, AVMOp::Sha512, vec![], resolved_args, result_types),
        "ed25519verify" => {
            intrinsic_node(loc, AVMOp::Ed25519verify, vec![], resolved_args, result_types)
        }
        "ed25519verify_bare" => intrinsic_node(
            loc,
            AVMOp::Ed25519verifyBare,
            vec![],
            resolved_args,
            result_types,
        ),
        "ecdsa_verify_secp256k1" => intrinsic_node(
            loc,
            AVMOp::EcdsaVerify,
            vec![imm_str("Secp256k1")],
            resolved_args,
            result_types,
        ),
        "ecdsa_verify_secp256r1" => intrinsic_node(
            loc,
            AVMOp::EcdsaVerify,
            vec![imm_str("Secp256r1")],
            resolved_args,
            result_types,
        ),
        "ecdsa_pk_decompress_secp256k1" => intrinsic_node(
            loc,
            AVMOp::EcdsaPkDecompress,
            vec![imm_str("Secp256k1")],
            resolved_args,
            result_types,
        ),
        "ecdsa_pk_decompress_secp256r1" => intrinsic_node(
            loc,
            AVMOp::EcdsaPkDecompress,
            vec![imm_str("Secp256r1")],
            resolved_args,
            result_types,
        ),
        "ecdsa_pk_recover_secp256k1" => intrinsic_node(
            loc,
            AVMOp::EcdsaPkRecover,
            vec![imm_str("Secp256k1")],
            resolved_args,
            result_types,
        ),
        "vrf_verify_algorand" => intrinsic_node(
            loc,
            AVMOp::VrfVerify,
            vec![imm_str("VrfAlgorand")],
            resolved_args,
            result_types,
        ),
        "ec_add_bn254g1" => intrinsic_node(
            loc,
            AVMOp::EcAdd,
            vec![imm_str("BN254g1")],
            resolved_args,
            result_types,
        ),
        "ec_add_bn254g2" => intrinsic_node(
            loc,
            AVMOp::EcAdd,
            vec![imm_str("BN254g2")],
            resolved_args,
            result_types,
        ),
        "ec_add_bls12_381g1" => intrinsic_node(
            loc,
            AVMOp::EcAdd,
            vec![imm_str("BLS12_381g1")],
            resolved_args,
            result_types,
        ),
        "ec_add_bls12_381g2" => intrinsic_node(
            loc,
            AVMOp::EcAdd,
            vec![imm_str("BLS12_381g2")],
            resolved_args,
            result_types,
        ),
        "ec_scalar_mul_bn254g1" => intrinsic_node(
            loc,
            AVMOp::EcScalarMul,
            vec![imm_str("BN254g1")],
            resolved_args,
            result_types,
        ),
        "ec_scalar_mul_bn254g2" => intrinsic_node(
            loc,
            AVMOp::EcScalarMul,
            vec![imm_str("BN254g2")],
            resolved_args,
            result_types,
        ),
        "ec_scalar_mul_bls12_381g1" => intrinsic_node(
            loc,
            AVMOp::EcScalarMul,
            vec![imm_str("BLS12_381g1")],
            resolved_args,
            result_types,
        ),
        "ec_scalar_mul_bls12_381g2" => intrinsic_node(
            loc,
            AVMOp::EcScalarMul,
            vec![imm_str("BLS12_381g2")],
            resolved_args,
            result_types,
        ),
        "ec_pairing_check_bn254g1" => intrinsic_node(
            loc,
            AVMOp::EcPairingCheck,
            vec![imm_str("BN254g1")],
            resolved_args,
            result_types,
        ),
        "ec_pairing_check_bls12_381g1" => intrinsic_node(
            loc,
            AVMOp::EcPairingCheck,
            vec![imm_str("BLS12_381g1")],
            resolved_args,
            result_types,
        ),
        "ec_multi_scalar_mul_bn254g1" => intrinsic_node(
            loc,
            AVMOp::EcMultiScalarMul,
            vec![imm_str("BN254g1")],
            resolved_args,
            result_types,
        ),
        "ec_multi_scalar_mul_bn254g2" => intrinsic_node(
            loc,
            AVMOp::EcMultiScalarMul,
            vec![imm_str("BN254g2")],
            resolved_args,
            result_types,
        ),
        "ec_multi_scalar_mul_bls12_381g1" => intrinsic_node(
            loc,
            AVMOp::EcMultiScalarMul,
            vec![imm_str("BLS12_381g1")],
            resolved_args,
            result_types,
        ),
        "ec_multi_scalar_mul_bls12_381g2" => intrinsic_node(
            loc,
            AVMOp::EcMultiScalarMul,
            vec![imm_str("BLS12_381g2")],
            resolved_args,
            result_types,
        ),
        "ec_subgroup_check_bn254g1" => intrinsic_node(
            loc,
            AVMOp::EcSubgroupCheck,
            vec![imm_str("BN254g1")],
            resolved_args,
            result_types,
        ),
        "ec_subgroup_check_bn254g2" => intrinsic_node(
            loc,
            AVMOp::EcSubgroupCheck,
            vec![imm_str("BN254g2")],
            resolved_args,
            result_types,
        ),
        "ec_subgroup_check_bls12_381g1" => intrinsic_node(
            loc,
            AVMOp::EcSubgroupCheck,
            vec![imm_str("BLS12_381g1")],
            resolved_args,
            result_types,
        ),
        "ec_subgroup_check_bls12_381g2" => intrinsic_node(
            loc,
            AVMOp::EcSubgroupCheck,
            vec![imm_str("BLS12_381g2")],
            resolved_args,
            result_types,
        ),
        "ec_map_to_bn254g1" => intrinsic_node(
            loc,
            AVMOp::EcMapTo,
            vec![imm_str("BN254g1")],
            resolved_args,
            result_types,
        ),
        "ec_map_to_bn254g2" => intrinsic_node(
            loc,
            AVMOp::EcMapTo,
            vec![imm_str("BN254g2")],
            resolved_args,
            result_types,
        ),
        "ec_map_to_bls12_381g1" => intrinsic_node(
            loc,
            AVMOp::EcMapTo,
            vec![imm_str("BLS12_381g1")],
            resolved_args,
            result_types,
        ),
        "ec_map_to_bls12_381g2" => intrinsic_node(
            loc,
            AVMOp::EcMapTo,
            vec![imm_str("BLS12_381g2")],
            resolved_args,
            result_types,
        ),
        "online_stake" => {
            intrinsic_node(loc, AVMOp::OnlineStake, vec![], resolved_args, result_types)
        }
        "mimc_bn254mp110" => intrinsic_node(
            loc,
            AVMOp::Mimc,
            vec![imm_str("BN254Mp110")],
            resolved_args,
            result_types,
        ),
        "mimc_bls12_381mp111" => intrinsic_node(
            loc,
            AVMOp::Mimc,
            vec![imm_str("BLS12_381Mp111")],
            resolved_args,
            result_types,
        ),
        "falcon_verify" => intrinsic_node(
            loc,
            AVMOp::FalconVerify,
            vec![],
            resolved_args,
            result_types,
        ),
        "poseidon2_bn254t2" => intrinsic_node(
            loc,
            AVMOp::Poseidon2,
            vec![imm_str("BN254t2")],
            resolved_args,
            result_types,
        ),
        "poseidon2_bls12_381t2" => intrinsic_node(
            loc,
            AVMOp::Poseidon2,
            vec![imm_str("BLS12_381t2")],
            resolved_args,
            result_types,
        ),

        // --- Account & Asset holding queries ---
        "balance" => intrinsic_node(loc, AVMOp::Balance, vec![], resolved_args, result_types),
        "min_balance" => {
            intrinsic_node(loc, AVMOp::MinBalance, vec![], resolved_args, result_types)
        }
        "asset_holding_balance" => intrinsic_node(
            loc,
            AVMOp::AssetHoldingGet,
            vec![imm_str("AssetBalance")],
            resolved_args,
            result_types,
        ),
        "asset_holding_frozen" => intrinsic_node(
            loc,
            AVMOp::AssetHoldingGet,
            vec![imm_str("AssetFrozen")],
            resolved_args,
            result_types,
        ),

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
            Ok(bytes_constant_node(
                sel.to_vec(),
                AvmBytesEncoding::Base16,
                loc,
                result_types,
            ))
        }
        "arc28_event_selector" => {
            let Some(event_ty) = callee_args.types().next() else {
                return Err(
                    "arc28_event_selector requires an event struct type argument".to_string(),
                );
            };
            let sel = crate::arc56::compute_event_selector(tcx, event_ty)?;
            Ok(bytes_constant_node(
                sel.to_vec(),
                AvmBytesEncoding::Base16,
                loc,
                result_types,
            ))
        }

        // --- Prefix-dispatched field families ---
        other => {
            if let Some(rest) = other.strip_prefix("txn_") {
                if let Some(field) = txn_array_field(rest) {
                    let idx = is_const_u8(tcx, instance, raw_args, 0, span);
                    let (op, immediates) = txna_op(field, idx);
                    return intrinsic_node(loc, op, immediates, resolved_args, result_types);
                }
                if let Some(field) = txn_scalar_field(rest) {
                    return intrinsic_node(
                        loc,
                        AVMOp::Txn,
                        vec![imm_str(field)],
                        resolved_args,
                        result_types,
                    );
                }
            }
            if let Some(rest) = other.strip_prefix("gtxn_")
                && let Some(field) = txn_scalar_field(rest)
            {
                let (op, immediates) = match is_const_u8(tcx, instance, raw_args, 0, span) {
                    Some(t) => (AVMOp::Gtxn, vec![imm_u8(t), imm_str(field)]),
                    None => (AVMOp::Gtxns, vec![imm_str(field)]),
                };
                return intrinsic_node(loc, op, immediates, resolved_args, result_types);
            }
            if let Some(rest) = other.strip_prefix("gtxna_")
                && let Some(field) = txn_array_field(rest)
            {
                let t = is_const_u8(tcx, instance, raw_args, 0, span);
                let i = is_const_u8(tcx, instance, raw_args, 1, span);
                let (op, immediates) = gtxna_op(field, t, i);
                return intrinsic_node(loc, op, immediates, resolved_args, result_types);
            }
            if let Some(rest) = other.strip_prefix("itxn_field_")
                && let Some(field) = txn_scalar_field(rest).or_else(|| txn_array_field(rest))
            {
                return void_intrinsic(
                    loc,
                    AVMOp::ItxnField,
                    vec![imm_str(field)],
                    resolved_args,
                );
            }
            if let Some(rest) = other.strip_prefix("itxna_")
                && let Some(field) = txn_array_field(rest)
            {
                let idx = is_const_u8(tcx, instance, raw_args, 0, span);
                let (op, immediates) = itxna_op(field, idx);
                return intrinsic_node(loc, op, immediates, resolved_args, result_types);
            }
            if let Some(rest) = other.strip_prefix("itxn_")
                && let Some(field) = txn_scalar_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::Itxn,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("gitxn_")
                && let Some(field) = txn_scalar_field(rest)
            {
                let t = is_const_u8(tcx, instance, raw_args, 0, span).ok_or_else(|| {
                    "gitxn group index must be a compile-time constant <= 255".to_string()
                })?;
                return intrinsic_node(
                    loc,
                    AVMOp::Gitxn,
                    vec![imm_u8(t), imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("gitxna_")
                && let Some(field) = txn_array_field(rest)
            {
                let t = is_const_u8(tcx, instance, raw_args, 0, span).ok_or_else(|| {
                    "gitxna group index must be a compile-time constant <= 255".to_string()
                })?;
                let i = is_const_u8(tcx, instance, raw_args, 1, span);
                let (op, immediates) = gitxna_op(field, t, i);
                return intrinsic_node(loc, op, immediates, resolved_args, result_types);
            }
            if let Some(rest) = other.strip_prefix("global_")
                && let Some(field) = global_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::Global,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("block_")
                && let Some(field) = block_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::Block,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("acct_params_")
                && let Some(field) = acct_params_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::AcctParamsGet,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("asset_params_")
                && let Some(field) = asset_params_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::AssetParamsGet,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("app_params_get_")
                && let Some(field) = app_params_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::AppParamsGet,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            if let Some(rest) = other.strip_prefix("app_params_set_")
                && let Some(field) = app_params_field(rest)
            {
                return void_intrinsic(
                    loc,
                    AVMOp::AppParamsSet,
                    vec![imm_str(field)],
                    resolved_args,
                );
            }
            if let Some(rest) = other.strip_prefix("voter_params_")
                && let Some(field) = voter_params_field(rest)
            {
                return intrinsic_node(
                    loc,
                    AVMOp::VoterParamsGet,
                    vec![imm_str(field)],
                    resolved_args,
                    result_types,
                );
            }
            Err(format!("unknown AVM intrinsic `{other}`"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_variant_ok(op: AVMOp, immediates: &[IntrinsicImmediate]) {
        assert!(
            op.get_variant(immediates).is_ok(),
            "invalid immediates {immediates:?} for {op:?}"
        );
    }

    #[test]
    fn field_family_mappings() {
        assert_eq!(txn_scalar_field("sender"), Some("Sender"));
        assert_eq!(txn_scalar_field("app_id"), Some("ApplicationID"));
        assert_eq!(txn_scalar_field("type_bytes"), Some("Type"));
        assert_eq!(txn_scalar_field("txn_id"), Some("TxID"));
        assert_eq!(txn_scalar_field("config_asset_total"), Some("ConfigAssetTotal"));
        assert_eq!(txn_scalar_field("reject_version"), Some("RejectVersion"));
        assert_eq!(txn_scalar_field("nope"), None);

        assert_eq!(txn_array_field("app_arg"), Some("ApplicationArgs"));
        assert_eq!(txn_array_field("application_args"), Some("ApplicationArgs"));
        assert_eq!(txn_array_field("logs"), Some("Logs"));
        assert_eq!(txn_array_field("nope"), None);

        assert_eq!(global_field("min_txn_fee"), Some("MinTxnFee"));
        assert_eq!(global_field("opcode_budget"), Some("OpcodeBudget"));
        assert_eq!(global_field("payouts_max_balance"), Some("PayoutsMaxBalance"));
        assert_eq!(global_field("nope"), None);

        assert_eq!(block_field("seed"), Some("BlkSeed"));
        assert_eq!(
            block_field("sha512_256_txn_commitment"),
            Some("BlkSha512_256TxnCommitment")
        );
        assert_eq!(block_field("nope"), None);

        assert_eq!(acct_params_field("balance"), Some("AcctBalance"));
        assert_eq!(acct_params_field("last_heartbeat"), Some("AcctLastHeartbeat"));
        assert_eq!(acct_params_field("nope"), None);

        assert_eq!(asset_params_field("creator"), Some("AssetCreator"));
        assert_eq!(asset_params_field("metadata_hash"), Some("AssetMetadataHash"));
        assert_eq!(asset_params_field("nope"), None);

        assert_eq!(app_params_field("approval_program"), Some("AppApprovalProgram"));
        assert_eq!(app_params_field("family_box_access"), Some("AppFamilyBoxAccess"));
        assert_eq!(app_params_field("nope"), None);

        assert_eq!(voter_params_field("balance"), Some("VoterBalance"));
        assert_eq!(voter_params_field("nope"), None);
    }

    #[test]
    fn txn_schema_and_gtxn_field_mappings() {
        for (snake, field) in [
            ("global_num_uint", "GlobalNumUint"),
            ("global_num_byte_slice", "GlobalNumByteSlice"),
            ("local_num_uint", "LocalNumUint"),
            ("local_num_byte_slice", "LocalNumByteSlice"),
            ("application_id", "ApplicationID"),
            ("vote_pk", "VotePK"),
            ("selection_pk", "SelectionPK"),
            ("nonparticipation", "Nonparticipation"),
            ("state_proof_pk", "StateProofPK"),
            ("num_applications", "NumApplications"),
            ("created_asset_id", "CreatedAssetID"),
            ("created_application_id", "CreatedApplicationID"),
            ("last_log", "LastLog"),
            ("num_logs", "NumLogs"),
            ("num_approval_program_pages", "NumApprovalProgramPages"),
            ("num_clear_state_program_pages", "NumClearStateProgramPages"),
        ] {
            assert_eq!(txn_scalar_field(snake), Some(field));
        }
    }

    #[test]
    fn field_mappings_match_puya_variants() {
        let scalar_fields = [
            "Sender", "Fee", "FirstValid", "FirstValidTime", "LastValid", "Note", "Lease",
            "Receiver", "Amount", "CloseRemainderTo", "VotePK", "SelectionPK", "VoteFirst",
            "VoteLast", "VoteKeyDilution", "Type", "TypeEnum", "XferAsset", "AssetAmount",
            "AssetSender", "AssetReceiver", "AssetCloseTo", "GroupIndex", "TxID",
            "ApplicationID", "OnCompletion", "NumAppArgs", "NumAccounts", "ApprovalProgram",
            "ClearStateProgram", "RekeyTo", "ConfigAsset", "ConfigAssetTotal",
            "ConfigAssetDecimals", "ConfigAssetDefaultFrozen", "ConfigAssetUnitName",
            "ConfigAssetName", "ConfigAssetURL", "ConfigAssetMetadataHash", "ConfigAssetManager",
            "ConfigAssetReserve", "ConfigAssetFreeze", "ConfigAssetClawback", "FreezeAsset",
            "FreezeAssetAccount", "FreezeAssetFrozen", "NumAssets", "NumApplications",
            "GlobalNumUint", "GlobalNumByteSlice", "LocalNumUint", "LocalNumByteSlice",
            "ExtraProgramPages", "Nonparticipation", "NumLogs", "CreatedAssetID",
            "CreatedApplicationID", "LastLog", "StateProofPK", "NumApprovalProgramPages",
            "NumClearStateProgramPages", "RejectVersion",
        ];
        for field in scalar_fields {
            let imm = [IntrinsicImmediate::Str(field.to_string())];
            assert_variant_ok(AVMOp::Txn, &imm);
            assert_variant_ok(AVMOp::Itxn, &imm);
            assert_variant_ok(AVMOp::Gtxns, &imm);
            assert_variant_ok(
                AVMOp::Gtxn,
                &[IntrinsicImmediate::Int(0), imm[0].clone()],
            );
            assert_variant_ok(
                AVMOp::Gitxn,
                &[IntrinsicImmediate::Int(0), imm[0].clone()],
            );
        }
        for field in [
            "ApplicationArgs",
            "Accounts",
            "Assets",
            "Applications",
            "Logs",
            "ApprovalProgramPages",
            "ClearStateProgramPages",
        ] {
            let imm = [IntrinsicImmediate::Str(field.to_string())];
            assert_variant_ok(AVMOp::Txnas, &imm);
            assert_variant_ok(AVMOp::Itxnas, &imm);
            assert_variant_ok(AVMOp::Gtxnas, &[IntrinsicImmediate::Int(0), imm[0].clone()]);
            assert_variant_ok(
                AVMOp::Gitxnas,
                &[IntrinsicImmediate::Int(0), imm[0].clone()],
            );
            assert_variant_ok(
                AVMOp::Gtxnsa,
                &[imm[0].clone(), IntrinsicImmediate::Int(0)],
            );
            assert_variant_ok(
                AVMOp::Txna,
                &[imm[0].clone(), IntrinsicImmediate::Int(0)],
            );
            assert_variant_ok(
                AVMOp::Itxna,
                &[imm[0].clone(), IntrinsicImmediate::Int(0)],
            );
            assert_variant_ok(
                AVMOp::Gtxna,
                &[
                    IntrinsicImmediate::Int(0),
                    imm[0].clone(),
                    IntrinsicImmediate::Int(0),
                ],
            );
            assert_variant_ok(
                AVMOp::Gitxna,
                &[
                    IntrinsicImmediate::Int(0),
                    imm[0].clone(),
                    IntrinsicImmediate::Int(0),
                ],
            );
        }
    }

    #[test]
    fn template_var_name_prefix_rules() {
        assert_eq!(template_var_name("FOO", false), "TMPL_FOO");
        assert_eq!(template_var_name("TMPL_FOO", false), "TMPL_FOO");
        assert_eq!(template_var_name("FOO", true), "FOO");
        assert_eq!(template_var_name("TMPL_FOO", true), "TMPL_FOO");
    }

    #[test]
    fn immediate_selection_helpers() {
        let s = |v: &str| IntrinsicImmediate::Str(v.to_string());
        let i = |v: u8| IntrinsicImmediate::Int(i128::from(v));

        assert_eq!(
            txna_op("ApplicationArgs", Some(3)),
            (
                AVMOp::Txna,
                vec![s("ApplicationArgs"), i(3)],
            )
        );
        assert_eq!(
            txna_op("ApplicationArgs", None),
            (AVMOp::Txnas, vec![s("ApplicationArgs")])
        );
        assert_eq!(
            itxna_op("Logs", Some(2)),
            (AVMOp::Itxna, vec![s("Logs"), i(2)])
        );
        assert_eq!(
            itxna_op("Logs", None),
            (AVMOp::Itxnas, vec![s("Logs")])
        );
        assert_eq!(
            gtxna_op("Assets", Some(1), Some(2)),
            (AVMOp::Gtxna, vec![i(1), s("Assets"), i(2)])
        );
        assert_eq!(
            gtxna_op("Assets", Some(1), None),
            (AVMOp::Gtxnas, vec![i(1), s("Assets")])
        );
        assert_eq!(
            gtxna_op("Assets", None, Some(2)),
            (AVMOp::Gtxnsa, vec![s("Assets"), i(2)])
        );
        assert_eq!(
            gtxna_op("Assets", None, None),
            (AVMOp::Gtxnsas, vec![s("Assets")])
        );
        assert_eq!(
            gitxna_op("Accounts", 4, Some(5)),
            (AVMOp::Gitxna, vec![i(4), s("Accounts"), i(5)])
        );
        assert_eq!(
            gitxna_op("Accounts", 4, None),
            (AVMOp::Gitxnas, vec![i(4), s("Accounts")])
        );
        assert_eq!(
            gload_op(Some(1), Some(2)),
            (AVMOp::Gload, vec![i(1), i(2)])
        );
        assert_eq!(
            gload_op(None, Some(2)),
            (AVMOp::Gloads, vec![i(2)])
        );
        assert_eq!(gload_op(Some(1), None), (AVMOp::Gloadss, vec![]));
        assert_eq!(gload_op(None, None), (AVMOp::Gloadss, vec![]));

        for (op, imms) in [
            txna_op("ApplicationArgs", Some(0)),
            txna_op("ApplicationArgs", None),
            itxna_op("Logs", Some(0)),
            itxna_op("Logs", None),
            gtxna_op("Assets", Some(1), Some(2)),
            gtxna_op("Assets", Some(1), None),
            gtxna_op("Assets", None, Some(2)),
            gtxna_op("Assets", None, None),
            gitxna_op("Accounts", 4, Some(5)),
            gitxna_op("Accounts", 4, None),
            gload_op(Some(1), Some(2)),
            gload_op(None, Some(2)),
            gload_op(None, None),
        ] {
            assert_variant_ok(op, &imms);
        }
    }

    #[test]
    fn diverging_intrinsic_is_abort_only() {
        assert!(is_diverging_intrinsic("abort"));
        assert!(!is_diverging_intrinsic("assert"));
        assert!(!is_diverging_intrinsic("log"));
    }

    #[test]
    fn nested_len_substring3_pipeline_is_valid() {
        use puya_common::{ProgramKind, PuyaOptions, SourceAnnotations};
        use puya_ir::models::{
            BasicBlock, Program, Register, SlotAllocation, SlotAllocationStrategy, Subroutine,
        };
        use crate::puya_backend::pipeline::{PipelineConfig, run_pipeline};

        let bytes_ty = IrType::bytes();
        let uint64_ty = IrType::uint64();
        let mut block = BasicBlock::new(0, None);
        let b = Register::new("b", 0, bytes_ty.clone(), None);
        let start = Register::new("start", 0, uint64_ty.clone(), None);
        let result = Register::new("result", 0, bytes_ty.clone(), None);
        block.ops.push(IrNode::new(
            None,
            IrNodeKind::Assignment {
                targets: vec![b.clone()],
                source: Box::new(IrNode::new(
                    None,
                    IrNodeKind::TemplateVar {
                        name: "TMPL_B".to_string(),
                        ir_type: bytes_ty.clone(),
                    },
                )),
            },
        ));
        block.ops.push(IrNode::new(
            None,
            IrNodeKind::Assignment {
                targets: vec![start.clone()],
                source: Box::new(IrNode::new(
                    None,
                    IrNodeKind::TemplateVar {
                        name: "TMPL_START".to_string(),
                        ir_type: uint64_ty.clone(),
                    },
                )),
            },
        ));
        let b_reg = IrNode::new(None, IrNodeKind::Register(b.clone()));
        let start_reg = IrNode::new(None, IrNodeKind::Register(start.clone()));
        let len = IrNode::intrinsic(
            None,
            AVMOp::Len,
            vec![],
            vec![b_reg.clone()],
            None,
            None,
        );
        let substring = IrNode::intrinsic(
            None,
            AVMOp::Substring3,
            vec![],
            vec![b_reg, start_reg, len],
            None,
            Some(vec![bytes_ty.clone()]),
        );
        block.ops.push(IrNode::new(
            None,
            IrNodeKind::Assignment {
                targets: vec![result.clone()],
                source: Box::new(substring),
            },
        ));
        block.terminator = Some(IrNode::new(
            None,
            IrNodeKind::SubroutineReturn {
                result: vec![IrNode::new(None, IrNodeKind::Register(result))],
            },
        ));
        let main = Subroutine::new(
            "main",
            "approval",
            None,
            vec![],
            vec![bytes_ty],
            vec![block],
            None,
        );
        let mut program = Program {
            kind: ProgramKind::Approval,
            main,
            subroutines: vec![],
            avm_version: 11,
            slot_allocation: SlotAllocation {
                reserved: Default::default(),
                strategy: SlotAllocationStrategy::None,
            },
            autosalt: Some(false),
            source_location: None,
        };
        let config = PipelineConfig::new(
            PuyaOptions {
                optimization_level: 2,
                target_avm_version: 11,
                ..PuyaOptions::default()
            },
            SourceAnnotations::new(),
            "approval",
        );
        let output = run_pipeline(&mut program, config).expect("pipeline succeeds");
        assert!(output.teal.contains("len"));
        assert!(output.teal.contains("substring3"));
    }
}
