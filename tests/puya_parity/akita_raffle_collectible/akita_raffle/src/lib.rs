//! Port of Akita's `Raffle`
//! (`tests/references/akita-sc/.../raffle/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use puya_sdk::{
    Address,
    AppId,
    Arc4Codec,
    Array,
    AssetId,
    Box,
    BoxMap,
    Bytes,
    GlobalState,
    OnCompletion,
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

#[derive(Copy, Clone)]
struct RoyaltyAmounts {
    creator: u64,
    akita: u64,
    marketplace: u64,
    seller: u64,
}

#[puya_sdk::contract(
    name = "Raffle",
    avm_version = "11",
)]
pub struct Raffle {
    #[state(name = "ticketAsset")]
    ticket_asset: GlobalState<u64>,
    #[state(name = "startTimestamp")]
    start_timestamp: GlobalState<u64>,
    #[state(name = "endTimestamp")]
    end_timestamp: GlobalState<u64>,
    seller: GlobalState<Address>,
    #[state(name = "minTickets")]
    min_tickets: GlobalState<u64>,
    #[state(name = "maxTickets")]
    max_tickets: GlobalState<u64>,
    #[state(name = "entryCount")]
    entry_count: GlobalState<u64>,
    #[state(name = "ticketCount")]
    ticket_count: GlobalState<u64>,
    #[state(name = "winningTicket")]
    winning_ticket: GlobalState<u64>,
    winner: GlobalState<Address>,
    prize: GlobalState<u64>,
    #[state(name = "isPrizeBox")]
    is_prize_box: GlobalState<u64>,
    #[state(name = "prizeClaimed")]
    prize_claimed: GlobalState<u64>,
    #[state(name = "creatorRoyalty")]
    creator_royalty: GlobalState<u64>,
    #[state(name = "gateID")]
    gate_id: GlobalState<u64>,
    marketplace: GlobalState<Address>,
    #[state(name = "marketplaceRoyalties")]
    marketplace_royalties: GlobalState<u64>,
    #[state(name = "akitaRoyalty")]
    akita_royalty: GlobalState<u64>,
    #[state(name = "vrfFailureCount")]
    vrf_failure_count: GlobalState<u64>,
    #[state(name = "entryID")]
    entry_id: GlobalState<u64>,
    #[state(name = "weightsBoxCount")]
    weights_box_count: GlobalState<u64>,
    #[state(name = "findWinnerCursors")]
    find_winner_cursors: GlobalState<FindWinnerCursors>,
    #[state(name = "refundMBRCursor")]
    refund_mbr_cursor: GlobalState<u64>,
    salt: GlobalState<Bytes>,
    #[state(name = "raffleRound")]
    raffle_round: GlobalState<u64>,
    #[state(name = "minEntries")]
    min_entries: GlobalState<u64>,
    failed: GlobalState<u64>,
    #[state(name = "sellerReferrer")]
    seller_referrer: GlobalState<Address>,
    funder: GlobalState<FunderInfo>,

    #[state(key_prefix = "e")]
    entries: BoxMap<u64, EntryData>,
    #[state(key_prefix = "w")]
    weights: BoxMap<u64, Bytes>,
    #[state(key = "t", name = "weightTotals")]
    weight_totals: Box<Bytes>,
    #[state(key_prefix = "a", name = "entriesByAddress")]
    entries_by_address: BoxMap<Address, u64>,
}

impl AkitaBaseState for Raffle {}
impl FeeGeneratorState for Raffle {}

#[puya_sdk::contract(
    name = "Raffle",
)]
impl Raffle {
    #[puya_sdk::init]
    pub fn init_state(&mut self) {
        self.entry_count.set(0);
        self.ticket_count.set(0);
        self.winning_ticket.set(0);
        self.prize_claimed.set(0);
        self.vrf_failure_count.set(0);
        self.entry_id.set(0);
        self.weights_box_count.set(0);
        self.refund_mbr_cursor.set(0);
        self.raffle_round.set(0);
        self.min_entries.set(0);
        self.failed.set(0);
    }

    // ---- PRIVATE HELPERS ----

