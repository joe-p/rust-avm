//! Constants, ARC-4 structs, DAO/wallet/gate/rewards helpers and shared base behavior for the
//! Akita `Subscriptions` port (`smart_contracts/subscriptions/*` and shared `utils/*`).

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Box, Bytes, FixedBytes, GlobalState, OnCompletion,
    String, TxnType,
    assert, global, intrinsics, itxn, ops, selector, tx,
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
    pub title: String,
    pub description: String,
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
    pub title: String,
    pub description: String,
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

pub fn get_akita_app_list(dao: u64) -> AkitaAppList {
    let b = app_global_bytes(dao, DAO_KEY_AKITA_APP_LIST);
    assert(b.len() == 96);
    AkitaAppList {
        staking: b.extract_u64(0),
        rewards: b.extract_u64(8),
        pool: b.extract_u64(16),
        prizeBox: b.extract_u64(24),
        subscriptions: b.extract_u64(32),
        gate: b.extract_u64(40),
        auction: b.extract_u64(48),
        hyperSwap: b.extract_u64(56),
        raffle: b.extract_u64(64),
        metaMerkles: b.extract_u64(72),
        marketplace: b.extract_u64(80),
        wallet: b.extract_u64(88),
    }
}

pub fn get_akita_app_list_field<const OFFSET: u64>(dao: u64) -> u64 {
    let b = app_global_bytes(dao, DAO_KEY_AKITA_APP_LIST);
    assert(b.len() == 96);
    b.extract_u64(OFFSET)
}

pub fn get_other_app_list_field<const OFFSET: u64>(dao: u64) -> u64 {
    let b = app_global_bytes(dao, DAO_KEY_OTHER_APP_LIST);
    assert(b.len() == 56);
    b.extract_u64(OFFSET)
}

pub fn get_plugin_app_list_field<const OFFSET: u64>(dao: u64) -> u64 {
    let b = app_global_bytes(dao, DAO_KEY_PLUGIN_APP_LIST);
    assert(b.len() == 24);
    b.extract_u64(OFFSET)
}

pub fn get_nft_fees_field<const OFFSET: u64>(dao: u64) -> u64 {
    let b = app_global_bytes(dao, b"nft_fees");
    assert(b.len() == 120);
    b.extract_u64(OFFSET)
}

pub fn get_social_app_list_impact(dao: u64) -> u64 {
    let b = app_global_bytes(dao, b"sal");
    assert(b.len() == 32);
    b.extract_u64(16)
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

pub fn get_plugin_app_list(dao: u64) -> PluginAppList {
    let b = app_global_bytes(dao, DAO_KEY_PLUGIN_APP_LIST);
    assert(b.len() == 24);
    PluginAppList {
        optin: b.extract_u64(0),
        revenueManager: b.extract_u64(8),
        update: b.extract_u64(16),
    }
}

pub fn get_wallet_fees(dao: u64) -> WalletFees {
    let b = app_global_bytes(dao, DAO_KEY_WALLET_FEES);
    assert(b.len() == 16);
    WalletFees {
        createFee: b.extract_u64(0),
        referrerPercentage: b.extract_u64(8),
    }
}

pub fn get_subscription_fees(dao: u64) -> SubscriptionFees {
    let b = app_global_bytes(dao, DAO_KEY_SUBSCRIPTION_FEES);
    assert(b.len() == 24);
    SubscriptionFees {
        serviceCreationFee: b.extract_u64(0),
        paymentPercentage: b.extract_u64(8),
        triggerPercentage: b.extract_u64(16),
    }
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
    let (raw, exists) =
        intrinsics::app_global_get_ex_bytes(wallet_id, Bytes::from_slice(WALLET_KEY_REFERRER));
    if exists && raw.len() == 32 {
        Address::from_bytes_unchecked(raw)
    } else {
        global::zero_address()
    }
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
    let referrer = get_referrer_account(hint);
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
    resolve_principal(get_akita_app_list_field::<88>(dao), hint)
}

/// Single-field variant of `principal_of(dao, hint).referrer`, preserving the
/// same strict validation and error paths without materializing the full tuple.
pub fn principal_referrer_of(dao: u64, hint: u64) -> Address {
    let wallet_factory = get_akita_app_list_field::<88>(dao);
    if hint == 0 {
        return global::zero_address();
    }
    if !is_genuine_wallet(hint, wallet_factory) {
        puya_sdk::logged_err!("errHnwl");
    }
    let caller_app = global::caller_application_id().0;
    if caller_app == 0 {
        puya_sdk::logged_err!("errHtop");
    }
    if caller_app != hint {
        let sender = tx::sender();
        let (spending, spending_exists) = intrinsics::app_global_get_ex_bytes(
            hint,
            Bytes::from_slice(WALLET_KEY_SPENDING_ADDRESS),
        );
        if !(spending_exists
            && spending.len() == 32
            && spending == sender.as_bytes()
            && sender != global::caller_application_address())
        {
            puya_sdk::logged_err!("errHnbd");
        }
    }
    let (controlled_bytes, controlled_exists) = intrinsics::app_global_get_ex_bytes(
        hint,
        Bytes::from_slice(WALLET_KEY_CONTROLLED_ADDRESS),
    );
    if !(controlled_exists && controlled_bytes.len() == 32) {
        puya_sdk::logged_err!("errIwlt");
    }
    get_referrer_account(hint)
}

pub fn quote_referrer_of(dao: u64, hint: u64) -> Address {
    quote_referrer(get_akita_app_list_field::<88>(dao), hint)
}

pub fn owns_at_rest_of(dao: u64, wallet: u64, account: Address) -> bool {
    owns_at_rest(get_akita_app_list_field::<88>(dao), wallet, account)
}

pub fn at_rest_principal_of(
    dao: u64,
    account: Address,
    wallet: u64,
    stored: Address,
) -> Address {
    at_rest_principal(get_akita_app_list_field::<88>(dao), account, wallet, stored)
}

// --- Legacy registry helpers ----------------------------------------------------------------

pub fn legacy_wallet_id(escrow_factory: u64, wallet_factory: u64, address: Address) -> u64 {
    let data: Bytes = __puya_client_AkitaRaffleCollectibleCommonAbi::get(AppId(escrow_factory), address).submit_ret();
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
    let escrow_factory = get_other_app_list_field::<24>(dao);
    legacy_wallet_id(escrow_factory, get_akita_app_list_field::<88>(dao), address)
}

pub fn legacy_origin_or(wallet_id: u64, or: Address) -> Address {
    if wallet_id == 0 {
        return or;
    }
    let origin = get_origin_account(wallet_id);
    let wallet_address = wallet_address_of(wallet_id);
    if origin != wallet_address
        && origin != tx::sender()
        && auth_addr_of(origin) != wallet_address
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
    let wallet_address = wallet_address_of(wallet_id);
    if origin != wallet_address && auth_addr_of(origin) != wallet_address {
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
    gate_txn.app_id().0 == get_akita_app_list_field::<40>(dao)
        && gate_txn.on_completion() == OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0)
            == puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::must_check)
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn gate_check_ctx(gate_idx: u64, dao: u64, ctx: GateCtx, id: u64) -> bool {
    let gate_txn = Transaction::from_group_index(gate_idx);
    gate_txn.app_id().0 == get_akita_app_list_field::<40>(dao)
        && gate_txn.on_completion() == OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0)
            == puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::must_check_for)
        && gate_txn.app_args(1) == ctx.arc4_encode()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

