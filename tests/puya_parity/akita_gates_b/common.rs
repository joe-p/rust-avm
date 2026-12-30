//! Shared constants, ARC-4 structs, selectors and helpers for the Akita Gate parity ports
//! (`gates/base.ts`, `gates/constants.ts`, `gates/errors.ts`, `gates/types.ts`,
//! `utils/principal.ts`, `utils/functions.ts`, `utils/operators.ts`, and the subscription
//! sub-gate helpers).

#![allow(dead_code, non_upper_case_globals, non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, UInt8};
use puya_sdk::{
    Address, AppId, Bytes, FixedBytes, GlobalState, Packable, String, assert, crypto, global,
    intrinsics, ops, tx,
};

// ============================================================================
// Constants
// ============================================================================

pub const GateGlobalStateKeyRegistryCursor: &str = "registry_cursor";
pub const GateGlobalStateKeyRegistrationShape: &str = "registration_shape";
pub const GateGlobalStateKeyCheckShape: &str = "check_shape";

pub const OperatorAndValueByteLength: u64 = 9;
pub const OperatorAndValueRegistryMBR: u64 = 9_300;
pub const UserOperatorValueRegistryMBR: u64 = 22_100;

pub const StakingAmountGateRegistryMBR: u64 = 13_300;
pub const StakingPowerGateRegistryMBR: u64 = 12_500;
pub const SubscriptionGateRegistryMBR: u64 = 21_700;
pub const SubscriptionStreakGateRegistryMBR: u64 = 25_300;

pub const STAKING_TYPE_HEARTBEAT: u8 = 10;
pub const STAKING_TYPE_SOFT: u8 = 20;
pub const STAKING_TYPE_HARD: u8 = 30;
pub const STAKING_TYPE_LOCK: u8 = 40;

pub const ONE_WEEK: u64 = 604_800;
pub const ONE_DAY: u64 = 86_400;
pub const ONE_YEAR_IN_DAYS: u64 = 365;
pub const SubscriptionGraceMax: u64 = 86_400;

pub const AND: u8 = 10;
pub const OR: u8 = 20;
pub const Equal: u64 = 10;
pub const NotEqual: u64 = 20;
pub const LessThan: u64 = 30;
pub const LessThanOrEqualTo: u64 = 40;
pub const GreaterThan: u64 = 50;
pub const GreaterThanOrEqualTo: u64 = 60;

// DAO global keys
pub const DAO_KEY_WALLET: &[u8] = b"wallet";
pub const DAO_KEY_AKITA_APP_LIST: &[u8] = b"aal";
pub const DAO_KEY_OTHER_APP_LIST: &[u8] = b"oal";
pub const DAO_KEY_SOCIAL_APP_LIST: &[u8] = b"sal";

pub const PRINCIPAL_KEY_CONTROLLED: &[u8] = b"controlled_address";

// ARC-65 error codes (`gates/errors.ts`, `utils/errors.ts`)
pub const errGateFailed: &str = "errFgte";
pub const errInvalidPayment: &str = "errIpay";
pub const errNotAkitaDao: &str = "errNdao";
pub const errInvalidArgCount: &str = "errIarg";
pub const errInvalidRegistryArg: &str = "errIrga";
pub const errBadOperation: &str = "errBopr";
pub const errInvalidWallet: &str = "errIwlt";
pub const errInvalidPercentage: &str = "errIpct";

// Cross-contract selectors.
#[inline(always)]
#[allow(non_snake_case)]
pub fn CHECK_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesBCommonAbiMarker as AkitaGatesBCommonAbi>::check)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn CHECK_FOR_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesBCommonAbiMarker as AkitaGatesBCommonAbi>::check_for)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn COST_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesBCommonAbiMarker as AkitaGatesBCommonAbi>::cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn REGISTER_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesBCommonAbiMarker as AkitaGatesBCommonAbi>::register)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn GET_ENTRY_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesBCommonAbiMarker as AkitaGatesBCommonAbi>::get_entry)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn ESCROW_GET_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowAbiMarker as EscrowAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SOCIAL_GET_META_EXISTS_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_meta_exists)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SOCIAL_GET_META_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_meta)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SOCIAL_GET_USER_IMPACT_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_user_impact)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn GRAPH_IS_FOLLOWING_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GraphAbiMarker as GraphAbi>::is_following)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn GRAPH_GET_FOLLOW_INDEX_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GraphAbiMarker as GraphAbi>::get_follow_index)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn MODERATOR_META_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGatesBCommonAbiMarker as AkitaGatesBCommonAbi>::moderator_meta)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn STAKING_GET_INFO_SELECTOR_FIXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_info)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn STAKING_GET_HEARTBEAT_AVERAGE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_heartbeat_average)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn STAKING_SOFT_CHECK_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::soft_check)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SUBSCRIPTIONS_GET_SERVICE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::get_service)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SUBSCRIPTIONS_GET_SUBSCRIPTION_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::get_subscription)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SUBSCRIPTIONS_IS_SHUTDOWN_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubscriptionsAbiMarker as SubscriptionsAbi>::is_shutdown)
}

