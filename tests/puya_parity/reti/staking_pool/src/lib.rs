//! Port of reti's `StakingPool` (`tests/references/reti/contracts/contracts/stakingPool.algo.ts`).
//!
//! One instance is deployed per staking pool added by a validator. Each instance is linked to the
//! `ValidatorRegistry` that created it, and the two only accept calls from each other.

#![no_std]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall};
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, AssetId, Bytes, FixedArray, GlobalState, StateBox, String, TxnType, BigUInt,
    assert, block, global, itxn, log, selector, template_var, tx,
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
fn GET_VALIDATOR_CONFIG() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::get_validator_config)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GET_VALIDATOR_STATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::get_validator_state)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GET_VALIDATOR_OWNER_AND_MANAGER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::get_validator_owner_and_manager)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GET_POOL_APP_ID() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::get_pool_app_id)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SET_TOKEN_PAYOUT_RATIO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::set_token_payout_ratio)
}
#[inline(always)]
#[allow(non_snake_case)]
fn PROXIED_SET_TOKEN_PAYOUT_RATIO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::proxied_set_token_payout_ratio)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKE_UPDATED_VIA_REWARDS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::stake_updated_via_rewards)
}
#[inline(always)]
#[allow(non_snake_case)]
fn STAKE_REMOVED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<StakingPoolAbiMarker as StakingPoolAbi>::stake_removed)
}

#[puya_sdk::contract]
pub struct StakingPool {
    /// Only this validator contract can call us, and vice versa.
    #[state(key = "creatorApp")]
    creating_validator_contract_app_id: GlobalState<AppId>,
    #[state(key = "validatorId")]
    validator_id: GlobalState<u64>,
    /// Sequential (1-based) per validator.
    #[state(key = "poolId")]
    pool_id: GlobalState<u64>,
    #[state(key = "numStakers")]
    num_stakers: GlobalState<u64>,
    #[state(key = "staked")]
    total_algo_staked: GlobalState<u64>,
    #[state(key = "minEntryStake")]
    min_entry_stake: GlobalState<u64>,
    /// Round of the last epoch payout.
    #[state(key = "lastPayout")]
    last_payout: GlobalState<u64>,
    #[state(key = "epochNumber")]
    epoch_number: GlobalState<u64>,
    /// Version of algod and reti node daemon this pool is connected to.
    #[state(key = "algodVer")]
    algod_ver: GlobalState<Bytes>,
    /// The ledger of stakers.
    stakers: StateBox<FixedArray<StakedInfo, { MAX_STAKERS_PER_POOL as usize }>>,

    // Stake APR calculation values
    #[state(key = "roundsPerDay")]
    rounds_per_day: GlobalState<u64>,
    #[state(key = "binRoundStart")]
    bin_round_start: GlobalState<u64>,
    /// Stake weighted by the rounds left in the current (daily) bin.
    #[state(key = "stakeAccumulator")]
    stake_accumulator: GlobalState<arc4::UInt128>,
    #[state(key = "rewardAccumulator")]
    reward_accumulator: GlobalState<u64>,
    /// Moving average based on approximate APR of rewards.
    #[state(key = "ewma")]
    weighted_moving_average: GlobalState<arc4::UInt128>,
}

#[puya_sdk::contract]
impl StakingPool {
    #[puya_sdk::method(name = "createApplication", create)]
    pub fn create_application(
        &self,
        creating_contract_id: u64,
        validator_id: u64,
        pool_id: u64,
        min_entry_stake: u64,
    ) {
        if creating_contract_id == 0 {
            // likely initial template setup - everything should basically be zero
            assert(validator_id == 0);
            assert(pool_id == 0);
        } else {
            assert(validator_id != 0);
            assert(pool_id != 0);
        }
        // staking pool must have minimum entry of 1 algo
        assert(min_entry_stake >= MIN_ALGO_STAKE_PER_POOL);
        self.creating_validator_contract_app_id
            .set(AppId(creating_contract_id));
        self.validator_id.set(validator_id);
        self.pool_id.set(pool_id);
        self.num_stakers.set(0);
        self.total_algo_staked.set(0);
        self.min_entry_stake.set(min_entry_stake);
        self.last_payout.set(global::round()); // establish baseline
        self.epoch_number.set(0);

        self.set_rounds_per_day();
        self.bin_round_start
            .set(global::round() - (global::round() % self.rounds_per_day.get()));
        self.stake_accumulator.set(arc4::UInt128::from_u64(0));
        self.reward_accumulator.set(0);
        self.weighted_moving_average.set(arc4::UInt128::from_u64(0));
    }

