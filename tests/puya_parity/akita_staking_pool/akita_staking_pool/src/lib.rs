//! Port of Akita's `StakingPool`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/staking-pool/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment, Arc4Codec};
use puya_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, TransactionBase};
use puya_sdk::{
    Address,
    AppId,
    AssetId,
    Box,
    BoxMap,
    Bytes,
    DynamicArray,
    FixedBytes,
    GlobalState,
    String,
    TxnType,
    assert,
    global,
    intrinsics,
    itxn,
    logged_assert,
    ops,
    selector,
    tx,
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
fn SEL_ADD_REWARD() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaStakingPoolAbiMarker as AkitaStakingPoolAbi>::add_reward)
}

#[puya_sdk::contract(
    name = "StakingPool",
)]
pub struct StakingPool {
    status: GlobalState<arc4::UInt8>,
    title: GlobalState<String>,
    r#type: GlobalState<arc4::UInt8>,
    #[state(name = "signupTimestamp")]
    signup_timestamp: GlobalState<u64>,
    #[state(name = "allowLateSignups")]
    allow_late_signups: GlobalState<bool>,
    #[state(name = "startTimestamp")]
    start_timestamp: GlobalState<u64>,
    #[state(name = "endTimestamp")]
    end_timestamp: GlobalState<u64>,
    #[state(name = "maxEntries")]
    max_entries: GlobalState<u64>,
    #[state(key = "entry_count", name = "entryID")]
    entry_id: GlobalState<u64>,
    #[state(name = "liveEntries")]
    live_entries: GlobalState<u64>,
    #[state(key = "reward_count", name = "rewardID")]
    reward_id: GlobalState<u64>,
    #[state(name = "stakeKey")]
    stake_key: GlobalState<RootKey>,
    #[state(name = "minimumStakeAmount")]
    minimum_stake_amount: GlobalState<u64>,
    #[state(name = "gateID")]
    gate_id: GlobalState<u64>,
    creator: GlobalState<Address>,
    marketplace: GlobalState<Address>,
    #[state(name = "marketplaceRoyalties")]
    marketplace_royalties: GlobalState<u64>,
    #[state(name = "akitaRoyalty")]
    akita_royalty: GlobalState<u64>,
    salt: GlobalState<FixedBytes<32>>,
    #[state(key = "pv", name = "principalVersion")]
    principal_version: GlobalState<u64>,
    funder: GlobalState<FunderInfo>,

    #[state(key_prefix = "e")]
    entries: BoxMap<u64, EntryData>,
    #[state(key_prefix = "u")]
    uniques: BoxMap<Address, u64>,
    #[state(key_prefix = "a", name = "entriesByAddress")]
    entries_by_address: BoxMap<EntryKey, u64>,
    #[state(key_prefix = "r")]
    rewards: BoxMap<u64, Reward>,
    #[state(key_prefix = "d")]
    disbursements: BoxMap<u64, FixedBytes<0>>,
    #[state(key = "x", name = "activeRounds")]
    active_rounds: Box<u64>,
    #[state(key_prefix = "b")]
    budgets: BoxMap<u64, u64>,
    #[state(key_prefix = "c")]
    committed: BoxMap<u64, u64>,
    #[state(key_prefix = "p", name = "roundPaid")]
    round_paid: BoxMap<u64, u64>,
    #[state(key_prefix = "w", name = "roundRewards")]
    round_rewards: BoxMap<u64, u64>,
    #[state(key_prefix = "i")]
    principals: BoxMap<Address, StoredPrincipal>,
}

impl AkitaBaseState for StakingPool {}
impl FeeGeneratorState for StakingPool {}

#[puya_sdk::contract(
    name = "StakingPool",
)]
impl StakingPool {
    // ========================================================================
    // Private helpers
    // ========================================================================

    fn liveEntryCount(&self) -> u64 {
        let (value, exists) = self.live_entries.maybe();
        if exists { value } else { 0 }
    }

    fn newEntryID(&self) -> u64 {
        let id = self.entry_id.value();
        self.entry_id.set(id + 1);
        id
    }

    fn newRewardID(&self) -> u64 {
        let id = self.reward_id.value();
        self.reward_id.set(id + 1);
        id
    }

    fn openRounds(&self) -> u64 {
        let (n, exists) = self.active_rounds.maybe();
        if exists { n } else { 0 }
    }

    fn assertNoOpenRound(&self) {
        logged_assert!(self.openRounds() == 0, "errRopn");
    }

    fn openRound(&self) {
        self.active_rounds.set(self.openRounds() + 1);
    }

    fn releaseRound(&self) {
        let n = self.openRounds();
        if n > 1 {
            self.active_rounds.set(n - 1);
        } else if n == 1 {
            let _ = self.active_rounds.delete();
        }
    }

    fn budgetOf(&self, rewardID: u64) -> u64 {
        let (amount, exists) = self.budgets.maybe(rewardID);
        if exists { amount } else { 0 }
    }

    fn committedOf(&self, asset: u64) -> u64 {
        let (amount, exists) = self.committed.maybe(asset);
        if exists { amount } else { 0 }
    }

    fn freeFunds(&self, asset: u64) -> u64 {
        let self_addr = global::current_application_address();
        let held = if asset == 0 {
            let bal = self_addr.balance();
            let min_bal = self_addr.min_balance();
            if bal > min_bal { bal - min_bal } else { 0 }
        } else {
            intrinsics::asset_holding_balance(self_addr, AssetId(asset)).0
        };
        let reserved = self.committedOf(asset);
        if held > reserved { held - reserved } else { 0 }
    }

    fn creditBudget(&self, rewardID: u64, asset: u64, amount: u64) {
        self.budgets
            .set(rewardID, self.budgetOf(rewardID) + amount);
        if amount > 0 {
            self.committed
                .set(asset, self.committedOf(asset) + amount);
        }
    }

    fn addRoundPaid(&self, rewardID: u64, amount: u64) {
        let (paid, tracked) = self.round_paid.maybe(rewardID);
        if tracked {
            self.round_paid.set(rewardID, paid + amount);
        }
    }

    fn debitBudget(&self, rewardID: u64, asset: u64, amount: u64) {
        if amount == 0 {
            return;
        }
        let budget = self.budgetOf(rewardID);
        logged_assert!(budget >= amount, "errRbud");
        self.budgets.set(rewardID, budget - amount);
        let reserved = self.committedOf(asset);
        if reserved > amount {
            self.committed.set(asset, reserved - amount);
        } else if self.committed.exists(asset) {
            let _ = self.committed.delete(asset);
        }
    }

    fn assertAlgoReservesCovered(&self) {
        let self_addr = global::current_application_address();
        logged_assert!(
            self_addr.balance() >= self_addr.min_balance() + self.committedOf(0),
            "errNefd"
        );
    }

    fn isEnded(&self) -> bool {
        let end = self.end_timestamp.value();
        end != 0 && global::latest_timestamp() > end
    }

    fn assertDraftOrEnded(&self) {
        logged_assert!(
            self.status.value().as_u64() == POOL_STATUS_DRAFT as u64 || self.isEnded(),
            "errPnen"
        );
    }

    fn payOut(&self, receiver: Address, asset: u64, amount: u64) {
        if amount == 0 {
            return;
        }
        if asset == 0 {
            AbiPayment::new(receiver, amount).submit();
        } else {
            AbiAssetTransfer::new(AssetId(asset), receiver, amount).submit();
        }
    }

