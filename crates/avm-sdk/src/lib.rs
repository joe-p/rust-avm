//! `no_std` Algorand AVM SDK: native types, storage primitives, transaction/global/inner-txn
//! helpers, ARC-4 codec, and compiler intrinsics.
#![no_std]

pub mod abi_txn;
pub mod arc4;
pub mod arrays;
pub mod compiled;
pub mod intrinsics;
pub mod storage;
pub mod types;

pub use arc4::{AbiVoid, Arc4Codec, DynamicBytes, TypedAbiCall};
pub use arrays::{
    Array, DynamicArray, FixedArray, ImmutableArray, ImmutableFixedArray, ReferenceArray,
    StaticArray,
};
pub use avm_macros::{
    address, address_bytes, approval, arc4_struct, bare, base32, base64, clear, compile_contract,
    contract, event, hex, init, interface, interface_stub_impl, intrinsic, logged_assert, logged_err,
    logicsig, logicsig_address, match_arc65_error, method, packed, selector, ufixed, ufixed_bytes,
};
pub use compiled::{
    APP_PAGE_BYTES, Arc4Create, CompiledContract, EmbeddedContract, GroupedArc4Create, MAX_PROGRAM_BYTES,
    MAX_PROGRAM_PAGES, MAX_PROGRAM_PAGE_BYTES, TemplateVarKind, arc4_create, arc4_create_app,
    arc4_create_ret,
};
pub use storage::{
    Arc4Vec, AvmBox, AvmVec, Box, BoxMap, BoxRef, BoxResizeHook, BoxVec, BoxView, GlobalMap,
    GlobalState, LocalAccount, LocalMap, LocalState, Packable, RootHook, RuntimeKey, StateBox,
    StateValue, StorageKey,
};
pub use types::{
    Address, AppId, AssetId, AvmSize, AvmString, Bytes, FixedBytes, OnCompletion, OpUpFeeSource,
    String, TemplateVarType, ToLogBytes, TxnType, BigUInt, size_of,
};

/// Loads a compile-time deploy template variable (`TMPL_<name>`) of type `T`.
#[inline(always)]
pub fn template_var<T: TemplateVarType>(name: &'static str) -> T {
    T::load_template_var(name)
}

/// Loads a compile-time deploy template variable with an exact (unprefixed/custom-prefixed)
/// symbol name (e.g. `"PRFX_GREETING"`).
#[inline(always)]
pub fn template_var_raw<T: TemplateVarType>(full_name: &'static str) -> T {
    T::load_template_var_raw(full_name)
}

/// Loads an ARC-4 encoded compile-time deploy template variable (`TMPL_<name>`) and decodes it
/// without redundant runtime validation (matches Puya's `TemplateVar[Struct/Tuple]`).
#[inline(always)]
pub fn template_var_arc4<T: Arc4Codec>(name: &'static str) -> T {
    T::arc4_decode_unchecked(intrinsics::template_var_bytes_typed::<T>(name))
}

/// LogicSig helpers (`arg_0..3`, `arg N`, `args`, and return conversion).
pub mod lsig {
    use crate::intrinsics;
    use crate::types::Bytes;

    /// Reads LogicSig argument `index` (`arg_0..3` / `arg N` for const u8, `args` for dynamic).
    #[inline(always)]
    pub fn arg(index: u64) -> Bytes {
        intrinsics::lsig_arg(index)
    }

    /// Converts a `#[logicsig]` function return value (`bool` or `u64`) to a `u64` approval status.
    pub trait LogicSigReturn {
        fn into_approval(self) -> u64;
    }

    impl LogicSigReturn for bool {
        #[inline(always)]
        fn into_approval(self) -> u64 {
            self as u64
        }
    }

    impl LogicSigReturn for u64 {
        #[inline(always)]
        fn into_approval(self) -> u64 {
            self
        }
    }
}

/// Immediately aborts execution (`err` opcode), rolling back the transaction group.
#[inline(always)]
pub fn abort() -> ! {
    intrinsics::abort()
}

/// Asserts `cond` is true, emitting the AVM `assert` opcode.
#[inline(always)]
pub fn assert(cond: bool) {
    intrinsics::assert(cond)
}

/// Asserts `cond` is true, attaching a compile-time message as a TEAL comment on the
/// `assert` line (equivalent to puyapy `assert cond, "message"`). Runtime semantics are
/// identical to [`assert`]; use [`logged_assert!`] for ARC-65 runtime logging.
#[inline(always)]
pub fn assert_msg(cond: bool, msg: &'static str) {
    intrinsics::assert_msg(cond, msg)
}

/// Emits an AVM `log` opcode with `msg`.
#[inline(always)]
pub fn log(msg: Bytes) {
    intrinsics::log(msg)
}

/// Emits an AVM `log` opcode with any [`ToLogBytes`] value.
#[inline(always)]
pub fn log_val<T: ToLogBytes>(val: T) {
    intrinsics::log(val.to_log_bytes());
}

/// Ensures at least `required_budget` opcode budget remains by submitting minimal inner
/// DeleteApplication op-up transactions (`0x068101` = v6 `int 1; return`) with zero fee
/// (`OpUpFeeSource::GroupCredit`).
#[inline(always)]
pub fn ensure_budget(required_budget: u64) {
    ensure_budget_with_fee_source(required_budget, OpUpFeeSource::GroupCredit);
}

/// Ensures at least `required_budget` opcode budget remains using the given [`OpUpFeeSource`].
pub fn ensure_budget_with_fee_source(required_budget: u64, fee_source: OpUpFeeSource) {
    let target = required_budget + 10;
    let noop_prog = Bytes::from_slice(&[0x06, 0x81, 0x01]);
    while intrinsics::global_opcode_budget() < target {
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_on_completion(OnCompletion::DeleteApplication as u64);
        intrinsics::itxn_field_approval_program(noop_prog);
        intrinsics::itxn_field_clear_state_program(noop_prog);
        match fee_source {
            OpUpFeeSource::GroupCredit => intrinsics::itxn_field_fee(0),
            OpUpFeeSource::AppAccount => {
                intrinsics::itxn_field_fee(intrinsics::global_min_txn_fee());
            }
            OpUpFeeSource::Any => {}
        }
        intrinsics::itxn_submit();
    }
}

/// Logs one or more [`ToLogBytes`] values concatenated together, with an optional separator:
/// - `avm_sdk::log_many!(a, b, c)`
/// - `avm_sdk::log_many!(sep = b"_"; a, b, c)`
#[macro_export]
macro_rules! log_many {
    ($single:expr $(,)?) => {{
        $crate::log($crate::ToLogBytes::to_log_bytes($single));
    }};
    (sep = $sep:expr; $first:expr $(, $rest:expr)* $(,)?) => {{
        let __avm_sep = $crate::ToLogBytes::to_log_bytes($sep);
        let mut __avm_buf = $crate::ToLogBytes::to_log_bytes($first);
        $(
            __avm_buf = __avm_buf.concat(__avm_sep).concat($crate::ToLogBytes::to_log_bytes($rest));
        )*
        $crate::log(__avm_buf);
    }};
    ($first:expr $(, $rest:expr)+ $(,)?) => {{
        let mut __avm_buf = $crate::ToLogBytes::to_log_bytes($first);
        $(
            __avm_buf = __avm_buf.concat($crate::ToLogBytes::to_log_bytes($rest));
        )+
        $crate::log(__avm_buf);
    }};
}

/// Asserts `cond` with a compile-time TEAL comment message (puyapy `assert cond, "msg"`).
///
/// Runtime semantics are identical to [`assert`]; the message is emitted as a comment on the
/// TEAL `assert` opcode rather than logged. Use [`logged_assert!`] for ARC-65 runtime logging.
#[macro_export]
macro_rules! assert_msg {
    ($cond:expr, $msg:expr $(,)?) => {
        $crate::assert_msg($cond, $msg)
    };
}

/// Low-level AVM math, bitwise, and encoding op wrappers (`exp`, `sqrt`, `bsqrt`, `addw`, `getbit`, `setbit`, `bitlen`, `shl`, `shr`).
pub mod ops {
    use crate::intrinsics;
    use crate::types::{BigUInt, Bytes};

    #[inline(always)]
    pub fn exp(base: u64, pow: u64) -> u64 {
        intrinsics::exp(base, pow)
    }

    #[inline(always)]
    pub fn sqrt(v: u64) -> u64 {
        intrinsics::sqrt(v)
    }

    #[inline(always)]
    pub fn bsqrt(v: BigUInt) -> BigUInt {
        v.sqrt()
    }

    /// 64-bit widening addition returning `(carry_hi, low)`.
    #[inline(always)]
    pub fn addw(a: u64, b: u64) -> (u64, u64) {
        intrinsics::addw(a, b)
    }

    /// 64-bit widening multiplication returning `(hi, lo)`.
    #[inline(always)]
    pub fn mulw(a: u64, b: u64) -> (u64, u64) {
        intrinsics::mulw(a, b)
    }

    /// 128-bit widening exponentiation `base ** pow` returning `(hi, lo)`.
    #[inline(always)]
    pub fn expw(base: u64, pow: u64) -> (u64, u64) {
        intrinsics::expw(base, pow)
    }

    /// 128-bit division/modulo `(a_hi:a_lo) / (b_hi:b_lo)` returning `(q_hi, q_lo, r_hi, r_lo)`.
    #[inline(always)]
    pub fn divmodw(a_hi: u64, a_lo: u64, b_hi: u64, b_lo: u64) -> (u64, u64, u64, u64) {
        intrinsics::divmodw(a_hi, a_lo, b_hi, b_lo)
    }

    #[inline(always)]
    pub fn shl(a: u64, b: u64) -> u64 {
        intrinsics::shl(a, b)
    }

    #[inline(always)]
    pub fn shr(a: u64, b: u64) -> u64 {
        intrinsics::shr(a, b)
    }

    #[inline(always)]
    pub fn bitlen_u64(v: u64) -> u64 {
        intrinsics::bitlen_u64(v)
    }

    #[inline(always)]
    pub fn bitlen_bytes(b: Bytes) -> u64 {
        intrinsics::bitlen_bytes(b)
    }

    #[inline(always)]
    pub fn getbit_u64(v: u64, idx: u64) -> bool {
        intrinsics::getbit_u64(v, idx)
    }

