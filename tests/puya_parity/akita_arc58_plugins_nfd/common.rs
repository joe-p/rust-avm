//! Shared constants, ARC-4 structs, selectors and ABI/grant helpers for the Akita ARC-58 plugin
//! ports in this group (`nfd`, `haystack-router`, `inference`, `hyper-swap`).

#![allow(dead_code)]

use puya_sdk::arc4::{self, Arc4Codec};
use puya_sdk::{
    Address, AppId, Bytes, DynamicArray, FixedBytes, String, crypto, global, intrinsics, tx,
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

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AutoRenewalKey {
    pub wallet: u64,
    pub nfd: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AutoRenewal {
    pub maxPriceUsd: u64,
    pub setAt: u64,
    pub account: Address,
}

#[puya_sdk::arc4_struct]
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

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferenceSettings {
    pub unbondDelay: u64,
    pub settleWindow: u64,
    pub openRegistration: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct InferencePolicy {
    pub network: u64,
    pub providers: DynamicArray<u64>,
    pub assets: DynamicArray<u64>,
    pub maxPrice: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Object57CB3C34 {
    pub root: u64,
    pub data: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct HyperSwapMBRData {
    pub offers: u64,
    pub participants: u64,
    pub hashes: u64,
    pub mm: Object57CB3C34,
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

/// Raw-bytes view of an ARC-4 `PluginInfo` element. Strictly validates identically to
/// `PluginInfo::arc4_validate`, but returns one `Bytes` so callers extract only needed fields (C3).
#[derive(Copy, Clone)]
pub struct RawPluginInfo(pub Bytes);

impl RawPluginInfo {
    #[inline(always)]
    pub fn start(self) -> u64 {
        self.0.extract_u64(PluginInfo::offset_start)
    }

    #[inline(always)]
    pub fn use_execution_key(self) -> bool {
        let bit = PluginInfo::offset_useExecutionKey * 8 + PluginInfo::__PUYA_LAYOUT.0[7].1;
        self.0.get_bit(bit)
    }
}

impl Arc4Codec for RawPluginInfo {
    const IS_DYNAMIC: bool = PluginInfo::IS_DYNAMIC;
    const FIXED_LEN: u64 = PluginInfo::FIXED_LEN;
    const IS_BOOL: bool = false;

    fn arc4_decode(bytes: Bytes) -> Self {
        <Self as Arc4Codec>::arc4_validate(bytes);
        Self(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self(bytes)
    }

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.0
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self(Bytes::empty())
    }

    fn arc4_validate(bytes: Bytes) {
        <PluginInfo as Arc4Codec>::arc4_validate(bytes);
    }
}

/// Pre-encoded ARC-4 argument wrapper: `arc4_encode` returns the bytes unchanged so a
/// validated outer `ApplicationArgs` slot can be forwarded verbatim to an inner ABI call.
#[derive(Copy, Clone)]
pub struct RawAbiArg(pub Bytes);

impl Arc4Codec for RawAbiArg {
    const IS_DYNAMIC: bool = true;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        self.0
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        Self(bytes)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self(Bytes::empty())
    }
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
// ARC-4 contract method traits & generated typed call clients
// ============================================================================

/// ARC-58 registry contract trait used for plugin lookup (`arc58_getPlugins`).
#[puya_sdk::contract]
pub trait Arc58Registry {
    #[method(name = "arc58_getPlugins")]
    fn get_plugins(&self, keys: DynamicArray<PluginKey>) -> DynamicArray<PluginInfo>;
}

/// NFD registry contract trait (`mintNfd`, constraints, pricing and link calls).
#[puya_sdk::contract]
pub trait NfdRegistry {
    #[method(name = "isValidNfdAppId")]
    fn is_valid_nfd_app_id(&self, nfd_name: String, nfd_app_id: u64) -> bool;

    #[method(name = "mintNfd")]
    fn mint_nfd(
        &self,
        payment: puya_sdk::gtxn::PaymentTxn,
        nfd_name: String,
        reserved_for: Address,
        link_on_mint: bool,
    ) -> u64;

    #[method(name = "getConstraints")]
    fn get_constraints(&self) -> Constraints;

    #[method(name = "usdInMicroAlgo")]
    fn usd_in_micro_algo(&self, usd_cost: u64) -> u64;

    #[method(name = "costToAddToAddress")]
    fn cost_to_add_to_address(&self, address: Address) -> u64;

    #[method(name = "linkNfdAddress")]
    fn link_nfd_address(&self, nfd_name: String, nfd_app_id: u64, address: Address);

    #[method(name = "unlinkNfdAddress")]
    fn unlink_nfd_address(&self, nfd_name: String, nfd_app_id: u64, address: Address);

    #[method(name = "setAddressPrimaryNfd")]
    fn set_address_primary_nfd(&self, nfd_name: String, nfd_app_id: u64, address: Address);
}

/// NFD instance contract trait (field, sale, purchase, lock and renew calls).
#[puya_sdk::contract]
pub trait NfdInstance {
    #[method(name = "deleteFields")]
    fn delete_fields(&self, field_names: DynamicArray<Bytes>);

    #[method(name = "updateFields")]
    fn update_fields(&self, field_and_vals: DynamicArray<Bytes>);

    #[method(name = "offerForSale")]
    fn offer_for_sale(&self, sell_amount: u64, reserved_for: Address);

    #[method(name = "cancelSale")]
    fn cancel_sale(&self);

    #[method(name = "postOffer")]
    fn post_offer(&self, offer: u64, note: String);

    #[method]
    fn purchase(&self, payment: puya_sdk::gtxn::PaymentTxn);

    #[method(name = "updateHash")]
    fn update_hash(&self, hash: Bytes);

    #[method(name = "contractLock")]
    fn contract_lock(&self, lock: bool);

    #[method(name = "segmentLock")]
    fn segment_lock(&self, lock: bool, usd_price: u64);

    #[method(name = "vaultOptInLock")]
    fn vault_opt_in_lock(&self, lock: bool);

    #[method(name = "vaultOptIn")]
    fn vault_opt_in(&self, assets: DynamicArray<u64>);

    #[method(name = "vaultSend")]
    fn vault_send(
        &self,
        amount: u64,
        receiver: Address,
        note: String,
        asset: u64,
        other_assets: DynamicArray<u64>,
    );

    #[method(name = "getRenewPrice")]
    fn get_renew_price(&self) -> u64;

    #[method]
    fn renew(&self, payment: puya_sdk::gtxn::PaymentTxn);

    #[method(name = "setPrimaryAddress")]
    fn set_primary_address(&self, field_name: String, address: Address);
}

// ============================================================================
// Selectors retained for outer-transaction checks
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ARC58_REKEY_TO_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_OPEN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::open)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_OPEN_POOLED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::open_pooled)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_SET_PAYMENT_ASSET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::set_payment_asset)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_SET_SETTINGS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::set_settings)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_SET_PROVIDER_STATUS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::set_provider_status)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_SLASH() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::slash)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INF_NETWORK_SET_ADMIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<InfNetworkAbiMarker as InfNetworkAbi>::set_admin)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_OFFER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::offer)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_ACCEPT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::accept)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_ESCROW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::escrow)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_ESCROW_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::escrow_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_DISBURSE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::disburse)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_CANCEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::cancel)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_HYPER_SWAP_WITHDRAW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<HyperSwapAbiMarker as HyperSwapAbi>::withdraw)
}

