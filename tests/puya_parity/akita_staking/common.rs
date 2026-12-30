//! Shared constants, ARC-4 structs and helper functions for the Akita staking/prize-box/escrow
//! parity ports.

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment, Arc4Codec};
use puya_sdk::gtxn::{AssetTransferTxn, PaymentTransaction, Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Array, AssetId, BigUInt, Box, Bytes, FixedArray, GlobalState, OnCompletion,
    Packable, String as AvmString, TxnType, assert, crypto, global, intrinsics, itxn, ops, selector,
    tx,
};

// ============================================================================
// Shared constants (`staking/constants.ts`, `prize-box/constants.ts`,
// `escrow/constants.ts`, `utils/constants/index.ts`, root `constants.ts`)
// ============================================================================

pub const STAKING_GLOBAL_KEY_HEARTBEAT_MANAGER_ADDRESS: &[u8] = b"heartbeat_manager_address";
pub const STAKING_BOX_PREFIX_STAKES: &[u8] = b"s";
pub const STAKING_BOX_PREFIX_APP_STAKES: &[u8] = b"a";
pub const STAKING_BOX_PREFIX_HEARTBEATS: &[u8] = b"h";
pub const STAKING_BOX_PREFIX_TOTALS: &[u8] = b"t";
pub const STAKING_BOX_PREFIX_SETTINGS: &[u8] = b"e";

pub const STAKES_MBR: u64 = 32_100;
pub const APP_STAKES_MBR: u64 = 34_900;
pub const HEARTBEATS_MBR: u64 = 70_100;
pub const SETTINGS_MBR: u64 = 9_300;
pub const TOTALS_MBR: u64 = 15_700;

pub const ONE_YEAR: u64 = 31_536_000;
pub const MIN_MAX_LOCKUP: u64 = 1_209_600;
pub const MAX_MAX_LOCKUP: u64 = 126_144_000;

pub const PRIZE_BOX_GLOBAL_STATE_KEY_OWNER: &[u8] = b"owner";
pub const PRIZE_BOX_GLOBAL_STATE_KEY_OPTIN_COUNT: &[u8] = b"optin_count";

pub const ESCROW_GLOBAL_STATE_KEYS_CREATOR: &[u8] = b"creator";
pub const NEW_COST_FOR_ARC58: u64 = 150_000;
pub const MIN_PAGES: u64 = 100_000;
pub const ARC58_WALLET_IDS_BY_ACCOUNTS_MBR: u64 = 12_100;
pub const MIN_WALLET_IDS_BY_ACCOUNTS_MBR: u64 = 8_900;

pub const GLOBAL_STATE_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const GLOBAL_STATE_KEY_AKITA_ESCROW: &[u8] = b"akita_escrow";
pub const GLOBAL_STATE_KEY_VERSION: &[u8] = b"version";
pub const GLOBAL_STATE_KEY_CHILD_CONTRACT_VERSION: &[u8] = b"child_contract_version";
pub const GLOBAL_STATE_KEY_FUNDER: &[u8] = b"funder";
pub const BASE_FACTORY_GLOBAL_STATE_KEY_CHILD_CONTRACT_VERSION: &[u8] = b"child_contract_version";
pub const BOX_KEY_BOXED_CONTRACT: &[u8] = b"bc";
pub const AKITA_DAO_GLOBAL_STATE_KEY_WALLET: &[u8] = b"wallet";
pub const AKITA_DAO_GLOBAL_STATE_KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const AKITA_DAO_GLOBAL_STATE_KEY_AKITA_ASSETS: &[u8] = b"akita_assets";

pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const MAX_PROGRAM_PAGES: u64 = 400_000;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const FACTORY_GLOBAL_STATE_MAX_BYTES: u64 = 56;
pub const FACTORY_GLOBAL_STATE_MAX_UINTS: u64 = 8;

