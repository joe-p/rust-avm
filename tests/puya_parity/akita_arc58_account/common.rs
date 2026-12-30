//! Shared constants, ARC-4 types, cross-contract selectors and helpers for the Akita ARC-58
//! account contract ports (`arc58/account/*.algo.ts` and their shared base contracts).

#![allow(dead_code)]
#![allow(non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, DynamicArray, FixedBytes, OnCompletion, String,
    TxnType, assert, global, intrinsics, itxn, ops,
};

// ============================================================================
// Constants (`arc58/account/constants.ts`, `escrow/constants.ts`, `utils/constants/index.ts`)
// ============================================================================

pub const MAX_INNER_TXN_COUNT: u64 = 256;
pub const MAX_OUTER_TXN_COUNT: u64 = 16;

pub const ABSTRACT_ACCOUNT_NUM_GLOBAL_BYTES: u64 = 30;
pub const ABSTRACT_ACCOUNT_NUM_GLOBAL_UINTS: u64 = 12;

pub const METHOD_RESTRICTION_BYTE_LENGTH: u64 = 20;

pub const MIN_PLUGIN_MBR: u64 = 38_900;
pub const MIN_NAMED_PLUGIN_MBR: u64 = 20_500;
pub const MIN_ESCROWS_MBR: u64 =19_300;
pub const MIN_ESCROW_REFS_MBR: u64 = 6_100;
pub const MIN_DEFAULT_ESCROW_MBR: u64 = 20_500;
pub const MIN_ALLOWANCE_MBR: u64 = 27_700;
pub const MIN_EXECUTIONS_MBR: u64 = 23_700;
pub const MIN_DOMAIN_KEYS_MBR: u64 = 15_700;

pub const NEW_COST_FOR_ARC58: u64 = 150_000;
pub const ARC58_WALLET_IDS_BY_ACCOUNTS_MBR: u64 = 12_100;

pub const BOX_COST_PER_BYTE: u64 = 400;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4_096;
pub const MAX_PROGRAM_TOTAL_PAGES: u64 = 8;
pub const LEGACY_CHILD_EXTRA_PROGRAM_PAGES: u64 = 3;

pub const FACTORY_GLOBAL_STATE_MAX_BYTES: u64 = 56;
pub const FACTORY_GLOBAL_STATE_MAX_UINTS: u64 = 8;

pub const REWARDS_MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const REWARDS_USER_ALLOCATION_MBR: u64 = 25_300;

pub const THIRTY_DAYS: u64 = 2_592_000;
pub const DIVISOR: u64 = 100_000;

// AbstractedAccount global-state keys
pub const KEY_VERSION: &[u8] = b"version";
pub const KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const KEY_ADMIN: &[u8] = b"admin";
pub const KEY_DOMAIN: &[u8] = b"domain";
pub const KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";
pub const KEY_NICKNAME: &[u8] = b"nickname";
pub const KEY_AVATAR: &[u8] = b"avatar";
pub const KEY_BANNER: &[u8] = b"banner";
pub const KEY_BIO: &[u8] = b"bio";
pub const KEY_LAST_USER_INTERACTION: &[u8] = b"last_user_interaction";
pub const KEY_LAST_CHANGE: &[u8] = b"last_change";
pub const KEY_SPENDING_ADDRESS: &[u8] = b"spending_address";
pub const KEY_CURRENT_PLUGIN: &[u8] = b"current_plugin";
pub const KEY_REKEY_INDEX: &[u8] = b"rekey_index";
pub const KEY_ESCROW_FACTORY: &[u8] = b"escrow_factory";
pub const KEY_FACTORY_APP: &[u8] = b"factory_app";
pub const KEY_REVOCATION: &[u8] = b"revocation";
pub const KEY_REFERRER: &[u8] = b"referrer";
pub const KEY_UPDATE_SETTINGS: &[u8] = b"update_settings";
pub const KEY_SALT: &[u8] = b"salt";

