//! Shared constants, ARC-4 types, principal-resolution helpers and inner-transaction builders for
//! the Akita ARC-58 staking/rewards/subscriptions/guild plugin ports.

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::{
    Address, AppId, Arc4Codec, Bytes, FixedBytes, GlobalState, String, TxnType, assert, global,
    intrinsics, itxn, tx,
};

// ============================================================================
// Global-state keys / error codes
// ============================================================================

pub const GS_KEY_VERSION: &[u8] = b"version";
pub const GS_KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const GS_KEY_DAO_WALLET: &[u8] = b"wallet";
pub const GS_KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const GS_KEY_PLUGIN_APP_LIST: &[u8] = b"pal";
pub const GS_KEY_OTHER_APP_LIST: &[u8] = b"oal";

pub const PRINCIPAL_KEY_CONTROLLED: &[u8] = b"controlled_address";
pub const PRINCIPAL_KEY_SPENDING: &[u8] = b"spending_address";
pub const PRINCIPAL_KEY_REFERRER: &[u8] = b"referrer";

pub const ERR_NOT_AKITA_DAO: &str = "errNdao";
pub const ERR_INVALID_UPGRADE: &str = "errIupg";
pub const ERR_PLUGIN_NOT_AUTH_ADDR: &str = "errNath";
pub const ERR_INVALID_WALLET: &str = "errIwlt";
pub const ERR_HINT_NOT_WALLET: &str = "errHnwl";
pub const ERR_HINT_TOP_LEVEL: &str = "errHtop";
pub const ERR_HINT_NOT_BOUND: &str = "errHnbd";

// ============================================================================
// Shared constants (`smart_contracts/utils/constants/index.ts`, staking/rewards/subs)
// ============================================================================

pub const BOX_COST_PER_BOX: u64 = 2_500;
pub const BOX_COST_PER_BYTE: u64 = 400;

pub const STAKES_MBR: u64 = 32_100;
pub const APP_STAKES_MBR: u64 = 34_900;
pub const HEARTBEATS_MBR: u64 = 70_100;
pub const SETTINGS_MBR: u64 = 9_300;
pub const TOTALS_MBR: u64 = 15_700;

pub const STAKING_TYPE_HEARTBEAT: u8 = 10;
pub const STAKING_TYPE_SOFT: u8 = 20;
pub const STAKING_TYPE_HARD: u8 = 30;
pub const STAKING_TYPE_LOCK: u8 = 40;

pub const MIN_POOL_REWARDS_MBR: u64 = 59_700;
pub const POOL_REWARD_WINNING_TICKET_BYTES: u64 = 8;
pub const POOL_ENTRIES_BASE_MBR: u64 = 27_300;
pub const POOL_UNIQUES_MBR: u64 = 18_900;
pub const POOL_ENTRIES_BY_ADDRESS_EXACT_MBR: u64 = 22_100;
pub const POOL_DISBURSEMENT_SMBR: u64 = 6_100;

pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;

pub const MAX_DESCRIPTION_LENGTH: u64 = 3_151;
pub const MAX_LOAD_DESCRIPTION_CHUNK_SIZE: u64 = 2_017;
pub const FEATURED_SERVICE_MBR: u64 = 18_900;
pub const BLOCKS_MBR: u64 = 15_700;

pub const ERR_EMPTY_BATCH: &str = "errEbat";
pub const ERR_INVALID_REWARDS_APP: &str = "errRwap";
pub const ERR_BAD_DESCRIPTION_LENGTH: &str = "errBdln";
pub const ERR_INVALID_CALL_ORDER: &str = "errIcor";
pub const ERR_DESCRIPTION_NOT_INITIALIZED: &str = "errDnit";
pub const ERR_SUBSCRIPTION_DOES_NOT_EXIST: &str = "errUdne";
pub const ERR_CANNOT_TRIGGER: &str = "errCtrg";
pub const ERR_NOT_A_VALID_POOL: &str = "errNvpl";
pub const ERR_GUILD_NOT_FROM_FACTORY: &str = "errGnff";
pub const ERR_GUILD_COST_LIMIT_EXCEEDED: &str = "errGcle";

// ============================================================================
// ARC-4 types shared with Akita DAO / target contracts (decoded, not exposed in plugin ABI)
// ============================================================================

#[puya_sdk::arc4_struct]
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

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginAppList {
    pub optin: u64,
    pub revenueManager: u64,
    pub update: u64,
}

#[puya_sdk::arc4_struct]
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