// ============================================================================
// Wallet / plugin helpers
// ============================================================================

pub fn app_global_bytes_ignoring_existence(app_id: AppId, key: &[u8]) -> Bytes {
    let (value, _) = intrinsics::app_global_get_ex_bytes(app_id.0, Bytes::from_slice(key));
    value
}

pub fn app_global_u64_ignoring_existence(app_id: AppId, key: &[u8]) -> u64 {
    let (value, _) = intrinsics::app_global_get_ex_u64(app_id.0, Bytes::from_slice(key));
    value
}

pub fn get_spending_account(wallet: AppId) -> Address {
    Address::from_bytes_unchecked(app_global_bytes_ignoring_existence(
        wallet,
        KEY_SPENDING_ADDRESS,
    ))
}

pub fn get_controlled_spending_account(wallet: AppId) -> Address {
    let sender = get_spending_account(wallet);
    puya_sdk::logged_assert!(
        sender.auth_address() == global::current_application_address(),
        "errNath"
    );
    sender
}

pub fn rekey_address(rekey_back: bool, wallet: AppId) -> Address {
    if rekey_back {
        wallet.address()
    } else {
        Address::zero()
    }
}

pub fn get_rekey_index(wallet: AppId) -> u64 {
    app_global_u64_ignoring_existence(wallet, KEY_REKEY_INDEX)
}

