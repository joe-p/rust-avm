//! Constants, ARC-4 structs, DAO/wallet/gate/rewards helpers and shared base behavior for the
//! Akita `Subscriptions` port (`smart_contracts/subscriptions/*` and shared `utils/*`).

#![allow(dead_code)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Bytes, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, assert, global, intrinsics, itxn, ops, selector, tx,
};

// --- Subscriptions box prefixes -------------------------------------------------------------

pub const SUBSCRIPTIONS_BOX_PREFIX_SUBSCRIPTIONS: &[u8] = b"s";
pub const SUBSCRIPTIONS_BOX_PREFIX_SUBSCRIPTIONS_LIST: &[u8] = b"l";
pub const SUBSCRIPTIONS_BOX_PREFIX_SERVICES: &[u8] = b"o";
pub const SUBSCRIPTIONS_BOX_PREFIX_SERVICES_LIST: &[u8] = b"m";
pub const SUBSCRIPTIONS_BOX_PREFIX_BLOCKS: &[u8] = b"b";
pub const SUBSCRIPTIONS_BOX_PREFIX_PASSES: &[u8] = b"p";
pub const SUBSCRIPTIONS_BOX_PREFIX_PRINCIPALS: &[u8] = b"i";
pub const SUBSCRIPTIONS_BOX_PREFIX_FEATURED: &[u8] = b"f";

// --- MBR constants --------------------------------------------------------------------------

pub const SUBSCRIPTIONS_MBR: u64 = 60_500;
pub const SUBSCRIPTIONS_LIST_MBR: u64 = 18_900;
pub const SERVICES_MBR: u64 = 1_378_900;
pub const SERVICES_LIST_MBR: u64 = 18_900;
pub const BLOCKS_MBR: u64 = 15_700;
pub const MIN_PASSES_MBR: u64 = 18_900;
pub const LEGACY_PASSES_MBR: u64 = 418_900;
pub const SUBSCRIPTION_PRINCIPAL_MBR: u64 = 34_900;
pub const FEATURED_SERVICE_MBR: u64 = 18_900;
pub const PAYER_RECORD_MBR: u64 = 28_500;
pub const PAYER_BOX_PREFIX: &[u8] = b"$";
pub const BOX_COST_PER_BYTE: u64 = 400;
pub const ACCOUNT_LENGTH: u64 = 32;
pub const MAX_PASSES: u64 = 5;

pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;
pub const THIRTY_DAYS: u64 = 2_592_000;

pub const MIN_AMOUNT: u64 = 4;
pub const MIN_INTERVAL: u64 = 60;
pub const MAX_TITLE_LENGTH: u64 = 128;
pub const MAX_DESCRIPTION_LENGTH: u64 = 3151;
pub const MAX_DESCRIPTION_CHUNK_SIZE: u64 = 2034;

pub const DIVISOR: u64 = 100_000;
pub const CALLER_TYPE_GLOBAL: u64 = 1;

pub const SERVICE_STATUS_NONE: u8 = 0;
pub const SERVICE_STATUS_DRAFT: u8 = 10;
pub const SERVICE_STATUS_ACTIVE: u8 = 20;
pub const SERVICE_STATUS_PAUSED: u8 = 30;
pub const SERVICE_STATUS_SHUTDOWN: u8 = 40;

pub const HIGHLIGHT_MESSAGE_NONE: u8 = 0;

// --- Global state keys ----------------------------------------------------------------------

pub const GS_KEY_VERSION: &[u8] = b"version";
pub const GS_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const GS_KEY_AKITA_ESCROW: &[u8] = b"akita_escrow";
pub const GS_KEY_PASSES_REPRICED_AT: &[u8] = b"passes_repriced_at";

// AkitaDAO / AbstractedAccount global-state keys
pub const DAO_KEY_WALLET: &[u8] = b"wallet";
pub const DAO_KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const DAO_KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const DAO_KEY_OTHER_APP_LIST: &[u8] = b"oal";
pub const DAO_KEY_WALLET_FEES: &[u8] = b"wallet_fees";
pub const DAO_KEY_SUBSCRIPTION_FEES: &[u8] = b"subscription_fees";
pub const WALLET_KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";
pub const WALLET_KEY_SPENDING_ADDRESS: &[u8] = b"spending_address";
pub const WALLET_KEY_REFERRER: &[u8] = b"referrer";

// --- ARC-65 error codes ---------------------------------------------------------------------

