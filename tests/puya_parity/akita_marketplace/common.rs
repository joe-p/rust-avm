//! Shared constants, ARC-4 types and helpers for the Akita marketplace/meta/sunset port group.
#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, AbiPayment};
use puya_sdk::gtxn::{
    AssetTransferTransaction, PaymentTransaction, Transaction, TransactionBase,
};
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, BigUInt, Box, Bytes, FixedBytes, GlobalState,
    OnCompletion, String, TxnType, assert, crypto, global, intrinsics, itxn, ops, tx,
};

// ---------------------------------------------------------------------------
// Shared error codes
// ---------------------------------------------------------------------------
pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_MUST_BE_CALLED_FROM_FACTORY: &str = "errMbff";
pub const ERR_INVALID_PAYMENT: &str = "errIpay";
pub const ERR_INVALID_TRANSFER: &str = "errIxfr";
pub const ERR_FAILED_GATE: &str = "errFgte";
pub const ERR_INVALID_PAYMENT_AMOUNT: &str = "errIpma";
pub const ERR_INVALID_PAYMENT_RECEIVER: &str = "errIpmr";
pub const ERR_INVALID_PAYMENT_SENDER: &str = "errIpms";
pub const ERR_CLOSEBACK_FORBIDDEN: &str = "errNclw";
pub const ERR_CLOSE_FORBIDDEN: &str = "errNcls";
pub const ERR_REKEY_FORBIDDEN: &str = "errNrky";
pub const ERR_INVALID_PERCENTAGE: &str = "errIpct";
pub const ERR_CONTRACT_NOT_SET: &str = "errCnst";
pub const ERR_INVALID_CALL_ORDER: &str = "errIcor";
pub const ERR_PROGRAM_TOO_LARGE: &str = "errPtlg";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";
pub const ERR_FORBIDDEN: &str = "errForb";
pub const ERR_INVALID_WALLET: &str = "errIwlt";
pub const ERR_PLUGIN_NOT_AUTH: &str = "errNath";
pub const ERR_HINT_NOT_WALLET: &str = "errHnwl";
pub const ERR_HINT_TOP_LEVEL: &str = "errHtop";
pub const ERR_HINT_NOT_BOUND: &str = "errHnbd";
pub const ERR_ESCROW_DOES_NOT_EXIST: &str = "errNesc";
pub const ERR_WRONG_ESCROW: &str = "errWesc";

// Marketplace / Listing
pub const ERR_PRICE_TOO_LOW: &str = "errPrlo";
pub const ERR_NOT_A_LISTING: &str = "errNals";
pub const ERR_INVALID_EXPIRATION: &str = "errIexp";
pub const ERR_LISTING_EXPIRED: &str = "errLexp";
pub const ERR_PAYMENT_ASSET_MUST_BE_ALGO: &str = "errPama";
pub const ERR_PAYMENT_ASSET_MUST_NOT_BE_ALGO: &str = "errPana";
pub const ERR_ONLY_SELLER_CAN_DELIST: &str = "errOscd";
pub const ERR_RESERVED_FOR_DIFFERENT_ADDRESS: &str = "errRfda";
pub const ERR_MUST_BE_SELLER: &str = "errMbsl";
pub const ERR_LEGACY_LISTING: &str = "errLgcy";
pub const ERR_PRIZE_CHANGED: &str = "errPchg";
pub const ERR_PRICE_RECENTLY_CHANGED: &str = "errPrcd";
pub const ERR_PRIZE_IS_PAYMENT_ASSET: &str = "errPbdl";
pub const ERR_LEGACY_FLOAT_RESERVE: &str = "errLflt";
pub const ERR_ROYALTY_ABOVE_MAX: &str = "errRamx";
pub const ERR_HAS_GATE: &str = "errHgte";
pub const ERR_BAD_METHOD_PRIZE_BOX_TRANSFER_NEEDED: &str = "errBmpt";
pub const ERR_NOT_A_PRIZE_BOX: &str = "errNapb";
pub const ERR_NOT_PRIZE_BOX_OWNER: &str = "errNpbo";

// Meta
pub const ERR_KEY_TOO_LONG: &str = "errKtl";
pub const ERR_DATA_TOO_LONG: &str = "errDtl";
pub const ERR_RESERVED_KEY_PREFIX: &str = "errRkp";
pub const ERR_NAME_TOO_LONG: &str = "errNtl";
pub const ERR_NAME_TAKEN: &str = "errNtkn";
pub const ERR_NO_NAME: &str = "errNnam";
pub const ERR_NO_ROOT_FOR_DATA: &str = "errNrfd";
pub const ERR_FAILED_TO_VERIFY_INCLUSION: &str = "errFvri";
pub const ERR_NO_DATA: &str = "errNdta";
pub const ERR_NO_TREE_TYPE: &str = "errNtrt";
pub const ERR_INVALID_SCHEMA_PART: &str = "errMsch";
pub const ERR_INVALID_NAME: &str = "errMnam";
pub const ERR_INVALID_KEY: &str = "errMkey";
pub const ERR_INVALID_RECORD_PAYMENT: &str = "errMpmt";
pub const ERR_RECORD_NOT_FOUND: &str = "errMrnf";
pub const ERR_RECORD_REVISION_MISMATCH: &str = "errMrev";
pub const ERR_RECORD_RANGE: &str = "errMrng";
pub const ERR_RECORD_VALUE_TOO_LARGE: &str = "errMvsz";
pub const ERR_RECORD_PART_TOO_LARGE: &str = "errMprt";
pub const ERR_RECORD_REQUIRES_SLICE: &str = "errMrsl";
pub const ERR_PAYER_ONLY: &str = "errIpyr";
pub const ERR_POLICY_KEY: &str = "errMpky";
pub const ERR_NOT_POLICY_KEY: &str = "errMnpk";
pub const ERR_POLICY_WRITER: &str = "errMpwr";
pub const ERR_POLICY_WINDOW: &str = "errMpwn";

// ---------------------------------------------------------------------------
// Shared constants
// ---------------------------------------------------------------------------
pub const DIVISOR: u64 = 100_000;
pub const IMPACT_DIVISOR: u64 = 1_000;
pub const MAX_UINT64: u64 = u64::MAX;
pub const CREATOR_ROYALTY_DEFAULT: u64 = 5_000;
pub const CREATOR_ROYALTY_MAX_SINGLE: u64 = 50_000;
pub const THIRTY_DAYS: u64 = 2_592_000;
pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;
pub const PAYER_RECORD_MBR: u64 = 28_500;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const MIN_PROGRAM_PAGES_MBR: u64 = 100_000;
pub const MAX_PROGRAM_TOTAL_PAGES: u64 = 8;
pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4_096;
pub const LEGACY_CHILD_EXTRA_PROGRAM_PAGES: u64 = 3;
pub const LISTING_REVISION: u64 = 3;
pub const LISTING_PRICE_CHANGE_COOLDOWN_ROUNDS: u64 = 4;
pub const LISTING_MINIMUM_PRICE: u64 = 4;
pub const LEGACY_LISTING_CREATE_MBR: u64 = 756_500;
pub const LEGACY_MIN_DISBURSEMENTS_MBR: u64 = 41_700;
pub const LEGACY_FLOAT_RESERVE: u64 = 500_000;

