//! Port of reti's `ValidatorRegistry` (`tests/references/reti/contracts/contracts/validatorRegistry.algo.ts`).
//!
//! The 'master contract' of the reti pooling protocol: tracks all validators, their pools and
//! nodes, and creates new `StakingPool` instances.

#![no_std]

use puya_sdk::arc4::{self, AbiCall};
use puya_sdk::gtxn::{PaymentTransaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Array, AssetId, BoxMap, BoxRef, Bytes, FixedArray, GlobalState, OnCompletion,
    RuntimeKey, StateBox, String, TxnType, assert, global, itxn, selector, template_var, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn POOL_CREATE_APPLICATION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::create_application)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_ADD_STAKE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::add_stake)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_PAY_TOKEN_REWARD() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::pay_token_reward)
}
#[inline(always)]
#[allow(non_snake_case)]
fn POOL_GO_OFFLINE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PoolAbiMarker as PoolAbi>::go_offline)
}
#[inline(always)]
#[allow(non_snake_case)]
fn NFD_IS_VALID_APP_ID() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<IsValidNfdNfdIsValidAbiMarker as IsValidNfdNfdIsValidAbi>::is_valid_nfd_app_id)
}

/// The `StakingPool` port's clear program (`#pragma version 11; pushint 1; return`).
/// TEALScript compiles this in through `StakingPool.clearProgram()`. Kept as a manual
/// 4-byte constant (not `compile_contract!`) because the reti parity baseline is an
/// external TEALScript artifact and this program must stay byte-identical to it.
const STAKING_POOL_CLEAR_PROGRAM: &[u8] = &[0x0b, 0x81, 0x01, 0x43];

const MAX_PROGRAM_PAGE_SIZE: u64 = 4096;

const MBR_AMOUNTS: MbrAmounts = MbrAmounts {
    add_validator_mbr: cost_for_box_storage(1 /* 'v' */ + 8 + ValidatorInfo::ENCODED_SIZE),
    // app creation with max extra pages, so callers don't need to reference the program box
    add_pool_mbr: ALGORAND_ACCOUNT_MIN_BALANCE
        + APPLICATION_BASE_FEE
        + 3 * APPLICATION_BASE_FEE
        + STAKING_POOL_GLOBAL_UINTS * SSC_VALUE_UINT
        + STAKING_POOL_GLOBAL_BYTES * SSC_VALUE_BYTES,
    pool_init_mbr: POOL_INIT_MBR,
    add_staker_mbr: cost_for_box_storage(
        3 /* 'sps' */ + 32 + ValidatorPoolKey::ENCODED_SIZE * MAX_POOLS_PER_STAKER,
    ),
};

#[puya_sdk::event(name = "retiOP_addedValidator")]
#[derive(Copy, Clone)]
pub struct AddedValidator {
    pub id: u64,
    pub owner: Address,
    pub manager: Address,
}

#[puya_sdk::event(name = "retiOP_validatorAddedPool")]
#[derive(Copy, Clone)]
pub struct ValidatorAddedPool {
    pub id: u64,
    pub num: u16,
    pub pool_app_id: u64,
}

#[puya_sdk::event(name = "retiOP_stakeAdded")]
#[derive(Copy, Clone)]
pub struct StakeAdded {
    pub id: u64,
    pub pool_num: u16,
    pub pool_app_id: u64,
    pub staker: Address,
    pub amount_staked: u64,
}

#[puya_sdk::event(name = "retiOP_epochRewardUpdate")]
#[derive(Copy, Clone)]
pub struct EpochRewardUpdate {
    pub id: u64,
    pub pool_num: u16,
    pub pool_app_id: u64,
    pub validator_commission: u64,
    pub saturated_burn_to_fee_sink: u64,
    pub algo_added: u64,
    pub reward_token_held_back: u64,
}

#[puya_sdk::event(name = "retiOP_stakeRemoved")]
#[derive(Copy, Clone)]
pub struct StakeRemoved {
    pub id: u64,
    pub pool_num: u16,
    pub pool_app_id: u64,
    pub staker: Address,
    pub amount_unstaked: u64,
    pub reward_tokens_received: u64,
    pub reward_token_asset_id: u64,
}

type StakerPools = FixedArray<ValidatorPoolKey, { MAX_POOLS_PER_STAKER as usize }>;

#[puya_sdk::contract]
pub struct ValidatorRegistry {
    #[state(key = "poolTemplateApprovalBytes")]
    staking_pool_approval_program: BoxRef,
    /// ARC-4 encoded, as TEALScript stores booleans.
    #[state(key = "init")]
    staking_pool_initialized: GlobalState<arc4::Bool>,
    #[state(key = "numV")]
    num_validators: GlobalState<u64>,
    /// Protocol-wide number of stakers.
    #[state(key = "numStakers")]
    num_stakers: GlobalState<u64>,
    /// Protocol-wide amount of stake.
    #[state(key = "staked")]
    total_algo_staked: GlobalState<u64>,
    /// Validators by sequential (1-based) id.
    #[state(key_prefix = "v")]
    validator_list: BoxMap<u64, ValidatorInfo>,
    /// The pools (of any validators) each staker is in.
    #[state(key_prefix = "sps")]
    staker_pool_set: BoxMap<Address, FixedArray<ValidatorPoolKey, 6>>,
}

#[puya_sdk::contract]
impl ValidatorRegistry {
    #[puya_sdk::method(name = "createApplication", create)]
    pub fn create_application(&self) {
        self.staking_pool_initialized.set(arc4::Bool::new(false));
        self.num_validators.set(0);
        self.num_stakers.set(0);
        self.total_algo_staked.set(0);
    }

    #[puya_sdk::method(name = "initStakingContract")]
    pub fn init_staking_contract(&self, approval_program_size: u64) {
        let _ = self
            .staking_pool_approval_program
            .create(approval_program_size);
    }

    #[puya_sdk::method(name = "loadStakingContractData")]
    pub fn load_staking_contract_data(&self, offset: u64, data: Bytes) {
        assert(!self.staking_pool_initialized.get().to_bool());
        self.staking_pool_approval_program.replace(offset, data);
    }

