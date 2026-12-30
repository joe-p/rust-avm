//! Port of Akita's `Raffle`
//! (`tests/references/akita-sc/.../raffle/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall};
use avm_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Box, BoxMap, Bytes, GlobalState, OnCompletion, String,
    TxnType, assert, global, intrinsics, itxn, logged_assert, ops, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[derive(Copy, Clone)]
struct RoyaltyAmounts {
    creator: u64,
    akita: u64,
    marketplace: u64,
    seller: u64,
}

#[avm_sdk::contract(
    name = "Raffle",
    avm_version = "11",
    state_totals(global_uints = 23, global_bytes = 9, local_uints = 0, local_bytes = 0)
)]
pub struct Raffle {
    #[state(key = "ticket_asset")]
    ticketAsset: GlobalState<u64>,
    #[state(key = "start_timestamp")]
    startTimestamp: GlobalState<u64>,
    #[state(key = "end_timestamp")]
    endTimestamp: GlobalState<u64>,
    #[state(key = "seller")]
    seller: GlobalState<Address>,
    #[state(key = "min_tickets")]
    minTickets: GlobalState<u64>,
    #[state(key = "max_tickets")]
    maxTickets: GlobalState<u64>,
    #[state(key = "entry_count")]
    entryCount: GlobalState<u64>,
    #[state(key = "ticket_count")]
    ticketCount: GlobalState<u64>,
    #[state(key = "winning_ticket")]
    winningTicket: GlobalState<u64>,
    #[state(key = "winner")]
    winner: GlobalState<Address>,
    #[state(key = "prize")]
    prize: GlobalState<u64>,
    #[state(key = "is_prize_box")]
    isPrizeBox: GlobalState<u64>,
    #[state(key = "prize_claimed")]
    prizeClaimed: GlobalState<u64>,
    #[state(key = "creator_royalty")]
    creatorRoyalty: GlobalState<u64>,
    #[state(key = "gate_id")]
    gateID: GlobalState<u64>,
    #[state(key = "marketplace")]
    marketplace: GlobalState<Address>,
    #[state(key = "marketplace_royalties")]
    marketplaceRoyalties: GlobalState<u64>,
    #[state(key = "akita_royalty")]
    akitaRoyalty: GlobalState<u64>,
    #[state(key = "vrf_failure_count")]
    vrfFailureCount: GlobalState<u64>,
    #[state(key = "entry_id")]
    entryID: GlobalState<u64>,
    #[state(key = "weights_box_count")]
    weightsBoxCount: GlobalState<u64>,
    #[state(key = "find_winner_cursors")]
    findWinnerCursors: GlobalState<FindWinnerCursors>,
    #[state(key = "refund_mbr_cursor")]
    refundMBRCursor: GlobalState<u64>,
    #[state(key = "salt")]
    salt: GlobalState<Bytes>,
    #[state(key = "raffle_round")]
    raffleRound: GlobalState<u64>,
    #[state(key = "min_entries")]
    minEntries: GlobalState<u64>,
    #[state(key = "failed")]
    failed: GlobalState<u64>,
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

    #[state(key_prefix = "e")]
    entries: BoxMap<u64, EntryData>,
    #[state(key_prefix = "w")]
    weights: BoxMap<u64, Bytes>,
    #[state(key = "t")]
    weightTotals: Box<Bytes>,
    #[state(key_prefix = "a")]
    entriesByAddress: BoxMap<Address, u64>,
}

#[avm_sdk::contract(name = "Raffle")]
impl Raffle {
    // ---- PRIVATE HELPERS ----

    fn entry_deposit(&self) -> u64 {
        if self.ticketAsset.get() == 0 {
            ENTRIES_MBR + ENTRIES_BY_ADDRESS_MBR
        } else {
            RAFFLE_REFUND_DISBURSEMENT_MBR
        }
    }

    fn tickets_of(&self, loc: u64) -> u64 {
        let key = self.weights.box_key(loc / CHUNK_SIZE);
        intrinsics::box_extract(key, (loc % CHUNK_SIZE) * 8, 8).as_u64()
    }

    fn box_total(&self, box_idx: u64) -> u64 {
        self.weightTotals.extract(box_idx * 8, 8).as_u64()
    }