pub const ERR_PLUGIN_NOT_AUTH_ADDR: &str = "errNath";
pub const ERR_ALREADY_OPTED_IN: &str = "errAopt";
pub const ERR_BLOCKED: &str = "errBlkd";
pub const ERR_ASA_MISMATCH: &str = "errAsam";
pub const ERR_FAILED_GATE: &str = "errFgte";
pub const ERR_INVALID_ASSET_AMOUNT: &str = "errIaam";
pub const ERR_INVALID_ASSET_RECEIVER: &str = "errIare";
pub const ERR_NOT_OPTED_IN: &str = "errNopt";
pub const ERR_INVALID_PAYMENT: &str = "errIpay";
pub const ERR_INVALID_TRANSFER: &str = "errIxfr";
pub const ERR_INVALID_PAYMENT_AMOUNT: &str = "errIpma";
pub const ERR_INVALID_PAYMENT_RECEIVER: &str = "errIpmr";
pub const ERR_INVALID_PAYMENT_SENDER: &str = "errIpms";
pub const ERR_INVALID_ASSET: &str = "errIast";
pub const ERR_INVALID_WALLET: &str = "errIwlt";
pub const ERR_CLAWBACK_FORBIDDEN: &str = "errNclw";
pub const ERR_CLOSE_FORBIDDEN: &str = "errNcls";
pub const ERR_REKEY_FORBIDDEN: &str = "errNrky";
pub const ERR_INVALID_PERCENTAGE: &str = "errIpct";
pub const ERR_CANNOT_CLOSE_OUT_OF_ALGO_FORBIDDEN: &str = "errNcca";
pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";
pub const ERR_ESCROW_DOES_NOT_EXIST: &str = "errNesc";
pub const ERR_WRONG_ESCROW_FOR_OPERATION: &str = "errWesc";
pub const ERR_HAS_GATE: &str = "errHgte";

// subscriptions/errors.ts
pub const ERR_MIN_AMOUNT_IS_THREE: &str = "errMamt";
pub const ERR_MIN_INTERVAL_IS_SIXTY: &str = "errMinv";
pub const ERR_MAX_PASSES_IS_FIVE: &str = "errMxps";
pub const ERR_TITLE_TOO_LONG: &str = "errTtlg";
pub const ERR_BAD_DESCRIPTION_LENGTH: &str = "errBdln";
pub const ERR_BAD_OFFSET: &str = "errBofs";
pub const ERR_BAD_WINDOW: &str = "errBwin";
pub const ERR_SERVICE_INDEX_MUST_BE_ABOVE_ZERO: &str = "errSiaz";
pub const ERR_SERVICE_DOES_NOT_EXIST: &str = "errSdne";
pub const ERR_SERVICE_IS_NOT_DRAFT: &str = "errSndr";
pub const ERR_SERVICE_IS_NOT_ACTIVE: &str = "errSnac";
pub const ERR_SERVICE_IS_NOT_PAUSED: &str = "errSnpa";
pub const ERR_SERVICE_IS_SHUTDOWN: &str = "errSshd";
pub const ERR_SERVICE_NOT_ACTIVATED: &str = "errSnav";
pub const ERR_NOT_A_SERVICE: &str = "errNsvc";
pub const ERR_SUBSCRIPTION_DOES_NOT_EXIST: &str = "errUdne";
pub const ERR_CANNOT_TRIGGER: &str = "errCtrg";
pub const ERR_NOT_ENOUGH_FUNDS: &str = "errNefn";
pub const ERR_NO_DONATIONS: &str = "errNodn";
pub const ERR_PASS_COUNT_OVERFLOW: &str = "errPcof";
pub const ERR_PRINCIPAL_EXISTS: &str = "errPexs";
pub const ERR_NO_LEGACY_WALLET: &str = "errNlwl";
pub const ERR_NOT_GATED: &str = "errNgtd";
pub const ERR_NO_FEATURED_SERVICE: &str = "errNfsv";
pub const ERR_FEATURED_SHUTDOWN: &str = "errFshd";
pub const ERR_USER_ALREADY_BLOCKED: &str = "errUabl";
pub const ERR_USER_NOT_BLOCKED: &str = "errUnbl";
pub const ERR_GROUP_INDEX_OUT_OF_BOUNDS: &str = "errGiob";
pub const ERR_INVALID_SEQUENCE: &str = "errIseq";

// principal.ts
pub const ERR_HINT_NOT_WALLET: &str = "errHnwl";
pub const ERR_HINT_TOP_LEVEL: &str = "errHtop";
pub const ERR_HINT_NOT_BOUND: &str = "errHnbd";
pub const ERR_HINT_NOT_OWNER: &str = "errHnow";
pub const ERR_HINT_BAD_WALLET: &str = "errIwlt";
pub const ERR_HINT_PLUGIN_NOT_AUTH: &str = "errNath";