    /// Dummy no-op call that can be used to pool-up resource references and opcode cost.
    #[puya_sdk::method]
    pub fn gas(&self) {}

    /// Called after we're created and funded, to create the stakers ledger. If this is pool 1 and
    /// the validator has a reward token, also opts in to that token.
    #[puya_sdk::method(name = "initStorage")]
    pub fn init_storage(&self, mbr_payment: PaymentTransaction) {
        // staking pool already initialized
        assert(!self.stakers.exists());

        let reward_token_id = self.validator_config().reward_token_id;
        let holds_reward_token = reward_token_id != 0 && self.pool_id.get() == 1;
        let extra_mbr = if holds_reward_token {
            ASSET_HOLDING_FEE
        } else {
            0
        };

        // the pay transaction must exactly match our MBR requirement
        assert(mbr_payment.receiver() == global::current_application_address());
        assert(mbr_payment.amount() == POOL_INIT_MBR + extra_mbr);
        let _ = self.stakers.create();

        if holds_reward_token {
            AbiAssetTransfer::new(
                AssetId(reward_token_id),
                global::current_application_address(),
                0,
            )
            .submit();
        }
    }

    /// Adds stake to the given account, returning its new entry round.
    /// Can ONLY be called by the validator contract that created us, along with its payment of the
    /// amount being staked. Stake maximums are enforced by the validator contract.
    #[puya_sdk::method(name = "addStake")]
    pub fn add_stake(&self, staked_amount_payment: PaymentTransaction, staker: Address) -> u64 {
        // staking pool must be initialized first
        assert(self.stakers.exists());

        // stake can only be added via the validator contract
        let validator_address = self.creating_validator_contract_app_id.get().address();
        assert(tx::sender() == validator_address);
        assert(staker != Address::zero());

        self.check_if_bin_closed();

        assert(staked_amount_payment.sender() == validator_address);
        assert(staked_amount_payment.receiver() == global::current_application_address());
        let amount = staked_amount_payment.amount();

        let entry_round = global::round() + ALGORAND_STAKING_BLOCK_DELAY;

        self.total_algo_staked
            .set(self.total_algo_staked.get() + amount);
        self.accumulate_stake(amount);

        // 1-based index of the first empty slot - 0 means none were found
        let mut first_empty = 0;
        let stakers = self.stakers.as_view();
        let mut i = 0;
        while i < MAX_STAKERS_PER_POOL {
            ensure_opcode_budget(300);
            let account = stakers.at(i).field_account().get();
            if account == staker {
                let mut cmp_staker = stakers.get_item(i);
                // just adding more stake to their existing stake within a pool
                cmp_staker.balance += amount;
                cmp_staker.entry_round = entry_round;
                stakers.set_item(i, cmp_staker);
                return entry_round;
            }
            if first_empty == 0 && account == Address::zero() {
                first_empty = i + 1;
            }
            i += 1;
        }

        // Staking pool full
        assert(first_empty != 0);
        // must stake at least the minimum for this pool
        assert(amount >= self.min_entry_stake.get());
        stakers.set_item(
            first_empty - 1,
            StakedInfo {
                account: staker,
                balance: amount,
                total_rewarded: 0,
                reward_token_balance: 0,
                entry_round,
            },
        );
        self.num_stakers.set(self.num_stakers.get() + 1);
        entry_round
    }