pub const BOX_COST_PER_BOX: u64 = 2_500;
pub const BOX_COST_PER_BYTE: u64 = 400;
pub const PAYER_BOX_PREFIX: &[u8] = b"$";
pub const PAYER_RECORD_MBR: u64 = 28_500;

pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4_096;

// ============================================================================
// Staking enums / constants
// ============================================================================

pub const STAKING_TYPE_HEARTBEAT: u8 = 10;
pub const STAKING_TYPE_SOFT: u8 = 20;
pub const STAKING_TYPE_HARD: u8 = 30;
pub const STAKING_TYPE_LOCK: u8 = 40;

// ============================================================================
// ARC-4 structs
// ============================================================================

/// `StakeInfo` contains a keyword field (`type`), so its codec is written by hand while keeping
/// the `__puya_arc4_struct` marker expected by rustc_codegen_puya's ARC-4 bridge and ARC-56 emitter.
#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakeInfo {
    pub asset: u64,
    pub r#type: u8,
}

impl Arc4Codec for StakeInfo {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 9;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        intrinsics::arc4_encode_bridge(self)
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        assert(bytes.len() == 9);
        intrinsics::arc4_decode_bridge::<Self>(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::arc4_decode_bridge::<Self>(bytes)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self { asset: 0, r#type: 0 }
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        assert(bytes.len() == 9);
    }
}

impl Packable for StakeInfo {
    const ENCODED_LEN: u64 = 9;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        <Self as Arc4Codec>::arc4_encode(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_decode(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_decode_unchecked(bytes)
    }
}

#[doc(alias = "__puya_arc4_struct")]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakeKey {
    pub address: Address,
    pub asset: u64,
    pub r#type: u8,
}

impl Arc4Codec for StakeKey {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 41;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        intrinsics::arc4_encode_bridge(self)
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        assert(bytes.len() == 41);
        intrinsics::arc4_decode_bridge::<Self>(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::arc4_decode_bridge::<Self>(bytes)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            address: Address::zero(),
            asset: 0,
            r#type: 0,
        }
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        assert(bytes.len() == 41);
    }
}