    #[inline(always)]
    pub fn setbit_u64(v: u64, idx: u64, val: bool) -> u64 {
        intrinsics::setbit_u64(v, idx, val)
    }

    #[inline(always)]
    pub fn getbit_bytes(b: Bytes, idx: u64) -> bool {
        intrinsics::getbit_bytes(b, idx)
    }

    #[inline(always)]
    pub fn setbit_bytes(b: Bytes, idx: u64, val: bool) -> Bytes {
        intrinsics::setbit_bytes(b, idx, val)
    }

    #[inline(always)]
    pub fn base64_decode_std(b: Bytes) -> Bytes {
        intrinsics::base64_decode_std(b)
    }

    #[inline(always)]
    pub fn base64_decode_url(b: Bytes) -> Bytes {
        intrinsics::base64_decode_url(b)
    }

    #[inline(always)]
    pub fn select_u64(when_false: u64, when_true: u64, cond: bool) -> u64 {
        intrinsics::select_u64(when_false, when_true, cond)
    }

    #[inline(always)]
    pub fn select_bytes(when_false: Bytes, when_true: Bytes, cond: bool) -> Bytes {
        intrinsics::select_bytes(when_false, when_true, cond)
    }

    #[inline(always)]
    pub fn app_box_put(app_id: u64, name: Bytes, val: Bytes) {
        intrinsics::app_box_put(app_id, name, val);
    }
}

/// Current transaction field accessors (`txn` / `txna` / `txnas` / `gtxns`).
pub mod tx {
    use crate::intrinsics;
    use crate::types::{Address, AppId, AssetId, Bytes};

    #[inline(always)]
    pub fn sender() -> Address {
        intrinsics::txn_sender()
    }

    #[inline(always)]
    pub fn fee() -> u64 {
        intrinsics::txn_fee()
    }

    #[inline(always)]
    pub fn amount() -> u64 {
        intrinsics::txn_amount()
    }

    #[inline(always)]
    pub fn receiver() -> Address {
        intrinsics::txn_receiver()
    }

    #[inline(always)]
    pub fn application_id() -> u64 {
        intrinsics::txn_application_id()
    }

    #[inline(always)]
    pub fn on_completion() -> u64 {
        intrinsics::txn_on_completion()
    }

    #[inline(always)]
    pub fn num_app_args() -> u64 {
        intrinsics::txn_num_app_args()
    }

    #[inline(always)]
    pub fn num_accounts() -> u64 {
        intrinsics::txn_num_accounts()
    }

    #[inline(always)]
    pub fn num_assets() -> u64 {
        intrinsics::txn_num_assets()
    }

    #[inline(always)]
    pub fn num_applications() -> u64 {
        intrinsics::txn_num_applications()
    }

    #[inline(always)]
    pub fn app_arg(index: u64) -> Bytes {
        intrinsics::txn_app_arg(index)
    }

    #[inline(always)]
    pub fn application_args(index: u64) -> Bytes {
        intrinsics::txn_app_arg(index)
    }

    #[inline(always)]
    pub fn accounts(index: u64) -> Address {
        intrinsics::txn_accounts(index)
    }

    #[inline(always)]
    pub fn assets(index: u64) -> AssetId {
        intrinsics::txn_assets(index)
    }

    #[inline(always)]
    pub fn applications(index: u64) -> AppId {
        intrinsics::txn_applications(index)
    }

    #[inline(always)]
    pub fn reject_version() -> u64 {
        intrinsics::txn_reject_version()
    }

    #[inline(always)]
    pub fn first_valid() -> u64 {
        intrinsics::txn_first_valid()
    }

    #[inline(always)]
    pub fn first_valid_time() -> u64 {
        intrinsics::txn_first_valid_time()
    }

    #[inline(always)]
    pub fn last_valid() -> u64 {
        intrinsics::txn_last_valid()
    }

    #[inline(always)]
    pub fn note() -> Bytes {
        intrinsics::txn_note()
    }

    #[inline(always)]
    pub fn group_index() -> u64 {
        intrinsics::txn_group_index()
    }

    #[inline(always)]
    pub fn type_enum() -> u64 {
        intrinsics::txn_type_enum()
    }

    #[inline(always)]
    pub fn type_bytes() -> Bytes {
        intrinsics::txn_type()
    }

    #[inline(always)]
    pub fn xfer_asset() -> AssetId {
        intrinsics::txn_xfer_asset()
    }

    #[inline(always)]
    pub fn asset_amount() -> u64 {
        intrinsics::txn_asset_amount()
    }

    #[inline(always)]
    pub fn asset_receiver() -> Address {
        intrinsics::txn_asset_receiver()
    }

    #[inline(always)]
    pub fn rekey_to() -> Address {
        intrinsics::txn_rekey_to()
    }

    #[inline(always)]
    pub fn close_remainder_to() -> Address {
        intrinsics::txn_close_remainder_to()
    }

    #[inline(always)]
    pub fn lease() -> Bytes {
        intrinsics::txn_lease()
    }

    #[inline(always)]
    pub fn tx_id() -> Bytes {
        intrinsics::txn_tx_id()
    }

    #[inline(always)]
    pub fn vote_pk() -> Bytes {
        intrinsics::txn_vote_pk()
    }

    #[inline(always)]
    pub fn selection_pk() -> Bytes {
        intrinsics::txn_selection_pk()
    }

    #[inline(always)]
    pub fn vote_first() -> u64 {
        intrinsics::txn_vote_first()
    }

    #[inline(always)]
    pub fn vote_last() -> u64 {
        intrinsics::txn_vote_last()
    }

    #[inline(always)]
    pub fn vote_key_dilution() -> u64 {
        intrinsics::txn_vote_key_dilution()
    }

    #[inline(always)]
    pub fn asset_sender() -> Address {
        intrinsics::txn_asset_sender()
    }

    #[inline(always)]
    pub fn asset_close_to() -> Address {
        intrinsics::txn_asset_close_to()
    }

    #[inline(always)]
    pub fn approval_program() -> Bytes {
        intrinsics::txn_approval_program()
    }

    #[inline(always)]
    pub fn clear_state_program() -> Bytes {
        intrinsics::txn_clear_state_program()
    }

    #[inline(always)]
    pub fn config_asset() -> AssetId {
        intrinsics::txn_config_asset()
    }

    #[inline(always)]
    pub fn config_asset_total() -> u64 {
        intrinsics::txn_config_asset_total()
    }

    #[inline(always)]
    pub fn config_asset_decimals() -> u64 {
        intrinsics::txn_config_asset_decimals()
    }

    #[inline(always)]
    pub fn config_asset_default_frozen() -> bool {
        intrinsics::txn_config_asset_default_frozen()
    }

    #[inline(always)]
    pub fn config_asset_unit_name() -> Bytes {
        intrinsics::txn_config_asset_unit_name()
    }

    #[inline(always)]
    pub fn config_asset_name() -> Bytes {
        intrinsics::txn_config_asset_name()
    }

    #[inline(always)]
    pub fn config_asset_url() -> Bytes {
        intrinsics::txn_config_asset_url()
    }

    #[inline(always)]
    pub fn config_asset_metadata_hash() -> Bytes {
        intrinsics::txn_config_asset_metadata_hash()
    }

    #[inline(always)]
    pub fn config_asset_manager() -> Address {
        intrinsics::txn_config_asset_manager()
    }

    #[inline(always)]
    pub fn config_asset_reserve() -> Address {
        intrinsics::txn_config_asset_reserve()
    }

    #[inline(always)]
    pub fn config_asset_freeze() -> Address {
        intrinsics::txn_config_asset_freeze()
    }

    #[inline(always)]
    pub fn config_asset_clawback() -> Address {
        intrinsics::txn_config_asset_clawback()
    }

    #[inline(always)]
    pub fn freeze_asset() -> AssetId {
        intrinsics::txn_freeze_asset()
    }

    #[inline(always)]
    pub fn freeze_asset_account() -> Address {
        intrinsics::txn_freeze_asset_account()
    }

    #[inline(always)]
    pub fn freeze_asset_frozen() -> bool {
        intrinsics::txn_freeze_asset_frozen()
    }

    #[inline(always)]
    pub fn global_num_uint() -> u64 {
        intrinsics::txn_global_num_uint()
    }

    #[inline(always)]
    pub fn global_num_byte_slice() -> u64 {
        intrinsics::txn_global_num_byte_slice()
    }

    #[inline(always)]
    pub fn local_num_uint() -> u64 {
        intrinsics::txn_local_num_uint()
    }

    #[inline(always)]
    pub fn local_num_byte_slice() -> u64 {
        intrinsics::txn_local_num_byte_slice()
    }

    #[inline(always)]
    pub fn extra_program_pages() -> u64 {
        intrinsics::txn_extra_program_pages()
    }

    #[inline(always)]
    pub fn nonparticipation() -> bool {
        intrinsics::txn_nonparticipation()
    }

    #[inline(always)]
    pub fn num_logs() -> u64 {
        intrinsics::txn_num_logs()
    }

    #[inline(always)]
    pub fn created_asset_id() -> AssetId {
        intrinsics::txn_created_asset_id()
    }

    #[inline(always)]
    pub fn created_application_id() -> AppId {
        intrinsics::txn_created_application_id()
    }

    #[inline(always)]
    pub fn last_log() -> Bytes {
        intrinsics::txn_last_log()
    }

    #[inline(always)]
    pub fn state_proof_pk() -> Bytes {
        intrinsics::txn_state_proof_pk()
    }

    #[inline(always)]
    pub fn num_approval_program_pages() -> u64 {
        intrinsics::txn_num_approval_program_pages()
    }

    #[inline(always)]
    pub fn num_clear_state_program_pages() -> u64 {
        intrinsics::txn_num_clear_state_program_pages()
    }

    #[inline(always)]
    pub fn group_sender(idx: u64) -> Address {
        intrinsics::gtxn_sender(idx)
    }

    #[inline(always)]
    pub fn group_amount(idx: u64) -> u64 {
        intrinsics::gtxn_amount(idx)
    }

    #[inline(always)]
    pub fn group_receiver(idx: u64) -> Address {
        intrinsics::gtxn_receiver(idx)
    }