    #[puya_sdk::method(name = "finalizeStakingContract")]
    pub fn finalize_staking_contract(&self) {
        self.staking_pool_initialized.set(arc4::Bool::new(true));
    }

    /// Dummy no-op call that can be used to pool-up resource references and opcode cost.
    #[puya_sdk::method]
    pub fn gas(&self) {}

    /// Returns the MBR amounts needed for various actions.
    #[puya_sdk::method(name = "getMbrAmounts", readonly)]
    pub fn get_mbr_amounts(&self) -> MbrAmounts {
        MBR_AMOUNTS
    }

    /// Returns the protocol constraints, so that UIs can limit validator configuration parameters.
    #[puya_sdk::method(name = "getProtocolConstraints", readonly)]
    pub fn get_protocol_constraints(&self) -> Constraints {
        Constraints {
            epoch_payout_rounds_min: MIN_EPOCH_LENGTH,
            epoch_payout_rounds_max: MAX_EPOCH_LENGTH,
            min_pct_to_validator_w_four_decimals: MIN_PCT_TO_VALIDATOR,
            max_pct_to_validator_w_four_decimals: MAX_PCT_TO_VALIDATOR,
            min_entry_stake: MIN_ALGO_STAKE_PER_POOL,
            max_algo_per_pool: max_algo_allowed_per_pool(),
            max_algo_per_validator: max_allowed_stake(),
            amt_considered_saturated: algo_saturation_level(),
            max_nodes: MAX_NODES,
            max_pools_per_node: MAX_POOLS_PER_NODE,
            max_stakers_per_pool: MAX_STAKERS_PER_POOL,
        }
    }

    #[puya_sdk::method(name = "getNumValidators", readonly)]
    pub fn get_num_validators(&self) -> u64 {
        self.num_validators.get()
    }

    #[puya_sdk::method(name = "getValidatorConfig", readonly)]
    pub fn get_validator_config(&self, validator_id: u64) -> ValidatorConfig {
        self.validator(validator_id).field_config().get()
    }

    #[puya_sdk::method(name = "getValidatorState", readonly)]
    pub fn get_validator_state(&self, validator_id: u64) -> ValidatorCurState {
        self.validator(validator_id).field_state().get()
    }

    #[puya_sdk::method(name = "getValidatorOwnerAndManager", readonly)]
    pub fn get_validator_owner_and_manager(&self, validator_id: u64) -> (Address, Address) {
        let config = self.validator(validator_id).field_config();
        (config.field_owner().get(), config.field_manager().get())
    }

    /// Returns all pools of this validator. Not callable from other contracts because of the >1K
    /// return, but can be called w/ simulate which bumps log limits.
    #[puya_sdk::method(name = "getPools", readonly)]
    pub fn get_pools(&self, validator_id: u64) -> Array<PoolInfo> {
        let mut ret_data = Array::new();
        let pools = self.validator(validator_id).field_pools().get();
        let mut i = 0;
        while i < MAX_POOLS {
            let pool = pools.get(i);
            if pool.pool_app_id == 0 {
                // reached end of list - pools can't be removed
                break;
            }
            ret_data.push(pool);
            i += 1;
        }
        ret_data
    }

    #[puya_sdk::method(name = "getPoolAppId", readonly)]
    pub fn get_pool_app_id(&self, validator_id: u64, pool_id: u64) -> u64 {
        // pool id must be between 1 and number of pools for this validator
        assert(pool_id != 0 && pool_id <= MAX_POOLS);
        self.pool_app_id(validator_id, pool_id - 1)
    }

    #[puya_sdk::method(name = "getPoolInfo", readonly)]
    pub fn get_pool_info(&self, pool_key: ValidatorPoolKey) -> PoolInfo {
        self.validator(pool_key.id)
            .field_pools()
            .get_item(pool_key.pool_id - 1)
    }

    /// Returns the maximum stake per pool for a given validator: its configured (or the protocol)
    /// maximum, but never above the validator's hard cap divided between its pools.
    #[puya_sdk::method(name = "getCurMaxStakePerPool", readonly)]
    pub fn get_cur_max_stake_per_pool(&self, validator_id: u64) -> u64 {
        let validator = self.validator(validator_id);
        let num_pools = validator.field_state().field_num_pools().get() as u64;
        let hard_max_divided_between_pools = max_allowed_stake() / num_pools;
        let mut max_per_pool = validator.field_config().field_max_algo_per_pool().get();
        if max_per_pool == 0 {
            max_per_pool = max_algo_allowed_per_pool();
        }
        if hard_max_divided_between_pools < max_per_pool {
            max_per_pool = hard_max_divided_between_pools;
        }
        max_per_pool
    }

    /// Lets callers determine whether the 'AddStaker' MBR should be included w/ staking amount.
    #[puya_sdk::method(name = "doesStakerNeedToPayMBR", readonly)]
    pub fn does_staker_need_to_pay_mbr(&self, staker: Address) -> bool {
        !self.staker_pool_set.exists(staker)
    }

    #[puya_sdk::method(name = "getStakedPoolsForAccount", readonly)]
    pub fn get_staked_pools_for_account(&self, staker: Address) -> Array<ValidatorPoolKey> {
        let mut ret_data = Array::new();
        if !self.staker_pool_set.exists(staker) {
            return ret_data;
        }
        let pool_set = self.staker_pool_set.get(staker);
        let mut i = 0;
        while i < MAX_POOLS_PER_STAKER {
            let pool_key = pool_set.get(i);
            if pool_key.id != 0 {
                ret_data.push(pool_key);
            }
            i += 1;
        }
        ret_data
    }

    /// Returns each pool's share of the validator's stake, as last snapshotted for token payouts.
    #[puya_sdk::method(name = "getTokenPayoutRatio", readonly)]
    pub fn get_token_payout_ratio(&self, validator_id: u64) -> PoolTokenPayoutRatio {
        self.validator(validator_id)
            .field_token_payout_ratio()
            .get()
    }