// Factory extra state
pub const KEY_AKITA_ESCROW: &[u8] = b"akita_escrow";
pub const KEY_CHILD_CONTRACT_VERSION: &[u8] = b"child_contract_version";
pub const KEY_BOXED_CONTRACT: &[u8] = b"bc";

// AbstractedAccount box prefixes
pub const PREFIX_PLUGINS: &[u8] = b"p";
pub const PREFIX_NAMED_PLUGINS: &[u8] = b"n";
pub const PREFIX_ESCROWS: &[u8] = b"e";
pub const PREFIX_ALLOWANCES: &[u8] = b"a";
pub const PREFIX_DOMAIN_KEYS: &[u8] = b"d";
pub const PREFIX_EXECUTIONS: &[u8] = b"x";
pub const PREFIX_ESCROW_REFS: &[u8] = b"r";
pub const PREFIX_DEFAULT_ESCROWS: &[u8] = b"g";

// DAO global-state keys / offsets (`arc58/dao/constants.ts`)
pub const KEY_WALLET: &[u8] = b"wallet";
pub const KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const KEY_WALLET_FEES: &[u8] = b"wallet_fees";

// Delegation / caller / allowance enums
pub const DELEGATION_TYPE_OTHER: u8 = 0;
pub const DELEGATION_TYPE_SELF: u8 = 1;
pub const DELEGATION_TYPE_AGENT: u8 = 2;
pub const CALLER_TYPE_OTHER: u64 = 0;
pub const CALLER_TYPE_GLOBAL: u64 = 1;
pub const CALLER_TYPE_ADMIN: u64 = 2;
pub const SPEND_ALLOWANCE_TYPE_FLAT: u8 = 1;
pub const SPEND_ALLOWANCE_TYPE_WINDOW: u8 = 2;
pub const SPEND_ALLOWANCE_TYPE_DRIP: u8 = 3;

// AbstractedAccount approval/clear constants (compileArc4(AbstractedAccount) in the reference
// factory; the clear program is `#pragma version 13; pushint 1; return`).
pub const ABSTRACTED_ACCOUNT_CLEAR_PROGRAM: [u8; 4] = [0x0d, 0x81, 0x01, 0x43];
pub const ABSTRACTED_ACCOUNT_CLEAR_LEN: u64 = 4;
pub const ABSTRACTED_ACCOUNT_GLOBAL_UINTS: u64 = 12;
pub const ABSTRACTED_ACCOUNT_GLOBAL_BYTES: u64 = 30;

// ============================================================================
// ARC-65 error codes (`arc58/account/errors.ts`, `utils/errors.ts`, root `errors.ts`)
// ============================================================================

pub const ERR_ADMIN_ONLY: &str = "errAdmn";
pub const ERR_FORBIDDEN: &str = "errForb";
pub const ERR_ADMIN_CANNOT_BE_CONTROLLED: &str = "errAcbc";
pub const ERR_ESCROW_CANNOT_BE_REGULAR_ACCOUNT: &str = "errEcra";
pub const ERR_CANNOT_DEFAULT_TO_ESCROW_WITH_REGULAR_ACCOUNT: &str = "errCdes";
pub const ERR_SENDER_MUST_BE_ADMIN_OR_CONTROLLED_ADDRESS: &str = "errSadm";
pub const ERR_SENDER_MUST_BE_ADMIN_PLUGIN: &str = "errSmap";
pub const ERR_ONLY_CREATOR_CAN_REKEY: &str = "errOccr";
pub const ERR_ONLY_APPS: &str = "errOapp";
pub const ERR_ONLY_WALLET_OR_PLUGIN: &str = "errOwop";
pub const ERR_ONLY_FACTORY_CAN_DELETE: &str = "errOfcd";
pub const ERR_FACTORY_UPDATES_NOT_ALLOWED: &str = "errFuna";