    #[inline(always)]
    pub fn group_type_enum(idx: u64) -> u64 {
        intrinsics::gtxn_type_enum(idx)
    }

    #[inline(always)]
    pub fn group_fee(idx: u64) -> u64 {
        intrinsics::gtxn_fee(idx)
    }

    #[inline(always)]
    pub fn group_num_app_args(idx: u64) -> u64 {
        intrinsics::gtxn_num_app_args(idx)
    }

    #[inline(always)]
    pub fn group_app_arg(group_idx: u64, arg_idx: u64) -> Bytes {
        intrinsics::gtxna_application_args(group_idx, arg_idx)
    }

    #[inline(always)]
    pub fn logs(index: u64) -> Bytes {
        intrinsics::txn_logs(index)
    }

    #[inline(always)]
    pub fn approval_program_pages(index: u64) -> Bytes {
        intrinsics::txn_approval_program_pages(index)
    }

    #[inline(always)]
    pub fn clear_state_program_pages(index: u64) -> Bytes {
        intrinsics::txn_clear_state_program_pages(index)
    }

    #[inline(always)]
    pub fn gaid(group_idx: u64) -> u64 {
        intrinsics::gaid(group_idx)
    }

    #[inline(always)]
    pub fn gload_u64(group_idx: u64, slot: u64) -> u64 {
        intrinsics::gload_u64(group_idx, slot)
    }

    #[inline(always)]
    pub fn gload_bytes(group_idx: u64, slot: u64) -> Bytes {
        intrinsics::gload_bytes(group_idx, slot)
    }
}

/// Global ledger parameter accessors (`global <field>`).
pub mod global {
    use crate::intrinsics;
    use crate::types::{Address, AppId, Bytes};

    #[inline(always)]
    pub fn round() -> u64 {
        intrinsics::global_round()
    }

    #[inline(always)]
    pub fn latest_timestamp() -> u64 {
        intrinsics::global_latest_timestamp()
    }

    #[inline(always)]
    pub fn current_application_id() -> AppId {
        intrinsics::global_current_application_id()
    }

    #[inline(always)]
    pub fn current_application_address() -> Address {
        intrinsics::global_current_application_address()
    }

    #[inline(always)]
    pub fn creator_address() -> Address {
        intrinsics::global_creator_address()
    }

    #[inline(always)]
    pub fn zero_address() -> Address {
        intrinsics::global_zero_address()
    }

    #[inline(always)]
    pub fn group_size() -> u64 {
        intrinsics::global_group_size()
    }

    #[inline(always)]
    pub fn min_txn_fee() -> u64 {
        intrinsics::global_min_txn_fee()
    }

    #[inline(always)]
    pub fn min_balance() -> u64 {
        intrinsics::global_min_balance()
    }

    #[inline(always)]
    pub fn opcode_budget() -> u64 {
        intrinsics::global_opcode_budget()
    }

    #[inline(always)]
    pub fn caller_application_id() -> AppId {
        intrinsics::global_caller_application_id()
    }

    #[inline(always)]
    pub fn caller_application_address() -> Address {
        intrinsics::global_caller_application_address()
    }

    #[inline(always)]
    pub fn asset_create_min_balance() -> u64 {
        intrinsics::global_asset_create_min_balance()
    }

    #[inline(always)]
    pub fn asset_opt_in_min_balance() -> u64 {
        intrinsics::global_asset_opt_in_min_balance()
    }

    #[inline(always)]
    pub fn genesis_hash() -> Bytes {
        intrinsics::global_genesis_hash()
    }

    #[inline(always)]
    pub fn payouts_enabled() -> bool {
        intrinsics::global_payouts_enabled()
    }

    #[inline(always)]
    pub fn payouts_go_online_fee() -> u64 {
        intrinsics::global_payouts_go_online_fee()
    }

    #[inline(always)]
    pub fn payouts_percent() -> u64 {
        intrinsics::global_payouts_percent()
    }

    #[inline(always)]
    pub fn payouts_min_balance() -> u64 {
        intrinsics::global_payouts_min_balance()
    }

    #[inline(always)]
    pub fn payouts_max_balance() -> u64 {
        intrinsics::global_payouts_max_balance()
    }
}

/// Block header queries (`block <field>`, AVM 11 & AVM 13).
pub mod block {
    use crate::intrinsics;
    use crate::types::{Address, Bytes};

    #[inline(always)]
    pub fn seed(round: u64) -> Bytes {
        intrinsics::block_seed(round)
    }

    #[inline(always)]
    pub fn timestamp(round: u64) -> u64 {
        intrinsics::block_timestamp(round)
    }

    #[inline(always)]
    pub fn proposer(round: u64) -> Address {
        intrinsics::block_proposer(round)
    }

    #[inline(always)]
    pub fn fees_collected(round: u64) -> u64 {
        intrinsics::block_fees_collected(round)
    }

    #[inline(always)]
    pub fn bonus(round: u64) -> u64 {
        intrinsics::block_bonus(round)
    }

    #[inline(always)]
    pub fn branch(round: u64) -> Bytes {
        intrinsics::block_branch(round)
    }

    #[inline(always)]
    pub fn fee_sink(round: u64) -> Address {
        intrinsics::block_fee_sink(round)
    }

    #[inline(always)]
    pub fn protocol(round: u64) -> Bytes {
        intrinsics::block_protocol(round)
    }

    #[inline(always)]
    pub fn txn_counter(round: u64) -> u64 {
        intrinsics::block_txn_counter(round)
    }

    #[inline(always)]
    pub fn proposer_payout(round: u64) -> u64 {
        intrinsics::block_proposer_payout(round)
    }

    #[inline(always)]
    pub fn branch512(round: u64) -> Bytes {
        intrinsics::block_branch512(round)
    }

    #[inline(always)]
    pub fn sha512_256_txn_commitment(round: u64) -> Bytes {
        intrinsics::block_sha512_256_txn_commitment(round)
    }

    #[inline(always)]
    pub fn sha256_txn_commitment(round: u64) -> Bytes {
        intrinsics::block_sha256_txn_commitment(round)
    }

    #[inline(always)]
    pub fn sha512_txn_commitment(round: u64) -> Bytes {
        intrinsics::block_sha512_txn_commitment(round)
    }
}

/// AVM 11 voter params queries (`voter_params_get`).
pub mod voter {
    use crate::intrinsics;
    use crate::types::Address;

    #[inline(always)]
    pub fn balance(account: Address) -> (u64, bool) {
        intrinsics::voter_params_balance(account)
    }

    #[inline(always)]
    pub fn balance_offset(account: u64) -> (u64, bool) {
        intrinsics::voter_params_balance_offset(account)
    }

    #[inline(always)]
    pub fn incentive_eligible(account: Address) -> (bool, bool) {
        intrinsics::voter_params_incentive_eligible(account)
    }

    #[inline(always)]
    pub fn incentive_eligible_offset(account: u64) -> (bool, bool) {
        intrinsics::voter_params_incentive_eligible_offset(account)
    }
}

/// AVM 13 application parameter mutators (`app_params_set`).
pub mod app_params {
    use crate::intrinsics;

    #[inline(always)]
    pub fn set_foreign_box_reads(enabled: bool) {
        intrinsics::app_params_set_foreign_box_reads(enabled);
    }

    #[inline(always)]
    pub fn set_family_box_access(enabled: bool) {
        intrinsics::app_params_set_family_box_access(enabled);
    }
}

/// AVM 13 cross-application box operations (`app_box_*`).
pub mod app_box {
    use crate::intrinsics;
    use crate::types::{AppId, Bytes};

    #[inline(always)]
    pub fn create(app: AppId, name: Bytes, size: u64) -> bool {
        intrinsics::app_box_create(app, name, size)
    }

    #[inline(always)]
    pub fn put(app: AppId, name: Bytes, val: Bytes) {
        intrinsics::app_box_put(app.0, name, val);
    }

    #[inline(always)]
    pub fn get(app: AppId, name: Bytes) -> (Bytes, bool) {
        intrinsics::app_box_get(app, name)
    }

    #[inline(always)]
    pub fn replace(app: AppId, name: Bytes, start: u64, val: Bytes) {
        intrinsics::app_box_replace(app, name, start, val);
    }

    #[inline(always)]
    pub fn extract(app: AppId, name: Bytes, start: u64, len: u64) -> Bytes {
        intrinsics::app_box_extract(app, name, start, len)
    }

    #[inline(always)]
    pub fn splice(app: AppId, name: Bytes, start: u64, del_len: u64, val: Bytes) {
        intrinsics::app_box_splice(app, name, start, del_len, val);
    }

    #[inline(always)]
    pub fn resize(app: AppId, name: Bytes, size: u64) {
        intrinsics::app_box_resize(app, name, size);
    }

    #[inline(always)]
    pub fn len(app: AppId, name: Bytes) -> (u64, bool) {
        intrinsics::app_box_len(app, name)
    }

    #[inline(always)]
    pub fn delete(app: AppId, name: Bytes) -> bool {
        intrinsics::app_box_del(app, name)
    }
}

/// Inner transaction helpers (`itxn_begin` / `itxn_field` / `itxn_submit`).
pub mod itxn {
    use crate::intrinsics;
    use crate::types::{Address, AppId, AssetId, Bytes, OnCompletion, TxnType};

    #[inline(always)]
    pub fn begin() {
        intrinsics::itxn_begin();
    }

    #[inline(always)]
    pub fn next() {
        intrinsics::itxn_next();
    }

    #[inline(always)]
    pub fn submit() {
        intrinsics::itxn_submit();
    }

    /// Emits `itxn_begin` when `is_first` is true, or `itxn_next` otherwise (for dynamic
    /// inner transaction group loops).
    #[inline(always)]
    pub fn begin_or_next(is_first: bool) {
        if is_first {
            intrinsics::itxn_begin();
        } else {
            intrinsics::itxn_next();
        }
    }

    /// Metadata and bytecode pages for a compiled child contract used in C2C factory deploys.
    #[derive(Copy, Clone)]
    pub struct CompiledContract {
        pub approval_program: Bytes,
        pub clear_state_program: Bytes,
        pub extra_program_pages: u64,
        pub global_uints: u64,
        pub global_bytes: u64,
        pub local_uints: u64,
        pub local_bytes: u64,
    }