pub const META_TYPE_FEE: u64 = 100_000_000;
pub const META_MAX_DATA_KEY_LENGTH: u64 = 15;
pub const META_MAX_DATA_LENGTH: u64 = 1_024;
pub const META_MAX_RECORD_KEY_BYTES: u64 = 31;
pub const META_RECORD_HEADER_BYTES: u64 = 12;
pub const META_MAX_APP_CALL_ARGUMENT_BYTES: u64 = 16_384;
pub const META_RECORD_ARGUMENT_BYTES: u64 = 22;
pub const META_MAX_RECORD_PART_BYTES: u64 = 4_094;
pub const META_MAX_FINAL_RECORD_PART_BYTES: u64 = 4_084;
pub const META_MAX_INLINE_RECORD_BYTES: u64 = 1_024;
pub const META_MAX_RECORD_CHUNK_BYTES: u64 = 1_024;

pub const GLOBAL_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const GLOBAL_KEY_VERSION: &[u8] = b"version";
pub const GLOBAL_KEY_AKITA_ESCROW: &[u8] = b"akita_escrow";
pub const GLOBAL_KEY_FUNDER: &[u8] = b"funder";
pub const GLOBAL_KEY_CHILD_CONTRACT_VERSION: &[u8] = b"child_contract_version";
pub const GLOBAL_KEY_BOXED_CONTRACT: &[u8] = b"bc";
pub const DAO_KEY_WALLET: &[u8] = b"wallet";
pub const DAO_KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const DAO_KEY_SOCIAL_APP_LIST: &[u8] = b"sal";
pub const DAO_KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const DAO_KEY_OTHER_APP_LIST: &[u8] = b"oal";
pub const DAO_KEY_WALLET_FEES: &[u8] = b"wallet_fees";
pub const DAO_KEY_NFT_FEES: &[u8] = b"nft_fees";
pub const LISTING_KEY_GATE_ID: &[u8] = b"gate_id";
pub const LISTING_KEY_PAYMENT_ASSET: &[u8] = b"payment_asset";
pub const LISTING_KEY_REV: &[u8] = b"rev";
pub const LISTING_KEY_FACTORY_FLOAT: &[u8] = b"factory_float";
pub const PRIZE_BOX_KEY_OWNER: &[u8] = b"owner";

pub const ACCOUNT_KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";
pub const ACCOUNT_KEY_SPENDING_ADDRESS: &[u8] = b"spending_address";
pub const ACCOUNT_KEY_CURRENT_PLUGIN: &[u8] = b"current_plugin";
pub const ACCOUNT_KEY_REFERRER: &[u8] = b"referrer";

pub const SUNSET_CLEAR_PROGRAM: &[u8] = &[0x0d, 0x81, 0x01, 0x43];
pub const LISTING_CLEAR_PROGRAM: &[u8] = &[0x0b, 0x81, 0x01, 0x43];

// ARC-4 / ABI selectors used by cross-contract calls.
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ESCROW_FACTORY_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowFactoryAbiMarker as EscrowFactoryAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ESCROW_FACTORY_DELETE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowFactoryAbiMarker as EscrowFactoryAbi>::delete)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_RECLAIM() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_reclaim)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ABSTRACTED_ACCOUNT_UPDATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AbstractedAccountAbiMarker as AbstractedAccountAbi>::update)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUNSET_DELETE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SunsetAbiMarker as SunsetAbi>::delete)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUNSET_DELETE_BOXES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SunsetAbiMarker as SunsetAbi>::delete_boxes)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUNSET_CLOSE_OUT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SunsetAbiMarker as SunsetAbi>::close_out)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUNSET_DELETE_ASSETS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SunsetAbiMarker as SunsetAbi>::delete_assets)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SUNSET_DELETE_ESCROWS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SunsetAbiMarker as SunsetAbi>::delete_escrows)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_PRIZE_BOX_TRANSFER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PrizeBoxAbiMarker as PrizeBoxAbi>::transfer)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_INSTANT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_INSTANT_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_asa_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_META_VERIFIED_MUST_READ() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::verified_must_read)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_GET_USER_IMPACT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_user_impact)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_PLUGINS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_plugins)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_GET_ESCROWS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_escrows)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REKEY_TO_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REVENUE_MANAGER_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RevenueManagerAbiMarker as RevenueManagerAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_VERIFY_AUTH_ADDRESS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_verify_auth_address)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_MUST_CHECK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_MUST_CHECK_FOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check_for)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LISTING_PURCHASE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ListingAbiMarker as ListingAbi>::purchase)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LISTING_PURCHASE_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ListingAbiMarker as ListingAbi>::purchase_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LISTING_DELIST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ListingAbiMarker as ListingAbi>::delist)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LISTING_OPTIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ListingAbiMarker as ListingAbi>::optin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LISTING_CREATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ListingAbiMarker as ListingAbi>::create)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_FACTORY_INIT_BOXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::init_boxed_contract)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_DELETE_STRING() -> puya_sdk::Bytes {
    SEL_SUNSET_DELETE()
}