impl Packable for StakeKey {
    const ENCODED_LEN: u64 = 41;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        <Self as Arc4Codec>::arc4_encode(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_decode(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_decode_unchecked(bytes)
    }
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AppStakeKey {
    pub app: u64,
    pub address: Address,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct HeartbeatKey {
    pub address: Address,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Stake {
    pub amount: u64,
    pub lastUpdate: u64,
    pub expiration: u64,
    pub weightedAge: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AppStake {
    pub amount: u64,
    pub lastUpdate: u64,
    pub weightedAge: u64,
    pub inheritedAge: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TotalsInfo {
    pub locked: u64,
    pub escrowed: u64,
    pub liveLockedStake: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakeCheck {
    pub valid: bool,
    pub balance: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Escrow {
    pub hard: u64,
    pub lock: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WeightedStake {
    pub amount: u64,
    pub weightedAge: u64,
}

pub type Heartbeat = (u64, u64, u64, u64);
pub type Heartbeats = FixedArray<Heartbeat, 4>;

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FunderInfo {
    pub account: Address,
    pub amount: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: AvmString,
    pub app: AppId,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AssetInfo {
    pub asset: u64,
    pub amount: u64,
}

// ============================================================================
// Shared helpers (`utils/functions.ts`, `escrow/factory.algo.ts`)
// ============================================================================

#[inline(always)]
pub fn assert_plain_payment(payment: PaymentTransaction) {
    puya_sdk::logged_assert!(
        payment.close_remainder_to() == global::zero_address(),
        "errNcls"
    );
    puya_sdk::logged_assert!(payment.rekey_to() == global::zero_address(), "errNrky");
}

#[inline(always)]
pub fn assert_exact_payment(payment: PaymentTransaction, receiver: Address, amount: u64) {
    assert_plain_payment(payment);
    puya_sdk::logged_assert!(payment.receiver() == receiver, "errIpmr");
    puya_sdk::logged_assert!(payment.amount() == amount, "errIpma");
}

#[inline(always)]
pub fn assert_safe_asset_transfer(asset_xfer: AssetTransferTxn, sender: Address) {
    puya_sdk::logged_assert!(asset_xfer.sender() == sender, "errIpms");
    puya_sdk::logged_assert!(
        asset_xfer.asset_sender() == global::zero_address(),
        "errNclw"
    );
    puya_sdk::logged_assert!(
        asset_xfer.asset_close_to() == global::zero_address(),
        "errNcls"
    );
    puya_sdk::logged_assert!(asset_xfer.rekey_to() == global::zero_address(), "errNrky");
}

#[inline(always)]
pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_slice(PAYER_BOX_PREFIX).concat(crypto::sha256(record))
}

#[inline(always)]
pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

#[inline(always)]
pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

#[inline(always)]
pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

#[inline(always)]
pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let key = payer_record_key(record);
    let (payer_bytes, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return (owner, amount);
    }
    intrinsics::box_del(key);
    let total = amount + PAYER_RECORD_MBR;
    let payer = Address::from_bytes_unchecked(payer_bytes);
    let receiver = if can_receive_algo(payer, total) {
        payer
    } else {
        owner
    };
    (receiver, total)
}

#[inline(always)]
pub fn bytes16(acc: Address) -> Bytes {
    acc.as_bytes().substring(0, 16)
}

#[inline(always)]
pub fn get_funder(app_id: u64) -> FunderInfo {
    let (funder_bytes, _) =
        intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(GLOBAL_STATE_KEY_FUNDER));
    FunderInfo::from_bytes_unchecked(funder_bytes)
}

#[inline(always)]
pub fn get_akita_dao_wallet(dao_id: u64) -> AppId {
    let (wallet_id, _) = intrinsics::app_global_get_ex_u64(
        dao_id,
        Bytes::from_slice(AKITA_DAO_GLOBAL_STATE_KEY_WALLET),
    );
    AppId(wallet_id)
}

#[inline(always)]
pub fn get_plugin_app_list_revenue_manager(dao_id: u64) -> u64 {
    let (pal, _) = intrinsics::app_global_get_ex_bytes(
        dao_id,
        Bytes::from_slice(AKITA_DAO_GLOBAL_STATE_KEY_PLUGIN_APP_LIST),
    );
    pal.extract_u64(8)
}

#[inline(always)]
pub fn get_plugin_app_list_update(dao_id: u64) -> u64 {
    let (pal, _) = intrinsics::app_global_get_ex_bytes(
        dao_id,
        Bytes::from_slice(AKITA_DAO_GLOBAL_STATE_KEY_PLUGIN_APP_LIST),
    );
    pal.extract_u64(16)
}

#[inline(always)]
pub fn split_opt_in_count(escrow: Address, asset: AssetId) -> u64 {
    if escrow.is_opted_in_asset(asset) {
        0
    } else {
        1
    }
}

/// `a * b / c` via 128-bit `mulw`/`divmodw`, trapping on quotient overflow or division by zero
/// (equivalent to TEAL `mulw; divw`).
#[inline(always)]
pub fn wide_div_mul(a: u64, b: u64, c: u64) -> u64 {
    let (hi, lo) = ops::mulw(a, b);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, c);
    assert(q_hi == 0);
    q_lo
}

// ============================================================================
// Shared Akita base / fee-generator contract traits
// ============================================================================

/// `AkitaBaseContract` storage (`version`, `akitaDAO`), composed with the fee-generator state.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<AvmString>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// `AkitaFeeGeneratorContract` storage (`akitaDAOEscrow`); extends `AkitaBaseState`.
#[puya_sdk::contract]
pub trait FeeGeneratorState: AkitaBaseState {
    /// the Akita DAO escrow configuration
    #[state(key = "akita_escrow", name = "akitaDAOEscrow")]
    fn akita_dao_escrow(&self) -> GlobalState<EscrowConfig>;
}

// ============================================================================
// Shared factory contract traits (state getters + method defaults)
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
fn INIT_BOXED_CONTRACT_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaStakingCommonAbiMarker as AkitaStakingCommonAbi>::init_boxed_contract)
}
#[inline(always)]
#[allow(non_snake_case)]
fn ARC58_GET_ESCROWS_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_escrows)
}
#[inline(always)]
#[allow(non_snake_case)]
fn ARC58_REKEY_TO_PLUGIN_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
fn REVENUE_MANAGER_OPTIN_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaStakingCommonAbiMarker as AkitaStakingCommonAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
fn ARC58_VERIFY_AUTH_ADDRESS_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_verify_auth_address)
}