    fn entryWeight(&self, quantity: u64) -> u64 {
        if self.r#type.value().as_u64() == POOL_STAKING_TYPE_NONE as u64 {
            1
        } else {
            quantity
        }
    }

    fn roundRequirement(&self, distribution: u8, rate: u64, qualifiedStakers: u64) -> u64 {
        if distribution == DISTRIBUTION_TYPE_FLAT {
            rate * qualifiedStakers
        } else {
            rate
        }
    }

    fn payAkitaRoyalty(
        &self,
        distribution: u8,
        rate: u64,
        asset: u64,
        qualifiedStakers: u64,
    ) -> u64 {
        let mut amount = self.roundRequirement(distribution, rate, qualifiedStakers);
        amount = calc_percent(amount, self.akita_royalty.value());
        if amount == 0 {
            return 0;
        }
        let escrow = self.akita_dao_escrow().value();
        let escrow_addr = AppId(escrow.app).address();
        if asset == 0 {
            AbiPayment::new(escrow_addr, amount).submit();
        } else {
            logged_assert!(is_opted_in(escrow_addr, asset), "errDnoi");
            AbiAssetTransfer::new(AssetId(asset), escrow_addr, amount).submit();
        }
        amount
    }

    fn batchEnd(&self, cursor: u64, iterationAmount: u64) -> u64 {
        let end = cursor + iterationAmount;
        let entry_id = self.entry_id.value();
        if end > entry_id { entry_id } else { end }
    }

    fn processPreparationPhase(&self, rewardID: u64, iterationAmount: u64) {
        let reward_box = self.rewards.box_at(rewardID);
        let cursor = reward_box.field_disbursementCursor().get();
        let end = self.batchEnd(cursor, iterationAmount);
        let last_ts = reward_box.field_lastDisbursementTimestamp().get();
        let mut count = 0u64;
        let mut total = 0u64;

        let mut id = cursor;
        while id < end {
            if !self.entries.exists(id) {
                id += 1;
                continue;
            }
            let entry_box = self.entries.box_at(id);
            if entry_box.field_heldOut().get() {
                entry_box.field_heldOut().set(false);
            }
            if entry_box.field_disqualified().get() {
                id += 1;
                continue;
            }
            let stake = self.getStakeValue(id, last_ts);
            if !stake.valid {
                id += 1;
                continue;
            }
            let weight = self.entryWeight(entry_box.field_quantity().get());
            if weight == 0 {
                id += 1;
                continue;
            }
            count += 1;
            total += weight;
            id += 1;
        }

        let qualified_stakers = reward_box.field_qualifiedStakers().get() + count;
        let qualified_stake = reward_box.field_qualifiedStake().get() + total;
        let distribution = reward_box.field_distribution().get();
        let rate = reward_box.field_rate().get();
        let asset = reward_box.field_asset().get();
        let winner_count = if distribution == DISTRIBUTION_TYPE_SHUFFLE {
            reward_box.field_winnerCount().get()
        } else {
            0
        };
        reward_box.field_qualifiedStakers().set(qualified_stakers);
        reward_box.field_qualifiedStake().set(qualified_stake);
        reward_box.field_disbursementCursor().set(end);

        let entry_id = self.entry_id.value();
        if end < entry_id {
            return;
        }

        if qualified_stakers == 0 {
            self.closeRound(rewardID);
            return;
        }

        let required = self.roundRequirement(distribution, rate, qualified_stakers);
        if distribution == DISTRIBUTION_TYPE_EVEN {
            let adjusted = (rate - calc_percent(required, self.akita_royalty.value()))
                / qualified_stakers;
            if adjusted == 0 {
                self.closeRound(rewardID);
                return;
            }
        }

        let legacy = !self.budgets.exists(rewardID);
        let funded = if legacy {
            self.freeFunds(asset) >= required
        } else {
            self.budgetOf(rewardID) >= required
        };
        let allocations = if distribution == DISTRIBUTION_TYPE_SHUFFLE {
            winner_count
        } else {
            qualified_stakers
        };
        let title = self.title.value();
        let rewards_title = title.concat(String::from_str(" - Rewards"));
        let mut operations = MIN_DISBURSEMENTS_MBR
            + (BOX_COST_PER_BYTE * rewards_title.as_bytes().len())
            + (USER_ALLOCATION_MBR * allocations)
            + POOL_UINT64_BOXMAP_MBR;
        if legacy {
            let legacy_boxes = POOL_UINT64_BOXMAP_MBR * 2;
            operations += legacy_boxes;
            if asset == 0 {
                operations += required;
            }
        }
        if !funded || self.freeFunds(0) < operations {
            self.closeRound(rewardID);
            return;
        }
        if legacy {
            self.creditBudget(rewardID, asset, required);
        }

        let active_id = self.createRewards(
            rewards_title,
            0,
            global::latest_timestamp() + reward_box.field_expiration().get(),
        );
        let round_start = self.drawRound();
        let allocation_count = if distribution == DISTRIBUTION_TYPE_SHUFFLE {
            winner_count
        } else {
            qualified_stakers
        };
        self.fundRewardMbrCredits(active_id, allocation_count);

        let royalty_amount = self.payAkitaRoyalty(
            distribution,
            rate,
            asset,
            qualified_stakers,
        );
        self.debitBudget(rewardID, asset, royalty_amount);
        self.round_paid.set(rewardID, 0);

        reward_box.field_activeDisbursementID().set(active_id);
        reward_box.field_activeDisbursementRoundStart().set(round_start);
        reward_box.field_phase().set(DISBURSEMENT_PHASE_ALLOCATION);
        reward_box.field_disbursementCursor().set(1);
        reward_box.field_royaltyAmount().set(royalty_amount);
        self.assertAlgoReservesCovered();
    }

    fn createPercentageDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward_box = self.rewards.box_at(rewardID);
        let cursor = reward_box.field_disbursementCursor().get();
        let end = self.batchEnd(cursor, iterationAmount);
        let actual_amount = reward_box.field_rate().get() - reward_box.field_royaltyAmount().get();
        let qualified_stake = reward_box.field_qualifiedStake().get();
        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;

        let mut id = cursor;
        while id < end {
            if self.entries.exists(id) {
                let entry_box = self.entries.box_at(id);
                if !entry_box.field_disqualified().get() && !entry_box.field_heldOut().get() {
                    let (hi, lo) =
                        ops::mulw(actual_amount, self.entryWeight(entry_box.field_quantity().get()));
                    let individual = wide_div(hi, lo, qualified_stake);
                    allocations.push((entry_box.field_address().get(), individual));
                    sum += individual;
                }
            }
            id += 1;
        }
        self.settleBatch(
            rewardID,
            reward_box.field_activeDisbursementID().get(),
            reward_box.field_asset().get(),
            allocations,
            sum,
            end,
        );
    }

    fn createFlatDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward_box = self.rewards.box_at(rewardID);
        let cursor = reward_box.field_disbursementCursor().get();
        let end = self.batchEnd(cursor, iterationAmount);
        let qualified_stakers = reward_box.field_qualifiedStakers().get();
        let adjusted_amount =
            ((qualified_stakers * reward_box.field_rate().get()) - reward_box.field_royaltyAmount().get())
                / qualified_stakers;
        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;

        let mut id = cursor;
        while id < end {
            if self.entries.exists(id) {
                let entry_box = self.entries.box_at(id);
                if !entry_box.field_disqualified().get() && !entry_box.field_heldOut().get() {
                    allocations.push((entry_box.field_address().get(), adjusted_amount));
                    sum += adjusted_amount;
                }
            }
            id += 1;
        }
        self.settleBatch(
            rewardID,
            reward_box.field_activeDisbursementID().get(),
            reward_box.field_asset().get(),
            allocations,
            sum,
            end,
        );
    }

    fn createEvenDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward_box = self.rewards.box_at(rewardID);
        let cursor = reward_box.field_disbursementCursor().get();
        let end = self.batchEnd(cursor, iterationAmount);
        let amount =
            (reward_box.field_rate().get() - reward_box.field_royaltyAmount().get())
                / reward_box.field_qualifiedStakers().get();
        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;

        let mut id = cursor;
        while id < end {
            if self.entries.exists(id) {
                let entry_box = self.entries.box_at(id);
                if !entry_box.field_disqualified().get() && !entry_box.field_heldOut().get() {
                    allocations.push((entry_box.field_address().get(), amount));
                    sum += amount;
                }
            }
            id += 1;
        }
        self.settleBatch(
            rewardID,
            reward_box.field_activeDisbursementID().get(),
            reward_box.field_asset().get(),
            allocations,
            sum,
            end,
        );
    }

    fn settleBatch(
        &self,
        rewardID: u64,
        disbursementID: u64,
        asset: u64,
        allocations: DynamicArray<UserAllocation>,
        sum: u64,
        end: u64,
    ) {
        self.createRewardAllocations(disbursementID, asset, allocations, sum);
        self.debitBudget(rewardID, asset, sum);
        self.addRoundPaid(rewardID, sum);

        let reward_box = self.rewards.box_at(rewardID);
        if end >= self.entry_id.value() {
            reward_box.field_phase().set(DISBURSEMENT_PHASE_FINALIZATION);
            reward_box.field_disbursementCursor().set(1);
        } else {
            reward_box.field_disbursementCursor().set(end);
        }
    }

    fn createShuffleDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward_box = self.rewards.box_at(rewardID);
        let amount = (reward_box.field_rate().get() - reward_box.field_royaltyAmount().get())
            / reward_box.field_winnerCount().get();
        let tickets = reward_box.field_winningTickets();
        let ticket_count = tickets.len();

        let raffle_cursor = reward_box.field_raffleCursor();
        let mut ticket = raffle_cursor.field_ticket().get();
        let mut range_start = raffle_cursor.field_stake().get();
        let mut disbursed = raffle_cursor.field_disbursed().get();
        let mut id = reward_box.field_disbursementCursor().get();
        let mut steps = 0u64;

        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;
        while steps < iterationAmount && ticket < ticket_count {
            logged_assert!(id < self.entry_id.value(), "errShfx");
            steps += 1;
            if self.entries.exists(id) {
                let entry_box = self.entries.box_at(id);
                if !entry_box.field_disqualified().get() && !entry_box.field_heldOut().get() {
                    let range_end =
                        range_start + self.entryWeight(entry_box.field_quantity().get());
                    if tickets.get_item(ticket) < range_end {
                        allocations.push((entry_box.field_address().get(), amount));
                        sum += amount;
                        disbursed += 1;
                        ticket += 1;
                        id = 1;
                        range_start = 0;
                        continue;
                    }
                    range_start = range_end;
                }
            }
            id += 1;
        }

        let asset = reward_box.field_asset().get();
        self.createRewardAllocations(
            reward_box.field_activeDisbursementID().get(),
            asset,
            allocations,
            sum,
        );
        self.debitBudget(rewardID, asset, sum);
        self.addRoundPaid(rewardID, sum);

        if ticket == ticket_count {
            reward_box.field_phase().set(DISBURSEMENT_PHASE_FINALIZATION);
            reward_box.field_disbursementCursor().set(1);
            let rc = reward_box.field_raffleCursor();
            rc.field_ticket().set(0);
            rc.field_stake().set(0);
            rc.field_disbursed().set(0);
            while tickets.len() > 0 {
                let _ = tickets.pop();
            }
        } else {
            reward_box.field_disbursementCursor().set(id);
            let rc = reward_box.field_raffleCursor();
            rc.field_ticket().set(ticket);
            rc.field_stake().set(range_start);
            rc.field_disbursed().set(disbursed);
        }
    }

    fn checkByID(&self, id: u64, roundStart: u64) -> ObjectC3416591 {
        let poolType = self.r#type.value().as_u64();
        logged_assert!(
            poolType != POOL_STAKING_TYPE_NONE as u64
                && poolType != POOL_STAKING_TYPE_HEARTBEAT as u64,
            "errIptc"
        );
        let entry_box = self.entries.box_at(id);
        if entry_box.field_disqualified().get() {
            return ObjectC3416591 {
                valid: false,
                balance: 0,
            };
        }

        let entry_address = entry_box.field_address().get();
        let entry_asset = entry_box.field_asset().get();
        let entry_quantity = entry_box.field_quantity().get();
        let staking_app = get_akita_app_list(self.akita_dao().value()).staking;
        if poolType == POOL_STAKING_TYPE_SOFT as u64 {
            let (valid, balance): (bool, u64) =
                common::__puya_client_StakingAbi::checkpoint_app_soft_stake(AppId(staking_app), global::current_application_id().0, entry_address, entry_asset)
                    .submit_ret();
            if valid && balance >= entry_quantity {
                return ObjectC3416591 { valid, balance };
            }
        } else {
            let info: (u64, u64, u64, u64) =
                common::__puya_client_StakingAbi::get_info(AppId(staking_app), entry_address, (entry_asset, poolType as u8))
                    .submit_ret();
            let amount = info.0;
            let last_update = info.1;
            let expiration = info.2;
            let still_locked = poolType != POOL_STAKING_TYPE_LOCK as u64
                || expiration > global::latest_timestamp();
            let held_since_round_start =
                roundStart == 0 || last_update < roundStart;
            if amount >= entry_quantity && still_locked {
                if held_since_round_start {
                    return ObjectC3416591 {
                        valid: true,
                        balance: amount,
                    };
                }
                entry_box.field_heldOut().set(true);
                return ObjectC3416591 {
                    valid: false,
                    balance: 0,
                };
            }
        }
        entry_box.field_disqualified().set(true);
        ObjectC3416591 {
            valid: false,
            balance: 0,
        }
    }

    fn getLatestWindowStart(&self, interval: u64) -> u64 {
        let latest = global::latest_timestamp();
        latest - ((latest - self.start_timestamp.value()) % interval)
    }

    fn validWindow(&self, interval: u64, last: u64) -> bool {
        let latest_window_start = self.getLatestWindowStart(interval);
        latest_window_start != global::latest_timestamp() && last < latest_window_start
    }

    fn getStakeValue(&self, id: u64, roundStart: u64) -> ObjectC3416591 {
        let poolType = self.r#type.value().as_u64();
        if poolType == POOL_STAKING_TYPE_NONE as u64 {
            return ObjectC3416591 {
                valid: true,
                balance: 0,
            };
        } else if poolType == POOL_STAKING_TYPE_HEARTBEAT as u64 {
            let entry_box = self.entries.box_at(id);
            let staking_app = get_akita_app_list(self.akita_dao().value()).staking;
            let avg: u64 = AbiCall::new(
                AppId(staking_app),
                SEL_STAKING_GET_HEARTBEAT_AVERAGE(),
            )
            .args((entry_box.field_address().get(), entry_box.field_asset().get(), true))
            .submit_ret::<u64>();
            if avg >= entry_box.field_quantity().get() {
                return ObjectC3416591 {
                    valid: true,
                    balance: avg,
                };
            }
            entry_box.field_disqualified().set(true);
            return ObjectC3416591 {
                valid: false,
                balance: 0,
            };
        }
        self.checkByID(id, roundStart)
    }

    fn createRewards(&self, title: String, timeToUnlock: u64, expiration: u64) -> u64 {
        let rewards_app = get_akita_app_list(self.akita_dao().value()).rewards;
        let rewards_addr = AppId(rewards_app).address();
        let reward_mbr = MIN_DISBURSEMENTS_MBR + (BOX_COST_PER_BYTE * title.as_bytes().len());
        abi_call_pay_ret::<(String, u64, u64, String), u64>(
            AppId(rewards_app),
            SEL_REWARDS_CREATE_DISBURSEMENT(),
            rewards_addr,
            reward_mbr,
            (title, timeToUnlock, expiration, String::empty()),
        )
    }

    fn fundRewardMbrCredits(&self, disbursementID: u64, allocationCount: u64) {
        let rewards_app = get_akita_app_list(self.akita_dao().value()).rewards;
        let rewards_addr = AppId(rewards_app).address();
        let mbr_amount = USER_ALLOCATION_MBR * allocationCount;
        if mbr_amount == 0 {
            return;
        }
        abi_call_pay_void(
            AppId(rewards_app),
            SEL_REWARDS_FUND_MBR_CREDITS(),
            rewards_addr,
            mbr_amount,
            (disbursementID,),
        );
    }

    fn createRewardAllocations(
        &self,
        disbursementID: u64,
        asset: u64,
        allocations: DynamicArray<UserAllocation>,
        sum: u64,
    ) {
        if allocations.len() == 0 {
            return;
        }
        let rewards_app = get_akita_app_list(self.akita_dao().value()).rewards;
        let rewards_addr = AppId(rewards_app).address();
        if asset == 0 {
            abi_call_pay_void(
                AppId(rewards_app),
                SEL_REWARDS_CREATE_USER_ALLOCATIONS(),
                rewards_addr,
                sum,
                (disbursementID, allocations),
            );
        } else {
            abi_call_asset_app_void(
                AppId(rewards_app),
                SEL_REWARDS_CREATE_ASA_USER_ALLOCATIONS(),
                AssetId(asset),
                rewards_addr,
                sum,
                (disbursementID, allocations),
            );
        }
    }

    fn settleDisbursement(&self, rewardID: u64, disbursementID: u64, expiration: u64) {
        let rewards_app = get_akita_app_list(self.akita_dao().value()).rewards;
        let (paid, tracked) = self.round_paid.maybe(rewardID);
        if tracked && paid == 0 {
            common::__puya_client_RewardsAbi::close_disbursement(AppId(rewards_app), disbursementID)
                .submit();
            return;
        }
        let title = self.title.value();
        let rewards_title = title.concat(String::from_str(" - Rewards"));
        common::__puya_client_RewardsAbi::edit_disbursement(AppId(rewards_app), disbursementID, rewards_title, 0u64, global::latest_timestamp() + expiration, String::empty())
            .submit();
        common::__puya_client_RewardsAbi::finalize_disbursement(AppId(rewards_app), disbursementID)
            .submit();
        self.round_rewards.set(disbursementID, rewardID);
    }

    fn closeRound(&self, rewardID: u64) {
        let reward_box = self.rewards.box_at(rewardID);
        reward_box.field_phase().set(DISBURSEMENT_PHASE_IDLE);
        reward_box.field_activeDisbursementID().set(0);
        reward_box.field_activeDisbursementRoundStart().set(0);
        reward_box.field_disbursementCursor().set(1);
        reward_box.field_qualifiedStakers().set(0);
        reward_box.field_qualifiedStake().set(0);
        reward_box.field_royaltyAmount().set(0);
        reward_box.field_vrfFailureCount().set(0);
        let raffle_cursor = reward_box.field_raffleCursor();
        raffle_cursor.field_ticket().set(0);
        raffle_cursor.field_stake().set(0);
        raffle_cursor.field_disbursed().set(0);
        let tickets = reward_box.field_winningTickets();
        while tickets.len() > 0 {
            let _ = tickets.pop();
        }
        if self.round_paid.exists(rewardID) {
            let _ = self.round_paid.delete(rewardID);
        }
        self.releaseRound();
    }

    fn validateReward(&self, reward: AddRewardParams) {
        if reward.distribution == DISTRIBUTION_TYPE_PERCENTAGE {
            logged_assert!(
                self.stake_key.value().address != Address::zero(),
                "errSkyr"
            );
        }
        if self.r#type.value().as_u64() == POOL_STAKING_TYPE_SOFT as u64 {
            logged_assert!(
                reward.distribution != DISTRIBUTION_TYPE_PERCENTAGE
                    && reward.distribution != DISTRIBUTION_TYPE_SHUFFLE,
                "errSvwt"
            );
        }
        if reward.distribution == DISTRIBUTION_TYPE_SHUFFLE {
            logged_assert!(
                reward.winnerCount > 0
                    && reward.rate > reward.winnerCount
                    && reward.winnerCount <= WINNER_COUNT_CAP,
                "errRmgw"
            );
        }
        if reward.distribution == DISTRIBUTION_TYPE_EVEN {
            logged_assert!(
                self.max_entries.value() <= reward.rate,
                "errMegr"
            );
        }
        logged_assert!(
            reward.distribution == DISTRIBUTION_TYPE_PERCENTAGE
                || reward.distribution == DISTRIBUTION_TYPE_FLAT
                || reward.distribution == DISTRIBUTION_TYPE_EVEN
                || reward.distribution == DISTRIBUTION_TYPE_SHUFFLE,
            "errUrrt"
        );
        logged_assert!(reward.rate > 0, "errRmgz");
        logged_assert!(
            reward.interval > 0 && reward.expiration >= MIN_REWARD_EXPIRATION,
            "errIrtm"
        );
    }

    fn entryBoxMbr(&self, gateArgs: GateArgs) -> u64 {
        BOX_COST_PER_BOX
            + (BOX_COST_PER_BYTE
                * (POOL_ENTRIES_FIXED_BYTES + gateArgs.arc4_encode().len()))
    }

    fn getEnterCost(
        &self,
        address: Address,
        entries: DynamicArray<StakeEntry>,
        entryMbr: u64,
        byAddressMbr: u64,
        pairWallet: u64,
    ) -> u64 {
        let count = entries.len();
        let mut total = entryMbr * count;
        if count > 0 && !self.uniques.exists(address) {
            total += POOL_UNIQUES_MBR;
        }
        if count > 0 && pairWallet != 0 && !self.principals.exists(address) {
            total += POOL_PRINCIPALS_MBR;
        }
        let poolType = self.r#type.value().as_u64();
        let mut i = 0u64;
        while i < count {
            let entry = entries.get(i);
            let key = EntryKey {
                address,
                asset: entry.0,
            };
            logged_assert!(
                !self.entries_by_address.exists(key),
                "errEexs"
            );
            total += byAddressMbr;
            if poolType == POOL_STAKING_TYPE_SOFT as u64 {
                total += APP_SOFT_STAKES_MBR;
            }
            i += 1;
        }
        total
    }

    fn exactEnterCost(
        &self,
        address: Address,
        entries: DynamicArray<StakeEntry>,
        gateArgs: GateArgs,
        pairWallet: u64,
    ) -> u64 {
        self.getEnterCost(
            address,
            entries,
            self.entryBoxMbr(gateArgs),
            POOL_ENTRIES_BY_ADDRESS_EXACT_MBR,
            pairWallet,
        )
    }

    fn legacyEnterCost(&self, address: Address, entries: DynamicArray<StakeEntry>) -> u64 {
        if self.gate_id.value() == 0 {
            return self.exactEnterCost(address, entries, DynamicArray::new(), 0);
        }
        let mut pair_wallet = 0u64;
        if entries.len() > 0 && !self.principals.exists(address) {
            pair_wallet = legacy_wallet_of(self.akita_dao().value(), address).0;
        }
        self.getEnterCost(
            address,
            entries,
            POOL_ENTRIES_MBR,
            POOL_ENTRIES_BY_ADDRESS_MBR,
            pair_wallet,
        )
    }

    fn createPoolEntries(
        &self,
        payment: PaymentTxn,
        entries: DynamicArray<StakeEntry>,
        gateArgs: GateArgs,
        pairWallet: u64,
        pairPrincipal: Address,
        kind: u64,
    ) {
        logged_assert!(self.signUpsOpen(), "errSuno");
        self.assertNoOpenRound();
        if self.max_entries.value() != 0 {
            logged_assert!(
                self.liveEntryCount() + entries.len() <= self.max_entries.value(),
                "errPmer"
            );
        }
        assert_plain_payment(payment);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );

        let sender = tx::sender();
        let mut sponsor = 0u64;
        if entries.len() > 0 {
            let payer_record = self.uniques.box_key(sender);
            if self.uniques.exists(sender) {
                logged_assert!(
                    payment.sender() == payer_of(payer_record, sender),
                    "errIpyr"
                );
            } else {
                sponsor = sponsor_cost(payment.sender(), sender);
                record_payer(payer_record, payment.sender(), sender);
            }
        }
        logged_assert!(payment.amount() >= sponsor, "errIpay");
        let paid = payment.amount() - sponsor;

        let mut legacy_charged = false;
        let mut borrows_free_algo = false;
        let mut write_pair = pairWallet != 0 && entries.len() > 0;
        if kind == ENTRY_LEGACY_GATED {
            legacy_charged = true;
            let flat = self.getEnterCost(
                sender,
                entries,
                POOL_ENTRIES_MBR,
                POOL_ENTRIES_BY_ADDRESS_MBR,
                0,
            );
            let pair_due = write_pair && !self.principals.exists(sender);
            if !(pair_due && paid == flat + POOL_PRINCIPALS_MBR) {
                logged_assert!(paid == flat, "errIpay");
                write_pair = write_pair && !pair_due;
            }
            borrows_free_algo = self.entryBoxMbr(gateArgs)
                + POOL_ENTRIES_BY_ADDRESS_EXACT_MBR
                > POOL_ENTRIES_MBR + POOL_ENTRIES_BY_ADDRESS_MBR;
        } else {
            let exact = self.exactEnterCost(sender, entries, gateArgs, pairWallet);
            if paid != exact {
                logged_assert!(
                    kind == ENTRY_UNGATED
                        && paid
                            == self.getEnterCost(
                                sender,
                                entries,
                                POOL_ENTRIES_MBR,
                                POOL_ENTRIES_BY_ADDRESS_MBR,
                                0,
                            ),
                    "errIpay"
                );
                legacy_charged = true;
            }
        }

        if write_pair {
            self.principals.set(
                sender,
                StoredPrincipal {
                    wallet: pairWallet,
                    principal: pairPrincipal,
                },
            );
        }

        let stakeKey = self.stake_key.value();
        let address = stakeKey.address;
        let name = stakeKey.name;
        let staking_app = get_akita_app_list(self.akita_dao().value()).staking;
        let staking_addr = AppId(staking_app).address();
        let poolType = self.r#type.value().as_u64();

        logged_assert!(
            poolType == POOL_STAKING_TYPE_NONE as u64 || address != Address::zero(),
            "errTyrq"
        );

        let mut i = 0u64;
        while i < entries.len() {
            let entry = entries.get(i);
            let asset = entry.0;
            let mut quantity = entry.1;
            let proof = entry.2;
            if poolType == POOL_STAKING_TYPE_NONE as u64 {
                quantity = 1;
            } else {
                logged_assert!(quantity > 0, "errIqty");
                logged_assert!(
                    quantity >= self.minimum_stake_amount.value(),
                    "errQbms"
                );
            }

            if address != Address::zero() {
                let leaf = FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
                    intrinsics::sha256(Bytes::from_u64(asset)),
                ));
                let meta_app = get_akita_app_list(self.akita_dao().value()).metaMerkles;
                let verified: bool = common::__puya_client_MetaAbi::verify(AppId(meta_app), address, name, leaf, proof, MERKLE_TREE_TYPE_ASSET)
                    .submit_ret();
                logged_assert!(verified, "errFsvf");
            }

            if poolType == POOL_STAKING_TYPE_HEARTBEAT as u64 {
                let mut balance = 0u64;
                let mut opted_in = false;
                if asset != 0 {
                    let (bal, ok) = AssetId(asset).balance_maybe(sender);
                    balance = bal;
                    opted_in = ok;
                } else {
                    opted_in = true;
                    balance = sender.balance();
                }
                logged_assert!(
                    opted_in && balance >= quantity,
                    "errUblo"
                );
            }

            let a_key = EntryKey {
                address: sender,
                asset,
            };
            logged_assert!(
                !self.entries_by_address.exists(a_key),
                "errEexs"
            );

            if poolType == POOL_STAKING_TYPE_SOFT as u64 {
                abi_call_pay_void(
                    AppId(staking_app),
                    SEL_STAKING_COMMIT_APP_SOFT_STAKE(),
                    staking_addr,
                    APP_SOFT_STAKES_MBR,
                    (sender, asset, quantity, true),
                );
            } else if poolType != POOL_STAKING_TYPE_NONE as u64
                && poolType != POOL_STAKING_TYPE_HEARTBEAT as u64
            {
                let stake_info: (u64, u64, u64, u64) =
                    common::__puya_client_StakingAbi::get_info(AppId(staking_app), sender, (asset, poolType as u8))
                        .submit_ret();
                logged_assert!(stake_info.0 >= quantity, "errUslo");
            }

            let entry_id = self.newEntryID();
            self.live_entries.set(self.liveEntryCount() + 1);
            self.entries.set(
                entry_id,
                EntryData {
                    address: sender,
                    asset,
                    quantity,
                    gateArgs,
                    disqualified: false,
                    legacyCharged: legacy_charged,
                    heldOut: false,
                },
            );
            self.entries_by_address.set(a_key, entry_id);
            let (count, entered) = self.uniques.maybe(sender);
            self.uniques.set(sender, if entered { count + 1 } else { 1 });
            i += 1;
        }

        if borrows_free_algo {
            self.assertAlgoReservesCovered();
        }
    }

    fn mkReward(
        reward: AddRewardParams,
    ) -> Reward {
        Reward {
            asset: reward.asset,
            distribution: reward.distribution,
            rate: reward.rate,
            expiration: reward.expiration,
            interval: reward.interval,
            qualifiedStakers: 0,
            qualifiedStake: 0,
            royaltyAmount: 0,
            winnerCount: reward.winnerCount,
            winningTickets: DynamicArray::new(),
            raffleCursor: RaffleCursor {
                ticket: 0,
                stake: 0,
                disbursed: 0,
            },
            vrfFailureCount: 0,
            phase: DISBURSEMENT_PHASE_IDLE,
            disbursementCursor: 1,
            activeDisbursementID: 0,
            activeDisbursementRoundStart: 0,
            lastDisbursementTimestamp: 0,
        }
    }

    fn drawRound(&self) -> u64 {
        let r = global::round();
        (r + DRAW_DELAY_ROUNDS + BEACON_ROUND_INTERVAL - 1)
            / BEACON_ROUND_INTERVAL
            * BEACON_ROUND_INTERVAL
    }

    // ========================================================================
    // Life cycle methods
    // ========================================================================

    #[puya_sdk::method(create = "require")]
    pub fn create(
        &self,
        title: String,
        r#type: u8,
        creator: Address,
        funder: FunderInfo,
        marketplace: Address,
        stakeKey: RootKey,
        minimumStakeAmount: u64,
        allowLateSignups: bool,
        gateID: u64,
        maxEntries: u64,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.signup_timestamp.set(0);
        self.allow_late_signups.set(false);
        self.start_timestamp.set(0);
        self.end_timestamp.set(0);
        self.entry_id.set(1);
        self.live_entries.set(0);
        self.reward_id.set(1);

        self.status.set(arc4::UInt8::from_u64(POOL_STATUS_DRAFT as u64));
        self.title.set(title);
        self.r#type.set(arc4::UInt8::from_u64(r#type as u64));
        self.creator.set(creator);
        self.funder.set(funder);
        self.marketplace.set(marketplace);
        self.stake_key.set(stakeKey);
        self.minimum_stake_amount.set(minimumStakeAmount);
        self.allow_late_signups.set(allowLateSignups);
        self.gate_id.set(gateID);
        self.max_entries.set(maxEntries);
        self.salt
            .set(FixedBytes::<32>::from_bytes_unchecked(tx::tx_id()));
        self.principal_version.set(POOL_PRINCIPAL_VERSION);
        self.akita_dao().set(akitaDAO);
        self.akita_dao_escrow().set(akitaDAOEscrow);
    }

    #[puya_sdk::method]
    pub fn init(&self, akitaRoyalty: u64) {
        logged_assert!(
            global::caller_application_address() == global::creator_address(),
            "errFoin"
        );
        self.akita_royalty.set(akitaRoyalty);
    }

    #[puya_sdk::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self, caller: Address) {
        logged_assert!(
            tx::sender() == global::creator_address(),
            "errFode"
        );
        logged_assert!(caller == self.creator.value(), "errCode");
        logged_assert!(
            self.status.value().as_u64() == POOL_STATUS_DRAFT as u64 || self.isEnded(),
            "errPnde"
        );
        self.assertNoOpenRound();
        logged_assert!(self.committedOf(0) == 0, "errAcmt");

        let self_addr = global::current_application_address();
        let balance = self_addr.balance();
        let min_balance = self_addr.min_balance();
        if balance > min_balance {
            AbiPayment::new(self.creator.value(), balance - min_balance).submit();
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    // ========================================================================
    // Pool methods
    // ========================================================================

    #[puya_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        let mut optin_mbr = global::asset_opt_in_min_balance();
        let escrow = self.akita_dao_escrow().value();
        let escrow_addr = AppId(escrow.app).address();
        if !is_opted_in(escrow_addr, asset) {
            let count = split_opt_in_count(self.akita_dao().value(), escrow_addr, asset);
            optin_mbr += global::asset_opt_in_min_balance() * count;
        }
        let rewards_mbr = rewards_mbr(WINNER_COUNT_CAP) * 2;
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount() == optin_mbr + rewards_mbr,
            "errIpay"
        );
        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();
        self.optAkitaEscrowInAndSend(asset, 0);
    }

    fn optAkitaEscrowInAndSend(&self, asset: u64, amount: u64) -> u64 {
        opt_akita_escrow_in_and_send(
            self.akita_dao().value(),
            self.akita_dao_escrow().value(),
            asset,
            amount,
        )
    }

    #[puya_sdk::method]
    pub fn closeOutAsset(&self, asset: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        self.assertDraftOrEnded();
        self.assertNoOpenRound();
        logged_assert!(self.committedOf(asset) == 0, "errAcmt");
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(self.creator.value());
        itxn::field_asset_amount(0);
        itxn::field_asset_close_to(self.creator.value());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn addReward(&self, payment: PaymentTxn, reward: AddRewardParams) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        let is_algo = tx::application_args(0) == SEL_ADD_REWARD();
        if is_algo {
            logged_assert!(reward.asset == 0, "errNalg");
        }
        self.validateReward(reward);
        assert_plain_payment(payment);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        let sponsor = sponsor_cost(payment.sender(), tx::sender());
        let box_mbr = rewards_mbr(reward.winnerCount);
        logged_assert!(
            payment.amount() >= box_mbr + sponsor,
            "errIpay"
        );
        let algo_cost = self.addRewardCost(reward.winnerCount, reward.asset) + sponsor;
        if is_algo {
            logged_assert!(payment.amount() >= algo_cost, "errIpay");
        }
        let id = self.newRewardID();
        let key = self.rewards.box_key(id);
        record_payer(key, payment.sender(), tx::sender());
        self.rewards.set(id, Self::mkReward(reward));
        let credit = if is_algo {
            payment.amount() - algo_cost
        } else {
            0
        };
        self.creditBudget(id, reward.asset, credit);
        self.assertAlgoReservesCovered();
    }

    #[puya_sdk::method]
    pub fn addRewardAsa(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        reward: AddRewardParams,
    ) {
        assert_safe_asset_transfer(assetXfer, tx::sender());
        logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.xfer_asset().id() == reward.asset,
            "errIxfr"
        );
        logged_assert!(assetXfer.asset_amount() > 0, "errIxfr");
        self.addReward(payment, reward);
        self.creditBudget(
            self.reward_id.value() - 1,
            reward.asset,
            assetXfer.asset_amount(),
        );
    }

    #[puya_sdk::method]
    pub fn assignBudget(&self, rewardID: u64, amount: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let asset = self.rewards.box_at(rewardID).field_asset().get();
        logged_assert!(
            self.freeFunds(asset) >= amount,
            "errNefd"
        );
        self.creditBudget(rewardID, asset, amount);
    }

    #[puya_sdk::method]
    pub fn withdrawReward(&self, rewardID: u64, amount: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        self.assertDraftOrEnded();
        let reward_box = self.rewards.box_at(rewardID);
        logged_assert!(
            reward_box.field_phase().get() == DISBURSEMENT_PHASE_IDLE,
            "errRaid"
        );
        let asset = reward_box.field_asset().get();
        self.debitBudget(rewardID, asset, amount);
        self.payOut(self.creator.value(), asset, amount);
    }

    #[puya_sdk::method]
    pub fn closeReward(&self, rewardID: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        self.assertDraftOrEnded();
        logged_assert!(
            self.rewards.box_at(rewardID).field_phase().get() == DISBURSEMENT_PHASE_IDLE,
            "errRaid"
        );
        logged_assert!(self.budgetOf(rewardID) == 0, "errRbud");

        let self_addr = global::current_application_address();
        let min_before = self_addr.min_balance();
        let _ = self.rewards.delete(rewardID);
        if self.budgets.exists(rewardID) {
            let _ = self.budgets.delete(rewardID);
        }
        let freed = min_before - self_addr.min_balance();
        let key = self.rewards.box_key(rewardID);
        let (receiver, amount) = release_deposit(key, self.creator.value(), freed);
        self.payOut(receiver, 0, amount);
    }

    #[puya_sdk::method]
    pub fn finalize(
        &self,
        signupTimestamp: u64,
        startTimestamp: u64,
        endTimestamp: u64,
    ) {
        logged_assert!(tx::sender() == self.creator.value(), "errCofz");
        logged_assert!(
            self.status.value().as_u64() == POOL_STATUS_DRAFT as u64,
            "errPmbd"
        );
        let latest = global::latest_timestamp();
        logged_assert!(
            signupTimestamp > latest
                || (signupTimestamp == 0 && self.allow_late_signups.value()),
            "errIsut"
        );
        let mut start = startTimestamp;
        if start != 0 {
            logged_assert!(start > latest, "errIstt");
        }
        if start == 0 {
            logged_assert!(
                signupTimestamp == 0 && self.allow_late_signups.value(),
                "errIszl"
            );
            start = latest;
        }
        if endTimestamp != 0 {
            logged_assert!(
                endTimestamp > (start + 10),
                "errIett"
            );
        }
        self.signup_timestamp.set(signupTimestamp);
        self.start_timestamp.set(start);
        self.end_timestamp.set(endTimestamp);
        self.status.set(arc4::UInt8::from_u64(POOL_STATUS_FINAL as u64));
    }

    #[puya_sdk::method]
    pub fn endPool(&self) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(
            self.status.value().as_u64() == POOL_STATUS_FINAL as u64,
            "errPmbd"
        );
        logged_assert!(self.end_timestamp.value() == 0, "errIett");
        self.end_timestamp
            .set(global::latest_timestamp() + END_POOL_GRACE_PERIOD);
    }

    #[puya_sdk::method(name = "gatedEnter")]
    pub fn hintedGatedEnter(
        &self,
        payment: PaymentTxn,
        gateTxn: AppCallTxn,
        entries: DynamicArray<StakeEntry>,
        wallet: u64,
    ) {
        let p = principal_of(self.akita_dao().value(), wallet);
        logged_assert!(self.gate_id.value() != 0, "errGins");
        let ctx: GateCtx = (p.principal, p.wallet, p.spender);
        logged_assert!(
            gate_check_ctx(gateTxn, self.akita_dao().value(), ctx, self.gate_id.value()),
            "errFgte"
        );
        self.createPoolEntries(
            payment,
            entries,
            get_gate_args(gateTxn),
            p.wallet,
            p.principal,
            ENTRY_HINTED,
        );
    }

    #[puya_sdk::method(name = "gatedEnter")]
    pub fn gatedEnter(
        &self,
        payment: PaymentTxn,
        gateTxn: AppCallTxn,
        entries: DynamicArray<StakeEntry>,
    ) {
        let wallet = legacy_wallet_of(self.akita_dao().value(), tx::sender());
        let origin = legacy_origin_or_txn_sender(wallet);
        logged_assert!(self.gate_id.value() != 0, "errGins");
        logged_assert!(
            gate_check(gateTxn, self.akita_dao().value(), origin, self.gate_id.value()),
            "errFgte"
        );
        self.createPoolEntries(
            payment,
            entries,
            get_gate_args(gateTxn),
            wallet.0,
            origin,
            ENTRY_LEGACY_GATED,
        );
    }

    #[puya_sdk::method]
    pub fn enter(&self, payment: PaymentTxn, entries: DynamicArray<StakeEntry>) {
        logged_assert!(self.gate_id.value() == 0, "errGist");
        self.createPoolEntries(
            payment,
            entries,
            DynamicArray::new(),
            0,
            tx::sender(),
            ENTRY_UNGATED,
        );
    }

    #[puya_sdk::method]
    pub fn removeEntry(&self, address: Address, asset: u64) {
        self.assertNoOpenRound();
        logged_assert!(
            tx::sender() == address || self.isEnded(),
            "errNent"
        );
        let key = EntryKey { address, asset };
        logged_assert!(self.entries_by_address.exists(key), "errEnfd");
        let id = self.entries_by_address.get(key);

        let mut refund = POOL_ENTRIES_MBR + POOL_ENTRIES_BY_ADDRESS_MBR;
        let _ = self.entries_by_address.delete(key);
        if self.entries.exists(id) {
            if !self.entries.box_at(id).field_legacyCharged().get() {
                refund = BOX_COST_PER_BOX
                    + (BOX_COST_PER_BYTE * (1 + 8 + self.entries.length(id)))
                    + POOL_ENTRIES_BY_ADDRESS_EXACT_MBR;
            }
            let _ = self.entries.delete(id);
            let live = self.liveEntryCount();
            if live > 0 {
                self.live_entries.set(live - 1);
            }
        }

        let (count, entered) = self.uniques.maybe(address);
        let mut last = false;
        if entered {
            if count > 1 {
                self.uniques.set(address, count - 1);
            } else {
                last = true;
                let _ = self.uniques.delete(address);
                refund += POOL_UNIQUES_MBR;
                if self.principals.exists(address) {
                    let _ = self.principals.delete(address);
                    refund += POOL_PRINCIPALS_MBR;
                }
            }
        }

        if self.r#type.value().as_u64() == POOL_STAKING_TYPE_SOFT as u64 {
            let staking = get_akita_app_list(self.akita_dao().value()).staking;
            common::__puya_client_StakingAbi::reclaim_app_stake(AppId(staking), address, asset)
                .submit();
            refund += APP_SOFT_STAKES_MBR;
        }

        let payer_record = self.uniques.box_key(address);
        let mut receiver = address;
        if last {
            let (r, amount) = release_deposit(payer_record, address, refund);
            receiver = r;
            refund = amount;
        } else {
            let payer = payer_of(payer_record, address);
            if can_receive_algo(payer, refund) {
                receiver = payer;
            }
        }
        if !can_receive_algo(receiver, refund) {
            return;
        }
        AbiPayment::new(receiver, refund).submit();
    }

    #[puya_sdk::method]
    pub fn startDisbursement(&self, rewardID: u64) {
        logged_assert!(self.isLive(), "errPnlv");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward_box = self.rewards.box_at(rewardID);
        logged_assert!(
            reward_box.field_phase().get() == DISBURSEMENT_PHASE_IDLE,
            "errRaid"
        );
        logged_assert!(
            self.validWindow(
                reward_box.field_interval().get(),
                reward_box.field_lastDisbursementTimestamp().get(),
            ),
            "errDwno"
        );
        self.assertNoOpenRound();

        reward_box.field_qualifiedStakers().set(0);
        reward_box.field_qualifiedStake().set(0);
        reward_box.field_royaltyAmount().set(0);
        reward_box.field_phase().set(DISBURSEMENT_PHASE_PREPARATION);
        reward_box.field_disbursementCursor().set(1);
        reward_box.field_activeDisbursementID().set(0);
        reward_box.field_activeDisbursementRoundStart().set(0);
        reward_box
            .field_lastDisbursementTimestamp()
            .set(global::latest_timestamp());
        self.openRound();
        self.assertAlgoReservesCovered();
    }

    #[puya_sdk::method]
    pub fn raffle(&self, rewardID: u64) {
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward_box = self.rewards.box_at(rewardID);
        logged_assert!(
            reward_box.field_distribution().get() == DISTRIBUTION_TYPE_SHUFFLE,
            "errNshf"
        );
        logged_assert!(
            reward_box.field_phase().get() == DISBURSEMENT_PHASE_ALLOCATION,
            "errIdph"
        );
        let tickets_view = reward_box.field_winningTickets();
        logged_assert!(
            tickets_view.len() == 0,
            "errWtae"
        );
        let qualified_stake = reward_box.field_qualifiedStake().get();
        let winner_count = reward_box.field_winnerCount().get();
        let round_start = reward_box.field_activeDisbursementRoundStart().get();

        if qualified_stake < 2 {
            let mut tickets = DynamicArray::<u64>::new();
            let mut i = 0u64;
            while i < winner_count {
                tickets.push(0);
                i += 1;
            }
            reward_box.field_winningTickets().extend(tickets);
            return;
        }

        logged_assert!(
            global::round() >= round_start + BEACON_LAG_ROUNDS,
            "errBnrd"
        );
        let beacon_app = get_other_app_list(self.akita_dao().value()).vrfBeacon;
        let seed: Bytes = common::__puya_client_BeaconAbi::get(AppId(beacon_app), round_start, self.salt.value().as_bytes())
            .submit_ret();
        if seed.len() == 0 {
            logged_assert!(
                global::round() >= round_start + BEACON_MAX_WAIT_ROUNDS,
                "errBnrd"
            );
            let rewards_app = get_akita_app_list(self.akita_dao().value()).rewards;
            common::__puya_client_RewardsAbi::close_disbursement(AppId(rewards_app), reward_box.field_activeDisbursementID().get())
                .submit();
            self.closeRound(rewardID);
            return;
        }
        let rng_state = pcg64_init(seed.extract(0, 16));
        let (_state, rng_result) = pcg64_random(
            rng_state,
            0,
            qualified_stake,
            winner_count,
        );
        reward_box.field_winningTickets().extend(rng_result);
        reward_box.field_vrfFailureCount().set(0);
    }

    #[puya_sdk::method]
    pub fn disburseRewards(&self, rewardID: u64, iterationAmount: u64) {
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward_box = self.rewards.box_at(rewardID);
        let phase = reward_box.field_phase().get();
        if phase != DISBURSEMENT_PHASE_PREPARATION {
            logged_assert!(
                phase == DISBURSEMENT_PHASE_ALLOCATION,
                "errNrtd"
            );
        }
        if phase == DISBURSEMENT_PHASE_PREPARATION {
            self.processPreparationPhase(rewardID, iterationAmount);
        } else {
            match reward_box.field_distribution().get() {
                DISTRIBUTION_TYPE_PERCENTAGE => {
                    self.createPercentageDisbursement(rewardID, iterationAmount);
                }
                DISTRIBUTION_TYPE_FLAT => {
                    self.createFlatDisbursement(rewardID, iterationAmount);
                }
                DISTRIBUTION_TYPE_EVEN => {
                    self.createEvenDisbursement(rewardID, iterationAmount);
                }
                DISTRIBUTION_TYPE_SHUFFLE => {
                    if reward_box.field_winningTickets().len() == 0 {
                        self.raffle(rewardID);
                    } else {
                        self.createShuffleDisbursement(rewardID, iterationAmount);
                    }
                }
                _ => {
                    logged_assert!(false, "errUrrt");
                }
            }
        }
    }

    #[puya_sdk::method]
    pub fn finalizeDistribution(&self, rewardID: u64) {
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward_box = self.rewards.box_at(rewardID);
        logged_assert!(
            reward_box.field_phase().get() == DISBURSEMENT_PHASE_FINALIZATION,
            "errDnrf"
        );
        self.settleDisbursement(
            rewardID,
            reward_box.field_activeDisbursementID().get(),
            reward_box.field_expiration().get(),
        );
        self.closeRound(rewardID);
        self.assertAlgoReservesCovered();
    }

    #[puya_sdk::method]
    pub fn abortRound(&self, rewardID: u64, mode: u64) {
        let dao = self.akita_dao().value();
        let dao_wallet = get_akita_dao_wallet(dao);
        let dao_wallet_addr = AppId(dao_wallet).address();
        logged_assert!(
            tx::sender() == self.creator.value() || tx::sender() == dao_wallet_addr,
            "errAbrt"
        );
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward_box = self.rewards.box_at(rewardID);
        let phase = reward_box.field_phase().get();
        logged_assert!(
            phase != DISBURSEMENT_PHASE_IDLE,
            "errIdph"
        );
        if reward_box.field_distribution().get() == DISTRIBUTION_TYPE_SHUFFLE
            && phase == DISBURSEMENT_PHASE_ALLOCATION
            && tx::sender() != dao_wallet_addr
        {
            logged_assert!(
                global::round() < reward_box.field_activeDisbursementRoundStart().get(),
                "errAbrt"
            );
        }
        let active_id = reward_box.field_activeDisbursementID().get();
        if active_id != 0 && mode != ABORT_LEAVE {
            let rewards_app = get_akita_app_list(dao).rewards;
            if mode == ABORT_FINALIZE {
                let title = self.title.value();
                let rewards_title = title.concat(String::from_str(" - Rewards"));
                common::__puya_client_RewardsAbi::edit_disbursement(AppId(rewards_app), active_id, rewards_title, 0u64, global::latest_timestamp() + reward_box.field_expiration().get(), String::empty())
                    .submit();
                common::__puya_client_RewardsAbi::finalize_disbursement(AppId(rewards_app), active_id)
                    .submit();
                self.round_rewards
                    .set(active_id, rewardID);
            } else {
                logged_assert!(mode == ABORT_CLOSE, "errIdph");
                common::__puya_client_RewardsAbi::close_disbursement(AppId(rewards_app), active_id)
                    .submit();
            }
        }
        self.closeRound(rewardID);
    }

    #[puya_sdk::method]
    pub fn reclaimRound(
        &self,
        disbursementID: u64,
        reclaims: DynamicArray<AllocationReclaimDetails>,
        close: bool,
    ) {
        logged_assert!(
            self.round_rewards.exists(disbursementID),
            "errRnfd"
        );
        let rewardID = self.round_rewards.get(disbursementID);
        let rewards_app = get_akita_app_list(self.akita_dao().value()).rewards;

        if reclaims.len() > 0 {
            let mut asset = 0u64;
            let mut reward_exists = false;
            if self.rewards.exists(rewardID) {
                asset = self.rewards.box_at(rewardID).field_asset().get();
                reward_exists = true;
            }
            let self_addr = global::current_application_address();
            let before = if asset == 0 {
                self_addr.balance()
            } else {
                intrinsics::asset_holding_balance(self_addr, AssetId(asset)).0
            };
            common::__puya_client_RewardsAbi::reclaim_rewards(AppId(rewards_app), disbursementID, reclaims)
                .submit();
            let after = if asset == 0 {
                self_addr.balance()
            } else {
                intrinsics::asset_holding_balance(self_addr, AssetId(asset)).0
            };
            if reward_exists && after > before {
                self.creditBudget(rewardID, asset, after - before);
            }
        }

        if close {
            common::__puya_client_RewardsAbi::close_disbursement(AppId(rewards_app), disbursementID)
                .submit();
            let _ = self.round_rewards.delete(disbursementID);
        }
    }

    #[puya_sdk::method]
    pub fn check(&self, address: Address, asset: u64) -> ObjectC3416591 {
        self.assertNoOpenRound();
        let key = EntryKey { address, asset };
        let id = self.entries_by_address.get(key);
        self.checkByID(id, 0)
    }

    #[puya_sdk::method]
    pub fn gateCheck(&self, address: Address, asset: u64) {
        logged_assert!(self.gate_id.value() != 0, "errGins");
        self.assertNoOpenRound();
        let key = EntryKey { address, asset };
        let id = self.entries_by_address.get(key);

        let mut ctx: GateCtx = (address, 0, address);
        if self.principals.exists(address) {
            let pair = self.principals.get(address);
            ctx = (
                at_rest_principal_of(
                    self.akita_dao().value(),
                    address,
                    pair.wallet,
                    pair.principal,
                ),
                if owns_at_rest_of(self.akita_dao().value(), pair.wallet, address) {
                    pair.wallet
                } else {
                    0
                },
                address,
            );
        } else if self.entries.box_at(id).field_legacyCharged().get() {
            let wallet = legacy_wallet_of(self.akita_dao().value(), address);
            if wallet.0 != 0 && owns_at_rest_of(self.akita_dao().value(), wallet.0, address) {
                ctx = (
                    at_rest_principal_of(
                        self.akita_dao().value(),
                        address,
                        wallet.0,
                        AppId(wallet.0).address(),
                    ),
                    wallet.0,
                    address,
                );
            }
        }
        let gate_app = get_akita_app_list(self.akita_dao().value()).gate;
        let entry = self.entries.get(id);
        let passes: bool = common::__puya_client_GateAbi::check_for(AppId(gate_app), ctx, self.gate_id.value(), entry.gateArgs)
            .submit_ret();
        if !passes {
            self.entries.box_at(id).field_disqualified().set(true);
        }
    }

    // ========================================================================
    // Read only methods
    // ========================================================================

    #[puya_sdk::method(readonly, name = "enterCost")]
    pub fn hintedEnterCost(
        &self,
        address: Address,
        entries: DynamicArray<StakeEntry>,
        args: GateArgs,
        wallet: u64,
    ) -> u64 {
        if self.gate_id.value() == 0 {
            return self.exactEnterCost(address, entries, DynamicArray::new(), 0);
        }
        self.exactEnterCost(address, entries, args, wallet)
    }

    #[puya_sdk::method(readonly)]
    pub fn enterCost(
        &self,
        address: Address,
        entries: DynamicArray<StakeEntry>,
    ) -> u64 {
        self.legacyEnterCost(address, entries)
    }

    #[puya_sdk::method(readonly)]
    pub fn optInCost(&self, asset: u64) -> u64 {
        let escrow = self.akita_dao_escrow().value();
        let count = split_opt_in_count(
            self.akita_dao().value(),
            AppId(escrow.app).address(),
            asset,
        );
        (global::asset_opt_in_min_balance() * (1 + count))
            + (rewards_mbr(WINNER_COUNT_CAP) * 2)
    }

    #[puya_sdk::method(readonly)]
    pub fn addRewardCost(&self, winnerCount: u64, asset: u64) -> u64 {
        rewards_mbr(winnerCount)
            + POOL_UINT64_BOXMAP_MBR
            + if self.committed.exists(asset) {
                0
            } else {
                POOL_UINT64_BOXMAP_MBR
            }
    }

    #[puya_sdk::method(readonly)]
    pub fn getRewardBudget(&self, rewardID: u64) -> u64 {
        self.budgetOf(rewardID)
    }

    #[puya_sdk::method(readonly)]
    pub fn getFreeFunds(&self, asset: u64) -> u64 {
        self.freeFunds(asset)
    }

    #[puya_sdk::method(readonly)]
    pub fn getOpenRounds(&self) -> u64 {
        self.openRounds()
    }

    #[puya_sdk::method(readonly)]
    pub fn signUpsOpen(&self) -> bool {
        let latest = global::latest_timestamp();
        let end = self.end_timestamp.value();
        let signup = self.signup_timestamp.value();
        let start = self.start_timestamp.value();
        self.status.value().as_u64() != POOL_STATUS_DRAFT as u64
            && (latest <= end || end == 0)
            && ((latest >= signup && latest < start)
                || (self.allow_late_signups.value() && latest >= start))
    }

    #[puya_sdk::method(readonly)]
    pub fn isLive(&self) -> bool {
        let latest = global::latest_timestamp();
        let start = self.start_timestamp.value();
        let end = self.end_timestamp.value();
        self.status.value().as_u64() != POOL_STATUS_DRAFT as u64
            && latest >= start
            && (latest <= end || end == 0)
    }

    #[puya_sdk::method(readonly)]
    pub fn isEntered(&self, address: Address) -> bool {
        self.uniques.exists(address)
    }

    #[puya_sdk::method(readonly)]
    pub fn getStoredPrincipal(&self, address: Address) -> StoredPrincipal {
        if !self.principals.exists(address) {
            return StoredPrincipal {
                wallet: 0,
                principal: address,
            };
        }
        self.principals.get(address)
    }

    #[puya_sdk::method(readonly)]
    pub fn getState(&self) -> StakingPoolState {
        StakingPoolState {
            status: self.status.value().as_u64() as u8,
            title: self.title.value(),
            r#type: self.r#type.value().as_u64() as u8,
            signupTimestamp: self.signup_timestamp.value(),
            startTimestamp: self.start_timestamp.value(),
            allowLateSignups: self.allow_late_signups.value(),
            endTimestamp: self.end_timestamp.value(),
            maxEntries: self.max_entries.value(),
            entryCount: self.entry_id.value() - 1,
            rewardCount: self.reward_id.value() - 1,
            stakeKey: self.stake_key.value(),
            minimumStakeAmount: self.minimum_stake_amount.value(),
            gateID: self.gate_id.value(),
            creator: self.creator.value(),
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn mbr(&self, winningTickets: u64) -> StakingPoolMBRData {
        StakingPoolMBRData {
            entries: POOL_ENTRIES_BASE_MBR,
            uniques: POOL_UNIQUES_MBR,
            entriesByAddress: POOL_ENTRIES_BY_ADDRESS_EXACT_MBR,
            rewards: rewards_mbr(winningTickets),
            disbursements: POOL_DISBURSEMENT_SMBR,
        }
    }

}

impl FeeGeneratorBase for StakingPool {}
impl AkitaBase for StakingPool {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaStakingPoolAbi {
    #[puya_sdk::method(name = "addReward")]
    fn add_reward(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: (u64, u8, u64, u64, u64, u64));
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaStakingPoolAbiMarker;
impl AkitaStakingPoolAbi for AkitaStakingPoolAbiMarker {}