pub fn grant_info(
    wallet: AppId,
    plugin: u64,
    caller: Address,
    escrow: String,
) -> RawPluginInfo {
    let keys = DynamicArray::<PluginKey>::from((PluginKey {
        plugin,
        caller,
        escrow,
    },));
    let infos: DynamicArray<RawPluginInfo> =
        __puya_client_Arc58Registry::get_plugins(wallet, keys)
            .into_inner()
            .submit_ret();
    infos.get(0)
}

/// Strict `PluginKey` validation + raw pass-through variant used where the already-validated
/// canonical `current_plugin` bytes are available and only plugin/caller are needed locally.
pub fn grant_info_raw(wallet: AppId, key_raw: Bytes) -> RawPluginInfo {
    let keys = DynamicArray::<PluginKey>::from_bytes_unchecked(
        Bytes::from_slice(&[0u8, 1, 0, 2]).concat(key_raw),
    );
    let infos: DynamicArray<RawPluginInfo> =
        __puya_client_Arc58Registry::get_plugins(wallet, keys)
            .into_inner()
            .submit_ret();
    infos.get(0)
}

pub struct GrantContext {
    pub key: PluginKey,
    pub start: u64,
    pub caller_type: u64,
}

pub fn grant_context(wallet: AppId) -> GrantContext {
    let index = get_rekey_index(wallet);
    puya_sdk::logged_assert!(index < tx::group_index(), "errGctx");
    let rekey = puya_sdk::gtxn::AppCallTxn::from_group_index(index);
    puya_sdk::logged_assert!(
        rekey.app_id() == wallet
            && rekey.app_args(0) == SEL_ARC58_REKEY_TO_PLUGIN()
            && rekey.app_args(1).as_u64() == global::current_application_id().0,
        "errGctx"
    );
    let (value, exists) =
        intrinsics::app_global_get_ex_bytes(wallet.0, Bytes::from_slice(KEY_CURRENT_PLUGIN));
    puya_sdk::logged_assert!(exists, "errGctx");
    let key: PluginKey = arc4::decode(value);
    puya_sdk::logged_assert!(key.plugin == global::current_application_id().0, "errGctx");
    puya_sdk::logged_assert!(
        get_spending_account(wallet).auth_address() == global::current_application_address(),
        "errGctx"
    );
    let start = grant_info(wallet, key.plugin, key.caller, key.escrow).start();
    puya_sdk::logged_assert!(start != 0, "errGctx");
    GrantContext {
        key,
        start,
        caller_type: rekey.app_args(2).as_u64(),
    }
}

pub fn is_admin_approved(wallet: AppId, key: PluginKey) -> bool {
    if key.escrow.len() != 0 {
        return false;
    }
    if key.caller == wallet.address() {
        return true;
    }
    key.caller == Address::zero()
        && grant_info(wallet, key.plugin, key.caller, key.escrow).use_execution_key()
}

pub fn is_admin_grant(wallet: AppId, grant: &GrantContext) -> bool {
    grant.key.caller == wallet.address()
        && grant.key.escrow.len() == 0
        && grant.caller_type == CALLER_TYPE_ADMIN
}

pub fn is_admin_window(wallet: AppId, grant: &GrantContext) -> bool {
    if grant.key.caller == wallet.address() {
        is_admin_grant(wallet, grant)
    } else {
        is_admin_approved(wallet, grant.key)
    }
}

pub fn meta_record_key(account: Address, key: Bytes) -> Bytes {
    puya_sdk::logged_assert!(
        key.len() > 0 && key.len() <= MAX_RECORD_KEY_BYTES,
        "errMkey"
    );
    account.as_bytes().concat(key)
}

