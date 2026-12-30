//! Port of Akita's `StakingPool`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/staking-pool/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, Arc4Codec};
use avm_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, TransactionBase};
use avm_sdk::{
    Address, AppId, AssetId, Box, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState, String,
    TxnType, assert, global, intrinsics, itxn, logged_assert, ops, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const SEL_ADD_REWARD: &[u8; 4] =
    selector!("addReward(pay,(uint64,uint8,uint64,uint64,uint64,uint64))void");

#[avm_sdk::contract(
    name = "StakingPool",
    state_totals(global_uints = 14, global_bytes = 10, local_uints = 0, local_bytes = 0)
)]
pub struct StakingPool {
    #[state(key = "status")]
    status: GlobalState<arc4::UInt8>,
    #[state(key = "title")]
    title: GlobalState<String>,
    #[state(key = "type")]
    r#type: GlobalState<arc4::UInt8>,
    #[state(key = "signup_timestamp")]
    signupTimestamp: GlobalState<u64>,
    #[state(key = "allow_late_signups")]
    allowLateSignups: GlobalState<bool>,
    #[state(key = "start_timestamp")]
    startTimestamp: GlobalState<u64>,
    #[state(key = "end_timestamp")]
    endTimestamp: GlobalState<u64>,
    #[state(key = "max_entries")]
    maxEntries: GlobalState<u64>,
    #[state(key = "entry_count")]
    entryID: GlobalState<u64>,
    #[state(key = "live_entries")]
    liveEntries: GlobalState<u64>,
    #[state(key = "reward_count")]
    rewardID: GlobalState<u64>,
    #[state(key = "stake_key")]
    stakeKey: GlobalState<RootKey>,
    #[state(key = "minimum_stake_amount")]
    minimumStakeAmount: GlobalState<u64>,
    #[state(key = "gate_id")]
    gateID: GlobalState<u64>,
    #[state(key = "creator")]
    creator: GlobalState<Address>,
    #[state(key = "marketplace")]
    marketplace: GlobalState<Address>,
    #[state(key = "marketplace_royalties")]
    marketplaceRoyalties: GlobalState<u64>,
    #[state(key = "akita_royalty")]
    akitaRoyalty: GlobalState<u64>,
    #[state(key = "salt")]
    salt: GlobalState<FixedBytes<32>>,
    #[state(key = "pv")]
    principalVersion: GlobalState<u64>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "funder")]
    funder: GlobalState<FunderInfo>,

    #[state(key_prefix = "e")]
    entries: BoxMap<u64, EntryData>,
    #[state(key_prefix = "u")]
    uniques: BoxMap<Address, u64>,
    #[state(key_prefix = "a")]
    entriesByAddress: BoxMap<EntryKey, u64>,
    #[state(key_prefix = "r")]
    rewards: BoxMap<u64, Reward>,
    #[state(key_prefix = "d")]
    disbursements: BoxMap<u64, FixedBytes<0>>,
    #[state(key = "x")]
    activeRounds: Box<u64>,
    #[state(key_prefix = "b")]
    budgets: BoxMap<u64, u64>,
    #[state(key_prefix = "c")]
    committed: BoxMap<u64, u64>,
    #[state(key_prefix = "p")]
    roundPaid: BoxMap<u64, u64>,
    #[state(key_prefix = "w")]
    roundRewards: BoxMap<u64, u64>,
    #[state(key_prefix = "i")]
    principals: BoxMap<Address, StoredPrincipal>,
}

#[avm_sdk::contract(name = "StakingPool")]
impl StakingPool {
    // ========================================================================
    // Private helpers
    // ========================================================================

    fn liveEntryCount(&self) -> u64 {
        let (value, exists) = self.liveEntries.maybe();
        if exists { value } else { 0 }
    }

    fn newEntryID(&self) -> u64 {
        let id = self.entryID.value();
        self.entryID.set(id + 1);
        id
    }

    fn newRewardID(&self) -> u64 {
        let id = self.rewardID.value();
        self.rewardID.set(id + 1);
        id
    }

    fn openRounds(&self) -> u64 {
        let (n, exists) = self.activeRounds.maybe();
        if exists { n } else { 0 }
    }

    fn assertNoOpenRound(&self) {
        logged_assert!(self.openRounds() == 0, "errRopn");
    }

    fn openRound(&self) {
        self.activeRounds.set(self.openRounds() + 1);
    }