// ---------------------------------------------------------------------------
// ARC-4 structs
// ---------------------------------------------------------------------------
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: String,
    pub app: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FunderInfo {
    pub account: Address,
    pub amount: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TypesValue {
    pub schema: String,
    pub description: String,
}

#[puya_sdk::packed]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RootValue {
    pub root: FixedBytes<32>,
    pub r#type: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MetaRecordValue {
    pub revision: u64,
    pub data: Bytes,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MetaRecordInfo {
    pub exists: bool,
    pub revision: u64,
    pub size: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MetaRecordRead {
    pub exists: bool,
    pub revision: u64,
    pub data: Bytes,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NFTFees {
    pub marketplace_sale_percentage_min: u64,
    pub marketplace_sale_percentage_max: u64,
    pub marketplace_composable_percentage: u64,
    pub marketplace_royalty_default_percentage: u64,
    pub shuffle_sale_percentage: u64,
    pub omnigem_sale_fee: u64,
    pub auction_creation_fee: u64,
    pub auction_sale_impact_tax_min: u64,
    pub auction_sale_impact_tax_max: u64,
    pub auction_composable_percentage: u64,
    pub auction_raffle_percentage: u64,
    pub raffle_creation_fee: u64,
    pub raffle_sale_impact_tax_min: u64,
    pub raffle_sale_impact_tax_max: u64,
    pub raffle_composable_percentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WalletFees {
    pub create_fee: u64,
    pub referrer_percentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AkitaAppList {
    pub staking: u64,
    pub rewards: u64,
    pub pool: u64,
    pub prize_box: u64,
    pub subscriptions: u64,
    pub gate: u64,
    pub auction: u64,
    pub hyper_swap: u64,
    pub raffle: u64,
    pub meta_merkles: u64,
    pub marketplace: u64,
    pub wallet: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AkitaSocialAppList {
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginAppList {
    pub optin: u64,
    pub revenue_manager: u64,
    pub update: u64,
    pub reserved_0: u64,
    pub reserved_1: u64,
    pub reserved_2: u64,
    pub reserved_3: u64,
    pub reserved_4: u64,
    pub reserved_5: u64,
    pub reserved_6: u64,
    pub reserved_7: u64,
    pub reserved_8: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginKey {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MethodInfo {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
    pub last_called: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub escrow: u64,
    pub delegation_type: u8,
    pub last_valid: u64,
    pub cooldown: u64,
    pub methods: Array<MethodInfo>,
    pub admin: bool,
    pub use_rounds: bool,
    pub use_execution_key: bool,
    pub cover_fees: bool,
    pub can_reclaim: bool,
    pub last_called: u64,
    pub start: u64,
}

#[derive(Copy, Clone)]
pub struct Principal {
    pub wallet: u64,
    pub principal: Address,
    pub origin: Address,
    pub spender: Address,
    pub referrer: Address,
    pub via_plugin: bool,
}

#[derive(Copy, Clone)]
pub struct ListingCostInfo {
    pub total: u64,
    pub escrow_opt_in: u64,
    pub disbursement: u64,
    pub optin: u64,
    pub create_mbr: u64,
}

#[derive(Copy, Clone)]
pub struct RoyaltyAmounts {
    pub creator: u64,
    pub akita: u64,
    pub marketplace: u64,
    pub seller: u64,
}

#[derive(Copy, Clone)]
pub struct ReferralPaymentInfo {
    pub leftover: u64,
    pub referral_mbr: u64,
}

// ---------------------------------------------------------------------------
// Basic helpers
// ---------------------------------------------------------------------------
#[inline(always)]
pub fn key(s: &[u8]) -> Bytes {
    Bytes::from_slice(s)
}

pub fn calc_percent_checked(a: u64, p: u64) -> u64 {
    puya_sdk::assert_msg(p <= DIVISOR, "errIpct");
    let (hi, lo) = ops::mulw(a, p);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, DIVISOR);
    assert(q_hi == 0);
    q_lo
}

#[inline(always)]
pub fn calc_percent(a: u64, p: u64) -> u64 {
    calc_percent_checked(a, p)
}

#[inline(always)]
pub fn app_address(app_id: u64) -> Address {
    Address::from_bytes_unchecked(
        crypto::sha512_256(key(b"appID").concat(Bytes::from_u64(app_id))),
    )
}

#[inline(always)]
pub fn app_funder(app_id: u64) -> FunderInfo {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(app_id, key(GLOBAL_KEY_FUNDER));
    FunderInfo::arc4_decode_unchecked(raw)
}

#[inline(always)]
pub fn get_akita_app_list(akita_dao: u64) -> AkitaAppList {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(akita_dao, key(DAO_KEY_AKITA_APP_LIST));
    AkitaAppList::arc4_decode_unchecked(raw)
}

#[inline(always)]
pub fn get_social_app_list(akita_dao: u64) -> AkitaSocialAppList {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(akita_dao, key(DAO_KEY_SOCIAL_APP_LIST));
    AkitaSocialAppList::arc4_decode_unchecked(raw)
}

#[inline(always)]
pub fn get_plugin_app_list(akita_dao: u64) -> PluginAppList {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(akita_dao, key(DAO_KEY_PLUGIN_APP_LIST));
    PluginAppList::arc4_decode_unchecked(raw)
}

#[inline(always)]
pub fn get_other_app_escrow(akita_dao: u64) -> u64 {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(akita_dao, key(DAO_KEY_OTHER_APP_LIST));
    // OtherAppList field 3 (escrow): offset 24.
    raw.extract_u64(24)
}

#[inline(always)]
pub fn get_nft_fees(akita_dao: u64) -> NFTFees {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(akita_dao, key(DAO_KEY_NFT_FEES));
    NFTFees::arc4_decode_unchecked(raw)
}

#[inline(always)]
pub fn get_wallet_fees(akita_dao: u64) -> WalletFees {
    let (raw, _) = intrinsics::app_global_get_ex_bytes(akita_dao, key(DAO_KEY_WALLET_FEES));
    WalletFees::arc4_decode_unchecked(raw)
}

#[inline(always)]
pub fn get_dao_wallet_id(akita_dao: u64) -> u64 {
    intrinsics::app_global_get_ex_u64(akita_dao, key(DAO_KEY_WALLET)).0
}

#[inline(always)]
pub fn dao_wallet_address(akita_dao: u64) -> Address {
    AppId(get_dao_wallet_id(akita_dao)).address()
}

#[inline(always)]
pub fn is_opted_in(account: Address, asset: u64) -> bool {
    intrinsics::asset_holding_balance(account, AssetId(asset)).1
}

#[inline(always)]
pub fn split_opt_in_count(_akita_dao: u64, escrow: Address, asset: u64) -> u64 {
    if is_opted_in(escrow, asset) { 0 } else { 1 }
}

#[inline(always)]
pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

#[inline(always)]
pub fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

#[inline(always)]
pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

#[inline(always)]
pub fn payer_record_key(record: Bytes) -> Bytes {
    key(b"$").concat(crypto::sha256(record))
}

#[inline(always)]
pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

#[inline(always)]
pub fn payer_of(record: Bytes, owner: Address) -> Address {
    let (payer, sponsored) = intrinsics::box_get(payer_record_key(record));
    if sponsored {
        Address::from_bytes_unchecked(payer)
    } else {
        owner
    }
}

#[inline(always)]
pub fn release_payer(record: Bytes, owner: Address) -> Address {
    let k = payer_record_key(record);
    let (payer, sponsored) = intrinsics::box_get(k);
    if !sponsored {
        return owner;
    }
    intrinsics::box_del(k);
    Address::from_bytes_unchecked(payer)
}

#[inline(always)]
pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let k = payer_record_key(record);
    let (payer_raw, sponsored) = intrinsics::box_get(k);
    if !sponsored {
        return (owner, amount);
    }
    intrinsics::box_del(k);
    let total = amount + PAYER_RECORD_MBR;
    let payer = Address::from_bytes_unchecked(payer_raw);
    let receiver = if can_receive_algo(payer, total) { payer } else { owner };
    (receiver, total)
}

pub fn plain_principal(sender: Address) -> Principal {
    Principal {
        wallet: 0,
        principal: sender,
        origin: global::zero_address(),
        spender: sender,
        referrer: global::zero_address(),
        via_plugin: false,
    }
}

#[inline(always)]
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address(wallet_factory)
}

pub fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, exists) = intrinsics::app_params_address(AppId(wallet));
    if !exists {
        return false;
    }
    if controlled == wallet_address {
        return auth_addr_of(wallet_address) == global::zero_address();
    }
    auth_addr_of(controlled) == wallet_address
}

pub fn resolve_principal_ctx(
    wallet_factory: u64,
    hint: u64,
    sender: Address,
    caller_app: u64,
    caller_addr: Address,
    strict: bool,
) -> Principal {
    if hint == 0 {
        return plain_principal(sender);
    }
    if !is_genuine_wallet(hint, wallet_factory) {
        if strict {
            puya_sdk::logged_err!("errHnwl");
        }
        return plain_principal(sender);
    }
    if caller_app == 0 {
        if strict {
            puya_sdk::logged_err!("errHtop");
        }
        return plain_principal(sender);
    }
    let mut via_plugin = false;
    if caller_app != hint {
        let (spending, spending_exists) =
            intrinsics::app_global_get_ex_bytes(hint, key(ACCOUNT_KEY_SPENDING_ADDRESS));
        if !(spending_exists
            && spending.len() == 32
            && spending == sender.as_bytes()
            && sender != caller_addr)
        {
            if strict {
                puya_sdk::logged_err!("errHnbd");
            }
            return plain_principal(sender);
        }
        via_plugin = true;
    }
    let (controlled_bytes, controlled_exists) =
        intrinsics::app_global_get_ex_bytes(hint, key(ACCOUNT_KEY_CONTROLLED_ADDRESS));
    if !(controlled_exists && controlled_bytes.len() == 32) {
        if strict {
            puya_sdk::logged_err!("errIwlt");
        }
        return plain_principal(sender);
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, sender);
    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, key(ACCOUNT_KEY_REFERRER));
    let referrer = if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        global::zero_address()
    };
    Principal {
        wallet: hint,
        principal: if live { controlled } else { sender },
        origin: if live { controlled } else { global::zero_address() },
        spender: sender,
        referrer,
        via_plugin,
    }
}

pub fn principal_of(akita_dao: u64, hint: u64) -> Principal {
    resolve_principal_ctx(
        get_akita_app_list(akita_dao).wallet,
        hint,
        tx::sender(),
        global::caller_application_id().0,
        global::caller_application_address(),
        true,
    )
}

#[inline(always)]
pub fn gate_ctx(p: Principal) -> (Address, u64, Address) {
    (p.principal, p.wallet, p.spender)
}

pub fn get_escrow_factory(akita_dao: u64) -> u64 {
    get_other_app_escrow(akita_dao)
}

pub fn legacy_wallet_id(escrow_factory: u64, wallet_factory: u64, address: Address) -> u64 {
    let data: Bytes = AbiCall::new(AppId(escrow_factory), SEL_ESCROW_FACTORY_GET()).args((address,)).submit_ret::<Bytes>();
    if data.len() != 8 {
        return 0;
    }
    let wallet = data.as_u64();
    if is_genuine_wallet(wallet, wallet_factory) {
        wallet
    } else {
        0
    }
}

pub fn legacy_wallet_of(akita_dao: u64, address: Address) -> u64 {
    legacy_wallet_id(
        get_escrow_factory(akita_dao),
        get_akita_app_list(akita_dao).wallet,
        address,
    )
}

pub fn get_origin_account(wallet_id: u64) -> Address {
    let (raw, exists) = intrinsics::app_global_get_ex_bytes(
        wallet_id,
        key(ACCOUNT_KEY_CONTROLLED_ADDRESS),
    );
    if !(exists && raw.len() == 32) {
        puya_sdk::logged_err!("errIwlt");
    }
    Address::from_bytes_unchecked(raw)
}

pub fn get_referrer_account(wallet_id: u64) -> Address {
    let (raw, _) =
        intrinsics::app_global_get_ex_bytes(wallet_id, key(ACCOUNT_KEY_REFERRER));
    Address::from_bytes_unchecked(raw)
}

pub fn legacy_origin_or(wallet_id: u64, or: Address) -> Address {
    if wallet_id == 0 {
        return or;
    }
    let origin = get_origin_account(wallet_id);
    let wallet_addr = AppId(wallet_id).address();
    if origin != wallet_addr && origin != tx::sender() && origin.auth_address() != wallet_addr {
        return or;
    }
    origin
}

pub fn legacy_origin_or_txn_sender(wallet_id: u64) -> Address {
    legacy_origin_or(wallet_id, tx::sender())
}

pub fn referrer_or(wallet_id: u64, or: Address) -> Address {
    if wallet_id == 0 {
        return or;
    }
    get_referrer_account(wallet_id)
}

pub fn referrer_or_zero_address(wallet_id: u64) -> Address {
    referrer_or(wallet_id, global::zero_address())
}

pub fn legacy_seller_referrer(akita_dao: u64) -> Address {
    referrer_or_zero_address(legacy_wallet_of(akita_dao, tx::sender()))
}

#[inline(always)]
pub fn gate_check(
    gate_txn: puya_sdk::gtxn::ApplicationCallTransaction,
    akita_dao: u64,
    caller: Address,
    id: u64,
) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(akita_dao).gate)
        && gate_txn.on_completion() == 0
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK()
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

#[inline(always)]
pub fn gate_check_ctx(
    gate_txn: puya_sdk::gtxn::ApplicationCallTransaction,
    akita_dao: u64,
    ctx: (Address, u64, Address),
    id: u64,
) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(akita_dao).gate)
        && gate_txn.on_completion() == 0
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK_FOR()
        && gate_txn.app_args(1) == ctx.arc4_encode()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