    #[puya_sdk::method(name = "getNodePoolAssignments", readonly)]
    pub fn get_node_pool_assignments(&self, validator_id: u64) -> NodePoolAssignmentConfig {
        // the specified validator id doesn't exist
        assert(self.validator(validator_id).exists());
        self.validator(validator_id)
            .field_node_pool_assignments()
            .get()
    }

    #[puya_sdk::method(name = "getNFDRegistryID", readonly)]
    pub fn get_nfd_registry_id(&self) -> u64 {
        nfd_registry_app_id()
    }

    /// Adds a new validator, returning its id.
    /// Requires at least 10 ALGO as the transaction 'fee' to help dissuade spammed validator adds.
    #[puya_sdk::method(name = "addValidator", events = ["AddedValidator"])]
    pub fn add_validator(
        &self,
        mbr_payment: PaymentTransaction,
        _nfd_name: String,
        config: ValidatorConfig,
    ) -> u64 {
        validate_config(&config);

        assert(mbr_payment.receiver() == global::current_application_address());
        assert(mbr_payment.amount() == MBR_AMOUNTS.add_validator_mbr);
        // fee must be 10 ALGO or more to prevent spamming of validators
        assert(mbr_payment.fee() > 10 * 1_000_000);

        let validator_id = self.num_validators.get() + 1;
        self.num_validators.set(validator_id);

        let validator = self.validator(validator_id);
        let _ = validator.create();
        validator.field_config().set(config);
        validator.field_config().field_id().set(validator_id);
        // all other values being 0 is correct

        if config.nfd_for_info != 0 {
            // provided NFD must be valid
            assert(is_nfd_app_id_valid(config.nfd_for_info));
            // If specifying NFD, account adding validator must be owner
            assert(tx::sender().as_bytes() == nfd_owner(config.nfd_for_info));
        }
        if config.entry_gating_type == GATING_TYPE_CREATED_BY_NFD_ADDRESSES
            || config.entry_gating_type == GATING_TYPE_SEGMENT_OF_NFD
        {
            // provided NFD App id for gating must be valid NFD
            assert(is_nfd_app_id_valid(config.entry_gating_assets.get(0)));
        }
        arc4::emit(AddedValidator {
            id: validator_id,
            owner: config.owner,
            manager: config.manager,
        });
        validator_id
    }

    /// [ ONLY OWNER CAN CHANGE ]
    #[puya_sdk::method(name = "changeValidatorManager")]
    pub fn change_validator_manager(&self, validator_id: u64, manager: Address) {
        self.caller_must_be_owner(validator_id);
        // needs to at least be valid address
        assert(manager != Address::zero());
        self.validator(validator_id)
            .field_config()
            .field_manager()
            .set(manager);
    }

    /// [ ONLY OWNER CAN CHANGE ]
    #[puya_sdk::method(name = "changeValidatorSunsetInfo")]
    pub fn change_validator_sunset_info(
        &self,
        validator_id: u64,
        sunsetting_on: u64,
        sunsetting_to: u64,
    ) {
        self.caller_must_be_owner(validator_id);
        let config = self.validator(validator_id).field_config();
        config.field_sunsetting_on().set(sunsetting_on);
        config.field_sunsetting_to().set(sunsetting_to);
    }

    /// [ ONLY OWNER CAN CHANGE ]
    #[puya_sdk::method(name = "changeValidatorNFD")]
    pub fn change_validator_nfd(&self, validator_id: u64, nfd_app_id: u64, _nfd_name: String) {
        self.caller_must_be_owner(validator_id);
        // provided NFD must be valid
        assert(is_nfd_app_id_valid(nfd_app_id));
        // If specifying NFD, account adding validator must be owner
        assert(tx::sender().as_bytes() == nfd_owner(nfd_app_id));
        self.validator(validator_id)
            .field_config()
            .field_nfd_for_info()
            .set(nfd_app_id);
    }

    /// [ ONLY OWNER CAN CHANGE ]
    #[puya_sdk::method(name = "changeValidatorCommissionAddress")]
    pub fn change_validator_commission_address(
        &self,
        validator_id: u64,
        commission_address: Address,
    ) {
        self.caller_must_be_owner(validator_id);
        assert(commission_address != Address::zero());
        self.validator(validator_id)
            .field_config()
            .field_validator_commission_address()
            .set(commission_address);
    }

    /// Changes the additional rewards (gating entry, additional token rewards) information.
    /// [ ONLY OWNER CAN CHANGE ]
    #[puya_sdk::method(name = "changeValidatorRewardInfo")]
    pub fn change_validator_reward_info(
        &self,
        validator_id: u64,
        entry_gating_type: u8,
        entry_gating_address: Address,
        entry_gating_assets: FixedArray<u64, 4>,
        gating_asset_min_balance: u64,
        reward_per_payout: u64,
    ) {
        self.caller_must_be_owner(validator_id);

        // invalid Entry gating type. NOTE: the original also uses `<` here, not `<=`, so
        // GATING_TYPE_SEGMENT_OF_NFD can only be set through addValidator.
        assert(entry_gating_type < GATING_TYPE_CONST_MAX);
        if entry_gating_type == GATING_TYPE_ASSETS_CREATED_BY {
            assert(entry_gating_address != Address::zero());
        }
        if entry_gating_type == GATING_TYPE_CREATED_BY_NFD_ADDRESSES
            || entry_gating_type == GATING_TYPE_SEGMENT_OF_NFD
        {
            // provided NFD App id for gating must be valid NFD
            assert(is_nfd_app_id_valid(entry_gating_assets.get(0)));
        }
        let config = self.validator(validator_id).field_config();
        config.field_entry_gating_type().set(entry_gating_type);
        config
            .field_entry_gating_address()
            .set(entry_gating_address);
        config.field_entry_gating_assets().set(entry_gating_assets);
        config
            .field_gating_asset_min_balance()
            .set(gating_asset_min_balance);
        config.field_reward_per_payout().set(reward_per_payout);
    }