// ============================================================================
// ABI structs exposed by plugins
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct RootKey {
    pub address: Address,
    pub name: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct AddRewardParams {
    pub asset: u64,
    pub distribution: u8,
    pub rate: u64,
    pub expiration: u64,
    pub interval: u64,
    pub winnerCount: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct StakingPoolMBRData {
    pub entries: u64,
    pub uniques: u64,
    pub entriesByAddress: u64,
    pub rewards: u64,
    pub disbursements: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct RewardsMBRData {
    pub disbursements: u64,
    pub userAllocations: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalSettings {
    pub fee: u64,
    pub power: u64,
    pub duration: u64,
    pub participation: u64,
    pub approval: u64,
    pub minimumApprovals: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildProposalSettingsConfig {
    pub upgradeApp: GuildProposalSettings,
    pub addPlugin: GuildProposalSettings,
    pub removeExecution: GuildProposalSettings,
    pub removePlugin: GuildProposalSettings,
    pub addAllowances: GuildProposalSettings,
    pub removeAllowances: GuildProposalSettings,
    pub newEscrow: GuildProposalSettings,
    pub toggleEscrowLock: GuildProposalSettings,
    pub updateGuild: GuildProposalSettings,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildBaseConfig {
    pub proposalActionLimit: u64,
    pub proposalSettings: GuildProposalSettingsConfig,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildDeployment {
    pub guild: u64,
    pub consensus: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct GuildCreated {
    pub guild: u64,
    pub consensus: u64,
    pub wallet: u64,
}

// ============================================================================
// DAO / utility reads
// ============================================================================

#[inline(always)]
pub fn app_global_u64(app_id: u64, key: &[u8]) -> u64 {
    intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn app_global_bytes(app_id: u64, key: &[u8]) -> Bytes {
    intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(key)).0
}

#[inline(always)]
pub fn get_dao_wallet_id(akita_dao: u64) -> u64 {
    app_global_u64(akita_dao, GS_KEY_DAO_WALLET)
}

#[inline(always)]
pub fn get_dao_wallet_address(akita_dao: u64) -> Address {
    AppId(get_dao_wallet_id(akita_dao)).address()
}

pub fn get_akita_app_list(akita_dao: u64) -> AkitaAppList {
    AkitaAppList::arc4_decode(app_global_bytes(akita_dao, GS_KEY_AKITA_APP_LIST))
}

/// Extract a single `u64` field from the DAO `aal` app list, preserving the
/// strict 96-byte payload length check from the full `AkitaAppList` decode.
pub fn get_akita_app_list_field<const OFFSET: u64>(akita_dao: u64) -> u64 {
    let bytes = app_global_bytes(akita_dao, GS_KEY_AKITA_APP_LIST);
    assert(bytes.len() == 96);
    bytes.extract_u64(OFFSET)
}

pub fn get_plugin_app_list(akita_dao: u64) -> PluginAppList {
    PluginAppList::arc4_decode(app_global_bytes(akita_dao, GS_KEY_PLUGIN_APP_LIST))
}

pub fn get_other_app_list(akita_dao: u64) -> OtherAppList {
    OtherAppList::arc4_decode(app_global_bytes(akita_dao, GS_KEY_OTHER_APP_LIST))
}

pub fn get_other_app_list_field<const OFFSET: u64>(akita_dao: u64) -> u64 {
    let bytes = app_global_bytes(akita_dao, GS_KEY_OTHER_APP_LIST);
    assert(bytes.len() == 56);
    bytes.extract_u64(OFFSET)
}

pub fn require_akita_dao_wallet(akita_dao: u64) {
    puya_sdk::logged_assert!(
        tx::sender() == get_dao_wallet_address(akita_dao),
        "errNdao"
    );
}

// ============================================================================
// ARC-58 plugin helpers (`@akita-protocol/plugin/functions.ts`)
// ============================================================================

pub fn get_controlled_spending_account(wallet: u64) -> Address {
    let (spending_bytes, _exists) =
        intrinsics::app_global_get_ex_bytes(wallet, Bytes::from_slice(PRINCIPAL_KEY_SPENDING));
    let sender = Address::from_bytes_unchecked(spending_bytes);
    let (auth, ok) = intrinsics::acct_params_auth_addr(sender);
    assert(ok);
    puya_sdk::logged_assert!(auth == global::current_application_address(), "errNath");
    sender
}

pub fn rekey_address(rekey_back: bool, wallet: u64) -> Address {
    if !rekey_back {
        Address::zero()
    } else {
        AppId(wallet).address()
    }
}

pub fn app_address(app_id: u64) -> Address {
    Address::from_bytes_unchecked(intrinsics::sha512_256(
        Bytes::from_slice(b"appID").concat(Bytes::from_u64(app_id)),
    ))
}

pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address(wallet_factory)
}

pub fn get_origin_account(wallet: u64) -> Address {
    let (controlled_bytes, exists) =
        intrinsics::app_global_get_ex_bytes(wallet, Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED));
    puya_sdk::logged_assert!(exists && controlled_bytes.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(controlled_bytes)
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

#[inline(always)]
fn auth_addr_of(account: Address) -> Address {
    let (auth, _exists) = intrinsics::acct_params_auth_addr(account);
    auth
}

fn plain_principal(sender: Address) -> Principal {
    Principal {
        wallet: 0,
        principal: sender,
        origin: Address::zero(),
        spender: sender,
        referrer: Address::zero(),
        via_plugin: false,
    }
}

fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_addr, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_addr {
        return auth_addr_of(wallet_addr) == Address::zero();
    }
    auth_addr_of(controlled) == wallet_addr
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
        let (spending, spending_exists) =
            intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(PRINCIPAL_KEY_SPENDING));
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
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED));
    if !(controlled_exists && controlled_bytes.len() == 32) {
        if strict {
            puya_sdk::logged_err!("errIwlt");
        }
        return plain_principal(sender);
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, sender);

    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(PRINCIPAL_KEY_REFERRER));
    let referrer = if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        Address::zero()
    };

    Principal {
        wallet: hint,
        principal: if live { controlled } else { sender },
        origin: if live { controlled } else { Address::zero() },
        spender: sender,
        referrer,
        via_plugin,
    }
}

pub fn plugin_principal(wallet: u64, wallet_factory: u64) -> Principal {
    puya_sdk::logged_assert!(is_genuine_wallet(wallet, wallet_factory), "errHnwl");
    let (spending, spending_exists) =
        intrinsics::app_global_get_ex_bytes(wallet, Bytes::from_slice(PRINCIPAL_KEY_SPENDING));
    puya_sdk::logged_assert!(spending_exists && spending.len() == 32, "errHnbd");
    let spender = Address::from_bytes(spending);
    let auth = auth_addr_of(spender);
    puya_sdk::logged_assert!(auth == global::current_application_address(), "errNath");
    resolve_principal_ctx(
        wallet_factory,
        wallet,
        spender,
        global::current_application_id().0,
        global::current_application_address(),
        true,
    )
}

pub fn plugin_principal_of(akita_dao: u64, wallet: u64) -> Principal {
    plugin_principal(wallet, get_akita_app_list_field::<88>(akita_dao))
}

#[inline(always)]
pub fn gate_ctx(p: Principal) -> (Address, u64, Address) {
    (p.principal, p.wallet, p.spender)
}

// ============================================================================
// EscrowFactory legacy wallet lookup
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn ESCROW_GET_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowAbiMarker as EscrowAbi>::get)
}

