//! Port of Akita's `Auction` (`smart_contracts/auction/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::gtxn::{AssetTransferTxn, PaymentTransaction};
use avm_sdk::{
    Address, AppId, AssetId, Box, BoxMap, Bytes, GlobalState, String, TxnType, assert, global,
    intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Auction",
    state_totals(global_bytes = 10, global_uints = 25, local_bytes = 0, local_uints = 0)
)]
pub struct Auction {
    #[state(key = "prize")]
    prize: GlobalState<u64>,
    #[state(key = "is_prize_box")]
    isPrizeBox: GlobalState<bool>,
    #[state(key = "prize_claimed")]
    prizeClaimed: GlobalState<bool>,
    #[state(key = "bid_asset")]
    bidAsset: GlobalState<u64>,
    #[state(key = "bid_fee")]
    bidFee: GlobalState<u64>,
    #[state(key = "starting_bid")]
    startingBid: GlobalState<u64>,
    #[state(key = "bid_minimum_increase")]
    bidMinimumIncrease: GlobalState<u64>,
    #[state(key = "start_timestamp")]
    startTimestamp: GlobalState<u64>,
    #[state(key = "end_timestamp")]
    endTimestamp: GlobalState<u64>,
    #[state(key = "seller")]
    seller: GlobalState<Address>,
    #[state(key = "creator_royalty")]
    creatorRoyalty: GlobalState<u64>,
    #[state(key = "marketplace")]
    marketplace: GlobalState<Address>,
    #[state(key = "marketplace_royalties")]
    marketplaceRoyalties: GlobalState<u64>,
    #[state(key = "gate_id")]
    gateID: GlobalState<u64>,
    #[state(key = "vrf_failure_count")]
    vrfFailureCount: GlobalState<u64>,
    #[state(key = "refund_count")]
    refundCount: GlobalState<u64>,
    #[state(key = "bid_total")]
    bidTotal: GlobalState<arc4::UInt128>,
    #[state(key = "weighted_bid_total")]
    weightedBidTotal: GlobalState<u64>,
    #[state(key = "highest_bid")]
    highestBid: GlobalState<u64>,
    #[state(key = "bid_id")]
    bidID: GlobalState<u64>,
    #[state(key = "raffle_amount")]
    raffleAmount: GlobalState<u64>,
    #[state(key = "raffle_prize_claimed")]
    rafflePrizeClaimed: GlobalState<bool>,
    #[state(key = "unique_address_count")]
    uniqueAddressCount: GlobalState<u64>,
    #[state(key = "weights_box_count")]
    weightsBoxCount: GlobalState<u64>,
    #[state(key = "find_winner_cursors")]
    findWinnerCursors: GlobalState<FindWinnerCursors>,
    #[state(key = "refund_mbr_cursor")]
    refundMBRCursor: GlobalState<u64>,
    #[state(key = "winning_ticket")]
    winningTicket: GlobalState<u64>,
    #[state(key = "raffle_winner")]
    raffleWinner: GlobalState<Address>,
    #[state(key = "salt")]
    salt: GlobalState<Bytes>,
    #[state(key = "raffle_round")]
    raffleRound: GlobalState<u64>,
    #[state(key = "seller_referrer")]
    sellerReferrer: GlobalState<Address>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "funder")]
    funder: GlobalState<FunderInfo>,
    #[state(key = "t")]
    weightTotals: Box<Bytes>,
    #[state(key_prefix = "b")]
    bids: BoxMap<u64, BidInfo>,
    #[state(key_prefix = "w")]
    weights: BoxMap<u64, Bytes>,
    #[state(key_prefix = "a")]
    bidsByAddress: BoxMap<Address, u64>,
    #[state(key_prefix = "l")]
    locations: BoxMap<u64, Address>,
}

const PCG_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const PCG_FIRST_INCREMENT: u64 = 1_442_695_040_888_963_407;
const PCG_SECOND_INCREMENT: u64 = 1_442_695_040_888_963_409;

fn pcg32_step(state: u64, incr: u64) -> u64 {
    let (_hi, mul_low) = intrinsics::mulw(state, PCG_MULTIPLIER);
    let (_ahi, add_low) = intrinsics::addw(mul_low, incr);
    add_low
}

fn uint64_twos(value: u64) -> u64 {
    let (_hi, add_low) = intrinsics::addw(!value, 1);
    add_low
}

fn mask_to_uint32(value: u64) -> u64 {
    value & (intrinsics::shl(1, 32) - 1)
}

fn pcg32_output(state: u64) -> u64 {
    let xorshifted = mask_to_uint32(intrinsics::shr(intrinsics::shr(state, 18) ^ state, 27));
    let rot = intrinsics::shr(state, 59);
    intrinsics::shr(xorshifted, rot)
        | mask_to_uint32(intrinsics::shl(xorshifted, uint64_twos(rot) & 31))
}

fn pcg32_init(initial_state: u64, incr: u64) -> u64 {
    let state = pcg32_step(0, incr);
    let (_hi, add_low) = intrinsics::addw(state, initial_state);
    pcg32_step(add_low, incr)
}