    fn add_tickets(&self, loc: u64, amount: u64) {
        let box_idx = loc / CHUNK_SIZE;
        let key = self.weights.box_key(box_idx);
        let next = self.tickets_of(loc) + amount;
        intrinsics::box_replace(key, (loc % CHUNK_SIZE) * 8, Bytes::from_u64(next));
        let next_total = self.box_total(box_idx) + amount;
        self.weightTotals
            .replace(box_idx * 8, Bytes::from_u64(next_total));
        let tc = self.ticketCount.get() + amount;
        self.ticketCount.set(tc);
    }

    fn allocate_weight(&self, loc: u64) {
        let box_idx = loc / CHUNK_SIZE;
        let slot = loc % CHUNK_SIZE;
        let key = self.weights.box_key(box_idx);
        if slot != 0 {
            intrinsics::box_resize(key, (slot + 1) * 8);
            return;
        }
        logged_assert!(box_idx < MAX_WEIGHTS_BOXES, "errRful");
        let _ = intrinsics::box_create(key, 8);
        self.weightTotals.resize((box_idx + 1) * 8);
        self.weightsBoxCount.set(box_idx + 1);
    }

    fn release_weight(&self, loc: u64) {
        let box_idx = loc / CHUNK_SIZE;
        let slot = loc % CHUNK_SIZE;
        let key = self.weights.box_key(box_idx);
        if slot != 0 {
            intrinsics::box_resize(key, slot * 8);
            return;
        }
        let _ = intrinsics::box_del(key);
        self.weightTotals.resize(box_idx * 8);
        self.weightsBoxCount.set(box_idx);
    }

    fn can_receive_algo(&self, receiver: Address, amount: u64) -> bool {
        let (balance, _) = intrinsics::acct_params_balance(receiver);
        balance > 0 || amount >= global::min_balance()
    }

    fn send_tickets(&self, receiver: Address, amount: u64) {
        if amount == 0 {
            return;
        }
        if self.ticketAsset.get() == 0 {
            if self.can_receive_algo(receiver, amount) {
                itxn::pay(receiver, amount);
            }
        } else {
            itxn::asset_transfer(AssetId(self.ticketAsset.get()), receiver, amount);
        }
    }

    fn send_tickets_or_disburse(&self, receiver: Address, amount: u64) -> u64 {
        if amount == 0 {
            return 0;
        }
        let ticket_asset = self.ticketAsset.get();
        if ticket_asset == 0 || receiver.is_opted_in_asset(AssetId(ticket_asset)) {
            self.send_tickets(receiver, amount);
            return 0;
        }
        let mut allocations = Array::<(Address, u64)>::new();
        allocations.push((receiver, amount));
        let (_id, cost) = create_instant_disbursement(
            self.akitaDAO.get(),
            ticket_asset,
            0,
            u64::MAX,
            allocations,
            amount,
            false,
            global::zero_address(),
        );
        cost
    }

