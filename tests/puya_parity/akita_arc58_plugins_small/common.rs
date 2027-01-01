//! Shared helpers, constants, ARC-4 structs and cross-contract selectors for the Akita ARC-58
//! plugin parity ports.

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::crypto;
use puya_sdk::{
    Address, AppId, Array, Arc4Codec, Bytes, FixedBytes, String, TxnType, assert, global, intrinsics,
    itxn, selector, tx,
};

// ============================================================================
// ARC-58 wallet helpers (`@akita-protocol/plugin/functions.ts`, `utils/principal.ts`)
// ============================================================================

pub const SPENDING_ADDRESS_KEY: &[u8] = b"spending_address";
pub const CONTROLLED_ADDRESS_KEY: &[u8] = b"controlled_address";
pub const REFERRER_KEY: &[u8] = b"referrer";
pub const CURRENT_PLUGIN_KEY: &[u8] = b"current_plugin";
pub const REKEY_INDEX_KEY: &[u8] = b"rekey_index";

/// `global GroupID` (not yet exposed by puya-sdk's `global` module).
#[puya_sdk::intrinsic("global_group_id")]
pub fn group_id() -> Bytes {
    unreachable!()
}

/// `getSpendingAccount(wallet)` — raw reading of the wallet's spending address (no auth check).
#[inline(always)]
pub fn get_spending_account(wallet: AppId) -> Address {
    let (spending, _) = intrinsics::app_global_get_ex_bytes(
        wallet.0,
        Bytes::from_slice(SPENDING_ADDRESS_KEY),
    );
    Address::from_bytes_unchecked(spending)
}

/// `getControlledSpendingAccount(wallet)` — asserts the spending account is rekeyed to this app.
pub fn get_controlled_spending_account(wallet: AppId) -> Address {
    let sender = get_spending_account(wallet);
    puya_sdk::logged_assert!(
        sender.auth_address() == global::current_application_address(),
        "errNath"
    );
    sender
}

/// `rekeyAddress(rekeyBack, wallet)`.
#[inline(always)]
pub fn rekey_address(rekey_back: bool, wallet: AppId) -> Address {
    if !rekey_back {
        return Address::zero();
    }
    wallet.address()
}

/// Outlined `rekeyAddress` variant for contracts with several callsites.
pub fn rekey_address_shared(rekey_back: bool, wallet: AppId) -> Address {
    if !rekey_back {
        return Address::zero();
    }
    wallet.address()
}

/// `rekeyBackIfNecessary(rekeyBack, wallet)` — zero-amount self payment rekeying back.
pub fn rekey_back_if_necessary(rekey_back: bool, wallet: AppId) {
    if rekey_back {
        let sender = get_spending_account(wallet);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(sender);
        itxn::field_amount(0);
        itxn::field_rekey_to(rekey_address(rekey_back, wallet));
        itxn::field_fee(0);
        itxn::submit();
    }
}

/// `op.AppParams.getAddress(appId)` (remote application address).
pub fn app_address(app_id: u64) -> Address {
    AppId(app_id).address()
}

/// `op.sha512_256('appID' || itob(appId))`.
pub fn app_address_computed(app_id: u64) -> Address {
    Address::from_bytes_unchecked(crypto::sha512_256(
        Bytes::from_slice(b"appID").concat(intrinsics::itob(app_id)),
    ))
}

/// `authAddrOf(account)` — ignores the exists flag (zero address when unfunded).
pub fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

/// `isGenuineWallet(wallet, walletFactory)`.
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_computed(wallet_factory)
}

fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        return auth_addr_of(wallet_address) == Address::zero();
    }
    auth_addr_of(controlled) == wallet_address
}