fn pcg64_unbounded(state0: u64, state1: u64) -> (u64, u64, u64) {
    let new_state1 = pcg32_step(state0, PCG_FIRST_INCREMENT);
    let second_incr = if new_state1 == 0 {
        intrinsics::shl(PCG_SECOND_INCREMENT, 1)
    } else {
        PCG_SECOND_INCREMENT
    };
    let new_state2 = pcg32_step(state1, second_incr);
    let output = intrinsics::shl(pcg32_output(state0), 32) | pcg32_output(state1);
    (new_state1, new_state2, output)
}

fn pcg64_random_one(state0: u64, state1: u64, lower_bound: u64, upper_bound: u64) -> u64 {
    let _ = state0;
    let _ = state1;
    avm_sdk::logged_assert!(upper_bound > 1, "errIrbd");
    avm_sdk::logged_assert!(lower_bound < upper_bound - 1, "errIrbd");
    let absolute_bound = upper_bound - lower_bound;
    let threshold = uint64_twos(absolute_bound) % absolute_bound;
    let mut s0 = state0;
    let mut s1 = state1;
    loop {
        let (new0, new1, candidate) = pcg64_unbounded(s0, s1);
        s0 = new0;
        s1 = new1;
        if candidate >= threshold {
            return (candidate % absolute_bound) + lower_bound;
        }
    }
}

