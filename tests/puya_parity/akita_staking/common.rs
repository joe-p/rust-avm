//! Shared constants, ARC-4 structs and helper functions for the Akita staking/prize-box/escrow
//! parity ports.

#![allow(dead_code, non_snake_case)]

use avm_sdk::arc4::Arc4Codec;
use avm_sdk::gtxn::{AssetTransferTxn, PaymentTransaction, TransactionBase};
use avm_sdk::{
    Address, AppId, AssetId, BigUInt, Bytes, FixedArray, Packable, String as AvmString, assert,
    crypto, global, intrinsics, ops,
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
/// the `__avm_arc4_struct` marker expected by rustc_codegen_avm's ARC-4 bridge and ARC-56 emitter.
#[doc(alias = "__avm_arc4_struct")]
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

#[doc(alias = "__avm_arc4_struct")]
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

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AppStakeKey {
    pub app: u64,
    pub address: Address,
    pub asset: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct HeartbeatKey {
    pub address: Address,
    pub asset: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Stake {
    pub amount: u64,
    pub lastUpdate: u64,
    pub expiration: u64,
    pub weightedAge: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AppStake {
    pub amount: u64,
    pub lastUpdate: u64,
    pub weightedAge: u64,
    pub inheritedAge: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TotalsInfo {
    pub locked: u64,
    pub escrowed: u64,
    pub liveLockedStake: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakeCheck {
    pub valid: bool,
    pub balance: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Escrow {
    pub hard: u64,
    pub lock: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WeightedStake {
    pub amount: u64,
    pub weightedAge: u64,
}

pub type Heartbeat = (u64, u64, u64, u64);
pub type Heartbeats = FixedArray<Heartbeat, 4>;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FunderInfo {
    pub account: Address,
    pub amount: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: AvmString,
    pub app: AppId,
}

#[avm_sdk::arc4_struct]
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
    avm_sdk::logged_assert!(
        payment.close_remainder_to() == global::zero_address(),
        "errNcls"
    );
    avm_sdk::logged_assert!(payment.rekey_to() == global::zero_address(), "errNrky");
}

#[inline(always)]
pub fn assert_exact_payment(payment: PaymentTransaction, receiver: Address, amount: u64) {
    assert_plain_payment(payment);
    avm_sdk::logged_assert!(payment.receiver() == receiver, "errIpmr");
    avm_sdk::logged_assert!(payment.amount() == amount, "errIpma");
}

#[inline(always)]
pub fn assert_safe_asset_transfer(asset_xfer: AssetTransferTxn, sender: Address) {
    avm_sdk::logged_assert!(asset_xfer.sender() == sender, "errIpms");
    avm_sdk::logged_assert!(
        asset_xfer.asset_sender() == global::zero_address(),
        "errNclw"
    );
    avm_sdk::logged_assert!(
        asset_xfer.asset_close_to() == global::zero_address(),
        "errNcls"
    );
    avm_sdk::logged_assert!(asset_xfer.rekey_to() == global::zero_address(), "errNrky");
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