pub fn legacy_wallet_of(akita_dao: u64, address: Address) -> u64 {
    let escrow_factory = get_other_app_list_field::<24>(akita_dao);
    let wallet_factory = get_akita_app_list_field::<88>(akita_dao);

    begin_app_call(None, escrow_factory, None);
    app_arg_bytes(ESCROW_GET_SELECTOR());
    app_arg(address);
    itxn::submit();
    let data: Bytes = arc4::abi_return::<Bytes>();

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

// ============================================================================
// Inner-transaction builders (explicit Sender / RekeyTo support)
// ============================================================================

#[inline(always)]
pub fn raw_app_call_fields(sender: Option<Address>, app_id: u64, rekey_to: Option<Address>) {
    itxn::field_application_id(AppId(app_id));
    if let Some(s) = sender {
        itxn::field_sender(s);
    }
    if let Some(r) = rekey_to {
        itxn::field_rekey_to(r);
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_fee(0);
}

#[inline(always)]
pub fn begin_app_call(sender: Option<Address>, app_id: u64, rekey_to: Option<Address>) {
    itxn::begin();
    raw_app_call_fields(sender, app_id, rekey_to);
}

#[inline(always)]
pub fn next_app_call(sender: Option<Address>, app_id: u64, rekey_to: Option<Address>) {
    itxn::next();
    raw_app_call_fields(sender, app_id, rekey_to);
}

#[inline(always)]
pub fn app_selector(sel: impl puya_sdk::arc4::IntoAbiSelector) {
    itxn::field_application_args(sel.into_abi_selector());
}

#[inline(always)]
pub fn app_arg<T: Arc4Codec>(value: T) {
    itxn::field_application_args(value.arc4_encode());
}

#[inline(always)]
pub fn app_arg_bytes(value: Bytes) {
    itxn::field_application_args(value);
}

#[inline(always)]
pub fn payment_fields(
    sender: Option<Address>,
    receiver: Address,
    amount: u64,
    rekey_to: Option<Address>,
) {
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(receiver);
    itxn::field_amount(amount);
    if let Some(s) = sender {
        itxn::field_sender(s);
    }
    if let Some(r) = rekey_to {
        itxn::field_rekey_to(r);
    }
    itxn::field_fee(0);
}

#[inline(always)]
pub fn begin_payment(
    sender: Option<Address>,
    receiver: Address,
    amount: u64,
    rekey_to: Option<Address>,
) {
    itxn::begin();
    payment_fields(sender, receiver, amount, rekey_to);
}

#[inline(always)]
pub fn next_payment(
    sender: Option<Address>,
    receiver: Address,
    amount: u64,
    rekey_to: Option<Address>,
) {
    itxn::next();
    payment_fields(sender, receiver, amount, rekey_to);
}

#[inline(always)]
pub fn asset_transfer_fields(
    sender: Option<Address>,
    asset: u64,
    receiver: Address,
    amount: u64,
    close_to: Option<Address>,
) {
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(puya_sdk::AssetId(asset));
    itxn::field_asset_receiver(receiver);
    itxn::field_asset_amount(amount);
    if let Some(s) = sender {
        itxn::field_sender(s);
    }
    if let Some(c) = close_to {
        itxn::field_asset_close_to(c);
    }
    itxn::field_fee(0);
}

#[inline(always)]
pub fn begin_asset_transfer(
    sender: Option<Address>,
    asset: u64,
    receiver: Address,
    amount: u64,
    close_to: Option<Address>,
) {
    itxn::begin();
    asset_transfer_fields(sender, asset, receiver, amount, close_to);
}

#[inline(always)]
pub fn next_asset_transfer(
    sender: Option<Address>,
    asset: u64,
    receiver: Address,
    amount: u64,
    close_to: Option<Address>,
) {
    itxn::next();
    asset_transfer_fields(sender, asset, receiver, amount, close_to);
}

#[inline(always)]
pub fn submit() {
    itxn::submit();
}

#[inline(always)]
pub fn abi_return<T: Arc4Codec>() -> T {
    arc4::abi_return::<T>()
}

// ============================================================================
// Base contract MBR computations
// ============================================================================

pub const fn staking_rewards_mbr(winning_tickets: u64) -> u64 {
    MIN_POOL_REWARDS_MBR
        + BOX_COST_PER_BYTE * POOL_REWARD_WINNING_TICKET_BYTES * winning_tickets
}

pub fn staking_pool_mbr(winning_tickets: u64) -> StakingPoolMBRData {
    StakingPoolMBRData {
        entries: POOL_ENTRIES_BASE_MBR,
        uniques: POOL_UNIQUES_MBR,
        entriesByAddress: POOL_ENTRIES_BY_ADDRESS_EXACT_MBR,
        rewards: staking_rewards_mbr(winning_tickets),
        disbursements: POOL_DISBURSEMENT_SMBR,
    }
}

pub fn rewards_mbr(title: String, note: String) -> RewardsMBRData {
    RewardsMBRData {
        disbursements: MIN_DISBURSEMENTS_MBR
            + BOX_COST_PER_BYTE * (title.len() + note.len()),
        userAllocations: USER_ALLOCATION_MBR,
    }
}

pub type Proof = puya_sdk::Array<FixedBytes<32>>;

// ============================================================================
// Shared Akita base contract traits
// ============================================================================

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`): shared by the
/// classic Akita plugins in this group through `#[puya_sdk::contract]` state traits.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    fn version(&self) -> GlobalState<String>;

    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// `AkitaBaseContract` methods; default bodies reach the shared `AkitaBaseState` getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        require_akita_dao_wallet(self.akita_dao().get());
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    fn opUp(&self) {}
}

/// Shared `RewardsPlugin` MBR calculation.
#[puya_sdk::contract]
pub trait BaseRewards {
    #[puya_sdk::method(readonly)]
    fn mbr(&self, title: String, note: String) -> RewardsMBRData {
        rewards_mbr(title, note)
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowAbiMarker;
impl EscrowAbi for EscrowAbiMarker {}

