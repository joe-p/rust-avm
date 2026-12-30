//! Shared constants, ARC-4 structs, selectors and ABI/grant helpers for the Akita ARC-58 plugin
//! ports in this group (`nfd`, `haystack-router`, `inference`, `hyper-swap`).

#![allow(dead_code)]

use avm_sdk::arc4::{self, Arc4Codec};
use avm_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, String, TxnType, crypto, global,
    intrinsics, itxn, tx,
};

// ============================================================================
// Global-state / box keys
// ============================================================================

pub const KEY_REGISTRY: &[u8] = b"registry";
pub const KEY_NFD_REGISTRY: &[u8] = b"nfd_registry";
pub const KEY_VERSION: &[u8] = b"version";
pub const KEY_AKITA_DAO: &[u8] = b"akita_dao";

pub const KEY_SPENDING_ADDRESS: &[u8] = b"spending_address";
pub const KEY_CURRENT_PLUGIN: &[u8] = b"current_plugin";
pub const KEY_REKEY_INDEX: &[u8] = b"rekey_index";
pub const KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";

pub const KEY_DAO_WALLET: &[u8] = b"wallet";
pub const KEY_DAO_APP_LIST: &[u8] = b"aal";

pub const KEY_NFD_NAME: &[u8] = b"i.name";
pub const KEY_NFD_OWNER: &[u8] = b"i.owner.a";
pub const KEY_NFD_EXPIRATION: &[u8] = b"i.expirationTime";
pub const KEY_NFD_PARENT_APP_ID: &[u8] = b"i.parentAppID";
pub const KEY_NFD_SALE_AMOUNT: &[u8] = b"i.sellamt";

pub const KEY_MOCK_FIRST_NAME: &[u8] = b"first_name";
pub const KEY_MOCK_FIRST_APP: &[u8] = b"first_app";
pub const KEY_MOCK_FIRST_ENABLED: &[u8] = b"first_enabled";
pub const KEY_MOCK_SECOND_NAME: &[u8] = b"second_name";
pub const KEY_MOCK_SECOND_APP: &[u8] = b"second_app";
pub const KEY_MOCK_SECOND_ENABLED: &[u8] = b"second_enabled";
pub const KEY_MOCK_MICRO_ALGO_PER_CENT: &[u8] = b"micro_algo_per_cent";
pub const KEY_MOCK_LEAST_CENTS: &[u8] = b"least_cents";

pub const KEY_MOCK_PRICE: &[u8] = b"test_price";
pub const KEY_MOCK_RENEW_COUNT: &[u8] = b"renew_count";
pub const KEY_MOCK_LAST_PAYMENT: &[u8] = b"last_payment";
pub const KEY_MOCK_OWNERSHIP_CALLS: &[u8] = b"ownership_calls";
pub const KEY_MOCK_FAIL_PRICE: &[u8] = b"fail_price";
pub const KEY_MOCK_FAIL_RENEW: &[u8] = b"fail_renew";
pub const KEY_MOCK_PURCHASE_COUNT: &[u8] = b"purchase_count";

pub const BOX_PREFIX_AUTO_RENEWALS: &[u8] = b"r";

// ============================================================================
// Numeric constants
// ============================================================================

pub const NFD_PLUGIN_AUTO_RENEW_WINDOW: u64 = 30 * 24 * 60 * 60;
pub const NFD_PLUGIN_MAX_FOREIGN_LINK_MBR: u64 = 100_000;
pub const NFD_PLUGIN_AUTO_RENEW_MBR: u64 = 2_500 + 400 * (1 + 16 + 48);
pub const NFD_STANDARD_PRICE_START: u64 = 1_725_148_800;
pub const NFD_STANDARD_PRICE_YEAR: u64 = 365 * 24 * 60 * 60;

pub const INFERENCE_TICKET_MBR: u64 = 2_500 + 400 * (33 + 32 * 3 + 8 * 9);
pub const INFERENCE_ASSET_MBR: u64 = 2_500 + 400 * (9 + 8 + 8);

pub const OFFERS_MBR: u64 = 48_100;
pub const OFFER_REFUNDS_MBR: u64 = 22_100;
pub const OFFER_REGISTRY_MBR: u64 = 9_300;
pub const PARTICIPANTS_MBR: u64 = 34_900;
pub const HASHES_MBR: u64 = 34_900;
pub const META_MERKLE_ROOT_MBR: u64 = 2_500 + 400 * (1 + 32 + 9 + 32 + 8);
pub const META_MERKLE_DATA_MBR: u64 = 0;