    fn releaseRound(&self) {
        let n = self.openRounds();
        if n > 1 {
            self.activeRounds.set(n - 1);
        } else if n == 1 {
            let _ = self.activeRounds.delete();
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
        let (paid, tracked) = self.roundPaid.maybe(rewardID);
        if tracked {
            self.roundPaid.set(rewardID, paid + amount);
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
        let end = self.endTimestamp.value();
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
            itxn::pay(receiver, amount);
        } else {
            itxn::asset_transfer(AssetId(asset), receiver, amount);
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
        amount = calc_percent(amount, self.akitaRoyalty.value());
        if amount == 0 {
            return 0;
        }
        let escrow = self.akitaDAOEscrow.value();
        let escrow_addr = AppId(escrow.app).address();
        if asset == 0 {
            itxn::pay(escrow_addr, amount);
        } else {
            logged_assert!(is_opted_in(escrow_addr, asset), "errDnoi");
            itxn::asset_transfer(AssetId(asset), escrow_addr, amount);
        }
        amount
    }

    fn batchEnd(&self, cursor: u64, iterationAmount: u64) -> u64 {
        let end = cursor + iterationAmount;
        let entry_id = self.entryID.value();
        if end > entry_id { entry_id } else { end }
    }

    fn processPreparationPhase(&self, rewardID: u64, iterationAmount: u64) {
        let mut reward = self.rewards.get(rewardID);
        let end = self.batchEnd(reward.disbursementCursor, iterationAmount);
        let mut count = 0u64;
        let mut total = 0u64;

        let mut id = reward.disbursementCursor;
        while id < end {
            if !self.entries.exists(id) {
                id += 1;
                continue;
            }
            let mut entry = self.entries.get(id);
            if entry.heldOut {
                entry.heldOut = false;
                self.entries.set(id, entry);
            }
            if entry.disqualified {
                id += 1;
                continue;
            }
            let stake = self.getStakeValue(id, reward.lastDisbursementTimestamp);
            if !stake.valid {
                id += 1;
                continue;
            }
            let weight = self.entryWeight(entry.quantity);
            if weight == 0 {
                id += 1;
                continue;
            }
            count += 1;
            total += weight;
            id += 1;
        }

        reward.qualifiedStakers += count;
        reward.qualifiedStake += total;
        reward.disbursementCursor = end;

        let entry_id = self.entryID.value();
        if end < entry_id {
            self.rewards.set(rewardID, reward);
            return;
        }

        if reward.qualifiedStakers == 0 {
            self.rewards.set(rewardID, reward);
            self.closeRound(rewardID);
            return;
        }

        let required = self.roundRequirement(
            reward.distribution,
            reward.rate,
            reward.qualifiedStakers,
        );
        if reward.distribution == DISTRIBUTION_TYPE_EVEN {
            let adjusted = (reward.rate
                - calc_percent(required, self.akitaRoyalty.value()))
                / reward.qualifiedStakers;
            if adjusted == 0 {
                self.rewards.set(rewardID, reward);
                self.closeRound(rewardID);
                return;
            }
        }

        let legacy = !self.budgets.exists(rewardID);
        let funded = if legacy {
            self.freeFunds(reward.asset) >= required
        } else {
            self.budgetOf(rewardID) >= required
        };
        let allocations = if reward.distribution == DISTRIBUTION_TYPE_SHUFFLE {
            reward.winnerCount
        } else {
            reward.qualifiedStakers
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
            if reward.asset == 0 {
                operations += required;
            }
        }
        if !funded || self.freeFunds(0) < operations {
            self.rewards.set(rewardID, reward);
            self.closeRound(rewardID);
            return;
        }
        if legacy {
            self.creditBudget(rewardID, reward.asset, required);
        }

        reward.activeDisbursementID = self.createRewards(
            rewards_title,
            0,
            global::latest_timestamp() + reward.expiration,
        );
        reward.activeDisbursementRoundStart = self.drawRound();
        reward.phase = DISBURSEMENT_PHASE_ALLOCATION;
        reward.disbursementCursor = 1;

        let allocation_count = if reward.distribution == DISTRIBUTION_TYPE_SHUFFLE {
            reward.winnerCount
        } else {
            reward.qualifiedStakers
        };
        self.fundRewardMbrCredits(reward.activeDisbursementID, allocation_count);

        reward.royaltyAmount = self.payAkitaRoyalty(
            reward.distribution,
            reward.rate,
            reward.asset,
            reward.qualifiedStakers,
        );
        self.debitBudget(rewardID, reward.asset, reward.royaltyAmount);
        self.roundPaid.set(rewardID, 0);

        self.rewards.set(rewardID, reward);
        self.assertAlgoReservesCovered();
    }

    fn createPercentageDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward = self.rewards.get(rewardID);
        let end = self.batchEnd(reward.disbursementCursor, iterationAmount);
        let actual_amount = reward.rate - reward.royaltyAmount;
        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;

        let mut id = reward.disbursementCursor;
        while id < end {
            if self.entries.exists(id) {
                let entry = self.entries.get(id);
                if !entry.disqualified && !entry.heldOut {
                    let (hi, lo) =
                        ops::mulw(actual_amount, self.entryWeight(entry.quantity));
                    let individual = wide_div(hi, lo, reward.qualifiedStake);
                    allocations.push((entry.address, individual));
                    sum += individual;
                }
            }
            id += 1;
        }
        self.settleBatch(
            rewardID,
            reward.activeDisbursementID,
            reward.asset,
            allocations,
            sum,
            end,
        );
    }

    fn createFlatDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward = self.rewards.get(rewardID);
        let end = self.batchEnd(reward.disbursementCursor, iterationAmount);
        let adjusted_amount =
            ((reward.qualifiedStakers * reward.rate) - reward.royaltyAmount)
                / reward.qualifiedStakers;
        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;

        let mut id = reward.disbursementCursor;
        while id < end {
            if self.entries.exists(id) {
                let entry = self.entries.get(id);
                if !entry.disqualified && !entry.heldOut {
                    allocations.push((entry.address, adjusted_amount));
                    sum += adjusted_amount;
                }
            }
            id += 1;
        }
        self.settleBatch(
            rewardID,
            reward.activeDisbursementID,
            reward.asset,
            allocations,
            sum,
            end,
        );
    }

    fn createEvenDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let reward = self.rewards.get(rewardID);
        let end = self.batchEnd(reward.disbursementCursor, iterationAmount);
        let amount = (reward.rate - reward.royaltyAmount) / reward.qualifiedStakers;
        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;

        let mut id = reward.disbursementCursor;
        while id < end {
            if self.entries.exists(id) {
                let entry = self.entries.get(id);
                if !entry.disqualified && !entry.heldOut {
                    allocations.push((entry.address, amount));
                    sum += amount;
                }
            }
            id += 1;
        }
        self.settleBatch(
            rewardID,
            reward.activeDisbursementID,
            reward.asset,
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

        let mut reward = self.rewards.get(rewardID);
        if end >= self.entryID.value() {
            reward.phase = DISBURSEMENT_PHASE_FINALIZATION;
            reward.disbursementCursor = 1;
        } else {
            reward.disbursementCursor = end;
        }
        self.rewards.set(rewardID, reward);
    }