// --- Rewards / referral disbursement helpers ------------------------------------------------

pub fn split_opt_in_count(escrow: Address, asset: u64) -> u64 {
    if escrow.is_opted_in_asset(AssetId(asset)) { 0 } else { 1 }
}

pub fn cost_instant_disbursement(dao: u64, asset: u64, allocations_length: u64) -> u64 {
    let rewards_app = get_akita_app_list_field::<8>(dao);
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::opt_in));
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::create_instant_disbursement));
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::create_instant_asa_disbursement));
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
    puya_sdk::assert_msg(asset != 0 || !close_out, "errNcca");
    let rewards_app = get_akita_app_list_field::<8>(dao);
    let mut id: u64 = 0;
    let mbr = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations.len();
    let mut cost = mbr;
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
    let infos: Array<(u64, Address, bool)> = __puya_client_AkitaRaffleCollectibleCommonAbi::arc58_get_escrows(AppId(wallet_id), names).submit_ret();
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
    let revenue_manager = get_plugin_app_list_field::<8>(dao);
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::arc58_rekey_to_plugin));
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::opt_in_2));
    itxn::field_application_args(wallet_id.arc4_encode());
    itxn::field_application_args(true.arc4_encode());
    itxn::field_application_args(assets.arc4_encode());
    itxn::field_fee(0);

    // 4. wallet.arc58_verifyAuthAddress()
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet_id));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::arc58_verify_auth_address));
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

// ============================================================================
// Raffle / RaffleFactory constants, state and ABI types
// ============================================================================