#[avm_sdk::contract(name = "Auction")]
impl Auction {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.vrfFailureCount.set(0);
        self.refundCount.set(0);
        self.weightedBidTotal.set(0);
        self.highestBid.set(0);
        self.bidID.set(1);
        self.raffleAmount.set(0);
        self.rafflePrizeClaimed.set(false);
        self.uniqueAddressCount.set(0);
        self.weightsBoxCount.set(0);
        self.refundMBRCursor.set(1);
        self.winningTicket.set(0);
        self.raffleRound.set(0);
    }

    fn new_bid_id(&self) -> u64 {
        let id = self.bidID.value();
        self.bidID.set(id + 1);
        id
    }

    fn set_weight(&self, loc: u64, weight: u64) {
        let box_num = loc / CHUNK_SIZE;
        let last = self.weight_of(loc);
        self.weights
            .box_at(box_num)
            .replace((loc % CHUNK_SIZE) * 8, Bytes::from_u64(weight));
        self.weightTotals.replace(
            box_num * 8,
            Bytes::from_u64(self.box_total(box_num) - last + weight),
        );
        self.weightedBidTotal
            .set(self.weightedBidTotal.value() - last + weight);
    }

    fn weight_of(&self, loc: u64) -> u64 {
        self.weights
            .box_at(loc / CHUNK_SIZE)
            .extract((loc % CHUNK_SIZE) * 8, 8)
            .as_u64()
    }

    fn box_total(&self, box_num: u64) -> u64 {
        self.weightTotals.extract(box_num * 8, 8).as_u64()
    }

    fn allocate_weight(&self, loc: u64) {
        let box_num = loc / CHUNK_SIZE;
        let slot = loc % CHUNK_SIZE;
        if slot != 0 {
            self.weights.box_at(box_num).resize((slot + 1) * 8);
            return;
        }
        avm_sdk::logged_assert!(box_num < MAX_WEIGHTS_BOXES, "errTmpt");
        let _ = self.weights.box_at(box_num).create_with_size(8);
        self.weightTotals.resize((box_num + 1) * 8);
        self.weightsBoxCount.set(box_num + 1);
    }

    fn release_weight_slot(&self) {
        let count = self.weightsBoxCount.value();
        if count == 0 {
            return;
        }
        let box_num = count - 1;
        let (length, exists) = self.weights.box_at(box_num).length();
        assert(exists);
        if length > 8 {
            self.weights.box_at(box_num).resize(length - 8);
            return;
        }
        let _ = self.weights.delete(box_num);
        self.weightTotals.resize(box_num * 8);
        self.weightsBoxCount.set(box_num);
    }

    fn refund_deposit(&self) -> u64 {
        if self.bidAsset.value() == 0 {
            0
        } else {
            AUCTION_REFUND_DISBURSEMENT_MBR - AUCTION_MBR_BIDS
        }
    }

    fn raffle_pool(&self) -> u64 {
        self.raffleAmount.value() - self.get_bid_fee(self.highestBid.value())
    }

    fn exclude_winner_weight(&self) {
        if self.bidID.value() == 1 {
            return;
        }
        let bid = self.bids.get(self.bidID.value() - 1);
        let account = bid.account;
        if !self.bidsByAddress.exists(account) {
            return;
        }
        self.set_weight(self.bidsByAddress.get(account), 0);
    }

    fn settle_without_raffle(&self) {
        let _ = send_to_akita_escrow(
            self.akitaDAO.value(),
            self.akitaDAOEscrow.value(),
            self.bidAsset.value(),
            self.raffle_pool(),
        );
        self.rafflePrizeClaimed.set(true);
    }

    fn reset_draw(&self) {
        self.winningTicket.set(0);
        self.raffleRound.set(0);
        self.findWinnerCursors.set(FindWinnerCursors {
            startingIndex: 0,
            currentRangeStart: 1,
        });
    }

    fn return_prize_to_seller(&self) {
        self.transfer_purchase_to_buyer(self.seller.value());
    }

    fn assert_not_self_outbid(&self) {
        if self.bidFee.value() > 0 && self.bidID.value() > 1 {
            let last_bid = self.bids.get(self.bidID.value() - 1);
            avm_sdk::logged_assert!(last_bid.account != tx::sender(), "errCobs");
        }
    }

    fn is_live_impl(&self) -> bool {
        global::latest_timestamp() >= self.startTimestamp.value()
            && global::latest_timestamp() <= self.endTimestamp.value()
    }

    fn assert_gated(&self, gate_idx: u64, legacy: bool, wallet: u64) {
        avm_sdk::logged_assert!(self.is_live_impl(), "errAnlv");
        let passed = if legacy {
            let origin = legacy_origin_or_txn_sender(legacy_wallet_of(
                self.akitaDAO.value(),
                tx::sender(),
            ));
            gate_check(
                gate_idx,
                self.akitaDAO.value(),
                origin,
                self.gateID.value(),
            )
        } else {
            let p = principal_of(self.akitaDAO.value(), wallet);
            gate_check_ctx(
                gate_idx,
                self.akitaDAO.value(),
                gate_ctx(p),
                self.gateID.value(),
            )
        };
        avm_sdk::logged_assert!(passed, "errFgte");
    }

    fn assert_ungated(&self) {
        avm_sdk::logged_assert!(self.is_live_impl(), "errAnlv");
        avm_sdk::logged_assert!(self.gateID.value() == 0, "errHgte");
    }

    fn bid_mbr(&self) -> u64 {
        let data = self.mbr();
        let mut mbr = data.bids;
        if !self.bidsByAddress.exists(tx::sender()) {
            mbr += data.bidsByAddress;
            if self.bidFee.value() > 0 {
                mbr += data.locations;
            }
        }
        mbr
    }

    fn get_bid_fee(&self, amount: u64) -> u64 {
        let fee = calc_percent(amount, self.bidFee.value());
        if fee == 0 && self.bidFee.value() > 0 && amount > 0 {
            return 1;
        }
        fee
    }

    fn get_amounts(&self, amount: u64) -> RoyaltyAmounts {
        let mut creator_amount: u64 = 0;
        if self.creatorRoyalty.value() > 0 {
            creator_amount = calc_percent(amount, self.creatorRoyalty.value());
            if creator_amount == 0 && self.creatorRoyalty.value() > 0 && amount > 0 {
                creator_amount = 1;
            }
        }

        let fees = get_nft_fees(self.akitaDAO.value());
        let min = fees.auctionSaleImpactTaxMin;
        let max = fees.auctionSaleImpactTaxMax;
        let mut akita_amount: u64 = 0;
        let mut akita_tax_rate: u64 = 0;
        if max > 0 {
            let impact = get_user_impact(self.akitaDAO.value(), self.seller.value());
            akita_tax_rate = impact_range(impact, min, max);
            akita_amount = calc_percent(amount, akita_tax_rate);
            if akita_amount == 0 && amount > 0 {
                akita_amount = 1;
            }
        }

        let mut marketplace_amount: u64 = 0;
        if self.marketplaceRoyalties.value() > 0 {
            marketplace_amount = calc_percent(amount, self.marketplaceRoyalties.value());
            if marketplace_amount == 0 && self.marketplaceRoyalties.value() > 0 && amount > 0 {
                marketplace_amount = 1;
            }
        }

        if creator_amount + akita_amount + (2 * marketplace_amount) > amount {
            creator_amount = calc_percent(amount, self.creatorRoyalty.value());
            akita_amount = calc_percent(amount, akita_tax_rate);
            marketplace_amount = calc_percent(amount, self.marketplaceRoyalties.value());
        }

        let seller_amount = amount - (creator_amount + akita_amount + (2 * marketplace_amount));
        RoyaltyAmounts {
            creator: creator_amount,
            akita: akita_amount,
            marketplace: marketplace_amount,
            seller: seller_amount,
        }
    }

    fn transfer_purchase_to_buyer(&self, buyer: Address) {
        if self.isPrizeBox.value() {
            arc4::abi_call_1::<Address>(
                AppId(self.prize.value()),
                SEL_PRIZE_BOX_TRANSFER,
                buyer,
            );
            return;
        }

        let prize_amount = intrinsics::asset_holding_balance(
            global::current_application_address(),
            AssetId(self.prize.value()),
        )
        .0;

        if buyer.is_opted_in_asset(AssetId(self.prize.value())) {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.prize.value()));
            itxn::field_asset_close_to(buyer);
            itxn::field_fee(0);
            itxn::submit();
        } else {
            let mut allocations = avm_sdk::Array::<(Address, u64)>::new();
            allocations.push((buyer, prize_amount));
            let _ = create_instant_disbursement(
                self.akitaDAO.value(),
                self.prize.value(),
                0,
                MAX_UINT64,
                allocations,
                prize_amount,
                true,
                global::zero_address(),
            );
        }
    }

    fn send_bid_asset(&self, receiver: Address, amount: u64) {
        if self.bidAsset.value() == 0 {
            if can_receive_algo(receiver, amount) {
                itxn::pay(receiver, amount);
            }
        } else {
            itxn::asset_transfer(AssetId(self.bidAsset.value()), receiver, amount);
        }
    }

    fn send_bid_asset_or_disburse(&self, receiver: Address, amount: u64) -> u64 {
        let bid_asset = self.bidAsset.value();
        if bid_asset == 0 || receiver.is_opted_in_asset(AssetId(bid_asset)) {
            self.send_bid_asset(receiver, amount);
            return 0;
        }
        let mut allocations = avm_sdk::Array::<(Address, u64)>::new();
        allocations.push((receiver, amount));
        let (_id, cost) = create_instant_disbursement(
            self.akitaDAO.value(),
            bid_asset,
            0,
            MAX_UINT64,
            allocations,
            amount,
            false,
            global::zero_address(),
        );
        cost
    }

    fn complete_algo_payments(&self, amount: u64, buy_side_marketplace: Address) {
        let amounts = self.get_amounts(amount);
        let akita_amount = if self.isPrizeBox.value() {
            amounts.akita + amounts.creator
        } else {
            amounts.akita
        };
        let mut leftover = akita_amount;
        if akita_amount > 0 {
            let escrow_app = self.akitaDAOEscrow.value().app;
            let info = send_referral_payment_to(
                self.akitaDAO.value(),
                self.sellerReferrer.value(),
                0,
                akita_amount,
                AppId(escrow_app).address(),
            );
            leftover = info.leftover;
        }
        let _ = send_to_akita_escrow(
            self.akitaDAO.value(),
            self.akitaDAOEscrow.value(),
            self.bidAsset.value(),
            leftover,
        );
        self.send_bid_asset(self.marketplace.value(), amounts.marketplace);
        self.send_bid_asset(buy_side_marketplace, amounts.marketplace);
        self.send_bid_asset(self.seller.value(), amounts.seller);
        if !self.isPrizeBox.value() {
            self.send_bid_asset(AssetId(self.prize.value()).creator(), amounts.creator);
        }
    }

    fn complete_asa_payments(&self, amount: u64, buy_side_marketplace: Address) {
        let amounts = self.get_amounts(amount);
        let akita_amount = if self.isPrizeBox.value() {
            amounts.akita + amounts.creator
        } else {
            amounts.akita
        };
        let mut leftover = akita_amount;
        if akita_amount > 0 {
            let escrow_app = self.akitaDAOEscrow.value().app;
            let info = send_referral_payment_to(
                self.akitaDAO.value(),
                self.sellerReferrer.value(),
                self.bidAsset.value(),
                akita_amount,
                AppId(escrow_app).address(),
            );
            leftover = info.leftover;
        }
        let _ = send_to_akita_escrow(
            self.akitaDAO.value(),
            self.akitaDAOEscrow.value(),
            self.bidAsset.value(),
            leftover,
        );
        let _ = self.send_bid_asset_or_disburse(self.marketplace.value(), amounts.marketplace);
        let _ = self.send_bid_asset_or_disburse(buy_side_marketplace, amounts.marketplace);
        let _ = self.send_bid_asset_or_disburse(self.seller.value(), amounts.seller);
        if !self.isPrizeBox.value() {
            let _ = self.send_bid_asset_or_disburse(
                AssetId(self.prize.value()).creator(),
                amounts.creator,
            );
        }
    }

    fn get_winner_weight_box_info(&self) -> (u64, u64, u64) {
        let mut starting_index = self.findWinnerCursors.value().startingIndex;
        let mut current_range_start = self.findWinnerCursors.value().currentRangeStart;
        let box_count = self.weightsBoxCount.value();
        let winning_ticket = self.winningTicket.value();
        let mut skipped: u64 = 0;

        let ahead = box_count - starting_index / CHUNK_SIZE;
        if starting_index % CHUNK_SIZE == 0 && ahead > 4 {
            let count = if ahead < MAX_BOX_SKIPS_PER_CALL {
                ahead
            } else {
                MAX_BOX_SKIPS_PER_CALL
            };
            avm_sdk::ensure_budget(count * 60 + 300);
        }

        while skipped < MAX_BOX_SKIPS_PER_CALL
            && starting_index % CHUNK_SIZE == 0
            && starting_index / CHUNK_SIZE < box_count
        {
            let box_stake = self.box_total(starting_index / CHUNK_SIZE);
            if winning_ticket < current_range_start + box_stake {
                break;
            }
            starting_index += CHUNK_SIZE;
            current_range_start += box_stake;
            skipped += 1;
        }

        (starting_index, current_range_start, skipped)
    }

    fn set_new_bid(&self, id: u64, bid_amount: u64, marketplace: Address) {
        self.bids.set(
            id,
            BidInfo {
                account: tx::sender(),
                amount: bid_amount,
                marketplace,
                refunded: false,
            },
        );

        if self.bidFee.value() > 0 {
            if self.bidsByAddress.exists(tx::sender()) {
                let loc = self.bidsByAddress.get(tx::sender());
                self.set_weight(loc, bid_amount);
            } else {
                let loc = self.uniqueAddressCount.value();
                self.allocate_weight(loc);
                self.bidsByAddress.set(tx::sender(), loc);
                self.locations.set(loc, tx::sender());
                self.uniqueAddressCount.set(loc + 1);
                self.set_weight(loc, bid_amount);
            }
        } else if !self.bidsByAddress.exists(tx::sender()) {
            self.bidsByAddress.set(tx::sender(), 0);
        }
    }

    fn record_bid(&self, id: u64, bid_amount: u64, marketplace: Address) {
        self.set_new_bid(id, bid_amount, marketplace);

        if global::latest_timestamp() > self.endTimestamp.value() - SNIPE_RANGE {
            self.endTimestamp
                .set(self.endTimestamp.value() + SNIPE_EXTENSION);
        }

        if self.bidFee.value() > 0 {
            let fee = self.get_bid_fee(bid_amount);
            self.raffleAmount.set(self.raffleAmount.value() + fee);
        }

        self.highestBid.set(bid_amount);
    }

    fn create_bid(&self, payment: PaymentTransaction, marketplace: Address) {
        assert_plain_payment(payment);
        self.assert_not_self_outbid();
        let id = self.new_bid_id();
        let mbr = self.bid_mbr() + sponsor_cost(payment.sender(), tx::sender());
        let minimum_bid_amount = self.get_minimum_bid_amount_impl();

        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            payment.amount() >= minimum_bid_amount + mbr,
            "errIpay"
        );
        let bid_amount = payment.amount() - mbr;
        self.record_bid(id, bid_amount, marketplace);
        record_payer(self.bids.box_key(id), payment.sender(), tx::sender());
    }

    fn create_bid_asa(
        &self,
        payment: PaymentTransaction,
        asset_xfer: AssetTransferTxn,
        marketplace: Address,
    ) {
        assert_plain_payment(payment);
        assert_safe_asset_transfer(asset_xfer, tx::sender());
        self.assert_not_self_outbid();
        let id = self.new_bid_id();
        let mbr = self.bid_mbr() + sponsor_cost(payment.sender(), tx::sender());

        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(payment.amount() == mbr, "errIpay");

        let bid_amount = asset_xfer.asset_amount();
        let minimum_bid_amount = self.get_minimum_bid_amount_impl();

        avm_sdk::logged_assert!(
            asset_xfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        avm_sdk::logged_assert!(
            asset_xfer.asset_amount() >= minimum_bid_amount,
            "errIxfr"
        );
        avm_sdk::logged_assert!(asset_xfer.xfer_asset().0 == self.bidAsset.value(), "errIxfr");

        self.record_bid(id, bid_amount, marketplace);
        record_payer(self.bids.box_key(id), payment.sender(), tx::sender());
    }

    fn get_minimum_bid_amount_impl(&self) -> u64 {
        if self.highestBid.value() > 0 {
            return self.highestBid.value() + self.bidMinimumIncrease.value();
        }
        self.startingBid.value()
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        prize: u64,
        isPrizeBox: bool,
        bidAsset: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        funder: FunderInfo,
        seller: Address,
        creatorRoyalty: u64,
        gateID: u64,
        marketplace: Address,
        version: String,
        akitaConfig: AkitaConfig,
        sellerReferrer: Address,
    ) {
        avm_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errMbff"
        );

        self.prize.set(prize);
        self.isPrizeBox.set(isPrizeBox);
        self.prizeClaimed.set(false);
        if bidAsset != 0 {
            avm_sdk::logged_assert!(AssetId(bidAsset).total() > 0, "errIast");
        }
        self.bidAsset.set(bidAsset);
        self.bidFee.set(bidFee);
        self.startingBid.set(startingBid);
        self.bidMinimumIncrease.set(bidMinimumIncrease);
        self.startTimestamp.set(startTimestamp);
        self.endTimestamp.set(endTimestamp);
        self.funder.set(funder);
        self.seller.set(seller);
        self.creatorRoyalty.set(creatorRoyalty);
        self.gateID.set(gateID);
        self.marketplace.set(marketplace);
        self.sellerReferrer.set(sellerReferrer);

        avm_sdk::logged_assert!(
            AppId(akitaConfig.akitaDAO).address() != global::zero_address(),
            "errIapp"
        );
        self.akitaDAO.set(akitaConfig.akitaDAO);
        self.akitaDAOEscrow.set(akitaConfig.akitaDAOEscrow);

        self.version.set(version);

        self.findWinnerCursors.set(FindWinnerCursors {
            startingIndex: 0,
            currentRangeStart: 1,
        });
        self.raffleWinner.set(global::zero_address());
        self.salt.set(tx::tx_id());
        let fees = get_nft_fees(self.akitaDAO.value());
        self.marketplaceRoyalties
            .set(fees.auctionComposablePercentage);
    }

    #[avm_sdk::method(name = "init")]
    pub fn init_auction(&self, payment: PaymentTransaction, weightListLength: u64) {
        let _ = weightListLength;
        avm_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        avm_sdk::logged_assert!(self.bidFee.value() > 0, "errNapp");
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(payment.amount() == self.mbr().weights, "errIpay");
        let _ = self.weightTotals.create(0);
    }

    #[avm_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn delete_application(&self) {
        avm_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        let expected_refund_count: u64 = if self.bidID.value() > 1 {
            self.bidID.value() - 2
        } else {
            0
        };
        avm_sdk::logged_assert!(
            self.refundCount.value() == expected_refund_count,
            "errNarc"
        );
        avm_sdk::logged_assert!(self.prizeClaimed.value(), "errPznc");
        avm_sdk::logged_assert!(
            self.bidFee.value() == 0 || self.rafflePrizeClaimed.value(),
            "errRwhc"
        );
        let refunds_complete = self.bidID.value() == self.refundMBRCursor.value();
        avm_sdk::logged_assert!(refunds_complete, "errNarc");
        avm_sdk::logged_assert!(self.weightsBoxCount.value() == 0, "errShbb");
        let _ = self.weightTotals.delete();

        let current_app = global::current_application_address();
        if !self.isPrizeBox.value()
            && current_app.is_opted_in_asset(AssetId(self.prize.value()))
        {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.prize.value()));
            itxn::field_asset_close_to(global::creator_address());
            itxn::field_fee(0);
            itxn::submit();
        }

        if self.bidAsset.value() != 0
            && current_app.is_opted_in_asset(AssetId(self.bidAsset.value()))
        {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.bidAsset.value()));
            itxn::field_asset_close_to(global::creator_address());
            itxn::field_fee(0);
            itxn::submit();
        }

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "cancel", allow_actions = ["DeleteApplication"])]
    pub fn cancel(&self) {
        avm_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        avm_sdk::logged_assert!(
            global::latest_timestamp() < self.startTimestamp.value(),
            "errAast"
        );
        avm_sdk::logged_assert!(self.weightsBoxCount.value() == 0, "errShbb");
        let _ = self.weightTotals.delete();

        self.return_prize_to_seller();

        if self.bidAsset.value() != 0 {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.bidAsset.value()));
            itxn::field_asset_close_to(global::creator_address());
            itxn::field_fee(0);
            itxn::submit();
        }

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    // AUCTION METHODS ------------------------------------------------------------------------

    #[avm_sdk::method(name = "gatedBid")]
    pub fn gated_bid(
        &self,
        payment: PaymentTransaction,
        gateTxn: avm_sdk::gtxn::AppCallTxn,
        marketplace: Address,
        wallet: u64,
    ) {
        self.assert_gated(gateTxn.group_index(), false, wallet);
        self.create_bid(payment, marketplace);
    }

    #[avm_sdk::method(name = "gatedBid")]
    pub fn legacy_gated_bid(
        &self,
        payment: PaymentTransaction,
        gateTxn: avm_sdk::gtxn::AppCallTxn,
        marketplace: Address,
    ) {
        self.assert_gated(gateTxn.group_index(), true, 0);
        self.create_bid(payment, marketplace);
    }

    #[avm_sdk::method(name = "bid")]
    pub fn bid(&self, payment: PaymentTransaction, marketplace: Address) {
        self.assert_ungated();
        self.create_bid(payment, marketplace);
    }

    #[avm_sdk::method(name = "gatedBidAsa")]
    pub fn gated_bid_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        gateTxn: avm_sdk::gtxn::AppCallTxn,
        marketplace: Address,
        wallet: u64,
    ) {
        self.assert_gated(gateTxn.group_index(), false, wallet);
        self.create_bid_asa(payment, assetXfer, marketplace);
    }

    #[avm_sdk::method(name = "gatedBidAsa")]
    pub fn legacy_gated_bid_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        gateTxn: avm_sdk::gtxn::AppCallTxn,
        marketplace: Address,
    ) {
        self.assert_gated(gateTxn.group_index(), true, 0);
        self.create_bid_asa(payment, assetXfer, marketplace);
    }

    #[avm_sdk::method(name = "bidAsa")]
    pub fn bid_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
    ) {
        self.assert_ungated();
        self.create_bid_asa(payment, assetXfer, marketplace);
    }

    #[avm_sdk::method(name = "refundBid")]
    pub fn refund_bid(&self, id: u64) {
        let (receiver, return_amount) = self.mark_refunded(id);
        if self.bidAsset.value() == 0 {
            itxn::pay(receiver, return_amount);
        } else {
            self.send_bid_asset(receiver, return_amount);
        }
    }

    fn mark_refunded(&self, id: u64) -> (Address, u64) {
        avm_sdk::logged_assert!(id < self.bidID.value() - 1, "errCrmr");
        avm_sdk::logged_assert!(self.bids.exists(id), "errBnfd");
        let mut bid = self.bids.get(id);
        avm_sdk::logged_assert!(!bid.refunded, "errBarf");
        bid.refunded = true;
        self.bids.set(id, bid);

        let fee = self.get_bid_fee(bid.amount);
        let return_amount = bid.amount - fee;
        self.refundCount.set(self.refundCount.value() + 1);
        (bid.account, return_amount)
    }

    fn commit_draw_round(&self) {
        self.raffleRound.set(
            (global::round() + DRAW_DELAY_ROUNDS + BEACON_ROUND_INTERVAL - 1)
                / BEACON_ROUND_INTERVAL
                * BEACON_ROUND_INTERVAL,
        );
    }

    #[avm_sdk::method(name = "raffle")]
    pub fn raffle(&self) {
        avm_sdk::logged_assert!(
            global::latest_timestamp() > self.endTimestamp.value(),
            "errAhne"
        );
        avm_sdk::logged_assert!(self.bidFee.value() > 0, "errNapp");
        avm_sdk::logged_assert!(self.winningTicket.value() == 0, "errWadr");
        avm_sdk::logged_assert!(
            self.raffleWinner.value() == global::zero_address(),
            "errWafd"
        );
        avm_sdk::logged_assert!(!self.rafflePrizeClaimed.value(), "errRapc");

        if self.raffleRound.value() == 0 {
            self.exclude_winner_weight();
            if self.weightedBidTotal.value() == 0 {
                self.settle_without_raffle();
                return;
            }
            if self.weightedBidTotal.value() == 1 {
                self.winningTicket.set(1);
                return;
            }
            self.commit_draw_round();
            return;
        }

        avm_sdk::logged_assert!(
            global::round() >= self.raffleRound.value() + BEACON_LAG_ROUNDS,
            "errNetm"
        );

        let vrf_beacon = get_other_app_list(self.akitaDAO.value()).vrfBeacon;
        let seed: Bytes = arc4::abi_call_2_ret::<u64, Bytes, Bytes>(
            AppId(vrf_beacon),
            SEL_VRF_BEACON_GET,
            self.raffleRound.value(),
            self.salt.value(),
        );

        if seed.len() == 0 {
            avm_sdk::logged_assert!(
                global::round() >= self.raffleRound.value() + BEACON_MAX_WAIT_ROUNDS,
                "errBnrd"
            );
            self.vrfFailureCount.set(self.vrfFailureCount.value() + 1);
            self.commit_draw_round();
            return;
        }

        let seed16 = seed.extract(0, 16);
        let state0 = pcg32_init(seed16.extract_u64(0), PCG_FIRST_INCREMENT);
        let state1 = pcg32_init(seed16.extract_u64(8), PCG_SECOND_INCREMENT);

        let mut upper_bound = self.weightedBidTotal.value();
        if upper_bound < MAX_UINT64 {
            upper_bound += 1;
        }
        let win = pcg64_random_one(state0, state1, 1, upper_bound);
        self.winningTicket.set(win);
    }

    #[avm_sdk::method(name = "findWinner")]
    pub fn find_winner(&self, mut iterationAmount: u64) {
        avm_sdk::logged_assert!(self.bidFee.value() > 0, "errNapp");
        avm_sdk::logged_assert!(
            global::latest_timestamp() > self.endTimestamp.value(),
            "errAhne"
        );
        avm_sdk::logged_assert!(self.winningTicket.value() != 0, "errWnnf");
        avm_sdk::logged_assert!(
            self.raffleWinner.value() == global::zero_address(),
            "errWafd"
        );

        let (starting_index, starting_range_start, skipped) = self.get_winner_weight_box_info();
        let mut current_range_start = starting_range_start;

        if skipped == MAX_BOX_SKIPS_PER_CALL {
            self.findWinnerCursors.set(FindWinnerCursors {
                startingIndex: starting_index,
                currentRangeStart: current_range_start,
            });
            return;
        }

        if starting_index >= self.uniqueAddressCount.value() {
            self.reset_draw();
            return;
        }

        let remainder = self.uniqueAddressCount.value() - starting_index;
        if remainder <= iterationAmount {
            iterationAmount = remainder;
        }

        let chunk_offset = starting_index % CHUNK_SIZE;
        let remaining_in_chunk = CHUNK_SIZE - chunk_offset;
        if iterationAmount > remaining_in_chunk {
            iterationAmount = remaining_in_chunk;
        }

        avm_sdk::ensure_budget(iterationAmount * 60);

        let winning_ticket = self.winningTicket.value();
        let weights_box = self.weights.box_at(starting_index / CHUNK_SIZE);
        let mut i: u64 = 0;
        while i < iterationAmount {
            let current_range_end = current_range_start
                + weights_box.extract((chunk_offset + i) * 8, 8).as_u64();
            if winning_ticket >= current_range_start && winning_ticket < current_range_end {
                self.raffleWinner
                    .set(self.locations.get(starting_index + i));
            }
            current_range_start = current_range_end;
            i += 1;
        }

        self.findWinnerCursors.set(FindWinnerCursors {
            startingIndex: starting_index + iterationAmount,
            currentRangeStart: current_range_start,
        });
    }

    #[avm_sdk::method(name = "refundMBR")]
    pub fn refund_mbr(&self, mut iterationAmount: u64) {
        avm_sdk::logged_assert!(self.prizeClaimed.value(), "errPznc");
        avm_sdk::logged_assert!(
            self.bidFee.value() == 0
                || self.raffleWinner.value() != global::zero_address()
                || self.rafflePrizeClaimed.value(),
            "errWnfd"
        );
        avm_sdk::logged_assert!(
            self.bidID.value() != self.refundMBRCursor.value(),
            "errArfc"
        );

        let starting_index = self.refundMBRCursor.value();
        let remainder = self.bidID.value() - self.refundMBRCursor.value();
        if remainder <= iterationAmount {
            iterationAmount = remainder;
        }

        avm_sdk::ensure_budget(iterationAmount * 220);

        let mbr = self.mbr();
        let bids_fee = mbr.bids;
        let bids_by_address_fee = mbr.bidsByAddress;
        let locations_fee = mbr.locations;

        let mut i = starting_index;
        while i < starting_index + iterationAmount {
            let bid = self.bids.get(i);
            let refunded = bid.refunded;
            let account = bid.account;
            let mut disbursement_cost: u64 = 0;
            if !refunded && i != self.bidID.value() - 1 {
                let (receiver, return_amount) = self.mark_refunded(i);
                disbursement_cost = self.send_bid_asset_or_disburse(receiver, return_amount);
            }

            let mut refund_amount = bids_fee;
            let _ = self.bids.delete(i);
            if self.bidsByAddress.exists(account) {
                let loc = self.bidsByAddress.get(account);
                let _ = self.bidsByAddress.delete(account);
                refund_amount += bids_by_address_fee;
                if self.locations.exists(loc) {
                    let _ = self.locations.delete(loc);
                    self.release_weight_slot();
                    refund_amount += locations_fee;
                }
            }

            let record = self.bids.box_key(i);
            let (payee, total) = release_deposit(record, account, refund_amount);
            if total > disbursement_cost
                && can_receive_algo(payee, total - disbursement_cost)
            {
                itxn::pay(payee, total - disbursement_cost);
            }
            i += 1;
        }

        self.refundMBRCursor
            .set(self.refundMBRCursor.value() + iterationAmount);
    }

    #[avm_sdk::method(name = "claimPrize")]
    pub fn claim_prize(&self) {
        avm_sdk::logged_assert!(
            global::latest_timestamp() > self.endTimestamp.value(),
            "errAhne"
        );
        avm_sdk::logged_assert!(!self.prizeClaimed.value(), "errPacl");

        if self.bidID.value() == 1 {
            self.return_prize_to_seller();
            self.prizeClaimed.set(true);
            self.rafflePrizeClaimed.set(true);
            return;
        }

        let winning_bid = self.bids.get(self.bidID.value() - 1);
        self.transfer_purchase_to_buyer(winning_bid.account);

        if self.bidAsset.value() == 0 {
            self.complete_algo_payments(winning_bid.amount, winning_bid.marketplace);
        } else {
            self.complete_asa_payments(winning_bid.amount, winning_bid.marketplace);
        }

        self.prizeClaimed.set(true);
    }

    #[avm_sdk::method(name = "claimRafflePrize")]
    pub fn claim_raffle_prize(&self) {
        avm_sdk::logged_assert!(
            self.raffleWinner.value() != global::zero_address(),
            "errWnfd"
        );
        avm_sdk::logged_assert!(!self.rafflePrizeClaimed.value(), "errRapc");

        let pool = self.raffle_pool();
        let fees = get_nft_fees(self.akitaDAO.value());
        let akita_fee = calc_percent(pool, fees.auctionRafflePercentage);
        let leftover = pool - akita_fee;

        let _ = send_to_akita_escrow(
            self.akitaDAO.value(),
            self.akitaDAOEscrow.value(),
            self.bidAsset.value(),
            akita_fee,
        );
        let _ = self.send_bid_asset_or_disburse(self.raffleWinner.value(), leftover);
        self.rafflePrizeClaimed.set(true);
    }

    #[avm_sdk::method(name = "clearWeightsBoxes")]
    pub fn clear_weights_boxes(&self, iterationAmount: u64) -> u64 {
        let _ = iterationAmount;
        let pre_start_cancel = tx::sender() == self.seller.value()
            && self.bidID.value() == 1
            && global::latest_timestamp() < self.startTimestamp.value();
        if !pre_start_cancel {
            avm_sdk::logged_assert!(
                global::latest_timestamp() > self.endTimestamp.value(),
                "errAhne"
            );
            avm_sdk::logged_assert!(self.prizeClaimed.value(), "errPznc");
            avm_sdk::logged_assert!(
                self.bidFee.value() == 0 || self.rafflePrizeClaimed.value(),
                "errRnpc"
            );
            avm_sdk::logged_assert!(
                self.bidID.value() == self.refundMBRCursor.value(),
                "errNarc"
            );
        }

        if !self.weightTotals.exists() {
            return 0;
        }
        let _ = self.weightTotals.delete();

        let return_amount = self.mbr().weights;
        let funder_account = self.funder.value().account;
        if can_receive_algo(funder_account, return_amount) {
            itxn::pay(funder_account, return_amount);
        }
        return_amount
    }

    // READ ONLY METHODS ----------------------------------------------------------------------

    #[avm_sdk::method(name = "mbr", readonly)]
    pub fn mbr(&self) -> AuctionMBRData {
        AuctionMBRData {
            bids: AUCTION_MBR_BIDS + self.refund_deposit(),
            weights: AUCTION_MBR_WEIGHTS,
            bidsByAddress: AUCTION_MBR_BIDS_BY_ADDRESS,
            locations: AUCTION_MBR_LOCATIONS,
        }
    }

    #[avm_sdk::method(name = "isLive", readonly)]
    pub fn is_live(&self) -> bool {
        self.is_live_impl()
    }

    #[avm_sdk::method(name = "hasBid", readonly)]
    pub fn has_bid(&self, address: Address) -> bool {
        self.bidsByAddress.exists(address)
    }

    #[avm_sdk::method(name = "getMinimumBidAmount", readonly)]
    pub fn get_minimum_bid_amount(&self) -> u64 {
        self.get_minimum_bid_amount_impl()
    }

    #[avm_sdk::method(name = "updateAkitaDAOEscrow")]
    pub fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akitaDAO.value());
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}

    #[avm_sdk::method(name = "optin")]
    pub fn optin(&self, payment: PaymentTransaction, asset: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errForb"
        );
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        avm_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance(),
            "errIpma"
        );
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
    }
}