/// `FactoryContract` storage (`childContractVersion`, `boxedContract`), extending the
/// Akita base/fee-generator state.
#[puya_sdk::contract]
pub trait FactoryState: FeeGeneratorState {
    /// the version of the child contract program
    #[state(name = "childContractVersion")]
    fn child_contract_version(&self) -> GlobalState<AvmString>;

    /// the boxed child contract approval program
    #[state(key = "bc", name = "boxedContract")]
    fn boxed_contract(&self) -> Box<Bytes>;
}

/// Shared factory helpers and ABI methods.
#[puya_sdk::contract]
pub trait FactoryBase: FactoryState {
    fn released_refund(
        &self,
        recorded: u64,
        balance_before: u64,
        min_before: u64,
        forwarded: u64,
    ) -> u64 {
        let me = global::current_application_address();
        let gross = me.balance() + forwarded;
        let received = if gross > balance_before {
            gross - balance_before
        } else {
            0
        };
        let min_after = me.min_balance();
        let released = if min_before > min_after {
            min_before - min_after
        } else {
            0
        };
        let refund = received + released;
        if refund > recorded { recorded } else { refund }
    }

    fn refund_released(
        &self,
        receiver: Address,
        recorded: u64,
        balance_before: u64,
        min_before: u64,
        forwarded: u64,
    ) -> u64 {
        let refund = self.released_refund(recorded, balance_before, min_before, forwarded);
        if refund > 0 {
            AbiPayment::new(receiver, refund).submit();
        }
        refund
    }

    fn get_escrow(&self, name: AvmString) -> u64 {
        let wallet = get_akita_dao_wallet(self.akita_dao().value());
        let mut names = Array::<AvmString>::new();
        names.push(name);
        let escrows: Array<(u64, Address, bool)> =
            __puya_client_Arc58Abi::arc58_get_escrows(wallet, names)
                .submit_ret();
        let escrow = escrows.get(0);
        let id = escrow.0;
        puya_sdk::logged_assert!(id != 0, "errNesc");
        id
    }

