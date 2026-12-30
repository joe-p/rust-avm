//! Port of Akita's `Auction` (`smart_contracts/auction/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AssetTransferTxn, PaymentTransaction};
use puya_sdk::{
    Address, AppId, AssetId, Box, BoxMap, Bytes, GlobalState, String, TxnType, assert, global,
    intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Auction",
)]
pub struct Auction {
    prize: GlobalState<u64>,
    #[state(name = "isPrizeBox")]
    is_prize_box: GlobalState<bool>,
    #[state(name = "prizeClaimed")]
    prize_claimed: GlobalState<bool>,
    #[state(name = "bidAsset")]
    bid_asset: GlobalState<u64>,
    #[state(name = "bidFee")]
    bid_fee: GlobalState<u64>,
    #[state(name = "startingBid")]
    starting_bid: GlobalState<u64>,
    #[state(name = "bidMinimumIncrease")]
    bid_minimum_increase: GlobalState<u64>,
    #[state(name = "startTimestamp")]
    start_timestamp: GlobalState<u64>,
    #[state(name = "endTimestamp")]
    end_timestamp: GlobalState<u64>,
    seller: GlobalState<Address>,
    #[state(name = "creatorRoyalty")]
    creator_royalty: GlobalState<u64>,
    marketplace: GlobalState<Address>,
    #[state(name = "marketplaceRoyalties")]
    marketplace_royalties: GlobalState<u64>,
    #[state(name = "gateID")]
    gate_id: GlobalState<u64>,
    #[state(name = "vrfFailureCount")]
    vrf_failure_count: GlobalState<u64>,
    #[state(name = "refundCount")]
    refund_count: GlobalState<u64>,
    #[state(name = "bidTotal")]
    bid_total: GlobalState<arc4::UInt128>,
    #[state(name = "weightedBidTotal")]
    weighted_bid_total: GlobalState<u64>,
    #[state(name = "highestBid")]
    highest_bid: GlobalState<u64>,
    #[state(name = "bidID")]
    bid_id: GlobalState<u64>,
    #[state(name = "raffleAmount")]
    raffle_amount: GlobalState<u64>,
    #[state(name = "rafflePrizeClaimed")]
    raffle_prize_claimed: GlobalState<bool>,
    #[state(name = "uniqueAddressCount")]
    unique_address_count: GlobalState<u64>,
    #[state(name = "weightsBoxCount")]
    weights_box_count: GlobalState<u64>,
    #[state(name = "findWinnerCursors")]
    find_winner_cursors: GlobalState<FindWinnerCursors>,
    #[state(name = "refundMBRCursor")]
    refund_mbr_cursor: GlobalState<u64>,
    #[state(name = "winningTicket")]
    winning_ticket: GlobalState<u64>,
    #[state(name = "raffleWinner")]
    raffle_winner: GlobalState<Address>,
    salt: GlobalState<Bytes>,
    #[state(name = "raffleRound")]
    raffle_round: GlobalState<u64>,
    #[state(name = "sellerReferrer")]
    seller_referrer: GlobalState<Address>,
    // The shared fee-generator base state (`version`, `akitaDAO`, `akitaDAOEscrow`)
    // comes from the `FeeGeneratorState` trait implemented below.
    funder: GlobalState<FunderInfo>,
    #[state(key = "t", name = "weightTotals")]
    weight_totals: Box<Bytes>,
    #[state(key_prefix = "b")]
    bids: BoxMap<u64, BidInfo>,
    #[state(key_prefix = "w")]
    weights: BoxMap<u64, Bytes>,
    #[state(key_prefix = "a", name = "bidsByAddress")]
    bids_by_address: BoxMap<Address, u64>,
    #[state(key_prefix = "l")]
    locations: BoxMap<u64, Address>,
}

impl AkitaBaseState for Auction {}
impl FeeGeneratorState for Auction {}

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
    puya_sdk::logged_assert!(upper_bound > 1, "errIrbd");
    puya_sdk::logged_assert!(lower_bound < upper_bound - 1, "errIrbd");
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

