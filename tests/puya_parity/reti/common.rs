//! Constants, ARC-4 types and helpers shared by the `StakingPool` and `ValidatorRegistry` ports
//! (`constants.algo.ts`, `validatorConfigs.algo.ts` and `StakedInfo` from `stakingPool.algo.ts`).

#![allow(dead_code)]

use avm_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, FixedArray, OnCompletion, TxnType, intrinsics, itxn,
    ops,
};

pub const MAX_STAKERS_PER_POOL: u64 = 200; // *64 (size of StakedInfo) = 12,800 bytes
pub const MIN_ALGO_STAKE_PER_POOL: u64 = 1_000_000; // 1 ALGO

/// 10.0%: SOFT cap, above which a validator is considered saturated.
pub const MAX_VALIDATOR_SOFT_PCT_OF_ONLINE_1DECIMAL: u64 = 100;
/// 15.0%: HARD cap, no new stake once reached.
pub const MAX_VALIDATOR_HARD_PCT_OF_ONLINE_1DECIMAL: u64 = 150;

pub const MIN_PCT_TO_VALIDATOR: u64 = 0;
pub const MAX_PCT_TO_VALIDATOR: u64 = 1_000_000; // 100% w/ four decimals

pub const ALGORAND_ACCOUNT_MIN_BALANCE: u64 = 100_000;
pub const APPLICATION_BASE_FEE: u64 = 100_000;
pub const ASSET_HOLDING_FEE: u64 = 100_000;
pub const SSC_VALUE_UINT: u64 = 28_500;
pub const SSC_VALUE_BYTES: u64 = 50_000;

pub const GATING_TYPE_NONE: u8 = 0;
pub const GATING_TYPE_ASSETS_CREATED_BY: u8 = 1;
pub const GATING_TYPE_ASSET_ID: u8 = 2;
pub const GATING_TYPE_CREATED_BY_NFD_ADDRESSES: u8 = 3;
pub const GATING_TYPE_SEGMENT_OF_NFD: u8 = 4;
/// Must always be the highest `GATING_TYPE_*` value.
pub const GATING_TYPE_CONST_MAX: u8 = 4;

pub const MAX_NODES: u64 = 8;
pub const MAX_POOLS_PER_NODE: u64 = 3;
pub const MAX_POOLS: u64 = MAX_NODES * MAX_POOLS_PER_NODE;
pub const MAX_POOLS_PER_STAKER: u64 = 6;

pub const MIN_EPOCH_LENGTH: u64 = 1;
pub const MAX_EPOCH_LENGTH: u64 = 1_000_000;

/// Blocks until algorand sees online balance changes in staking.
pub const ALGORAND_STAKING_BLOCK_DELAY: u64 = 320;
/// Approximate 'daily' rounds for APR bins (60*60*24/2.8).
pub const APPROX_AVG_ROUNDS_PER_DAY: u64 = 30_857;

/// `StakingPool` global state schema, needed by `ValidatorRegistry` to create pools.
/// TEALScript reads this from `StakingPool.schema`; keep in sync with the `StakingPool` struct.
pub const STAKING_POOL_GLOBAL_UINTS: u64 = 11;
pub const STAKING_POOL_GLOBAL_BYTES: u64 = 3;

