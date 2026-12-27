//! `no_std` Algorand AVM SDK: native types, storage primitives, transaction/global/inner-txn
//! helpers, ARC-4 codec, and compiler intrinsics.
#![no_std]

pub mod arc4;
pub mod intrinsics;
pub mod storage;
pub mod types;

pub use arc4::Arc4Codec;
pub use avm_macros::{approval, bare, clear, contract, intrinsic, method, packed};
pub use storage::{Arc4Vec, AvmVec, BoxMap, BoxVec, GlobalState, LocalState, Packable, StateValue};
pub use types::{Address, AppId, AssetId, AvmString, Bytes, OnCompletion, String, TxnType, UInt512};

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

/// Emits an AVM `log` opcode with `msg`.
#[inline(always)]
pub fn log(msg: Bytes) {
    intrinsics::log(msg)
}

/// Current transaction field accessors (`txn` / `txna` / `txnas` / `gtxns`).
pub mod tx {
    use crate::intrinsics;
    use crate::types::{Address, AssetId, Bytes};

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
    pub fn app_arg(index: u64) -> Bytes {
        intrinsics::txn_app_arg(index)
    }

    #[inline(always)]
    pub fn first_valid() -> u64 {
        intrinsics::txn_first_valid()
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
    pub fn tx_id() -> Bytes {
        intrinsics::txn_tx_id()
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
}

/// Global ledger parameter accessors (`global <field>`).
pub mod global {
    use crate::intrinsics;
    use crate::types::{Address, AppId};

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
}

/// Inner transaction helpers (`itxn_begin` / `itxn_field` / `itxn_submit`).
pub mod itxn {
    use crate::intrinsics;
    use crate::types::{Address, AppId, AssetId, Bytes, TxnType};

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
    pub fn field_application_id(v: AppId) {
        intrinsics::itxn_field_application_id(v);
    }

    #[inline(always)]
    pub fn field_application_args(v: Bytes) {
        intrinsics::itxn_field_application_args(v);
    }

    #[inline(always)]
    pub fn created_application_id() -> AppId {
        intrinsics::itxn_created_application_id()
    }

    #[inline(always)]
    pub fn created_asset_id() -> AssetId {
        intrinsics::itxn_created_asset_id()
    }
}

/// Cryptographic and account query helpers.
pub mod crypto {
    use crate::intrinsics;
    use crate::types::{Address, Bytes};

    #[inline(always)]
    pub fn sha256(data: Bytes) -> Bytes {
        intrinsics::sha256(data)
    }

    #[inline(always)]
    pub fn sha512_256(data: Bytes) -> Bytes {
        intrinsics::sha512_256(data)
    }

    #[inline(always)]
    pub fn keccak256(data: Bytes) -> Bytes {
        intrinsics::keccak256(data)
    }

    #[inline(always)]
    pub fn ed25519_verify_bare(data: Bytes, sig: Bytes, pk: Address) -> bool {
        intrinsics::ed25519_verify_bare(data, sig, pk)
    }

    #[inline(always)]
    pub fn balance(account: Address) -> u64 {
        intrinsics::account_balance(account)
    }

    #[inline(always)]
    pub fn min_balance(account: Address) -> u64 {
        intrinsics::account_min_balance(account)
    }
}