/// `pluginPrincipal(wallet, walletFactory).principal` (`utils/principal.ts`).
pub fn plugin_principal(wallet: AppId, wallet_factory: u64) -> Address {
    puya_sdk::logged_assert!(is_genuine_wallet(wallet.0, wallet_factory), "errHnwl");
    let (spending, spending_exists) = intrinsics::app_global_get_ex_bytes(
        wallet.0,
        Bytes::from_slice(SPENDING_ADDRESS_KEY),
    );
    puya_sdk::logged_assert!(spending_exists && spending.len() == 32, "errHnbd");
    let spender = Address::from_bytes_unchecked(spending);
    puya_sdk::logged_assert!(auth_addr_of(spender) == global::current_application_address(), "errNath");
    let caller_app = global::current_application_id().0;
    let caller_addr = global::current_application_address();
    let hint = wallet.0;
    // resolvePrincipalCtx(callerApp, hint, sender=spender, callerAddr) with strict=true.
    if caller_app != hint {
        let (spending2, spending2_exists) = intrinsics::app_global_get_ex_bytes(
            hint,
            Bytes::from_slice(SPENDING_ADDRESS_KEY),
        );
        puya_sdk::logged_assert!(
            spending2_exists
                && spending2.len() == 32
                && spending2 == spender.as_bytes()
                && spender != caller_addr,
            "errHnbd"
        );
    }
    let (controlled_bytes, controlled_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_slice(CONTROLLED_ADDRESS_KEY));
    puya_sdk::logged_assert!(controlled_exists && controlled_bytes.len() == 32, "errIwlt");
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, spender);
    if live { controlled } else { spender }
}

// ============================================================================
// Shared plugin constants and cross-contract selectors
// ============================================================================

pub const CALLER_TYPE_OTHER: u64 = 0;
pub const CALLER_TYPE_GLOBAL: u64 = 1;
pub const CALLER_TYPE_ADMIN: u64 = 2;

pub const AKITA_DAO_WALLET_KEY: &[u8] = b"wallet";
pub const AKITA_APP_LIST_KEY: &[u8] = b"aal";

/// `getAkitaDAOWallet(akitaDAO)`.
#[inline(always)]
pub fn akita_dao_wallet(akita_dao: AppId) -> AppId {
    let (id, _) = intrinsics::app_global_get_ex_u64(
        akita_dao.0,
        Bytes::from_slice(AKITA_DAO_WALLET_KEY),
    );
    AppId(id)
}

/// `getAkitaAppList(akitaDAO).<field>` by tuple field index (each uint64 at offset 8*idx).
#[inline(always)]
pub fn akita_app_list_u64(akita_dao: AppId, field_idx: u64) -> u64 {
    let (bytes, _) = intrinsics::app_global_get_ex_bytes(
        akita_dao.0,
        Bytes::from_slice(AKITA_APP_LIST_KEY),
    );
    bytes.extract_u64(field_idx * 8)
}

/// `arc58_rekeyToPlugin(uint64,uint64,string,uint64[],(uint64,uint64)[])void` selector.
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REKEY_TO_PLUGIN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_rekey_to_plugin)
}
/// `arc58_getPlugins((uint64,address,string)[])(...)[]` selector.
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GET_PLUGINS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_get_plugins)
}