    fn opt_akita_escrow_in_and_send(&self, asset: AssetId, amount: u64) -> u64 {
        let wallet = get_akita_dao_wallet(self.akita_dao().value());
        let revenueManager = get_plugin_app_list_revenue_manager(self.akita_dao().value());

        let escrow = self.akita_dao_escrow().value();
        let id = self.get_escrow(escrow.name);
        puya_sdk::logged_assert!(id == escrow.app.0, "errWesc");

        let optInCount = split_opt_in_count(escrow.app.address(), asset);
        let mbrAmount = global::asset_opt_in_min_balance() * optInCount;

        let mut methodRestrictions = Array::<u64>::new();
        methodRestrictions.push(0);
        let emptyPairs = Array::<(u64, u64)>::new();

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(wallet);
        itxn::field_application_args(ARC58_REKEY_TO_PLUGIN_SELECTOR());
        itxn::field_application_args(revenueManager.arc4_encode());
        itxn::field_application_args(1u64.arc4_encode());
        itxn::field_application_args(escrow.name.arc4_encode());
        itxn::field_application_args(methodRestrictions.arc4_encode());
        itxn::field_application_args(emptyPairs.arc4_encode());
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(escrow.app.address());
        itxn::field_amount(mbrAmount);
        itxn::field_fee(0);

        let mut assetIds = Array::<u64>::new();
        assetIds.push(asset.0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(revenueManager));
        itxn::field_application_args(REVENUE_MANAGER_OPTIN_SELECTOR());
        itxn::field_application_args(wallet.0.arc4_encode());
        itxn::field_application_args(true.arc4_encode());
        itxn::field_application_args(assetIds.arc4_encode());
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(wallet);
        itxn::field_application_args(ARC58_VERIFY_AUTH_ADDRESS_SELECTOR());
        itxn::field_fee(0);

        if amount > 0 {
            itxn::next();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(asset);
            itxn::field_asset_receiver(escrow.app.address());
            itxn::field_asset_amount(amount);
            itxn::field_fee(0);
        }

        itxn::submit();

        mbrAmount
    }

    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, version: AvmString, size: u64) {
        let (daoWalletId, _) = intrinsics::app_global_get_ex_u64(
            self.akita_dao().value(),
            Bytes::from_slice(AKITA_DAO_GLOBAL_STATE_KEY_WALLET),
        );
        let authorized = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(daoWalletId).address()
        };
        puya_sdk::logged_assert!(authorized, "errNdao");

        self.child_contract_version().set(version);
        if !self.boxed_contract().exists() {
            self.boxed_contract().create(size);
        } else {
            self.boxed_contract().resize(size);
        }
    }

    #[puya_sdk::method(name = "loadBoxedContract")]
    fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls: u64 = offset / 2032;
        let txn = Transaction::from_group_index(tx::group_index() - expectedPreviousCalls - 1);
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == INIT_BOXED_CONTRACT_SELECTOR()
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        puya_sdk::logged_assert!(self.boxed_contract().exists(), "errCnst");
        self.boxed_contract().replace(offset, data);
    }

    #[puya_sdk::method(name = "deleteBoxedContract")]
    fn delete_boxed_contract(&self) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akita_dao().value()).address(),
            "errNdao"
        );
        self.boxed_contract().delete();
    }

    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akita_dao_escrow().value();
        let _ = self.akita_dao().value();
        let count = split_opt_in_count(escrow.app.address(), AssetId(asset));

        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        puya_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );

        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();

        if count > 0 && !escrow.name.is_empty() {
            let _ = self.opt_akita_escrow_in_and_send(AssetId(asset), 0);
        }
    }

    #[puya_sdk::method(name = "optInCost", readonly)]
    fn opt_in_cost(&self, asset: u64) -> u64 {
        let _ = self.akita_dao().value();
        let escrow = self.akita_dao_escrow().value();
        let count = split_opt_in_count(escrow.app.address(), AssetId(asset));
        global::asset_opt_in_min_balance() * (1 + count)
    }
}

/// Fee-generator base methods; default bodies reach the shared state trait getters.
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method]
    fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        puya_sdk::logged_assert!(
            puya_sdk::tx::sender()
                == get_akita_dao_wallet(self.akita_dao().value()).address(),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }
}

/// `AkitaBaseContract` methods; default bodies reach the shared state trait getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: AvmString) {
        puya_sdk::logged_assert!(
            puya_sdk::tx::sender()
                == get_akita_dao_wallet(self.akita_dao().value()).address(),
            "errNdao"
        );
        let updatePlugin = get_plugin_app_list_update(self.akita_dao().value());
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            puya_sdk::tx::sender()
                == get_akita_dao_wallet(self.akita_dao().value()).address(),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    fn opUp(&self) {}
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaStakingCommonAbi {
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: puya_sdk::String, arg1: u64);
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::gtxn::PaymentTxn);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaStakingCommonAbiMarker;
impl AkitaStakingCommonAbi for AkitaStakingCommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_getEscrows")]
    fn arc58_get_escrows(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, puya_sdk::Address, bool)>;
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "arc58_verifyAuthAddress")]
    fn arc58_verify_auth_address(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