// --- Public ARC-4 structs (ARC-56 schema) ---------------------------------------------------

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct BlockListKey {
    pub address: FixedBytes<16>,
    pub blocked: FixedBytes<16>,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ServicesKey {
    pub address: Address,
    pub id: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Service {
    pub status: u8,
    pub interval: u64,
    pub asset: u64,
    pub amount: u64,
    pub passes: u64,
    pub gateID: u64,
    pub payoutAddress: Address,
    pub title: arc4::String,
    pub description: arc4::String,
    pub bannerImage: FixedBytes<36>,
    pub highlightMessage: u8,
    pub highlightColor: FixedBytes<3>,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionInfo {
    pub recipient: Address,
    pub serviceID: u64,
    pub startDate: u64,
    pub amount: u64,
    pub interval: u64,
    pub asset: u64,
    pub gateID: u64,
    pub lastPayment: u64,
    pub streak: u64,
    pub escrowed: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionInfoWithExistence {
    pub exists: bool,
    pub recipient: Address,
    pub serviceID: u64,
    pub startDate: u64,
    pub amount: u64,
    pub interval: u64,
    pub asset: u64,
    pub gateID: u64,
    pub lastPayment: u64,
    pub streak: u64,
    pub escrowed: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionInfoWithDetails {
    pub recipient: Address,
    pub startDate: u64,
    pub amount: u64,
    pub interval: u64,
    pub asset: u64,
    pub gateID: u64,
    pub serviceID: u64,
    pub status: u8,
    pub payoutAddress: Address,
    pub title: arc4::String,
    pub description: arc4::String,
    pub bannerImage: FixedBytes<36>,
    pub highlightMessage: u8,
    pub highlightColor: FixedBytes<3>,
    pub lastPayment: u64,
    pub streak: u64,
    pub escrowed: u64,
    pub passes: Array<Address>,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionPrincipal {
    pub wallet: u64,
    pub principal: Address,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EscrowConfig {
    pub name: String,
    pub app: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GateCtx {
    pub principal: Address,
    pub wallet: u64,
    pub spender: Address,
}

// --- Internal helper types ------------------------------------------------------------------

#[derive(Copy, Clone)]
pub struct MbrData {
    pub subscriptions: u64,
    pub subscriptionslist: u64,
    pub services: u64,
    pub serviceslist: u64,
    pub blocks: u64,
    pub passes: u64,
}

#[derive(Copy, Clone)]
pub struct Amounts {
    pub akitaFee: u64,
    pub triggerFee: u64,
    pub leftOver: u64,
}

#[derive(Copy, Clone)]
pub struct ReferralPaymentInfo {
    pub leftover: u64,
    pub referralMbr: u64,
}

#[derive(Copy, Clone)]
pub struct Principal {
    pub wallet: u64,
    pub principal: Address,
    pub origin: Address,
    pub spender: Address,
    pub referrer: Address,
    pub viaPlugin: bool,
}

#[derive(Copy, Clone)]
pub struct SubscriptionFees {
    pub serviceCreationFee: u64,
    pub paymentPercentage: u64,
    pub triggerPercentage: u64,
}

#[derive(Copy, Clone)]
pub struct WalletFees {
    pub createFee: u64,
    pub referrerPercentage: u64,
}

#[derive(Copy, Clone)]
pub struct AkitaAppList {
    pub staking: u64,
    pub rewards: u64,
    pub pool: u64,
    pub prizeBox: u64,
    pub subscriptions: u64,
    pub gate: u64,
    pub auction: u64,
    pub hyperSwap: u64,
    pub raffle: u64,
    pub metaMerkles: u64,
    pub marketplace: u64,
    pub wallet: u64,
}

#[derive(Copy, Clone)]
pub struct OtherAppList {
    pub vrfBeacon: u64,
    pub nfdRegistry: u64,
    pub assetInbox: u64,
    pub escrow: u64,
    pub poll: u64,
    pub akitaNfd: u64,
    pub daoProposalValidator: u64,
}

#[derive(Copy, Clone)]
pub struct PluginAppList {
    pub optin: u64,
    pub revenueManager: u64,
    pub update: u64,
}

// --- Basic MBR helpers ----------------------------------------------------------------------

pub fn subscriptions_mbr() -> MbrData {
    MbrData {
        subscriptions: SUBSCRIPTIONS_MBR,
        subscriptionslist: SUBSCRIPTIONS_LIST_MBR,
        services: SERVICES_MBR,
        serviceslist: SERVICES_LIST_MBR,
        blocks: BLOCKS_MBR,
        passes: MIN_PASSES_MBR + BOX_COST_PER_BYTE * (2 + ACCOUNT_LENGTH * MAX_PASSES),
    }
}

// --- 128-bit wide math ----------------------------------------------------------------------

pub fn divw(hi: u64, lo: u64, denom: u64) -> u64 {
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, denom);
    assert(q_hi == 0);
    q_lo
}

pub fn calc_percent(a: u64, p: u64) -> u64 {
    assert(p <= DIVISOR);
    let (hi, lo) = ops::mulw(a, p);
    divw(hi, lo, DIVISOR)
}

// --- DAO global-state reads -----------------------------------------------------------------

pub fn app_global_bytes(app_id: u64, key: &[u8]) -> Bytes {
    let (raw, _exists) =
        intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(key));
    raw
}

pub fn app_global_u64(app_id: u64, key: &[u8]) -> u64 {
    let (v, _exists) = intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(key));
    v
}

pub fn get_akita_dao_wallet_id(dao: u64) -> u64 {
    app_global_u64(dao, DAO_KEY_WALLET)
}

fn akita_app_list_field(dao: u64, offset: u64) -> u64 {
    let b = app_global_bytes(dao, DAO_KEY_AKITA_APP_LIST);
    assert(b.len() == 96);
    b.extract_u64(offset)
}

pub fn akita_app_list_rewards(dao: u64) -> u64 {
    akita_app_list_field(dao, 8)
}

pub fn akita_app_list_gate(dao: u64) -> u64 {
    akita_app_list_field(dao, 40)
}

pub fn akita_app_list_wallet(dao: u64) -> u64 {
    akita_app_list_field(dao, 88)
}

pub fn get_other_app_list(dao: u64) -> OtherAppList {
    let b = app_global_bytes(dao, DAO_KEY_OTHER_APP_LIST);
    assert(b.len() == 56);
    OtherAppList {
        vrfBeacon: b.extract_u64(0),
        nfdRegistry: b.extract_u64(8),
        assetInbox: b.extract_u64(16),
        escrow: b.extract_u64(24),
        poll: b.extract_u64(32),
        akitaNfd: b.extract_u64(40),
        daoProposalValidator: b.extract_u64(48),
    }
}

fn plugin_app_list_field(dao: u64, offset: u64) -> u64 {
    let b = app_global_bytes(dao, DAO_KEY_PLUGIN_APP_LIST);
    assert(b.len() == 24);
    b.extract_u64(offset)
}

pub fn plugin_app_list_update(dao: u64) -> u64 {
    plugin_app_list_field(dao, 16)
}

pub fn plugin_app_list_revenue_manager(dao: u64) -> u64 {
    plugin_app_list_field(dao, 8)
}

pub fn get_wallet_fees(dao: u64) -> WalletFees {
    let b = app_global_bytes(dao, DAO_KEY_WALLET_FEES);
    assert(b.len() == 16);
    WalletFees {
        createFee: b.extract_u64(0),
        referrerPercentage: b.extract_u64(8),
    }
}

fn subscription_fee_field(dao: u64, offset: u64) -> u64 {
    let b = app_global_bytes(dao, DAO_KEY_SUBSCRIPTION_FEES);
    assert(b.len() == 24);
    b.extract_u64(offset)
}

pub fn subscription_service_creation_fee(dao: u64) -> u64 {
    subscription_fee_field(dao, 0)
}

pub fn subscription_payment_percentage(dao: u64) -> u64 {
    subscription_fee_field(dao, 8)
}

pub fn subscription_trigger_percentage(dao: u64) -> u64 {
    subscription_fee_field(dao, 16)
}

// --- Payment / transfer assertions ----------------------------------------------------------

pub fn assert_plain_payment(txn: puya_sdk::gtxn::PaymentTxn) {
    puya_sdk::logged_assert!(
        txn.close_remainder_to() == global::zero_address(),
        "errNcls"
    );
    puya_sdk::logged_assert!(
        txn.rekey_to() == global::zero_address(),
        "errNrky"
    );
}

pub fn assert_exact_payment(txn: puya_sdk::gtxn::PaymentTxn, receiver: Address, amount: u64) {
    assert_plain_payment(txn);
    puya_sdk::logged_assert!(txn.receiver() == receiver, "errIpmr");
    puya_sdk::logged_assert!(txn.amount() == amount, "errIpma");
}

pub fn assert_safe_payment(txn: puya_sdk::gtxn::PaymentTxn, sender: Address) {
    puya_sdk::logged_assert!(txn.sender() == sender, "errIpms");
    puya_sdk::logged_assert!(
        txn.close_remainder_to() == global::zero_address(),
        "errNcls"
    );
    puya_sdk::logged_assert!(
        txn.rekey_to() == global::zero_address(),
        "errNrky"
    );
}

pub fn assert_safe_asset_transfer(txn: puya_sdk::gtxn::AssetTransferTxn, sender: Address) {
    puya_sdk::logged_assert!(txn.sender() == sender, "errIpms");
    puya_sdk::logged_assert!(
        txn.asset_sender() == global::zero_address(),
        "errNclw"
    );
    puya_sdk::logged_assert!(
        txn.asset_close_to() == global::zero_address(),
        "errNcls"
    );
    puya_sdk::logged_assert!(
        txn.rekey_to() == global::zero_address(),
        "errNrky"
    );
}

// --- Sponsored storage ----------------------------------------------------------------------

pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_slice(PAYER_BOX_PREFIX).concat(intrinsics::sha256(record))
}

pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        intrinsics::box_put(payer_record_key(record), payer.as_bytes());
    }
}

pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_balance, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let key = payer_record_key(record);
    let (payer_bytes, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return (owner, amount);
    }
    let _ = intrinsics::box_del(key);
    let total = amount + PAYER_RECORD_MBR;
    let payer = Address::from_bytes_unchecked(payer_bytes);
    let receiver = if can_receive_algo(payer, total) {
        payer
    } else {
        owner
    };
    (receiver, total)
}

// --- App address / wallet helpers -----------------------------------------------------------

pub fn app_address_of(app_id: u64) -> Address {
    Address::from_bytes(intrinsics::sha512_256(
        Bytes::from_str("appID").concat(Bytes::from_u64(app_id)),
    ))
}

pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_of(wallet_factory)
}