    /// Creates a new pool for a validator, assigned to the given node, returning its key.
    /// The caller must pay the validator's MBR increase, and separately fund the pool itself.
    /// [ ONLY OWNER OR MANAGER CAN CALL ]
    #[puya_sdk::method(name = "addPool", events = ["ValidatorAddedPool"])]
    pub fn add_pool(
        &self,
        mbr_payment: PaymentTransaction,
        validator_id: u64,
        node_num: u64,
    ) -> ValidatorPoolKey {
        self.caller_must_be_owner_or_manager(validator_id);

        // must match MBR exactly
        assert(mbr_payment.receiver() == global::current_application_address());
        assert(mbr_payment.amount() == MBR_AMOUNTS.add_pool_mbr);

        let validator = self.validator(validator_id);
        // specified validator id isn't valid
        assert(validator.exists());

        let num_pools = validator.field_state().field_num_pools().get() as u64;
        // already at max pool size
        assert(num_pools < MAX_POOLS);
        let num_pools = num_pools + 1;

        // Create the actual staker pool contract instance
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::NoOp);
        // The original always loads a full first page. This port's StakingPool fits in less than
        // a page, so the program is split according to its actual size.
        let program = self.staking_pool_approval_program;
        let program_size = program.length();
        if program_size <= MAX_PROGRAM_PAGE_SIZE {
            itxn::field_approval_program_pages(program.extract(0, program_size));
        } else {
            itxn::field_approval_program_pages(program.extract(0, MAX_PROGRAM_PAGE_SIZE));
            itxn::field_approval_program_pages(
                program.extract(MAX_PROGRAM_PAGE_SIZE, program_size - MAX_PROGRAM_PAGE_SIZE),
            );
        }
        itxn::field_clear_state_program(Bytes::from_slice(STAKING_POOL_CLEAR_PROGRAM));
        itxn::field_global_num_uint(STAKING_POOL_GLOBAL_UINTS);
        itxn::field_global_num_byte_slice(STAKING_POOL_GLOBAL_BYTES);
        itxn::field_extra_program_pages(3);
        itxn::field_application_args(POOL_CREATE_APPLICATION());
        arg(global::current_application_id().0);
        arg(validator_id);
        arg(num_pools);
        arg(validator.field_config().field_min_entry_stake().get());
        itxn::field_fee(0);
        itxn::submit();
        let pool_app_id = itxn::created_application_id().0;

        validator
            .field_state()
            .field_num_pools()
            .set(num_pools as u16);
        // the other PoolInfo values being 0 is correct
        validator
            .field_pools()
            .at(num_pools - 1)
            .field_pool_app_id()
            .set(pool_app_id);
        self.add_pool_to_node(validator_id, pool_app_id, node_num);

