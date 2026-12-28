//! `no_std` Algorand AVM SDK: native types, storage primitives, transaction/global/inner-txn
//! helpers, ARC-4 codec, and compiler intrinsics.
#![no_std]

pub mod arc4;
pub mod arrays;
pub mod intrinsics;
pub mod storage;
pub mod types;

pub use arc4::{Arc4Codec, DynamicBytes};
pub use arrays::{
    Array, DynamicArray, FixedArray, ImmutableArray, ImmutableFixedArray, ReferenceArray,
    StaticArray,
};
pub use avm_macros::{
    address, address_bytes, approval, arc4_struct, bare, base32, base64, clear, contract, event,
    hex, init, intrinsic, method, packed, selector, ufixed, ufixed_bytes,
};
pub use storage::{
    Arc4Vec, AvmVec, BoxMap, BoxRef, BoxResizeHook, BoxVec, BoxView, GlobalMap, GlobalState,
    LocalAccount, LocalMap, LocalState, Packable, RootHook, RuntimeKey, StateBox, StateValue,
    StorageKey,
};
pub use types::{
    Address, AppId, Arc4UInt128, AssetId, AvmSize, AvmString, Bytes, FixedBytes, OnCompletion,
    String, ToLogBytes, TxnType, UInt512, size_of,
};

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

/// Emits an AVM `log` opcode with any [`ToLogBytes`] value.
#[inline(always)]
pub fn log_val<T: ToLogBytes>(val: T) {
    intrinsics::log(val.to_log_bytes());
}

/// Ensures at least `required_budget` opcode budget remains by submitting minimal inner
/// DeleteApplication op-up transactions (`0x068101` = v6 `int 1; return`) with zero fee.
#[inline(always)]
pub fn ensure_budget(required_budget: u64) {
    let target = required_budget + 10;
    let noop_prog = Bytes::from_slice(&[0x06, 0x81, 0x01]);
    while intrinsics::global_opcode_budget() < target {
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_on_completion(OnCompletion::DeleteApplication as u64);
        intrinsics::itxn_field_approval_program(noop_prog);
        intrinsics::itxn_field_clear_state_program(noop_prog);
        intrinsics::itxn_field_fee(0);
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

/// Low-level AVM math, bitwise, and encoding op wrappers (`exp`, `sqrt`, `bsqrt`, `addw`, `getbit`, `setbit`, `bitlen`, `shl`, `shr`).
pub mod ops {
    use crate::intrinsics;
    use crate::types::{Bytes, UInt512};

    #[inline(always)]
    pub fn exp(base: u64, pow: u64) -> u64 {
        intrinsics::exp(base, pow)
    }

    #[inline(always)]
    pub fn sqrt(v: u64) -> u64 {
        intrinsics::sqrt(v)
    }

    #[inline(always)]
    pub fn bsqrt(v: UInt512) -> UInt512 {
        v.sqrt()
    }

    /// 64-bit widening addition returning `(carry_hi, low)`.
    #[inline(always)]
    pub fn addw(a: u64, b: u64) -> (u64, u64) {
        intrinsics::addw(a, b)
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
    pub fn app_arg(index: u64) -> Bytes {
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

    #[inline(always)]
    pub fn opcode_budget() -> u64 {
        intrinsics::global_opcode_budget()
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

/// Typed group transaction handles for ARC-4 transaction parameters (`pay`, `appl`, etc.).
pub mod gtxn {
    use crate::intrinsics;
    use crate::types::{Address, TxnType};

    /// Payment group transaction reference (`pay`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct PaymentTxn(pub u64);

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
    }

    /// ApplicationCall group transaction reference (`appl`).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(transparent)]
    pub struct AppCallTxn(pub u64);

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
    pub fn sha3_256(data: Bytes) -> Bytes {
        intrinsics::sha3_256(data)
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