    fn transfer_prize(&self, receiver: Address) {
        if self.isPrizeBox.get() != 0 {
            arc4::abi_call_1(
                AppId(self.prize.get()),
                selector!("transfer(address)void"),
                receiver,
            );
            return;
        }
        let prize_asset = self.prize.get();
        let (prize_amount, _) = intrinsics::asset_holding_balance(
            global::current_application_address(),
            AssetId(prize_asset),
        );
        if receiver.is_opted_in_asset(AssetId(prize_asset)) {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(prize_asset));
            itxn::field_asset_receiver(receiver);
            itxn::field_asset_amount(0);
            itxn::field_asset_close_to(receiver);
            itxn::field_fee(0);
            itxn::submit();
        } else {
            let mut allocations = Array::<(Address, u64)>::new();
            allocations.push((receiver, prize_amount));
            let _ = create_instant_disbursement(
                self.akitaDAO.get(),
                prize_asset,
                0,
                u64::MAX,
                allocations,
                prize_amount,
                true,
                global::zero_address(),
            );
        }
    }

    fn get_amounts(&self, amount: u64, is_prize_box: bool) -> RoyaltyAmounts {
        let mut creatorAmount: u64 = 0;
        if !is_prize_box && self.creatorRoyalty.get() > 0 {
            creatorAmount = calc_percent(amount, self.creatorRoyalty.get());
            if creatorAmount == 0 && self.creatorRoyalty.get() > 0 && amount > 0 {
                creatorAmount = 1;
            }
        }
        let mut akitaAmount: u64 = 0;
        if self.akitaRoyalty.get() > 0 {
            akitaAmount = calc_percent(amount, self.akitaRoyalty.get());
            if akitaAmount == 0 && amount > 0 {
                akitaAmount = 1;
            }
        }
        let mut marketplaceAmount: u64 = 0;
        if self.marketplaceRoyalties.get() > 0 {
            marketplaceAmount = calc_percent(amount, self.marketplaceRoyalties.get());
            if marketplaceAmount == 0 && self.marketplaceRoyalties.get() > 0 && amount > 0 {
                marketplaceAmount = 1;
            }
        }
        if creatorAmount + akitaAmount + (2 * marketplaceAmount) > amount {
            creatorAmount = if !is_prize_box && self.creatorRoyalty.get() > 0 {
                calc_percent(amount, self.creatorRoyalty.get())
            } else {
                0
            };
            akitaAmount = calc_percent(amount, self.akitaRoyalty.get());
            marketplaceAmount = calc_percent(amount, self.marketplaceRoyalties.get());
        }
        let sellerAmount: u64 =
            amount - (creatorAmount + akitaAmount + (2 * marketplaceAmount));
        RoyaltyAmounts {
            creator: creatorAmount,
            akita: akitaAmount,
            marketplace: marketplaceAmount,
            seller: sellerAmount,
        }
    }

    fn get_winner_weight_box_info(&self) -> (u64, u64, u64) {
        let cursors = self.findWinnerCursors.get();
        let mut startingIndex = cursors.index;
        let mut currentRangeStart = cursors.amountIndex;
        let boxCount = self.weightsBoxCount.get();
        let winningTicket = self.winningTicket.get();
        let mut skipped: u64 = 0;

        let ahead: u64 = boxCount - startingIndex / CHUNK_SIZE;
        if startingIndex % CHUNK_SIZE == 0 && ahead > 4 {
            let skips = if ahead < MAX_BOX_SKIPS_PER_CALL {
                ahead
            } else {
                MAX_BOX_SKIPS_PER_CALL
            };
            avm_sdk::ensure_budget(skips * 60 + 300);
        }

        while skipped < MAX_BOX_SKIPS_PER_CALL
            && startingIndex % CHUNK_SIZE == 0
            && startingIndex / CHUNK_SIZE < boxCount
        {
            let boxStake = self.box_total(startingIndex / CHUNK_SIZE);
            if winningTicket < currentRangeStart + boxStake {
                break;
            }
            startingIndex += CHUNK_SIZE;
            currentRangeStart += boxStake;
            skipped += 1;
        }
        (startingIndex, currentRangeStart, skipped)
    }

    fn gate_subject(&self) -> Address {
        let dao = self.akitaDAO.get();
        legacy_origin_or_txn_sender(legacy_wallet_of(dao, tx::sender()))
    }

    fn assert_gate(&self, gateTxn: AppCallTxn, legacy: bool, wallet: u64) {
        let dao = self.akitaDAO.get();
        let gateID = self.gateID.get();
        let passed = if legacy {
            gate_check(gateTxn.0, dao, self.gate_subject(), gateID)
        } else {
            gate_check_ctx(
                gateTxn.0,
                dao,
                gate_ctx(principal_of(dao, wallet)),
                gateID,
            )
        };
        logged_assert!(passed, "errFgte");
    }

    fn enter_impl(&self, payment: PaymentTxn, marketplace: Address, gated: bool) {
        logged_assert!(self.isLive(), "errNliv");
        logged_assert!(self.ticketAsset.get() == 0, "errTana");
        let mbr = self.entry_storage(payment, gated);
        let amount = payment.amount();
        let min = self.minTickets.get() + mbr;
        let max = self.maxTickets.get() + mbr;
        logged_assert!(amount >= min && amount <= max, "errIpay");
        self.record_entry(payment, marketplace, amount - mbr);
    }

    fn entry_storage(&self, payment: PaymentTxn, gated: bool) -> u64 {
        if !gated {
            logged_assert!(self.gateID.get() == 0, "errBmgn");
        }
        logged_assert!(
            !self.entriesByAddress.exists(tx::sender()),
            "errAent"
        );
        assert_plain_payment(payment);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        self.entry_deposit() + sponsor_cost(payment.sender(), tx::sender())
    }

    fn record_entry(&self, payment: PaymentTxn, marketplace: Address, amount: u64) {
        let loc = self.entryCount.get();
        self.entries.set(
            loc,
            EntryData { account: tx::sender(), marketplace },
        );
        self.entriesByAddress.set(tx::sender(), loc);
        let record_key = self.entriesByAddress.box_key(tx::sender());
        record_payer(record_key, payment.sender(), tx::sender());
        self.allocate_weight(loc);
        self.entryCount.set(loc + 1);
        self.add_tickets(loc, amount);
    }

    fn enter_asa_impl(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
        gated: bool,
    ) {
        logged_assert!(self.isLive(), "errNliv");
        logged_assert!(self.ticketAsset.get() != 0, "errTaal");
        logged_assert!(
            payment.amount() == self.entry_storage(payment, gated),
            "errIpay"
        );
        assert_safe_asset_transfer(assetXfer, tx::sender());
        logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.xfer_asset().0 == self.ticketAsset.get(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.asset_amount() >= self.minTickets.get()
                && assetXfer.asset_amount() <= self.maxTickets.get(),
            "errIxfr"
        );
        self.record_entry(payment, marketplace, assetXfer.asset_amount());
    }

    fn add_impl(&self, payment: PaymentTxn, gated: bool) {
        logged_assert!(self.isLive(), "errNliv");
        logged_assert!(self.ticketAsset.get() == 0, "errTana");
        if !gated {
            logged_assert!(self.gateID.get() == 0, "errBmgn");
        }
        logged_assert!(
            self.entriesByAddress.exists(tx::sender()),
            "errEdne"
        );
        let loc = self.entriesByAddress.get(tx::sender());
        assert_safe_payment(payment, tx::sender());
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount() <= (self.maxTickets.get() - self.tickets_of(loc)),
            "errIpay"
        );
        self.add_tickets(loc, payment.amount());
    }

    fn add_asa_impl(&self, assetXfer: AssetTransferTxn, gated: bool) {
        logged_assert!(self.isLive(), "errNliv");
        logged_assert!(self.ticketAsset.get() != 0, "errTaal");
        if !gated {
            logged_assert!(self.gateID.get() == 0, "errBmgn");
        }
        logged_assert!(
            self.entriesByAddress.exists(tx::sender()),
            "errEdne"
        );
        let loc = self.entriesByAddress.get(tx::sender());
        assert_safe_asset_transfer(assetXfer, tx::sender());
        logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.xfer_asset().0 == self.ticketAsset.get(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.asset_amount() <= (self.maxTickets.get() - self.tickets_of(loc)),
            "errIxfr"
        );
        self.add_tickets(loc, assetXfer.asset_amount());
    }

    fn commit_draw_round(&self) {
        let round = global::round();
        let next = (round + DRAW_DELAY_ROUNDS + BEACON_ROUND_INTERVAL - 1)
            / BEACON_ROUND_INTERVAL
            * BEACON_ROUND_INTERVAL;
        self.raffleRound.set(next);
    }

    // ---- LIFE CYCLE METHODS ----

    #[avm_sdk::method(create = "require")]
    pub fn create(
        &self,
        prize: u64,
        isPrizeBox: bool,
        ticketAsset: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        seller: Address,
        funder: FunderInfo,
        creatorRoyalty: u64,
        minTickets: u64,
        maxTickets: u64,
        minEntries: u64,
        gateID: u64,
        marketplace: Address,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
        sellerReferrer: Address,
    ) {
        logged_assert!(
            global::caller_application_id().0 != 0,
            "errMbff"
        );
        self.prize.set(prize);
        self.isPrizeBox.set(isPrizeBox as u64);
        if ticketAsset != 0 {
            logged_assert!(AssetId(ticketAsset).total() > 0, "errIast");
        }
        self.ticketAsset.set(ticketAsset);
        self.startTimestamp.set(startTimestamp);
        logged_assert!(
            endTimestamp > startTimestamp
                && endTimestamp > global::latest_timestamp(),
            "errIenr"
        );
        self.endTimestamp.set(endTimestamp);
        self.seller.set(seller);
        self.funder.set(funder);
        self.creatorRoyalty.set(creatorRoyalty);
        logged_assert!(
            maxTickets > 0 && maxTickets >= minTickets,
            "errItbd"
        );
        logged_assert!(isPrizeBox || prize != ticketAsset, "errPita");
        self.minTickets.set(minTickets);
        self.maxTickets.set(maxTickets);
        self.minEntries.set(minEntries);
        self.winner.set(global::zero_address());
        self.gateID.set(gateID);
        self.marketplace.set(marketplace);
        self.sellerReferrer.set(sellerReferrer);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);

        let fees = get_nft_fees(akitaDAO);
        self.marketplaceRoyalties
            .set(fees.raffleComposablePercentage);
        let impact = get_user_impact(akitaDAO, seller);
        self.akitaRoyalty.set(impact_range(
            impact,
            fees.raffleSaleImpactTaxMin,
            fees.raffleSaleImpactTaxMax,
        ));
        self.salt.set(tx::tx_id());
        self.findWinnerCursors.set(FindWinnerCursors { index: 0, amountIndex: 1 });
    }

    #[avm_sdk::method]
    pub fn init(&self, payment: PaymentTxn, weightListLength: u64) {
        let _ = weightListLength;
        logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == WEIGHTS_MBR, "errIpay");
        let _ = self.weightTotals.create(0);
    }

    #[avm_sdk::method]
    pub fn setMinEntries(&self, minEntries: u64) {
        logged_assert!(tx::sender() == self.seller.get(), "errNslr");
        logged_assert!(self.entryCount.get() == 0, "errAent");
        logged_assert!(
            global::latest_timestamp() <= self.endTimestamp.get(),
            "errNliv"
        );
        self.minEntries.set(minEntries);
    }

    #[avm_sdk::method]
    pub fn refundMBR(&self, iterationAmount: u64) {
        logged_assert!(self.prizeClaimed.get() != 0, "errPncl");
        logged_assert!(
            self.winner.get() != global::zero_address(),
            "errWnfd"
        );
        logged_assert!(
            self.entryCount.get() != self.refundMBRCursor.get(),
            "errArfc"
        );

        let remainder: u64 = self.entryCount.get() - self.refundMBRCursor.get();
        let iteration_amount = if remainder > iterationAmount {
            iterationAmount
        } else {
            remainder
        };

        let entryTotalMBR = self.entry_deposit();
        avm_sdk::ensure_budget(iteration_amount * 260);

        let mut n: u64 = 0;
        while n < iteration_amount {
            let i: u64 = remainder - 1 - n;
            let account = self.entries.get(i).account;
            let mut disbursementCost: u64 = 0;
            if self.failed.get() != 0 {
                disbursementCost = self.send_tickets_or_disburse(account, self.tickets_of(i));
            }
            let _ = self.entries.delete(i);
            let _ = self.entriesByAddress.delete(account);
            self.release_weight(i);
            let record_key = self.entriesByAddress.box_key(account);
            let (receiver, refund) =
                release_deposit(record_key, account, entryTotalMBR);
            if refund > disbursementCost
                && self.can_receive_algo(receiver, refund - disbursementCost)
            {
                itxn::pay(receiver, refund - disbursementCost);
            }
            n += 1;
        }
        self.refundMBRCursor
            .set(self.refundMBRCursor.get() + iteration_amount);
    }

    #[avm_sdk::method]
    pub fn clearWeightsBoxes(&self) -> u64 {
        logged_assert!(self.prizeClaimed.get() != 0, "errPncl");
        logged_assert!(
            self.entryCount.get() == self.refundMBRCursor.get(),
            "errRfnc"
        );
        if !self.weightTotals.exists() {
            return 0;
        }
        let _ = self.weightTotals.delete();
        let returnAmount: u64 = WEIGHTS_MBR;
        let funder = self.funder.get();
        if self.can_receive_algo(funder.account, returnAmount) {
            itxn::pay(funder.account, returnAmount);
        }
        returnAmount
    }

    #[avm_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn deleteApplication(&self) {
        logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        logged_assert!(self.prizeClaimed.get() != 0, "errPncl");
        logged_assert!(
            self.entryCount.get() == self.refundMBRCursor.get(),
            "errRfnc"
        );
        logged_assert!(self.weightsBoxCount.get() == 0, "errShwb");
        let _ = self.weightTotals.delete();

        let current = global::current_application_address();
        let creator = global::creator_address();
        let ticket_asset = self.ticketAsset.get();
        if ticket_asset != 0 && current.is_opted_in_asset(AssetId(ticket_asset)) {
            let ticketCloseTo = if creator.is_opted_in_asset(AssetId(ticket_asset)) {
                creator
            } else {
                AssetId(ticket_asset).creator()
            };
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(ticket_asset));
            itxn::field_asset_receiver(ticketCloseTo);
            itxn::field_asset_amount(0);
            itxn::field_asset_close_to(ticketCloseTo);
            itxn::field_fee(0);
            itxn::submit();
        }
        let prize = self.prize.get();
        if self.isPrizeBox.get() == 0 && current.is_opted_in_asset(AssetId(prize)) {
            let prizeCreator = AssetId(prize).creator();
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(AssetId(prize));
            itxn::field_asset_receiver(prizeCreator);
            itxn::field_asset_amount(0);
            itxn::field_asset_close_to(prizeCreator);
            itxn::field_fee(0);
            itxn::submit();
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(creator);
        itxn::field_amount(0);
        itxn::field_close_remainder_to(creator);
        itxn::field_fee(0);
        itxn::submit();
    }

    // ---- RAFFLE METHODS ----

    #[avm_sdk::method(name = "gatedEnter")]
    pub fn gatedEnter(
        &self,
        gateTxn: AppCallTxn,
        payment: PaymentTxn,
        marketplace: Address,
        wallet: u64,
    ) {
        self.assert_gate(gateTxn, false, wallet);
        self.enter_impl(payment, marketplace, true);
    }

    #[avm_sdk::method(name = "gatedEnter")]
    pub fn legacyGatedEnter(
        &self,
        gateTxn: AppCallTxn,
        payment: PaymentTxn,
        marketplace: Address,
    ) {
        self.assert_gate(gateTxn, true, 0);
        self.enter_impl(payment, marketplace, true);
    }

    #[avm_sdk::method]
    pub fn enter(&self, payment: PaymentTxn, marketplace: Address) {
        self.enter_impl(payment, marketplace, false);
    }

    #[avm_sdk::method(name = "gatedEnterAsa")]
    pub fn gatedEnterAsa(
        &self,
        gateTxn: AppCallTxn,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
        wallet: u64,
    ) {
        self.assert_gate(gateTxn, false, wallet);
        self.enter_asa_impl(payment, assetXfer, marketplace, true);
    }

    #[avm_sdk::method(name = "gatedEnterAsa")]
    pub fn legacyGatedEnterAsa(
        &self,
        gateTxn: AppCallTxn,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
    ) {
        self.assert_gate(gateTxn, true, 0);
        self.enter_asa_impl(payment, assetXfer, marketplace, true);
    }

    #[avm_sdk::method]
    pub fn enterAsa(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
    ) {
        self.enter_asa_impl(payment, assetXfer, marketplace, false);
    }

    #[avm_sdk::method(name = "gatedAdd")]
    pub fn gatedAdd(&self, gateTxn: AppCallTxn, payment: PaymentTxn, wallet: u64) {
        self.assert_gate(gateTxn, false, wallet);
        self.add_impl(payment, true);
    }

    #[avm_sdk::method(name = "gatedAdd")]
    pub fn legacyGatedAdd(&self, gateTxn: AppCallTxn, payment: PaymentTxn) {
        self.assert_gate(gateTxn, true, 0);
        self.add_impl(payment, true);
    }

    #[avm_sdk::method]
    pub fn add(&self, payment: PaymentTxn) {
        self.add_impl(payment, false);
    }

    #[avm_sdk::method(name = "gatedAddAsa")]
    pub fn gatedAddAsa(
        &self,
        gateTxn: AppCallTxn,
        assetXfer: AssetTransferTxn,
        wallet: u64,
    ) {
        self.assert_gate(gateTxn, false, wallet);
        self.add_asa_impl(assetXfer, true);
    }

    #[avm_sdk::method(name = "gatedAddAsa")]
    pub fn legacyGatedAddAsa(&self, gateTxn: AppCallTxn, assetXfer: AssetTransferTxn) {
        self.assert_gate(gateTxn, true, 0);
        self.add_asa_impl(assetXfer, true);
    }

    #[avm_sdk::method]
    pub fn addAsa(&self, assetXfer: AssetTransferTxn) {
        self.add_asa_impl(assetXfer, false);
    }

    #[avm_sdk::method]
    pub fn raffle(&self) {
        logged_assert!(
            global::latest_timestamp() > self.endTimestamp.get(),
            "errRhne"
        );
        logged_assert!(self.winningTicket.get() == 0, "errWadr");
        logged_assert!(
            self.winner.get() == global::zero_address(),
            "errWafd"
        );

        if self.raffleRound.get() == 0 {
            let min_entries = if self.minEntries.get() > 0 {
                self.minEntries.get()
            } else {
                1
            };
            if self.entryCount.get() < min_entries || self.ticketCount.get() == 0 {
                self.failed.set(1);
                self.winner.set(self.seller.get());
                return;
            }
            if self.ticketCount.get() == 1 {
                self.winningTicket.set(1);
                return;
            }
            self.commit_draw_round();
            return;
        }

        logged_assert!(
            global::round() >= self.raffleRound.get() + BEACON_LAG_ROUNDS,
            "errNetm"
        );
        let vrf_beacon = get_other_app_list(self.akitaDAO.get()).vrfBeacon;
        let seed: Bytes = arc4::abi_call_ret(
            AppId(vrf_beacon),
            selector!("get(uint64,byte[])byte[]"),
            (self.raffleRound.get(), self.salt.get()),
        );
        if seed.len() == 0 {
            logged_assert!(
                global::round() >= self.raffleRound.get() + BEACON_MAX_WAIT_ROUNDS,
                "errBnrd"
            );
            self.vrfFailureCount.set(self.vrfFailureCount.get() + 1);
            self.commit_draw_round();
            return;
        }

        let rngState = pcg64_init(seed.extract(0, 16));
        let mut upperBound = self.ticketCount.get();
        if upperBound < u64::MAX {
            upperBound += 1;
        }
        let (_state, rngResult) = pcg64_random_one(rngState, 1, upperBound);
        self.winningTicket.set(rngResult);
    }

    #[avm_sdk::method]
    pub fn findWinner(&self, iterationAmount: u64) {
        logged_assert!(
            global::latest_timestamp() > self.endTimestamp.get(),
            "errRhne"
        );
        logged_assert!(self.winningTicket.get() != 0, "errNwty");
        logged_assert!(
            self.winner.get() == global::zero_address(),
            "errWafd"
        );

        let winningBoxInfo = self.get_winner_weight_box_info();
        let startingIndex = winningBoxInfo.0;
        let mut currentRangeStart = winningBoxInfo.1;
        let mut currentRangeEnd: u64 = 0;

        if winningBoxInfo.2 == MAX_BOX_SKIPS_PER_CALL {
            self.findWinnerCursors.set(FindWinnerCursors {
                index: startingIndex,
                amountIndex: currentRangeStart,
            });
            return;
        }

        logged_assert!(
            startingIndex < self.entryCount.get(),
            "errWnfd"
        );
        let remainder: u64 = self.entryCount.get() - startingIndex;
        let mut iteration_amount = if remainder > iterationAmount {
            iterationAmount
        } else {
            remainder
        };

        let chunkOffset: u64 = startingIndex % CHUNK_SIZE;
        let remainingInChunk: u64 = CHUNK_SIZE - chunkOffset;
        if iteration_amount > remainingInChunk {
            iteration_amount = remainingInChunk;
        }
        avm_sdk::ensure_budget(iteration_amount * 40);

        let winningTicket = self.winningTicket.get();
        let key = self.weights.box_key(startingIndex / CHUNK_SIZE);
        let mut i: u64 = 0;
        while i < iteration_amount {
            currentRangeEnd = currentRangeStart
                + intrinsics::box_extract(key, (chunkOffset + i) * 8, 8).as_u64();
            if winningTicket >= currentRangeStart && winningTicket < currentRangeEnd {
                self.winner
                    .set(self.entries.get(startingIndex + i).account);
            }
            currentRangeStart = currentRangeEnd;
            i += 1;
        }

        self.findWinnerCursors.set(FindWinnerCursors {
            index: startingIndex + iteration_amount,
            amountIndex: currentRangeStart,
        });
    }

    #[avm_sdk::method]
    pub fn claimRafflePrize(&self) {
        let winner = self.winner.get();
        logged_assert!(winner != global::zero_address(), "errWnfd");
        logged_assert!(self.prizeClaimed.get() == 0, "errPacl");

        if self.failed.get() != 0 {
            self.transfer_prize(self.seller.get());
            self.prizeClaimed.set(1);
            return;
        }

        self.transfer_prize(winner);
        let amounts = self.get_amounts(self.ticketCount.get(), self.isPrizeBox.get() != 0);
        let loc = self.entriesByAddress.get(winner);
        let entryMarketplace = self.entries.get(loc).marketplace;

        let mut leftover: u64 = amounts.akita;
        if amounts.akita > 0 {
            let escrow_app = self.akitaDAOEscrow.get().app;
            let info = send_referral_payment_to(
                self.akitaDAO.get(),
                self.sellerReferrer.get(),
                self.ticketAsset.get(),
                amounts.akita,
                app_address_of(escrow_app),
            );
            leftover = info.leftover;
        }

        let ticket_asset = self.ticketAsset.get();
        let dao = self.akitaDAO.get();
        let escrow_conf = self.akitaDAOEscrow.get();
        if ticket_asset == 0 {
            if amounts.creator > 0 {
                self.send_tickets(AssetId(self.prize.get()).creator(), amounts.creator);
            }
            let _ = send_to_akita_escrow(dao, escrow_conf, ticket_asset, leftover);
            self.send_tickets(self.marketplace.get(), amounts.marketplace);
            self.send_tickets(entryMarketplace, amounts.marketplace);
            self.send_tickets(self.seller.get(), amounts.seller);
        } else {
            if amounts.creator > 0 {
                let _ = self.send_tickets_or_disburse(
                    AssetId(self.prize.get()).creator(),
                    amounts.creator,
                );
            }
            let _ = send_to_akita_escrow(dao, escrow_conf, ticket_asset, leftover);
            let _ = self.send_tickets_or_disburse(self.marketplace.get(), amounts.marketplace);
            let _ = self.send_tickets_or_disburse(entryMarketplace, amounts.marketplace);
            let _ = self.send_tickets_or_disburse(self.seller.get(), amounts.seller);
        }
        self.prizeClaimed.set(1);
    }

    // ---- READ ONLY METHODS ----

    #[avm_sdk::method(readonly = true)]
    pub fn mbr(&self) -> RaffleMBRData {
        RaffleMBRData {
            entries: self.entry_deposit() - ENTRIES_BY_ADDRESS_MBR,
            weights: WEIGHTS_MBR,
            entriesByAddress: ENTRIES_BY_ADDRESS_MBR,
        }
    }

    #[avm_sdk::method(name = "isLive", readonly = true)]
    pub fn isLive(&self) -> bool {
        global::latest_timestamp() >= self.startTimestamp.get()
            && global::latest_timestamp() <= self.endTimestamp.get()
    }

    #[avm_sdk::method(name = "getState")]
    pub fn getState(&self) -> RaffleState {
        RaffleState {
            ticketAsset: self.ticketAsset.get(),
            startTimestamp: self.startTimestamp.get(),
            endTimestamp: self.endTimestamp.get(),
            seller: self.seller.get(),
            minTickets: self.minTickets.get(),
            maxTickets: self.maxTickets.get(),
            entryCount: self.entryCount.get(),
            ticketCount: self.ticketCount.get(),
            winningTicket: self.winningTicket.get(),
            winner: self.winner.get(),
            prize: self.prize.get(),
            prizeClaimed: self.prizeClaimed.get() != 0,
            gateID: self.gateID.get(),
            vrfFailureCount: self.vrfFailureCount.get(),
            entryID: self.entryID.get(),
            refundMBRCursor: self.refundMBRCursor.get(),
            minEntries: self.minEntries.get(),
            failed: self.failed.get() != 0,
            raffleRound: self.raffleRound.get(),
        }
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        let dao = self.akitaDAO.get();
        let wallet = get_akita_dao_wallet_id(dao);
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.get();
        let wallet = get_akita_dao_wallet_id(dao);
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        let updatePlugin = get_plugin_app_list(dao).update;
        logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        let wallet = get_akita_dao_wallet_id(self.akitaDAO.get());
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}

    #[avm_sdk::method(name = "optin")]
    pub fn optin(&self, payment: PaymentTxn, asset: u64) {
        logged_assert!(tx::sender() == global::creator_address(), "errForb");
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance(),
            "errIpma"
        );
        itxn::asset_transfer(
            AssetId(asset),
            global::current_application_address(),
            0,
        );
    }
}