    /// Sends a zero-fee inner ALGO payment transaction (fee pooled by outer txn).
    #[inline(always)]
    pub fn pay(receiver: Address, amount: u64) {
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
        intrinsics::itxn_field_receiver(receiver);
        intrinsics::itxn_field_amount(amount);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_submit();
    }

    /// Sends a zero-fee inner ASA transfer transaction.
    #[inline(always)]
    pub fn asset_transfer(asset: AssetId, receiver: Address, amount: u64) {
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
        intrinsics::itxn_field_xfer_asset(asset);
        intrinsics::itxn_field_asset_receiver(receiver);
        intrinsics::itxn_field_asset_amount(amount);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_submit();
    }

    #[inline(always)]
    pub fn field_type_enum(v: TxnType) {
        intrinsics::itxn_field_type_enum(v as u64);
    }

    #[inline(always)]
    pub fn field_receiver(v: Address) {
        intrinsics::itxn_field_receiver(v);
    }

    #[inline(always)]
    pub fn field_amount(v: u64) {
        intrinsics::itxn_field_amount(v);
    }

    #[inline(always)]
    pub fn field_fee(v: u64) {
        intrinsics::itxn_field_fee(v);
    }

    #[inline(always)]
    pub fn field_note(v: Bytes) {
        intrinsics::itxn_field_note(v);
    }

    #[inline(always)]
    pub fn field_on_completion(v: OnCompletion) {
        intrinsics::itxn_field_on_completion(v as u64);
    }

    #[inline(always)]
    pub fn field_approval_program(v: Bytes) {
        intrinsics::itxn_field_approval_program(v);
    }

    #[inline(always)]
    pub fn field_clear_state_program(v: Bytes) {
        intrinsics::itxn_field_clear_state_program(v);
    }

    #[inline(always)]
    pub fn field_approval_program_pages(v: Bytes) {
        intrinsics::itxn_field_approval_program_pages(v);
    }

    #[inline(always)]
    pub fn field_clear_state_program_pages(v: Bytes) {
        intrinsics::itxn_field_clear_state_program_pages(v);
    }

    #[inline(always)]
    pub fn field_reject_version(v: u64) {
        intrinsics::itxn_field_reject_version(v);
    }

    #[inline(always)]
    pub fn field_xfer_asset(v: AssetId) {
        intrinsics::itxn_field_xfer_asset(v);
    }

    #[inline(always)]
    pub fn field_asset_receiver(v: Address) {
        intrinsics::itxn_field_asset_receiver(v);
    }

    #[inline(always)]
    pub fn field_asset_amount(v: u64) {
        intrinsics::itxn_field_asset_amount(v);
    }

    #[inline(always)]
    pub fn field_application_id(v: AppId) {
        intrinsics::itxn_field_application_id(v);
    }

    #[inline(always)]
    pub fn field_application_args(v: Bytes) {
        intrinsics::itxn_field_application_args(v);
    }

    #[inline(always)]
    pub fn field_config_asset_default_frozen(v: bool) {
        intrinsics::itxn_field_config_asset_default_frozen(v);
    }

    #[inline(always)]
    pub fn field_nonparticipation(v: bool) {
        intrinsics::itxn_field_nonparticipation(v);
    }

    #[inline(always)]
    pub fn field_type(v: Bytes) {
        intrinsics::itxn_field_type(v);
    }

    #[inline(always)]
    pub fn field_sender(v: Address) {
        intrinsics::itxn_field_sender(v);
    }

    #[inline(always)]
    pub fn field_rekey_to(v: Address) {
        intrinsics::itxn_field_rekey_to(v);
    }

    #[inline(always)]
    pub fn field_close_remainder_to(v: Address) {
        intrinsics::itxn_field_close_remainder_to(v);
    }

    #[inline(always)]
    pub fn field_lease(v: Bytes) {
        intrinsics::itxn_field_lease(v);
    }

    #[inline(always)]
    pub fn field_asset_sender(v: Address) {
        intrinsics::itxn_field_asset_sender(v);
    }

    #[inline(always)]
    pub fn field_asset_close_to(v: Address) {
        intrinsics::itxn_field_asset_close_to(v);
    }

    #[inline(always)]
    pub fn field_accounts(v: Address) {
        intrinsics::itxn_field_accounts(v);
    }

    #[inline(always)]
    pub fn field_assets(v: AssetId) {
        intrinsics::itxn_field_assets(v);
    }

    #[inline(always)]
    pub fn field_applications(v: AppId) {
        intrinsics::itxn_field_applications(v);
    }

    #[inline(always)]
    pub fn field_config_asset(v: AssetId) {
        intrinsics::itxn_field_config_asset(v);
    }

    #[inline(always)]
    pub fn field_config_asset_total(v: u64) {
        intrinsics::itxn_field_config_asset_total(v);
    }

    #[inline(always)]
    pub fn field_config_asset_decimals(v: u64) {
        intrinsics::itxn_field_config_asset_decimals(v);
    }

    #[inline(always)]
    pub fn field_config_asset_unit_name(v: Bytes) {
        intrinsics::itxn_field_config_asset_unit_name(v);
    }

    #[inline(always)]
    pub fn field_config_asset_name(v: Bytes) {
        intrinsics::itxn_field_config_asset_name(v);
    }

    #[inline(always)]
    pub fn field_config_asset_url(v: Bytes) {
        intrinsics::itxn_field_config_asset_url(v);
    }

    #[inline(always)]
    pub fn field_config_asset_metadata_hash(v: Bytes) {
        intrinsics::itxn_field_config_asset_metadata_hash(v);
    }

    #[inline(always)]
    pub fn field_config_asset_manager(v: Address) {
        intrinsics::itxn_field_config_asset_manager(v);
    }

    #[inline(always)]
    pub fn field_config_asset_reserve(v: Address) {
        intrinsics::itxn_field_config_asset_reserve(v);
    }

    #[inline(always)]
    pub fn field_config_asset_freeze(v: Address) {
        intrinsics::itxn_field_config_asset_freeze(v);
    }

    #[inline(always)]
    pub fn field_config_asset_clawback(v: Address) {
        intrinsics::itxn_field_config_asset_clawback(v);
    }

    #[inline(always)]
    pub fn field_freeze_asset(v: AssetId) {
        intrinsics::itxn_field_freeze_asset(v);
    }

    #[inline(always)]
    pub fn field_freeze_asset_account(v: Address) {
        intrinsics::itxn_field_freeze_asset_account(v);
    }

    #[inline(always)]
    pub fn field_freeze_asset_frozen(v: bool) {
        intrinsics::itxn_field_freeze_asset_frozen(v);
    }

    #[inline(always)]
    pub fn field_global_num_uint(v: u64) {
        intrinsics::itxn_field_global_num_uint(v);
    }

    #[inline(always)]
    pub fn field_global_num_byte_slice(v: u64) {
        intrinsics::itxn_field_global_num_byte_slice(v);
    }

    #[inline(always)]
    pub fn field_local_num_uint(v: u64) {
        intrinsics::itxn_field_local_num_uint(v);
    }

    #[inline(always)]
    pub fn field_local_num_byte_slice(v: u64) {
        intrinsics::itxn_field_local_num_byte_slice(v);
    }

    #[inline(always)]
    pub fn field_extra_program_pages(v: u64) {
        intrinsics::itxn_field_extra_program_pages(v);
    }

    #[inline(always)]
    pub fn field_vote_pk(v: Bytes) {
        intrinsics::itxn_field_vote_pk(v);
    }

    #[inline(always)]
    pub fn field_selection_pk(v: Bytes) {
        intrinsics::itxn_field_selection_pk(v);
    }

    #[inline(always)]
    pub fn field_vote_first(v: u64) {
        intrinsics::itxn_field_vote_first(v);
    }

    #[inline(always)]
    pub fn field_vote_last(v: u64) {
        intrinsics::itxn_field_vote_last(v);
    }

    #[inline(always)]
    pub fn field_vote_key_dilution(v: u64) {
        intrinsics::itxn_field_vote_key_dilution(v);
    }

    #[inline(always)]
    pub fn field_state_proof_pk(v: Bytes) {
        intrinsics::itxn_field_state_proof_pk(v);
    }

    #[inline(always)]
    pub fn tx_id() -> Bytes {
        intrinsics::itxn_tx_id()
    }

    #[inline(always)]
    pub fn amount() -> u64 {
        intrinsics::itxn_amount()
    }

    #[inline(always)]
    pub fn receiver() -> Address {
        intrinsics::itxn_receiver()
    }

    #[inline(always)]
    pub fn note() -> Bytes {
        intrinsics::itxn_note()
    }

    #[inline(always)]
    pub fn type_enum() -> u64 {
        intrinsics::itxn_type_enum()
    }

    #[inline(always)]
    pub fn config_asset_name() -> Bytes {
        intrinsics::itxn_config_asset_name()
    }

    #[inline(always)]
    pub fn approval_program() -> Bytes {
        intrinsics::itxn_approval_program()
    }

    #[inline(always)]
    pub fn clear_state_program() -> Bytes {
        intrinsics::itxn_clear_state_program()
    }

    #[inline(always)]
    pub fn extra_program_pages() -> u64 {
        intrinsics::itxn_extra_program_pages()
    }

    #[inline(always)]
    pub fn num_logs() -> u64 {
        intrinsics::itxn_num_logs()
    }

    #[inline(always)]
    pub fn log(index: u64) -> Bytes {
        intrinsics::itxna_logs(index)
    }

    #[inline(always)]
    pub fn num_approval_program_pages() -> u64 {
        intrinsics::itxn_num_approval_program_pages()
    }

    #[inline(always)]
    pub fn num_clear_state_program_pages() -> u64 {
        intrinsics::itxn_num_clear_state_program_pages()
    }

    #[inline(always)]
    pub fn approval_program_page(index: u64) -> Bytes {
        intrinsics::itxna_approval_program_pages(index)
    }

    #[inline(always)]
    pub fn clear_state_program_page(index: u64) -> Bytes {
        intrinsics::itxna_clear_state_program_pages(index)
    }

    #[inline(always)]
    pub fn group_tx_id(group_idx: u64) -> Bytes {
        intrinsics::gitxn_tx_id(group_idx)
    }