pub const ERR_ONLY_ADMIN_CAN_UPDATE: &str = "errOacu";
pub const ERR_ONLY_ADMIN_CAN_REKEY: &str = "errOack";
pub const ERR_ONLY_ADMIN_CAN_ADD_PLUGIN: &str = "errOaap";
pub const ERR_ONLY_ADMIN_CAN_ADD_METHOD_RESTRICTION: &str = "errOamr";
pub const ERR_ONLY_ADMIN_OR_REVOCATION_APP_CAN_REMOVE_PLUGIN: &str = "errOarp";
pub const ERR_ONLY_ADMIN_OR_REVOCATION_APP_CAN_REMOVE_METHOD_RESTRICTION: &str = "errOarm";
pub const ERR_ONLY_ADMIN_OR_REVOCATION_APP_CAN_REMOVE_ALLOWANCE: &str = "errOara";

pub const ERR_BAD_DEPLOYER: &str = "errBdep";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";
pub const ERR_WALLET_ALREADY_SETUP: &str = "errWsup";

pub const ERR_PLUGIN_DOES_NOT_EXIST: &str = "errNplg";
pub const ERR_PLUGIN_ALREADY_EXISTS: &str = "errEplg";
pub const ERR_NAMED_PLUGIN_ALREADY_EXISTS: &str = "errEnpl";
pub const ERR_PLUGIN_EXPIRED: &str = "errPexp";
pub const ERR_PLUGIN_ON_COOLDOWN: &str = "errPcld";
pub const ERR_INVALID_PLUGIN_CALL: &str = "errIpcl";
pub const ERR_SENDER_NOT_ALLOWED_TO_CALL_PLUGIN: &str = "errSnap";
pub const ERR_PLUGIN_DOES_NOT_CONTROL_WALLET: &str = "errPdcw";
pub const ERR_PLUGIN_DOES_NOT_HAVE_ADMIN_PRIVILEGES: &str = "errPdap";
pub const ERR_ADMIN_PLUGINS_CANNOT_USE_ESCROWS: &str = "errApne";
pub const ERR_ZERO_ADDRESS_DELEGATION_TYPE: &str = "errZadt";
pub const ERR_USING_EXECUTION_KEY_REQUIRES_GLOBAL: &str = "errUekg";

pub const ERR_METHOD_DOES_NOT_EXIST: &str = "errNmth";
pub const ERR_METHOD_ALREADY_EXISTS: &str = "errEmth";
pub const ERR_METHOD_ON_COOLDOWN: &str = "errMcld";
pub const ERR_INVALID_METHOD_SIGNATURE_LENGTH: &str = "errImsl";
pub const ERR_MALFORMED_OFFSETS: &str = "errMoff";

pub const ERR_MISSING_REKEY_BACK: &str = "errNrkb";
pub const ERR_CANNOT_CALL_OTHER_APPS_DURING_REKEY: &str = "errCcor";
pub const ERR_INVALID_ONCOMPLETE: &str = "errIocn";
pub const ERR_INVALID_PLUGIN_VERSION: &str = "errIplv";
pub const ERR_INVALID_SENDER_ARG: &str = "errIsag";
pub const ERR_INVALID_SENDER_VALUE: &str = "errIsvl";
pub const ERR_AUTH_ADDR_MISMATCH: &str = "errAuam";

pub const ERR_EXECUTION_KEY_NOT_FOUND: &str = "errNexk";
pub const ERR_EXECUTION_NOT_READY: &str = "errExnr";
pub const ERR_EXECUTION_EXPIRED: &str = "errExxp";
pub const ERR_GROUP_NOT_FOUND: &str = "errNgrp";
pub const ERR_EXECUTION_KEY_UPDATE_MUST_MATCH_FIRST_VALID: &str = "errEkfv";
pub const ERR_EXECUTION_KEY_UPDATE_MUST_MATCH_LAST_VALID: &str = "errEklv";

