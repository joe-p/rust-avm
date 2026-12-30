//! Constants, ARC-4 structs, DAO/wallet/gate/rewards helpers and shared base behavior for the
//! Akita `Subscriptions` port (`smart_contracts/subscriptions/*` and shared `utils/*`).

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{PaymentTransaction, Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Box, Bytes, FixedBytes, GlobalState, OnCompletion,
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
    resolve_principal(get_akita_app_list(dao).wallet, hint)
}

pub fn quote_referrer_of(dao: u64, hint: u64) -> Address {
    quote_referrer(get_akita_app_list(dao).wallet, hint)
}

pub fn owns_at_rest_of(dao: u64, wallet: u64, account: Address) -> bool {
    owns_at_rest(get_akita_app_list(dao).wallet, wallet, account)
}

pub fn at_rest_principal_of(
    dao: u64,
    account: Address,
    wallet: u64,
    stored: Address,
) -> Address {
    at_rest_principal(get_akita_app_list(dao).wallet, account, wallet, stored)
}

// --- Legacy registry helpers ----------------------------------------------------------------

pub fn legacy_wallet_id(escrow_factory: u64, wallet_factory: u64, address: Address) -> u64 {
    let data: Bytes = __puya_client_EscrowFactoryAbi::get(AppId(escrow_factory), address).submit_ret();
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
    let apps = get_akita_app_list(dao);
    let escrow_factory = get_other_app_list(dao).escrow;
    legacy_wallet_id(escrow_factory, apps.wallet, address)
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
    gate_txn.app_id().0 == get_akita_app_list(dao).gate
        && gate_txn.on_completion() == OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0)
            == puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check)
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn gate_check_ctx(gate_idx: u64, dao: u64, ctx: GateCtx, id: u64) -> bool {
    let gate_txn = Transaction::from_group_index(gate_idx);
    gate_txn.app_id().0 == get_akita_app_list(dao).gate
        && gate_txn.on_completion() == OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0)
            == puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check_for)
        && gate_txn.app_args(1) == ctx.arc4_encode()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

// --- Rewards / referral disbursement helpers ------------------------------------------------

pub fn split_opt_in_count(escrow: Address, asset: u64) -> u64 {
    if escrow.is_opted_in_asset(AssetId(asset)) { 0 } else { 1 }
}

pub fn cost_instant_disbursement(dao: u64, asset: u64, allocations_length: u64) -> u64 {
    let rewards_app = get_akita_app_list(dao).rewards;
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::opt_in));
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_disbursement));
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_instant_asa_disbursement));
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
    let rewards_app = get_akita_app_list(dao).rewards;
    let id: u64;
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
    let infos: Array<(u64, Address, bool)> = __puya_client_AkitaAuctionPollCommonAbi::arc58_get_escrows(AppId(wallet_id), names).submit_ret();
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
    let revenue_manager = get_plugin_app_list(dao).revenueManager;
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin));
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
    itxn::field_application_args(puya_sdk::arc4::method_selector(<RevenueManagerAbiMarker as RevenueManagerAbi>::opt_in));
    itxn::field_application_args(wallet_id.arc4_encode());
    itxn::field_application_args(true.arc4_encode());
    itxn::field_application_args(assets.arc4_encode());
    itxn::field_fee(0);

    // 4. wallet.arc58_verifyAuthAddress()
    itxn::next();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(wallet_id));
    itxn::field_application_args(puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_verify_auth_address));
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
// Auction / Poll group constants, ARC-4 structs and helpers
// ============================================================================