        arc4::emit(ValidatorAddedPool {
            id: validator_id,
            num: num_pools as u16,
            pool_app_id,
        });
        ValidatorPoolKey {
            id: validator_id,
            pool_id: num_pools,
            pool_app_id,
        }
    }

    /// Adds stake to a validator, returning the key of the pool it was added to.
    /// `value_to_verify` is the asset or nfd id to check if the validator has gating to enter.
    #[puya_sdk::method(name = "addStake", events = ["StakeAdded"])]
    pub fn add_stake(
        &self,
        staked_amount_payment: PaymentTransaction,
        validator_id: u64,
        value_to_verify: u64,
    ) -> ValidatorPoolKey {
        let validator = self.validator(validator_id);
        // specified validator id isn't valid
        assert(validator.exists());

        let sunsetting_on = validator.field_config().field_sunsetting_on().get();
        if sunsetting_on > 0 {
            // can't stake with a validator that is past its sunsetting time
            assert(sunsetting_on > global::latest_timestamp());
        }

        let staker = tx::sender();
        assert(staked_amount_payment.sender() == staker);
        assert(staked_amount_payment.receiver() == global::current_application_address());

        self.does_staker_meet_gating(validator_id, value_to_verify);

        // If this is the staker's first time staking, the MBR of their 'staker_pool_set' box is
        // deducted from their payment and stays behind in this contract.
        let mut real_amount = staked_amount_payment.amount();
        if self.does_staker_need_to_pay_mbr(staker) {
            real_amount -= MBR_AMOUNTS.add_staker_mbr;
            let _ = self.staker_pool_set.box_at(staker).create();
        }
        // total staked for all of a validators pools may not exceed hard cap
        assert(
            validator.field_state().field_total_algo_staked().get() + real_amount
                < max_allowed_stake(),
        );

        let (pool_key, is_new_staker_to_validator, is_new_staker_to_protocol) =
            self.find_pool_for_staker(validator_id, staker, real_amount);
        // No pool available with free stake.  Validator needs to add another pool
        assert(pool_key.pool_id != 0);

        self.update_staker_pool_set(staker, pool_key);
        self.call_pool_add_stake(
            staker,
            pool_key,
            real_amount,
            is_new_staker_to_validator,
            is_new_staker_to_protocol,
        );
        arc4::emit(StakeAdded {
            id: validator_id,
            pool_num: pool_key.pool_id as u16,
            pool_app_id: pool_key.pool_app_id,
            staker,
            amount_staked: real_amount,
        });
        pool_key
    }

    /// Called by pool 1 (ONLY) to calculate the ratios of stake in the pools for subsequent token
    /// payouts, so there's a stable snapshot of stake taken once per epoch. Other pools go through
    /// pool 1, so this may be called multiple times per epoch and then returns the current ratios.
    #[puya_sdk::method(name = "setTokenPayoutRatio")]
    pub fn set_token_payout_ratio(&self, validator_id: u64) -> PoolTokenPayoutRatio {
        if self.is_token_payout_ratio_outdated(validator_id) {
            let validator = self.validator(validator_id);
            let ratio = validator.field_token_payout_ratio();
            ratio.field_updated_for_payout().set(global::round());

            let num_pools = validator.field_state().field_num_pools().get() as u64;
            let total_stake = validator.field_state().field_total_algo_staked().get();
            let mut i = 0;
            while i < num_pools {
                // % of all stake w/ 4 decimals, ie: (1000 * 1e6) / 10000 = 100,000 (or 10%)
                let pool_stake = validator
                    .field_pools()
                    .at(i)
                    .field_total_algo_staked()
                    .get();
                ratio
                    .field_pool_pct_of_whole()
                    .set_item(i, wide_ratio(pool_stake, 1_000_000, total_stake));
                i += 1;
            }
        }
        self.get_token_payout_ratio(validator_id)
    }

    /// Called by staking pools to inform us that their total stake increased via rewards.
    #[puya_sdk::method(name = "stakeUpdatedViaRewards", events = ["EpochRewardUpdate"])]
    pub fn stake_updated_via_rewards(
        &self,
        pool_key: ValidatorPoolKey,
        algo_to_add: u64,
        reward_token_amount_reserved: u64,
        validator_commission: u64,
        saturated_burn_to_fee_sink: u64,
    ) {
        self.verify_pool_key_caller(pool_key);

        let validator = self.validator(pool_key.id);
        let pool_staked = validator
            .field_pools()
            .at(pool_key.pool_id - 1)
            .field_total_algo_staked();
        pool_staked.set(pool_staked.get() + algo_to_add);
        let validator_staked = validator.field_state().field_total_algo_staked();
        validator_staked.set(validator_staked.get() + algo_to_add);
        let held_back = validator.field_state().field_reward_token_held_back();
        held_back.set(held_back.get() + reward_token_amount_reserved);

        self.total_algo_staked
            .set(self.total_algo_staked.get() + algo_to_add);

        self.reverify_nfd_ownership(pool_key.id);

        arc4::emit(EpochRewardUpdate {
            id: pool_key.id,
            pool_num: pool_key.pool_id as u16,
            pool_app_id: pool_key.pool_app_id,
            validator_commission,
            saturated_burn_to_fee_sink,
            algo_added: algo_to_add,
            reward_token_held_back: reward_token_amount_reserved,
        });
    }

    /// Called by staking pools to inform us that stake was removed.
    /// `reward_removed` is the reward already paid out if called by pool 1, otherwise the reward TO
    /// pay out via pool 1.
    #[puya_sdk::method(name = "stakeRemoved", events = ["StakeRemoved"])]
    pub fn stake_removed(
        &self,
        pool_key: ValidatorPoolKey,
        staker: Address,
        amount_removed: u64,
        reward_removed: u64,
        staker_removed: bool,
    ) {
        ensure_opcode_budget(300);
        self.verify_pool_key_caller(pool_key);

        // should only be called if algo or reward was removed
        assert(amount_removed > 0 || reward_removed > 0);

        let validator = self.validator(pool_key.id);
        let state = validator.field_state();
        let pool = validator.field_pools().at(pool_key.pool_id - 1);

        let pool_staked = pool.field_total_algo_staked();
        pool_staked.set(pool_staked.get() - amount_removed);
        let validator_staked = state.field_total_algo_staked();
        validator_staked.set(validator_staked.get() - amount_removed);
        self.total_algo_staked
            .set(self.total_algo_staked.get() - amount_removed);

        let mut reward_token_id = 0;
        if reward_removed > 0 {
            reward_token_id = validator.field_config().field_reward_token_id().get();
            // rewardRemoved can't be set if validator doesn't have reward token!
            assert(reward_token_id != 0);
            // reward being removed must be covered by hold back amount
            let held_back = state.field_reward_token_held_back();
            assert(held_back.get() >= reward_removed);
            held_back.set(held_back.get() - reward_removed);

            // Pools other than pool 1 CAN'T send the token, so have pool 1 do the token payout
            if pool_key.pool_id != 1 {
                self.pool_one_pay_token_reward(
                    pool_key.id,
                    staker,
                    reward_token_id,
                    reward_removed,
                );
            }
        }
        arc4::emit(StakeRemoved {
            id: pool_key.id,
            pool_num: pool_key.pool_id as u16,
            pool_app_id: pool_key.pool_app_id,
            staker,
            amount_unstaked: amount_removed,
            reward_tokens_received: reward_removed,
            reward_token_asset_id: reward_token_id,
        });

        if staker_removed {
            let pool_stakers = pool.field_total_stakers();
            pool_stakers.set(pool_stakers.get() - 1);

            let (out_of_validator, out_of_protocol) =
                self.remove_from_staker_pool_set(staker, pool_key);
            if out_of_validator {
                let validator_stakers = state.field_total_stakers();
                validator_stakers.set(validator_stakers.get() - 1);
            }
            if out_of_protocol {
                self.num_stakers.set(self.num_stakers.get() - 1);
            }
        }
    }

    /// Finds the pool to add a staker's stake to, preferring pools they're already in.
    /// Returns the pool (id 0 if none has room), and whether the staker is new to this validator
    /// and new to the protocol.
    #[puya_sdk::method(name = "findPoolForStaker", readonly)]
    pub fn find_pool_for_staker(
        &self,
        validator_id: u64,
        staker: Address,
        amount_to_stake: u64,
    ) -> (ValidatorPoolKey, bool, bool) {
        let mut is_new_staker_to_validator = true;
        let mut is_new_staker_to_protocol = true;
        let max_per_pool = self.get_cur_max_stake_per_pool(validator_id);
        let validator = self.validator(validator_id);

        if self.staker_pool_set.exists(staker) {
            let pool_set = self.staker_pool_set.get(staker);
            assert(validator_id != 0);
            let mut i = 0;
            while i < MAX_POOLS_PER_STAKER {
                ensure_opcode_budget(300);
                let pool_key = pool_set.get(i);
                if pool_key.id != 0 {
                    is_new_staker_to_protocol = false;
                    if pool_key.id == validator_id {
                        is_new_staker_to_validator = false;
                        let pool_staked = validator
                            .field_pools()
                            .at(pool_key.pool_id - 1)
                            .field_total_algo_staked()
                            .get();
                        if pool_staked + amount_to_stake <= max_per_pool {
                            return (
                                pool_key,
                                is_new_staker_to_validator,
                                is_new_staker_to_protocol,
                            );
                        }
                    }
                }
                i += 1;
            }
        }

        // No existing stake found that we fit in to
        // must stake at least the minimum for this pool
        assert(amount_to_stake >= validator.field_config().field_min_entry_stake().get());

        let pools = validator.field_pools().get();
        let num_pools = validator.field_state().field_num_pools().get() as u64;
        let mut found = ValidatorPoolKey {
            id: validator_id,
            pool_id: 0,
            pool_app_id: 0,
        };
        let mut i = 0;
        while i < num_pools {
            let pool = pools.get(i);
            if pool.total_algo_staked + amount_to_stake <= max_per_pool {
                found.pool_id = i + 1;
                found.pool_app_id = pool.pool_app_id;
                break;
            }
            i += 1;
        }
        (found, is_new_staker_to_validator, is_new_staker_to_protocol)
    }

    /// Moves a pool (in any node) to the specified node, forcing its account offline.
    /// [ ONLY OWNER OR MANAGER CAN CHANGE ]
    #[puya_sdk::method(name = "movePoolToNode")]
    pub fn move_pool_to_node(&self, validator_id: u64, pool_app_id: u64, node_num: u64) {
        self.caller_must_be_owner_or_manager(validator_id);

        let assignments = self.validator(validator_id).field_node_pool_assignments();
        let nodes = assignments.get().nodes;
        // node number out of allowable range
        assert(node_num >= 1 && node_num <= MAX_NODES);
        let mut src_node_idx = 0;
        while src_node_idx < MAX_NODES {
            let node_pools = nodes.get(src_node_idx).pool_app_ids;
            let mut i = 0;
            while i < MAX_POOLS_PER_NODE {
                if node_pools.get(i) == pool_app_id {
                    // can't move to same node
                    assert(node_num - 1 != src_node_idx);
                    assignments
                        .field_nodes()
                        .at(src_node_idx)
                        .field_pool_app_ids()
                        .set_item(i, 0);

                    // Force that pool offline since it's moving nodes !
                    AbiCall::new(AppId(pool_app_id), POOL_GO_OFFLINE()).submit();

                    self.add_pool_to_node(validator_id, pool_app_id, node_num);
                    return;
                }
                i += 1;
            }
            src_node_idx += 1;
        }
        // couldn't find pool app id in nodes to move
        puya_sdk::abort()
    }

    /// Sends the reward tokens held in pool 1 (except those reserved for stakers) to `receiver`,
    /// returning the amount sent.
    /// [ ONLY OWNER CAN CALL ]
    #[puya_sdk::method(name = "emptyTokenRewards")]
    pub fn empty_token_rewards(&self, validator_id: u64, receiver: Address) -> u64 {
        self.caller_must_be_owner(validator_id);
        let validator = self.validator(validator_id);
        let reward_token_id = validator.field_config().field_reward_token_id().get();
        let held_back = validator.field_state().field_reward_token_held_back().get();
        // this validator doesn't have a reward token defined
        assert(reward_token_id != 0);

        let pool_one_address = AppId(self.pool_app_id(validator_id, 0)).address();
        let token_reward_bal = asset_balance_or_zero(pool_one_address, reward_token_id) - held_back;

        self.pool_one_pay_token_reward(validator_id, receiver, reward_token_id, token_reward_bal);
        // balance of remaining reward tokens should match the held back amount
        assert(asset_balance_or_zero(pool_one_address, reward_token_id) == held_back);
        token_reward_bal
    }

    // ======
    // PRIVATE CONTRACT METHODS
    // ======

    #[inline(always)]
    fn validator(&self, validator_id: u64) -> StateBox<ValidatorInfo, RuntimeKey> {
        self.validator_list.box_at(validator_id)
    }

    fn pool_app_id(&self, validator_id: u64, pool_idx: u64) -> u64 {
        self.validator(validator_id)
            .field_pools()
            .at(pool_idx)
            .field_pool_app_id()
            .get()
    }

    fn caller_must_be_owner(&self, validator_id: u64) {
        // can only be called by validator owner
        let config = self.validator(validator_id).field_config();
        assert(tx::sender() == config.field_owner().get());
    }

    fn caller_must_be_owner_or_manager(&self, validator_id: u64) {
        // can only be called by owner or manager of validator
        let config = self.validator(validator_id).field_config();
        assert(
            tx::sender() == config.field_owner().get()
                || tx::sender() == config.field_manager().get(),
        );
    }

    /// Verifies that the key passed in by a staking pool matches our state, and that the caller
    /// actually is that pool. 'Fake' pools can't fake their application id.
    fn verify_pool_key_caller(&self, pool_key: ValidatorPoolKey) {
        let validator = self.validator(pool_key.id);
        // the specified validator id isn't valid
        assert(validator.exists());
        // pool id not in valid range
        assert(pool_key.pool_id <= MAX_POOLS);
        // pool id outside of range of pools created for this validator
        assert(
            pool_key.pool_id > 0
                && pool_key.pool_id <= validator.field_state().field_num_pools().get() as u64,
        );
        // The passed in app id doesn't match the passed in ids
        assert(
            pool_key.pool_app_id == self.pool_app_id(pool_key.id, pool_key.pool_id - 1),
        );
        assert(tx::sender() == AppId(pool_key.pool_app_id).address());
        // the state of the staking pool itself must match as well
        assert(pool_key.id == app_global_u64(pool_key.pool_app_id, b"validatorId"));
        assert(pool_key.pool_id == app_global_u64(pool_key.pool_app_id, b"poolId"));
    }

    /// Removes the NFD from the validator's config if no longer owned by its owner or manager.
    fn reverify_nfd_ownership(&self, validator_id: u64) {
        let config = self.validator(validator_id).field_config();
        let nfd_for_info = config.field_nfd_for_info().get();
        if nfd_for_info != 0 {
            let nfd_owner = nfd_owner(nfd_for_info);
            if config.field_owner().get().as_bytes() != nfd_owner
                && config.field_manager().get().as_bytes() != nfd_owner
            {
                config.field_nfd_for_info().set(0);
            }
        }
    }

    /// Whether the caller is pool 1 of the validator, and it hasn't updated the token payout ratio
    /// for the current epoch yet.
    fn is_token_payout_ratio_outdated(&self, validator_id: u64) -> bool {
        let pool_one_app_id = self.pool_app_id(validator_id, 0);
        assert(pool_one_app_id != 0);
        if tx::sender() != AppId(pool_one_app_id).address() {
            return false;
        }

        let validator = self.validator(validator_id);
        let last_payout_update = validator
            .field_token_payout_ratio()
            .field_updated_for_payout()
            .get();
        if last_payout_update == 0 {
            return true;
        }
        // already done the calcs if payouts match
        if app_global_u64(pool_one_app_id, b"lastPayout") == last_payout_update {
            return false;
        }
        // we need to be at least one epoch past the last payout
        let epoch_round_length = validator.field_config().field_epoch_round_length().get() as u64;
        let cur_round = global::round();
        let this_epoch_begin = cur_round - (cur_round % epoch_round_length);
        last_payout_update - (last_payout_update % epoch_round_length) != this_epoch_begin
    }

    /// Forwards stake to a pool's account, tells the pool about the amount being added for the
    /// staker, and updates our totals accordingly.
    fn call_pool_add_stake(
        &self,
        staker: Address,
        pool_key: ValidatorPoolKey,
        amount: u64,
        is_new_staker_to_validator: bool,
        is_new_staker_to_protocol: bool,
    ) {
        let validator = self.validator(pool_key.id);
        let pool = validator.field_pools().at(pool_key.pool_id - 1);
        let pool_app_id = pool.field_pool_app_id().get();

        // forward the payment on to the pool via 2 txns: payment + 'add stake' call
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_amount(amount);
        itxn::field_receiver(AppId(pool_app_id).address());
        itxn::field_fee(0);
        itxn::next();
        app_call_fields(pool_app_id, POOL_ADD_STAKE());
        arg(staker);
        itxn::submit();
        ensure_opcode_budget(500);

        // get the pool's new totals and add to our own tracking data
        pool.field_total_stakers()
            .set(app_global_u64(pool_app_id, b"numStakers") as u16);
        pool.field_total_algo_staked()
            .set(app_global_u64(pool_app_id, b"staked"));

        let state = validator.field_state();
        if is_new_staker_to_validator {
            let validator_stakers = state.field_total_stakers();
            validator_stakers.set(validator_stakers.get() + 1);
        }
        if is_new_staker_to_protocol {
            self.num_stakers.set(self.num_stakers.get() + 1);
        }
        let validator_staked = state.field_total_algo_staked();
        validator_staked.set(validator_staked.get() + amount);
        self.total_algo_staked
            .set(self.total_algo_staked.get() + amount);
    }

    fn pool_one_pay_token_reward(
        &self,
        validator_id: u64,
        receiver: Address,
        reward_token_id: u64,
        amount: u64,
    ) {
        begin_app_call(self.pool_app_id(validator_id, 0), POOL_PAY_TOKEN_REWARD());
        arg(receiver);
        arg(reward_token_id);
        arg(amount);
        itxn::submit();
    }

    fn update_staker_pool_set(&self, staker: Address, pool_key: ValidatorPoolKey) {
        let pool_set: StakerPools = self.staker_pool_set.get(staker);
        let mut first_empty = 0;
        let mut i = 0;
        while i < MAX_POOLS_PER_STAKER {
            let entry = pool_set.get(i);
            if entry == pool_key {
                return; // already in pool set
            }
            if first_empty == 0 && entry.id == 0 {
                first_empty = i + 1;
            }
            i += 1;
        }
        // No empty slot available in the staker pool set
        assert(first_empty != 0);
        self.staker_pool_set
            .box_at(staker)
            .as_view()
            .set_item(first_empty - 1, pool_key);
    }

    /// Removes a pool key from the staker's active pool set - fails if not found (!)
    /// Returns whether the staker is gone from ALL pools of the validator, and from ALL pools.
    fn remove_from_staker_pool_set(
        &self,
        staker: Address,
        pool_key: ValidatorPoolKey,
    ) -> (bool, bool) {
        let mut in_same_validator_pool_count = 0;
        let mut in_any_pool_count = 0;
        let mut found = false;

        let pool_set: StakerPools = self.staker_pool_set.get(staker);
        let mut i = 0;
        while i < MAX_POOLS_PER_STAKER {
            let entry = pool_set.get(i);
            if entry.id != 0 {
                // NOTE: as in the original, this also counts the pool being removed. So this is
                // never 0 when returning, and the protocol's staker count is never decremented.
                in_any_pool_count += 1;
                if entry.id == pool_key.id {
                    if entry == pool_key {
                        found = true;
                        self.staker_pool_set
                            .box_at(staker)
                            .as_view()
                            .set_item(i, ValidatorPoolKey::zeroed());
                    } else {
                        in_same_validator_pool_count += 1;
                    }
                }
            }
            i += 1;
        }
        // No matching slot found when told to remove a pool from the stakers set
        assert(found);
        (in_same_validator_pool_count == 0, in_any_pool_count == 0)
    }

    fn add_pool_to_node(&self, validator_id: u64, pool_app_id: u64, node_num: u64) {
        let validator = self.validator(validator_id);
        let max_pools_per_node = validator.field_config().field_pools_per_node().get() as u64;
        // node number not in valid range
        assert(node_num >= 1 && node_num <= MAX_NODES);
        let node_pools = validator
            .field_node_pool_assignments()
            .field_nodes()
            .at(node_num - 1)
            .field_pool_app_ids();
        let mut i = 0;
        while i < max_pools_per_node {
            if node_pools.get_item(i) == 0 {
                node_pools.set_item(i, pool_app_id);
                return;
            }
            i += 1;
        }
        // no available space in specified node for this pool
        puya_sdk::abort()
    }

    /// Asserts that the sender meets the gating requirements specified by the validator.
    fn does_staker_meet_gating(&self, validator_id: u64, value_to_verify: u64) {
        let config = self.validator(validator_id).field_config();
        let gating_type = config.field_entry_gating_type().get();
        if gating_type == GATING_TYPE_NONE {
            return;
        }
        let staker = tx::sender();
        let gating_assets = config.field_entry_gating_assets().get();

        if gating_type == GATING_TYPE_ASSETS_CREATED_BY
            || gating_type == GATING_TYPE_ASSET_ID
            || gating_type == GATING_TYPE_CREATED_BY_NFD_ADDRESSES
        {
            assert(value_to_verify != 0);
            let mut bal_required = config.field_gating_asset_min_balance().get();
            if bal_required == 0 {
                bal_required = 1;
            }
            // must have required minimum balance of validator defined token to add stake
            assert(asset_balance_or_zero(staker, value_to_verify) >= bal_required);
        }
        if gating_type == GATING_TYPE_ASSETS_CREATED_BY {
            // specified asset must be created by creator that the validator defined
            assert(
                AssetId(value_to_verify).creator() == config.field_entry_gating_address().get(),
            );
        }
        if gating_type == GATING_TYPE_ASSET_ID {
            // specified asset must be identical to one of the asset ids the validator defined
            let mut found = false;
            for asset_id in gating_assets {
                if value_to_verify == asset_id {
                    found = true;
                    break;
                }
            }
            assert(found);
        }
        if gating_type == GATING_TYPE_CREATED_BY_NFD_ADDRESSES {
            // specified asset must be created by one of the linked addresses in the gating nfd
            assert(is_address_in_nfd_ca_algo_list(
                gating_assets.get(0),
                AssetId(value_to_verify).creator(),
            ));
        }
        if gating_type == GATING_TYPE_SEGMENT_OF_NFD {
            let user_offered_nfd_app_id = value_to_verify;
            // provided NFD must be valid
            assert(is_nfd_app_id_valid(user_offered_nfd_app_id));
            // provided nfd for entry isn't owned or linked to the staker
            assert(
                nfd_owner(user_offered_nfd_app_id) == staker.as_bytes()
                    || is_address_in_nfd_ca_algo_list(user_offered_nfd_app_id, staker),
            );
            // specified nfd must be a segment of the nfd the validator specified as a requirement
            assert(
                app_global_bytes(user_offered_nfd_app_id, b"i.parentAppID").as_u64()
                    == gating_assets.get(0),
            );
        }
    }
}