    fn entry_deposit(&self) -> u64 {
        if self.ticket_asset.get() == 0 {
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
        self.weight_totals.extract(box_idx * 8, 8).as_u64()
    }

    fn add_tickets(&self, loc: u64, amount: u64) {
        let box_idx = loc / CHUNK_SIZE;
        let key = self.weights.box_key(box_idx);
        let next = self.tickets_of(loc) + amount;
        intrinsics::box_replace(key, (loc % CHUNK_SIZE) * 8, Bytes::from_u64(next));
        let next_total = self.box_total(box_idx) + amount;
        self.weight_totals
            .replace(box_idx * 8, Bytes::from_u64(next_total));
        let tc = self.ticket_count.get() + amount;
        self.ticket_count.set(tc);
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
        self.weight_totals.resize((box_idx + 1) * 8);
        self.weights_box_count.set(box_idx + 1);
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
        self.weight_totals.resize(box_idx * 8);
        self.weights_box_count.set(box_idx);
    }

    fn can_receive_algo(&self, receiver: Address, amount: u64) -> bool {
        let (balance, _) = intrinsics::acct_params_balance(receiver);
        balance > 0 || amount >= global::min_balance()
    }

    fn send_tickets(&self, receiver: Address, amount: u64) {
        if amount == 0 {
            return;
        }
        if self.ticket_asset.get() == 0 {
            if self.can_receive_algo(receiver, amount) {
                AbiPayment::new(receiver, amount).submit();
            }
        } else {
            AbiAssetTransfer::new(AssetId(self.ticket_asset.get()), receiver, amount).submit();
        }
    }

    fn send_tickets_or_disburse(&self, receiver: Address, amount: u64) -> u64 {
        if amount == 0 {
            return 0;
        }
        let ticket_asset = self.ticket_asset.get();
        if ticket_asset == 0 || receiver.is_opted_in_asset(AssetId(ticket_asset)) {
            self.send_tickets(receiver, amount);
            return 0;
        }
        let mut allocations = Array::<(Address, u64)>::new();
        allocations.push((receiver, amount));
        let (_id, cost) = create_instant_disbursement(
            self.akita_dao().get(),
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
        if self.is_prize_box.get() != 0 {
            __puya_client_AkitaRaffleAbi::transfer(AppId(self.prize.get()), receiver).submit();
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
                self.akita_dao().get(),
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
        if !is_prize_box && self.creator_royalty.get() > 0 {
            creatorAmount = calc_percent(amount, self.creator_royalty.get());
            if creatorAmount == 0 && self.creator_royalty.get() > 0 && amount > 0 {
                creatorAmount = 1;
            }
        }
        let mut akitaAmount: u64 = 0;
        if self.akita_royalty.get() > 0 {
            akitaAmount = calc_percent(amount, self.akita_royalty.get());
            if akitaAmount == 0 && amount > 0 {
                akitaAmount = 1;
            }
        }
        let mut marketplaceAmount: u64 = 0;
        if self.marketplace_royalties.get() > 0 {
            marketplaceAmount = calc_percent(amount, self.marketplace_royalties.get());
            if marketplaceAmount == 0 && self.marketplace_royalties.get() > 0 && amount > 0 {
                marketplaceAmount = 1;
            }
        }
        if creatorAmount + akitaAmount + (2 * marketplaceAmount) > amount {
            creatorAmount = if !is_prize_box && self.creator_royalty.get() > 0 {
                calc_percent(amount, self.creator_royalty.get())
            } else {
                0
            };
            akitaAmount = calc_percent(amount, self.akita_royalty.get());
            marketplaceAmount = calc_percent(amount, self.marketplace_royalties.get());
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
        let cursors = self.find_winner_cursors.get();
        let mut startingIndex = cursors.index;
        let mut currentRangeStart = cursors.amountIndex;
        let boxCount = self.weights_box_count.get();
        let winningTicket = self.winning_ticket.get();
        let mut skipped: u64 = 0;

        let ahead: u64 = boxCount - startingIndex / CHUNK_SIZE;
        if startingIndex % CHUNK_SIZE == 0 && ahead > 4 {
            let skips = if ahead < MAX_BOX_SKIPS_PER_CALL {
                ahead
            } else {
                MAX_BOX_SKIPS_PER_CALL
            };
            puya_sdk::ensure_budget(skips * 60 + 300);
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
        let dao = self.akita_dao().get();
        legacy_origin_or_txn_sender(legacy_wallet_of(dao, tx::sender()))
    }

    fn assert_gate(&self, gateTxn: AppCallTxn, legacy: bool, wallet: u64) {
        let dao = self.akita_dao().get();
        let gateID = self.gate_id.get();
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
        logged_assert!(self.ticket_asset.get() == 0, "errTana");
        let mbr = self.entry_storage(payment, gated);
        let amount = payment.amount();
        let min = self.min_tickets.get() + mbr;
        let max = self.max_tickets.get() + mbr;
        logged_assert!(amount >= min && amount <= max, "errIpay");
        self.record_entry(payment, marketplace, amount - mbr);
    }

    fn entry_storage(&self, payment: PaymentTxn, gated: bool) -> u64 {
        if !gated {
            logged_assert!(self.gate_id.get() == 0, "errBmgn");
        }
        logged_assert!(
            !self.entries_by_address.exists(tx::sender()),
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
        let loc = self.entry_count.get();
        self.entries.set(
            loc,
            EntryData { account: tx::sender(), marketplace },
        );
        self.entries_by_address.set(tx::sender(), loc);
        let record_key = self.entries_by_address.box_key(tx::sender());
        record_payer(record_key, payment.sender(), tx::sender());
        self.allocate_weight(loc);
        self.entry_count.set(loc + 1);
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
        logged_assert!(self.ticket_asset.get() != 0, "errTaal");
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
            assetXfer.xfer_asset().0 == self.ticket_asset.get(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.asset_amount() >= self.min_tickets.get()
                && assetXfer.asset_amount() <= self.max_tickets.get(),
            "errIxfr"
        );
        self.record_entry(payment, marketplace, assetXfer.asset_amount());
    }

    fn add_impl(&self, payment: PaymentTxn, gated: bool) {
        logged_assert!(self.isLive(), "errNliv");
        logged_assert!(self.ticket_asset.get() == 0, "errTana");
        if !gated {
            logged_assert!(self.gate_id.get() == 0, "errBmgn");
        }
        logged_assert!(
            self.entries_by_address.exists(tx::sender()),
            "errEdne"
        );
        let loc = self.entries_by_address.get(tx::sender());
        assert_safe_payment(payment, tx::sender());
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount() <= (self.max_tickets.get() - self.tickets_of(loc)),
            "errIpay"
        );
        self.add_tickets(loc, payment.amount());
    }

    fn add_asa_impl(&self, assetXfer: AssetTransferTxn, gated: bool) {
        logged_assert!(self.isLive(), "errNliv");
        logged_assert!(self.ticket_asset.get() != 0, "errTaal");
        if !gated {
            logged_assert!(self.gate_id.get() == 0, "errBmgn");
        }
        logged_assert!(
            self.entries_by_address.exists(tx::sender()),
            "errEdne"
        );
        let loc = self.entries_by_address.get(tx::sender());
        assert_safe_asset_transfer(assetXfer, tx::sender());
        logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.xfer_asset().0 == self.ticket_asset.get(),
            "errIxfr"
        );
        logged_assert!(
            assetXfer.asset_amount() <= (self.max_tickets.get() - self.tickets_of(loc)),
            "errIxfr"
        );
        self.add_tickets(loc, assetXfer.asset_amount());
    }

    fn commit_draw_round(&self) {
        let round = global::round();
        let next = (round + DRAW_DELAY_ROUNDS + BEACON_ROUND_INTERVAL - 1)
            / BEACON_ROUND_INTERVAL
            * BEACON_ROUND_INTERVAL;
        self.raffle_round.set(next);
    }

    // ---- LIFE CYCLE METHODS ----

    #[puya_sdk::method(create = "require")]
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
        self.is_prize_box.set(isPrizeBox as u64);
        if ticketAsset != 0 {
            logged_assert!(AssetId(ticketAsset).total() > 0, "errIast");
        }
        self.ticket_asset.set(ticketAsset);
        self.start_timestamp.set(startTimestamp);
        logged_assert!(
            endTimestamp > startTimestamp
                && endTimestamp > global::latest_timestamp(),
            "errIenr"
        );
        self.end_timestamp.set(endTimestamp);
        self.seller.set(seller);
        self.funder.set(funder);
        self.creator_royalty.set(creatorRoyalty);
        logged_assert!(
            maxTickets > 0 && maxTickets >= minTickets,
            "errItbd"
        );
        logged_assert!(isPrizeBox || prize != ticketAsset, "errPita");
        self.min_tickets.set(minTickets);
        self.max_tickets.set(maxTickets);
        self.min_entries.set(minEntries);
        self.winner.set(global::zero_address());
        self.gate_id.set(gateID);
        self.marketplace.set(marketplace);
        self.seller_referrer.set(sellerReferrer);
        self.akita_dao().set(akitaDAO);
        self.akita_dao_escrow().set(akitaDAOEscrow);

        let fees = get_nft_fees(akitaDAO);
        self.marketplace_royalties
            .set(fees.raffleComposablePercentage);
        let impact = get_user_impact(akitaDAO, seller);
        self.akita_royalty.set(impact_range(
            impact,
            fees.raffleSaleImpactTaxMin,
            fees.raffleSaleImpactTaxMax,
        ));
        self.salt.set(tx::tx_id());
        self.find_winner_cursors.set(FindWinnerCursors { index: 0, amountIndex: 1 });
    }

    #[puya_sdk::method]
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
        let _ = self.weight_totals.create(0);
    }

    #[puya_sdk::method]
    pub fn setMinEntries(&self, minEntries: u64) {
        logged_assert!(tx::sender() == self.seller.get(), "errNslr");
        logged_assert!(self.entry_count.get() == 0, "errAent");
        logged_assert!(
            global::latest_timestamp() <= self.end_timestamp.get(),
            "errNliv"
        );
        self.min_entries.set(minEntries);
    }

    #[puya_sdk::method]
    pub fn refundMBR(&self, iterationAmount: u64) {
        logged_assert!(self.prize_claimed.get() != 0, "errPncl");
        logged_assert!(
            self.winner.get() != global::zero_address(),
            "errWnfd"
        );
        logged_assert!(
            self.entry_count.get() != self.refund_mbr_cursor.get(),
            "errArfc"
        );

        let remainder: u64 = self.entry_count.get() - self.refund_mbr_cursor.get();
        let iteration_amount = if remainder > iterationAmount {
            iterationAmount
        } else {
            remainder
        };

        let entryTotalMBR = self.entry_deposit();
        puya_sdk::ensure_budget(iteration_amount * 260);

        let mut n: u64 = 0;
        while n < iteration_amount {
            let i: u64 = remainder - 1 - n;
            let account = self.entries.get(i).account;
            let mut disbursementCost: u64 = 0;
            if self.failed.get() != 0 {
                disbursementCost = self.send_tickets_or_disburse(account, self.tickets_of(i));
            }
            let _ = self.entries.delete(i);
            let _ = self.entries_by_address.delete(account);
            self.release_weight(i);
            let record_key = self.entries_by_address.box_key(account);
            let (receiver, refund) =
                release_deposit(record_key, account, entryTotalMBR);
            if refund > disbursementCost
                && self.can_receive_algo(receiver, refund - disbursementCost)
            {
                AbiPayment::new(receiver, refund - disbursementCost).submit();
            }
            n += 1;
        }
        self.refund_mbr_cursor
            .set(self.refund_mbr_cursor.get() + iteration_amount);
    }

    #[puya_sdk::method]
    pub fn clearWeightsBoxes(&self) -> u64 {
        logged_assert!(self.prize_claimed.get() != 0, "errPncl");
        logged_assert!(
            self.entry_count.get() == self.refund_mbr_cursor.get(),
            "errRfnc"
        );
        if !self.weight_totals.exists() {
            return 0;
        }
        let _ = self.weight_totals.delete();
        let returnAmount: u64 = WEIGHTS_MBR;
        let funder = self.funder.get();
        if self.can_receive_algo(funder.account, returnAmount) {
            AbiPayment::new(funder.account, returnAmount).submit();
        }
        returnAmount
    }

    #[puya_sdk::method(name = "deleteApplication", allow_actions = ["DeleteApplication"])]
    pub fn deleteApplication(&self) {
        logged_assert!(
            tx::sender() == global::creator_address(),
            "errMbff"
        );
        logged_assert!(self.prize_claimed.get() != 0, "errPncl");
        logged_assert!(
            self.entry_count.get() == self.refund_mbr_cursor.get(),
            "errRfnc"
        );
        logged_assert!(self.weights_box_count.get() == 0, "errShwb");
        let _ = self.weight_totals.delete();

        let current = global::current_application_address();
        let creator = global::creator_address();
        let ticket_asset = self.ticket_asset.get();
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
        if self.is_prize_box.get() == 0 && current.is_opted_in_asset(AssetId(prize)) {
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

    #[puya_sdk::method(name = "gatedEnter")]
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

    #[puya_sdk::method(name = "gatedEnter")]
    pub fn legacyGatedEnter(
        &self,
        gateTxn: AppCallTxn,
        payment: PaymentTxn,
        marketplace: Address,
    ) {
        self.assert_gate(gateTxn, true, 0);
        self.enter_impl(payment, marketplace, true);
    }

    #[puya_sdk::method]
    pub fn enter(&self, payment: PaymentTxn, marketplace: Address) {
        self.enter_impl(payment, marketplace, false);
    }

    #[puya_sdk::method(name = "gatedEnterAsa")]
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

    #[puya_sdk::method(name = "gatedEnterAsa")]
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

    #[puya_sdk::method]
    pub fn enterAsa(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        marketplace: Address,
    ) {
        self.enter_asa_impl(payment, assetXfer, marketplace, false);
    }

    #[puya_sdk::method(name = "gatedAdd")]
    pub fn gatedAdd(&self, gateTxn: AppCallTxn, payment: PaymentTxn, wallet: u64) {
        self.assert_gate(gateTxn, false, wallet);
        self.add_impl(payment, true);
    }

    #[puya_sdk::method(name = "gatedAdd")]
    pub fn legacyGatedAdd(&self, gateTxn: AppCallTxn, payment: PaymentTxn) {
        self.assert_gate(gateTxn, true, 0);
        self.add_impl(payment, true);
    }

    #[puya_sdk::method]
    pub fn add(&self, payment: PaymentTxn) {
        self.add_impl(payment, false);
    }

    #[puya_sdk::method(name = "gatedAddAsa")]
    pub fn gatedAddAsa(
        &self,
        gateTxn: AppCallTxn,
        assetXfer: AssetTransferTxn,
        wallet: u64,
    ) {
        self.assert_gate(gateTxn, false, wallet);
        self.add_asa_impl(assetXfer, true);
    }

    #[puya_sdk::method(name = "gatedAddAsa")]
    pub fn legacyGatedAddAsa(&self, gateTxn: AppCallTxn, assetXfer: AssetTransferTxn) {
        self.assert_gate(gateTxn, true, 0);
        self.add_asa_impl(assetXfer, true);
    }

    #[puya_sdk::method]
    pub fn addAsa(&self, assetXfer: AssetTransferTxn) {
        self.add_asa_impl(assetXfer, false);
    }

    #[puya_sdk::method]
    pub fn raffle(&self) {
        logged_assert!(
            global::latest_timestamp() > self.end_timestamp.get(),
            "errRhne"
        );
        logged_assert!(self.winning_ticket.get() == 0, "errWadr");
        logged_assert!(
            self.winner.get() == global::zero_address(),
            "errWafd"
        );

        if self.raffle_round.get() == 0 {
            let min_entries = if self.min_entries.get() > 0 {
                self.min_entries.get()
            } else {
                1
            };
            if self.entry_count.get() < min_entries || self.ticket_count.get() == 0 {
                self.failed.set(1);
                self.winner.set(self.seller.get());
                return;
            }
            if self.ticket_count.get() == 1 {
                self.winning_ticket.set(1);
                return;
            }
            self.commit_draw_round();
            return;
        }

        logged_assert!(
            global::round() >= self.raffle_round.get() + BEACON_LAG_ROUNDS,
            "errNetm"
        );
        let vrf_beacon = get_other_app_list(self.akita_dao().get()).vrfBeacon;
        let seed: Bytes = __puya_client_AkitaRaffleAbi::get(AppId(vrf_beacon), self.raffle_round.get(), self.salt.get()).submit_ret();
        if seed.len() == 0 {
            logged_assert!(
                global::round() >= self.raffle_round.get() + BEACON_MAX_WAIT_ROUNDS,
                "errBnrd"
            );
            self.vrf_failure_count.set(self.vrf_failure_count.get() + 1);
            self.commit_draw_round();
            return;
        }

        let rngState = pcg64_init(seed.extract(0, 16));
        let mut upperBound = self.ticket_count.get();
        if upperBound < u64::MAX {
            upperBound += 1;
        }
        let (_state, rngResult) = pcg64_random_one(rngState, 1, upperBound);
        self.winning_ticket.set(rngResult);
    }

    #[puya_sdk::method]
    pub fn findWinner(&self, iterationAmount: u64) {
        logged_assert!(
            global::latest_timestamp() > self.end_timestamp.get(),
            "errRhne"
        );
        logged_assert!(self.winning_ticket.get() != 0, "errNwty");
        logged_assert!(
            self.winner.get() == global::zero_address(),
            "errWafd"
        );

        let winningBoxInfo = self.get_winner_weight_box_info();
        let startingIndex = winningBoxInfo.0;
        let mut currentRangeStart = winningBoxInfo.1;
        let mut currentRangeEnd: u64 = 0;

        if winningBoxInfo.2 == MAX_BOX_SKIPS_PER_CALL {
            self.find_winner_cursors.set(FindWinnerCursors {
                index: startingIndex,
                amountIndex: currentRangeStart,
            });
            return;
        }

        logged_assert!(
            startingIndex < self.entry_count.get(),
            "errWnfd"
        );
        let remainder: u64 = self.entry_count.get() - startingIndex;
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
        puya_sdk::ensure_budget(iteration_amount * 40);

        let winningTicket = self.winning_ticket.get();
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

        self.find_winner_cursors.set(FindWinnerCursors {
            index: startingIndex + iteration_amount,
            amountIndex: currentRangeStart,
        });
    }

    #[puya_sdk::method]
    pub fn claimRafflePrize(&self) {
        let winner = self.winner.get();
        logged_assert!(winner != global::zero_address(), "errWnfd");
        logged_assert!(self.prize_claimed.get() == 0, "errPacl");

        if self.failed.get() != 0 {
            self.transfer_prize(self.seller.get());
            self.prize_claimed.set(1);
            return;
        }

        self.transfer_prize(winner);
        let amounts = self.get_amounts(self.ticket_count.get(), self.is_prize_box.get() != 0);
        let loc = self.entries_by_address.get(winner);
        let entryMarketplace = self.entries.get(loc).marketplace;

        let mut leftover: u64 = amounts.akita;
        if amounts.akita > 0 {
            let escrow_app = self.akita_dao_escrow().get().app;
            let info = send_referral_payment_to(
                self.akita_dao().get(),
                self.seller_referrer.get(),
                self.ticket_asset.get(),
                amounts.akita,
                app_address_of(escrow_app),
            );
            leftover = info.leftover;
        }

        let ticket_asset = self.ticket_asset.get();
        let dao = self.akita_dao().get();
        let escrow_conf = self.akita_dao_escrow().get();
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
        self.prize_claimed.set(1);
    }

    // ---- READ ONLY METHODS ----

    #[puya_sdk::method(readonly = true)]
    pub fn mbr(&self) -> RaffleMBRData {
        RaffleMBRData {
            entries: self.entry_deposit() - ENTRIES_BY_ADDRESS_MBR,
            weights: WEIGHTS_MBR,
            entriesByAddress: ENTRIES_BY_ADDRESS_MBR,
        }
    }

    #[puya_sdk::method(name = "isLive", readonly = true)]
    pub fn isLive(&self) -> bool {
        global::latest_timestamp() >= self.start_timestamp.get()
            && global::latest_timestamp() <= self.end_timestamp.get()
    }

    #[puya_sdk::method(name = "getState")]
    pub fn getState(&self) -> RaffleState {
        RaffleState {
            ticketAsset: self.ticket_asset.get(),
            startTimestamp: self.start_timestamp.get(),
            endTimestamp: self.end_timestamp.get(),
            seller: self.seller.get(),
            minTickets: self.min_tickets.get(),
            maxTickets: self.max_tickets.get(),
            entryCount: self.entry_count.get(),
            ticketCount: self.ticket_count.get(),
            winningTicket: self.winning_ticket.get(),
            winner: self.winner.get(),
            prize: self.prize.get(),
            prizeClaimed: self.prize_claimed.get() != 0,
            gateID: self.gate_id.get(),
            vrfFailureCount: self.vrf_failure_count.get(),
            entryID: self.entry_id.get(),
            refundMBRCursor: self.refund_mbr_cursor.get(),
            minEntries: self.min_entries.get(),
            failed: self.failed.get() != 0,
            raffleRound: self.raffle_round.get(),
        }
    }
}

impl FeeGeneratorBase for Raffle {}
impl AkitaBase for Raffle {}
impl RaffleBase for Raffle {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaRaffleAbi {
    #[puya_sdk::method(name = "transfer")]
    fn transfer(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: u64, arg1: puya_sdk::Bytes) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaRaffleAbiMarker;
impl AkitaRaffleAbi for AkitaRaffleAbiMarker {}