pub const ERR_MUST_BE_CALLED_FROM_FACTORY: &str = "errMbff";
pub const ERR_INVALID_APP: &str = "errIapp";
pub const ERR_NOT_OPTED_IN: &str = "errNopt";
pub const ERR_BIDS_MUST_ALWAYS_INCREASE: &str = "errBinc";
pub const ERR_END_MUST_BE_AT_LEAST_FIVE_MINUTES_AFTER_START: &str = "errEmfm";
pub const ERR_NOT_AN_AUCTION: &str = "errNauc";
pub const ERR_NOT_APPLICABLE_TO_THIS_AUCTION: &str = "errNapp";
pub const ERR_AUCTION_NOT_LIVE: &str = "errAnlv";
pub const ERR_AUCTION_HAS_NOT_ENDED: &str = "errAhne";
pub const ERR_AUCTION_ALREADY_STARTED: &str = "errAast";
pub const ERR_NOT_ENOUGH_TIME: &str = "errNetm";
pub const ERR_PRIZE_ALREADY_CLAIMED: &str = "errPacl";
pub const ERR_PRIZE_NOT_CLAIMED: &str = "errPznc";
pub const ERR_CANNOT_REFUND_MOST_RECENT_BID: &str = "errCrmr";
pub const ERR_BID_NOT_FOUND: &str = "errBnfd";
pub const ERR_BID_ALREADY_REFUNDED: &str = "errBarf";
pub const ERR_TOO_MANY_PARTICIPANTS: &str = "errTmpt";
pub const ERR_WINNER_ALREADY_DRAWN: &str = "errWadr";
pub const ERR_WINNING_NUMBER_NOT_FOUND: &str = "errWnnf";
pub const ERR_WINNER_ALREADY_FOUND: &str = "errWafd";
pub const ERR_WINNER_NOT_FOUND: &str = "errWnfd";
pub const ERR_RAFFLE_NOT_PRIZE_CLAIMED: &str = "errRnpc";
pub const ERR_RAFFLE_ALREADY_PRIZE_CLAIMED: &str = "errRapc";
pub const ERR_RAFFLE_WINNER_NOT_FOUND: &str = "errRwnf";
pub const ERR_RAFFLE_WINNER_HAS_NOT_CLAIMED: &str = "errRwhc";
pub const ERR_ALL_REFUNDS_COMPLETE: &str = "errArfc";
pub const ERR_NOT_ALL_REFUNDS_COMPLETE: &str = "errNarc";
pub const ERR_STILL_HAS_HIGHEST_BIDS_BOXES: &str = "errShbb";
pub const ERR_CANNOT_OUTBID_SELF: &str = "errCobs";
pub const ERR_STARTING_BID_REQUIRED: &str = "errSbrq";
pub const ERR_PRIZE_IS_BID_ASSET: &str = "errPiba";
pub const ERR_PRIZE_SEIZABLE: &str = "errPszb";
pub const ERR_WEIGHTS_NEED_BID_FEE: &str = "errWnbf";
pub const ERR_FEE_AUCTION_NEEDS_WEIGHTS: &str = "errFanw";
pub const ERR_BEACON_NOT_READY: &str = "errBnrd";
pub const ERR_BAD_METHOD_PRIZE_BOX_TRANSFER_NEEDED: &str = "errBmpt";
pub const ERR_NOT_A_PRIZE_BOX: &str = "errNapb";
pub const ERR_NOT_PRIZE_BOX_OWNER: &str = "errNpbo";
pub const ERR_CONTRACT_NOT_SET: &str = "errCnst";
pub const ERR_INVALID_CALL_ORDER: &str = "errIcor";
pub const ERR_FORBIDDEN: &str = "errForb";
pub const ERR_NOT_A_POLL: &str = "errNapl";

// Poll errors
pub const ERR_BAD_DEPLOYER: &str = "errBdep";
pub const ERR_NOT_CREATOR: &str = "errNcre";
pub const ERR_INVALID_END_TIME: &str = "errIetm";
pub const ERR_INVALID_POLL_TYPE: &str = "errIpty";
pub const ERR_INVALID_OPTION_COUNT: &str = "errIopc";
pub const ERR_INVALID_MAX_SELECTION: &str = "errImxs";
pub const ERR_POLL_ENDED: &str = "errPend";
pub const ERR_POLL_ACTIVE: &str = "errPact";
pub const ERR_STILL_HAS_VOTE_BOXES: &str = "errShvb";
pub const ERR_MUST_BE_CALLED_FROM_FACTORY_POLL: &str = "errMcff";
pub const ERR_ALREADY_VOTED: &str = "errAvot";
pub const ERR_INVALID_VOTE: &str = "errIvot";
pub const ERR_INVALID_VOTE_COUNT: &str = "errIvct";
pub const ERR_INVALID_VOTE_OPTION: &str = "errIvop";
pub const ERR_NOT_VOTED: &str = "errNvot";