// ============================================================================
// ARC-4 types
// ============================================================================

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct OperatorAndValue {
    pub op: UInt8,
    pub value: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SocialFollowerIndexGateRegistryInfo {
    pub user: Address,
    pub op: UInt8,
    pub value: u64,
}

/// `StakingAmountGateRegistryInfo` contains a field named `type`, so its codec is written by
/// hand while keeping the `__puya_arc4_struct` marker expected by the backend's ARC-4 bridge.
#[doc(alias = "__puya_arc4_struct")]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakingAmountGateRegistryInfo {
    pub op: UInt8,
    pub asset: u64,
    pub r#type: UInt8,
    pub amount: u64,
    pub includeEscrowed: bool,
}

impl arc4::Arc4Codec for StakingAmountGateRegistryInfo {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 19;

    #[inline(always)]
    fn arc4_encode(self) -> Bytes {
        intrinsics::arc4_encode_bridge(self)
    }

    #[inline(always)]
    fn arc4_decode(bytes: Bytes) -> Self {
        assert(bytes.len() == 19);
        intrinsics::arc4_decode_bridge::<Self>(bytes)
    }

    #[inline(always)]
    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        intrinsics::arc4_decode_bridge::<Self>(bytes)
    }

    #[inline(always)]
    fn arc4_default() -> Self {
        Self {
            op: UInt8::zero(),
            asset: 0,
            r#type: UInt8::zero(),
            amount: 0,
            includeEscrowed: false,
        }
    }

    #[inline(always)]
    fn arc4_validate(bytes: Bytes) {
        assert(bytes.len() == 19);
    }
}

impl Packable for StakingAmountGateRegistryInfo {
    const ENCODED_LEN: u64 = 19;

    #[inline(always)]
    fn to_bytes(self) -> Bytes {
        <Self as arc4::Arc4Codec>::arc4_encode(self)
    }

    #[inline(always)]
    fn from_bytes(bytes: Bytes) -> Self {
        <Self as arc4::Arc4Codec>::arc4_decode(bytes)
    }

    #[inline(always)]
    fn from_bytes_unchecked(bytes: Bytes) -> Self {
        <Self as arc4::Arc4Codec>::arc4_decode_unchecked(bytes)
    }
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakingPowerGateRegistryInfo {
    pub op: UInt8,
    pub asset: u64,
    pub power: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionGateRegistryInfo {
    pub merchant: Address,
    pub serviceID: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionGateCheckParams {
    pub subscriber: Address,
    pub id: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionStreakGateRegistryInfo {
    pub merchant: Address,
    pub serviceID: u64,
    pub op: UInt8,
    pub streak: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct GateCtx {
    pub principal: Address,
    pub wallet: u64,
    pub spender: Address,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SubscriptionKey {
    pub address: Address,
    pub id: u64,
}

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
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

#[puya_sdk::arc4_struct]
#[allow(non_snake_case)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Service {
    pub status: UInt8,
    pub interval: u64,
    pub asset: u64,
    pub amount: u64,
    pub passes: u64,
    pub gateID: u64,
    pub payoutAddress: Address,
    pub title: String,
    pub description: String,
    pub bannerImage: FixedBytes<36>,
    pub highlightMessage: UInt8,
    pub highlightColor: FixedBytes<3>,
}

// ============================================================================
// Helpers
// ============================================================================

/// Address of application `appId`, computed without needing the app as a resource.
#[inline(always)]
pub fn app_address_of(app_id: u64) -> Address {
    Address::from_bytes_unchecked(crypto::sha512_256(
        Bytes::from_slice(b"appID").concat(Bytes::from_u64(app_id)),
    ))
}

#[inline(always)]
fn app_list_u64(dao: u64, key: &[u8], offset: u64) -> u64 {
    let (data, _exists) =
        intrinsics::app_global_get_ex_bytes(dao, Bytes::from_slice(key));
    data.extract_u64(offset)
}

/// `AkitaAppList.staking` (offset 0).
#[inline(always)]
pub fn akita_app_list_staking_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_AKITA_APP_LIST, 0)
}

/// `AkitaAppList.subscriptions` (offset 32).
#[inline(always)]
pub fn akita_app_list_subscriptions_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_AKITA_APP_LIST, 32)
}

/// `AkitaAppList.wallet` (offset 88).
#[inline(always)]
pub fn akita_app_list_wallet_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_AKITA_APP_LIST, 88)
}