    #[inline(always)]
    pub fn group_amount(group_idx: u64) -> u64 {
        intrinsics::gitxn_amount(group_idx)
    }

    #[inline(always)]
    pub fn group_note(group_idx: u64) -> Bytes {
        intrinsics::gitxn_note(group_idx)
    }

    #[inline(always)]
    pub fn group_created_application_id(group_idx: u64) -> AppId {
        intrinsics::gitxn_created_application_id(group_idx)
    }

    #[inline(always)]
    pub fn group_created_asset_id(group_idx: u64) -> AssetId {
        intrinsics::gitxn_created_asset_id(group_idx)
    }

    #[inline(always)]
    pub fn group_last_log(group_idx: u64) -> Bytes {
        intrinsics::gitxn_last_log(group_idx)
    }

    #[inline(always)]
    pub fn group_log(group_idx: u64, log_idx: u64) -> Bytes {
        intrinsics::gitxna_logs(group_idx, log_idx)
    }

    #[inline(always)]
    pub fn created_application_id() -> AppId {
        intrinsics::itxn_created_application_id()
    }

    #[inline(always)]
    pub fn created_asset_id() -> AssetId {
        intrinsics::itxn_created_asset_id()
    }

    #[inline(always)]
    pub fn last_log() -> Bytes {
        intrinsics::itxn_last_log()
    }

    #[inline(always)]
    pub fn num_app_args() -> u64 {
        intrinsics::itxn_num_app_args()
    }

    #[inline(always)]
    pub fn app_arg(index: u64) -> Bytes {
        intrinsics::itxna_application_args(index)
    }

    #[inline(always)]
    pub fn group_num_app_args(group_idx: u64) -> u64 {
        intrinsics::gitxn_num_app_args(group_idx)
    }

    #[inline(always)]
    pub fn group_app_arg(group_idx: u64, arg_idx: u64) -> Bytes {
        intrinsics::gitxna_application_args(group_idx, arg_idx)
    }
}

/// Scratch-space direct slot access (`store` / `load` / `stores` / `loads`).
pub mod scratch {
    use crate::intrinsics;
    use crate::types::Bytes;

    #[inline(always)]
    pub fn store_u64(slot: u64, val: u64) {
        intrinsics::scratch_store_u64(slot, val);
    }

    #[inline(always)]
    pub fn store_bytes(slot: u64, val: Bytes) {
        intrinsics::scratch_store_bytes(slot, val);
    }

    #[inline(always)]
    pub fn load_u64(slot: u64) -> u64 {
        intrinsics::scratch_load_u64(slot)
    }

    #[inline(always)]
    pub fn load_bytes(slot: u64) -> Bytes {
        intrinsics::scratch_load_bytes(slot)
    }
}

/// Typed group transaction handles for ARC-4 transaction parameters (`pay`, `keyreg`,
/// `acfg`, `axfer`, `afrz`, `appl`, `txn`).
pub mod gtxn {
    use crate::intrinsics;
    use crate::types::{Address, AppId, AssetId, Bytes, TxnType};

    /// Common transaction fields shared by all 6 concrete group transaction types and `Transaction`.
    pub trait TransactionBase: Copy {
        fn index(self) -> u64;

        #[inline(always)]
        fn txn_id(self) -> Bytes {
            intrinsics::gtxn_tx_id(self.index())
        }

        #[inline(always)]
        fn sender(self) -> Address {
            intrinsics::gtxn_sender(self.index())
        }

        #[inline(always)]
        fn fee(self) -> u64 {
            intrinsics::gtxn_fee(self.index())
        }

        #[inline(always)]
        fn type_enum(self) -> u64 {
            intrinsics::gtxn_type_enum(self.index())
        }

        #[inline(always)]
        fn type_bytes(self) -> Bytes {
            intrinsics::gtxn_type(self.index())
        }

        #[inline(always)]
        fn note(self) -> Bytes {
            intrinsics::gtxn_note(self.index())
        }

        #[inline(always)]
        fn group_index(self) -> u64 {
            intrinsics::gtxn_group_index(self.index())
        }

        #[inline(always)]
        fn first_valid(self) -> u64 {
            intrinsics::gtxn_first_valid(self.index())
        }

        #[inline(always)]
        fn first_valid_time(self) -> u64 {
            intrinsics::gtxn_first_valid_time(self.index())
        }

        #[inline(always)]
        fn last_valid(self) -> u64 {
            intrinsics::gtxn_last_valid(self.index())
        }

        #[inline(always)]
        fn lease(self) -> Bytes {
            intrinsics::gtxn_lease(self.index())
        }

        #[inline(always)]
        fn rekey_to(self) -> Address {
            intrinsics::gtxn_rekey_to(self.index())
        }
    }

    /// Untyped group transaction handle (`txn`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct Transaction(pub u64);

    impl TransactionBase for Transaction {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl Transaction {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            Self(idx)
        }

        #[inline(always)]
        pub fn txn_id(self) -> Bytes {
            intrinsics::gtxn_tx_id(self.0)
        }

        #[inline(always)]
        pub fn sender(self) -> Address {
            intrinsics::gtxn_sender(self.0)
        }

        #[inline(always)]
        pub fn fee(self) -> u64 {
            intrinsics::gtxn_fee(self.0)
        }

        #[inline(always)]
        pub fn type_enum(self) -> u64 {
            intrinsics::gtxn_type_enum(self.0)
        }

        #[inline(always)]
        pub fn type_bytes(self) -> Bytes {
            intrinsics::gtxn_type(self.0)
        }

        #[inline(always)]
        pub fn note(self) -> Bytes {
            intrinsics::gtxn_note(self.0)
        }

        #[inline(always)]
        pub fn group_index(self) -> u64 {
            intrinsics::gtxn_group_index(self.0)
        }

        #[inline(always)]
        pub fn first_valid(self) -> u64 {
            intrinsics::gtxn_first_valid(self.0)
        }

        #[inline(always)]
        pub fn first_valid_time(self) -> u64 {
            intrinsics::gtxn_first_valid_time(self.0)
        }

        #[inline(always)]
        pub fn last_valid(self) -> u64 {
            intrinsics::gtxn_last_valid(self.0)
        }

        #[inline(always)]
        pub fn lease(self) -> Bytes {
            intrinsics::gtxn_lease(self.0)
        }

        #[inline(always)]
        pub fn rekey_to(self) -> Address {
            intrinsics::gtxn_rekey_to(self.0)
        }

        #[inline(always)]
        pub fn amount(self) -> u64 {
            intrinsics::gtxn_amount(self.0)
        }

        #[inline(always)]
        pub fn receiver(self) -> Address {
            intrinsics::gtxn_receiver(self.0)
        }

        #[inline(always)]
        pub fn close_remainder_to(self) -> Address {
            intrinsics::gtxn_close_remainder_to(self.0)
        }

        #[inline(always)]
        pub fn vote_pk(self) -> Bytes {
            intrinsics::gtxn_vote_pk(self.0)
        }

        #[inline(always)]
        pub fn vote_key(self) -> Bytes {
            self.vote_pk()
        }

        #[inline(always)]
        pub fn selection_pk(self) -> Bytes {
            intrinsics::gtxn_selection_pk(self.0)
        }

        #[inline(always)]
        pub fn selection_key(self) -> Bytes {
            self.selection_pk()
        }

        #[inline(always)]
        pub fn vote_first(self) -> u64 {
            intrinsics::gtxn_vote_first(self.0)
        }

        #[inline(always)]
        pub fn vote_last(self) -> u64 {
            intrinsics::gtxn_vote_last(self.0)
        }

        #[inline(always)]
        pub fn vote_key_dilution(self) -> u64 {
            intrinsics::gtxn_vote_key_dilution(self.0)
        }

        #[inline(always)]
        pub fn nonparticipation(self) -> bool {
            intrinsics::gtxn_nonparticipation(self.0)
        }

        #[inline(always)]
        pub fn non_participation(self) -> bool {
            self.nonparticipation()
        }

        #[inline(always)]
        pub fn state_proof_pk(self) -> Bytes {
            intrinsics::gtxn_state_proof_pk(self.0)
        }

        #[inline(always)]
        pub fn state_proof_key(self) -> Bytes {
            self.state_proof_pk()
        }

        #[inline(always)]
        pub fn config_asset(self) -> AssetId {
            intrinsics::gtxn_config_asset(self.0)
        }

        #[inline(always)]
        pub fn config_asset_total(self) -> u64 {
            intrinsics::gtxn_config_asset_total(self.0)
        }

        #[inline(always)]
        pub fn total(self) -> u64 {
            self.config_asset_total()
        }

        #[inline(always)]
        pub fn config_asset_decimals(self) -> u64 {
            intrinsics::gtxn_config_asset_decimals(self.0)
        }

        #[inline(always)]
        pub fn decimals(self) -> u64 {
            self.config_asset_decimals()
        }

        #[inline(always)]
        pub fn config_asset_default_frozen(self) -> bool {
            intrinsics::gtxn_config_asset_default_frozen(self.0)
        }

        #[inline(always)]
        pub fn default_frozen(self) -> bool {
            self.config_asset_default_frozen()
        }

        #[inline(always)]
        pub fn config_asset_unit_name(self) -> Bytes {
            intrinsics::gtxn_config_asset_unit_name(self.0)
        }

        #[inline(always)]
        pub fn unit_name(self) -> Bytes {
            self.config_asset_unit_name()
        }

        #[inline(always)]
        pub fn config_asset_name(self) -> Bytes {
            intrinsics::gtxn_config_asset_name(self.0)
        }

        #[inline(always)]
        pub fn asset_name(self) -> Bytes {
            self.config_asset_name()
        }

        #[inline(always)]
        pub fn config_asset_url(self) -> Bytes {
            intrinsics::gtxn_config_asset_url(self.0)
        }

        #[inline(always)]
        pub fn url(self) -> Bytes {
            self.config_asset_url()
        }

        #[inline(always)]
        pub fn config_asset_metadata_hash(self) -> Bytes {
            intrinsics::gtxn_config_asset_metadata_hash(self.0)
        }

        #[inline(always)]
        pub fn metadata_hash(self) -> Bytes {
            self.config_asset_metadata_hash()
        }