// State keys
pub const GS_KEY_FUNDER: &[u8] = b"funder";
pub const GS_KEY_CHILD_CONTRACT_VERSION: &[u8] = b"child_contract_version";
pub const BOX_KEY_BOXED_CONTRACT: &[u8] = b"bc";
pub const DAO_KEY_NFT_FEES: &[u8] = b"nft_fees";
pub const DAO_KEY_SOCIAL_APP_LIST: &[u8] = b"sal";
pub const PRIZE_BOX_KEY_OWNER: &[u8] = b"owner";
pub const AUCTION_KEY_SELLER: &[u8] = b"seller";

pub const GSM1_IMPACT_DIVISOR: u64 = 1_000;
pub const CREATOR_ROYALTY_DEFAULT: u64 = 5_000;
pub const CREATOR_ROYALTY_MAX_SINGLE: u64 = 50_000;
pub const IMPACT_DIVISOR: u64 = 1_000;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const MAX_PROGRAM_TOTAL_PAGES: u64 = 8;
pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const LEGACY_CHILD_EXTRA_PROGRAM_PAGES: u64 = 3;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4096;
pub const MAX_UINT64: u64 = u64::MAX;

// Auction constants
pub const AUCTION_KEY_PRIZE: &[u8] = b"prize";
pub const AUCTION_KEY_IS_PRIZE_BOX: &[u8] = b"is_prize_box";
pub const AUCTION_KEY_PRIZE_CLAIMED: &[u8] = b"prize_claimed";
pub const AUCTION_KEY_BID_ASSET: &[u8] = b"bid_asset";
pub const AUCTION_KEY_BID_FEE: &[u8] = b"bid_fee";
pub const AUCTION_KEY_STARTING_BID: &[u8] = b"starting_bid";
pub const AUCTION_KEY_BID_MINIMUM_INCREASE: &[u8] = b"bid_minimum_increase";
pub const AUCTION_KEY_START_TIMESTAMP: &[u8] = b"start_timestamp";
pub const AUCTION_KEY_END_TIMESTAMP: &[u8] = b"end_timestamp";
pub const AUCTION_KEY_CREATOR_ROYALTY: &[u8] = b"creator_royalty";
pub const AUCTION_KEY_MARKETPLACE: &[u8] = b"marketplace";
pub const AUCTION_KEY_MARKETPLACE_ROYALTIES: &[u8] = b"marketplace_royalties";
pub const AUCTION_KEY_GATE_ID: &[u8] = b"gate_id";
pub const AUCTION_KEY_VRF_FAILURE_COUNT: &[u8] = b"vrf_failure_count";
pub const AUCTION_KEY_REFUND_COUNT: &[u8] = b"refund_count";
pub const AUCTION_KEY_BID_TOTAL: &[u8] = b"bid_total";
pub const AUCTION_KEY_WEIGHTED_BID_TOTAL: &[u8] = b"weighted_bid_total";
pub const AUCTION_KEY_HIGHEST_BID: &[u8] = b"highest_bid";
pub const AUCTION_KEY_BID_ID: &[u8] = b"bid_id";
pub const AUCTION_KEY_RAFFLE_AMOUNT: &[u8] = b"raffle_amount";
pub const AUCTION_KEY_RAFFLE_PRIZE_CLAIMED: &[u8] = b"raffle_prize_claimed";
pub const AUCTION_KEY_UNIQUE_ADDRESS_COUNT: &[u8] = b"unique_address_count";
pub const AUCTION_KEY_WEIGHTS_BOX_COUNT: &[u8] = b"weights_box_count";
pub const AUCTION_KEY_FIND_WINNER_CURSORS: &[u8] = b"find_winner_cursors";
pub const AUCTION_KEY_REFUND_MBR_CURSOR: &[u8] = b"refund_mbr_cursor";
pub const AUCTION_KEY_WINNING_TICKET: &[u8] = b"winning_ticket";
pub const AUCTION_KEY_RAFFLE_WINNER: &[u8] = b"raffle_winner";
pub const AUCTION_KEY_SALT: &[u8] = b"salt";
pub const AUCTION_KEY_RAFFLE_ROUND: &[u8] = b"raffle_round";
pub const AUCTION_KEY_SELLER_REFERRER: &[u8] = b"seller_referrer";