fn validate_config(config: &ValidatorConfig) {
    assert(config.owner != Address::zero());
    assert(config.manager != Address::zero());
    // sender must be owner to add new validator
    assert(tx::sender() == config.owner);
    // gating type not valid
    assert(config.entry_gating_type <= GATING_TYPE_CONST_MAX);
    // epoch length not in allowable range
    assert(
        config.epoch_round_length as u64 >= MIN_EPOCH_LENGTH
            && config.epoch_round_length as u64 <= MAX_EPOCH_LENGTH,
    );
    // commission percentage not valid
    assert(config.percent_to_validator as u64 <= MAX_PCT_TO_VALIDATOR);
    if config.percent_to_validator != 0 {
        // validatorCommissionAddress must be set if percent to validator is not 0
        assert(config.validator_commission_address != Address::zero());
    }
    // staking pool must have minimum entry of 1 algo
    assert(config.min_entry_stake >= MIN_ALGO_STAKE_PER_POOL);
    // number of pools per node must be be between 1 and the maximum allowed number
    assert(
        config.pools_per_node > 0 && config.pools_per_node as u64 <= MAX_POOLS_PER_NODE,
    );
    if config.sunsetting_on != 0 {
        // sunsettingOn must be later than now if set
        assert(config.sunsetting_on > global::latest_timestamp());
    }
}