    /// Removes stake (0 for all of it) and any token rewards, sending them to the staker.
    /// The sender must be the staker, or the validator's owner or manager.
    #[puya_sdk::method(name = "removeStake")]
    pub fn remove_stake(&self, staker: Address, mut amount_to_unstake: u64) {
        if staker != tx::sender() {
            // If staker is not sender in removeStake call, then sender MUST be owner or manager
            assert(self.is_owner_or_manager_caller());
        }
        self.check_if_bin_closed();

        let stakers = self.stakers.as_view();
        let mut i = 0;
        while i < MAX_STAKERS_PER_POOL {
            ensure_opcode_budget(300);
            let account = stakers.at(i).field_account().get();
            if account == staker {
                let mut cmp_staker = stakers.get_item(i);
                if amount_to_unstake == 0 {
                    amount_to_unstake = cmp_staker.balance;
                }
                // Insufficient balance
                assert(cmp_staker.balance >= amount_to_unstake);
                cmp_staker.balance -= amount_to_unstake;
                self.total_algo_staked
                    .set(self.total_algo_staked.get() - amount_to_unstake);

                let reward_token_removed = cmp_staker.reward_token_balance;
                if reward_token_removed > 0 {
                    self.pay_reward_token_if_pool_one(staker, reward_token_removed);
                    cmp_staker.reward_token_balance = 0;
                }

                // cannot reduce balance below minimum allowed stake unless all is removed
                assert(
                    cmp_staker.balance == 0 || cmp_staker.balance >= self.min_entry_stake.get(),
                );

                send_payment(staker, amount_to_unstake, Bytes::from_slice(b"unstaked"));

                let staker_removed = cmp_staker.balance == 0;
                if staker_removed {
                    self.num_stakers.set(self.num_stakers.get() - 1);
                    cmp_staker.account = Address::zero();
                    cmp_staker.total_rewarded = 0;
                }
                stakers.set_item(i, cmp_staker);

                self.stake_accumulator.set(arc4::UInt128::from_biguint(
                    self.stake_accumulator.get().as_biguint()
                        - self.stake_for_rest_of_bin(amount_to_unstake),
                ));

                self.notify_stake_removed(
                    staker,
                    amount_to_unstake,
                    reward_token_removed,
                    staker_removed,
                );
                return;
            }
            i += 1;
        }
        // account not found
        puya_sdk::abort()
    }

    /// Claims all of the sender's available reward tokens, sent from pool 1 (either directly, or
    /// via validator->pool 1).
    #[puya_sdk::method(name = "claimTokens")]
    pub fn claim_tokens(&self) {
        let staker = tx::sender();

        let stakers = self.stakers.as_view();
        let mut i = 0;
        while i < MAX_STAKERS_PER_POOL {
            ensure_opcode_budget(300);
            let account = stakers.at(i).field_account().get();
            if account == staker {
                let mut cmp_staker = stakers.get_item(i);
                let reward_token_removed = cmp_staker.reward_token_balance;
                if reward_token_removed == 0 {
                    return;
                }
                self.pay_reward_token_if_pool_one(staker, reward_token_removed);
                cmp_staker.reward_token_balance = 0;
                stakers.set_item(i, cmp_staker);

                self.notify_stake_removed(staker, 0, reward_token_removed, false);
                return;
            }
            i += 1;
        }
        // account not found
        puya_sdk::abort()
    }

    #[puya_sdk::method(name = "getStakerInfo", readonly)]
    pub fn get_staker_info(&self, staker: Address) -> StakedInfo {
        let stakers = self.stakers.as_view();
        let mut i = 0;
        while i < MAX_STAKERS_PER_POOL {
            ensure_opcode_budget(200);
            if stakers.at(i).field_account().get() == staker {
                return stakers.get_item(i);
            }
            i += 1;
        }
        // account not found
        puya_sdk::abort()
    }

    /// [Internal protocol method] Sends reward tokens held by us (pool 1) to `staker`.
    /// Only callable by our validator, which must ensure `rewardTokenHeldBack` is honored.
    #[puya_sdk::method(name = "payTokenReward")]
    pub fn pay_token_reward(&self, staker: Address, reward_token: u64, amount_to_send: u64) {
        // this can only be called via the validator contract
        assert(tx::sender() == self.creating_validator_contract_app_id.get().address());
        // must be pool 1 in order to be called to pay out token rewards
        assert(self.pool_id.get() == 1);
        // can only claim token rewards from validator that has them
        assert(reward_token != 0);

        AbiAssetTransfer::new(AssetId(reward_token), staker, amount_to_send).submit();
    }

    /// Updates the (honor system) algod version for the node associated to this pool.
    /// [ ONLY OWNER OR MANAGER CAN CALL ]
    #[puya_sdk::method(name = "updateAlgodVer")]
    pub fn update_algod_ver(&self, algod_ver: String) {
        assert(self.is_owner_or_manager_caller());
        self.algod_ver.set(algod_ver.as_bytes());
    }