pub const AUCTION_BOX_PREFIX_BIDS: &[u8] = b"b";
pub const AUCTION_BOX_PREFIX_WEIGHTS: &[u8] = b"w";
pub const AUCTION_BOX_PREFIX_BIDS_BY_ADDRESS: &[u8] = b"a";
pub const AUCTION_BOX_PREFIX_LOCATIONS: &[u8] = b"l";
pub const AUCTION_BOX_KEY_WEIGHT_TOTALS: &[u8] = b"t";

pub const SNIPE_RANGE: u64 = 120;
pub const SNIPE_EXTENSION: u64 = 300;
pub const CHUNK_SIZE: u64 = 4096;
pub const AUCTION_MBR_BIDS: u64 = 35_300;
pub const AUCTION_MBR_BIDS_BY_ADDRESS: u64 = 18_900;
pub const AUCTION_MBR_LOCATIONS: u64 = 31_400;
pub const AUCTION_MBR_WEIGHTS: u64 = 2_900;
pub const AUCTION_REFUND_DISBURSEMENT_MBR: u64 = 79_800;
pub const MAX_WEIGHTS_BOXES: u64 = 4096;
pub const MAX_BOX_SKIPS_PER_CALL: u64 = 64;
pub const DRAW_DELAY_ROUNDS: u64 = 8;
pub const BEACON_ROUND_INTERVAL: u64 = 8;
pub const BEACON_LAG_ROUNDS: u64 = 4;
pub const BEACON_MAX_WAIT_ROUNDS: u64 = 1_000;
pub const POLL_VOTES_MBR: u64 = 15_300;

pub const POLL_TYPE_SINGLE_CHOICE: u8 = 10;
pub const POLL_TYPE_MULTIPLE_CHOICE: u8 = 20;
pub const POLL_TYPE_SINGLE_CHOICE_IMPACT: u8 = 30;
pub const POLL_TYPE_MULTIPLE_CHOICE_IMPACT: u8 = 40;

pub const AUCTION_CLEAR_STATE_PROGRAM: &[u8] = &[0x0b, 0x81, 0x01, 0x43];

// ABI selectors
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_PRIZE_BOX_TRANSFER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PrizeBoxAbiMarker as PrizeBoxAbi>::transfer)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_OPTIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::optin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_INIT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::init)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_DELETE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollAbiMarker as PollAbi>::delete_application)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_CANCEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::cancel)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_POLL_DELETE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollAbiMarker as PollAbi>::delete_application)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_FACTORY_INIT_BOXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::init_boxed_contract)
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
pub fn SEL_SOCIAL_GET_USER_IMPACT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_user_impact)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_META_VERIFIED_MUST_READ() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::verified_must_read)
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
pub fn SEL_VRF_BEACON_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<VrfBeaconAbiMarker as VrfBeaconAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ESCROW_FACTORY_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowFactoryAbiMarker as EscrowFactoryAbi>::get)
}