pub fn policy_record_key(plugin: u64, caller: Address, escrow: String) -> Bytes {
    let id = crypto::sha256((plugin, caller, escrow).arc4_encode());
    Bytes::from_slice(&[0u8]).concat(id.extract(0, MAX_RECORD_KEY_BYTES - 1))
}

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

pub fn read_meta_record(registry: AppId, account: Address, key: Bytes) -> Bytes {
    let id = meta_record_key(account, key);
    let name = Bytes::from_slice(b"m").concat(id);
    let (length, exists) = puya_sdk::app_box::len(registry, name);
    if !exists {
        return Bytes::empty();
    }
    let size = length - RECORD_HEADER_BYTES;
    puya_sdk::logged_assert!(size <= MAX_INLINE_RECORD_BYTES, "errMrsl");
    let (value, _) = puya_sdk::app_box::get(registry, name);
    let (_revision, data): (u64, Bytes) = arc4::decode(value);
    data
}

pub fn policy_body(wallet: AppId, grant: &GrantContext, registry: AppId) -> Bytes {
    let owner = policy_owner(wallet);
    let key = policy_record_key(grant.key.plugin, grant.key.caller, grant.key.escrow);
    let data = read_meta_record(registry, owner, key);
    puya_sdk::logged_assert!(data.len() >= GRANT_POLICY_HEADER_BYTES, "errGpms");
    puya_sdk::logged_assert!(data.extract_u64(0) == grant.start, "errGpst");
    data.extract_from(GRANT_POLICY_HEADER_BYTES)
}

pub fn get_akita_dao_wallet(akita_dao: AppId) -> AppId {
    AppId(app_global_u64_ignoring_existence(akita_dao, KEY_DAO_WALLET))
}

pub fn get_akita_app_list(akita_dao: AppId) -> AkitaAppList {
    let bytes = app_global_bytes_ignoring_existence(akita_dao, KEY_DAO_APP_LIST);
    arc4::decode_unchecked::<AkitaAppList>(bytes)
}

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
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait HyperSwapAbi {
    #[puya_sdk::method(name = "offer")]
    fn offer(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::FixedBytes<32>, arg2: u64, arg3: puya_sdk::FixedBytes<32>, arg4: u64, arg5: u64);
    #[puya_sdk::method(name = "accept")]
    fn accept(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg3: puya_sdk::FixedBytes<32>);
    #[puya_sdk::method(name = "escrow")]
    fn escrow(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::Address, arg3: u64, arg4: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>);
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "escrowAsa")]
    fn escrow_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: puya_sdk::Address, arg4: u64, arg5: u64, arg6: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>);
    #[puya_sdk::method(name = "disburse")]
    fn disburse(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Address, arg3: u64, arg4: u64);
    #[puya_sdk::method(name = "cancel")]
    fn cancel(&self, arg0: u64, arg1: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>);
    #[puya_sdk::method(name = "withdraw")]
    fn withdraw(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64, arg3: u64, arg4: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>);
}

#[allow(dead_code, non_camel_case_types)]
struct HyperSwapAbiMarker;
impl HyperSwapAbi for HyperSwapAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait InfNetworkAbi {
    #[puya_sdk::method(name = "open")]
    fn open(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::Transaction, arg2: u64, arg3: u64, arg4: puya_sdk::FixedBytes<32>, arg5: u64) -> puya_sdk::FixedBytes<32>;
    #[puya_sdk::method(name = "openPooled")]
    fn open_pooled(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: u64, arg4: puya_sdk::FixedBytes<32>, arg5: (puya_sdk::Address, u64), arg6: u64) -> puya_sdk::FixedBytes<32>;
    #[puya_sdk::method(name = "setPaymentAsset")]
    fn set_payment_asset(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: bool);
    #[puya_sdk::method(name = "setSettings")]
    fn set_settings(&self, arg0: (u64, u64, bool));
    #[puya_sdk::method(name = "setProviderStatus")]
    fn set_provider_status(&self, arg0: u64, arg1: u64);
    #[puya_sdk::method(name = "slash")]
    fn slash(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "setAdmin")]
    fn set_admin(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct InfNetworkAbiMarker;
impl InfNetworkAbi for InfNetworkAbiMarker {}