#[inline(always)]
fn nfd_registry_app_id() -> u64 {
    template_var::<u64>("nfdRegistryAppId")
}

fn nfd_owner(nfd_app_id: u64) -> Bytes {
    app_global_bytes(nfd_app_id, b"i.owner.a")
}

/// Checks with the NFD registry that the given NFD App id (by its own claimed name) is valid.
fn is_nfd_app_id_valid(nfd_app_id: u64) -> bool {
    let name = String::from_bytes_unchecked(app_global_bytes(nfd_app_id, b"i.name"));
    AbiCall::new(AppId(nfd_registry_app_id()), NFD_IS_VALID_APP_ID())
        .args((name, nfd_app_id))
        .submit_ret::<bool>()
}

/// Checks if the address is in an (already validated) NFD's list of verified addresses, stored
/// packed in `v.caAlgo.0.as` as a 'set' of 32-byte PKs.
fn is_address_in_nfd_ca_algo_list(nfd_app_id: u64, addr_to_find: Address) -> bool {
    begin_app_call(nfd_app_id, puya_sdk::Bytes::from_str("read_property"));
    itxn::field_application_args(Bytes::from_slice(b"v.caAlgo.0.as"));
    itxn::submit();
    let ca_algo_data = itxn::last_log();
    let mut i = 0;
    while i < ca_algo_data.len() {
        let addr = ca_algo_data.extract(i, 32);
        if addr != Address::zero().as_bytes() && addr == addr_to_find.as_bytes() {
            return true;
        }
        i += 32;
    }
    false
}