    fn createShuffleDisbursement(&self, rewardID: u64, iterationAmount: u64) {
        let mut reward = self.rewards.get(rewardID);
        let amount = (reward.rate - reward.royaltyAmount) / reward.winnerCount;
        let ticketCount = reward.winningTickets.len();

        let mut ticket = reward.raffleCursor.ticket;
        let mut rangeStart = reward.raffleCursor.stake;
        let mut disbursed = reward.raffleCursor.disbursed;
        let mut id = reward.disbursementCursor;
        let mut steps = 0u64;

        let mut allocations = DynamicArray::<UserAllocation>::new();
        let mut sum = 0u64;
        while steps < iterationAmount && ticket < ticketCount {
            logged_assert!(id < self.entryID.value(), "errShfx");
            steps += 1;
            if self.entries.exists(id) {
                let entry = self.entries.get(id);
                if !entry.disqualified && !entry.heldOut {
                    let rangeEnd = rangeStart + self.entryWeight(entry.quantity);
                    if reward.winningTickets.get(ticket) < rangeEnd {
                        allocations.push((entry.address, amount));
                        sum += amount;
                        disbursed += 1;
                        ticket += 1;
                        id = 1;
                        rangeStart = 0;
                        continue;
                    }
                    rangeStart = rangeEnd;
                }
            }
            id += 1;
        }

        self.createRewardAllocations(
            reward.activeDisbursementID,
            reward.asset,
            allocations,
            sum,
        );
        self.debitBudget(rewardID, reward.asset, sum);
        self.addRoundPaid(rewardID, sum);

        reward = self.rewards.get(rewardID);
        if ticket == ticketCount {
            reward.phase = DISBURSEMENT_PHASE_FINALIZATION;
            reward.disbursementCursor = 1;
            reward.raffleCursor = RaffleCursor {
                ticket: 0,
                stake: 0,
                disbursed: 0,
            };
            reward.winningTickets = DynamicArray::new();
        } else {
            reward.disbursementCursor = id;
            reward.raffleCursor = RaffleCursor {
                ticket,
                stake: rangeStart,
                disbursed,
            };
        }
        self.rewards.set(rewardID, reward);
    }

    fn checkByID(&self, id: u64, roundStart: u64) -> ObjectC3416591 {
        let poolType = self.r#type.value().as_u64();
        logged_assert!(
            poolType != POOL_STAKING_TYPE_NONE as u64
                && poolType != POOL_STAKING_TYPE_HEARTBEAT as u64,
            "errIptc"
        );
        let entry = self.entries.get(id);
        if entry.disqualified {
            return ObjectC3416591 {
                valid: false,
                balance: 0,
            };
        }

        let staking_app = get_akita_app_list(self.akitaDAO.value()).staking;
        if poolType == POOL_STAKING_TYPE_SOFT as u64 {
            let (valid, balance): (bool, u64) = arc4::abi_call_ret::<
                (u64, Address, u64),
                (bool, u64),
            >(
                AppId(staking_app),
                SEL_STAKING_CHECKPOINT_APP_SOFT_STAKE,
                (
                    global::current_application_id().0,
                    entry.address,
                    entry.asset,
                ),
            );
            if valid && balance >= entry.quantity {
                return ObjectC3416591 { valid, balance };
            }
        } else {
            let info: (u64, u64, u64, u64) = arc4::abi_call_ret::<
                (Address, (u64, u8)),
                (u64, u64, u64, u64),
            >(
                AppId(staking_app),
                SEL_STAKING_GET_INFO,
                (entry.address, (entry.asset, poolType as u8)),
            );
            let amount = info.0;
            let last_update = info.1;
            let expiration = info.2;
            let still_locked = poolType != POOL_STAKING_TYPE_LOCK as u64
                || expiration > global::latest_timestamp();
            let held_since_round_start =
                roundStart == 0 || last_update < roundStart;
            if amount >= entry.quantity && still_locked {
                if held_since_round_start {
                    return ObjectC3416591 {
                        valid: true,
                        balance: amount,
                    };
                }
                let mut updated = entry;
                updated.heldOut = true;
                self.entries.set(id, updated);
                return ObjectC3416591 {
                    valid: false,
                    balance: 0,
                };
            }
        }
        let mut updated = entry;
        updated.disqualified = true;
        self.entries.set(id, updated);
        ObjectC3416591 {
            valid: false,
            balance: 0,
        }
    }