        #[inline(always)]
        pub fn config_asset_manager(self) -> Address {
            intrinsics::gtxn_config_asset_manager(self.0)
        }

        #[inline(always)]
        pub fn manager(self) -> Address {
            self.config_asset_manager()
        }

        #[inline(always)]
        pub fn config_asset_reserve(self) -> Address {
            intrinsics::gtxn_config_asset_reserve(self.0)
        }

        #[inline(always)]
        pub fn reserve(self) -> Address {
            self.config_asset_reserve()
        }

        #[inline(always)]
        pub fn config_asset_freeze(self) -> Address {
            intrinsics::gtxn_config_asset_freeze(self.0)
        }

        #[inline(always)]
        pub fn freeze(self) -> Address {
            self.config_asset_freeze()
        }

        #[inline(always)]
        pub fn config_asset_clawback(self) -> Address {
            intrinsics::gtxn_config_asset_clawback(self.0)
        }

        #[inline(always)]
        pub fn clawback(self) -> Address {
            self.config_asset_clawback()
        }

        #[inline(always)]
        pub fn xfer_asset(self) -> AssetId {
            intrinsics::gtxn_xfer_asset(self.0)
        }

        #[inline(always)]
        pub fn asset_amount(self) -> u64 {
            intrinsics::gtxn_asset_amount(self.0)
        }

        #[inline(always)]
        pub fn asset_sender(self) -> Address {
            intrinsics::gtxn_asset_sender(self.0)
        }

        #[inline(always)]
        pub fn asset_receiver(self) -> Address {
            intrinsics::gtxn_asset_receiver(self.0)
        }

        #[inline(always)]
        pub fn asset_close_to(self) -> Address {
            intrinsics::gtxn_asset_close_to(self.0)
        }

        #[inline(always)]
        pub fn freeze_asset(self) -> AssetId {
            intrinsics::gtxn_freeze_asset(self.0)
        }

        #[inline(always)]
        pub fn freeze_asset_account(self) -> Address {
            intrinsics::gtxn_freeze_asset_account(self.0)
        }

        #[inline(always)]
        pub fn freeze_account(self) -> Address {
            self.freeze_asset_account()
        }

        #[inline(always)]
        pub fn freeze_asset_frozen(self) -> bool {
            intrinsics::gtxn_freeze_asset_frozen(self.0)
        }

        #[inline(always)]
        pub fn frozen(self) -> bool {
            self.freeze_asset_frozen()
        }

        #[inline(always)]
        pub fn application_id(self) -> AppId {
            intrinsics::gtxn_application_id(self.0)
        }

        #[inline(always)]
        pub fn app_id(self) -> AppId {
            self.application_id()
        }

        #[inline(always)]
        pub fn on_completion(self) -> u64 {
            intrinsics::gtxn_on_completion(self.0)
        }

        #[inline(always)]
        pub fn num_app_args(self) -> u64 {
            intrinsics::gtxn_num_app_args(self.0)
        }

        #[inline(always)]
        pub fn num_accounts(self) -> u64 {
            intrinsics::gtxn_num_accounts(self.0)
        }

        #[inline(always)]
        pub fn approval_program(self) -> Bytes {
            intrinsics::gtxn_approval_program(self.0)
        }

        #[inline(always)]
        pub fn clear_state_program(self) -> Bytes {
            intrinsics::gtxn_clear_state_program(self.0)
        }

        #[inline(always)]
        pub fn num_assets(self) -> u64 {
            intrinsics::gtxn_num_assets(self.0)
        }

        #[inline(always)]
        pub fn num_applications(self) -> u64 {
            intrinsics::gtxn_num_applications(self.0)
        }

        #[inline(always)]
        pub fn num_apps(self) -> u64 {
            self.num_applications()
        }

        #[inline(always)]
        pub fn global_num_uint(self) -> u64 {
            intrinsics::gtxn_global_num_uint(self.0)
        }

        #[inline(always)]
        pub fn global_num_byte_slice(self) -> u64 {
            intrinsics::gtxn_global_num_byte_slice(self.0)
        }

        #[inline(always)]
        pub fn global_num_bytes(self) -> u64 {
            self.global_num_byte_slice()
        }

        #[inline(always)]
        pub fn local_num_uint(self) -> u64 {
            intrinsics::gtxn_local_num_uint(self.0)
        }

        #[inline(always)]
        pub fn local_num_byte_slice(self) -> u64 {
            intrinsics::gtxn_local_num_byte_slice(self.0)
        }

        #[inline(always)]
        pub fn local_num_bytes(self) -> u64 {
            self.local_num_byte_slice()
        }

        #[inline(always)]
        pub fn extra_program_pages(self) -> u64 {
            intrinsics::gtxn_extra_program_pages(self.0)
        }

        #[inline(always)]
        pub fn last_log(self) -> Bytes {
            intrinsics::gtxn_last_log(self.0)
        }

        #[inline(always)]
        pub fn num_logs(self) -> u64 {
            intrinsics::gtxn_num_logs(self.0)
        }

        #[inline(always)]
        pub fn created_asset_id(self) -> AssetId {
            intrinsics::gtxn_created_asset_id(self.0)
        }

        #[inline(always)]
        pub fn created_asset(self) -> AssetId {
            self.created_asset_id()
        }

        #[inline(always)]
        pub fn created_application_id(self) -> AppId {
            intrinsics::gtxn_created_application_id(self.0)
        }

        #[inline(always)]
        pub fn created_app(self) -> AppId {
            self.created_application_id()
        }

        #[inline(always)]
        pub fn num_approval_program_pages(self) -> u64 {
            intrinsics::gtxn_num_approval_program_pages(self.0)
        }

        #[inline(always)]
        pub fn num_clear_state_program_pages(self) -> u64 {
            intrinsics::gtxn_num_clear_state_program_pages(self.0)
        }

        #[inline(always)]
        pub fn reject_version(self) -> u64 {
            intrinsics::gtxn_reject_version(self.0)
        }

        #[inline(always)]
        pub fn app_args(self, idx: u64) -> Bytes {
            intrinsics::gtxna_application_args(self.0, idx)
        }

        #[inline(always)]
        pub fn application_args(self, idx: u64) -> Bytes {
            self.app_args(idx)
        }

        #[inline(always)]
        pub fn accounts(self, idx: u64) -> Address {
            intrinsics::gtxna_accounts(self.0, idx)
        }

        #[inline(always)]
        pub fn assets(self, idx: u64) -> AssetId {
            intrinsics::gtxna_assets(self.0, idx)
        }

        #[inline(always)]
        pub fn apps(self, idx: u64) -> AppId {
            intrinsics::gtxna_applications(self.0, idx)
        }

        #[inline(always)]
        pub fn applications(self, idx: u64) -> AppId {
            self.apps(idx)
        }

        #[inline(always)]
        pub fn logs(self, idx: u64) -> Bytes {
            intrinsics::gtxna_logs(self.0, idx)
        }

        #[inline(always)]
        pub fn approval_program_pages(self, idx: u64) -> Bytes {
            intrinsics::gtxna_approval_program_pages(self.0, idx)
        }

        #[inline(always)]
        pub fn clear_state_program_pages(self, idx: u64) -> Bytes {
            intrinsics::gtxna_clear_state_program_pages(self.0, idx)
        }
    }

    /// Payment group transaction reference (`pay`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct PaymentTxn(pub u64);

    pub type PaymentTransaction = PaymentTxn;

    impl TransactionBase for PaymentTxn {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl PaymentTxn {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            intrinsics::assert(intrinsics::gtxn_type_enum(idx) == TxnType::Payment as u64);
            Self(idx)
        }

        #[inline(always)]
        pub fn group_index(self) -> u64 {
            self.0
        }

        #[inline(always)]
        pub fn sender(self) -> Address {
            intrinsics::gtxn_sender(self.0)
        }

        #[inline(always)]
        pub fn receiver(self) -> Address {
            intrinsics::gtxn_receiver(self.0)
        }

        #[inline(always)]
        pub fn amount(self) -> u64 {
            intrinsics::gtxn_amount(self.0)
        }

        #[inline(always)]
        pub fn close_remainder_to(self) -> Address {
            intrinsics::gtxn_close_remainder_to(self.0)
        }
    }

    /// KeyRegistration group transaction reference (`keyreg`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct KeyRegTxn(pub u64);

    pub type KeyRegistrationTransaction = KeyRegTxn;

    impl TransactionBase for KeyRegTxn {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl KeyRegTxn {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            intrinsics::assert(intrinsics::gtxn_type_enum(idx) == TxnType::KeyRegistration as u64);
            Self(idx)
        }

        #[inline(always)]
        pub fn vote_key(self) -> Bytes {
            intrinsics::gtxn_vote_pk(self.0)
        }

        #[inline(always)]
        pub fn selection_key(self) -> Bytes {
            intrinsics::gtxn_selection_pk(self.0)
        }

        #[inline(always)]
        pub fn vote_key_dilution(self) -> u64 {
            intrinsics::gtxn_vote_key_dilution(self.0)
        }

        #[inline(always)]
        pub fn vote_first(self) -> u64 {
            intrinsics::gtxn_vote_first(self.0)
        }

        #[inline(always)]
        pub fn vote_last(self) -> u64 {
            intrinsics::gtxn_vote_last(self.0)
        }

        #[inline(always)]
        pub fn non_participation(self) -> bool {
            intrinsics::gtxn_nonparticipation(self.0)
        }

        #[inline(always)]
        pub fn state_proof_key(self) -> Bytes {
            intrinsics::gtxn_state_proof_pk(self.0)
        }

        #[inline(always)]
        pub fn vote_pk(self) -> Bytes {
            self.vote_key()
        }

        #[inline(always)]
        pub fn selection_pk(self) -> Bytes {
            self.selection_key()
        }

        #[inline(always)]
        pub fn nonparticipation(self) -> bool {
            self.non_participation()
        }

        #[inline(always)]
        pub fn state_proof_pk(self) -> Bytes {
            self.state_proof_key()
        }
    }

    /// AssetConfig group transaction reference (`acfg`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct AssetConfigTxn(pub u64);

    pub type AssetConfigTransaction = AssetConfigTxn;