/// Kept as a distinct name for the legacy registry helpers.
pub fn is_akita_wallet(wallet: u64, wallet_factory: u64) -> bool {
    is_genuine_wallet(wallet, wallet_factory)
}

pub fn auth_addr_of(account: Address) -> Address {
    let (auth, _exists) = intrinsics::acct_params_auth_addr(account);
    auth
}

/// Account.authAddress property form (asserts the account is funded).
pub fn auth_addr_checked(account: Address) -> Address {
    let (auth, exists) = intrinsics::acct_params_auth_addr(account);
    assert(exists);
    auth
}

pub fn wallet_address_of(wallet: u64) -> Address {
    let (addr, _exists) = intrinsics::app_params_address(AppId(wallet));
    addr
}

pub fn get_origin_account(wallet_id: u64) -> Address {
    let (raw, exists) =
        intrinsics::app_global_get_ex_bytes(wallet_id, Bytes::from_slice(WALLET_KEY_CONTROLLED_ADDRESS));
    puya_sdk::logged_assert!(
        exists && raw.len() == 32,
        "errIwlt"
    );
    Address::from_bytes_unchecked(raw)
}

pub fn get_referrer_account(wallet_id: u64) -> Address {
    let (raw, _exists) =
        intrinsics::app_global_get_ex_bytes(wallet_id, Bytes::from_slice(WALLET_KEY_REFERRER));
    Address::from_bytes_unchecked(raw)
}