    /// Distributes rewards (current balance vs known staked balance) to the validator and stakers.
    /// Stakers' balances are adjusted based on their % of stake and time in the current epoch.
    /// Note: ANYONE can call this.
    #[puya_sdk::method(name = "epochBalanceUpdate")]
    pub fn epoch_balance_update(&self) {
        let config = self.validator_config();

        // Ensure a full epoch has passed since the last payout
        let epoch_round_length = config.epoch_round_length as u64;
        let cur_round = global::round();
        let this_epoch_begin = cur_round - (cur_round % epoch_round_length);
        let last_payout = self.last_payout.get();
        // can't call epochBalanceUpdate in same epoch as prior call
        assert(last_payout - (last_payout % epoch_round_length) != this_epoch_begin);

        self.check_if_bin_closed();

        self.last_payout.set(cur_round);
        self.epoch_number.set(self.epoch_number.get() + 1);

        let validator_app = self.creating_validator_contract_app_id.get();
        let validator_id = self.validator_id.get();
        let pool_id = self.pool_id.get();

        // Pool 1 holds the reward tokens. Snapshot the ratio of stake per pool, so that token
        // rewards across pools are based on a stable ratio.
        let is_token_eligible = config.reward_token_id != 0;
        let mut pool_one_address = global::current_application_address();
        let mut our_pool_pct_of_whole = 0;
        if is_token_eligible {
            let ratio: PoolTokenPayoutRatio = if pool_id == 1 {
                AbiCall::new(validator_app, SET_TOKEN_PAYOUT_RATIO())
                    .args((validator_id,))
                    .submit_ret::<PoolTokenPayoutRatio>()
            } else {
                let pool_one_app: u64 = AbiCall::new(validator_app, GET_POOL_APP_ID())
                    .args((validator_id, 1u64))
                    .submit_ret::<u64>();
                pool_one_address = AppId(pool_one_app).address();
                // ask pool 1 to call the validator, which only accepts this call from pool 1
                AbiCall::new(AppId(pool_one_app), PROXIED_SET_TOKEN_PAYOUT_RATIO())
                    .args((self.pool_key(),))
                    .submit_ret::<PoolTokenPayoutRatio>()
            };
            our_pool_pct_of_whole = ratio.pool_pct_of_whole.get(pool_id - 1);
        }

        let validator_state: ValidatorCurState = AbiCall::new(validator_app, GET_VALIDATOR_STATE())
            .args((validator_id,))
            .submit_ret::<ValidatorCurState>();

        // total reward available is current balance - amount staked - MBR
        let app_address = global::current_application_address();
        let mut algo_reward_avail =
            app_address.balance() - self.total_algo_staked.get() - app_address.min_balance();

        // If the validator (across all pools) exceeds the saturation level then:
        // 1) the validator isn't sent any rewards
        // 2) stakers get diminished rewards
        // 3) the excess is sent to the fee sink
        let algo_saturation_amt = algo_saturation_level();
        let is_pool_saturated = validator_state.total_algo_staked > algo_saturation_amt;

        let mut token_reward_avail = 0;
        let mut token_reward_paid_out = 0;
        let mut validator_commission_paid_out = 0;
        let mut excess_to_fee_sink = 0;
        if is_token_eligible {
            let token_reward_bal = asset_balance_or_zero(pool_one_address, config.reward_token_id)
                - validator_state.reward_token_held_back;
            // if there are less tokens available than the payout, act like no reward is available
            if token_reward_bal >= config.reward_per_payout {
                token_reward_avail =
                    wide_ratio(config.reward_per_payout, our_pool_pct_of_whole, 1_000_000);
            }
        }
        // no token reward - then at least 1 algo MUST be available. We exit early instead of
        // failing so the last payout and epoch number are still updated.
        if token_reward_avail == 0 && algo_reward_avail < 1_000_000 {
            log(Bytes::from_slice(b"!token&&!noalgo to pay"));
            return;
        }

        if is_pool_saturated {
            // ME-03 [audit]: stakers must never get more than if the validator had taken their cut
            let normal_validator_commission = wide_ratio(
                algo_reward_avail,
                config.percent_to_validator as u64,
                1_000_000,
            );
            let mut diminished_reward = wide_ratio(
                algo_reward_avail,
                algo_saturation_amt,
                validator_state.total_algo_staked,
            );
            if diminished_reward > algo_reward_avail - normal_validator_commission {
                diminished_reward = algo_reward_avail - normal_validator_commission;
            }
            excess_to_fee_sink = algo_reward_avail - diminished_reward;
            send_payment(
                block::fee_sink(tx::first_valid() - 1),
                excess_to_fee_sink,
                Bytes::from_slice(b"pool saturated, excess to fee sink"),
            );
            // then distribute the smaller reward amount (skipping validator payout entirely)
            algo_reward_avail = diminished_reward;
        } else if config.percent_to_validator != 0 {
            validator_commission_paid_out = wide_ratio(
                algo_reward_avail,
                config.percent_to_validator as u64,
                1_000_000,
            );
            algo_reward_avail -= validator_commission_paid_out;

            if validator_commission_paid_out > 0 {
                // Take up to 2.1 ALGO of the commission to keep the manager account (which triggers
                // the epochBalanceUpdate calls) funded.
                let mut manager_top_off = 0;
                if config.manager != config.validator_commission_address
                    && config.manager.balance() - config.manager.min_balance() < 2_100_000
                {
                    manager_top_off = if validator_commission_paid_out < 2_100_000 {
                        validator_commission_paid_out
                    } else {
                        2_100_000
                    };
                    send_payment(
                        config.manager,
                        manager_top_off,
                        Bytes::from_slice(b"validator reward to manager for funding epoch updates"),
                    );
                }
                if validator_commission_paid_out - manager_top_off > 0 {
                    send_payment(
                        config.validator_commission_address,
                        validator_commission_paid_out - manager_top_off,
                        Bytes::from_slice(b"validator reward"),
                    );
                }
            }
        }

        // Now "pay" (update the tracked balance of) the stakers based on their % of the pool and
        // time in this epoch. Any remaining dust is considered part of next epoch's reward.
        let mut increased_stake = 0;
        if algo_reward_avail != 0 || token_reward_avail != 0 {
            let stakers = self.stakers.as_view();
            let total_algo_staked = self.total_algo_staked.get();

            // First pay stakers that weren't in for the entire epoch, proportionally less.
            let mut partial_stakers_total_stake = 0;
            // HI-01 [audit]: use non-changing reward amounts for calculating % of total
            let orig_algo_reward = algo_reward_avail;
            let orig_token_reward = token_reward_avail;
            let mut i = 0;
            while i < MAX_STAKERS_PER_POOL {
                ensure_opcode_budget(400);
                // only load the parts of the slot that are needed: most are empty or full-timers
                let slot = stakers.at(i);
                if slot.field_account().get() != Address::zero() {
                    let entry_round = slot.field_entry_round().get();
                    if entry_round >= this_epoch_begin {
                        // possible due to 'forward dating' entry time - they get 0%
                        partial_stakers_total_stake += slot.field_balance().get();
                    } else {
                        let time_in_pool = this_epoch_begin - entry_round;
                        if time_in_pool < epoch_round_length {
                            let mut cmp_staker = slot.get();
                            partial_stakers_total_stake += cmp_staker.balance;
                            // in tenths of a percent, ie: 34.7% becomes 347
                            let time_percentage = time_in_pool * 1000 / epoch_round_length;

                            // Reduce the available rewards as we go, so that the subsequent 'full'
                            // pays are based on what's left.
                            if token_reward_avail > 0 {
                                let staker_token_reward = wide_ratio_3_2(
                                    cmp_staker.balance,
                                    orig_token_reward,
                                    time_percentage,
                                    total_algo_staked,
                                    1000,
                                );
                                token_reward_avail -= staker_token_reward;
                                cmp_staker.reward_token_balance += staker_token_reward;
                                token_reward_paid_out += staker_token_reward;
                            }
                            let staker_reward = wide_ratio_3_2(
                                cmp_staker.balance,
                                orig_algo_reward,
                                time_percentage,
                                total_algo_staked,
                                1000,
                            );
                            algo_reward_avail -= staker_reward;
                            cmp_staker.balance += staker_reward;
                            cmp_staker.total_rewarded += staker_reward;
                            increased_stake += staker_reward;
                            stakers.set_item(i, cmp_staker);
                        }
                    }
                }
                i += 1;
            }

            // All that remains is the stake of those in the pool for the entire epoch. This is 0
            // if every staker is new, in which case there's nothing to hand out.
            let new_pool_total_stake = total_algo_staked - partial_stakers_total_stake;
            if new_pool_total_stake > 0 {
                let mut i = 0;
                while i < MAX_STAKERS_PER_POOL {
                    ensure_opcode_budget(200);
                    if stakers.at(i).field_account().get() == Address::zero() {
                        i += 1;
                        continue;
                    }
                    let mut cmp_staker = stakers.get_item(i);
                    if cmp_staker.entry_round < this_epoch_begin
                        && this_epoch_begin - cmp_staker.entry_round >= epoch_round_length
                    {
                        // tokens first, as we want the pre algo-reward balance
                        if token_reward_avail > 0 {
                            let staker_token_reward = wide_ratio(
                                cmp_staker.balance,
                                token_reward_avail,
                                new_pool_total_stake,
                            );
                            cmp_staker.reward_token_balance += staker_token_reward;
                            token_reward_paid_out += staker_token_reward;
                        }
                        if algo_reward_avail > 0 {
                            let staker_reward = wide_ratio(
                                cmp_staker.balance,
                                algo_reward_avail,
                                new_pool_total_stake,
                            );
                            cmp_staker.balance += staker_reward;
                            cmp_staker.total_rewarded += staker_reward;
                            increased_stake += staker_reward;
                        }
                        stakers.set_item(i, cmp_staker);
                    }
                    i += 1;
                }
            }
        }

        // Not in the original, which relies on what the loops happen to leave over: with a full pool
        // that isn't always enough to get to the validator call.
        ensure_opcode_budget(300);
        self.total_algo_staked
            .set(self.total_algo_staked.get() + increased_stake);
        self.accumulate_stake(increased_stake);
        self.reward_accumulator
            .set(self.reward_accumulator.get() + increased_stake);

        // Tell the validator contract about the new stake
        begin_app_call(validator_app.0, STAKE_UPDATED_VIA_REWARDS());
        arg(self.pool_key());
        arg(increased_stake);
        arg(token_reward_paid_out);
        arg(validator_commission_paid_out);
        arg(excess_to_fee_sink);
        itxn::submit();
    }