/// Maximum stake per validator, at which adding stake is completely blocked.
fn max_allowed_stake() -> u64 {
    wide_ratio(
        puya_sdk::crypto::online_stake(),
        MAX_VALIDATOR_HARD_PCT_OF_ONLINE_1DECIMAL,
        1000,
    )
}

/// Maximum stake per pool to still receive incentives.
#[inline(always)]
fn max_algo_allowed_per_pool() -> u64 {
    global::payouts_max_balance()
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait IsValidNfdNfdIsValidAbi {
    #[puya_sdk::method(name = "isValidNfdAppId")]
    fn is_valid_nfd_app_id(&self, arg0: puya_sdk::String, arg1: u64) -> bool;
}

#[allow(dead_code, non_camel_case_types)]
struct IsValidNfdNfdIsValidAbiMarker;
impl IsValidNfdNfdIsValidAbi for IsValidNfdNfdIsValidAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PoolAbi {
    #[puya_sdk::method(name = "createApplication")]
    fn create_application(&self, arg0: u64, arg1: u64, arg2: u64, arg3: u64);
    #[puya_sdk::method(name = "addStake")]
    fn add_stake(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "payTokenReward")]
    fn pay_token_reward(&self, arg0: puya_sdk::Address, arg1: u64, arg2: u64);
    #[puya_sdk::method(name = "goOffline")]
    fn go_offline(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct PoolAbiMarker;
impl PoolAbi for PoolAbiMarker {}

