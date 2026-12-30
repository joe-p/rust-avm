//! Shared constants, ARC-4 types and helpers for the Akita `StakingPool` and
//! `StakingPoolFactory` ports.
#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiCallArgs, AbiPayment, Arc4Codec};
use puya_sdk::gtxn::{AssetTransferTxn, AppCallTxn, PaymentTxn, TransactionBase};
use puya_sdk::{
    Address, AppId, AssetId, Box, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState,
    OnCompletion, String, TxnType,
    assert, global, intrinsics, itxn, logged_assert, logged_err, ops, selector, tx,
};

// ============================================================================
// Constants
// ============================================================================

pub const POOL_STAKING_TYPE_NONE: u8 = 0;
pub const POOL_STAKING_TYPE_HEARTBEAT: u8 = 10;
pub const POOL_STAKING_TYPE_SOFT: u8 = 20;
pub const POOL_STAKING_TYPE_HARD: u8 = 30;
pub const POOL_STAKING_TYPE_LOCK: u8 = 40;

pub const DISTRIBUTION_TYPE_PERCENTAGE: u8 = 10;
pub const DISTRIBUTION_TYPE_FLAT: u8 = 20;
pub const DISTRIBUTION_TYPE_EVEN: u8 = 30;
pub const DISTRIBUTION_TYPE_SHUFFLE: u8 = 40;

pub const DISBURSEMENT_PHASE_IDLE: u8 = 0;
pub const DISBURSEMENT_PHASE_PREPARATION: u8 = 10;
pub const DISBURSEMENT_PHASE_ALLOCATION: u8 = 20;
pub const DISBURSEMENT_PHASE_FINALIZATION: u8 = 30;

pub const POOL_STATUS_DRAFT: u8 = 0;
pub const POOL_STATUS_FINAL: u8 = 10;

pub const ABORT_LEAVE: u64 = 0;
pub const ABORT_FINALIZE: u64 = 1;
pub const ABORT_CLOSE: u64 = 2;

pub const ENTRY_HINTED: u64 = 0;
pub const ENTRY_UNGATED: u64 = 1;
pub const ENTRY_LEGACY_GATED: u64 = 2;

pub const MERKLE_TREE_TYPE_ASSET: u64 = 1;

pub const BOX_COST_PER_BOX: u64 = 2_500;
pub const BOX_COST_PER_BYTE: u64 = 400;
pub const GLOBAL_STATE_KEY_UINT_COST: u64 = 28_500;
pub const GLOBAL_STATE_KEY_BYTES_COST: u64 = 50_000;
pub const MIN_PROGRAM_PAGES: u64 = 100_000;
pub const MAX_PROGRAM_TOTAL_PAGES: u64 = 8;
pub const LEGACY_CHILD_EXTRA_PROGRAM_PAGES: u64 = 3;
pub const PROGRAM_PAGE_SIZE: u64 = 2_048;
pub const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4_096;

pub const DIVISOR: u64 = 100_000;
pub const IMPACT_DIVISOR: u64 = 1_000;
pub const PayerBoxPrefix: &[u8] = b"$";
pub const PAYER_RECORD_MBR: u64 = 28_500;
pub const THIRTY_DAYS: u64 = 2_592_000;
pub const END_POOL_GRACE_PERIOD: u64 = 604_800;

pub const POOL_ENTRIES_MBR: u64 = 25_300;
pub const POOL_UNIQUES_MBR: u64 = 18_900;
pub const POOL_ENTRIES_BY_ADDRESS_MBR: u64 = 25_300;
pub const MIN_POOL_REWARDS_MBR: u64 = 59_700;
pub const POOL_REWARD_WINNING_TICKET_BYTES: u64 = 8;
pub const POOL_DISBURSEMENT_SMBR: u64 = 6_100;
pub const WINNER_COUNT_CAP: u64 = 10;

pub const POOL_UINT64_BOXMAP_MBR: u64 = 9_300;
pub const MIN_REWARD_EXPIRATION: u64 = 3_600;

pub const POOL_PRINCIPAL_VERSION: u64 = 1;
pub const POOL_PRINCIPALS_MBR: u64 = 31_700;
pub const POOL_ENTRIES_FIXED_BYTES: u64 = 60;
pub const POOL_ENTRIES_BASE_MBR: u64 = 27_300;
pub const POOL_ENTRIES_BY_ADDRESS_EXACT_MBR: u64 = 22_100;

pub const DRAW_DELAY_ROUNDS: u64 = 8;
pub const BEACON_ROUND_INTERVAL: u64 = 8;
pub const BEACON_LAG_ROUNDS: u64 = 4;
pub const BEACON_MAX_WAIT_ROUNDS: u64 = 1_000;

pub const APP_SOFT_STAKES_MBR: u64 = 34_900;
pub const MIN_DISBURSEMENTS_MBR: u64 = 54_500;
pub const USER_ALLOCATION_MBR: u64 = 25_300;

// ============================================================================
// ARC-65 error codes
// ============================================================================