#[puya_sdk::contract(
    name = "Auction",
)]
impl Auction {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.vrf_failure_count.set(0);
        self.refund_count.set(0);
        self.weighted_bid_total.set(0);
        self.highest_bid.set(0);
        self.bid_id.set(1);
        self.raffle_amount.set(0);
        self.raffle_prize_claimed.set(false);
        self.unique_address_count.set(0);
        self.weights_box_count.set(0);
        self.refund_mbr_cursor.set(1);
        self.winning_ticket.set(0);
        self.raffle_round.set(0);
    }

    fn new_bid_id(&self) -> u64 {
        let id = self.bid_id.value();
        self.bid_id.set(id + 1);
        id
    }

    fn set_weight(&self, loc: u64, weight: u64) {
        let box_num = loc / CHUNK_SIZE;
        let last = self.weight_of(loc);
        self.weights
            .box_at(box_num)
            .replace((loc % CHUNK_SIZE) * 8, Bytes::from_u64(weight));
        self.weight_totals.replace(
            box_num * 8,
            Bytes::from_u64(self.box_total(box_num) - last + weight),
        );
        self.weighted_bid_total
            .set(self.weighted_bid_total.value() - last + weight);
    }

    fn weight_of(&self, loc: u64) -> u64 {
        self.weights
            .box_at(loc / CHUNK_SIZE)
            .extract((loc % CHUNK_SIZE) * 8, 8)
            .as_u64()
    }

    fn box_total(&self, box_num: u64) -> u64 {
        self.weight_totals.extract(box_num * 8, 8).as_u64()
    }

    fn allocate_weight(&self, loc: u64) {
        let box_num = loc / CHUNK_SIZE;
        let slot = loc % CHUNK_SIZE;
        if slot != 0 {
            self.weights.box_at(box_num).resize((slot + 1) * 8);
            return;
        }
        puya_sdk::logged_assert!(box_num < MAX_WEIGHTS_BOXES, "errTmpt");
        let _ = self.weights.box_at(box_num).create_with_size(8);
        self.weight_totals.resize((box_num + 1) * 8);
        self.weights_box_count.set(box_num + 1);
    }

    fn release_weight_slot(&self) {
        let count = self.weights_box_count.value();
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
        self.weight_totals.resize(box_num * 8);
        self.weights_box_count.set(box_num);
    }

    fn refund_deposit(&self) -> u64 {
        if self.bid_asset.value() == 0 {
            0
        } else {
            AUCTION_REFUND_DISBURSEMENT_MBR - AUCTION_MBR_BIDS
        }
    }

    fn raffle_pool(&self) -> u64 {
        self.raffle_amount.value() - self.get_bid_fee(self.highest_bid.value())
    }

    fn exclude_winner_weight(&self) {
        if self.bid_id.value() == 1 {
            return;
        }
        let bid = self.bids.get(self.bid_id.value() - 1);
        let account = bid.account;
        if !self.bids_by_address.exists(account) {
            return;
        }
        self.set_weight(self.bids_by_address.get(account), 0);
    }

    fn settle_without_raffle(&self) {
        let _ = send_to_akita_escrow(
            self.akita_dao().value(),
            self.akita_dao_escrow().value(),
            self.bid_asset.value(),
            self.raffle_pool(),
        );
        self.raffle_prize_claimed.set(true);
    }

    fn reset_draw(&self) {
        self.winning_ticket.set(0);
        self.raffle_round.set(0);
        self.find_winner_cursors.set(FindWinnerCursors {
            startingIndex: 0,
            currentRangeStart: 1,
        });
    }

    fn return_prize_to_seller(&self) {
        self.transfer_purchase_to_buyer(self.seller.value());
    }

    fn assert_not_self_outbid(&self) {
        if self.bid_fee.value() > 0 && self.bid_id.value() > 1 {
            let last_bid = self.bids.get(self.bid_id.value() - 1);
            puya_sdk::logged_assert!(last_bid.account != tx::sender(), "errCobs");
        }
    }

    fn is_live_impl(&self) -> bool {
        global::latest_timestamp() >= self.start_timestamp.value()
            && global::latest_timestamp() <= self.end_timestamp.value()
    }

    fn assert_gated(&self, gate_idx: u64, legacy: bool, wallet: u64) {
        puya_sdk::logged_assert!(self.is_live_impl(), "errAnlv");
        let passed = if legacy {
            let origin = legacy_origin_or_txn_sender(legacy_wallet_of(
                self.akita_dao().value(),
                tx::sender(),
            ));
            gate_check(
                gate_idx,
                self.akita_dao().value(),
                origin,
                self.gate_id.value(),
            )
        } else {
            let p = principal_of(self.akita_dao().value(), wallet);
            gate_check_ctx(
                gate_idx,
                self.akita_dao().value(),
                gate_ctx(p),
                self.gate_id.value(),
            )
        };
        puya_sdk::logged_assert!(passed, "errFgte");
    }

    fn assert_ungated(&self) {
        puya_sdk::logged_assert!(self.is_live_impl(), "errAnlv");
        puya_sdk::logged_assert!(self.gate_id.value() == 0, "errHgte");
    }

    fn bid_mbr(&self) -> u64 {
        let data = self.mbr();
        let mut mbr = data.bids;
        if !self.bids_by_address.exists(tx::sender()) {
            mbr += data.bidsByAddress;
            if self.bid_fee.value() > 0 {
                mbr += data.locations;
            }
        }
        mbr
    }

    fn get_bid_fee(&self, amount: u64) -> u64 {
        let fee = calc_percent(amount, self.bid_fee.value());
        if fee == 0 && self.bid_fee.value() > 0 && amount > 0 {
            return 1;
        }
        fee
    }

    fn get_amounts(&self, amount: u64) -> RoyaltyAmounts {
        let mut creator_amount: u64 = 0;
        if self.creator_royalty.value() > 0 {
            creator_amount = calc_percent(amount, self.creator_royalty.value());
            if creator_amount == 0 && self.creator_royalty.value() > 0 && amount > 0 {
                creator_amount = 1;
            }
        }

        let fees = get_nft_fees(self.akita_dao().value());
        let min = fees.auctionSaleImpactTaxMin;
        let max = fees.auctionSaleImpactTaxMax;
        let mut akita_amount: u64 = 0;
        let mut akita_tax_rate: u64 = 0;
        if max > 0 {
            let impact = get_user_impact(self.akita_dao().value(), self.seller.value());
            akita_tax_rate = impact_range(impact, min, max);
            akita_amount = calc_percent(amount, akita_tax_rate);
            if akita_amount == 0 && amount > 0 {
                akita_amount = 1;
            }
        }

        let mut marketplace_amount: u64 = 0;
        if self.marketplace_royalties.value() > 0 {
            marketplace_amount = calc_percent(amount, self.marketplace_royalties.value());
            if marketplace_amount == 0 && self.marketplace_royalties.value() > 0 && amount > 0 {
                marketplace_amount = 1;
            }
        }

        if creator_amount + akita_amount + (2 * marketplace_amount) > amount {
            creator_amount = calc_percent(amount, self.creator_royalty.value());
            akita_amount = calc_percent(amount, akita_tax_rate);
            marketplace_amount = calc_percent(amount, self.marketplace_royalties.value());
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
        if self.is_prize_box.value() {
            AbiCall::new(AppId(self.prize.value()), SEL_PRIZE_BOX_TRANSFER).args((buyer,)).submit();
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
            let mut allocations = puya_sdk::Array::<(Address, u64)>::new();
            allocations.push((buyer, prize_amount));
            let _ = create_instant_disbursement(
                self.akita_dao().value(),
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
        if self.bid_asset.value() == 0 {
            if can_receive_algo(receiver, amount) {
                AbiPayment::new(receiver, amount).submit();
            }
        } else {
            AbiAssetTransfer::new(AssetId(self.bid_asset.value()), receiver, amount).submit();
        }
    }

    fn send_bid_asset_or_disburse(&self, receiver: Address, amount: u64) -> u64 {
        let bid_asset = self.bid_asset.value();
        if bid_asset == 0 || receiver.is_opted_in_asset(AssetId(bid_asset)) {
            self.send_bid_asset(receiver, amount);
            return 0;
        }
        let mut allocations = puya_sdk::Array::<(Address, u64)>::new();
        allocations.push((receiver, amount));
        let (_id, cost) = create_instant_disbursement(
            self.akita_dao().value(),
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
        let akita_amount = if self.is_prize_box.value() {
            amounts.akita + amounts.creator
        } else {
            amounts.akita
        };
        let mut leftover = akita_amount;
        if akita_amount > 0 {
            let escrow_app = self.akita_dao_escrow().value().app;
            let info = send_referral_payment_to(
                self.akita_dao().value(),
                self.seller_referrer.value(),
                0,
                akita_amount,
                AppId(escrow_app).address(),
            );
            leftover = info.leftover;
        }
        let _ = send_to_akita_escrow(
            self.akita_dao().value(),
            self.akita_dao_escrow().value(),
            self.bid_asset.value(),
            leftover,
        );
        self.send_bid_asset(self.marketplace.value(), amounts.marketplace);
        self.send_bid_asset(buy_side_marketplace, amounts.marketplace);
        self.send_bid_asset(self.seller.value(), amounts.seller);
        if !self.is_prize_box.value() {
            self.send_bid_asset(AssetId(self.prize.value()).creator(), amounts.creator);
        }
    }

    fn complete_asa_payments(&self, amount: u64, buy_side_marketplace: Address) {
        let amounts = self.get_amounts(amount);
        let akita_amount = if self.is_prize_box.value() {
            amounts.akita + amounts.creator
        } else {
            amounts.akita
        };
        let mut leftover = akita_amount;
        if akita_amount > 0 {
            let escrow_app = self.akita_dao_escrow().value().app;
            let info = send_referral_payment_to(
                self.akita_dao().value(),
                self.seller_referrer.value(),
                self.bid_asset.value(),
                akita_amount,
                AppId(escrow_app).address(),
            );
            leftover = info.leftover;
        }
        let _ = send_to_akita_escrow(
            self.akita_dao().value(),
            self.akita_dao_escrow().value(),
            self.bid_asset.value(),
            leftover,
        );
        let _ = self.send_bid_asset_or_disburse(self.marketplace.value(), amounts.marketplace);
        let _ = self.send_bid_asset_or_disburse(buy_side_marketplace, amounts.marketplace);
        let _ = self.send_bid_asset_or_disburse(self.seller.value(), amounts.seller);
        if !self.is_prize_box.value() {
            let _ = self.send_bid_asset_or_disburse(
                AssetId(self.prize.value()).creator(),
                amounts.creator,
            );
        }
    }

    fn get_winner_weight_box_info(&self) -> (u64, u64, u64) {
        let mut starting_index = self.find_winner_cursors.value().startingIndex;
        let mut current_range_start = self.find_winner_cursors.value().currentRangeStart;
        let box_count = self.weights_box_count.value();
        let winning_ticket = self.winning_ticket.value();
        let mut skipped: u64 = 0;

        let ahead = box_count - starting_index / CHUNK_SIZE;
        if starting_index % CHUNK_SIZE == 0 && ahead > 4 {
            let count = if ahead < MAX_BOX_SKIPS_PER_CALL {
                ahead
            } else {
                MAX_BOX_SKIPS_PER_CALL
            };
            puya_sdk::ensure_budget(count * 60 + 300);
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

        if self.bid_fee.value() > 0 {
            if self.bids_by_address.exists(tx::sender()) {
                let loc = self.bids_by_address.get(tx::sender());
                self.set_weight(loc, bid_amount);
            } else {
                let loc = self.unique_address_count.value();
                self.allocate_weight(loc);
                self.bids_by_address.set(tx::sender(), loc);
                self.locations.set(loc, tx::sender());
                self.unique_address_count.set(loc + 1);
                self.set_weight(loc, bid_amount);
            }
        } else if !self.bids_by_address.exists(tx::sender()) {
            self.bids_by_address.set(tx::sender(), 0);
        }
    }

    fn record_bid(&self, id: u64, bid_amount: u64, marketplace: Address) {
        self.set_new_bid(id, bid_amount, marketplace);

        if global::latest_timestamp() > self.end_timestamp.value() - SNIPE_RANGE {
            self.end_timestamp
                .set(self.end_timestamp.value() + SNIPE_EXTENSION);
        }

        if self.bid_fee.value() > 0 {
            let fee = self.get_bid_fee(bid_amount);
            self.raffle_amount.set(self.raffle_amount.value() + fee);
        }

        self.highest_bid.set(bid_amount);
    }

    fn create_bid(&self, payment: PaymentTransaction, marketplace: Address) {
        assert_plain_payment(payment);
        self.assert_not_self_outbid();
        let id = self.new_bid_id();
        let mbr = self.bid_mbr() + sponsor_cost(payment.sender(), tx::sender());
        let minimum_bid_amount = self.get_minimum_bid_amount_impl();

        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(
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

        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(payment.amount() == mbr, "errIpay");

        let bid_amount = asset_xfer.asset_amount();
        let minimum_bid_amount = self.get_minimum_bid_amount_impl();

        puya_sdk::logged_assert!(
            asset_xfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        puya_sdk::logged_assert!(
            asset_xfer.asset_amount() >= minimum_bid_amount,
            "errIxfr"
        );
        puya_sdk::logged_assert!(asset_xfer.xfer_asset().0 == self.bid_asset.value(), "errIxfr");

        self.record_bid(id, bid_amount, marketplace);
        record_payer(self.bids.box_key(id), payment.sender(), tx::sender());
    }

    fn get_minimum_bid_amount_impl(&self) -> u64 {
        if self.highest_bid.value() > 0 {
            return self.highest_bid.value() + self.bid_minimum_increase.value();
        }
        self.starting_bid.value()
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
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
        puya_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errMbff"
        );

        self.prize.set(prize);
        self.is_prize_box.set(isPrizeBox);
        self.prize_claimed.set(false);
        if bidAsset != 0 {
            puya_sdk::logged_assert!(AssetId(bidAsset).total() > 0, "errIast");
        }
        self.bid_asset.set(bidAsset);
        self.bid_fee.set(bidFee);
        self.starting_bid.set(startingBid);
        self.bid_minimum_increase.set(bidMinimumIncrease);
        self.start_timestamp.set(startTimestamp);
        self.end_timestamp.set(endTimestamp);
        self.funder.set(funder);
        self.seller.set(seller);
        self.creator_royalty.set(creatorRoyalty);
        self.gate_id.set(gateID);
        self.marketplace.set(marketplace);
        self.seller_referrer.set(sellerReferrer);

        puya_sdk::logged_assert!(
            AppId(akitaConfig.akitaDAO).address() != global::zero_address(),
            "errIapp"
        );
        self.akita_dao().set(akitaConfig.akitaDAO);
        self.akita_dao_escrow().set(akitaConfig.akitaDAOEscrow);

        self.version().set(version);

        self.find_winner_cursors.set(FindWinnerCursors {
            startingIndex: 0,
            currentRangeStart: 1,
        });
        self.raffle_winner.set(global::zero_address());
        self.salt.set(tx::tx_id());
        let fees = get_nft_fees(self.akita_dao().value());
        self.marketplace_royalties
            .set(fees.auctionComposablePercentage);
    }

    #[puya_sdk::method(name = "init")]
    pub fn init_auction(&self, payment: PaymentTransaction, weightListLength: u64) {
        let _ = weightListLength;
        puya_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        puya_sdk::logged_assert!(self.bid_fee.value() > 0, "errNapp");
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(payment.amount() == self.mbr().weights, "errIpay");
        let _ = self.weight_totals.create(0);
    }

    #[puya_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn delete_application(&self) {
        puya_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        let expected_refund_count: u64 = if self.bid_id.value() > 1 {
            self.bid_id.value() - 2
        } else {
            0
        };
        puya_sdk::logged_assert!(
            self.refund_count.value() == expected_refund_count,
            "errNarc"
        );
        puya_sdk::logged_assert!(self.prize_claimed.value(), "errPznc");
        puya_sdk::logged_assert!(
            self.bid_fee.value() == 0 || self.raffle_prize_claimed.value(),
            "errRwhc"
        );
        let refunds_complete = self.bid_id.value() == self.refund_mbr_cursor.value();
        puya_sdk::logged_assert!(refunds_complete, "errNarc");
        puya_sdk::logged_assert!(self.weights_box_count.value() == 0, "errShbb");
        let _ = self.weight_totals.delete();

        let current_app = global::current_application_address();
        if !self.is_prize_box.value()
            && current_app.is_opted_in_asset(AssetId(self.prize.value()))
        {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.prize.value()));
            itxn::field_asset_close_to(global::creator_address());
            itxn::field_fee(0);
            itxn::submit();
        }

        if self.bid_asset.value() != 0
            && current_app.is_opted_in_asset(AssetId(self.bid_asset.value()))
        {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.bid_asset.value()));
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

    #[puya_sdk::method(name = "cancel", allow_actions = ["DeleteApplication"])]
    pub fn cancel(&self) {
        puya_sdk::logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        puya_sdk::logged_assert!(
            global::latest_timestamp() < self.start_timestamp.value(),
            "errAast"
        );
        puya_sdk::logged_assert!(self.weights_box_count.value() == 0, "errShbb");
        let _ = self.weight_totals.delete();

        self.return_prize_to_seller();

        if self.bid_asset.value() != 0 {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(self.bid_asset.value()));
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

    #[puya_sdk::method(name = "gatedBid")]
    pub fn gated_bid(
        &self,
        payment: PaymentTransaction,
        gateTxn: puya_sdk::gtxn::AppCallTxn,
        marketplace: Address,
        wallet: u64,
    ) {
        self.assert_gated(gateTxn.group_index(), false, wallet);
        self.create_bid(payment, marketplace);
    }

    #[puya_sdk::method(name = "gatedBid")]
    pub fn legacy_gated_bid(
        &self,
        payment: PaymentTransaction,
        gateTxn: puya_sdk::gtxn::AppCallTxn,
        marketplace: Address,
    ) {
        self.assert_gated(gateTxn.group_index(), true, 0);
        self.create_bid(payment, marketplace);
    }

    #[puya_sdk::method(name = "bid")]
    pub fn bid(&self, payment: PaymentTransaction, marketplace: Address) {
        self.assert_ungated();
        self.create_bid(payment, marketplace);
    }

    #[puya_sdk::method(name = "gatedBidAsa")]
    pub fn gated_bid_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        gateTxn: puya_sdk::gtxn::AppCallTxn,
        marketplace: Address,
        wallet: u64,
    ) {
        self.assert_gated(gateTxn.group_index(), false, wallet);
        self.create_bid_asa(payment, assetXfer, marketplace);
    }

    #[puya_sdk::method(name = "gatedBidAsa")]
    pub fn legacy_gated_bid_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        gateTxn: puya_sdk::gtxn::AppCallTxn,
        marketplace: Address,
    ) {
        self.assert_gated(gateTxn.group_index(), true, 0);
        self.create_bid_asa(payment, assetXfer, marketplace);
    }

    #[puya_sdk::method(name = "bidAsa")]
    pub fn bid_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
    ) {
        self.assert_ungated();
        self.create_bid_asa(payment, assetXfer, marketplace);
    }

    #[puya_sdk::method(name = "refundBid")]
    pub fn refund_bid(&self, id: u64) {
        let (receiver, return_amount) = self.mark_refunded(id);
        if self.bid_asset.value() == 0 {
            AbiPayment::new(receiver, return_amount).submit();
        } else {
            self.send_bid_asset(receiver, return_amount);
        }
    }

    fn mark_refunded(&self, id: u64) -> (Address, u64) {
        puya_sdk::logged_assert!(id < self.bid_id.value() - 1, "errCrmr");
        puya_sdk::logged_assert!(self.bids.exists(id), "errBnfd");
        let mut bid = self.bids.get(id);
        puya_sdk::logged_assert!(!bid.refunded, "errBarf");
        bid.refunded = true;
        self.bids.set(id, bid);

        let fee = self.get_bid_fee(bid.amount);
        let return_amount = bid.amount - fee;
        self.refund_count.set(self.refund_count.value() + 1);
        (bid.account, return_amount)
    }

    fn commit_draw_round(&self) {
        self.raffle_round.set(
            (global::round() + DRAW_DELAY_ROUNDS + BEACON_ROUND_INTERVAL - 1)
                / BEACON_ROUND_INTERVAL
                * BEACON_ROUND_INTERVAL,
        );
    }

    #[puya_sdk::method(name = "raffle")]
    pub fn raffle(&self) {
        puya_sdk::logged_assert!(
            global::latest_timestamp() > self.end_timestamp.value(),
            "errAhne"
        );
        puya_sdk::logged_assert!(self.bid_fee.value() > 0, "errNapp");
        puya_sdk::logged_assert!(self.winning_ticket.value() == 0, "errWadr");
        puya_sdk::logged_assert!(
            self.raffle_winner.value() == global::zero_address(),
            "errWafd"
        );
        puya_sdk::logged_assert!(!self.raffle_prize_claimed.value(), "errRapc");

        if self.raffle_round.value() == 0 {
            self.exclude_winner_weight();
            if self.weighted_bid_total.value() == 0 {
                self.settle_without_raffle();
                return;
            }
            if self.weighted_bid_total.value() == 1 {
                self.winning_ticket.set(1);
                return;
            }
            self.commit_draw_round();
            return;
        }

        puya_sdk::logged_assert!(
            global::round() >= self.raffle_round.value() + BEACON_LAG_ROUNDS,
            "errNetm"
        );

        let vrf_beacon = get_other_app_list(self.akita_dao().value()).vrfBeacon;
        let seed: Bytes = AbiCall::new(AppId(vrf_beacon), SEL_VRF_BEACON_GET).args((self.raffle_round.value(), self.salt.value())).submit_ret::<Bytes>();

        if seed.len() == 0 {
            puya_sdk::logged_assert!(
                global::round() >= self.raffle_round.value() + BEACON_MAX_WAIT_ROUNDS,
                "errBnrd"
            );
            self.vrf_failure_count.set(self.vrf_failure_count.value() + 1);
            self.commit_draw_round();
            return;
        }

        let seed16 = seed.extract(0, 16);
        let state0 = pcg32_init(seed16.extract_u64(0), PCG_FIRST_INCREMENT);
        let state1 = pcg32_init(seed16.extract_u64(8), PCG_SECOND_INCREMENT);

        let mut upper_bound = self.weighted_bid_total.value();
        if upper_bound < MAX_UINT64 {
            upper_bound += 1;
        }
        let win = pcg64_random_one(state0, state1, 1, upper_bound);
        self.winning_ticket.set(win);
    }

    #[puya_sdk::method(name = "findWinner")]
    pub fn find_winner(&self, mut iterationAmount: u64) {
        puya_sdk::logged_assert!(self.bid_fee.value() > 0, "errNapp");
        puya_sdk::logged_assert!(
            global::latest_timestamp() > self.end_timestamp.value(),
            "errAhne"
        );
        puya_sdk::logged_assert!(self.winning_ticket.value() != 0, "errWnnf");
        puya_sdk::logged_assert!(
            self.raffle_winner.value() == global::zero_address(),
            "errWafd"
        );

        let (starting_index, starting_range_start, skipped) = self.get_winner_weight_box_info();
        let mut current_range_start = starting_range_start;

        if skipped == MAX_BOX_SKIPS_PER_CALL {
            self.find_winner_cursors.set(FindWinnerCursors {
                startingIndex: starting_index,
                currentRangeStart: current_range_start,
            });
            return;
        }

        if starting_index >= self.unique_address_count.value() {
            self.reset_draw();
            return;
        }

        let remainder = self.unique_address_count.value() - starting_index;
        if remainder <= iterationAmount {
            iterationAmount = remainder;
        }

        let chunk_offset = starting_index % CHUNK_SIZE;
        let remaining_in_chunk = CHUNK_SIZE - chunk_offset;
        if iterationAmount > remaining_in_chunk {
            iterationAmount = remaining_in_chunk;
        }

        puya_sdk::ensure_budget(iterationAmount * 60);

        let winning_ticket = self.winning_ticket.value();
        let weights_box = self.weights.box_at(starting_index / CHUNK_SIZE);
        let mut i: u64 = 0;
        while i < iterationAmount {
            let current_range_end = current_range_start
                + weights_box.extract((chunk_offset + i) * 8, 8).as_u64();
            if winning_ticket >= current_range_start && winning_ticket < current_range_end {
                self.raffle_winner
                    .set(self.locations.get(starting_index + i));
            }
            current_range_start = current_range_end;
            i += 1;
        }

        self.find_winner_cursors.set(FindWinnerCursors {
            startingIndex: starting_index + iterationAmount,
            currentRangeStart: current_range_start,
        });
    }

    #[puya_sdk::method(name = "refundMBR")]
    pub fn refund_mbr(&self, mut iterationAmount: u64) {
        puya_sdk::logged_assert!(self.prize_claimed.value(), "errPznc");
        puya_sdk::logged_assert!(
            self.bid_fee.value() == 0
                || self.raffle_winner.value() != global::zero_address()
                || self.raffle_prize_claimed.value(),
            "errWnfd"
        );
        puya_sdk::logged_assert!(
            self.bid_id.value() != self.refund_mbr_cursor.value(),
            "errArfc"
        );

        let starting_index = self.refund_mbr_cursor.value();
        let remainder = self.bid_id.value() - self.refund_mbr_cursor.value();
        if remainder <= iterationAmount {
            iterationAmount = remainder;
        }

        puya_sdk::ensure_budget(iterationAmount * 220);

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
            if !refunded && i != self.bid_id.value() - 1 {
                let (receiver, return_amount) = self.mark_refunded(i);
                disbursement_cost = self.send_bid_asset_or_disburse(receiver, return_amount);
            }

            let mut refund_amount = bids_fee;
            let _ = self.bids.delete(i);
            if self.bids_by_address.exists(account) {
                let loc = self.bids_by_address.get(account);
                let _ = self.bids_by_address.delete(account);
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
                AbiPayment::new(payee, total - disbursement_cost).submit();
            }
            i += 1;
        }

        self.refund_mbr_cursor
            .set(self.refund_mbr_cursor.value() + iterationAmount);
    }

    #[puya_sdk::method(name = "claimPrize")]
    pub fn claim_prize(&self) {
        puya_sdk::logged_assert!(
            global::latest_timestamp() > self.end_timestamp.value(),
            "errAhne"
        );
        puya_sdk::logged_assert!(!self.prize_claimed.value(), "errPacl");

        if self.bid_id.value() == 1 {
            self.return_prize_to_seller();
            self.prize_claimed.set(true);
            self.raffle_prize_claimed.set(true);
            return;
        }

        let winning_bid = self.bids.get(self.bid_id.value() - 1);
        self.transfer_purchase_to_buyer(winning_bid.account);

        if self.bid_asset.value() == 0 {
            self.complete_algo_payments(winning_bid.amount, winning_bid.marketplace);
        } else {
            self.complete_asa_payments(winning_bid.amount, winning_bid.marketplace);
        }

        self.prize_claimed.set(true);
    }

    #[puya_sdk::method(name = "claimRafflePrize")]
    pub fn claim_raffle_prize(&self) {
        puya_sdk::logged_assert!(
            self.raffle_winner.value() != global::zero_address(),
            "errWnfd"
        );
        puya_sdk::logged_assert!(!self.raffle_prize_claimed.value(), "errRapc");

        let pool = self.raffle_pool();
        let fees = get_nft_fees(self.akita_dao().value());
        let akita_fee = calc_percent(pool, fees.auctionRafflePercentage);
        let leftover = pool - akita_fee;

        let _ = send_to_akita_escrow(
            self.akita_dao().value(),
            self.akita_dao_escrow().value(),
            self.bid_asset.value(),
            akita_fee,
        );
        let _ = self.send_bid_asset_or_disburse(self.raffle_winner.value(), leftover);
        self.raffle_prize_claimed.set(true);
    }

    #[puya_sdk::method(name = "clearWeightsBoxes")]
    pub fn clear_weights_boxes(&self, iterationAmount: u64) -> u64 {
        let _ = iterationAmount;
        let pre_start_cancel = tx::sender() == self.seller.value()
            && self.bid_id.value() == 1
            && global::latest_timestamp() < self.start_timestamp.value();
        if !pre_start_cancel {
            puya_sdk::logged_assert!(
                global::latest_timestamp() > self.end_timestamp.value(),
                "errAhne"
            );
            puya_sdk::logged_assert!(self.prize_claimed.value(), "errPznc");
            puya_sdk::logged_assert!(
                self.bid_fee.value() == 0 || self.raffle_prize_claimed.value(),
                "errRnpc"
            );
            puya_sdk::logged_assert!(
                self.bid_id.value() == self.refund_mbr_cursor.value(),
                "errNarc"
            );
        }

        if !self.weight_totals.exists() {
            return 0;
        }
        let _ = self.weight_totals.delete();

        let return_amount = self.mbr().weights;
        let funder_account = self.funder.value().account;
        if can_receive_algo(funder_account, return_amount) {
            AbiPayment::new(funder_account, return_amount).submit();
        }
        return_amount
    }

    // READ ONLY METHODS ----------------------------------------------------------------------

    #[puya_sdk::method(name = "mbr", readonly)]
    pub fn mbr(&self) -> AuctionMBRData {
        AuctionMBRData {
            bids: AUCTION_MBR_BIDS + self.refund_deposit(),
            weights: AUCTION_MBR_WEIGHTS,
            bidsByAddress: AUCTION_MBR_BIDS_BY_ADDRESS,
            locations: AUCTION_MBR_LOCATIONS,
        }
    }

    #[puya_sdk::method(name = "isLive", readonly)]
    pub fn is_live(&self) -> bool {
        self.is_live_impl()
    }

    #[puya_sdk::method(name = "hasBid", readonly)]
    pub fn has_bid(&self, address: Address) -> bool {
        self.bids_by_address.exists(address)
    }

    #[puya_sdk::method(name = "getMinimumBidAmount", readonly)]
    pub fn get_minimum_bid_amount(&self) -> u64 {
        self.get_minimum_bid_amount_impl()
    }

}

impl FeeGeneratorBase for Auction {}
impl ContractWithOptIn for Auction {}