/// `OtherAppList.escrow` (offset 24).
#[inline(always)]
pub fn other_app_list_escrow_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_OTHER_APP_LIST, 24)
}

/// `AkitaSocialAppList.social` (offset 0).
#[inline(always)]
pub fn social_app_list_social_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_SOCIAL_APP_LIST, 0)
}

/// `AkitaSocialAppList.graph` (offset 8).
#[inline(always)]
pub fn social_app_list_graph_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_SOCIAL_APP_LIST, 8)
}

/// `AkitaSocialAppList.impact` (offset 16).
#[inline(always)]
pub fn social_app_list_impact_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_SOCIAL_APP_LIST, 16)
}

/// `AkitaSocialAppList.moderation` (offset 24).
#[inline(always)]
pub fn social_app_list_moderation_id(dao: u64) -> u64 {
    app_list_u64(dao, DAO_KEY_SOCIAL_APP_LIST, 24)
}

/// `AkitaBaseContract.getAkitaDAOWallet().address` (DAO global `wallet`, `AppParams.AppAddress`).
#[inline(always)]
pub fn dao_wallet_address(dao: u64) -> Address {
    let (wallet_id, _exists) =
        intrinsics::app_global_get_ex_u64(dao, Bytes::from_slice(DAO_KEY_WALLET));
    AppId(wallet_id).address()
}

/// `principal.ts::isGenuineWallet`.
#[inline(always)]
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_of(wallet_factory)
}

#[inline(always)]
fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