// ============================================================================
// ARC-58 account types (internal ABI codecs)
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginKey {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct MethodInfo {
    pub selector: FixedBytes<4>,
    pub cooldown: u64,
    pub lastCalled: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginInfo {
    pub escrow: u64,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: Array<MethodInfo>,
    pub admin: bool,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub lastCalled: u64,
    pub start: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct PluginInstall {
    pub plugin: u64,
    pub caller: Address,
    pub escrow: String,
    pub admin: bool,
    pub delegationType: u8,
    pub lastValid: u64,
    pub cooldown: u64,
    pub methods: Array<(FixedBytes<4>, u64)>,
    pub useRounds: bool,
    pub useExecutionKey: bool,
    pub coverFees: bool,
    pub canReclaim: bool,
    pub defaultToEscrow: bool,
}

/// Issues `arc58_getPlugins` with one key (default inner sender, fee 0) and decodes the result.
pub fn arc58_get_plugins(wallet: AppId, keys: Array<PluginKey>) -> Array<PluginInfo> {
    itxn::begin();
    itxn::field_application_id(wallet);
    itxn::field_application_args(SEL_GET_PLUGINS());
    itxn::field_application_args(keys.arc4_encode());
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_fee(0);
    itxn::submit();
    arc4::abi_return::<Array<PluginInfo>>()
}

/// `grantInfo(wallet, plugin, caller, escrow)` (`utils/base-contracts/grant-policy.ts`).
pub fn grant_info(wallet: AppId, plugin: u64, caller: Address, escrow: String) -> PluginInfo {
    let mut keys = Array::<PluginKey>::new();
    keys.push(PluginKey {
        plugin,
        caller,
        escrow,
    });
    let infos = arc58_get_plugins(wallet, keys);
    infos.get(0)
}

/// `grantStart(wallet, plugin, caller, escrow)`.
pub fn grant_start(wallet: AppId, plugin: u64, caller: Address, escrow: String) -> u64 {
    grant_info(wallet, plugin, caller, escrow).start
}

// ============================================================================
// Meta record helpers (`meta/functions.ts`, `utils/base-contracts/grant-policy.ts`)
// ============================================================================

pub const MAX_RECORD_KEY_BYTES: u64 = 31;
pub const RECORD_HEADER_BYTES: u64 = 12;
pub const MAX_INLINE_RECORD_BYTES: u64 = 1024;

#[derive(Copy, Clone)]
pub struct MetaRecordRead {
    pub exists: bool,
    pub revision: u64,
    pub data: Bytes,
}

/// `metaRecordKey(account, key)`.
pub fn meta_record_key(account: Address, key: Bytes) -> Bytes {
    puya_sdk::logged_assert!(
        key.len() > 0 && key.len() <= MAX_RECORD_KEY_BYTES,
        "errMkey"
    );
    account.as_bytes().concat(key)
}

/// `policyRecordKey(plugin, caller, escrow)`.
pub fn policy_record_key(plugin: u64, caller: Address, escrow: String) -> Bytes {
    let id = crypto::sha256((plugin, caller, escrow).arc4_encode());
    Bytes::from_slice(&[0]).concat(id.extract(0, MAX_RECORD_KEY_BYTES - 1))
}

/// `readMetaRecord(registry, account, key)` (AVM 13 direct foreign-box read).
pub fn read_meta_record(registry: AppId, account: Address, key: Bytes) -> MetaRecordRead {
    let id = meta_record_key(account, key);
    let name = Bytes::from_slice(b"m").concat(id);
    let (length, exists) = intrinsics::app_box_len(registry, name);
    if !exists {
        return MetaRecordRead {
            exists: false,
            revision: 0,
            data: Bytes::empty(),
        };
    }
    let size = length - RECORD_HEADER_BYTES;
    puya_sdk::logged_assert!(size <= MAX_INLINE_RECORD_BYTES, "errMrsl");
    let (value, _) = intrinsics::app_box_get(registry, name);
    let record = arc4::decode::<(u64, Bytes)>(value);
    MetaRecordRead {
        exists: true,
        revision: record.0,
        data: record.1,
    }
}

/// `policyOwner(wallet)`.
pub fn policy_owner(wallet: AppId) -> Address {
    let (controlled, _) = intrinsics::app_global_get_ex_bytes(
        wallet.0,
        Bytes::from_slice(CONTROLLED_ADDRESS_KEY),
    );
    Address::from_bytes_unchecked(controlled)
}

/// `getRekeyIndex(wallet)`.
pub fn get_rekey_index(wallet: AppId) -> u64 {
    intrinsics::app_global_get_ex_u64(wallet.0, Bytes::from_slice(REKEY_INDEX_KEY)).0
}

// ============================================================================
// Wide arithmetic / opcode budget helpers
// ============================================================================

/// `op.divw(...op.mulw(a, b), c)`: fails if `c == 0` or the quotient overflows uint64.
pub fn divw(a: u64, b: u64, c: u64) -> u64 {
    let (hi, lo) = puya_sdk::ops::mulw(a, b);
    let (q_hi, q_lo, _, _) = puya_sdk::ops::divmodw(hi, lo, 0, c);
    assert(q_hi == 0);
    q_lo
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    fn arc58_rekey_to_plugin(&self, arg0: u64, arg1: u64, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<u64>, arg4: puya_sdk::DynamicArray<(u64, u64)>);
    #[puya_sdk::method(name = "arc58_getPlugins")]
    fn arc58_get_plugins(&self, arg0: puya_sdk::DynamicArray<(u64, puya_sdk::Address, puya_sdk::String)>) -> puya_sdk::DynamicArray<(u64, u8, u64, u64, puya_sdk::DynamicArray<(puya_sdk::FixedBytes<4>, u64, u64)>, bool, bool, bool, bool, bool, u64, u64)>;
}

#[allow(dead_code, non_camel_case_types)]
struct Arc58AbiMarker;
impl Arc58Abi for Arc58AbiMarker {}