// ARC-4 structs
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
pub struct AkitaConfig {
    pub akitaDAO: u64,
    pub akitaDAOEscrow: EscrowConfig,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AuctionMBRData {
    pub bids: u64,
    pub weights: u64,
    pub bidsByAddress: u64,
    pub locations: u64,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct BidInfo {
    pub account: Address,
    pub amount: u64,
    pub marketplace: Address,
    pub refunded: bool,
}

#[allow(non_snake_case)]
#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct FindWinnerCursors {
    pub startingIndex: u64,
    pub currentRangeStart: u64,
}

#[derive(Copy, Clone)]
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

#[derive(Copy, Clone)]
pub struct AkitaSocialAppList {
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
}

#[derive(Copy, Clone)]
pub struct RoyaltyAmounts {
    pub creator: u64,
    pub akita: u64,
    pub marketplace: u64,
    pub seller: u64,
}

// --- DAO / social trading helpers -----------------------------------------------------------

pub fn get_social_app_list(dao: u64) -> AkitaSocialAppList {
    let b = app_global_bytes(dao, DAO_KEY_SOCIAL_APP_LIST);
    assert(b.len() == 32);
    AkitaSocialAppList {
        social: b.extract_u64(0),
        graph: b.extract_u64(8),
        impact: b.extract_u64(16),
        moderation: b.extract_u64(24),
    }
}

pub fn get_nft_fees(dao: u64) -> NftFees {
    let b = app_global_bytes(dao, DAO_KEY_NFT_FEES);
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
    let impact_app = get_social_app_list(dao).impact;
    AbiCall::new(AppId(impact_app), SEL_SOCIAL_GET_USER_IMPACT()).args((account,)).submit_ret::<u64>()
}

pub fn royalties(dao: u64, asset: u64, name: String, proof: Array<FixedBytes<32>>) -> u64 {
    if proof.len() == 0 {
        return CREATOR_ROYALTY_DEFAULT;
    }
    let meta = get_akita_app_list(dao).metaMerkles;
    let leaf = intrinsics::sha256(intrinsics::sha256(Bytes::from_u64(asset)));
    let royalty_string: String = __puya_client_MetaAbi::verified_must_read(AppId(meta), AssetId(asset).creator(), name, FixedBytes::<32>::from_bytes(leaf), proof, 1u64, String::from_str("royalty")).submit_ret();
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
    let expected_creator = AppId(get_akita_app_list(dao).prizeBox).address();
    puya_sdk::logged_assert!(AppId(prize_box).creator() == expected_creator, "errNapb");
    let raw = app_global_bytes(prize_box, PRIZE_BOX_KEY_OWNER);
    Address::from_bytes_unchecked(raw)
}

pub fn get_funder(app_id: u64) -> FunderInfo {
    let raw = app_global_bytes(app_id, GS_KEY_FUNDER);
    <FunderInfo as Arc4Codec>::arc4_decode_unchecked(raw)
}

pub fn disbursement_cost(count: u64) -> u64 {
    (MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR) * count
}

pub fn rewards_opt_in_cost(dao: u64, asset: u64) -> u64 {
    if asset != 0 {
        let rewards_app = get_akita_app_list(dao).rewards;
        if !AppId(rewards_app).address().is_opted_in_asset(AssetId(asset)) {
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
    let pages = (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE;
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

pub fn get_dao_wallet_address(dao: u64) -> Address {
    AppId(get_akita_dao_wallet_id(dao)).address()
}

pub fn get_prize_box_owner_checked(dao: u64, prize_box: u64) -> Address {
    get_prize_box_owner(dao, prize_box)
}

pub fn get_legacy_seller_referrer(dao: u64) -> Address {
    let wallet = legacy_wallet_of(dao, tx::sender());
    if wallet == 0 {
        return global::zero_address();
    }
    let (raw, _) = intrinsics::app_global_get_ex_bytes(wallet, Bytes::from_slice(WALLET_KEY_REFERRER));
    Address::from_bytes_unchecked(raw)
}

pub fn poll_get_user_impact(dao: u64, account: Address) -> u64 {
    get_user_impact(dao, account)
}

// ============================================================================
// Shared Akita base / fee-generator contract traits
// ============================================================================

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

/// Classic Akita base methods used by `Poll`.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// Fee-generator base methods shared by `Auction` (and the factories).
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akita_dao().value());
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// `optin` flow shared by `Auction` (and `Listing` in the marketplace group).
#[puya_sdk::contract]
pub trait ContractWithOptIn {
    #[puya_sdk::method(name = "optin")]
    fn optin(&self, payment: PaymentTransaction, asset: u64) {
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
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
    }
}


/// Factory base storage (`childContractVersion`, `boxedContract`) composed with the
/// fee-generator base state (`version`, `akitaDAO`, `akitaDAOEscrow`).
#[puya_sdk::contract]
pub trait FactoryState: FeeGeneratorState {
    /// the current child contract version
    #[state(name = "childContractVersion")]
    fn child_contract_version(&self) -> GlobalState<String>;

    /// the boxed child approval program
    #[state(key = "bc", name = "boxedContract")]
    fn boxed_contract(&self) -> Box<Bytes>;
}

/// Shared factory base methods whose bodies are identical across the group's factories.
#[puya_sdk::contract]
pub trait FactoryBase: FactoryState {
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, version: String, size: u64) {
        let dao_wallet_id = get_akita_dao_wallet_id(self.akita_dao().value());
        let authorized = if dao_wallet_id == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(dao_wallet_id).address()
        };
        puya_sdk::logged_assert!(authorized, "errNdao");
        self.child_contract_version().set(version);
        if !self.boxed_contract().exists() {
            let _ = self.boxed_contract().create(size);
        } else {
            self.boxed_contract().resize(size);
        }
    }

    #[puya_sdk::method(name = "loadBoxedContract")]
    fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expected_previous_calls = offset / 2032;
        let txn = Transaction::from_group_index(
            tx::group_index() - expected_previous_calls - 1,
        );
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == SEL_FACTORY_INIT_BOXED()
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        puya_sdk::logged_assert!(self.boxed_contract().exists(), "errCnst");
        self.boxed_contract().replace(offset, data);
    }

    #[puya_sdk::method(name = "deleteBoxedContract")]
    fn delete_boxed_contract(&self) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        let _ = self.boxed_contract().delete();
    }

    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akita_dao_escrow().value();
        let escrow_address = AppId(escrow.app).address();
        let count = split_opt_in_count(escrow_address, asset);
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        puya_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();