    fn getLatestWindowStart(&self, interval: u64) -> u64 {
        let latest = global::latest_timestamp();
        latest - ((latest - self.startTimestamp.value()) % interval)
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
            let entry = self.entries.get(id);
            let staking_app = get_akita_app_list(self.akitaDAO.value()).staking;
            let avg: u64 = arc4::abi_call_ret::<(Address, u64, bool), u64>(
                AppId(staking_app),
                SEL_STAKING_GET_HEARTBEAT_AVERAGE,
                (entry.address, entry.asset, true),
            );
            if avg >= entry.quantity {
                return ObjectC3416591 {
                    valid: true,
                    balance: avg,
                };
            }
            let mut updated = entry;
            updated.disqualified = true;
            self.entries.set(id, updated);
            return ObjectC3416591 {
                valid: false,
                balance: 0,
            };
        }
        self.checkByID(id, roundStart)
    }

    fn createRewards(&self, title: String, timeToUnlock: u64, expiration: u64) -> u64 {
        let rewards_app = get_akita_app_list(self.akitaDAO.value()).rewards;
        let rewards_addr = AppId(rewards_app).address();
        let reward_mbr = MIN_DISBURSEMENTS_MBR + (BOX_COST_PER_BYTE * title.as_bytes().len());
        abi_call_pay_ret::<(String, u64, u64, String), u64>(
            AppId(rewards_app),
            SEL_REWARDS_CREATE_DISBURSEMENT,
            rewards_addr,
            reward_mbr,
            (title, timeToUnlock, expiration, String::empty()),
        )
    }

    fn fundRewardMbrCredits(&self, disbursementID: u64, allocationCount: u64) {
        let rewards_app = get_akita_app_list(self.akitaDAO.value()).rewards;
        let rewards_addr = AppId(rewards_app).address();
        let mbr_amount = USER_ALLOCATION_MBR * allocationCount;
        if mbr_amount == 0 {
            return;
        }
        abi_call_pay_void(
            AppId(rewards_app),
            SEL_REWARDS_FUND_MBR_CREDITS,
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
        let rewards_app = get_akita_app_list(self.akitaDAO.value()).rewards;
        let rewards_addr = AppId(rewards_app).address();
        if asset == 0 {
            abi_call_pay_void(
                AppId(rewards_app),
                SEL_REWARDS_CREATE_USER_ALLOCATIONS,
                rewards_addr,
                sum,
                (disbursementID, allocations),
            );
        } else {
            abi_call_asset_app_void(
                AppId(rewards_app),
                SEL_REWARDS_CREATE_ASA_USER_ALLOCATIONS,
                AssetId(asset),
                rewards_addr,
                sum,
                (disbursementID, allocations),
            );
        }
    }

    fn settleDisbursement(&self, rewardID: u64, disbursementID: u64, expiration: u64) {
        let rewards_app = get_akita_app_list(self.akitaDAO.value()).rewards;
        let (paid, tracked) = self.roundPaid.maybe(rewardID);
        if tracked && paid == 0 {
            arc4::abi_call_1(
                AppId(rewards_app),
                SEL_REWARDS_CLOSE_DISBURSEMENT,
                disbursementID,
            );
            return;
        }
        let title = self.title.value();
        let rewards_title = title.concat(String::from_str(" - Rewards"));
        arc4::abi_call::<(u64, String, u64, u64, String)>(
            AppId(rewards_app),
            SEL_REWARDS_EDIT_DISBURSEMENT,
            (
                disbursementID,
                rewards_title,
                0,
                global::latest_timestamp() + expiration,
                String::empty(),
            ),
        );
        arc4::abi_call_1(
            AppId(rewards_app),
            SEL_REWARDS_FINALIZE_DISBURSEMENT,
            disbursementID,
        );
        self.roundRewards.set(disbursementID, rewardID);
    }

    fn closeRound(&self, rewardID: u64) {
        let mut reward = self.rewards.get(rewardID);
        reward.phase = DISBURSEMENT_PHASE_IDLE;
        reward.activeDisbursementID = 0;
        reward.activeDisbursementRoundStart = 0;
        reward.disbursementCursor = 1;
        reward.qualifiedStakers = 0;
        reward.qualifiedStake = 0;
        reward.royaltyAmount = 0;
        reward.vrfFailureCount = 0;
        reward.raffleCursor = RaffleCursor {
            ticket: 0,
            stake: 0,
            disbursed: 0,
        };
        reward.winningTickets = DynamicArray::new();
        self.rewards.set(rewardID, reward);
        if self.roundPaid.exists(rewardID) {
            let _ = self.roundPaid.delete(rewardID);
        }
        self.releaseRound();
    }

    fn validateReward(&self, reward: AddRewardParams) {
        if reward.distribution == DISTRIBUTION_TYPE_PERCENTAGE {
            logged_assert!(
                self.stakeKey.value().address != Address::zero(),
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
                self.maxEntries.value() <= reward.rate,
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
                !self.entriesByAddress.exists(key),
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
        if self.gateID.value() == 0 {
            return self.exactEnterCost(address, entries, DynamicArray::new(), 0);
        }
        let mut pair_wallet = 0u64;
        if entries.len() > 0 && !self.principals.exists(address) {
            pair_wallet = legacy_wallet_of(self.akitaDAO.value(), address).0;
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
        if self.maxEntries.value() != 0 {
            logged_assert!(
                self.liveEntryCount() + entries.len() <= self.maxEntries.value(),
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

        let stakeKey = self.stakeKey.value();
        let address = stakeKey.address;
        let name = stakeKey.name;
        let staking_app = get_akita_app_list(self.akitaDAO.value()).staking;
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
                    quantity >= self.minimumStakeAmount.value(),
                    "errQbms"
                );
            }

            if address != Address::zero() {
                let leaf = FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
                    intrinsics::sha256(Bytes::from_u64(asset)),
                ));
                let meta_app = get_akita_app_list(self.akitaDAO.value()).metaMerkles;
                let verified: bool = arc4::abi_call_ret::<
                    (Address, String, FixedBytes<32>, Proof, u64),
                    bool,
                >(
                    AppId(meta_app),
                    SEL_META_VERIFY,
                    (address, name, leaf, proof, MERKLE_TREE_TYPE_ASSET),
                );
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
                !self.entriesByAddress.exists(a_key),
                "errEexs"
            );

            if poolType == POOL_STAKING_TYPE_SOFT as u64 {
                abi_call_pay_void(
                    AppId(staking_app),
                    SEL_STAKING_COMMIT_APP_SOFT_STAKE,
                    staking_addr,
                    APP_SOFT_STAKES_MBR,
                    (sender, asset, quantity, true),
                );
            } else if poolType != POOL_STAKING_TYPE_NONE as u64
                && poolType != POOL_STAKING_TYPE_HEARTBEAT as u64
            {
                let stake_info: (u64, u64, u64, u64) = arc4::abi_call_ret::<
                    (Address, (u64, u8)),
                    (u64, u64, u64, u64),
                >(
                    AppId(staking_app),
                    SEL_STAKING_GET_INFO,
                    (sender, (asset, poolType as u8)),
                );
                logged_assert!(stake_info.0 >= quantity, "errUslo");
            }

            let entry_id = self.newEntryID();
            self.liveEntries.set(self.liveEntryCount() + 1);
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
            self.entriesByAddress.set(a_key, entry_id);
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

    fn baseUpdateAkitaDAOEscrow(&self, config: EscrowConfig) {
        let dao_wallet = get_akita_dao_wallet(self.akitaDAO.value());
        logged_assert!(
            tx::sender() == AppId(dao_wallet).address(),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    fn baseUpdate(&self, newVersion: String) {
        let dao_wallet = get_akita_dao_wallet(self.akitaDAO.value());
        logged_assert!(
            tx::sender() == AppId(dao_wallet).address(),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akitaDAO.value());
        logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    fn baseUpdateAkitaDAO(&self, akitaDAO: u64) {
        let dao_wallet = get_akita_dao_wallet(self.akitaDAO.value());
        logged_assert!(
            tx::sender() == AppId(dao_wallet).address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    // ========================================================================
    // Life cycle methods
    // ========================================================================

    #[avm_sdk::method(create = "require")]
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
        self.signupTimestamp.set(0);
        self.allowLateSignups.set(false);
        self.startTimestamp.set(0);
        self.endTimestamp.set(0);
        self.entryID.set(1);
        self.liveEntries.set(0);
        self.rewardID.set(1);

        self.status.set(arc4::UInt8::from_u64(POOL_STATUS_DRAFT as u64));
        self.title.set(title);
        self.r#type.set(arc4::UInt8::from_u64(r#type as u64));
        self.creator.set(creator);
        self.funder.set(funder);
        self.marketplace.set(marketplace);
        self.stakeKey.set(stakeKey);
        self.minimumStakeAmount.set(minimumStakeAmount);
        self.allowLateSignups.set(allowLateSignups);
        self.gateID.set(gateID);
        self.maxEntries.set(maxEntries);
        self.salt
            .set(FixedBytes::<32>::from_bytes_unchecked(tx::tx_id()));
        self.principalVersion.set(POOL_PRINCIPAL_VERSION);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);
    }

    #[avm_sdk::method]
    pub fn init(&self, akitaRoyalty: u64) {
        logged_assert!(
            global::caller_application_address() == global::creator_address(),
            "errFoin"
        );
        self.akitaRoyalty.set(akitaRoyalty);
    }

    #[avm_sdk::method(allow_actions = ["DeleteApplication"])]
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
            itxn::pay(self.creator.value(), balance - min_balance);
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

    #[avm_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        let mut optin_mbr = global::asset_opt_in_min_balance();
        let escrow = self.akitaDAOEscrow.value();
        let escrow_addr = AppId(escrow.app).address();
        if !is_opted_in(escrow_addr, asset) {
            let count = split_opt_in_count(self.akitaDAO.value(), escrow_addr, asset);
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
        itxn::asset_transfer(
            AssetId(asset),
            global::current_application_address(),
            0,
        );
        self.optAkitaEscrowInAndSend(asset, 0);
    }

    fn optAkitaEscrowInAndSend(&self, asset: u64, amount: u64) -> u64 {
        opt_akita_escrow_in_and_send(
            self.akitaDAO.value(),
            self.akitaDAOEscrow.value(),
            asset,
            amount,
        )
    }

    #[avm_sdk::method]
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

    #[avm_sdk::method]
    pub fn addReward(&self, payment: PaymentTxn, reward: AddRewardParams) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        let is_algo = tx::application_args(0) == Bytes::from_slice(SEL_ADD_REWARD);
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

    #[avm_sdk::method]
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
            self.rewardID.value() - 1,
            reward.asset,
            assetXfer.asset_amount(),
        );
    }

    #[avm_sdk::method]
    pub fn assignBudget(&self, rewardID: u64, amount: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let asset = self.rewards.get(rewardID).asset;
        logged_assert!(
            self.freeFunds(asset) >= amount,
            "errNefd"
        );
        self.creditBudget(rewardID, asset, amount);
    }

    #[avm_sdk::method]
    pub fn withdrawReward(&self, rewardID: u64, amount: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        self.assertDraftOrEnded();
        let reward = self.rewards.get(rewardID);
        logged_assert!(
            reward.phase == DISBURSEMENT_PHASE_IDLE,
            "errRaid"
        );
        self.debitBudget(rewardID, reward.asset, amount);
        self.payOut(self.creator.value(), reward.asset, amount);
    }

    #[avm_sdk::method]
    pub fn closeReward(&self, rewardID: u64) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        self.assertDraftOrEnded();
        logged_assert!(
            self.rewards.get(rewardID).phase == DISBURSEMENT_PHASE_IDLE,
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

    #[avm_sdk::method]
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
                || (signupTimestamp == 0 && self.allowLateSignups.value()),
            "errIsut"
        );
        let mut start = startTimestamp;
        if start != 0 {
            logged_assert!(start > latest, "errIstt");
        }
        if start == 0 {
            logged_assert!(
                signupTimestamp == 0 && self.allowLateSignups.value(),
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
        self.signupTimestamp.set(signupTimestamp);
        self.startTimestamp.set(start);
        self.endTimestamp.set(endTimestamp);
        self.status.set(arc4::UInt8::from_u64(POOL_STATUS_FINAL as u64));
    }

    #[avm_sdk::method]
    pub fn endPool(&self) {
        logged_assert!(tx::sender() == self.creator.value(), "errForb");
        logged_assert!(
            self.status.value().as_u64() == POOL_STATUS_FINAL as u64,
            "errPmbd"
        );
        logged_assert!(self.endTimestamp.value() == 0, "errIett");
        self.endTimestamp
            .set(global::latest_timestamp() + END_POOL_GRACE_PERIOD);
    }

    #[avm_sdk::method(name = "gatedEnter")]
    pub fn hintedGatedEnter(
        &self,
        payment: PaymentTxn,
        gateTxn: AppCallTxn,
        entries: DynamicArray<StakeEntry>,
        wallet: u64,
    ) {
        let p = principal_of(self.akitaDAO.value(), wallet);
        logged_assert!(self.gateID.value() != 0, "errGins");
        let ctx: GateCtx = (p.principal, p.wallet, p.spender);
        logged_assert!(
            gate_check_ctx(gateTxn, self.akitaDAO.value(), ctx, self.gateID.value()),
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

    #[avm_sdk::method(name = "gatedEnter")]
    pub fn gatedEnter(
        &self,
        payment: PaymentTxn,
        gateTxn: AppCallTxn,
        entries: DynamicArray<StakeEntry>,
    ) {
        let wallet = legacy_wallet_of(self.akitaDAO.value(), tx::sender());
        let origin = legacy_origin_or_txn_sender(wallet);
        logged_assert!(self.gateID.value() != 0, "errGins");
        logged_assert!(
            gate_check(gateTxn, self.akitaDAO.value(), origin, self.gateID.value()),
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

    #[avm_sdk::method]
    pub fn enter(&self, payment: PaymentTxn, entries: DynamicArray<StakeEntry>) {
        logged_assert!(self.gateID.value() == 0, "errGist");
        self.createPoolEntries(
            payment,
            entries,
            DynamicArray::new(),
            0,
            tx::sender(),
            ENTRY_UNGATED,
        );
    }

    #[avm_sdk::method]
    pub fn removeEntry(&self, address: Address, asset: u64) {
        self.assertNoOpenRound();
        logged_assert!(
            tx::sender() == address || self.isEnded(),
            "errNent"
        );
        let key = EntryKey { address, asset };
        logged_assert!(self.entriesByAddress.exists(key), "errEnfd");
        let id = self.entriesByAddress.get(key);

        let mut refund = POOL_ENTRIES_MBR + POOL_ENTRIES_BY_ADDRESS_MBR;
        let _ = self.entriesByAddress.delete(key);
        if self.entries.exists(id) {
            let entry = self.entries.get(id);
            if !entry.legacyCharged {
                refund = BOX_COST_PER_BOX
                    + (BOX_COST_PER_BYTE * (1 + 8 + self.entries.length(id)))
                    + POOL_ENTRIES_BY_ADDRESS_EXACT_MBR;
            }
            let _ = self.entries.delete(id);
            let live = self.liveEntryCount();
            if live > 0 {
                self.liveEntries.set(live - 1);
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
            let staking = get_akita_app_list(self.akitaDAO.value()).staking;
            arc4::abi_call::<(Address, u64)>(
                AppId(staking),
                SEL_STAKING_RECLAIM_APP_STAKE,
                (address, asset),
            );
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
        itxn::pay(receiver, refund);
    }

    #[avm_sdk::method]
    pub fn startDisbursement(&self, rewardID: u64) {
        logged_assert!(self.isLive(), "errPnlv");
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let mut reward = self.rewards.get(rewardID);
        logged_assert!(
            reward.phase == DISBURSEMENT_PHASE_IDLE,
            "errRaid"
        );
        logged_assert!(
            self.validWindow(reward.interval, reward.lastDisbursementTimestamp),
            "errDwno"
        );
        self.assertNoOpenRound();

        reward.qualifiedStakers = 0;
        reward.qualifiedStake = 0;
        reward.royaltyAmount = 0;
        reward.phase = DISBURSEMENT_PHASE_PREPARATION;
        reward.disbursementCursor = 1;
        reward.activeDisbursementID = 0;
        reward.activeDisbursementRoundStart = 0;
        reward.lastDisbursementTimestamp = global::latest_timestamp();
        self.rewards.set(rewardID, reward);
        self.openRound();
        self.assertAlgoReservesCovered();
    }

    #[avm_sdk::method]
    pub fn raffle(&self, rewardID: u64) {
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let mut reward = self.rewards.get(rewardID);
        logged_assert!(
            reward.distribution == DISTRIBUTION_TYPE_SHUFFLE,
            "errNshf"
        );
        logged_assert!(
            reward.phase == DISBURSEMENT_PHASE_ALLOCATION,
            "errIdph"
        );
        logged_assert!(
            reward.winningTickets.len() == 0,
            "errWtae"
        );

        if reward.qualifiedStake < 2 {
            let mut tickets = DynamicArray::<u64>::new();
            let mut i = 0u64;
            while i < reward.winnerCount {
                tickets.push(0);
                i += 1;
            }
            reward.winningTickets = tickets;
            self.rewards.set(rewardID, reward);
            return;
        }

        logged_assert!(
            global::round()
                >= reward.activeDisbursementRoundStart + BEACON_LAG_ROUNDS,
            "errBnrd"
        );
        let beacon_app = get_other_app_list(self.akitaDAO.value()).vrfBeacon;
        let seed: Bytes = arc4::abi_call_ret::<(u64, Bytes), Bytes>(
            AppId(beacon_app),
            SEL_BEACON_GET,
            (
                reward.activeDisbursementRoundStart,
                self.salt.value().as_bytes(),
            ),
        );
        if seed.len() == 0 {
            logged_assert!(
                global::round()
                    >= reward.activeDisbursementRoundStart + BEACON_MAX_WAIT_ROUNDS,
                "errBnrd"
            );
            let rewards_app = get_akita_app_list(self.akitaDAO.value()).rewards;
            arc4::abi_call_1(
                AppId(rewards_app),
                SEL_REWARDS_CLOSE_DISBURSEMENT,
                reward.activeDisbursementID,
            );
            self.closeRound(rewardID);
            return;
        }
        let rng_state = pcg64_init(seed.extract(0, 16));
        let (_state, rng_result) = pcg64_random(
            rng_state,
            0,
            reward.qualifiedStake,
            reward.winnerCount,
        );
        reward = self.rewards.get(rewardID);
        reward.winningTickets = rng_result;
        reward.vrfFailureCount = 0;
        self.rewards.set(rewardID, reward);
    }

    #[avm_sdk::method]
    pub fn disburseRewards(&self, rewardID: u64, iterationAmount: u64) {
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward = self.rewards.get(rewardID);
        if reward.phase != DISBURSEMENT_PHASE_PREPARATION {
            logged_assert!(
                reward.phase == DISBURSEMENT_PHASE_ALLOCATION,
                "errNrtd"
            );
        }
        if reward.phase == DISBURSEMENT_PHASE_PREPARATION {
            self.processPreparationPhase(rewardID, iterationAmount);
        } else {
            match reward.distribution {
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
                    if reward.winningTickets.len() == 0 {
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

    #[avm_sdk::method]
    pub fn finalizeDistribution(&self, rewardID: u64) {
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward = self.rewards.get(rewardID);
        logged_assert!(
            reward.phase == DISBURSEMENT_PHASE_FINALIZATION,
            "errDnrf"
        );
        self.settleDisbursement(rewardID, reward.activeDisbursementID, reward.expiration);
        self.closeRound(rewardID);
        self.assertAlgoReservesCovered();
    }

    #[avm_sdk::method]
    pub fn abortRound(&self, rewardID: u64, mode: u64) {
        let dao = self.akitaDAO.value();
        let dao_wallet = get_akita_dao_wallet(dao);
        let dao_wallet_addr = AppId(dao_wallet).address();
        logged_assert!(
            tx::sender() == self.creator.value() || tx::sender() == dao_wallet_addr,
            "errAbrt"
        );
        logged_assert!(self.rewards.exists(rewardID), "errRnfd");
        let reward = self.rewards.get(rewardID);
        logged_assert!(
            reward.phase != DISBURSEMENT_PHASE_IDLE,
            "errIdph"
        );
        if reward.distribution == DISTRIBUTION_TYPE_SHUFFLE
            && reward.phase == DISBURSEMENT_PHASE_ALLOCATION
            && tx::sender() != dao_wallet_addr
        {
            logged_assert!(
                global::round() < reward.activeDisbursementRoundStart,
                "errAbrt"
            );
        }
        if reward.activeDisbursementID != 0 && mode != ABORT_LEAVE {
            let rewards_app = get_akita_app_list(dao).rewards;
            if mode == ABORT_FINALIZE {
                let title = self.title.value();
                let rewards_title = title.concat(String::from_str(" - Rewards"));
                arc4::abi_call::<(u64, String, u64, u64, String)>(
                    AppId(rewards_app),
                    SEL_REWARDS_EDIT_DISBURSEMENT,
                    (
                        reward.activeDisbursementID,
                        rewards_title,
                        0,
                        global::latest_timestamp() + reward.expiration,
                        String::empty(),
                    ),
                );
                arc4::abi_call_1(
                    AppId(rewards_app),
                    SEL_REWARDS_FINALIZE_DISBURSEMENT,
                    reward.activeDisbursementID,
                );
                self.roundRewards
                    .set(reward.activeDisbursementID, rewardID);
            } else {
                logged_assert!(mode == ABORT_CLOSE, "errIdph");
                arc4::abi_call_1(
                    AppId(rewards_app),
                    SEL_REWARDS_CLOSE_DISBURSEMENT,
                    reward.activeDisbursementID,
                );
            }
        }
        self.closeRound(rewardID);
    }

    #[avm_sdk::method]
    pub fn reclaimRound(
        &self,
        disbursementID: u64,
        reclaims: DynamicArray<AllocationReclaimDetails>,
        close: bool,
    ) {
        logged_assert!(
            self.roundRewards.exists(disbursementID),
            "errRnfd"
        );
        let rewardID = self.roundRewards.get(disbursementID);
        let rewards_app = get_akita_app_list(self.akitaDAO.value()).rewards;

        if reclaims.len() > 0 {
            let mut asset = 0u64;
            let mut reward_exists = false;
            if self.rewards.exists(rewardID) {
                asset = self.rewards.get(rewardID).asset;
                reward_exists = true;
            }
            let self_addr = global::current_application_address();
            let before = if asset == 0 {
                self_addr.balance()
            } else {
                intrinsics::asset_holding_balance(self_addr, AssetId(asset)).0
            };
            arc4::abi_call::<(u64, DynamicArray<AllocationReclaimDetails>)>(
                AppId(rewards_app),
                SEL_REWARDS_RECLAIM_REWARDS,
                (disbursementID, reclaims),
            );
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
            arc4::abi_call_1(
                AppId(rewards_app),
                SEL_REWARDS_CLOSE_DISBURSEMENT,
                disbursementID,
            );
            let _ = self.roundRewards.delete(disbursementID);
        }
    }

    #[avm_sdk::method]
    pub fn check(&self, address: Address, asset: u64) -> ObjectC3416591 {
        self.assertNoOpenRound();
        let key = EntryKey { address, asset };
        let id = self.entriesByAddress.get(key);
        self.checkByID(id, 0)
    }

    #[avm_sdk::method]
    pub fn gateCheck(&self, address: Address, asset: u64) {
        logged_assert!(self.gateID.value() != 0, "errGins");
        self.assertNoOpenRound();
        let key = EntryKey { address, asset };
        let id = self.entriesByAddress.get(key);

        let mut ctx: GateCtx = (address, 0, address);
        if self.principals.exists(address) {
            let pair = self.principals.get(address);
            ctx = (
                at_rest_principal_of(
                    self.akitaDAO.value(),
                    address,
                    pair.wallet,
                    pair.principal,
                ),
                if owns_at_rest_of(self.akitaDAO.value(), pair.wallet, address) {
                    pair.wallet
                } else {
                    0
                },
                address,
            );
        } else if self.entries.get(id).legacyCharged {
            let wallet = legacy_wallet_of(self.akitaDAO.value(), address);
            if wallet.0 != 0 && owns_at_rest_of(self.akitaDAO.value(), wallet.0, address) {
                ctx = (
                    at_rest_principal_of(
                        self.akitaDAO.value(),
                        address,
                        wallet.0,
                        AppId(wallet.0).address(),
                    ),
                    wallet.0,
                    address,
                );
            }
        }
        let gate_app = get_akita_app_list(self.akitaDAO.value()).gate;
        let entry = self.entries.get(id);
        let passes: bool = arc4::abi_call_ret::<(GateCtx, u64, GateArgs), bool>(
            AppId(gate_app),
            SEL_GATE_CHECK_FOR,
            (ctx, self.gateID.value(), entry.gateArgs),
        );
        if !passes {
            let mut updated = entry;
            updated.disqualified = true;
            self.entries.set(id, updated);
        }
    }

    // ========================================================================
    // Read only methods
    // ========================================================================

    #[avm_sdk::method(readonly, name = "enterCost")]
    pub fn hintedEnterCost(
        &self,
        address: Address,
        entries: DynamicArray<StakeEntry>,
        args: GateArgs,
        wallet: u64,
    ) -> u64 {
        if self.gateID.value() == 0 {
            return self.exactEnterCost(address, entries, DynamicArray::new(), 0);
        }
        self.exactEnterCost(address, entries, args, wallet)
    }

    #[avm_sdk::method(readonly)]
    pub fn enterCost(
        &self,
        address: Address,
        entries: DynamicArray<StakeEntry>,
    ) -> u64 {
        self.legacyEnterCost(address, entries)
    }

    #[avm_sdk::method(readonly)]
    pub fn optInCost(&self, asset: u64) -> u64 {
        let escrow = self.akitaDAOEscrow.value();
        let count = split_opt_in_count(
            self.akitaDAO.value(),
            AppId(escrow.app).address(),
            asset,
        );
        (global::asset_opt_in_min_balance() * (1 + count))
            + (rewards_mbr(WINNER_COUNT_CAP) * 2)
    }

    #[avm_sdk::method(readonly)]
    pub fn addRewardCost(&self, winnerCount: u64, asset: u64) -> u64 {
        rewards_mbr(winnerCount)
            + POOL_UINT64_BOXMAP_MBR
            + if self.committed.exists(asset) {
                0
            } else {
                POOL_UINT64_BOXMAP_MBR
            }
    }

    #[avm_sdk::method(readonly)]
    pub fn getRewardBudget(&self, rewardID: u64) -> u64 {
        self.budgetOf(rewardID)
    }

    #[avm_sdk::method(readonly)]
    pub fn getFreeFunds(&self, asset: u64) -> u64 {
        self.freeFunds(asset)
    }

    #[avm_sdk::method(readonly)]
    pub fn getOpenRounds(&self) -> u64 {
        self.openRounds()
    }

    #[avm_sdk::method(readonly)]
    pub fn signUpsOpen(&self) -> bool {
        let latest = global::latest_timestamp();
        let end = self.endTimestamp.value();
        let signup = self.signupTimestamp.value();
        let start = self.startTimestamp.value();
        self.status.value().as_u64() != POOL_STATUS_DRAFT as u64
            && (latest <= end || end == 0)
            && ((latest >= signup && latest < start)
                || (self.allowLateSignups.value() && latest >= start))
    }

    #[avm_sdk::method(readonly)]
    pub fn isLive(&self) -> bool {
        let latest = global::latest_timestamp();
        let start = self.startTimestamp.value();
        let end = self.endTimestamp.value();
        self.status.value().as_u64() != POOL_STATUS_DRAFT as u64
            && latest >= start
            && (latest <= end || end == 0)
    }

    #[avm_sdk::method(readonly)]
    pub fn isEntered(&self, address: Address) -> bool {
        self.uniques.exists(address)
    }

    #[avm_sdk::method(readonly)]
    pub fn getStoredPrincipal(&self, address: Address) -> StoredPrincipal {
        if !self.principals.exists(address) {
            return StoredPrincipal {
                wallet: 0,
                principal: address,
            };
        }
        self.principals.get(address)
    }

    #[avm_sdk::method(readonly)]
    pub fn getState(&self) -> StakingPoolState {
        StakingPoolState {
            status: self.status.value().as_u64() as u8,
            title: self.title.value(),
            r#type: self.r#type.value().as_u64() as u8,
            signupTimestamp: self.signupTimestamp.value(),
            startTimestamp: self.startTimestamp.value(),
            allowLateSignups: self.allowLateSignups.value(),
            endTimestamp: self.endTimestamp.value(),
            maxEntries: self.maxEntries.value(),
            entryCount: self.entryID.value() - 1,
            rewardCount: self.rewardID.value() - 1,
            stakeKey: self.stakeKey.value(),
            minimumStakeAmount: self.minimumStakeAmount.value(),
            gateID: self.gateID.value(),
            creator: self.creator.value(),
        }
    }

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self, winningTickets: u64) -> StakingPoolMBRData {
        StakingPoolMBRData {
            entries: POOL_ENTRIES_BASE_MBR,
            uniques: POOL_UNIQUES_MBR,
            entriesByAddress: POOL_ENTRIES_BY_ADDRESS_EXACT_MBR,
            rewards: rewards_mbr(winningTickets),
            disbursements: POOL_DISBURSEMENT_SMBR,
        }
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        self.baseUpdateAkitaDAOEscrow(config);
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        self.baseUpdate(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        self.baseUpdateAkitaDAO(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