pub const RAFFLE_KEY_TICKET_ASSET: &[u8] = b"ticket_asset";
pub const RAFFLE_KEY_START_TIMESTAMP: &[u8] = b"start_timestamp";
pub const RAFFLE_KEY_END_TIMESTAMP: &[u8] = b"end_timestamp";
pub const RAFFLE_KEY_SELLER: &[u8] = b"seller";
pub const RAFFLE_KEY_MIN_TICKETS: &[u8] = b"min_tickets";
pub const RAFFLE_KEY_MAX_TICKETS: &[u8] = b"max_tickets";
pub const RAFFLE_KEY_ENTRY_COUNT: &[u8] = b"entry_count";
pub const RAFFLE_KEY_TICKET_COUNT: &[u8] = b"ticket_count";
pub const RAFFLE_KEY_WINNING_TICKET: &[u8] = b"winning_ticket";
pub const RAFFLE_KEY_WINNER: &[u8] = b"winner";
pub const RAFFLE_KEY_PRIZE: &[u8] = b"prize";
pub const RAFFLE_KEY_IS_PRIZE_BOX: &[u8] = b"is_prize_box";
pub const RAFFLE_KEY_PRIZE_CLAIMED: &[u8] = b"prize_claimed";
pub const RAFFLE_KEY_CREATOR_ROYALTY: &[u8] = b"creator_royalty";
pub const RAFFLE_KEY_GATE_ID: &[u8] = b"gate_id";
pub const RAFFLE_KEY_MARKETPLACE: &[u8] = b"marketplace";
pub const RAFFLE_KEY_MARKETPLACE_ROYALTIES: &[u8] = b"marketplace_royalties";
pub const RAFFLE_KEY_AKITA_ROYALTY: &[u8] = b"akita_royalty";
pub const RAFFLE_KEY_VRF_FAILURE_COUNT: &[u8] = b"vrf_failure_count";
pub const RAFFLE_KEY_ENTRY_ID: &[u8] = b"entry_id";
pub const RAFFLE_KEY_WEIGHTS_BOX_COUNT: &[u8] = b"weights_box_count";
pub const RAFFLE_KEY_FIND_WINNER_CURSORS: &[u8] = b"find_winner_cursors";
pub const RAFFLE_KEY_REFUND_MBR_CURSOR: &[u8] = b"refund_mbr_cursor";
pub const RAFFLE_KEY_SALT: &[u8] = b"salt";
pub const RAFFLE_KEY_RAFFLE_ROUND: &[u8] = b"raffle_round";
pub const RAFFLE_KEY_MIN_ENTRIES: &[u8] = b"min_entries";
pub const RAFFLE_KEY_FAILED: &[u8] = b"failed";
pub const RAFFLE_KEY_SELLER_REFERRER: &[u8] = b"seller_referrer";
pub const RAFFLE_KEY_AKITA_DAO_ESCROW: &[u8] = b"akita_escrow";
pub const RAFFLE_KEY_VERSION: &[u8] = b"version";
pub const RAFFLE_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const RAFFLE_KEY_FUNDER: &[u8] = b"funder";

pub const RAFFLE_BOX_PREFIX_ENTRIES: &[u8] = b"e";
pub const RAFFLE_BOX_PREFIX_WEIGHTS: &[u8] = b"w";
pub const RAFFLE_BOX_PREFIX_ENTRIES_BY_ADDRESS: &[u8] = b"a";
pub const RAFFLE_BOX_KEY_WEIGHT_TOTALS: &[u8] = b"t";

pub const CHUNK_SIZE: u64 = 4096;
pub const MAX_WEIGHTS_BOXES: u64 = 4096;
pub const ENTRY_BOX_MBR: u64 = 31_700;
pub const ENTRY_WEIGHT_MBR: u64 = 12_500;
pub const ENTRIES_MBR: u64 = 44_200;
pub const ENTRIES_BY_ADDRESS_MBR: u64 = 18_900;
pub const WEIGHTS_MBR: u64 = 2_900;
pub const RAFFLE_REFUND_DISBURSEMENT_MBR: u64 = 79_800;
pub const MAX_BOX_SKIPS_PER_CALL: u64 = 64;
pub const DRAW_DELAY_ROUNDS: u64 = 8;
pub const BEACON_ROUND_INTERVAL: u64 = 8;
pub const BEACON_LAG_ROUNDS: u64 = 4;
pub const BEACON_MAX_WAIT_ROUNDS: u64 = 1_000;

pub const BASIS_DIVISOR: u64 = 100_000;
pub const IMPACT_DIVISOR: u64 = 1_000;
pub const CREATOR_ROYALTY_DEFAULT: u64 = 5_000;
pub const CREATOR_ROYALTY_MAX_SINGLE: u64 = 50_000;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const MAX_PROGRAM_TOTAL_PAGES: u64 = 8;
pub const LEGACY_CHILD_EXTRA_PROGRAM_PAGES: u64 = 3;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4096;

pub const FACTORY_GLOBAL_STATE_MAX_BYTES: u64 = 56;
pub const FACTORY_GLOBAL_STATE_MAX_UINTS: u64 = 8;