// ============================================================================
// External method selectors
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_GET_INFO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_info)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_GET_HEARTBEAT_AVERAGE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::get_heartbeat_average)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_COMMIT_APP_SOFT_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::commit_app_soft_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_CHECKPOINT_APP_SOFT_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::checkpoint_app_soft_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_RECLAIM_APP_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingAbiMarker as StakingAbi>::reclaim_app_stake)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_FUND_MBR_CREDITS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::fund_mbr_credits)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_USER_ALLOCATIONS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_user_allocations)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CREATE_ASA_USER_ALLOCATIONS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::create_asa_user_allocations)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_CLOSE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::close_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_EDIT_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::edit_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_FINALIZE_DISBURSEMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::finalize_disbursement)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_RECLAIM_REWARDS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::reclaim_rewards)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REWARDS_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RewardsAbiMarker as RewardsAbi>::opt_in)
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
pub fn SEL_META_VERIFY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MetaAbiMarker as MetaAbi>::verify)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_CHECK_FOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::check_for)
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
pub fn SEL_BEACON_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<BeaconAbiMarker as BeaconAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ESCROW_FACTORY_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowFactoryAbiMarker as EscrowFactoryAbi>::get)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_SOCIAL_GET_USER_IMPACT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SocialAbiMarker as SocialAbi>::get_user_impact)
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
pub fn SEL_ARC58_VERIFY_AUTH() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<Arc58AbiMarker as Arc58Abi>::arc58_verify_auth_address)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_REVENUE_MANAGER_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RevenueManagerAbiMarker as RevenueManagerAbi>::opt_in)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_POOL_CREATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::create)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_POOL_INIT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::init)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_STAKING_POOL_DELETE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::delete)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_INIT_BOXED_CONTRACT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaStakingPoolCommonAbiMarker as AkitaStakingPoolCommonAbi>::init_boxed_contract)
}

// ============================================================================
// ABI types
// ============================================================================