#[inline(always)]
pub fn get_prize_box_owner(akita_dao: u64, prize_box: u64) -> Address {
    let expected_creator = AppId(get_akita_app_list(akita_dao).prize_box).address();
    puya_sdk::assert_msg(AppId(prize_box).creator() == expected_creator, "errNapb");
    let (raw, _) = intrinsics::app_global_get_ex_bytes(prize_box, key(PRIZE_BOX_KEY_OWNER));
    Address::from_bytes_unchecked(raw)
}

#[inline(always)]
pub fn get_user_impact(akita_dao: u64, account: Address) -> u64 {
    let impact = get_social_app_list(akita_dao).impact;
    AbiCall::new(AppId(impact), SEL_SOCIAL_GET_USER_IMPACT()).args((account,)).submit_ret::<u64>()
}

#[inline(always)]
pub fn impact_range(impact: u64, min: u64, max: u64) -> u64 {
    let min_impact = if impact > 1 { impact - 1 } else { 1 };
    max - (((max - min) * min_impact) / IMPACT_DIVISOR)
}

#[inline(always)]
pub fn disbursement_cost(count: u64) -> u64 {
    (MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR) * count
}

pub fn rewards_opt_in_cost(akita_dao: u64, asset: u64) -> u64 {
    if asset != 0 {
        let rewards_app = get_akita_app_list(akita_dao).rewards;
        if !is_opted_in(app_address(rewards_app), asset) {
            return global::asset_opt_in_min_balance();
        }
    }
    0
}

pub fn send_rewards_opt_in(akita_dao: u64, asset: u64) {
    let rewards_app = get_akita_app_list(akita_dao).rewards;
    let rewards_addr = app_address(rewards_app);
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(rewards_addr);
    itxn::field_amount(global::asset_opt_in_min_balance());
    itxn::field_fee(0);
    itxn::next();
    itxn::field_application_id(AppId(rewards_app));
    itxn::field_application_args(SEL_REWARDS_OPT_IN());
    itxn::field_application_args(Bytes::from_u64(asset));
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_fee(0);
    itxn::submit();
}