    impl TransactionBase for AssetConfigTxn {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl AssetConfigTxn {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            intrinsics::assert(intrinsics::gtxn_type_enum(idx) == TxnType::AssetConfig as u64);
            Self(idx)
        }

        #[inline(always)]
        pub fn config_asset(self) -> AssetId {
            intrinsics::gtxn_config_asset(self.0)
        }

        #[inline(always)]
        pub fn created_asset(self) -> AssetId {
            intrinsics::gtxn_created_asset_id(self.0)
        }

        #[inline(always)]
        pub fn created_asset_id(self) -> AssetId {
            self.created_asset()
        }

        #[inline(always)]
        pub fn total(self) -> u64 {
            intrinsics::gtxn_config_asset_total(self.0)
        }

        #[inline(always)]
        pub fn config_asset_total(self) -> u64 {
            self.total()
        }

        #[inline(always)]
        pub fn decimals(self) -> u64 {
            intrinsics::gtxn_config_asset_decimals(self.0)
        }

        #[inline(always)]
        pub fn config_asset_decimals(self) -> u64 {
            self.decimals()
        }

        #[inline(always)]
        pub fn default_frozen(self) -> bool {
            intrinsics::gtxn_config_asset_default_frozen(self.0)
        }

        #[inline(always)]
        pub fn config_asset_default_frozen(self) -> bool {
            self.default_frozen()
        }

        #[inline(always)]
        pub fn unit_name(self) -> Bytes {
            intrinsics::gtxn_config_asset_unit_name(self.0)
        }

        #[inline(always)]
        pub fn config_asset_unit_name(self) -> Bytes {
            self.unit_name()
        }

        #[inline(always)]
        pub fn asset_name(self) -> Bytes {
            intrinsics::gtxn_config_asset_name(self.0)
        }

        #[inline(always)]
        pub fn config_asset_name(self) -> Bytes {
            self.asset_name()
        }

        #[inline(always)]
        pub fn url(self) -> Bytes {
            intrinsics::gtxn_config_asset_url(self.0)
        }

        #[inline(always)]
        pub fn config_asset_url(self) -> Bytes {
            self.url()
        }

        #[inline(always)]
        pub fn metadata_hash(self) -> Bytes {
            intrinsics::gtxn_config_asset_metadata_hash(self.0)
        }

        #[inline(always)]
        pub fn config_asset_metadata_hash(self) -> Bytes {
            self.metadata_hash()
        }

        #[inline(always)]
        pub fn manager(self) -> Address {
            intrinsics::gtxn_config_asset_manager(self.0)
        }

        #[inline(always)]
        pub fn config_asset_manager(self) -> Address {
            self.manager()
        }

        #[inline(always)]
        pub fn reserve(self) -> Address {
            intrinsics::gtxn_config_asset_reserve(self.0)
        }

        #[inline(always)]
        pub fn config_asset_reserve(self) -> Address {
            self.reserve()
        }

        #[inline(always)]
        pub fn freeze(self) -> Address {
            intrinsics::gtxn_config_asset_freeze(self.0)
        }

        #[inline(always)]
        pub fn config_asset_freeze(self) -> Address {
            self.freeze()
        }

        #[inline(always)]
        pub fn clawback(self) -> Address {
            intrinsics::gtxn_config_asset_clawback(self.0)
        }

        #[inline(always)]
        pub fn config_asset_clawback(self) -> Address {
            self.clawback()
        }
    }

    /// AssetTransfer group transaction reference (`axfer`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct AssetTransferTxn(pub u64);

    pub type AssetTransferTransaction = AssetTransferTxn;

    impl TransactionBase for AssetTransferTxn {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl AssetTransferTxn {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            intrinsics::assert(intrinsics::gtxn_type_enum(idx) == TxnType::AssetTransfer as u64);
            Self(idx)
        }

        #[inline(always)]
        pub fn xfer_asset(self) -> AssetId {
            intrinsics::gtxn_xfer_asset(self.0)
        }

        #[inline(always)]
        pub fn asset_amount(self) -> u64 {
            intrinsics::gtxn_asset_amount(self.0)
        }

        #[inline(always)]
        pub fn asset_sender(self) -> Address {
            intrinsics::gtxn_asset_sender(self.0)
        }

        #[inline(always)]
        pub fn asset_receiver(self) -> Address {
            intrinsics::gtxn_asset_receiver(self.0)
        }

        #[inline(always)]
        pub fn asset_close_to(self) -> Address {
            intrinsics::gtxn_asset_close_to(self.0)
        }
    }

    /// AssetFreeze group transaction reference (`afrz`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct AssetFreezeTxn(pub u64);

    pub type AssetFreezeTransaction = AssetFreezeTxn;

    impl TransactionBase for AssetFreezeTxn {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl AssetFreezeTxn {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            intrinsics::assert(intrinsics::gtxn_type_enum(idx) == TxnType::AssetFreeze as u64);
            Self(idx)
        }

        #[inline(always)]
        pub fn freeze_asset(self) -> AssetId {
            intrinsics::gtxn_freeze_asset(self.0)
        }

        #[inline(always)]
        pub fn freeze_account(self) -> Address {
            intrinsics::gtxn_freeze_asset_account(self.0)
        }

        #[inline(always)]
        pub fn frozen(self) -> bool {
            intrinsics::gtxn_freeze_asset_frozen(self.0)
        }

        #[inline(always)]
        pub fn freeze_asset_account(self) -> Address {
            self.freeze_account()
        }

        #[inline(always)]
        pub fn freeze_asset_frozen(self) -> bool {
            self.frozen()
        }
    }

    /// ApplicationCall group transaction reference (`appl`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct AppCallTxn(pub u64);

    pub type ApplicationCallTransaction = AppCallTxn;

    impl TransactionBase for AppCallTxn {
        #[inline(always)]
        fn index(self) -> u64 {
            self.0
        }
    }

    impl AppCallTxn {
        #[inline(always)]
        pub fn from_group_index(idx: u64) -> Self {
            intrinsics::assert(intrinsics::gtxn_type_enum(idx) == TxnType::ApplicationCall as u64);
            Self(idx)
        }

        #[inline(always)]
        pub fn group_index(self) -> u64 {
            self.0
        }

        #[inline(always)]
        pub fn sender(self) -> Address {
            intrinsics::gtxn_sender(self.0)
        }

        #[inline(always)]
        pub fn app_id(self) -> AppId {
            intrinsics::gtxn_application_id(self.0)
        }

        #[inline(always)]
        pub fn application_id(self) -> AppId {
            self.app_id()
        }

        #[inline(always)]
        pub fn created_app(self) -> AppId {
            intrinsics::gtxn_created_application_id(self.0)
        }

        #[inline(always)]
        pub fn created_application_id(self) -> AppId {
            self.created_app()
        }

        #[inline(always)]
        pub fn on_completion(self) -> u64 {
            intrinsics::gtxn_on_completion(self.0)
        }

        #[inline(always)]
        pub fn num_app_args(self) -> u64 {
            intrinsics::gtxn_num_app_args(self.0)
        }

        #[inline(always)]
        pub fn num_accounts(self) -> u64 {
            intrinsics::gtxn_num_accounts(self.0)
        }

        #[inline(always)]
        pub fn approval_program(self) -> Bytes {
            intrinsics::gtxn_approval_program(self.0)
        }

        #[inline(always)]
        pub fn clear_state_program(self) -> Bytes {
            intrinsics::gtxn_clear_state_program(self.0)
        }

        #[inline(always)]
        pub fn num_assets(self) -> u64 {
            intrinsics::gtxn_num_assets(self.0)
        }

        #[inline(always)]
        pub fn num_apps(self) -> u64 {
            intrinsics::gtxn_num_applications(self.0)
        }

        #[inline(always)]
        pub fn num_applications(self) -> u64 {
            self.num_apps()
        }

        #[inline(always)]
        pub fn global_num_uint(self) -> u64 {
            intrinsics::gtxn_global_num_uint(self.0)
        }

        #[inline(always)]
        pub fn global_num_bytes(self) -> u64 {
            intrinsics::gtxn_global_num_byte_slice(self.0)
        }

        #[inline(always)]
        pub fn global_num_byte_slice(self) -> u64 {
            self.global_num_bytes()
        }

        #[inline(always)]
        pub fn local_num_uint(self) -> u64 {
            intrinsics::gtxn_local_num_uint(self.0)
        }

        #[inline(always)]
        pub fn local_num_bytes(self) -> u64 {
            intrinsics::gtxn_local_num_byte_slice(self.0)
        }

        #[inline(always)]
        pub fn local_num_byte_slice(self) -> u64 {
            self.local_num_bytes()
        }

        #[inline(always)]
        pub fn extra_program_pages(self) -> u64 {
            intrinsics::gtxn_extra_program_pages(self.0)
        }

        #[inline(always)]
        pub fn last_log(self) -> Bytes {
            intrinsics::gtxn_last_log(self.0)
        }

        #[inline(always)]
        pub fn num_logs(self) -> u64 {
            intrinsics::gtxn_num_logs(self.0)
        }

        #[inline(always)]
        pub fn num_approval_program_pages(self) -> u64 {
            intrinsics::gtxn_num_approval_program_pages(self.0)
        }

        #[inline(always)]
        pub fn num_clear_state_program_pages(self) -> u64 {
            intrinsics::gtxn_num_clear_state_program_pages(self.0)
        }

        #[inline(always)]
        pub fn reject_version(self) -> u64 {
            intrinsics::gtxn_reject_version(self.0)
        }

        #[inline(always)]
        pub fn app_args(self, idx: u64) -> Bytes {
            intrinsics::gtxna_application_args(self.0, idx)
        }

        #[inline(always)]
        pub fn application_args(self, idx: u64) -> Bytes {
            self.app_args(idx)
        }

        #[inline(always)]
        pub fn accounts(self, idx: u64) -> Address {
            intrinsics::gtxna_accounts(self.0, idx)
        }

        #[inline(always)]
        pub fn assets(self, idx: u64) -> AssetId {
            intrinsics::gtxna_assets(self.0, idx)
        }

        #[inline(always)]
        pub fn apps(self, idx: u64) -> AppId {
            intrinsics::gtxna_applications(self.0, idx)
        }