    /// Registers the pool's account online against a participation key.
    /// `fee_payment` covers the extra fee of going online if not already incentive eligible.
    /// [ ONLY OWNER OR MANAGER CAN CALL ]
    #[puya_sdk::method(name = "goOnline")]
    #[allow(clippy::too_many_arguments)]
    pub fn go_online(
        &self,
        fee_payment: PaymentTransaction,
        vote_pk: Bytes,
        selection_pk: Bytes,
        state_proof_pk: Bytes,
        vote_first: u64,
        vote_last: u64,
        vote_key_dilution: u64,
    ) {
        assert(self.is_owner_or_manager_caller());
        let extra_fee = go_online_fee();
        assert(fee_payment.receiver() == global::current_application_address());
        assert(fee_payment.amount() == extra_fee);
        itxn::begin();
        itxn::field_type_enum(TxnType::KeyRegistration);
        itxn::field_vote_pk(vote_pk);
        itxn::field_selection_pk(selection_pk);
        itxn::field_state_proof_pk(state_proof_pk);
        itxn::field_vote_first(vote_first);
        itxn::field_vote_last(vote_last);
        itxn::field_vote_key_dilution(vote_key_dilution);
        itxn::field_fee(extra_fee);
        itxn::submit();
    }

    /// Marks the pool's account offline.
    /// [ ONLY OWNER, MANAGER, OR THE VALIDATOR CONTRACT (WHEN MOVING POOLS) CAN CALL ]
    #[puya_sdk::method(name = "goOffline")]
    pub fn go_offline(&self) {
        if tx::sender() != self.creating_validator_contract_app_id.get().address() {
            assert(self.is_owner_or_manager_caller());
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::KeyRegistration);
        itxn::field_fee(0);
        itxn::submit();
    }