/// `utils/functions.ts::getOriginAccount`.
pub fn get_origin_account(wallet_id: AppId) -> Address {
    let (bytes, exists) = intrinsics::app_global_get_ex_bytes(
        wallet_id.0,
        Bytes::from_slice(PRINCIPAL_KEY_CONTROLLED),
    );
    puya_sdk::logged_assert!(exists && bytes.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(bytes)
}

/// `utils/functions.ts::legacyWalletOf`.
pub fn legacy_wallet_of(dao: u64, address: Address) -> AppId {
    let escrow_factory = other_app_list_escrow_id(dao);
    let wallet_factory = akita_app_list_wallet_id(dao);
    let data: Bytes = AbiCall::new(AppId(escrow_factory), ESCROW_GET_SELECTOR())
        .args((address,))
        .submit_ret();
    if data.len() != 8 {
        return AppId(0);
    }
    let wallet = intrinsics::btoi(data);
    if is_genuine_wallet(wallet, wallet_factory) {
        AppId(wallet)
    } else {
        AppId(0)
    }
}

/// `utils/functions.ts::legacyOriginOr`.
pub fn legacy_origin_or(wallet_id: AppId, or: Address) -> Address {
    if wallet_id.0 == 0 {
        return or;
    }
    let origin = get_origin_account(wallet_id);
    let wallet_address = wallet_id.address();
    if origin != wallet_address
        && origin != tx::sender()
        && auth_addr_of(origin) != wallet_address
    {
        return or;
    }
    origin
}

/// `subscription/utils.ts::subscriberControlledBy`.
pub fn subscriber_controlled_by(dao: u64, subscriber: Address, caller: Address) -> bool {
    if subscriber == caller {
        return true;
    }
    let wallet = legacy_wallet_of(dao, subscriber);
    if wallet.0 == 0 {
        return false;
    }
    legacy_origin_or(wallet, subscriber) == caller
}

/// `principal.ts::ownsAtRest`.
pub fn owns_at_rest(wallet_factory: u64, wallet: u64, account: Address) -> bool {
    if !is_genuine_wallet(wallet, wallet_factory) {
        return false;
    }
    let wallet_address = AppId(wallet).address();
    if account == wallet_address {
        auth_addr_of(wallet_address) == Address::zero()
    } else {
        auth_addr_of(account) == wallet_address
    }
}

/// `utils/functions.ts::ctxOwnsOf`.
pub fn ctx_owns_of(dao: u64, ctx: GateCtx, account: Address) -> bool {
    if account == ctx.principal || account == ctx.spender {
        return true;
    }
    ctx.wallet != 0
        && owns_at_rest(akita_app_list_wallet_id(dao), ctx.wallet, account)
}

/// `subscription/utils.ts::subscriptionPaidUp`.
pub fn subscription_paid_up(start_date: u64, interval: u64, last_payment: u64) -> bool {
    let now = global::latest_timestamp();
    if interval == 0 || start_date > now {
        return false;
    }
    let current_window_start = now - ((now - start_date) % interval);
    if last_payment >= current_window_start {
        return true;
    }
    let previous_window_start = if current_window_start >= interval {
        current_window_start - interval
    } else {
        0
    };
    let quarter = interval / 4;
    let grace = if quarter < SubscriptionGraceMax {
        quarter
    } else {
        SubscriptionGraceMax
    };
    last_payment >= previous_window_start && now < current_window_start + grace
}

#[derive(Copy, Clone)]
pub struct ActiveSubscription {
    pub active: bool,
    pub streak: u64,
}

/// `subscription/utils.ts::getActiveSubscription`.
pub fn get_active_subscription(
    dao: u64,
    subscriber: Address,
    id: u64,
    merchant: Address,
    service_id: u64,
) -> ActiveSubscription {
    let subscriptions_app = akita_app_list_subscriptions_id(dao);
    let info: SubscriptionInfoWithExistence =
        AbiCall::new(AppId(subscriptions_app), SUBSCRIPTIONS_GET_SUBSCRIPTION_SELECTOR())
            .args((SubscriptionKey {
                address: subscriber,
                id,
            },))
            .submit_ret();
    let now = global::latest_timestamp();
    if !info.exists
        || service_id == 0
        || info.serviceID != service_id
        || info.recipient != merchant
        || info.interval == 0
        || info.startDate > now
    {
        return ActiveSubscription {
            active: false,
            streak: 0,
        };
    }

    let shutdown: bool = AbiCall::new(AppId(subscriptions_app), SUBSCRIPTIONS_IS_SHUTDOWN_SELECTOR())
        .args((merchant, service_id))
        .submit_ret();
    if shutdown {
        return ActiveSubscription {
            active: false,
            streak: 0,
        };
    }

    ActiveSubscription {
        active: subscription_paid_up(info.startDate, info.interval, info.lastPayment),
        streak: info.streak,
    }
}

/// `utils/functions.ts::wideRatio([a, b], [c, d])`.
pub fn wide_ratio_pair(a: u64, b: u64, c: u64, d: u64) -> u64 {
    puya_sdk::assert_msg!(c > 0 && d > 0, "errIpct");
    let (num_hi, num_lo) = ops::mulw(a, b);
    let (den_hi, den_lo) = ops::mulw(c, d);
    let (overflow, result, _, _) = ops::divmodw(num_hi, num_lo, den_hi, den_lo);
    puya_sdk::assert_msg!(overflow == 0, "errIpct");
    result
}

/// `op.divw(...op.mulw(a, b), c)`.
pub fn divw(a: u64, b: u64, c: u64) -> u64 {
    let (hi, lo) = ops::mulw(a, b);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, c);
    assert(q_hi == 0);
    q_lo
}

/// `utils/functions.ts::getStakingPowerThrough(..., Global.latestTimestamp)`.
pub fn get_staking_power(staking_app: u64, user: Address, asset: u64) -> u64 {
    let info: (u64, u64, u64, u64) =
        AbiCall::new(AppId(staking_app), STAKING_GET_INFO_SELECTOR_FIXED())
            .args((user, (asset, STAKING_TYPE_LOCK)))
            .submit_ret();
    let expiration = info.2;
    let now = global::latest_timestamp();
    if expiration <= now {
        return 0;
    }
    let remaining_time = expiration - now;
    if remaining_time < ONE_WEEK {
        return 0;
    }
    let remaining_days = remaining_time / ONE_DAY;
    let ratio = wide_ratio_pair(info.0, 1_000_000, ONE_YEAR_IN_DAYS, 1_000_000);
    divw(ratio, remaining_days, 1_000_000)
}

/// `Gates/contract.algo.ts` compare-operator switch.
#[inline(always)]
pub fn compare_op(lhs: u64, op: UInt8, rhs: u64) -> bool {
    let op = op.as_u64();
    if op == Equal {
        lhs == rhs
    } else if op == NotEqual {
        lhs != rhs
    } else if op == LessThan {
        lhs < rhs
    } else if op == LessThanOrEqualTo {
        lhs <= rhs
    } else if op == GreaterThan {
        lhs > rhs
    } else if op == GreaterThanOrEqualTo {
        lhs >= rhs
    } else {
        false
    }
}