// --- Principal resolution (`utils/principal.ts`) -------------------------------------------

fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        auth_addr_of(wallet_address) == global::zero_address()
    } else {
        auth_addr_of(controlled) == wallet_address
    }
}

fn plain_principal(sender: Address) -> Principal {
    Principal {
        wallet: 0,
        principal: sender,
        origin: global::zero_address(),
        spender: sender,
        referrer: global::zero_address(),
        viaPlugin: false,
    }
}

fn resolve_principal_ctx(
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
        let (spending, spending_exists) = intrinsics::app_global_get_ex_bytes(
            hint,
            Bytes::from_slice(WALLET_KEY_SPENDING_ADDRESS),
        );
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
    let (controlled_bytes, controlled_exists) = intrinsics::app_global_get_ex_bytes(
        hint,
        Bytes::from_slice(WALLET_KEY_CONTROLLED_ADDRESS),
    );
    if !(controlled_exists && controlled_bytes.len() == 32) {
        if strict {
            puya_sdk::logged_err!("errIwlt");
        }
        return plain_principal(sender);
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, sender);
    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(WALLET_KEY_REFERRER));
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
        viaPlugin: via_plugin,
    }
}

pub fn resolve_principal(wallet_factory: u64, hint: u64) -> Principal {
    resolve_principal_ctx(
        wallet_factory,
        hint,
        tx::sender(),
        global::caller_application_id().0,
        global::caller_application_address(),
        true,
    )
}

pub fn quote_referrer(wallet_factory: u64, hint: u64) -> Address {
    if !is_genuine_wallet(hint, wallet_factory) {
        return global::zero_address();
    }
    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(WALLET_KEY_REFERRER));
    if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        global::zero_address()
    }
}

pub fn owns_at_rest(wallet_factory: u64, wallet: u64, account: Address) -> bool {
    if !is_genuine_wallet(wallet, wallet_factory) {
        return false;
    }
    let wallet_address = wallet_address_of(wallet);
    if account == wallet_address {
        auth_addr_of(wallet_address) == global::zero_address()
    } else {
        auth_addr_of(account) == wallet_address
    }
}