pub const ERR_ESCROW_LOCKED: &str = "errEscl";
pub const ERR_ESCROW_IN_USE: &str = "errEuse";
pub const ERR_ESCROW_ALREADY_EXISTS: &str = "errEesc";
pub const ERR_ESCROW_NAME_REQUIRED: &str = "errEnrq";
pub const ERR_ESCROW_DOES_NOT_EXIST: &str = "errNesc";
pub const ERR_WRONG_ESCROW_FOR_OPERATION: &str = "errWesc";
pub const ERR_ESCROW_REQUIRED_TO_BE_SET_AS_DEFAULT: &str = "errErsd";
pub const ERR_NOT_FROZEN: &str = "errNfrz";

pub const ERR_ALLOWANCE_ALREADY_EXISTS: &str = "errEalw";
pub const ERR_ALLOWANCE_DOES_NOT_EXIST: &str = "errNalw";
pub const ERR_ALLOWANCE_EXCEEDED: &str = "errAlex";
pub const ERR_INVALID_ALLOWANCE_TYPE: &str = "errIalt";
pub const ERR_INVALID_ALLOWANCE_INTERVAL: &str = "errIali";

pub const ERR_DOMAIN_MUST_BE_LONGER_THAN_ZERO: &str = "errDml0";
pub const ERR_DOMAIN_KEY_DOES_NOT_EXIST: &str = "errNdmk";

pub const ERR_INVALID_PAYMENT: &str = "errIpay";
pub const ERR_COVER_FEES_REQUIRES_CALLER: &str = "errCfgl";
pub const ERR_CONTROLLED_ADDRESS_NOT_PROVEN: &str = "errCnap";
pub const ERR_NOT_A_WALLET: &str = "errNwal";

pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_PAYMENT_AMOUNT: &str = "errIpma";
pub const ERR_INVALID_PAYMENT_RECEIVER: &str = "errIpmr";
pub const ERR_INVALID_PERCENTAGE: &str = "errIpct";
pub const ERR_CONTRACT_NOT_SET: &str = "errCnst";
pub const ERR_INVALID_CALL_ORDER: &str = "errIcor";
pub const ERR_PROGRAM_TOO_LARGE: &str = "errPtlg";