        #[inline(always)]
        pub fn logs(self, idx: u64) -> Bytes {
            intrinsics::gtxna_logs(self.0, idx)
        }

        #[inline(always)]
        pub fn approval_program_pages(self, idx: u64) -> Bytes {
            intrinsics::gtxna_approval_program_pages(self.0, idx)
        }

        #[inline(always)]
        pub fn clear_state_program_pages(self, idx: u64) -> Bytes {
            intrinsics::gtxna_clear_state_program_pages(self.0, idx)
        }
    }
}

/// Cryptographic and account query helpers (AVM v1–v13).
pub mod crypto {
    use crate::intrinsics;
    use crate::types::{Address, Bytes};

    /// Conversion helper allowing Ed25519 verification to accept either `Address` or `Bytes`.
    pub trait IntoKeyBytes {
        fn into_key_bytes(self) -> Bytes;
    }

    impl IntoKeyBytes for Bytes {
        #[inline(always)]
        fn into_key_bytes(self) -> Bytes {
            self
        }
    }

    impl IntoKeyBytes for Address {
        #[inline(always)]
        fn into_key_bytes(self) -> Bytes {
            self.as_bytes()
        }
    }

    #[inline(always)]
    pub fn sha256(data: Bytes) -> Bytes {
        intrinsics::sha256(data)
    }

    #[inline(always)]
    pub fn sha512_256(data: Bytes) -> Bytes {
        intrinsics::sha512_256(data)
    }

    #[inline(always)]
    pub fn sha3_256(data: Bytes) -> Bytes {
        intrinsics::sha3_256(data)
    }

    #[inline(always)]
    pub fn keccak256(data: Bytes) -> Bytes {
        intrinsics::keccak256(data)
    }

    #[inline(always)]
    pub fn sha512(data: Bytes) -> Bytes {
        intrinsics::sha512(data)
    }

    #[inline(always)]
    pub fn ed25519_verify<K: IntoKeyBytes>(data: Bytes, sig: Bytes, pk: K) -> bool {
        intrinsics::ed25519_verify(data, sig, pk.into_key_bytes())
    }

    #[inline(always)]
    pub fn ed25519_verify_bare<K: IntoKeyBytes>(data: Bytes, sig: Bytes, pk: K) -> bool {
        intrinsics::ed25519_verify_bare_bytes(data, sig, pk.into_key_bytes())
    }

    #[inline(always)]
    pub fn ecdsa_verify_secp256k1(
        data: Bytes,
        sig_r: Bytes,
        sig_s: Bytes,
        pk_x: Bytes,
        pk_y: Bytes,
    ) -> bool {
        intrinsics::ecdsa_verify_secp256k1(data, sig_r, sig_s, pk_x, pk_y)
    }

    #[inline(always)]
    pub fn ecdsa_verify_secp256r1(
        data: Bytes,
        sig_r: Bytes,
        sig_s: Bytes,
        pk_x: Bytes,
        pk_y: Bytes,
    ) -> bool {
        intrinsics::ecdsa_verify_secp256r1(data, sig_r, sig_s, pk_x, pk_y)
    }

    #[inline(always)]
    pub fn ecdsa_pk_decompress_secp256k1(pk: Bytes) -> (Bytes, Bytes) {
        intrinsics::ecdsa_pk_decompress_secp256k1(pk)
    }

    #[inline(always)]
    pub fn ecdsa_pk_decompress_secp256r1(pk: Bytes) -> (Bytes, Bytes) {
        intrinsics::ecdsa_pk_decompress_secp256r1(pk)
    }

    #[inline(always)]
    pub fn ecdsa_pk_recover_secp256k1(
        digest: Bytes,
        recovery_id: u64,
        sig_r: Bytes,
        sig_s: Bytes,
    ) -> (Bytes, Bytes) {
        intrinsics::ecdsa_pk_recover_secp256k1(digest, recovery_id, sig_r, sig_s)
    }

    #[inline(always)]
    pub fn vrf_verify_algorand(msg: Bytes, proof: Bytes, pk: Bytes) -> (Bytes, bool) {
        intrinsics::vrf_verify_algorand(msg, proof, pk)
    }

    #[inline(always)]
    pub fn ec_add_bn254g1(a: Bytes, b: Bytes) -> Bytes {
        intrinsics::ec_add_bn254g1(a, b)
    }

    #[inline(always)]
    pub fn ec_add_bn254g2(a: Bytes, b: Bytes) -> Bytes {
        intrinsics::ec_add_bn254g2(a, b)
    }

    #[inline(always)]
    pub fn ec_add_bls12_381g1(a: Bytes, b: Bytes) -> Bytes {
        intrinsics::ec_add_bls12_381g1(a, b)
    }

    #[inline(always)]
    pub fn ec_add_bls12_381g2(a: Bytes, b: Bytes) -> Bytes {
        intrinsics::ec_add_bls12_381g2(a, b)
    }

    #[inline(always)]
    pub fn ec_scalar_mul_bn254g1(p: Bytes, s: Bytes) -> Bytes {
        intrinsics::ec_scalar_mul_bn254g1(p, s)
    }

    #[inline(always)]
    pub fn ec_scalar_mul_bn254g2(p: Bytes, s: Bytes) -> Bytes {
        intrinsics::ec_scalar_mul_bn254g2(p, s)
    }

    #[inline(always)]
    pub fn ec_scalar_mul_bls12_381g1(p: Bytes, s: Bytes) -> Bytes {
        intrinsics::ec_scalar_mul_bls12_381g1(p, s)
    }

    #[inline(always)]
    pub fn ec_scalar_mul_bls12_381g2(p: Bytes, s: Bytes) -> Bytes {
        intrinsics::ec_scalar_mul_bls12_381g2(p, s)
    }

    #[inline(always)]
    pub fn ec_pairing_check_bn254g1(g1s: Bytes, g2s: Bytes) -> bool {
        intrinsics::ec_pairing_check_bn254g1(g1s, g2s)
    }

    #[inline(always)]
    pub fn ec_pairing_check_bls12_381g1(g1s: Bytes, g2s: Bytes) -> bool {
        intrinsics::ec_pairing_check_bls12_381g1(g1s, g2s)
    }

    #[inline(always)]
    pub fn ec_multi_scalar_mul_bn254g1(ps: Bytes, ss: Bytes) -> Bytes {
        intrinsics::ec_multi_scalar_mul_bn254g1(ps, ss)
    }

    #[inline(always)]
    pub fn ec_multi_scalar_mul_bn254g2(ps: Bytes, ss: Bytes) -> Bytes {
        intrinsics::ec_multi_scalar_mul_bn254g2(ps, ss)
    }

    #[inline(always)]
    pub fn ec_multi_scalar_mul_bls12_381g1(ps: Bytes, ss: Bytes) -> Bytes {
        intrinsics::ec_multi_scalar_mul_bls12_381g1(ps, ss)
    }

    #[inline(always)]
    pub fn ec_multi_scalar_mul_bls12_381g2(ps: Bytes, ss: Bytes) -> Bytes {
        intrinsics::ec_multi_scalar_mul_bls12_381g2(ps, ss)
    }

    #[inline(always)]
    pub fn ec_subgroup_check_bn254g1(p: Bytes) -> bool {
        intrinsics::ec_subgroup_check_bn254g1(p)
    }

    #[inline(always)]
    pub fn ec_subgroup_check_bn254g2(p: Bytes) -> bool {
        intrinsics::ec_subgroup_check_bn254g2(p)
    }

    #[inline(always)]
    pub fn ec_subgroup_check_bls12_381g1(p: Bytes) -> bool {
        intrinsics::ec_subgroup_check_bls12_381g1(p)
    }

    #[inline(always)]
    pub fn ec_subgroup_check_bls12_381g2(p: Bytes) -> bool {
        intrinsics::ec_subgroup_check_bls12_381g2(p)
    }

    #[inline(always)]
    pub fn ec_map_to_bn254g1(x: Bytes) -> Bytes {
        intrinsics::ec_map_to_bn254g1(x)
    }

    #[inline(always)]
    pub fn ec_map_to_bn254g2(x: Bytes) -> Bytes {
        intrinsics::ec_map_to_bn254g2(x)
    }

    #[inline(always)]
    pub fn ec_map_to_bls12_381g1(x: Bytes) -> Bytes {
        intrinsics::ec_map_to_bls12_381g1(x)
    }

    #[inline(always)]
    pub fn ec_map_to_bls12_381g2(x: Bytes) -> Bytes {
        intrinsics::ec_map_to_bls12_381g2(x)
    }

    #[inline(always)]
    pub fn online_stake() -> u64 {
        intrinsics::online_stake()
    }

    #[inline(always)]
    pub fn mimc_bn254mp110(data: Bytes) -> Bytes {
        intrinsics::mimc_bn254mp110(data)
    }

    #[inline(always)]
    pub fn mimc_bls12_381mp111(data: Bytes) -> Bytes {
        intrinsics::mimc_bls12_381mp111(data)
    }

    #[inline(always)]
    pub fn falcon_verify(msg: Bytes, sig: Bytes, pk: Bytes) -> bool {
        intrinsics::falcon_verify(msg, sig, pk)
    }

    #[inline(always)]
    pub fn poseidon2_bn254t2(data: Bytes) -> Bytes {
        intrinsics::poseidon2_bn254t2(data)
    }

    #[inline(always)]
    pub fn poseidon2_bls12_381t2(data: Bytes) -> Bytes {
        intrinsics::poseidon2_bls12_381t2(data)
    }

    #[inline(always)]
    pub fn balance(account: Address) -> u64 {
        intrinsics::account_balance(account)
    }

    #[inline(always)]
    pub fn min_balance(account: Address) -> u64 {
        intrinsics::account_min_balance(account)
    }

    #[inline(always)]
    pub fn app_opted_in(account: Address, app_id: u64) -> bool {
        intrinsics::app_opted_in(account, app_id)
    }

    #[inline(always)]
    pub fn asset_balance(account: Address, asset: crate::types::AssetId) -> (u64, bool) {
        intrinsics::asset_holding_balance(account, asset)
    }

    #[inline(always)]
    pub fn asset_frozen(account: Address, asset: crate::types::AssetId) -> (bool, bool) {
        intrinsics::asset_holding_frozen(account, asset)
    }
}