pub fn create_instant_disbursement(
    akita_dao: u64,
    asset: u64,
    time_to_unlock: u64,
    expiration: u64,
    allocations: Array<(Address, u64)>,
    sum: u64,
    close_out: bool,
    reclaim_to: Address,
) -> (u64, u64) {
    puya_sdk::assert_msg(asset != 0 || !close_out, "errNcca");
    let rewards_app = get_akita_app_list(akita_dao).rewards;
    let rewards_addr = app_address(rewards_app);
    let mbr = MIN_DISBURSEMENTS_MBR + (USER_ALLOCATION_MBR * allocations.len());
    let mut cost = mbr;
    let id: u64;
    if asset == 0 {
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(rewards_addr);
        itxn::field_amount(mbr + sum);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_application_id(AppId(rewards_app));
        itxn::field_application_args(SEL_REWARDS_CREATE_INSTANT());
        itxn::field_application_args(Bytes::from_u64(time_to_unlock));
        itxn::field_application_args(Bytes::from_u64(expiration));
        itxn::field_application_args(allocations.arc4_encode());
        itxn::field_application_args(reclaim_to.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        id = arc4::abi_return::<u64>();
    } else {
        if !is_opted_in(rewards_addr, asset) {
            cost += global::asset_opt_in_min_balance();
            send_rewards_opt_in(akita_dao, asset);
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(rewards_addr);
        itxn::field_amount(mbr);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(rewards_addr);
        itxn::field_asset_amount(sum);
        if close_out {
            itxn::field_asset_close_to(rewards_addr);
        }
        itxn::field_fee(0);
        itxn::next();
        itxn::field_application_id(AppId(rewards_app));
        itxn::field_application_args(SEL_REWARDS_CREATE_INSTANT_ASA());
        itxn::field_application_args(Bytes::from_u64(time_to_unlock));
        itxn::field_application_args(Bytes::from_u64(expiration));
        itxn::field_application_args(allocations.arc4_encode());
        itxn::field_application_args(reclaim_to.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        id = arc4::abi_return::<u64>();
    }
    (id, cost)
}

pub fn send_referral_payment_to(
    akita_dao: u64,
    referrer: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> ReferralPaymentInfo {
    if amount > 0 && referrer != global::zero_address() {
        let referrer_percentage = get_wallet_fees(akita_dao).referrer_percentage;
        let mut referral_fee = calc_percent_checked(amount, referrer_percentage);
        if referral_fee == 0 && amount > 0 {
            referral_fee = 1;
        }
        let mut allocations = Array::<(Address, u64)>::new();
        allocations.push((referrer, referral_fee));
        let now = global::latest_timestamp();
        let (_, referral_mbr) = create_instant_disbursement(
            akita_dao,
            asset,
            now,
            now + THIRTY_DAYS,
            allocations,
            referral_fee,
            false,
            reclaim_to,
        );
        return ReferralPaymentInfo {
            leftover: amount - referral_fee,
            referral_mbr,
        };
    }
    ReferralPaymentInfo {
        leftover: amount,
        referral_mbr: 0,
    }
}

pub fn royalties(akita_dao: u64, asset: u64, name: String, proof: Array<FixedBytes<32>>) -> u64 {
    if proof.len() == 0 {
        return CREATOR_ROYALTY_DEFAULT;
    }
    let meta_app = get_akita_app_list(akita_dao).meta_merkles;
    let creator = AssetId(asset).creator();
    let leaf = crypto::sha256(crypto::sha256(Bytes::from_u64(asset)));
    let royalty_str: String = AbiCall::new(AppId(meta_app), SEL_META_VERIFIED_MUST_READ()).args(( creator, name, FixedBytes::<32>::from_bytes_unchecked(leaf), proof, 1u64, String::from_str("royalty"), )).submit_ret::<String>();
    let mut creator_royalty = 0u64;
    if royalty_str.len() > 0 {
        creator_royalty = royalty_str.as_bytes().as_u64();
    }
    if creator_royalty > CREATOR_ROYALTY_MAX_SINGLE {
        return CREATOR_ROYALTY_MAX_SINGLE;
    }
    creator_royalty
}

// ---------------------------------------------------------------------------
// Factory / programs helpers
// ---------------------------------------------------------------------------
#[inline(always)]
pub fn program_pages(approval_size: u64, clear_size: u64) -> u64 {
    let pages = (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE;
    if pages > MAX_PROGRAM_TOTAL_PAGES {
        puya_sdk::logged_err!("errPtlg");
    }
    pages
}

#[inline(always)]
pub fn program_extra_pages(approval_size: u64, clear_size: u64, min_extra_pages: u64) -> u64 {
    let pages = program_pages(approval_size, clear_size);
    let extra = if pages > 0 { pages - 1 } else { 0 };
    if extra > min_extra_pages { extra } else { min_extra_pages }
}

#[inline(always)]
pub fn program_pages_mbr(extra_pages: u64) -> u64 {
    MIN_PROGRAM_PAGES_MBR * (1 + extra_pages)
}

#[inline(always)]
pub fn boxed_program_size(box_key: Bytes) -> u64 {
    let (size, exists) = intrinsics::box_len(box_key);
    if !exists {
        puya_sdk::logged_err!("errCnst");
    }
    size
}

#[inline(always)]
pub fn boxed_program_chunk(box_key: Bytes, index: u64) -> Bytes {
    let size = boxed_program_size(box_key);
    let offset = index * MAX_AVM_BYTE_ARRAY_LENGTH;
    if offset >= size {
        return Bytes::empty();
    }
    let remaining = size - offset;
    let len = if remaining > MAX_AVM_BYTE_ARRAY_LENGTH {
        MAX_AVM_BYTE_ARRAY_LENGTH
    } else {
        remaining
    };
    intrinsics::box_extract(box_key, offset, len)
}

// ---------------------------------------------------------------------------
// Safe group-transaction assertions
// ---------------------------------------------------------------------------
#[inline(always)]
pub fn assert_safe_payment(txn: PaymentTransaction, sender: Address) {
    if txn.sender() != sender {
        puya_sdk::logged_err!("errIpms");
    }
    if txn.close_remainder_to() != global::zero_address() {
        puya_sdk::logged_err!("errNcls");
    }
    if txn.rekey_to() != global::zero_address() {
        puya_sdk::logged_err!("errNrky");
    }
}

pub fn assert_safe_asset_transfer(txn: AssetTransferTransaction, sender: Address) {
    if txn.sender() != sender {
        puya_sdk::logged_err!("errIpms");
    }
    if txn.asset_sender() != global::zero_address() {
        puya_sdk::logged_err!("errNclw");
    }
    if txn.asset_close_to() != global::zero_address() {
        puya_sdk::logged_err!("errNcls");
    }
    if txn.rekey_to() != global::zero_address() {
        puya_sdk::logged_err!("errNrky");
    }
}

// ---------------------------------------------------------------------------
// Meta helpers
// ---------------------------------------------------------------------------
#[inline(always)]
pub fn meta_record_key(account: Address, k: Bytes) -> Bytes {
    if !(k.len() > 0 && k.len() <= META_MAX_RECORD_KEY_BYTES) {
        puya_sdk::logged_err!("errMkey");
    }
    account.as_bytes().concat(k)
}

#[inline(always)]
pub fn meta_data_key(name: String, k: String) -> Bytes {
    let name_b = name.as_bytes();
    let key_b = k.as_bytes();
    if !(name_b.len() + key_b.len() < META_MAX_RECORD_KEY_BYTES) {
        puya_sdk::logged_err!("errKtl");
    }
    let len_byte = Bytes::from_slice(&[name_b.len() as u8]);
    len_byte.concat(name_b).concat(key_b)
}

#[inline(always)]
pub fn meta_record_storage_cost(k: Bytes, size: u64) -> u64 {
    2_500 + 400 * (33 + k.len() + META_RECORD_HEADER_BYTES + size)
}

#[inline(always)]
pub fn is_admin_approved(wallet: u64, grant: PluginKey) -> bool {
    if grant.escrow.len() != 0 {
        return false;
    }
    if grant.caller == AppId(wallet).address() {
        return true;
    }
    if grant.caller == global::zero_address() {
        let mut keys = Array::<PluginKey>::new();
        keys.push(grant);
        let infos: Array<PluginInfo> = AbiCall::new(AppId(wallet), SEL_ARC58_GET_PLUGINS()).args((keys,)).submit_ret::<Array<PluginInfo>>();
        return infos.get(0).use_execution_key;
    }
    false
}

// ---------------------------------------------------------------------------
// Marketplace / Listing helpers
// ---------------------------------------------------------------------------
pub fn listing_cost(
    akita_dao: u64,
    akita_dao_escrow: EscrowConfig,
    box_key: Bytes,
    prize: u64,
    payment_asset: u64,
    is_prize_box: bool,
) -> ListingCostInfo {
    let is_algo_payment = payment_asset == 0;
    let mut optin = 0u64;
    let mut disbursement = 0u64;
    if is_prize_box {
        if is_algo_payment {
            disbursement = disbursement_cost(1);
        } else {
            optin = global::asset_opt_in_min_balance();
            disbursement =
                disbursement_cost(4) + rewards_opt_in_cost(akita_dao, payment_asset);
        }
    } else {
        disbursement = disbursement_cost(1) + rewards_opt_in_cost(akita_dao, prize);
        if is_algo_payment {
            optin = global::asset_opt_in_min_balance();
            disbursement += disbursement_cost(1);
        } else {
            optin = global::asset_opt_in_min_balance() * 2;
            disbursement += disbursement_cost(5) + rewards_opt_in_cost(akita_dao, payment_asset);
        }
    }
    let escrow_opt_in = if is_algo_payment {
        0
    } else {
        global::asset_opt_in_min_balance()
            * split_opt_in_count(akita_dao, app_address(akita_dao_escrow.app), payment_asset)
    };

    let approval_size = boxed_program_size(box_key);
    let clear_size = LISTING_CLEAR_PROGRAM.len() as u64;
    let extra_pages = program_extra_pages(approval_size, clear_size, 1);
    let create_mbr = program_pages_mbr(extra_pages)
        + (GLOBAL_STATE_KEY_UINT_COST * 13)
        + (GLOBAL_STATE_KEY_BYTES_COST * 7);
    let total = create_mbr + global::min_balance() + optin + disbursement + escrow_opt_in;
    ListingCostInfo {
        total,
        escrow_opt_in,
        disbursement,
        optin,
        create_mbr,
    }
}

#[inline(always)]
pub fn released_refund(
    recorded: u64,
    balance_before: u64,
    min_before: u64,
    forwarded: u64,
) -> u64 {
    let self_addr = global::current_application_address();
    let gross = self_addr.balance() + forwarded;
    let received = if gross > balance_before {
        gross - balance_before
    } else {
        0
    };
    let min_after = self_addr.min_balance();
    let released = if min_before > min_after {
        min_before - min_after
    } else {
        0
    };
    let refund = received + released;
    if refund > recorded { recorded } else { refund }
}

pub fn refund_listing_funder(
    legacy: bool,
    receiver: Address,
    amount: u64,
    float: u64,
    balance_before: u64,
    min_before: u64,
    forwarded: u64,
) {
    if legacy {
        AbiPayment::new(receiver, amount).submit();
    } else {
        let gross = released_refund(amount + float, balance_before, min_before, forwarded);
        let refund = if gross > float { gross - float } else { 0 };
        if refund > 0 {
            AbiPayment::new(receiver, refund).submit();
        }
    }
}

#[inline(always)]
pub fn listing_is_legacy(app_id: u64) -> bool {
    !intrinsics::app_global_get_ex_u64(app_id, key(LISTING_KEY_REV)).1
}

#[inline(always)]
pub fn listing_float(app_id: u64) -> u64 {
    intrinsics::app_global_get_ex_u64(app_id, key(LISTING_KEY_FACTORY_FLOAT)).0
}

#[inline(always)]
pub fn legacy_listing_float(cost: ListingCostInfo, is_prize_box: bool) -> u64 {
    let disbursements = if is_prize_box { 1 } else { 2 };
    cost.create_mbr - LEGACY_LISTING_CREATE_MBR
        + ((MIN_DISBURSEMENTS_MBR - LEGACY_MIN_DISBURSEMENTS_MBR) * disbursements)
}

pub fn assert_listing_payment(
    payment: PaymentTransaction,
    cost: ListingCostInfo,
    is_algo_payment: bool,
    is_prize_box: bool,
    legacy_payment: bool,
) -> u64 {
    if payment.receiver() != global::current_application_address() {
        puya_sdk::logged_err!("errIpay");
    }
    if payment.amount() == cost.total {
        return 0;
    }
    let float = legacy_listing_float(cost, is_prize_box);
    if !(legacy_payment
        && is_algo_payment
        && cost.create_mbr > LEGACY_LISTING_CREATE_MBR
        && payment.amount() == cost.total - float)
    {
        puya_sdk::logged_err!("errIpay");
    }
    let self_addr = global::current_application_address();
    if !(self_addr.balance() - self_addr.min_balance()
        >= cost.total + LEGACY_FLOAT_RESERVE)
    {
        puya_sdk::logged_err!("errLflt");
    }
    float
}

pub fn get_escrow_by_name(akita_dao: u64, name: String) -> u64 {
    let wallet = get_dao_wallet_id(akita_dao);
    let mut names = Array::<String>::new();
    names.push(name);
    let infos: Array<(u64, Address, bool)> =
        AbiCall::new(AppId(wallet), SEL_ARC58_GET_ESCROWS()).args((names,)).submit_ret::<Array<(u64, Address, bool)>>();
    let info = infos.get(0);
    if info.0 == 0 {
        puya_sdk::logged_err!("errNesc");
    }
    info.0
}

pub fn opt_akita_escrow_in_and_send(
    akita_dao: u64,
    escrow: EscrowConfig,
    asset: u64,
    amount: u64,
) -> u64 {
    let wallet = get_dao_wallet_id(akita_dao);
    let revenue_manager = get_plugin_app_list(akita_dao).revenue_manager;
    let escrow_id = get_escrow_by_name(akita_dao, escrow.name);
    if escrow_id != escrow.app {
        puya_sdk::logged_err!("errWesc");
    }
    let escrow_addr = app_address(escrow.app);
    let opt_in_count = split_opt_in_count(akita_dao, escrow_addr, asset);
    let mbr_amount = global::asset_opt_in_min_balance() * opt_in_count;

    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet));
    itxn::field_application_args(SEL_ARC58_REKEY_TO_PLUGIN());
    itxn::field_application_args(Bytes::from_u64(revenue_manager));
    itxn::field_application_args(Bytes::from_u64(1)); // CallerTypeGlobal
    itxn::field_application_args(escrow.name.arc4_encode());
    let mut method_offsets = Array::<u64>::new();
    method_offsets.push(0);
    itxn::field_application_args(method_offsets.arc4_encode());
    let funds: Array<(u64, u64)> = Array::new();
    itxn::field_application_args(funds.arc4_encode());
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(escrow_addr);
    itxn::field_amount(mbr_amount);
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(revenue_manager));
    itxn::field_application_args(SEL_REVENUE_MANAGER_OPT_IN());
    itxn::field_application_args(Bytes::from_u64(wallet));
    itxn::field_application_args(true.arc4_encode());
    let mut assets = Array::<u64>::new();
    assets.push(asset);
    itxn::field_application_args(assets.arc4_encode());
    itxn::field_fee(0);

    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet));
    itxn::field_application_args(SEL_ARC58_VERIFY_AUTH_ADDRESS());
    itxn::field_fee(0);

    if amount > 0 {
        itxn::next();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(escrow_addr);
        itxn::field_asset_amount(amount);
        itxn::field_fee(0);
    }
    itxn::submit();
    mbr_amount
}