pub const CALLER_TYPE_ADMIN: u64 = 2;

pub const RECORD_HEADER_BYTES: u64 = 12;
pub const MAX_INLINE_RECORD_BYTES: u64 = 1024;
pub const MAX_RECORD_KEY_BYTES: u64 = 31;
pub const GRANT_POLICY_HEADER_BYTES: u64 = 8;

// ============================================================================
// ARC-4 structs
// ============================================================================

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AutoRenewalKey {
    pub wallet: u64,
    pub nfd: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AutoRenewal {
    pub maxPriceUsd: u64,
    pub setAt: u64,
    pub account: Address,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Constraints {
    pub segmentPlatformCostInUsd: u64,
    pub segmentPlatformCostInAlgo: u64,
    pub maxYearsAllowed: u64,
    pub treasuryAddress: Address,
    pub expiredAuctionDuration: u64,
    pub expiredStartingPrice: u64,
    pub maxMintCarryCost: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceSettings {
    pub unbondDelay: u64,
    pub settleWindow: u64,
    pub openRegistration: bool,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferencePolicy {
    pub network: u64,
    pub providers: DynamicArray<u64>,
    pub assets: DynamicArray<u64>,
    pub maxPrice: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Object57CB3C34 {
    pub root: u64,
    pub data: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct HyperSwapMBRData {
    pub offers: u64,
    pub participants: u64,
    pub hashes: u64,
    pub mm: Object57CB3C34,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MethodInfo {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
    pub lastCalled: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub escrow: u64,
    pub delegationType: arc4::UInt8,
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

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginKey {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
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

// ============================================================================
// Selectors
// ============================================================================

pub const SEL_ARC58_GET_PLUGINS: &[u8; 4] = avm_sdk::selector!(
    "arc58_getPlugins((uint64,address,string)[])(uint64,uint8,uint64,uint64,(byte[4],uint64,uint64)[],bool,bool,bool,bool,bool,uint64,uint64)[]"
);
pub const SEL_ARC58_REKEY_TO_PLUGIN: &[u8; 4] =
    avm_sdk::selector!("arc58_rekeyToPlugin(uint64,uint64,string,uint64[],(uint64,uint64)[])void");

pub const SEL_NFD_IS_VALID_APP_ID: &[u8; 4] =
    avm_sdk::selector!("isValidNfdAppId(string,uint64)bool");
pub const SEL_NFD_REGISTRY_MINT_NFD: &[u8; 4] =
    avm_sdk::selector!("mintNfd(pay,string,address,bool)uint64");
pub const SEL_NFD_REGISTRY_GET_CONSTRAINTS: &[u8; 4] =
    avm_sdk::selector!("getConstraints()(uint64,uint64,uint64,address,uint64,uint64,uint64)");
pub const SEL_NFD_REGISTRY_USD_IN_MICRO_ALGO: &[u8; 4] =
    avm_sdk::selector!("usdInMicroAlgo(uint64)uint64");
pub const SEL_NFD_REGISTRY_COST_TO_ADD: &[u8; 4] =
    avm_sdk::selector!("costToAddToAddress(address)uint64");
pub const SEL_NFD_REGISTRY_LINK: &[u8; 4] =
    avm_sdk::selector!("linkNfdAddress(string,uint64,address)void");
pub const SEL_NFD_REGISTRY_UNLINK: &[u8; 4] =
    avm_sdk::selector!("unlinkNfdAddress(string,uint64,address)void");
pub const SEL_NFD_REGISTRY_SET_PRIMARY: &[u8; 4] =
    avm_sdk::selector!("setAddressPrimaryNfd(string,uint64,address)void");

pub const SEL_NFD_DELETE_FIELDS: &[u8; 4] = avm_sdk::selector!("deleteFields(byte[][])void");
pub const SEL_NFD_UPDATE_FIELDS: &[u8; 4] = avm_sdk::selector!("updateFields(byte[][])void");
pub const SEL_NFD_OFFER_FOR_SALE: &[u8; 4] =
    avm_sdk::selector!("offerForSale(uint64,address)void");
pub const SEL_NFD_CANCEL_SALE: &[u8; 4] = avm_sdk::selector!("cancelSale()void");
pub const SEL_NFD_POST_OFFER: &[u8; 4] = avm_sdk::selector!("postOffer(uint64,string)void");
pub const SEL_NFD_PURCHASE: &[u8; 4] = avm_sdk::selector!("purchase(pay)void");
pub const SEL_NFD_UPDATE_HASH: &[u8; 4] = avm_sdk::selector!("updateHash(byte[])void");
pub const SEL_NFD_CONTRACT_LOCK: &[u8; 4] = avm_sdk::selector!("contractLock(bool)void");
pub const SEL_NFD_SEGMENT_LOCK: &[u8; 4] = avm_sdk::selector!("segmentLock(bool,uint64)void");
pub const SEL_NFD_VAULT_OPT_IN_LOCK: &[u8; 4] =
    avm_sdk::selector!("vaultOptInLock(bool)void");
pub const SEL_NFD_VAULT_OPT_IN: &[u8; 4] = avm_sdk::selector!("vaultOptIn(uint64[])void");
pub const SEL_NFD_VAULT_SEND: &[u8; 4] =
    avm_sdk::selector!("vaultSend(uint64,address,string,uint64,uint64[])void");
pub const SEL_NFD_GET_RENEW_PRICE: &[u8; 4] = avm_sdk::selector!("getRenewPrice()uint64");
pub const SEL_NFD_RENEW: &[u8; 4] = avm_sdk::selector!("renew(pay)void");
pub const SEL_NFD_SET_PRIMARY_ADDRESS: &[u8; 4] =
    avm_sdk::selector!("setPrimaryAddress(string,address)void");

pub const SEL_INF_NETWORK_OPEN: &[u8; 4] =
    avm_sdk::selector!("open(pay,txn,uint64,uint64,byte[32],uint64)byte[32]");
pub const SEL_INF_NETWORK_OPEN_POOLED: &[u8; 4] =
    avm_sdk::selector!("openPooled(pay,uint64,uint64,uint64,byte[32],(address,uint64),uint64)byte[32]");
pub const SEL_INF_NETWORK_SET_SETTINGS: &[u8; 4] =
    avm_sdk::selector!("setSettings((uint64,uint64,bool))void");
pub const SEL_INF_NETWORK_SET_PAYMENT_ASSET: &[u8; 4] =
    avm_sdk::selector!("setPaymentAsset(pay,uint64,bool)void");
pub const SEL_INF_NETWORK_SET_PROVIDER_STATUS: &[u8; 4] =
    avm_sdk::selector!("setProviderStatus(uint64,uint64)void");
pub const SEL_INF_NETWORK_SLASH: &[u8; 4] = avm_sdk::selector!("slash(uint64,uint64,address)void");
pub const SEL_INF_NETWORK_SET_ADMIN: &[u8; 4] = avm_sdk::selector!("setAdmin(address)void");

pub const SEL_HYPER_SWAP_OFFER: &[u8; 4] =
    avm_sdk::selector!("offer(pay,byte[32],uint64,byte[32],uint64,uint64)void");
pub const SEL_HYPER_SWAP_ACCEPT: &[u8; 4] =
    avm_sdk::selector!("accept(pay,uint64,byte[32][],byte[32])void");
pub const SEL_HYPER_SWAP_ESCROW: &[u8; 4] =
    avm_sdk::selector!("escrow(pay,uint64,address,uint64,byte[32][])void");
pub const SEL_HYPER_SWAP_OPT_IN: &[u8; 4] = avm_sdk::selector!("optIn(pay,uint64)void");
pub const SEL_HYPER_SWAP_ESCROW_ASA: &[u8; 4] =
    avm_sdk::selector!("escrowAsa(pay,axfer,uint64,address,uint64,uint64,byte[32][])void");
pub const SEL_HYPER_SWAP_DISBURSE: &[u8; 4] =
    avm_sdk::selector!("disburse(uint64,uint64,address,uint64,uint64)void");
pub const SEL_HYPER_SWAP_CANCEL: &[u8; 4] =
    avm_sdk::selector!("cancel(uint64,byte[32][])void");
pub const SEL_HYPER_SWAP_WITHDRAW: &[u8; 4] =
    avm_sdk::selector!("withdraw(uint64,address,uint64,uint64,byte[32][])void");

// ============================================================================
// Wallet / plugin helpers
// ============================================================================

#[inline(always)]
pub fn app_global_bytes_ignoring_existence(app_id: AppId, key: &[u8]) -> Bytes {
    let (value, _) = intrinsics::app_global_get_ex_bytes(app_id.0, Bytes::from_slice(key));
    value
}

#[inline(always)]
pub fn app_global_u64_ignoring_existence(app_id: AppId, key: &[u8]) -> u64 {
    let (value, _) = intrinsics::app_global_get_ex_u64(app_id.0, Bytes::from_slice(key));
    value
}

#[inline(always)]
pub fn get_spending_account(wallet: AppId) -> Address {
    Address::from_bytes_unchecked(app_global_bytes_ignoring_existence(
        wallet,
        KEY_SPENDING_ADDRESS,
    ))
}

#[inline(always)]
pub fn get_controlled_spending_account(wallet: AppId) -> Address {
    let sender = get_spending_account(wallet);
    avm_sdk::logged_assert!(
        sender.auth_address() == global::current_application_address(),
        "errNath"
    );
    sender
}

#[inline(always)]
pub fn rekey_address(rekey_back: bool, wallet: AppId) -> Address {
    if rekey_back {
        wallet.address()
    } else {
        Address::zero()
    }
}

#[inline(always)]
pub fn get_rekey_index(wallet: AppId) -> u64 {
    app_global_u64_ignoring_existence(wallet, KEY_REKEY_INDEX)
}

#[inline(always)]
pub fn grant_info(
    wallet: AppId,
    plugin: u64,
    caller: Address,
    escrow: String,
) -> PluginInfo {
    let mut keys = DynamicArray::<PluginKey>::new();
    keys.push(PluginKey {
        plugin,
        caller,
        escrow,
    });
    let infos: DynamicArray<PluginInfo> = arc4::abi_call_ret::<
        (DynamicArray<PluginKey>,),
        DynamicArray<PluginInfo>,
    >(wallet, SEL_ARC58_GET_PLUGINS, (keys,));
    infos.get(0)
}

pub struct GrantContext {
    pub key: PluginKey,
    pub start: u64,
    pub caller_type: u64,
}

pub fn grant_context(wallet: AppId) -> GrantContext {
    let index = get_rekey_index(wallet);
    avm_sdk::logged_assert!(index < tx::group_index(), "errGctx");
    let rekey = avm_sdk::gtxn::AppCallTxn::from_group_index(index);
    avm_sdk::logged_assert!(
        rekey.app_id() == wallet
            && rekey.app_args(0) == Bytes::from_slice(SEL_ARC58_REKEY_TO_PLUGIN)
            && rekey.app_args(1).as_u64() == global::current_application_id().0,
        "errGctx"
    );
    let (value, exists) =
        intrinsics::app_global_get_ex_bytes(wallet.0, Bytes::from_slice(KEY_CURRENT_PLUGIN));
    avm_sdk::logged_assert!(exists, "errGctx");
    let key: PluginKey = arc4::decode(value);
    avm_sdk::logged_assert!(key.plugin == global::current_application_id().0, "errGctx");
    avm_sdk::logged_assert!(
        get_spending_account(wallet).auth_address() == global::current_application_address(),
        "errGctx"
    );
    let start = grant_info(wallet, key.plugin, key.caller, key.escrow).start;
    avm_sdk::logged_assert!(start != 0, "errGctx");
    GrantContext {
        key,
        start,
        caller_type: rekey.app_args(2).as_u64(),
    }
}

#[inline(always)]
pub fn is_admin_approved(wallet: AppId, key: PluginKey) -> bool {
    if key.escrow.len() != 0 {
        return false;
    }
    if key.caller == wallet.address() {
        return true;
    }
    key.caller == Address::zero()
        && grant_info(wallet, key.plugin, key.caller, key.escrow).useExecutionKey
}

#[inline(always)]
pub fn is_admin_grant(wallet: AppId, grant: &GrantContext) -> bool {
    grant.key.caller == wallet.address()
        && grant.key.escrow.len() == 0
        && grant.caller_type == CALLER_TYPE_ADMIN
}

#[inline(always)]
pub fn is_admin_window(wallet: AppId, grant: &GrantContext) -> bool {
    if grant.key.caller == wallet.address() {
        is_admin_grant(wallet, grant)
    } else {
        is_admin_approved(wallet, grant.key)
    }
}

#[inline(always)]
pub fn meta_record_key(account: Address, key: Bytes) -> Bytes {
    avm_sdk::logged_assert!(
        key.len() > 0 && key.len() <= MAX_RECORD_KEY_BYTES,
        "errMkey"
    );
    account.as_bytes().concat(key)
}

#[inline(always)]
pub fn policy_record_key(plugin: u64, caller: Address, escrow: String) -> Bytes {
    let id = crypto::sha256((plugin, caller, escrow).arc4_encode());
    Bytes::from_slice(&[0u8]).concat(id.extract(0, MAX_RECORD_KEY_BYTES - 1))
}

#[inline(always)]
pub fn policy_owner(wallet: AppId) -> Address {
    Address::from_bytes_unchecked(app_global_bytes_ignoring_existence(
        wallet,
        KEY_CONTROLLED_ADDRESS,
    ))
}

pub struct MetaRecordRead {
    pub exists: bool,
    pub revision: u64,
    pub data: Bytes,
}

pub fn read_meta_record(registry: AppId, account: Address, key: Bytes) -> MetaRecordRead {
    let id = meta_record_key(account, key);
    let name = Bytes::from_slice(b"m").concat(id);
    let (length, exists) = avm_sdk::app_box::len(registry, name);
    if !exists {
        return MetaRecordRead {
            exists: false,
            revision: 0,
            data: Bytes::empty(),
        };
    }
    let size = length - RECORD_HEADER_BYTES;
    avm_sdk::logged_assert!(size <= MAX_INLINE_RECORD_BYTES, "errMrsl");
    let (value, _) = avm_sdk::app_box::get(registry, name);
    let (revision, data): (u64, Bytes) = arc4::decode(value);
    MetaRecordRead {
        exists: true,
        revision,
        data,
    }
}

pub fn policy_body(wallet: AppId, grant: &GrantContext, registry: AppId) -> Bytes {
    let owner = policy_owner(wallet);
    let key = policy_record_key(grant.key.plugin, grant.key.caller, grant.key.escrow);
    let record = read_meta_record(registry, owner, key);
    avm_sdk::logged_assert!(
        record.exists && record.data.len() >= GRANT_POLICY_HEADER_BYTES,
        "errGpms"
    );
    avm_sdk::logged_assert!(record.data.extract_u64(0) == grant.start, "errGpst");
    record.data.extract_from(GRANT_POLICY_HEADER_BYTES)
}

#[inline(always)]
pub fn get_akita_dao_wallet(akita_dao: AppId) -> AppId {
    AppId(app_global_u64_ignoring_existence(akita_dao, KEY_DAO_WALLET))
}

#[inline(always)]
pub fn get_akita_app_list(akita_dao: AppId) -> AkitaAppList {
    let bytes = app_global_bytes_ignoring_existence(akita_dao, KEY_DAO_APP_LIST);
    arc4::decode_unchecked::<AkitaAppList>(bytes)
}

#[inline(always)]
pub fn hyper_swap_mbr() -> HyperSwapMBRData {
    HyperSwapMBRData {
        offers: OFFERS_MBR + OFFER_REFUNDS_MBR + OFFER_REGISTRY_MBR,
        participants: PARTICIPANTS_MBR,
        hashes: HASHES_MBR,
        mm: Object57CB3C34 {
            root: META_MERKLE_ROOT_MBR,
            data: META_MERKLE_DATA_MBR,
        },
    }
}

// ============================================================================
// Inner transaction helpers
// ============================================================================

#[inline(always)]
pub fn emit_payment(
    first: bool,
    with_sender: bool,
    sender: Address,
    receiver: Address,
    amount: u64,
    with_rekey: bool,
    rekey_to: Address,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(receiver);
    itxn::field_amount(amount);
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_asset_transfer(
    first: bool,
    with_sender: bool,
    sender: Address,
    asset: AssetId,
    receiver: Address,
    amount: u64,
    with_rekey: bool,
    rekey_to: Address,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(asset);
    itxn::field_asset_receiver(receiver);
    itxn::field_asset_amount(amount);
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_app_call(
    first: bool,
    app_id: AppId,
    selector: &[u8; 4],
    with_sender: bool,
    sender: Address,
    with_rekey: bool,
    rekey_to: Address,
    fee: u64,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app_id);
    itxn::field_application_args(Bytes::from_slice(selector));
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_fee(fee);
}

#[inline(always)]
pub fn push_arg<T: Arc4Codec>(value: T) {
    itxn::field_application_args(value.arc4_encode());
}

#[inline(always)]
pub fn push_app(app_id: AppId) {
    itxn::field_applications(app_id);
}

#[inline(always)]
pub fn submit_inner() {
    intrinsics::itxn_submit();
}

#[inline(always)]
pub fn abi_return<T: Arc4Codec>() -> T {
    arc4::abi_return::<T>()
}

#[inline(always)]
pub fn submit_standalone_payment(
    sender: Address,
    receiver: Address,
    amount: u64,
    rekey_to: Address,
) {
    emit_payment(true, true, sender, receiver, amount, true, rekey_to);
    submit_inner();
}

#[inline(always)]
pub fn submit_standalone_payment_no_sender(receiver: Address, amount: u64) {
    emit_payment(true, false, Address::zero(), receiver, amount, false, Address::zero());
    submit_inner();
}