/// The data stored per staker in each pool's `stakers` box.
#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StakedInfo {
    pub account: Address,
    pub balance: u64,
    pub total_rewarded: u64,
    pub reward_token_balance: u64,
    pub entry_round: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ValidatorPoolKey {
    pub id: u64,      // 0 is invalid
    pub pool_id: u64, // 0 is invalid, 1 is index 0
    pub pool_app_id: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ValidatorConfig {
    pub id: u64,
    pub owner: Address,
    pub manager: Address,
    pub nfd_for_info: u64,
    pub entry_gating_type: u8,
    pub entry_gating_address: Address,
    pub entry_gating_assets: FixedArray<u64, 4>,
    pub gating_asset_min_balance: u64,
    pub reward_token_id: u64,
    pub reward_per_payout: u64,
    pub epoch_round_length: u32,
    pub percent_to_validator: u32, // four decimals, ie: 50000 = 5%
    pub validator_commission_address: Address,
    pub min_entry_stake: u64,
    pub max_algo_per_pool: u64, // 0 means use the current protocol limits
    pub pools_per_node: u8,
    pub sunsetting_on: u64,
    pub sunsetting_to: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ValidatorCurState {
    pub num_pools: u16,
    pub total_stakers: u64,
    pub total_algo_staked: u64,
    pub reward_token_held_back: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PoolInfo {
    pub pool_app_id: u64,
    pub total_stakers: u16,
    pub total_algo_staked: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NodeConfig {
    pub pool_app_ids: FixedArray<u64, { MAX_POOLS_PER_NODE as usize }>,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NodePoolAssignmentConfig {
    pub nodes: FixedArray<NodeConfig, { MAX_NODES as usize }>,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PoolTokenPayoutRatio {
    pub pool_pct_of_whole: FixedArray<u64, { MAX_POOLS as usize }>,
    pub updated_for_payout: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ValidatorInfo {
    pub config: ValidatorConfig,
    pub state: ValidatorCurState,
    pub pools: FixedArray<PoolInfo, { MAX_POOLS as usize }>,
    pub token_payout_ratio: PoolTokenPayoutRatio,
    pub node_pool_assignments: NodePoolAssignmentConfig,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MbrAmounts {
    pub add_validator_mbr: u64,
    pub add_pool_mbr: u64,
    pub pool_init_mbr: u64,
    pub add_staker_mbr: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Constraints {
    pub epoch_payout_rounds_min: u64,
    pub epoch_payout_rounds_max: u64,
    pub min_pct_to_validator_w_four_decimals: u64,
    pub max_pct_to_validator_w_four_decimals: u64,
    pub min_entry_stake: u64,
    pub max_algo_per_pool: u64,
    pub max_algo_per_validator: u64,
    pub amt_considered_saturated: u64,
    pub max_nodes: u64,
    pub max_pools_per_node: u64,
    pub max_stakers_per_pool: u64,
}

pub const fn cost_for_box_storage(total_num_bytes: u64) -> u64 {
    2_500 + total_num_bytes * 400
}

/// MBR a pool needs for its account and its `stakers` box.
pub const POOL_INIT_MBR: u64 = ALGORAND_ACCOUNT_MIN_BALANCE
    + cost_for_box_storage(7 /* 'stakers' */ + StakedInfo::ENCODED_SIZE * MAX_STAKERS_PER_POOL);

/// TEALScript's `increaseOpcodeBudget()`: one op-up inner app call with zero fee.
pub fn increase_opcode_budget() {
    let program = Bytes::from_slice(&[0x0a, 0x81, 0x01]);
    itxn::begin();
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_approval_program(program);
    itxn::field_clear_state_program(program);
    itxn::field_on_completion(OnCompletion::DeleteApplication);
    itxn::field_fee(0);
    itxn::submit();
}

#[inline(always)]
pub fn ensure_opcode_budget(minimum: u64) {
    if avm_sdk::global::opcode_budget() < minimum {
        increase_opcode_budget();
    }
}

/// `a * b / c` with a 128-bit intermediate, trapping if the result exceeds 64 bits.
pub fn wide_ratio(a: u64, b: u64, c: u64) -> u64 {
    let (hi, lo) = ops::mulw(a, b);
    let (q_hi, q_lo, _, _) = ops::divmodw(hi, lo, 0, c);
    avm_sdk::assert(q_hi == 0);
    q_lo
}

/// `a * b * c / (d * e)` with 128-bit intermediates, trapping on any overflow.
pub fn wide_ratio_3_2(a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
    let (ab_hi, ab_lo) = ops::mulw(a, b);
    let (carry, lo) = ops::mulw(ab_lo, c);
    let (d_hi, d_lo) = ops::mulw(d, e);
    let (q_hi, q_lo, _, _) = ops::divmodw(ab_hi * c + carry, lo, d_hi, d_lo);
    avm_sdk::assert(q_hi == 0);
    q_lo
}

/// Saturation threshold of a validator, given all currently online stake.
pub fn algo_saturation_level() -> u64 {
    wide_ratio(
        avm_sdk::crypto::online_stake(),
        MAX_VALIDATOR_SOFT_PCT_OF_ONLINE_1DECIMAL,
        1000,
    )
}

/// `account`'s balance of `asset`, or 0 if it isn't opted in.
#[inline(always)]
pub fn asset_balance_or_zero(account: Address, asset: u64) -> u64 {
    AssetId(asset).balance_maybe(account).0
}

#[inline(always)]
pub fn app_global_u64(app_id: u64, key: &[u8]) -> u64 {
    let (value, exists) = intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(key));
    avm_sdk::assert(exists);
    value
}

#[inline(always)]
pub fn app_global_bytes(app_id: u64, key: &[u8]) -> Bytes {
    let (value, exists) = intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(key));
    avm_sdk::assert(exists);
    value
}

/// Starts an inner app call; the caller appends arguments with [`arg`] and submits.
#[inline(always)]
pub fn begin_app_call(app_id: u64, first_arg: &[u8]) {
    itxn::begin();
    app_call_fields(app_id, first_arg);
}

#[inline(always)]
pub fn app_call_fields(app_id: u64, first_arg: &[u8]) {
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(app_id));
    itxn::field_application_args(Bytes::from_slice(first_arg));
    itxn::field_fee(0);
}

#[inline(always)]
pub fn arg<T: Arc4Codec>(value: T) {
    itxn::field_application_args(value.arc4_encode());
}