// ---------------------------------------------------------------------------
// Sunset / abstracted account helpers
// ---------------------------------------------------------------------------
pub fn sunset_auth() {
    if !(tx::sender() == global::creator_address()
        || tx::sender() == puya_sdk::template_var::<Address>("SUNSET_CALLER"))
    {
        puya_sdk::log(Bytes::from_str("ERR:errNdao"));
        puya_sdk::abort();
    }
}

#[inline(never)]
pub fn box_delete_all(boxes: Array<Bytes>) {
    sunset_auth();
    let n = boxes.len();
    let mut i = 0u64;
    while i < n {
        intrinsics::box_del(boxes.get(i));
        i += 1;
    }
}

#[inline(never)]
pub fn itxn_asset_close_outs(closes: Array<(Address, u64)>) {
    let n = closes.len();
    let mut i = 0u64;
    while i < n {
        let c = closes.get(i);
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(c.1));
        itxn::field_asset_close_to(c.0);
        itxn::field_fee(0);
        itxn::submit();
        i += 1;
    }
}

#[inline(never)]
pub fn itxn_delete_assets(assets: Array<u64>) {
    let n = assets.len();
    let mut i = 0u64;
    while i < n {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset(AssetId(assets.get(i)));
        itxn::field_fee(0);
        itxn::submit();
        i += 1;
    }
}