// ============================================================================
// ARC-4 structs
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MethodRestriction {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MethodInfo {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
    pub lastCalled: u64,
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
pub struct PluginInfo {
    pub escrow: u64,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: DynamicArray<MethodInfo>,
    pub admin: bool,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub lastCalled: u64,
    pub start: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowInfo {
    pub id: u64,
    pub address: Address,
    pub locked: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AllowanceKey {
    pub escrow: String,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AllowanceInfo {
    pub r#type: u8,
    pub max: u64,
    pub amount: u64,
    pub spent: u64,
    pub interval: u64,
    pub last: u64,
    pub start: u64,
    pub useRounds: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AddAllowanceInfo {
    pub asset: u64,
    pub r#type: u8,
    pub amount: u64,
    pub max: u64,
    pub interval: u64,
    pub useRounds: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FundsRequest {
    pub asset: u64,
    pub amount: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ExecutionInfo {
    pub groups: DynamicArray<FixedBytes<32>>,
    pub firstValid: u64,
    pub lastValid: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowReclaim {
    pub asset: u64,
    pub amount: u64,
    pub closeOut: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FactoryUpdateSettings {
    pub allowed: bool,
    pub automatic: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginInstall {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub admin: bool,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: DynamicArray<MethodRestriction>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub defaultToEscrow: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AbstractAccountBoxMBRData {
    pub plugins: u64,
    pub namedPlugins: u64,
    pub escrows: u64,
    pub allowances: u64,
    pub executions: u64,
    pub domainKeys: u64,
    pub escrowExists: bool,
    pub newEscrowMintCost: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: String,
    pub app: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WalletFees {
    pub createFee: u64,
    pub referrerPercentage: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct UserAllocation {
    pub address: Address,
    pub amount: u64,
}

// ============================================================================
// Cross-contract method selectors
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_CREATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorAbiMarker as SelectorAbi>::create)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_UPDATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorAbiMarker as SelectorAbi>::update)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_SET_BIO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorAbiMarker as SelectorAbi>::set_bio)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_REKEY_TO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_rekey_to)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_CHANGE_ADMIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_change_admin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_ADD_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_add_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_REMOVE_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_remove_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_REKEY_TO_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_rekey_to_plugin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_VERIFY_AUTH() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_verify_auth_address)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_GET_ESCROWS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58SelectorAbiMarker as Arc58SelectorAbi>::arc58_get_escrows)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_INIT_BOXED_CONTRACT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorAbiMarker as SelectorAbi>::init_boxed_contract)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_ESCROW_FACTORY_NEW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorEscrowFactoryAbiMarker as SelectorEscrowFactoryAbi>::new)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_ESCROW_FACTORY_REGISTER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorEscrowFactoryAbiMarker as SelectorEscrowFactoryAbi>::register)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_ESCROW_FACTORY_EXISTS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorEscrowFactoryAbiMarker as SelectorEscrowFactoryAbi>::exists)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_ESCROW_FACTORY_DELETE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorEscrowFactoryAbiMarker as SelectorEscrowFactoryAbi>::delete)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_STAKING_GET_ESCROW_INFO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorStakingAbiMarker as SelectorStakingAbi>::get_escrow_info)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_REWARDS_CREATE_INSTANT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SelectorRewardsAbiMarker as SelectorRewardsAbi>::create_instant_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SELECTOR_REVENUE_MANAGER_OPTIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaArc58AccountCommonAbiMarker as AkitaArc58AccountCommonAbi>::opt_in)
}

// `global GroupID` (not wrapped by puya-sdk's public modules).
#[puya_sdk::intrinsic("global_group_id")]
pub fn global_group_id() -> Bytes {
    unreachable!()
}

// ============================================================================
// Generic AVM/global/box helpers
// ============================================================================

#[inline(always)]
pub fn arg<T: Arc4Codec>(value: T) {
    itxn::field_application_args(value.arc4_encode());
}

#[inline(always)]
pub fn account_auth_address(account: Address) -> Address {
    let (addr, exists) = intrinsics::acct_params_auth_addr(account);
    assert(exists);
    addr
}

#[inline(always)]
pub fn account_balance(account: Address) -> u64 {
    intrinsics::acct_params_balance(account).0
}

#[inline(always)]
pub fn asset_balance(account: Address, asset: AssetId) -> (u64, bool) {
    intrinsics::asset_holding_balance(account, asset)
}

#[inline(always)]
pub fn app_global_u64_checked(dao: u64, key: &[u8]) -> u64 {
    let (v, exists) = intrinsics::app_global_get_ex_u64(dao, Bytes::from_slice(key));
    assert(exists);
    v
}