    /// Links the pool's account to an NFD, whose `u.cav.algo.a` must already contain it.
    /// [ ONLY OWNER OR MANAGER CAN CALL ]
    #[puya_sdk::method(name = "linkToNFD")]
    pub fn link_to_nfd(&self, nfd_app_id: u64, nfd_name: String) {
        assert(self.is_owner_or_manager_caller());

        begin_app_call(template_var::<u64>("nfdRegistryAppId"), puya_sdk::Bytes::from_str("verify_nfd_addr"));
        itxn::field_application_args(nfd_name.as_bytes());
        itxn::field_application_args(Bytes::from_u64(nfd_app_id));
        itxn::field_application_args(global::current_application_address().as_bytes());
        itxn::field_applications(AppId(nfd_app_id));
        itxn::submit();
    }

    /// Called by our validator's other pools on us (pool 1), to have us ask the validator to update
    /// the token payout ratio.
    #[puya_sdk::method(name = "proxiedSetTokenPayoutRatio")]
    pub fn proxied_set_token_payout_ratio(
        &self,
        pool_key: ValidatorPoolKey,
    ) -> PoolTokenPayoutRatio {
        // caller must be part of same validator set!
        assert(self.validator_id.get() == pool_key.id);
        // callee must be pool 1
        assert(self.pool_id.get() == 1);
        // caller must NOT be pool 1
        assert(pool_key.pool_id != 1);

        let validator_app = self.creating_validator_contract_app_id.get();
        let caller_pool_app_id: u64 = AbiCall::new(validator_app, GET_POOL_APP_ID())
            .args((pool_key.id, pool_key.pool_id))
            .submit_ret::<u64>();
        assert(caller_pool_app_id == pool_key.pool_app_id);
        assert(tx::sender() == AppId(pool_key.pool_app_id).address());

        AbiCall::new(validator_app, SET_TOKEN_PAYOUT_RATIO())
            .args((self.validator_id.get(),))
            .submit_ret::<PoolTokenPayoutRatio>()
    }