pub type Proof = DynamicArray<FixedBytes<32>>;
pub type GateArgs = DynamicArray<Bytes>;
pub type StakeEntry = (u64, u64, Proof);
pub type UserAllocation = (Address, u64);
pub type AllocationReclaimDetails = (Address, u64);
pub type GateCtx = (Address, u64, Address);
pub type EscrowInfo = (u64, Address, bool);

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct RootKey {
    pub address: Address,
    pub name: String,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct FunderInfo {
    pub account: Address,
    pub amount: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct EscrowConfig {
    pub name: String,
    pub app: u64,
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
pub struct EntryKey {
    pub address: Address,
    pub asset: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct EntryData {
    pub address: Address,
    pub asset: u64,
    pub quantity: u64,
    pub gateArgs: GateArgs,
    pub disqualified: bool,
    pub legacyCharged: bool,
    pub heldOut: bool,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct RaffleCursor {
    pub ticket: u64,
    pub stake: u64,
    pub disbursed: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct Reward {
    pub asset: u64,
    pub distribution: u8,
    pub rate: u64,
    pub expiration: u64,
    pub interval: u64,
    pub qualifiedStakers: u64,
    pub qualifiedStake: u64,
    pub royaltyAmount: u64,
    pub winnerCount: u64,
    pub winningTickets: DynamicArray<u64>,
    pub raffleCursor: RaffleCursor,
    pub vrfFailureCount: u64,
    pub phase: u8,
    pub disbursementCursor: u64,
    pub activeDisbursementID: u64,
    pub activeDisbursementRoundStart: u64,
    pub lastDisbursementTimestamp: u64,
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
pub struct StakingPoolState {
    pub status: u8,
    pub title: String,
    pub r#type: u8,
    pub signupTimestamp: u64,
    pub startTimestamp: u64,
    pub allowLateSignups: bool,
    pub endTimestamp: u64,
    pub maxEntries: u64,
    pub entryCount: u64,
    pub rewardCount: u64,
    pub stakeKey: RootKey,
    pub minimumStakeAmount: u64,
    pub gateID: u64,
    pub creator: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct StoredPrincipal {
    pub wallet: u64,
    pub principal: Address,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct ObjectC3416591 {
    pub valid: bool,
    pub balance: u64,
}

// ============================================================================
// DAO / app-list decoding
// ============================================================================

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
pub struct AkitaSocialAppList {
    pub social: u64,
    pub graph: u64,
    pub impact: u64,
    pub moderation: u64,
}

#[derive(Copy, Clone)]
pub struct PluginAppList {
    pub optin: u64,
    pub revenueManager: u64,
    pub update: u64,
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
pub struct Principal {
    pub wallet: u64,
    pub principal: Address,
    pub origin: Address,
    pub spender: Address,
    pub referrer: Address,
    pub viaPlugin: bool,
}

fn app_global_bytes(dao: u64, key: &str) -> Bytes {
    let (bytes, _exists) = intrinsics::app_global_get_ex_bytes(dao, Bytes::from_str(key));
    bytes
}

pub fn get_akita_dao_wallet(dao: u64) -> u64 {
    intrinsics::app_global_get_ex_u64(dao, Bytes::from_str("wallet")).0
}

pub fn get_akita_app_list(dao: u64) -> AkitaAppList {
    let bytes = app_global_bytes(dao, "aal");
    let t: (
        u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64,
    ) = arc4::decode_unchecked(bytes);
    AkitaAppList {
        staking: t.0,
        rewards: t.1,
        pool: t.2,
        prizeBox: t.3,
        subscriptions: t.4,
        gate: t.5,
        auction: t.6,
        hyperSwap: t.7,
        raffle: t.8,
        metaMerkles: t.9,
        marketplace: t.10,
        wallet: t.11,
    }
}

pub fn get_akita_social_app_list(dao: u64) -> AkitaSocialAppList {
    let bytes = app_global_bytes(dao, "sal");
    let t: (u64, u64, u64, u64) = arc4::decode_unchecked(bytes);
    AkitaSocialAppList {
        social: t.0,
        graph: t.1,
        impact: t.2,
        moderation: t.3,
    }
}

pub fn get_plugin_app_list(dao: u64) -> PluginAppList {
    let bytes = app_global_bytes(dao, "pal");
    let t: (u64, u64, u64) = arc4::decode_unchecked(bytes);
    PluginAppList {
        optin: t.0,
        revenueManager: t.1,
        update: t.2,
    }
}

pub fn get_other_app_list(dao: u64) -> OtherAppList {
    let bytes = app_global_bytes(dao, "oal");
    let t: (u64, u64, u64, u64, u64, u64, u64) = arc4::decode_unchecked(bytes);
    OtherAppList {
        vrfBeacon: t.0,
        nfdRegistry: t.1,
        assetInbox: t.2,
        escrow: t.3,
        poll: t.4,
        akitaNfd: t.5,
        daoProposalValidator: t.6,
    }
}

pub fn get_staking_fees(dao: u64) -> (u64, u64, u64) {
    let bytes = app_global_bytes(dao, "staking_fees");
    arc4::decode_unchecked::<(u64, u64, u64)>(bytes)
}

pub fn get_wallet_fees(dao: u64) -> (u64, u64) {
    let bytes = app_global_bytes(dao, "wallet_fees");
    arc4::decode_unchecked::<(u64, u64)>(bytes)
}

pub fn get_funder(app_id: u64) -> FunderInfo {
    let bytes = app_global_bytes(app_id, "funder");
    arc4::decode::<FunderInfo>(bytes)
}

// ============================================================================
// Address / app helpers
// ============================================================================

pub fn app_address_of(app_id: u64) -> Address {
    let bytes = intrinsics::sha512_256(
        Bytes::from_str("appID").concat(Bytes::from_u64(app_id)),
    );
    Address::from_bytes_unchecked(bytes)
}

pub fn auth_addr_of(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_of(wallet_factory)
}

pub fn is_opted_in(account: Address, asset: u64) -> bool {
    intrinsics::asset_holding_balance(account, AssetId(asset)).1
}

pub fn split_opt_in_count(_dao: u64, escrow: Address, asset: u64) -> u64 {
    if is_opted_in(escrow, asset) { 0 } else { 1 }
}

pub fn account_balance_checked(account: Address) -> u64 {
    // Matches `Account.balance` (account_balance opcode traps if unfunded).
    account.balance()
}

pub fn account_min_balance(account: Address) -> u64 {
    account.min_balance()
}

// ============================================================================
// Payment / asset-transfer validation and sponsored storage
// ============================================================================

pub fn assert_plain_payment(payment: PaymentTxn) {
    logged_assert!(
        payment.close_remainder_to() == Address::zero(),
        "errNcls"
    );
    logged_assert!(
        payment.rekey_to() == Address::zero(),
        "errNrky"
    );
}

pub fn assert_safe_asset_transfer(asset_xfer: AssetTransferTxn, sender: Address) {
    logged_assert!(asset_xfer.sender() == sender, "errIpms");
    logged_assert!(
        asset_xfer.asset_sender() == Address::zero(),
        "errNclw"
    );
    logged_assert!(
        asset_xfer.asset_close_to() == Address::zero(),
        "errNcls"
    );
    logged_assert!(asset_xfer.rekey_to() == Address::zero(), "errNrky");
}

pub fn can_receive_algo(receiver: Address, amount: u64) -> bool {
    let (_bal, funded) = intrinsics::acct_params_balance(receiver);
    funded || amount >= global::min_balance()
}

pub fn payer_record_key(record: Bytes) -> Bytes {
    Bytes::from_slice(PayerBoxPrefix).concat(intrinsics::sha256(record))
}

pub fn sponsor_cost(payer: Address, owner: Address) -> u64 {
    if payer == owner { 0 } else { PAYER_RECORD_MBR }
}

pub fn record_payer(record: Bytes, payer: Address, owner: Address) {
    if payer != owner {
        let key = payer_record_key(record);
        intrinsics::box_put(key, payer.as_bytes());
    }
}

pub fn payer_of(record: Bytes, owner: Address) -> Address {
    let key = payer_record_key(record);
    let (payer, sponsored) = intrinsics::box_get(key);
    if sponsored {
        Address::from_bytes_unchecked(payer)
    } else {
        owner
    }
}

pub fn release_deposit(record: Bytes, owner: Address, amount: u64) -> (Address, u64) {
    let key = payer_record_key(record);
    let (payer, sponsored) = intrinsics::box_get(key);
    if !sponsored {
        return (owner, amount);
    }
    intrinsics::box_del(key);
    let payer_addr = Address::from_bytes_unchecked(payer);
    let total = amount + PAYER_RECORD_MBR;
    (
        if can_receive_algo(payer_addr, total) {
            payer_addr
        } else {
            owner
        },
        total,
    )
}

// ============================================================================
// Math
// ============================================================================

pub fn wide_div(hi: u64, lo: u64, denom: u64) -> u64 {
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, denom);
    assert(q_hi == 0);
    q_lo
}

pub fn calc_percent(a: u64, p: u64) -> u64 {
    assert(p <= DIVISOR);
    let (hi, lo) = ops::mulw(a, p);
    wide_div(hi, lo, DIVISOR)
}

pub fn impact_range(impact: u64, min: u64, max: u64) -> u64 {
    let min_impact = if impact > 1 { impact - 1 } else { 1 };
    let (hi, lo) = ops::mulw(max - min, min_impact);
    max - wide_div(hi, lo, IMPACT_DIVISOR)
}

pub fn rewards_mbr(winning_tickets: u64) -> u64 {
    MIN_POOL_REWARDS_MBR
        + (BOX_COST_PER_BYTE * POOL_REWARD_WINNING_TICKET_BYTES * winning_tickets)
}

// ============================================================================
// Principal resolution (utils/principal.ts + utils/functions.ts wrappers)
// ============================================================================

fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        auth_addr_of(wallet_address) == Address::zero()
    } else {
        auth_addr_of(controlled) == wallet_address
    }
}

fn plain_principal(sender: Address) -> Principal {
    Principal {
        wallet: 0,
        principal: sender,
        origin: Address::zero(),
        spender: sender,
        referrer: Address::zero(),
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
            logged_err!("errHnwl");
        }
        return plain_principal(sender);
    }
    if caller_app == 0 {
        if strict {
            logged_err!("errHtop");
        }
        return plain_principal(sender);
    }
    let mut via_plugin = false;
    if caller_app != hint {
        let (spending, spending_exists) =
            intrinsics::app_global_get_ex_bytes(hint, Bytes::from_str("spending_address"));
        if !(spending_exists
            && spending.len() == 32
            && spending == sender.as_bytes()
            && sender != caller_addr)
        {
            if strict {
                logged_err!("errHnbd");
            }
            return plain_principal(sender);
        }
        via_plugin = true;
    }
    let (controlled_bytes, controlled_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_str("controlled_address"));
    if !(controlled_exists && controlled_bytes.len() == 32) {
        if strict {
            logged_err!("errIwlt");
        }
        return plain_principal(sender);
    }
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, sender);
    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_str("referrer"));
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
        viaPlugin: via_plugin,
    }
}

pub fn principal_of(dao: u64, hint: u64) -> Principal {
    resolve_principal_ctx(
        get_akita_app_list(dao).wallet,
        hint,
        tx::sender(),
        global::caller_application_id().0,
        global::caller_application_address(),
        true,
    )
}

pub fn quote_referrer_of(dao: u64, hint: u64) -> Address {
    let wallet_factory = get_akita_app_list(dao).wallet;
    if !is_genuine_wallet(hint, wallet_factory) {
        return Address::zero();
    }
    let (referrer_bytes, referrer_exists) =
        intrinsics::app_global_get_ex_bytes(hint, Bytes::from_str("referrer"));
    if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        Address::zero()
    }
}

pub fn owns_at_rest_of(dao: u64, wallet: u64, account: Address) -> bool {
    let wallet_factory = get_akita_app_list(dao).wallet;
    if !is_genuine_wallet(wallet, wallet_factory) {
        return false;
    }
    let wallet_address = app_address_of(wallet);
    if account == wallet_address {
        auth_addr_of(wallet_address) == Address::zero()
    } else {
        auth_addr_of(account) == wallet_address
    }
}

pub fn at_rest_principal_of(
    dao: u64,
    account: Address,
    wallet: u64,
    stored: Address,
) -> Address {
    if stored == account {
        return account;
    }
    if !owns_at_rest_of(dao, wallet, account) {
        return account;
    }
    let wallet_address = app_address_of(wallet);
    if stored == wallet_address {
        if auth_addr_of(wallet_address) == Address::zero() {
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

fn get_origin_account(wallet_id: AppId) -> Address {
    let (bytes, exists) =
        intrinsics::app_global_get_ex_bytes(wallet_id.0, Bytes::from_str("controlled_address"));
    logged_assert!(exists && bytes.len() == 32, "errIwlt");
    Address::from_bytes_unchecked(bytes)
}

fn get_referrer_account(wallet_id: AppId) -> Address {
    let (bytes, _exists) =
        intrinsics::app_global_get_ex_bytes(wallet_id.0, Bytes::from_str("referrer"));
    Address::from_bytes_unchecked(bytes)
}

fn legacy_origin_or(wallet_id: AppId, or: Address) -> Address {
    if wallet_id.0 == 0 {
        return or;
    }
    let origin = get_origin_account(wallet_id);
    if origin != AppId(wallet_id.0).address()
        && origin != tx::sender()
        && auth_addr_of(origin) != AppId(wallet_id.0).address()
    {
        return or;
    }
    origin
}

pub fn legacy_origin_or_txn_sender(wallet_id: AppId) -> Address {
    legacy_origin_or(wallet_id, tx::sender())
}

pub fn legacy_wallet_of(dao: u64, address: Address) -> AppId {
    let escrow_factory = get_other_app_list(dao).escrow;
    let wallet_factory = get_akita_app_list(dao).wallet;
    let data: Bytes = __puya_client_EscrowFactoryAbi::get(AppId(escrow_factory), address)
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

// ============================================================================
// Gate helpers
// ============================================================================

pub fn gate_check(
    gate_txn: AppCallTxn,
    dao: u64,
    caller: Address,
    id: u64,
) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(dao).gate)
        && gate_txn.on_completion() == puya_sdk::OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK()
        && gate_txn.app_args(1) == caller.as_bytes()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn gate_check_ctx(
    gate_txn: AppCallTxn,
    dao: u64,
    ctx: GateCtx,
    id: u64,
) -> bool {
    gate_txn.app_id() == AppId(get_akita_app_list(dao).gate)
        && gate_txn.on_completion() == puya_sdk::OnCompletion::NoOp as u64
        && gate_txn.num_app_args() == 4
        && gate_txn.app_args(0) == SEL_GATE_MUST_CHECK_FOR()
        && gate_txn.app_args(1) == ctx.arc4_encode()
        && gate_txn.app_args(2) == Bytes::from_u64(id)
}

pub fn get_gate_args(gate_txn: AppCallTxn) -> GateArgs {
    arc4::decode::<GateArgs>(gate_txn.app_args(3))
}

// ============================================================================
// Internal ABI call helpers
// ============================================================================

fn append_arg<T: Arc4Codec>(value: T) {
    itxn::field_application_args(value.arc4_encode());
}

fn start_app_call(app_id: AppId, selector_bytes: puya_sdk::Bytes) {
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app_id);
    itxn::field_application_args(selector_bytes);
    itxn::field_fee(0);
}

pub fn abi_call_pay_ret<A: AbiCallArgs, R: Arc4Codec>(
    app_id: AppId,
    selector_bytes: puya_sdk::Bytes,
    pay_receiver: Address,
    pay_amount: u64,
    args: A,
) -> R {
    AbiCall::new(app_id, selector_bytes)
        .txns((AbiPayment::new(pay_receiver, pay_amount),))
        .args(args)
        .submit_ret::<R>()
}

pub fn abi_call_pay_void<A: AbiCallArgs>(
    app_id: AppId,
    selector_bytes: puya_sdk::Bytes,
    pay_receiver: Address,
    pay_amount: u64,
    args: A,
) {
    AbiCall::new(app_id, selector_bytes)
        .txns((AbiPayment::new(pay_receiver, pay_amount),))
        .args(args)
        .submit();
}

pub fn abi_call_asset_transfer_void<A: AbiCallArgs>(
    app_id: AppId,
    selector_bytes: puya_sdk::Bytes,
    asset: AssetId,
    receiver: Address,
    amount: u64,
    args: A,
) {
    itxn::begin();
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(asset);
    itxn::field_asset_receiver(receiver);
    itxn::field_asset_amount(amount);
    itxn::field_fee(0);
    itxn::next();
    start_app_call(app_id, selector_bytes);
    args.append_arc4_args();
    itxn::submit();
}

pub fn abi_call_pay_asset_ret<A: AbiCallArgs, R: Arc4Codec>(
    app_id: AppId,
    selector_bytes: puya_sdk::Bytes,
    pay_receiver: Address,
    pay_amount: u64,
    asset: AssetId,
    asset_receiver: Address,
    asset_amount: u64,
    close_out: bool,
    args: A,
) -> R {
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(pay_receiver);
    itxn::field_amount(pay_amount);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(asset);
    itxn::field_asset_receiver(asset_receiver);
    itxn::field_asset_amount(asset_amount);
    if close_out {
        itxn::field_asset_close_to(asset_receiver);
    }
    itxn::field_fee(0);
    itxn::next();
    start_app_call(app_id, selector_bytes);
    args.append_arc4_args();
    itxn::submit();
    arc4::abi_return::<R>()
}

pub fn abi_call_pay_asset_void<A: AbiCallArgs>(
    app_id: AppId,
    selector_bytes: puya_sdk::Bytes,
    pay_receiver: Address,
    pay_amount: u64,
    asset: AssetId,
    asset_receiver: Address,
    asset_amount: u64,
    close_out: bool,
    args: A,
) {
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(pay_receiver);
    itxn::field_amount(pay_amount);
    itxn::field_fee(0);
    itxn::next();
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(asset);
    itxn::field_asset_receiver(asset_receiver);
    itxn::field_asset_amount(asset_amount);
    if close_out {
        itxn::field_asset_close_to(asset_receiver);
    }
    itxn::field_fee(0);
    itxn::next();
    start_app_call(app_id, selector_bytes);
    args.append_arc4_args();
    itxn::submit();
}

pub fn abi_call_asset_app_void<A: AbiCallArgs>(
    app_id: AppId,
    selector_bytes: puya_sdk::Bytes,
    asset: AssetId,
    receiver: Address,
    amount: u64,
    args: A,
) {
    abi_call_asset_transfer_void(app_id, selector_bytes, asset, receiver, amount, args);
}

// ============================================================================
// External protocol calls
// ============================================================================

pub fn get_user_impact(dao: u64, account: Address) -> u64 {
    let impact_app = get_akita_social_app_list(dao).impact;
    AbiCall::new(AppId(impact_app), SEL_SOCIAL_GET_USER_IMPACT())
        .args((account,))
        .submit_ret::<u64>()
}

pub fn cost_instant_disbursement(dao: u64, asset: u64, allocations_length: u64) -> u64 {
    let rewards_app = get_akita_app_list(dao).rewards;
    let mut cost = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations_length;
    if asset != 0 && !is_opted_in(AppId(rewards_app).address(), asset) {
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
    let rewards_app = get_akita_app_list(dao).rewards;
    let rewards_addr = AppId(rewards_app).address();
    let mbr = MIN_DISBURSEMENTS_MBR + USER_ALLOCATION_MBR * allocations.len();
    let mut cost = mbr;
    if asset == 0 {
        let id = abi_call_pay_ret::<(u64, u64, DynamicArray<UserAllocation>, Address), u64>(
            AppId(rewards_app),
            SEL_REWARDS_CREATE_INSTANT(),
            rewards_addr,
            mbr + sum,
            (time_to_unlock, expiration, allocations, reclaim_to),
        );
        (id, cost)
    } else {
        if !is_opted_in(rewards_addr, asset) {
            cost += global::asset_opt_in_min_balance();
            abi_call_pay_void(
                AppId(rewards_app),
                SEL_REWARDS_OPT_IN(),
                rewards_addr,
                global::asset_opt_in_min_balance(),
                (asset,),
            );
        }
        let id = abi_call_pay_asset_ret::<(u64, u64, DynamicArray<UserAllocation>, Address), u64>(
            AppId(rewards_app),
            SEL_REWARDS_CREATE_INSTANT_ASA(),
            rewards_addr,
            mbr,
            AssetId(asset),
            rewards_addr,
            sum,
            close_out,
            (time_to_unlock, expiration, allocations, reclaim_to),
        );
        (id, cost)
    }
}

fn referral_referrer(wallet_id: AppId) -> Address {
    if wallet_id.0 == 0 {
        Address::zero()
    } else {
        get_referrer_account(wallet_id)
    }
}

pub fn referral_fee_to(dao: u64, referrer: Address, asset: u64) -> u64 {
    if referrer == Address::zero() {
        return 0;
    }
    cost_instant_disbursement(dao, asset, 1)
}

fn send_referral_payment_to_inner(
    dao: u64,
    referrer: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> (u64, u64) {
    if amount > 0 && referrer != Address::zero() {
        let (_create_fee, referrer_percentage) = get_wallet_fees(dao);
        let mut referral_fee = calc_percent(amount, referrer_percentage);
        if referral_fee == 0 && amount > 0 {
            referral_fee = 1;
        }
        let mut allocations = DynamicArray::<UserAllocation>::new();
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
        (amount - referral_fee, referral_mbr)
    } else {
        (amount, 0)
    }
}

pub fn send_referral_payment_to(
    dao: u64,
    referrer: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> (u64, u64) {
    send_referral_payment_to_inner(dao, referrer, asset, amount, reclaim_to)
}

pub fn legacy_referral_fee_for(dao: u64, account: Address, asset: u64) -> u64 {
    let wallet = legacy_wallet_of(dao, account);
    let referrer = referral_referrer(wallet);
    if referrer == Address::zero() {
        return 0;
    }
    cost_instant_disbursement(dao, asset, 1)
}

pub fn legacy_referral_fee(dao: u64, asset: u64) -> u64 {
    legacy_referral_fee_for(dao, tx::sender(), asset)
}

pub fn legacy_send_referral_payment_for(
    dao: u64,
    account: Address,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> (u64, u64) {
    let wallet = legacy_wallet_of(dao, account);
    let referrer = referral_referrer(wallet);
    send_referral_payment_to_inner(dao, referrer, asset, amount, reclaim_to)
}

pub fn legacy_send_referral_payment(
    dao: u64,
    asset: u64,
    amount: u64,
    reclaim_to: Address,
) -> (u64, u64) {
    legacy_send_referral_payment_for(dao, tx::sender(), asset, amount, reclaim_to)
}

pub fn get_escrow_id(wallet_id: u64, name: String) -> u64 {
    let mut names = DynamicArray::<String>::new();
    names.push(name);
    let escrows: DynamicArray<EscrowInfo> =
        __puya_client_Arc58Abi::arc58_get_escrows(AppId(wallet_id), names)
            .submit_ret();
    let id = escrows.get(0).0;
    logged_assert!(id != 0, "errNesc");
    id
}

pub fn opt_akita_escrow_in_and_send(
    dao: u64,
    escrow_config: EscrowConfig,
    asset: u64,
    amount: u64,
) -> u64 {
    let wallet_id = get_akita_dao_wallet(dao);
    let revenue_manager = get_plugin_app_list(dao).revenueManager;
    let escrow_app_id = escrow_config.app;
    let id = get_escrow_id(wallet_id, escrow_config.name);
    logged_assert!(id == escrow_app_id, "errWesc");

    let escrow_addr = AppId(escrow_app_id).address();
    let optin_count = split_opt_in_count(dao, escrow_addr, asset);
    let mbr_amount = global::asset_opt_in_min_balance() * optin_count;

    // [wallet.arc58_rekeyToPlugin(...), revenueManager.optIn(...), wallet.arc58_verifyAuthAddress(), (axfer)]
    itxn::begin();
    start_app_call(AppId(wallet_id), SEL_ARC58_REKEY_TO_PLUGIN());
    append_arg(revenue_manager);
    append_arg(1u64);
    append_arg(escrow_config.name);
    let mut method_offsets = DynamicArray::<u64>::new();
    method_offsets.push(0);
    append_arg(method_offsets);
    let funds_request = DynamicArray::<(u64, u64)>::new();
    append_arg(funds_request);

    itxn::next();
    // payment argument for revenueManager.optIn
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(escrow_addr);
    itxn::field_amount(mbr_amount);
    itxn::field_fee(0);

    itxn::next();
    start_app_call(AppId(revenue_manager), SEL_REVENUE_MANAGER_OPT_IN());
    append_arg(wallet_id);
    append_arg(true);
    let mut assets = DynamicArray::<u64>::new();
    assets.push(asset);
    append_arg(assets);

    itxn::next();
    start_app_call(AppId(wallet_id), SEL_ARC58_VERIFY_AUTH());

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

// ============================================================================
// Program helpers (utils/programs.ts)
// ============================================================================

pub fn program_extra_pages(approval_size: u64, clear_size: u64, min_extra: u64) -> u64 {
    let pages =
        (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE;
    logged_assert!(pages <= MAX_PROGRAM_TOTAL_PAGES, "errPtlg");
    let extra = if pages > 0 { pages - 1 } else { 0 };
    if extra > min_extra { extra } else { min_extra }
}

pub fn program_pages_mbr(extra_pages: u64) -> u64 {
    MIN_PROGRAM_PAGES * (1 + extra_pages)
}

pub fn boxed_program_size(box_key: &[u8]) -> u64 {
    let (size, exists) = intrinsics::box_len(Bytes::from_slice(box_key));
    logged_assert!(exists, "errCnst");
    size
}

pub fn boxed_program_chunk(box_key: &[u8], index: u64) -> Bytes {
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
    intrinsics::box_extract(Bytes::from_slice(box_key), offset, len)
}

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

pub fn refund_released(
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

// ============================================================================
// PCG64 randomness (utils/types/lib_pcg/pcg32 + pcg64)
// ============================================================================

const PCG_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const PCG_FIRST_INCREMENT: u64 = 1_442_695_040_888_963_407;
const PCG_SECOND_INCREMENT: u64 = 1_442_695_040_888_963_409;

fn uint64_twos(value: u64) -> u64 {
    let (_, add_low) = ops::addw(!value, 1);
    add_low
}

fn mask_to_uint32(value: u64) -> u64 {
    value & (ops::shl(1, 32) - 1)
}

fn pcg32_step(state: u64, incr: u64) -> u64 {
    let (_, mul_low) = ops::mulw(state, PCG_MULTIPLIER);
    let (_, add_low) = ops::addw(mul_low, incr);
    add_low
}

fn pcg32_output(state: u64) -> u64 {
    let xorshifted = mask_to_uint32(ops::shr(ops::shr(state, 18) ^ state, 27));
    let rot = ops::shr(state, 59);
    ops::shr(xorshifted, rot)
        | mask_to_uint32(ops::shl(xorshifted, uint64_twos(rot) & 31))
}

fn pcg32_init(initial_state: u64, incr: u64) -> u64 {
    let state = pcg32_step(0, incr);
    let (_, add_low) = ops::addw(state, initial_state);
    pcg32_step(add_low, incr)
}

fn pcg64_unbounded_random(state: [u64; 2]) -> ([u64; 2], u64) {
    let new_state1 = pcg32_step(state[0], PCG_FIRST_INCREMENT);
    let new_state2 = pcg32_step(
        state[1],
        if new_state1 == 0 {
            ops::shl(PCG_SECOND_INCREMENT, 1)
        } else {
            PCG_SECOND_INCREMENT
        },
    );
    let output = ops::shl(pcg32_output(state[0]), 32) | pcg32_output(state[1]);
    ([new_state1, new_state2], output)
}

pub fn pcg64_init(seed: Bytes) -> [u64; 2] {
    logged_assert!(seed.len() == 16, "errIrsd");
    [
        pcg32_init(seed.extract_u64(0), PCG_FIRST_INCREMENT),
        pcg32_init(seed.extract_u64(8), PCG_SECOND_INCREMENT),
    ]
}

pub fn pcg64_random(
    mut state: [u64; 2],
    lower_bound: u64,
    upper_bound: u64,
    length: u64,
) -> ([u64; 2], DynamicArray<u64>) {
    let mut result = DynamicArray::<u64>::new();
    if lower_bound == 0 && upper_bound == 0 {
        let mut i = 0u64;
        while i < length {
            let (new_state, n) = pcg64_unbounded_random(state);
            state = new_state;
            result.push(n);
            i += 1;
        }
    } else {
        let absolute_bound: u64;
        if upper_bound != 0 {
            logged_assert!(upper_bound > 1, "errIrbd");
            logged_assert!(lower_bound < upper_bound - 1, "errIrbd");
            absolute_bound = upper_bound - lower_bound;
        } else {
            logged_assert!(lower_bound < u64::MAX, "errIrbd");
            absolute_bound = 0u64.wrapping_sub(lower_bound);
        }
        let threshold = uint64_twos(absolute_bound) % absolute_bound;
        let mut i = 0u64;
        while i < length {
            loop {
                let (new_state, candidate) = pcg64_unbounded_random(state);
                state = new_state;
                if candidate >= threshold {
                    result.push((candidate % absolute_bound) + lower_bound);
                    break;
                }
            }
            i += 1;
        }
    }
    (state, result)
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

// ============================================================================
// Shared factory contract traits (state getters + method defaults)
// ============================================================================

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

/// Shared factory helpers and ABI methods.
#[puya_sdk::contract]
pub trait FactoryBase: FactoryState {
    fn daoWalletAddress(&self) -> Address {
        AppId(get_akita_dao_wallet(self.akita_dao().value())).address()
    }

    fn childApprovalSize(&self) -> u64 {
        boxed_program_size(b"bc")
    }

    fn childApprovalChunk(&self, index: u64) -> Bytes {
        boxed_program_chunk(b"bc", index)
    }

    fn childExtraPages(&self, clearSize: u64) -> u64 {
        program_extra_pages(
            self.childApprovalSize(),
            clearSize,
            LEGACY_CHILD_EXTRA_PROGRAM_PAGES,
        )
    }

    fn childPagesMbr(&self, clearSize: u64) -> u64 {
        program_pages_mbr(self.childExtraPages(clearSize))
    }

    #[puya_sdk::method]
    fn initBoxedContract(&self, version: String, size: u64) {
        let dao_wallet_id =
            intrinsics::app_global_get_ex_u64(self.akita_dao().value(), Bytes::from_str("wallet")).0;
        if dao_wallet_id == 0 {
            logged_assert!(tx::sender() == global::creator_address(), "errNdao");
        } else {
            logged_assert!(
                tx::sender() == AppId(dao_wallet_id).address(),
                "errNdao"
            );
        }
        self.child_contract_version().set(version);
        if !self.boxed_contract().exists() {
            let _ = self.boxed_contract().create(size);
        } else {
            self.boxed_contract().resize(size);
        }
    }

    #[puya_sdk::method]
    fn loadBoxedContract(&self, offset: u64, data: Bytes) {
        let expected_previous_calls = offset / 2032;
        let txn = puya_sdk::gtxn::Transaction::from_group_index(
            tx::group_index() - expected_previous_calls - 1,
        );
        let valid = txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id() == global::current_application_id()
            && txn.num_app_args() == 3
            && txn.on_completion() == OnCompletion::NoOp as u64
            && txn.app_args(0) == SEL_INIT_BOXED_CONTRACT()
            && txn.sender() == tx::sender();
        logged_assert!(valid, "errIcor");
        logged_assert!(self.boxed_contract().exists(), "errCnst");
        self.boxed_contract().replace(offset, data);
    }

    #[puya_sdk::method]
    fn deleteBoxedContract(&self) {
        logged_assert!(tx::sender() == self.daoWalletAddress(), "errNdao");
        let _ = self.boxed_contract().delete();
    }

    #[puya_sdk::method]
    fn optIn(&self, payment: PaymentTxn, asset: u64) {
        let escrow = self.akita_dao_escrow().value();
        let escrow_addr = AppId(escrow.app).address();
        let count = split_opt_in_count(self.akita_dao().value(), escrow_addr, asset);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );
        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();
        if count > 0 && escrow.name.as_bytes().len() != 0 {
            opt_akita_escrow_in_and_send(
                self.akita_dao().value(),
                escrow,
                asset,
                0,
            );
        }
    }

    #[puya_sdk::method(readonly)]
    fn optInCost(&self, asset: u64) -> u64 {
        let escrow = self.akita_dao_escrow().value();
        let count = split_opt_in_count(
            self.akita_dao().value(),
            AppId(escrow.app).address(),
            asset,
        );
        global::asset_opt_in_min_balance() * (1 + count)
    }
}

/// Fee-generator base methods; default bodies reach the shared state trait getters.
#[puya_sdk::contract]
pub trait FeeGeneratorBase: FeeGeneratorState {
    #[puya_sdk::method]
    fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        let dao_wallet = get_akita_dao_wallet(self.akita_dao().value());
        puya_sdk::logged_assert!(
            tx::sender() == AppId(dao_wallet).address(),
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
        let dao_wallet = get_akita_dao_wallet(self.akita_dao().value());
        puya_sdk::logged_assert!(
            tx::sender() == AppId(dao_wallet).address(),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akita_dao().value());
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        let dao_wallet = get_akita_dao_wallet(self.akita_dao().value());
        puya_sdk::logged_assert!(
            tx::sender() == AppId(dao_wallet).address(),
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
pub trait AkitaStakingPoolCommonAbi {
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: puya_sdk::String, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaStakingPoolCommonAbiMarker;
impl AkitaStakingPoolCommonAbi for AkitaStakingPoolCommonAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait Arc58Abi {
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
pub trait BeaconAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: u64, arg1: puya_sdk::Bytes) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct BeaconAbiMarker;
impl BeaconAbi for BeaconAbiMarker {}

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
pub trait GateAbi {
    #[puya_sdk::method(name = "checkFor")]
    fn check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>) -> bool;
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
    #[puya_sdk::method(name = "verify")]
    fn verify(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct MetaAbiMarker;
impl MetaAbi for MetaAbiMarker {}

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
    #[puya_sdk::method(name = "createDisbursement")]
    fn create_disbursement(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: u64, arg3: u64, arg4: puya_sdk::String) -> u64;
    #[puya_sdk::method(name = "fundMbrCredits")]
    fn fund_mbr_credits(&self, arg0: u64, arg1: puya_sdk::gtxn::PaymentTxn);
    #[puya_sdk::method(name = "createUserAllocations")]
    fn create_user_allocations(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "createAsaUserAllocations")]
    fn create_asa_user_allocations(&self, arg0: puya_sdk::gtxn::AssetTransferTxn, arg1: u64, arg2: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
    #[puya_sdk::method(name = "closeDisbursement")]
    fn close_disbursement(&self, arg0: u64);
    #[puya_sdk::method(name = "editDisbursement")]
    fn edit_disbursement(&self, arg0: u64, arg1: puya_sdk::String, arg2: u64, arg3: u64, arg4: puya_sdk::String);
    #[puya_sdk::method(name = "finalizeDisbursement")]
    fn finalize_disbursement(&self, arg0: u64);
    #[puya_sdk::method(name = "reclaimRewards")]
    fn reclaim_rewards(&self, arg0: u64, arg1: puya_sdk::DynamicArray<(puya_sdk::Address, u64)>);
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
pub trait StakingAbi {
    #[puya_sdk::method(name = "getInfo")]
    fn get_info(&self, arg0: puya_sdk::Address, arg1: (u64, u8)) -> (u64, u64, u64, u64);
    #[puya_sdk::method(name = "getHeartbeatAverage")]
    fn get_heartbeat_average(&self, arg0: puya_sdk::Address, arg1: u64, arg2: bool) -> u64;
    #[puya_sdk::method(name = "commitAppSoftStake")]
    fn commit_app_soft_stake(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address, arg2: u64, arg3: u64, arg4: bool);
    #[puya_sdk::method(name = "checkpointAppSoftStake")]
    fn checkpoint_app_soft_stake(&self, arg0: u64, arg1: puya_sdk::Address, arg2: u64) -> (bool, u64);
    #[puya_sdk::method(name = "reclaimAppStake")]
    fn reclaim_app_stake(&self, arg0: puya_sdk::Address, arg1: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct StakingAbiMarker;
impl StakingAbi for StakingAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingPoolAbi {
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: puya_sdk::String, arg1: u8, arg2: puya_sdk::Address, arg3: (puya_sdk::Address, u64), arg4: puya_sdk::Address, arg5: (puya_sdk::Address, puya_sdk::String), arg6: u64, arg7: bool, arg8: u64, arg9: u64, arg10: u64, arg11: (puya_sdk::String, u64));
    #[puya_sdk::method(name = "init")]
    fn init(&self, arg0: u64);
    #[puya_sdk::method(name = "delete")]
    fn delete(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct StakingPoolAbiMarker;
impl StakingPoolAbi for StakingPoolAbiMarker {}