pub fn at_rest_principal(
    wallet_factory: u64,
    account: Address,
    wallet: u64,
    stored: Address,
) -> Address {
    if stored == account {
        return account;
    }
    if !owns_at_rest(wallet_factory, wallet, account) {
        return account;
    }
    let wallet_address = wallet_address_of(wallet);
    if stored == wallet_address {
        if auth_addr_of(wallet_address) == global::zero_address() {
            stored
        } else {
            account
        }
    } else if auth_addr_of(stored) == wallet_address {
        stored
    } else {
        account
    }
}

pub fn gate_ctx(p: Principal) -> GateCtx {
    GateCtx {
        principal: p.principal,
        wallet: p.wallet,
        spender: p.spender,
    }
}

pub fn principal_of(dao: u64, hint: u64) -> Principal {
    resolve_principal(akita_app_list_wallet(dao), hint)
}

pub fn quote_referrer_of(dao: u64, hint: u64) -> Address {
    quote_referrer(akita_app_list_wallet(dao), hint)
}

pub fn owns_at_rest_of(dao: u64, wallet: u64, account: Address) -> bool {
    owns_at_rest(akita_app_list_wallet(dao), wallet, account)
}

pub fn at_rest_principal_of(
    dao: u64,
    account: Address,
    wallet: u64,
    stored: Address,
) -> Address {
    at_rest_principal(akita_app_list_wallet(dao), account, wallet, stored)
}

// --- Legacy registry helpers ----------------------------------------------------------------

pub fn legacy_wallet_id(escrow_factory: u64, wallet_factory: u64, address: Address) -> u64 {
    let data: Bytes = __puya_client_AkitaSubscriptionsCommonAbi::get(AppId(escrow_factory), address).submit_ret();
    if data.len() != 8 {
        return 0;
    }
    let wallet = data.as_u64();
    if is_akita_wallet(wallet, wallet_factory) {
        wallet
    } else {
        0
    }
}

pub fn legacy_wallet_of(dao: u64, address: Address) -> u64 {
    let escrow_factory = get_other_app_list(dao).escrow;
    legacy_wallet_id(escrow_factory, akita_app_list_wallet(dao), address)
}

pub fn legacy_origin_or(wallet_id: u64, or: Address) -> Address {
    if wallet_id == 0 {
        return or;
    }
    let origin = get_origin_account(wallet_id);
    let wallet_address = AppId(wallet_id).address();
    if origin != wallet_address
        && origin != tx::sender()
        && auth_addr_checked(origin) != wallet_address
    {
        return or;
    }
    origin
}

pub fn legacy_origin_at_rest_or(wallet_id: u64, or: Address) -> Address {
    if wallet_id == 0 {
        return or;
    }
    let origin = get_origin_account(wallet_id);
    let wallet_address = AppId(wallet_id).address();
    if origin != wallet_address && auth_addr_checked(origin) != wallet_address {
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

// --- Gate checks ----------------------------------------------------------------------------

pub fn gate_check(gate_idx: u64, dao: u64, caller: Address, id: u64) -> bool {
    let gate_txn = Transaction::from_group_index(gate_idx);
    gate_txn.app_id().0 == akita_app_list_gate(dao)
        && gate_txn.on_completion() == OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0)
            == puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::must_check)
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn gate_check_ctx(gate_idx: u64, dao: u64, ctx: GateCtx, id: u64) -> bool {
    let gate_txn = Transaction::from_group_index(gate_idx);
    gate_txn.app_id().0 == akita_app_list_gate(dao)
        && gate_txn.on_completion() == OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0)
            == puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::must_check_for)
        && gate_txn.app_args(1) == ctx.arc4_encode()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

// --- Rewards / referral disbursement helpers ------------------------------------------------

pub fn split_opt_in_count(escrow: Address, asset: u64) -> u64 {
    if escrow.is_opted_in_asset(AssetId(asset)) { 0 } else { 1 }
}

pub fn cost_instant_disbursement(dao: u64, asset: u64, allocations_length: u64) -> u64 {
    let rewards_app = akita_app_list_rewards(dao);
    let mut cost = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations_length;
    if asset != 0
        && !AppId(rewards_app)
            .address()
            .is_opted_in_asset(AssetId(asset))
    {
        cost += global::asset_opt_in_min_balance();
    }
    cost
}

pub fn referral_fee_to(dao: u64, referrer: Address, asset: u64) -> u64 {
    if referrer == global::zero_address() {
        return 0;
    }
    cost_instant_disbursement(dao, asset, 1)
}