    fn pool_key(&self) -> ValidatorPoolKey {
        ValidatorPoolKey {
            id: self.validator_id.get(),
            pool_id: self.pool_id.get(),
            pool_app_id: global::current_application_id().0,
        }
    }

    fn validator_config(&self) -> ValidatorConfig {
        AbiCall::new(
            self.creating_validator_contract_app_id.get(),
            GET_VALIDATOR_CONFIG(),
        )
        .args((self.validator_id.get(),))
        .submit_ret::<ValidatorConfig>()
    }

    fn is_owner_or_manager_caller(&self) -> bool {
        let (owner, manager): (Address, Address) = AbiCall::new(
            self.creating_validator_contract_app_id.get(),
            GET_VALIDATOR_OWNER_AND_MANAGER(),
        )
        .args((self.validator_id.get(),))
        .submit_ret::<(Address, Address)>();
        tx::sender() == owner || tx::sender() == manager
    }

    /// Only pool 1 holds the reward token. When another pool reports a removed reward, the
    /// validator has pool 1 pay it out via `payTokenReward`.
    fn pay_reward_token_if_pool_one(&self, staker: Address, amount: u64) {
        if self.pool_id.get() == 1 {
            let reward_token_id = self.validator_config().reward_token_id;
            AbiAssetTransfer::new(AssetId(reward_token_id), staker, amount).submit();
        }
    }

    fn notify_stake_removed(
        &self,
        staker: Address,
        amount_removed: u64,
        reward_removed: u64,
        staker_removed: bool,
    ) {
        begin_app_call(
            self.creating_validator_contract_app_id.get().0,
            STAKE_REMOVED(),
        );
        arg(self.pool_key());
        arg(staker);
        arg(amount_removed);
        arg(reward_removed);
        arg(staker_removed);
        itxn::submit();
    }

    fn stake_for_rest_of_bin(&self, amount: u64) -> BigUInt {
        let rounds_left_in_bin =
            self.bin_round_start.get() + self.rounds_per_day.get() - global::round();
        BigUInt::from_u64(amount) * BigUInt::from_u64(rounds_left_in_bin)
    }

    fn accumulate_stake(&self, amount: u64) {
        self.stake_accumulator.set(arc4::UInt128::from_biguint(
            self.stake_accumulator.get().as_biguint() + self.stake_for_rest_of_bin(amount),
        ));
    }