// Raffle error codes
pub const ERR_MUST_BE_CALLED_FROM_FACTORY: &str = "errMbff";
pub const ERR_INVALID_ENDING_ROUND: &str = "errIenr";
pub const ERR_NOT_LIVE: &str = "errNliv";
pub const ERR_RAFFLE_HAS_NOT_ENDED: &str = "errRhne";
pub const ERR_NOT_ENDED: &str = "errNend";
pub const ERR_NOT_ENOUGH_TIME: &str = "errNetm";
pub const ERR_TICKET_ASSET_NOT_ALGO: &str = "errTana";
pub const ERR_TICKET_ASSET_ALGO: &str = "errTaal";
pub const ERR_BELOW_MIN: &str = "errBmin";
pub const ERR_ABOVE_MAX: &str = "errAmax";
pub const ERR_INVALID_RECEIVER: &str = "errIrcv";
pub const ERR_INVALID_MBR_AMOUNT: &str = "errImba";
pub const ERR_INVALID_MBR_RECIPIENT: &str = "errImbr";
pub const ERR_BAD_METHOD_GATE_NEEDED: &str = "errBmgn";
pub const ERR_ALREADY_ENTERED: &str = "errAent";
pub const ERR_ENTRY_DOES_NOT_EXIST: &str = "errEdne";
pub const ERR_FAILED_TO_GET_SEED: &str = "errFtgs";
pub const ERR_WINNER_ALREADY_FOUND: &str = "errWafd";
pub const ERR_WINNER_ALREADY_DRAWN: &str = "errWadr";
pub const ERR_WINNER_NOT_FOUND: &str = "errWnfd";
pub const ERR_NO_WINNING_TICKET_YET: &str = "errNwty";
pub const ERR_PRIZE_ALREADY_CLAIMED: &str = "errPacl";
pub const ERR_PRIZE_NOT_CLAIMED: &str = "errPncl";
pub const ERR_ALL_REFUNDS_COMPLETE: &str = "errArfc";
pub const ERR_REFUNDS_NOT_COMPLETE: &str = "errRfnc";
pub const ERR_TICKETS_NOT_RECLAIMED: &str = "errTnrc";
pub const ERR_BOXES_ARENT_CLEARED: &str = "errBncl";
pub const ERR_STILL_HAS_WEIGHTS_BOXES: &str = "errShwb";
pub const ERR_MUST_ALLOCATE_AT_LEAST_FOUR_HIGHEST_BIDS_CHUNKS: &str = "errMalf";
pub const ERR_MUST_ALLOCATE_AT_MOST_FIFTEEN_HIGHEST_BIDS_CHUNKS: &str = "errMamf";
pub const ERR_RAFFLE_FULL: &str = "errRful";
pub const MARKETPLACE_NOT_OPTED_INTO_TICKET_ASSET: &str = "MNOT";
pub const ERR_APP_CREATOR_NOT_FOUND: &str = "errAcnf";
pub const ERR_NOT_A_RAFFLE: &str = "errNraf";
pub const ERR_INVALID_TICKET_BOUNDS: &str = "errItbd";
pub const ERR_PRIZE_IS_TICKET_ASSET: &str = "errPita";
pub const ERR_NOT_SELLER: &str = "errNslr";
pub const ERR_PRIZE_SEIZABLE: &str = "errPszb";
pub const ERR_BEACON_NOT_READY: &str = "errBnrd";

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct EntryData {
    pub account: Address,
    pub marketplace: Address,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FindWinnerCursors {
    pub index: u64,
    pub amountIndex: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RaffleMBRData {
    pub entries: u64,
    pub weights: u64,
    pub entriesByAddress: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FunderInfo {
    pub account: Address,
    pub amount: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RaffleState {
    pub ticketAsset: u64,
    pub startTimestamp: u64,
    pub endTimestamp: u64,
    pub seller: Address,
    pub minTickets: u64,
    pub maxTickets: u64,
    pub entryCount: u64,
    pub ticketCount: u64,
    pub winningTicket: u64,
    pub winner: Address,
    pub prize: u64,
    pub prizeClaimed: bool,
    pub gateID: u64,
    pub vrfFailureCount: u64,
    pub entryID: u64,
    pub refundMBRCursor: u64,
    pub minEntries: u64,
    pub failed: bool,
    pub raffleRound: u64,
}

// NFTFees raw layout (15 uint64s) from DAO global "nft_fees".
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NftFees {
    pub marketplaceSalePercentageMin: u64,
    pub marketplaceSalePercentageMax: u64,
    pub marketplaceComposablePercentage: u64,
    pub marketplaceRoyaltyDefaultPercentage: u64,
    pub shuffleSalePercentage: u64,
    pub omnigemSaleFee: u64,
    pub auctionCreationFee: u64,
    pub auctionSaleImpactTaxMin: u64,
    pub auctionSaleImpactTaxMax: u64,
    pub auctionComposablePercentage: u64,
    pub auctionRafflePercentage: u64,
    pub raffleCreationFee: u64,
    pub raffleSaleImpactTaxMin: u64,
    pub raffleSaleImpactTaxMax: u64,
    pub raffleComposablePercentage: u64,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AkitaSocialAppList {
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
}

pub fn get_social_app_list(dao: u64) -> AkitaSocialAppList {
    let b = app_global_bytes(dao, b"sal");
    assert(b.len() == 32);
    AkitaSocialAppList {
        social: b.extract_u64(0),
        graph: b.extract_u64(8),
        impact: b.extract_u64(16),
        moderation: b.extract_u64(24),
    }
}

pub fn get_nft_fees(dao: u64) -> NftFees {
    let b = app_global_bytes(dao, b"nft_fees");
    assert(b.len() == 120);
    NftFees {
        marketplaceSalePercentageMin: b.extract_u64(0),
        marketplaceSalePercentageMax: b.extract_u64(8),
        marketplaceComposablePercentage: b.extract_u64(16),
        marketplaceRoyaltyDefaultPercentage: b.extract_u64(24),
        shuffleSalePercentage: b.extract_u64(32),
        omnigemSaleFee: b.extract_u64(40),
        auctionCreationFee: b.extract_u64(48),
        auctionSaleImpactTaxMin: b.extract_u64(56),
        auctionSaleImpactTaxMax: b.extract_u64(64),
        auctionComposablePercentage: b.extract_u64(72),
        auctionRafflePercentage: b.extract_u64(80),
        raffleCreationFee: b.extract_u64(88),
        raffleSaleImpactTaxMin: b.extract_u64(96),
        raffleSaleImpactTaxMax: b.extract_u64(104),
        raffleComposablePercentage: b.extract_u64(112),
    }
}

pub fn impact_range(impact: u64, min: u64, max: u64) -> u64 {
    let min_impact = if impact > 1 { impact - 1 } else { 1 };
    max - (((max - min) * min_impact) / IMPACT_DIVISOR)
}

pub fn get_user_impact(dao: u64, account: Address) -> u64 {
    let impact_app = get_social_app_list_impact(dao);
    AbiCall::new(AppId(impact_app), puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::get_user_impact)).args((account,)).submit_ret::<u64>()
}

pub fn royalties(dao: u64, asset: AssetId, name: String, proof: Array<FixedBytes<32>>) -> u64 {
    if proof.len() == 0 {
        return CREATOR_ROYALTY_DEFAULT;
    }
    let meta = get_akita_app_list_field::<72>(dao);
    let leaf = intrinsics::sha256(intrinsics::sha256(Bytes::from_u64(asset.0)));
    let royalty_string: String = __puya_client_AkitaRaffleCollectibleCommonAbi::verified_must_read(AppId(meta), asset.creator(), name, FixedBytes::<32>::from_bytes(leaf), proof, 1u64, String::from_str("royalty")).submit_ret();
    let mut creator_royalty: u64 = 0;
    let raw = royalty_string.as_bytes();
    if raw.len() > 0 {
        creator_royalty = raw.as_u64();
    }
    if creator_royalty > CREATOR_ROYALTY_MAX_SINGLE {
        return CREATOR_ROYALTY_MAX_SINGLE;
    }
    creator_royalty
}

pub fn get_prize_box_owner(dao: u64, prize_box: u64) -> Address {
    let expected_creator = app_address_of(get_akita_app_list_field::<24>(dao));
    puya_sdk::assert_msg(AppId(prize_box).creator() == expected_creator, "errNapb");
    let raw = app_global_bytes(prize_box, b"owner");
    Address::from_bytes(raw)
}

pub fn get_funder(app_id: u64) -> FunderInfo {
    let raw = app_global_bytes(app_id, RAFFLE_KEY_FUNDER);
    <FunderInfo as Arc4Codec>::arc4_decode(raw)
}

pub fn disbursement_cost(count: u64) -> u64 {
    (MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR) * count
}

pub fn rewards_opt_in_cost(dao: u64, asset: u64) -> u64 {
    if asset != 0 {
        let rewards_app = get_akita_app_list_field::<8>(dao);
        if !app_address_of(rewards_app).is_opted_in_asset(AssetId(asset)) {
            return global::asset_opt_in_min_balance();
        }
    }
    0
}

pub fn released_refund(recorded: u64, balance_before: u64, min_before: u64, forwarded: u64) -> u64 {
    let self_addr = global::current_application_address();
    let gross = self_addr.balance() + forwarded;
    let received = if gross > balance_before { gross - balance_before } else { 0 };
    let min_after = self_addr.min_balance();
    let released = if min_before > min_after { min_before - min_after } else { 0 };
    let refund = received + released;
    if refund > recorded { recorded } else { refund }
}

pub fn program_pages(approval_size: u64, clear_size: u64) -> u64 {
    let pages = (approval_size + clear_size + 2_048 - 1) / 2_048;
    puya_sdk::logged_assert!(pages <= MAX_PROGRAM_TOTAL_PAGES, "errPtlg");
    pages
}

pub fn program_extra_pages(approval_size: u64, clear_size: u64, min_extra_pages: u64) -> u64 {
    let pages = program_pages(approval_size, clear_size);
    let extra = if pages > 0 { pages - 1 } else { 0 };
    if extra > min_extra_pages { extra } else { min_extra_pages }
}

pub fn program_pages_mbr(extra_pages: u64) -> u64 {
    MIN_PROGRAM_PAGES * (1 + extra_pages)
}

pub fn boxed_program_size(box_key: Bytes) -> u64 {
    let (size, exists) = intrinsics::box_len(box_key);
    puya_sdk::logged_assert!(exists, "errCnst");
    size
}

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

// ============================================================================
// CollectibleVariations constants, types and events
// ============================================================================

pub const CV_MAX_SLOT_BYTES: u64 = 23;
pub const CV_MAX_VALUE_BYTES: u64 = 4096;
pub const CV_MAX_FLAT_BYTES: u64 = 768;
pub const CV_MAX_PROOF_LEVELS: u64 = 24;
pub const CV_MAX_ALLOW_WRITERS: u64 = 8;

pub const CV_FORMAT_V1: u64 = 1;
pub const CV_V_FLAGS: u64 = 1;
pub const CV_V_KIND: u64 = 2;
pub const CV_V_SUB: u64 = 3;
pub const CV_V_REVISION: u64 = 4;
pub const CV_V_FLAT_LEN: u64 = 12;
pub const CV_V_HOLDER: u64 = 14;
pub const CV_V_DECIMALS: u64 = 46;
pub const CV_V_FLAT_COLLECTIBLE: u64 = 14;
pub const CV_V_FLAT_HOLDER: u64 = 47;
pub const CV_FLAG_LOCKED: u64 = 0x80;
pub const CV_FLAG_HOLDER_SCOPE: u64 = 0x01;
pub const CV_KIND_IMAGE: u64 = 1;
pub const CV_KIND_RENDER_BUNDLE: u64 = 2;

pub const CV_M_FLAGS: u64 = 1;
pub const CV_M_DECIMALS: u64 = 2;
pub const CV_M_REVISION: u64 = 3;
pub const CV_M_CREATOR_LEN: u64 = 11;
pub const CV_M_HOLDER_LEN: u64 = 13;
pub const CV_M_CREATOR_DEPOSIT: u64 = 15;
pub const CV_M_HOLDER_DEPOSIT: u64 = 23;
pub const CV_M_SECTIONS: u64 = 31;
pub const CV_MAIN_CREATOR_LOCKED: u64 = 0x80;
pub const CV_HOLDER_SECTION_PREFIX: u64 = 32;

pub const CV_ROLE_NONE: u64 = 0;
pub const CV_ROLE_CREATOR: u64 = 1;
pub const CV_ROLE_HOLDER: u64 = 2;

pub const CV_P_FLAGS: u64 = 1;
pub const CV_P_REVISION: u64 = 2;
pub const CV_P_SETS: u64 = 10;
pub const CV_G_REVISION: u64 = 1;
pub const CV_G_SET: u64 = 9;
pub const CV_POLICY_LOCKED: u64 = 0x80;
pub const CV_POLICY_HOLDER_PINS_COLLECTIBLE_ONLY: u64 = 0x02;
pub const CV_POLICY_MANAGER_WRITES: u64 = 0x01;

pub const CV_WRITER_SET_CLOSED: u64 = 0;
pub const CV_WRITER_SET_OPEN: u64 = 1;
pub const CV_WRITER_SET_ALLOW: u64 = 2;
pub const CV_WRITER_SET_DELEGATE: u64 = 3;
pub const CV_WRITER_SET_META: u64 = 4;

pub const CV_REMOVED_NONE: u64 = 0;
pub const CV_REMOVED_PURGED: u64 = 1;
pub const CV_REMOVED_BY_WRITER: u64 = 2;
pub const CV_REMOVED_VOID: u64 = 3;
pub const CV_REMOVED_BY_HOLDER: u64 = 4;
pub const CV_REMOVED_BY_CREATOR: u64 = 5;
pub const CV_REMOVED_BY_ASSET_CREATOR: u64 = 6;

pub const CV_MBR_NULL: u64 = 0;
pub const CV_MBR_POSITIVE: u64 = 1;
pub const CV_MBR_NEGATIVE: u64 = 255;

pub const CV_IF_ANY: u64 = u64::MAX;
pub const CV_PLAIN_ASA: u64 = 0;

pub const ERR_CV_ASSET_MISSING: &str = "errCvAm";
pub const ERR_CV_ASSET_EXISTS: &str = "errCvAe";
pub const ERR_CV_BAD_ARGUMENT: &str = "errCvBa";
pub const ERR_CV_TOO_LARGE: &str = "errCvTl";
pub const ERR_CV_NOT_AUTHORIZED: &str = "errCvNa";
pub const ERR_CV_NOT_HOLDER: &str = "errCvNh";
pub const ERR_CV_NOT_CREATOR: &str = "errCvNc";
pub const ERR_CV_LOCKED: &str = "errCvLk";
pub const ERR_CV_PRECONDITION_FAILED: &str = "errCvPf";
pub const ERR_CV_SOURCE_MISSING: &str = "errCvSm";
pub const ERR_CV_SOURCE_CHANGED: &str = "errCvSc";
pub const ERR_CV_SOURCE_NOT_ALLOWED: &str = "errCvSn";
pub const ERR_CV_NOT_SINGLE_UNIT: &str = "errCvSu";
pub const ERR_CV_DEPOSIT_MISMATCH: &str = "errCvDm";
pub const ERR_CV_BAD_SMART_ASA: &str = "errCvBs";
pub const ERR_CV_BAD_PURGE: &str = "errCvBp";

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MbrDelta {
    pub sign: u8,
    pub amount: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WriteResult {
    pub revision: u64,
    pub changed: bool,
    pub mbr: MbrDelta,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RemoveResult {
    pub removed: bool,
    pub reason: u8,
    pub refund: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MainView {
    pub role: u8,
    pub pin: Bytes,
}

#[allow(non_snake_case)]
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VariationWritten {
    pub asset: u64,
    pub writer: Address,
    pub slot: Bytes,
    pub revision: u64,
    pub flags: u8,
    pub kind: u8,
    pub round: u64,
    pub timestamp: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VariationDeleted {
    pub asset: u64,
    pub writer: Address,
    pub slot: Bytes,
    pub lastRevision: u64,
    pub reason: u8,
    pub round: u64,
    pub timestamp: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MainChanged {
    pub asset: u64,
    pub revision: u64,
    pub role: u8,
    pub cleared: bool,
    pub round: u64,
    pub timestamp: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PolicyChanged {
    pub asset: u64,
    pub manager: Address,
    pub revision: u64,
    pub flags: u8,
    pub deleted: bool,
    pub round: u64,
    pub timestamp: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GrantChanged {
    pub holder: Address,
    pub revision: u64,
    pub deleted: bool,
    pub round: u64,
    pub timestamp: u64,
}



pub fn cv_meta_root_name(tag: &[u8], box_name: Bytes) -> String {
    let hash = intrinsics::sha256(box_name);
    let mut out = Bytes::from_slice(tag);
    let mut i: u64 = 0;
    while i < 18 {
        let n = hash.extract(i, 3).as_u64();
        let mut shift: u64 = 24;
        while shift > 0 {
            let index = (n >> (shift - 6)) & 63;
            let alphabet = Bytes::from_slice(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_");
            out = out.concat(alphabet.extract(index, 1));
            shift -= 6;
        }
        i += 3;
    }
    String::from_bytes_unchecked(out)
}

// ============================================================================
// PCG64 helper (utils/types/lib_pcg)
// ============================================================================

pub const PCG_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
pub const PCG_FIRST_INCREMENT: u64 = 1_442_695_040_888_963_407;
pub const PCG_SECOND_INCREMENT: u64 = 1_442_695_040_888_963_409;

pub fn pcg_u64_twos(value: u64) -> u64 {
    ops::addw(!value, 1).1
}

pub fn pcg32_step(state: u64, incr: u64) -> u64 {
    let (_, mul_low) = ops::mulw(state, PCG_MULTIPLIER);
    ops::addw(mul_low, incr).1
}

pub fn pcg32_output(state: u64) -> u64 {
    let xorshifted = (ops::shr(ops::shr(state, 18) ^ state, 27)) & 0xFFFF_FFFFu64;
    let rot = ops::shr(state, 59);
    ops::shr(xorshifted, rot) | (ops::shl(xorshifted, pcg_u64_twos(rot) & 31) & 0xFFFF_FFFFu64)
}

pub fn pcg32_init(initial_state: u64, incr: u64) -> u64 {
    let state = pcg32_step(0, incr);
    let add_low = ops::addw(state, initial_state).1;
    pcg32_step(add_low, incr)
}

pub fn pcg64_init(seed: Bytes) -> (u64, u64) {
    puya_sdk::logged_assert!(seed.len() == 16, "errIrsd");
    (
        pcg32_init(seed.extract_u64(0), PCG_FIRST_INCREMENT),
        pcg32_init(seed.extract_u64(8), PCG_SECOND_INCREMENT),
    )
}

pub fn pcg64_unbounded_random(state: (u64, u64)) -> ((u64, u64), u64) {
    let new_state1 = pcg32_step(state.0, PCG_FIRST_INCREMENT);
    let inc2 = if new_state1 == 0 {
        ops::shl(PCG_SECOND_INCREMENT, 1)
    } else {
        PCG_SECOND_INCREMENT
    };
    let new_state2 = pcg32_step(state.1, inc2);
    (
        (new_state1, new_state2),
        ops::shl(pcg32_output(state.0), 32) | pcg32_output(state.1),
    )
}

pub fn pcg64_random_one(
    mut state: (u64, u64),
    lower_bound: u64,
    upper_bound: u64,
) -> ((u64, u64), u64) {
    let absolute_bound: u64;
    if lower_bound == 0 && upper_bound == 0 {
        let (new_state, n) = pcg64_unbounded_random(state);
        return (new_state, n);
    }
    if upper_bound != 0 {
        puya_sdk::logged_assert!(upper_bound > 1, "errIrbd");
        puya_sdk::logged_assert!(lower_bound < upper_bound - 1, "errIrbd");
        absolute_bound = upper_bound - lower_bound;
    } else {
        puya_sdk::logged_assert!(lower_bound < u64::MAX, "errIrbd");
        absolute_bound = ops::addw(!lower_bound, 1).1;
    }
    let threshold = pcg_u64_twos(absolute_bound) % absolute_bound;
    loop {
        let (new_state, candidate) = pcg64_unbounded_random(state);
        state = new_state;
        if candidate >= threshold {
            return (state, (candidate % absolute_bound) + lower_bound);
        }
    }
}

// ============================================================================
// Shared Akita base / fee-generator contract traits
// ============================================================================

/// `AkitaBaseContract` storage (`version`, `akitaDAO`), composed with the fee-generator state.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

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

/// `FactoryContract` storage (`childContractVersion`, `boxedContract`), extending the
/// Akita base/fee-generator state.
#[puya_sdk::contract]
pub trait FactoryState: FeeGeneratorState {
    /// the version of the child contract program
    #[state(name = "childContractVersion")]
    fn child_contract_version(&self) -> GlobalState<String>;

    /// the boxed child contract approval program
    #[state(key = "bc", name = "boxedContract")]
    fn boxed_contract(&self) -> Box<Bytes>;
}

/// Shared factory program helpers and ABI methods.
#[puya_sdk::contract]
pub trait FactoryBase: FactoryState {
    fn child_approval_chunk(&self, index: u64) -> Bytes {
        boxed_program_chunk(Bytes::from_slice(b"bc"), index)
    }

    fn child_approval_size(&self) -> u64 {
        boxed_program_size(Bytes::from_slice(b"bc"))
    }

    fn child_extra_pages(&self, clear_size: u64) -> u64 {
        program_extra_pages(
            self.child_approval_size(),
            clear_size,
            LEGACY_CHILD_EXTRA_PROGRAM_PAGES,
        )
    }

    fn child_pages_mbr(&self, clear_size: u64) -> u64 {
        program_pages_mbr(self.child_extra_pages(clear_size))
    }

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

    #[puya_sdk::method]
    fn initBoxedContract(&self, version: String, size: u64) {
        let dao = self.akita_dao().get();
        let (daoWalletId, _) = intrinsics::app_global_get_ex_u64(
            dao,
            Bytes::from_slice(b"wallet"),
        );
        let allowed = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == app_address_of(daoWalletId)
        };
        puya_sdk::logged_assert!(allowed, "errNdao");
        self.child_contract_version().set(version);
        if !self.boxed_contract().exists() {
            let _ = self.boxed_contract().create(size);
        } else {
            self.boxed_contract().resize(size);
        }
    }

    #[puya_sdk::method]
    fn loadBoxedContract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls: u64 = offset / 2032;
        let txn = Transaction::from_group_index(
            tx::group_index() - expectedPreviousCalls - 1,
        );
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0)
                    == puya_sdk::arc4::method_selector(<AkitaRaffleCollectibleCommonAbiMarker as AkitaRaffleCollectibleCommonAbi>::init_boxed_contract)
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        puya_sdk::logged_assert!(self.boxed_contract().exists(), "errCnst");
        self.boxed_contract().replace(offset, data);
    }

    #[puya_sdk::method]
    fn deleteBoxedContract(&self) {
        let dao = self.akita_dao().get();
        let wallet = get_akita_dao_wallet_id(dao);
        puya_sdk::logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        let _ = self.boxed_contract().delete();
    }

    #[puya_sdk::method(name = "optIn")]
    fn optIn(&self, payment: PaymentTxn, asset: u64) {
        let dao = self.akita_dao().get();
        let escrow = self.akita_dao_escrow().get();
        let count = split_opt_in_count(app_address_of(escrow.app), asset);
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        puya_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );
        AbiAssetTransfer::new(AssetId(asset), global::current_application_address(), 0).submit();
        if count > 0 && !escrow.name.is_empty() {
            let _ = opt_akita_escrow_in_and_send(dao, escrow, asset, 0);
        }
    }

    #[puya_sdk::method(name = "optInCost", readonly = true)]
    fn optInCost(&self, asset: u64) -> u64 {
        let dao = self.akita_dao().get();
        let escrow = self.akita_dao_escrow().get();
        let count = split_opt_in_count(app_address_of(escrow.app), asset);
        global::asset_opt_in_min_balance() * (1 + count)
    }
}

/// Fee-generator base methods; default bodies reach the shared state trait getters.
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method]
    fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        let dao = self.akita_dao().get();
        let wallet = get_akita_dao_wallet_id(dao);
        puya_sdk::logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }
}

/// `AkitaBaseContract` methods; default bodies reach the shared state trait getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        let dao = self.akita_dao().get();
        let wallet = get_akita_dao_wallet_id(dao);
        puya_sdk::logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        let updatePlugin = get_plugin_app_list_field::<16>(dao);
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        let wallet = get_akita_dao_wallet_id(self.akita_dao().get());
        puya_sdk::logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    fn opUp(&self) {}
}

/// `RaffleFactory` MBR metadata, ordered after the shared base methods on the factory.
#[puya_sdk::contract]
pub trait RaffleFactoryBase {
    #[puya_sdk::method(readonly)]
    fn mbr(&self) -> RaffleMBRData {
        RaffleMBRData {
            entries: ENTRIES_MBR,
            weights: WEIGHTS_MBR,
            entriesByAddress: ENTRIES_BY_ADDRESS_MBR,
        }
    }
}

/// `Raffle` custom opt-in flow, ordered after the shared base methods.
#[puya_sdk::contract]
pub trait RaffleBase {
    #[puya_sdk::method(name = "optin")]
    fn optin(&self, payment: PaymentTxn, asset: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errForb"
        );
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        puya_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance(),
            "errIpma"
        );
        AbiAssetTransfer::new(AssetId(asset), global::current_application_address(), 0).submit();
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaRaffleCollectibleCommonAbi {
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
    #[puya_sdk::method(name = "getUserImpact")]
    fn get_user_impact(&self, arg0: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "verifiedMustRead")]
    fn verified_must_read(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64, arg5: puya_sdk::String) -> puya_sdk::String;
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: puya_sdk::String, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaRaffleCollectibleCommonAbiMarker;
impl AkitaRaffleCollectibleCommonAbi for AkitaRaffleCollectibleCommonAbiMarker {}