fn abi_rewards_opt_in(rewards_app: u64, payment_amount: u64, asset: u64) {
    let rewards_address = AppId(rewards_app).address();
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(rewards_address);
    itxn::field_amount(payment_amount);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(rewards_app));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::opt_in));
    itxn::field_application_args(asset.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
}

fn abi_create_instant_disbursement(
    rewards_app: u64,
    payment_amount: u64,
    time_to_unlock: u64,
    expiration: u64,
    allocations: Array<(Address, u64)>,
    reclaim_to: Address,
) -> u64 {
    let rewards_address = AppId(rewards_app).address();
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(rewards_address);
    itxn::field_amount(payment_amount);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(rewards_app));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::create_instant_disbursement));
    itxn::field_application_args(time_to_unlock.arc4_encode());
    itxn::field_application_args(expiration.arc4_encode());
    itxn::field_application_args(allocations.arc4_encode());
    itxn::field_application_args(reclaim_to.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<u64>()
}

fn abi_create_instant_asa_disbursement(
    rewards_app: u64,
    mbr_amount: u64,
    asset: u64,
    transfer_amount: u64,
    close_out: bool,
    time_to_unlock: u64,
    expiration: u64,
    allocations: Array<(Address, u64)>,
    reclaim_to: Address,
) -> u64 {
    let rewards_address = AppId(rewards_app).address();
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(rewards_address);
    itxn::field_amount(mbr_amount);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(AssetId(asset));
    itxn::field_asset_receiver(rewards_address);
    itxn::field_asset_amount(transfer_amount);
    if close_out {
        itxn::field_asset_close_to(rewards_address);
    }
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(rewards_app));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::create_instant_asa_disbursement));
    itxn::field_application_args(time_to_unlock.arc4_encode());
    itxn::field_application_args(expiration.arc4_encode());
    itxn::field_application_args(allocations.arc4_encode());
    itxn::field_application_args(reclaim_to.arc4_encode());
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<u64>()
}

pub fn create_instant_disbursement(
    dao: u64,
    asset: u64,
    time_to_unlock: u64,
    expiration: u64,
    allocations: Array<(Address, u64)>,
    sum: u64,
    close_out: bool,
    reclaim_to: Address,
) -> (u64, u64) {
    puya_sdk::logged_assert!(
        asset != 0 || !close_out,
        "errNcca"
    );
    let rewards_app = akita_app_list_rewards(dao);
    let mbr = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations.len();
    let mut cost = mbr;
    let id: u64;
    if asset == 0 {
        id = abi_create_instant_disbursement(
            rewards_app,
            mbr + sum,
            time_to_unlock,
            expiration,
            allocations,
            reclaim_to,
        );
    } else {
        let rewards_address = AppId(rewards_app).address();
        if !rewards_address.is_opted_in_asset(AssetId(asset)) {
            cost += global::asset_opt_in_min_balance();
            abi_rewards_opt_in(rewards_app, global::asset_opt_in_min_balance(), asset);
        }
        id = abi_create_instant_asa_disbursement(
            rewards_app,
            mbr,
            asset,
            sum,
            close_out,
            time_to_unlock,
            expiration,
            allocations,
            reclaim_to,
        );
    }
    (id, cost)
}