    /// Checks if the current round is in a new calculation bin (approximately daily), updating the
    /// APR moving average if so.
    fn check_if_bin_closed(&self) {
        let rounds_per_day = self.rounds_per_day.get();
        if global::round() < self.bin_round_start.get() + rounds_per_day {
            return;
        }
        ensure_opcode_budget(300);

        let hundred = BigUInt::from_u64(100);
        let current_bin_size = BigUInt::from_u64(rounds_per_day);
        let approx_rounds_per_year = current_bin_size * BigUInt::from_u64(365);
        let avg_stake = self.stake_accumulator.get().as_biguint() / current_bin_size;
        if !avg_stake.is_zero() {
            // APR in hundredths of a percent, with extra precision before dividing by avg_stake
            let apr = BigUInt::from_u64(self.reward_accumulator.get())
                * BigUInt::from_u64(1_000_000)
                / avg_stake
                * (approx_rounds_per_year / current_bin_size)
                / hundred;

            // alpha of .1, going to .9 at 300k algo
            let alpha = if avg_stake > BigUInt::from_u64(300_000_000_000) {
                BigUInt::from_u64(90)
            } else {
                BigUInt::from_u64(10)
            };
            let average = self.weighted_moving_average.get().as_biguint();
            // the first time, set the average directly instead of slowly trending there
            let new_average = if average.is_zero() {
                apr
            } else {
                average * (hundred - alpha) / hundred + apr * alpha / hundred
            };
            self.weighted_moving_average
                .set(arc4::UInt128::from_biguint(new_average));
        }

        // Re-calc the avg rounds per day to set new binning numbers
        self.set_rounds_per_day();
        let rounds_per_day = self.rounds_per_day.get();
        self.stake_accumulator.set(arc4::UInt128::from_biguint(
            BigUInt::from_u64(self.total_algo_staked.get()) * BigUInt::from_u64(rounds_per_day),
        ));
        self.reward_accumulator.set(0);
        self.bin_round_start
            .set(global::round() - (global::round() % rounds_per_day));
    }

    fn set_rounds_per_day(&self) {
        let first_valid = tx::first_valid();
        let mut rounds_per_day = APPROX_AVG_ROUNDS_PER_DAY;
        // below 12 must be the start of dev/test - keep the dummy value
        if first_valid >= 12 {
            // delta across the prior 10 blocks, ie: the average block time in tenths of a second
            let avg_block_time_tenths =
                block::timestamp(first_valid - 1) - block::timestamp(first_valid - 11);
            // 0 if block times are too close together (devmode?) - keep the dummy value
            if avg_block_time_tenths != 0 {
                rounds_per_day = 24 * 60 * 60 * 10 / avg_block_time_tenths;
            }
        }
        self.rounds_per_day.set(rounds_per_day);
    }
}

/// Extra fee needed for the account to become incentive eligible, or 0 if it already is.
fn go_online_fee() -> u64 {
    let (eligible, _) = global::current_application_address().incentive_eligible_maybe();
    if eligible {
        0
    } else {
        global::payouts_go_online_fee()
    }
}

fn send_payment(receiver: Address, amount: u64, note: Bytes) {
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_receiver(receiver);
    itxn::field_amount(amount);
    itxn::field_note(note);
    itxn::field_fee(0);
    itxn::submit();
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait StakingPoolAbi {
    #[puya_sdk::method(name = "getValidatorConfig")]
    fn get_validator_config(&self, arg0: u64) -> ValidatorConfig;
    #[puya_sdk::method(name = "getValidatorState")]
    fn get_validator_state(&self, arg0: u64) -> (u16, u64, u64, u64);
    #[puya_sdk::method(name = "getValidatorOwnerAndManager")]
    fn get_validator_owner_and_manager(&self, arg0: u64) -> (puya_sdk::Address, puya_sdk::Address);
    #[puya_sdk::method(name = "getPoolAppId")]
    fn get_pool_app_id(&self, arg0: u64, arg1: u64) -> u64;
    #[puya_sdk::method(name = "setTokenPayoutRatio")]
    fn set_token_payout_ratio(&self, arg0: u64) -> (puya_sdk::FixedArray<u64, 24>, u64);
    #[puya_sdk::method(name = "proxiedSetTokenPayoutRatio")]
    fn proxied_set_token_payout_ratio(&self, arg0: (u64, u64, u64)) -> (puya_sdk::FixedArray<u64, 24>, u64);
    #[puya_sdk::method(name = "stakeUpdatedViaRewards")]
    fn stake_updated_via_rewards(&self, arg0: (u64, u64, u64), arg1: u64, arg2: u64, arg3: u64, arg4: u64);
    #[puya_sdk::method(name = "stakeRemoved")]
    fn stake_removed(&self, arg0: (u64, u64, u64), arg1: puya_sdk::Address, arg2: u64, arg3: u64, arg4: bool);
}

#[allow(dead_code, non_camel_case_types)]
struct StakingPoolAbiMarker;
impl StakingPoolAbi for StakingPoolAbiMarker {}