#[inline(always)]
pub fn sender() -> Address {
    tx::sender()
}

// ============================================================================
// Shared gate contract traits (state getters + method defaults)
// ============================================================================

/// Classic `AkitaBaseContract` storage (`version`, `akitaDAO`) shared by the gate contracts.
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<u64>;
}

/// Shared storage for the gate sub-gates in this group.
#[puya_sdk::contract]
pub trait GateBaseState: AkitaBaseState {
    /// the registry id cursor
    #[state(name = "registryCursor")]
    fn registry_cursor(&self) -> GlobalState<u64>;

    /// the registration input shape
    #[state(name = "registrationShape")]
    fn registration_shape(&self) -> GlobalState<String>;

    /// the check input shape
    #[state(name = "checkShape")]
    fn check_shape(&self) -> GlobalState<String>;
}

/// Shared default methods for the gate sub-gates in this group.
#[puya_sdk::contract]
pub trait GateBase: GateBaseState {
    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == dao_wallet_address(self.akita_dao().value()),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self) {}

    /// Allocates the next registry id from the shared cursor.
    fn new_registry_id(&self) -> u64 {
        let id = self.registry_cursor().value();
        self.registry_cursor().set(id + 1);
        id
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaGatesBCommonAbi {
    #[puya_sdk::method(name = "check")]
    fn check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::Bytes) -> bool;
    #[puya_sdk::method(name = "checkFor")]
    fn check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::Bytes) -> bool;
    #[puya_sdk::method(name = "cost")]
    fn cost(&self, arg0: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "register")]
    fn register(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "getEntry")]
    fn get_entry(&self, arg0: u64) -> puya_sdk::Bytes;
    #[puya_sdk::method(name = "moderatorMeta")]
    fn moderator_meta(&self, arg0: puya_sdk::Address) -> (bool, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaGatesBCommonAbiMarker;
impl AkitaGatesBCommonAbi for AkitaGatesBCommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowAbiMarker;
impl EscrowAbi for EscrowAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GraphAbi {
    #[puya_sdk::method(name = "isFollowing")]
    fn is_following(&self, arg0: puya_sdk::Address, arg1: puya_sdk::Address) -> bool;
    #[puya_sdk::method(name = "getFollowIndex")]
    fn get_follow_index(&self, arg0: puya_sdk::Address, arg1: puya_sdk::Address) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct GraphAbiMarker;
impl GraphAbi for GraphAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SocialAbi {
    #[puya_sdk::method(name = "getMetaExists")]
    fn get_meta_exists(&self, arg0: puya_sdk::Address) -> bool;
    #[puya_sdk::method(name = "getMeta")]
    fn get_meta(&self, arg0: puya_sdk::Address) -> (bool, u64, u64, u64, u64, u64, u64, bool, u64, u64, u64);
    #[puya_sdk::method(name = "getUserImpact")]
    fn get_user_impact(&self, arg0: puya_sdk::Address) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct SocialAbiMarker;
impl SocialAbi for SocialAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingAbi {
    #[puya_sdk::method(name = "getInfo")]
    fn get_info(&self, arg0: puya_sdk::Address, arg1: (u64, u8)) -> (u64, u64, u64, u64);
    #[puya_sdk::method(name = "getHeartbeatAverage")]
    fn get_heartbeat_average(&self, arg0: puya_sdk::Address, arg1: u64, arg2: bool) -> u64;
    #[puya_sdk::method(name = "softCheck")]
    fn soft_check(&self, arg0: puya_sdk::Address, arg1: u64) -> (bool, u64);
}

#[allow(dead_code, non_camel_case_types)]
struct StakingAbiMarker;
impl StakingAbi for StakingAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SubscriptionsAbi {
    #[puya_sdk::method(name = "getService")]
    fn get_service(&self, arg0: puya_sdk::Address, arg1: u64) -> (u8, u64, u64, u64, u64, u64, puya_sdk::Address, puya_sdk::String, puya_sdk::String, puya_sdk::FixedBytes<36>, u8, puya_sdk::FixedBytes<3>);
    #[puya_sdk::method(name = "getSubscription")]
    fn get_subscription(&self, arg0: (puya_sdk::Address, u64)) -> (bool, puya_sdk::Address, u64, u64, u64, u64, u64, u64, u64, u64, u64);
    #[puya_sdk::method(name = "isShutdown")]
    fn is_shutdown(&self, arg0: puya_sdk::Address, arg1: u64) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct SubscriptionsAbiMarker;
impl SubscriptionsAbi for SubscriptionsAbiMarker {}