pub fn send_referral_payment_to(
    dao: u64,
    referrer: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> ReferralPaymentInfo {
    if amount > 0 && referrer != global::zero_address() {
        let fees = get_wallet_fees(dao);
        let mut referral_fee = calc_percent(amount, fees.referrerPercentage);
        if referral_fee == 0 && amount > 0 {
            referral_fee = 1;
        }
        let mut allocations = Array::<(Address, u64)>::new();
        allocations.push((referrer, referral_fee));
        let now = global::latest_timestamp();
        let (_id, referral_mbr) = create_instant_disbursement(
            dao,
            asset,
            now,
            now + THIRTY_DAYS,
            allocations,
            referral_fee,
            false,
            reclaim_to,
        );
        ReferralPaymentInfo {
            leftover: amount - referral_fee,
            referralMbr: referral_mbr,
        }
    } else {
        ReferralPaymentInfo {
            leftover: amount,
            referralMbr: 0,
        }
    }
}

// --- Base fee-generator opt-in helpers ------------------------------------------------------

pub fn get_escrow_id(dao: u64, name: String) -> u64 {
    let wallet_id = get_akita_dao_wallet_id(dao);
    let mut names = Array::<String>::new();
    names.push(name);
    let infos: Array<(u64, Address, bool)> = __puya_client_AkitaSubscriptionsCommonAbi::arc58_get_escrows(AppId(wallet_id), names).submit_ret();
    let info = infos.get(0);
    puya_sdk::logged_assert!(info.0 != 0, "errNesc");
    info.0
}

pub fn opt_akita_escrow_in_and_send(
    dao: u64,
    escrow: EscrowConfig,
    asset: u64,
    amount: u64,
) -> u64 {
    let wallet_id = get_akita_dao_wallet_id(dao);
    let revenue_manager = plugin_app_list_revenue_manager(dao);
    let id = get_escrow_id(dao, escrow.name);
    puya_sdk::logged_assert!(id == escrow.app, "errWesc");
    let escrow_address = AppId(escrow.app).address();
    let opt_in_count = split_opt_in_count(escrow_address, asset);
    let mbr_amount = global::asset_opt_in_min_balance() * opt_in_count;

    let mut method_offsets = Array::<u64>::new();
    method_offsets.push(0);
    let funds_requests = Array::<(u64, u64)>::new();

    // 1. wallet.arc58_rekeyToPlugin(...)
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet_id));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::arc58_rekey_to_plugin));
    itxn::field_application_args(revenue_manager.arc4_encode());
    itxn::field_application_args(CALLER_TYPE_GLOBAL.arc4_encode());
    itxn::field_application_args(escrow.name.arc4_encode());
    itxn::field_application_args(method_offsets.arc4_encode());
    itxn::field_application_args(funds_requests.arc4_encode());
    itxn::field_fee(0);

    // 2. payment to the escrow covering its opt-in MGrant
    itxn::next();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(escrow_address);
    itxn::field_amount(mbr_amount);
    itxn::field_fee(0);

    // 3. revenue manager opt-in of the escrow to `asset`
    let mut assets = Array::<u64>::new();
    assets.push(asset);
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(revenue_manager));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::opt_in_2));
    itxn::field_application_args(wallet_id.arc4_encode());
    itxn::field_application_args(true.arc4_encode());
    itxn::field_application_args(assets.arc4_encode());
    itxn::field_fee(0);

    // 4. wallet.arc58_verifyAuthAddress()
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet_id));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaSubscriptionsCommonAbiMarker as AkitaSubscriptionsCommonAbi>::arc58_verify_auth_address));
    itxn::field_fee(0);

    // 5. optional asset transfer to the escrow
    if amount > 0 {
        itxn::next();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(escrow_address);
        itxn::field_asset_amount(amount);
        itxn::field_fee(0);
    }

    itxn::submit();
    mbr_amount
}

pub fn send_to_akita_escrow(dao: u64, escrow: EscrowConfig, asset: u64, amount: u64) -> u64 {
    if amount == 0 {
        return 0;
    }
    let escrow_address = AppId(escrow.app).address();
    if asset == 0 {
        AbiPayment::new(escrow_address, amount).submit();
        return 0;
    }
    if escrow_address.is_opted_in_asset(AssetId(asset)) {
        AbiAssetTransfer::new(AssetId(asset), escrow_address, amount).submit();
        return 0;
    }
    opt_akita_escrow_in_and_send(dao, escrow, asset, amount)
}


// --- Shared fee-generator contract traits (state getters + method defaults) --------------------

#[puya_sdk::contract]
pub trait FeeGeneratorState {
    #[state(key = "akita_escrow", name = "akitaDAOEscrow")]
    fn akita_dao_escrow(&self) -> GlobalState<EscrowConfig>;

    fn version(&self) -> GlobalState<String>;

    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method]
    fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        let wallet_id = get_akita_dao_wallet_id(self.akita_dao().value());
        puya_sdk::logged_assert!(
            tx::sender() == AppId(wallet_id).address(),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method(allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().value();
        let wallet_id = get_akita_dao_wallet_id(dao);
        puya_sdk::logged_assert!(
            tx::sender() == AppId(wallet_id).address(),
            "errNdao"
        );
        let update_plugin = plugin_app_list_update(dao);
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        let wallet_id = get_akita_dao_wallet_id(self.akita_dao().value());
        puya_sdk::logged_assert!(
            tx::sender() == AppId(wallet_id).address(),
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
pub trait AkitaSubscriptionsCommonAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
    #[puya_sdk::method(name = "mustCheck")]
    fn must_check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "mustCheckFor")]
    fn must_check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "createInstantDisbursement")]
    fn create_instant_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg4: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "createInstantAsaDisbursement")]
    fn create_instant_asa_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg5: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "arc58_getEscrows")]
    fn arc58_get_escrows(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, puya_sdk::Address, bool)>;
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "optIn")]
    fn opt_in_2(&self, arg0: u64, arg1: bool, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::gtxn::PaymentTxn);
    #[puya_sdk::method(name = "arc58_verifyAuthAddress")]
    fn arc58_verify_auth_address(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaSubscriptionsCommonAbiMarker;
impl AkitaSubscriptionsCommonAbi for AkitaSubscriptionsCommonAbiMarker {}