#[inline(never)]
pub fn itxn_delete_escrows(escrow_factory: u64, escrow_ids: Array<u64>) {
    let n = escrow_ids.len();
    let mut i = 0u64;
    while i < n {
        AbiCall::new(AppId(escrow_factory), SEL_ESCROW_FACTORY_DELETE()).args((escrow_ids.get(i),)).submit();
        i += 1;
    }
}

pub fn itxn_reclaim_wallet_escrows(wallet: u64, reclaims: Array<(String, u64, u64, bool)>) {
    let n = reclaims.len();
    let mut i = 0u64;
    while i < n {
        let r = reclaims.get(i);
        let mut wallet_reclaims = Array::<(u64, u64, bool)>::new();
        wallet_reclaims.push((r.1, r.2, r.3));
        AbiCall::new(AppId(wallet), SEL_ARC58_RECLAIM()).args((r.0, wallet_reclaims)).submit();
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Shared Akita base / fee-generator contract traits
// ---------------------------------------------------------------------------

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`) shared by all contracts
/// in this group through `#[puya_sdk::contract]` state traits.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// Fee-generator base storage (`utils/base-contracts/fee-generator.ts`): adds the Akita DAO
/// escrow configuration to the classic Akita base storage.
#[puya_sdk::contract]
pub trait FeeGeneratorState: AkitaBaseState {
    /// the Akita DAO escrow configuration
    #[state(key = "akita_escrow", name = "akitaDAOEscrow")]
    fn akita_dao_escrow(&self) -> GlobalState<EscrowConfig>;
}

/// `FactoryContract` storage (`utils/base-contracts/factory.ts`): child contract version and boxed
/// approval program, composed with the fee-generator base state.
#[puya_sdk::contract]
pub trait FactoryState: FeeGeneratorState {
    /// the current version of the child contract
    #[state(name = "childContractVersion")]
    fn child_contract_version(&self) -> GlobalState<String>;

    /// the boxed child approval program
    #[state(key = "bc", name = "boxedContract")]
    fn boxed_contract(&self) -> Box<Bytes>;
}

/// Classic Akita base methods used by `Listing` (which has no `update` /
/// `updateAkitaDAOEscrow` ABI methods).
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        if tx::sender() != dao_wallet_address(self.akita_dao().value()) {
            puya_sdk::logged_err!("errNdao");
        }
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// Fee-generator base methods shared by `Meta` (factory contracts use `FactoryBase`).
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        if tx::sender() != dao_wallet_address(self.akita_dao().value()) {
            puya_sdk::logged_err!("errNdao");
        }
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().value();
        if tx::sender() != dao_wallet_address(dao) {
            puya_sdk::logged_err!("errNdao");
        }
        let updatePlugin = get_plugin_app_list(dao).update;
        if global::caller_application_id().0 != updatePlugin {
            puya_sdk::logged_err!("errIupg");
        }
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        if tx::sender() != dao_wallet_address(self.akita_dao().value()) {
            puya_sdk::logged_err!("errNdao");
        }
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// Shared factory base methods and helpers (`utils/base-contracts/factory.ts`), with method
/// declaration order matching the reference ARC-56 factory ABI order.
#[puya_sdk::contract]
pub trait FactoryBase: FactoryState {
    /// Chunk `index` (0..3) of the boxed child approval program; empty past the end.
    fn child_approval_chunk(&self, index: u64) -> Bytes {
        boxed_program_chunk(self.boxed_contract().key(), index)
    }

    /// Size in bytes of the boxed child approval program.
    fn child_approval_size(&self) -> u64 {
        boxed_program_size(self.boxed_contract().key())
    }

    /// Extra pages for a new child derived from the boxed program size, never below the legacy
    /// 3 extra pages.
    fn child_extra_pages(&self, clear_size: u64) -> u64 {
        self.child_extra_pages_at_least(clear_size, LEGACY_CHILD_EXTRA_PROGRAM_PAGES)
    }

    /// Extra pages for a new child derived from the boxed program size, never below
    /// `min_extra_pages`.
    fn child_extra_pages_at_least(&self, clear_size: u64, min_extra_pages: u64) -> u64 {
        program_extra_pages(self.child_approval_size(), clear_size, min_extra_pages)
    }

    /// Creator page MBR for a new child.
    fn child_pages_mbr(&self, clear_size: u64) -> u64 {
        program_pages_mbr(self.child_extra_pages(clear_size))
    }

    /// Pay `receiver` the refund computed by `released_refund` and return the amount.
    fn refund_released(
        &self,
        receiver: Address,
        recorded: u64,
        balance_before: u64,
        min_before: u64,
        forwarded: u64,
    ) -> u64 {
        let refund = released_refund(recorded, balance_before, min_before, forwarded);
        if refund > 0 {
            AbiPayment::new(receiver, refund).submit();
        }
        refund
    }

    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, version: String, size: u64) {
        let daoWalletId = get_dao_wallet_id(self.akita_dao().value());
        let authorized = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(daoWalletId).address()
        };
        if !authorized {
            puya_sdk::logged_err!("errNdao");
        }
        self.child_contract_version().set(version);
        if !self.boxed_contract().exists() {
            self.boxed_contract().create(size);
        } else {
            self.boxed_contract().resize(size);
        }
    }

    #[puya_sdk::method(name = "loadBoxedContract")]
    fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls = offset / 2032;
        let idx = tx::group_index() - expectedPreviousCalls - 1;
        let txn = Transaction::from_group_index(idx);
        if !(txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id() == AppId(global::current_application_id().0)
            && txn.num_app_args() == 3
            && txn.on_completion() == 0
            && txn.app_args(0) == SEL_FACTORY_INIT_BOXED()
            && txn.sender() == tx::sender())
        {
            puya_sdk::logged_err!("errIcor");
        }
        if !self.boxed_contract().exists() {
            puya_sdk::logged_err!("errCnst");
        }
        self.boxed_contract().replace(offset, data);
    }

    #[puya_sdk::method(name = "deleteBoxedContract")]
    fn delete_boxed_contract(&self) {
        if tx::sender() != dao_wallet_address(self.akita_dao().value()) {
            puya_sdk::logged_err!("errNdao");
        }
        self.boxed_contract().delete();
    }

    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akita_dao_escrow().value();
        let count = split_opt_in_count(
            self.akita_dao().value(),
            AppId(escrow.app).address(),
            asset,
        );
        if payment.receiver() != global::current_application_address() {
            puya_sdk::logged_err!("errIpmr");
        }
        if payment.amount() != global::asset_opt_in_min_balance() * (1 + count) {
            puya_sdk::logged_err!("errIpma");
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
        if count > 0 && escrow.name.len() != 0 {
            opt_akita_escrow_in_and_send(self.akita_dao().value(), escrow, asset, 0);
        }
    }

    #[puya_sdk::method(name = "optInCost", readonly)]
    fn opt_in_cost(&self, asset: u64) -> u64 {
        let count = split_opt_in_count(
            self.akita_dao().value(),
            AppId(self.akita_dao_escrow().value().app).address(),
            asset,
        );
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        if tx::sender() != dao_wallet_address(self.akita_dao().value()) {
            puya_sdk::logged_err!("errNdao");
        }
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().value();
        if tx::sender() != dao_wallet_address(dao) {
            puya_sdk::logged_err!("errNdao");
        }
        let updatePlugin = get_plugin_app_list(dao).update;
        if global::caller_application_id().0 != updatePlugin {
            puya_sdk::logged_err!("errIupg");
        }
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        if tx::sender() != dao_wallet_address(self.akita_dao().value()) {
            puya_sdk::logged_err!("errNdao");
        }
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// `optin` flow shared by `Listing` and `Auction`.
#[puya_sdk::contract]
pub trait ContractWithOptIn {
    #[puya_sdk::method(name = "optin")]
    fn optin(&self, payment: PaymentTransaction, asset: u64) {
        if tx::sender() != global::creator_address() {
            puya_sdk::logged_err!("errForb");
        }
        if payment.receiver() != global::current_application_address() {
            puya_sdk::logged_err!("errIpmr");
        }
        if payment.amount() != global::asset_opt_in_min_balance() {
            puya_sdk::logged_err!("errIpma");
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AbstractedAccountAbi {
    #[puya_sdk::method(name = "update")]
    fn update(&self, arg0: puya_sdk::String);
}

#[allow(dead_code, non_camel_case_types)]
struct AbstractedAccountAbiMarker;
impl AbstractedAccountAbi for AbstractedAccountAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_reclaim")]
    fn arc58_reclaim(&self, arg0: puya_sdk::String, arg1: puya_sdk::DynamicArray<(u64, u64, bool)>);
    #[puya_sdk::method(name = "arc58_getPlugins")]
    fn arc58_get_plugins(&self, arg0: puya_sdk::DynamicArray<(u64, puya_sdk::Address, puya_sdk::String)>) -> puya_sdk::DynamicArray<(u64, u8, u64, u64, puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64, u64)>, bool, bool, bool, bool, bool, u64, u64)>;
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

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowFactoryAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
    #[puya_sdk::method(name = "delete")]
    fn delete(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowFactoryAbiMarker;
impl EscrowFactoryAbi for EscrowFactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait FactoryAbi {
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: puya_sdk::String, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct FactoryAbiMarker;
impl FactoryAbi for FactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GateAbi {
    #[puya_sdk::method(name = "mustCheck")]
    fn must_check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "mustCheckFor")]
    fn must_check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
}

#[allow(dead_code, non_camel_case_types)]
struct GateAbiMarker;
impl GateAbi for GateAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ListingAbi {
    #[puya_sdk::method(name = "purchase")]
    fn purchase(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "purchaseAsa")]
    fn purchase_asa(&self, arg0: puya_sdk::gtxn::AssetTransferTxn, arg1: puya_sdk::Address, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "delist")]
    fn delist(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "optin")]
    fn optin(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: u64, arg1: bool, arg2: u64, arg3: u64, arg4: u64, arg5: puya_sdk::Address, arg6: (puya_sdk::Address, u64), arg7: puya_sdk::Address, arg8: u64, arg9: u64, arg10: puya_sdk::Address, arg11: puya_sdk::String, arg12: u64, arg13: (puya_sdk::String, u64), arg14: u64, arg15: puya_sdk::Address, arg16: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct ListingAbiMarker;
impl ListingAbi for ListingAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait MetaAbi {
    #[puya_sdk::method(name = "verifiedMustRead")]
    fn verified_must_read(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64, arg5: puya_sdk::String) -> puya_sdk::String;
}

#[allow(dead_code, non_camel_case_types)]
struct MetaAbiMarker;
impl MetaAbi for MetaAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PrizeBoxAbi {
    #[puya_sdk::method(name = "transfer")]
    fn transfer(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct PrizeBoxAbiMarker;
impl PrizeBoxAbi for PrizeBoxAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RevenueManagerAbi {
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::gtxn::PaymentTxn);
}

#[allow(dead_code, non_camel_case_types)]
struct RevenueManagerAbiMarker;
impl RevenueManagerAbi for RevenueManagerAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RewardsAbi {
    #[puya_sdk::method(name = "createInstantDisbursement")]
    fn create_instant_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg4: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "createInstantAsaDisbursement")]
    fn create_instant_asa_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg5: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct RewardsAbiMarker;
impl RewardsAbi for RewardsAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SocialAbi {
    #[puya_sdk::method(name = "getUserImpact")]
    fn get_user_impact(&self, arg0: puya_sdk::Address) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct SocialAbiMarker;
impl SocialAbi for SocialAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SunsetAbi {
    #[puya_sdk::method(name = "delete")]
    fn delete(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "deleteBoxes")]
    fn delete_boxes(&self, arg0: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "closeOut")]
    fn close_out(&self, arg0: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "deleteAssets")]
    fn delete_assets(&self, arg0: puya_sdk::DynamicArray<u64>);
    #[puya_sdk::method(name = "deleteEscrows")]
    fn delete_escrows(&self, arg0: u64, arg1: puya_sdk::DynamicArray<u64>);
}

#[allow(dead_code, non_camel_case_types)]
struct SunsetAbiMarker;
impl SunsetAbi for SunsetAbiMarker {}