#[inline(always)]
pub fn app_global_bytes_ignore_ex(dao: u64, key: &[u8]) -> Bytes {
    intrinsics::app_global_get_ex_bytes(dao, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn app_global_u64_ignore_ex(dao: u64, key: &[u8]) -> u64 {
    intrinsics::app_global_get_ex_u64(dao, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn get_dao_wallet_id(dao: u64) -> u64 {
    app_global_u64_ignore_ex(dao, KEY_WALLET)
}

#[inline(always)]
pub fn get_wallet_fees(dao: u64) -> WalletFees {
    let raw = app_global_bytes_ignore_ex(dao, KEY_WALLET_FEES);
    WalletFees {
        createFee: raw.extract_u64(0),
        referrerPercentage: raw.extract_u64(8),
    }
}

#[inline(always)]
pub fn get_akita_app_staking(dao: u64) -> u64 {
    app_global_bytes_ignore_ex(dao, KEY_AKITA_APP_LIST).extract_u64(0)
}

#[inline(always)]
pub fn get_akita_app_rewards(dao: u64) -> u64 {
    app_global_bytes_ignore_ex(dao, KEY_AKITA_APP_LIST).extract_u64(8)
}

#[inline(always)]
pub fn get_plugin_app_revenue_manager(dao: u64) -> u64 {
    app_global_bytes_ignore_ex(dao, KEY_PLUGIN_APP_LIST).extract_u64(8)
}

#[inline(always)]
pub fn get_plugin_app_update(dao: u64) -> u64 {
    app_global_bytes_ignore_ex(dao, KEY_PLUGIN_APP_LIST).extract_u64(16)
}

#[inline(always)]
pub fn split_opt_in_count(_dao: u64, escrow: Address, asset: AssetId) -> u64 {
    if intrinsics::asset_holding_balance(escrow, asset).1 {
        0
    } else {
        1
    }
}

#[inline(always)]
pub fn calc_percent(a: u64, p: u64) -> u64 {
    assert(p <= DIVISOR);
    let (hi, lo) = ops::mulw(a, p);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, DIVISOR);
    assert(q_hi == 0);
    q_lo
}

// ============================================================================
// MBR helpers
// ============================================================================

#[inline(always)]
pub fn calc_bcpb(len: u64) -> u64 {
    BOX_COST_PER_BYTE * len
}

#[inline(always)]
pub fn plugins_mbr(escrow: String, method_count: u64) -> u64 {
    MIN_PLUGIN_MBR + calc_bcpb((METHOD_RESTRICTION_BYTE_LENGTH * method_count) + escrow.len())
}

#[inline(always)]
pub fn named_plugins_mbr(name: String, key_escrow: String) -> u64 {
    MIN_NAMED_PLUGIN_MBR + calc_bcpb(name.len() + key_escrow.len())
}

#[inline(always)]
pub fn escrows_mbr(escrow: String) -> u64 {
    MIN_ESCROWS_MBR + calc_bcpb(escrow.len())
}

#[inline(always)]
pub fn escrow_refs_mbr(escrow: String) -> u64 {
    MIN_ESCROW_REFS_MBR + calc_bcpb(escrow.len())
}

#[inline(always)]
pub fn default_escrow_mbr(escrow: String) -> u64 {
    MIN_DEFAULT_ESCROW_MBR + calc_bcpb(escrow.len())
}

#[inline(always)]
pub fn allowances_mbr(escrow: String) -> u64 {
    MIN_ALLOWANCE_MBR + calc_bcpb(escrow.len())
}

#[inline(always)]
pub fn executions_mbr(groups: u64) -> u64 {
    MIN_EXECUTIONS_MBR + calc_bcpb(groups * 32)
}

#[inline(always)]
pub fn domain_keys_mbr(domain: String) -> u64 {
    MIN_DOMAIN_KEYS_MBR + calc_bcpb(domain.len())
}

#[inline(always)]
pub fn program_pages(approval_size: u64, clear_size: u64) -> u64 {
    let pages = (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE;
    puya_sdk::logged_assert!(pages <= MAX_PROGRAM_TOTAL_PAGES, "errPtlg");
    pages
}

#[inline(always)]
pub fn program_extra_pages(approval_size: u64, clear_size: u64, min_extra_pages: u64) -> u64 {
    let pages = program_pages(approval_size, clear_size);
    let extra = if pages > 0 { pages - 1 } else { 0 };
    if extra > min_extra_pages {
        extra
    } else {
        min_extra_pages
    }
}

#[inline(always)]
pub fn program_pages_mbr(extra_pages: u64) -> u64 {
    MIN_PROGRAM_PAGES * (1 + extra_pages)
}

#[inline(always)]
pub fn extra_pages_to_grow(app: u64, approval_size: u64, clear_size: u64) -> u64 {
    let needed = program_extra_pages(approval_size, clear_size, 0);
    let (current, _) = intrinsics::app_params_extra_program_pages(AppId(app));
    if needed > current { needed } else { 0 }
}

// ============================================================================
// DAO-fee / referral helpers (`utils/functions.ts`)
// ============================================================================

#[inline(always)]
pub fn cost_instant_disbursement(dao: u64, asset: u64, allocations_length: u64) -> u64 {
    let rewards_app = get_akita_app_rewards(dao);
    let mut cost = REWARDS_MIN_DISBURSEMENTS_MBR + REWARDS_USER_ALLOCATION_MBR * allocations_length;
    if asset != 0
        && !intrinsics::asset_holding_balance(
            AppId(rewards_app).address(),
            AssetId(asset),
        )
        .1
    {
        cost += global::asset_opt_in_min_balance();
    }
    cost
}

pub fn create_instant_disbursement(
    dao: u64,
    asset: u64,
    time_to_unlock: u64,
    expiration: u64,
    allocations: DynamicArray<UserAllocation>,
    sum: u64,
    close_out: bool,
    reclaim_to: Address,
) -> (u64, u64) {
    assert(asset != 0 || close_out == false);
    let rewards_app = get_akita_app_rewards(dao);
    let mbr = REWARDS_MIN_DISBURSEMENTS_MBR + REWARDS_USER_ALLOCATION_MBR * allocations.len();
    let cost = mbr;
    // The only reachable path from this contract uses ALGO (asset 0).
    assert(asset == 0);
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(AppId(rewards_app).address());
    itxn::field_amount(mbr + sum);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(rewards_app));
    itxn::field_application_args(SELECTOR_REWARDS_CREATE_INSTANT());
    arg(time_to_unlock);
    arg(expiration);
    arg(allocations);
    arg(reclaim_to);
    itxn::field_fee(0);
    itxn::submit();
    let id = arc4::abi_return::<u64>();
    (id, cost)
}

pub fn send_referral_payment_to(
    dao: u64,
    referrer: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> (u64, u64) {
    if amount > 0 && referrer != global::zero_address() {
        let fees = get_wallet_fees(dao);
        let mut referral_fee = calc_percent(amount, fees.referrerPercentage);
        if referral_fee == 0 && amount > 0 {
            referral_fee = 1;
        }
        let mut allocations = DynamicArray::<UserAllocation>::new();
        allocations.push(UserAllocation {
            address: referrer,
            amount: referral_fee,
        });
        let ts = global::latest_timestamp();
        let (_id, referral_mbr) = create_instant_disbursement(
            dao,
            asset,
            ts,
            ts + THIRTY_DAYS,
            allocations,
            referral_fee,
            false,
            reclaim_to,
        );
        return (amount - referral_fee, referral_mbr);
    }
    (amount, 0)
}

// ============================================================================
// Misc contract helpers
// ============================================================================

#[inline(always)]
pub fn get_spending_account(wallet: u64) -> Address {
    let raw = app_global_bytes_ignore_ex(wallet, KEY_SPENDING_ADDRESS);
    Address::from_bytes_unchecked(raw)
}

#[inline(always)]
pub fn rekey_address(rekey_back: bool, wallet: u64) -> Address {
    if !rekey_back {
        global::zero_address()
    } else {
        AppId(wallet).address()
    }
}

#[inline(always)]
pub fn empty_plugin_info() -> PluginInfo {
    PluginInfo {
        escrow: 0,
        delegationType: 0,
        lastValid: 0,
        cooldown: 0,
        methods: DynamicArray::<MethodInfo>::new(),
        admin: false,
        useRounds: false,
        useExecutionKey: false,
        coverFees: false,
        canReclaim: false,
        lastCalled: 0,
        start: 0,
    }
}

#[inline(always)]
pub fn empty_escrow_info() -> EscrowInfo {
    EscrowInfo {
        id: 0,
        address: global::zero_address(),
        locked: false,
    }
}

#[inline(always)]
pub fn empty_allowance_info() -> AllowanceInfo {
    AllowanceInfo {
        r#type: 0,
        max: 0,
        amount: 0,
        spent: 0,
        interval: 0,
        last: 0,
        start: 0,
        useRounds: false,
    }
}

#[inline(always)]
pub fn empty_execution_info() -> ExecutionInfo {
    ExecutionInfo {
        groups: DynamicArray::<FixedBytes<32>>::new(),
        firstValid: 0,
        lastValid: 0,
    }
}

#[inline(always)]
pub fn min_on_completion_noop(on_completion: u64) -> bool {
    on_completion == OnCompletion::NoOp as u64
}

#[inline(always)]
pub fn box_exists(key: &[u8]) -> bool {
    intrinsics::box_len(Bytes::from_slice(key)).1
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaArc58AccountCommonAbi {
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::gtxn::PaymentTxn);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaArc58AccountCommonAbiMarker;
impl AkitaArc58AccountCommonAbi for AkitaArc58AccountCommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58SelectorAbi {
    #[puya_sdk::method(name = "arc58_rekeyTo")]
    fn arc58_rekey_to(&self, arg0: puya_sdk::Address, arg1: bool);
    #[puya_sdk::method(name = "arc58_changeAdmin")]
    fn arc58_change_admin(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "arc58_addPlugin")]
    fn arc58_add_plugin(&self, arg0: u64, arg1: puya_sdk::Address, arg2: puya_sdk::String, arg3: bool, arg4: u8, arg5: u64, arg6: u64, arg7: puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64)>, arg8: bool, arg9: bool, arg10: bool, arg11: bool, arg12: bool);
    #[puya_sdk::method(name = "arc58_removePlugin")]
    fn arc58_remove_plugin(&self, arg0: u64, arg1: puya_sdk::Address, arg2: puya_sdk::String);
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "arc58_verifyAuthAddress")]
    fn arc58_verify_auth_address(&self);
    #[puya_sdk::method(name = "arc58_getEscrows")]
    fn arc58_get_escrows(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, puya_sdk::Address, bool)>;
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58SelectorAbiMarker;
impl Arc58SelectorAbi for Arc58SelectorAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SelectorAbi {
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: puya_sdk::String, arg1: u64, arg2: puya_sdk::Address, arg3: puya_sdk::Address, arg4: puya_sdk::String, arg5: u64, arg6: u64, arg7: puya_sdk::String, arg8: puya_sdk::Address, arg9: puya_sdk::FixedBytes<32>, arg10: bool);
    #[puya_sdk::method(name = "update")]
    fn update(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "setBio")]
    fn set_bio(&self, arg0: puya_sdk::String);
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: puya_sdk::String, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct SelectorAbiMarker;
impl SelectorAbi for SelectorAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SelectorEscrowFactoryAbi {
    #[puya_sdk::method(name = "new")]
    fn new(&self, arg0: puya_sdk::gtxn::PaymentTxn) -> u64;
    #[puya_sdk::method(name = "register")]
    fn register(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "exists")]
    fn exists(&self, arg0: puya_sdk::Address) -> bool;
    #[puya_sdk::method(name = "delete")]
    fn delete(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct SelectorEscrowFactoryAbiMarker;
impl SelectorEscrowFactoryAbi for SelectorEscrowFactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SelectorRewardsAbi {
    #[puya_sdk::method(name = "createInstantDisbursement")]
    fn create_instant_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg4: puya_sdk::Address) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct SelectorRewardsAbiMarker;
impl SelectorRewardsAbi for SelectorRewardsAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SelectorStakingAbi {
    #[puya_sdk::method(name = "getEscrowInfo")]
    fn get_escrow_info(&self, arg0: puya_sdk::Address, arg1: u64) -> (u64, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct SelectorStakingAbiMarker;
impl SelectorStakingAbi for SelectorStakingAbiMarker {}