        if count > 0 && escrow.name.len() > 0 {
            let _ = opt_akita_escrow_in_and_send(self.akita_dao().value(), escrow, asset, 0);
        }
    }

    #[puya_sdk::method(name = "optInCost", readonly)]
    fn opt_in_cost(&self, asset: u64) -> u64 {
        let escrow = self.akita_dao_escrow().value();
        let count = split_opt_in_count(AppId(escrow.app).address(), asset);
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    fn update(&self, newVersion: String) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akita_dao().value());
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}
}

/// `AuctionFactory` MBR metadata, ordered after the shared factory base methods.
#[puya_sdk::contract]
pub trait AuctionFactoryMbr {
    #[puya_sdk::method(readonly)]
    fn mbr(&self) -> AuctionMBRData {
        AuctionMBRData {
            bids: AUCTION_MBR_BIDS,
            weights: AUCTION_MBR_WEIGHTS,
            bidsByAddress: AUCTION_MBR_BIDS_BY_ADDRESS,
            locations: AUCTION_MBR_LOCATIONS,
        }
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaAuctionPollCommonAbi {
    #[puya_sdk::method(name = "arc58_getEscrows")]
    fn arc58_get_escrows(&self, arg0: puya_sdk::DynamicArray<puya_sdk::String>) -> puya_sdk::DynamicArray<(u64, puya_sdk::Address, bool)>;
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaAuctionPollCommonAbiMarker;
impl AkitaAuctionPollCommonAbi for AkitaAuctionPollCommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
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
pub trait AuctionAbi {
    #[puya_sdk::method(name = "optin")]
    fn optin(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "init")]
    fn init(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "cancel")]
    fn cancel(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct AuctionAbiMarker;
impl AuctionAbi for AuctionAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowFactoryAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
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
pub trait MetaAbi {
    #[puya_sdk::method(name = "verifiedMustRead")]
    fn verified_must_read(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64, arg5: puya_sdk::String) -> puya_sdk::String;
}

#[allow(dead_code, non_camel_case_types)]
struct MetaAbiMarker;
impl MetaAbi for MetaAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PollAbi {
    #[puya_sdk::method(name = "deleteApplication")]
    fn delete_application(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct PollAbiMarker;
impl PollAbi for PollAbiMarker {}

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
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "createInstantDisbursement")]
    fn create_instant_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg4: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "createInstantAsaDisbursement")]
    fn create_instant_asa_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>, arg5: puya_sdk::Address) -> u64;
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
pub trait VrfBeaconAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: u64, arg1: puya_sdk::Bytes) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct VrfBeaconAbiMarker;
impl VrfBeaconAbi for VrfBeaconAbiMarker {}

