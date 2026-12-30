//! Port of Akita's `AuctionFactory` (`smart_contracts/auction/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{
    AppCallTxn, AssetTransferTxn, PaymentTransaction, TransactionBase,
};
use puya_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, FixedBytes, OnCompletion, String, TxnType, global,
    itxn, selector, tx,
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
fn SEL_AUCTION_CREATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::create)
}

#[puya_sdk::contract(
    name = "AuctionFactory",
    state_totals(global_bytes = 56, global_uints = 8)
)]
pub struct AuctionFactory {
    // Factory state (`childContractVersion`, `boxedContract`) and fee-generator/base state
    // come from the `FactoryState` / `FeeGeneratorState` / `AkitaBaseState` traits.
}

impl AkitaBaseState for AuctionFactory {}
impl FeeGeneratorState for AuctionFactory {}
impl FactoryState for AuctionFactory {}

#[puya_sdk::contract(
    name = "AuctionFactory",
)]
impl AuctionFactory {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        childVersion: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.version().set(version);
        self.child_contract_version().set(childVersion);
        self.akita_dao().set(akitaDAO);
        self.akita_dao_escrow().set(akitaDAOEscrow);
    }

    fn validate_raffle_config(&self, bidFee: u64, startingBid: u64, weightsListCount: u64) {
        if bidFee > 0 {
            puya_sdk::logged_assert!(startingBid > 0, "errSbrq");
            puya_sdk::logged_assert!(weightsListCount > 0, "errFanw");
        } else {
            puya_sdk::logged_assert!(weightsListCount == 0, "errWnbf");
        }
    }

    fn weights_mbr(&self, weightsListCount: u64) -> u64 {
        if weightsListCount > 0 {
            self.mbr().weights
        } else {
            0
        }
    }

    fn creation_fee(&self) -> u64 {
        get_nft_fees(self.akita_dao().value()).auctionCreationFee
    }

    fn pay_creation_fee(&self, fee: u64) {
        if fee > 0 {
            let escrow_address = AppId(self.akita_dao_escrow().value().app).address();
            AbiPayment::new(escrow_address, fee).submit();
        }
    }

    fn child_extra_pages(&self, clear_size: u64) -> u64 {
        let approval_size = boxed_program_size(self.boxed_contract().key());
        program_extra_pages(
            approval_size,
            clear_size,
            LEGACY_CHILD_EXTRA_PROGRAM_PAGES,
        )
    }

    fn child_pages_mbr(&self, clear_size: u64) -> u64 {
        program_pages_mbr(self.child_extra_pages(clear_size))
    }

    fn call_optin(&self, child: AppId, asset: u64) {
        let child_address = child.address();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(child_address);
        itxn::field_amount(global::asset_opt_in_min_balance());
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_application_id(child);
        itxn::field_application_args(SEL_AUCTION_OPTIN());
        itxn::field_application_args(asset.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    fn call_init(&self, child: AppId, weightsListCount: u64, weights_mbr: u64) {
        let child_address = child.address();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(child_address);
        itxn::field_amount(weights_mbr);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_application_id(child);
        itxn::field_application_args(SEL_AUCTION_INIT());
        itxn::field_application_args(weightsListCount.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    fn call_delete_child(&self, child: AppId, selector_bytes: puya_sdk::Bytes) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_id(child);
        itxn::field_application_args(selector_bytes);
        itxn::field_fee(0);
        itxn::submit();
    }

    fn create_auction_app(
        &self,
        prize: u64,
        is_prize_box: bool,
        bid_asset: u64,
        bid_fee: u64,
        starting_bid: u64,
        bid_minimum_increase: u64,
        start_timestamp: u64,
        end_timestamp: u64,
        funder: FunderInfo,
        seller: Address,
        creator_royalty: u64,
        gate_id: u64,
        marketplace: Address,
        akita_config: AkitaConfig,
        seller_referrer: Address,
    ) -> AppId {
        let chunk0 = boxed_program_chunk(self.boxed_contract().key(), 0);
        let chunk1 = boxed_program_chunk(self.boxed_contract().key(), 1);
        let chunk2 = boxed_program_chunk(self.boxed_contract().key(), 2);
        let chunk3 = boxed_program_chunk(self.boxed_contract().key(), 3);
        let extra_pages = self.child_extra_pages(4);
        let version = self.child_contract_version().value();

        let tail = (akita_config, seller_referrer);

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_extra_program_pages(extra_pages);
        itxn::field_global_num_byte_slice(10);
        itxn::field_global_num_uint(25);
        itxn::field_clear_state_program_pages(Bytes::from_slice(AUCTION_CLEAR_STATE_PROGRAM));
        itxn::field_approval_program_pages(chunk0);
        itxn::field_approval_program_pages(chunk1);
        itxn::field_approval_program_pages(chunk2);
        itxn::field_approval_program_pages(chunk3);
        itxn::field_application_args(SEL_AUCTION_CREATE());
        itxn::field_application_args(prize.arc4_encode());
        itxn::field_application_args(is_prize_box.arc4_encode());
        itxn::field_application_args(bid_asset.arc4_encode());
        itxn::field_application_args(bid_fee.arc4_encode());
        itxn::field_application_args(starting_bid.arc4_encode());
        itxn::field_application_args(bid_minimum_increase.arc4_encode());
        itxn::field_application_args(start_timestamp.arc4_encode());
        itxn::field_application_args(end_timestamp.arc4_encode());
        itxn::field_application_args(funder.arc4_encode());
        itxn::field_application_args(seller.arc4_encode());
        itxn::field_application_args(creator_royalty.arc4_encode());
        itxn::field_application_args(gate_id.arc4_encode());
        itxn::field_application_args(marketplace.arc4_encode());
        itxn::field_application_args(version.arc4_encode());
        itxn::field_application_args(tail.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();

        itxn::created_application_id()
    }

    fn new_auction_impl(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        name: String,
        proof: puya_sdk::Array<FixedBytes<32>>,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
        sellerReferrer: Address,
    ) -> u64 {
        puya_sdk::logged_assert!(bidMinimumIncrease > 0, "errBinc");
        puya_sdk::logged_assert!(
            endTimestamp > startTimestamp + 300,
            "errEmfm"
        );
        puya_sdk::logged_assert!(self.boxed_contract().exists(), "errCnst");
        self.validate_raffle_config(bidFee, startingBid, weightsListCount);

        let is_algo_bid = bidAssetID == 0;
        puya_sdk::logged_assert!(
            is_algo_bid
                || global::current_application_address()
                    .is_opted_in_asset(AssetId(bidAssetID)),
            "errNopt"
        );

        let optin_mbr = global::asset_opt_in_min_balance() * (if is_algo_bid { 1 } else { 2 });

        let axfer_asset = assetXfer.xfer_asset().0;
        let mut disbursement_mbr = disbursement_cost(1)
            + rewards_opt_in_cost(self.akita_dao().value(), axfer_asset);
        if is_algo_bid {
            disbursement_mbr += disbursement_cost(1);
        } else {
            disbursement_mbr += disbursement_cost(5)
                + rewards_opt_in_cost(self.akita_dao().value(), bidAssetID);
        }

        let child_app_mbr = global::min_balance()
            + optin_mbr
            + self.weights_mbr(weightsListCount)
            + disbursement_mbr;
        let total_mbr = self.child_pages_mbr(4)
            + (GLOBAL_STATE_KEY_UINT_COST * 25)
            + (GLOBAL_STATE_KEY_BYTES_COST * 10)
            + child_app_mbr;

        let creation_fee = self.creation_fee();
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(
            payment.amount() == total_mbr + creation_fee,
            "errIpay"
        );

        puya_sdk::logged_assert!(assetXfer.sender() == tx::sender(), "errIxfr");
        puya_sdk::logged_assert!(axfer_asset != bidAssetID, "errPiba");
        puya_sdk::logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        puya_sdk::logged_assert!(assetXfer.asset_amount() > 0, "errIxfr");
        let axfer_asset_id = AssetId(axfer_asset);
        puya_sdk::logged_assert!(
            axfer_asset_id.clawback() == global::zero_address()
                && axfer_asset_id.freeze() == global::zero_address(),
            "errPszb"
        );

        let creator_royalty = royalties(
            self.akita_dao().value(),
            axfer_asset,
            name,
            proof,
        );

        self.pay_creation_fee(creation_fee);

        let auction_app = self.create_auction_app(
            axfer_asset,
            false,
            bidAssetID,
            bidFee,
            startingBid,
            bidMinimumIncrease,
            startTimestamp,
            endTimestamp,
            FunderInfo {
                account: payment.sender(),
                amount: total_mbr,
            },
            tx::sender(),
            creator_royalty,
            gateID,
            marketplace,
            AkitaConfig {
                akitaDAO: self.akita_dao().value(),
                akitaDAOEscrow: self.akita_dao_escrow().value(),
            },
            sellerReferrer,
        );

        let auction_address = auction_app.address();
        AbiPayment::new(auction_address, global::min_balance() + disbursement_mbr).submit();

        self.call_optin(auction_app, axfer_asset);

        AbiAssetTransfer::new(axfer_asset_id, auction_address, assetXfer.asset_amount()).submit();

        if !is_algo_bid {
            self.call_optin(auction_app, bidAssetID);
        }

        if bidFee > 0 {
            let weights_mbr = self.weights_mbr(weightsListCount);
            self.call_init(auction_app, weightsListCount, weights_mbr);
        }

        auction_app.0
    }

    #[puya_sdk::method(name = "newAuction")]
    pub fn new_auction(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        name: String,
        proof: puya_sdk::Array<FixedBytes<32>>,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
        wallet: u64,
    ) -> u64 {
        let seller_referrer = principal_of(self.akita_dao().value(), wallet).referrer;
        self.new_auction_impl(
            payment,
            assetXfer,
            name,
            proof,
            bidAssetID,
            bidFee,
            startingBid,
            bidMinimumIncrease,
            startTimestamp,
            endTimestamp,
            gateID,
            marketplace,
            weightsListCount,
            seller_referrer,
        )
    }

    #[puya_sdk::method(name = "newAuction")]
    pub fn legacy_new_auction(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        name: String,
        proof: puya_sdk::Array<FixedBytes<32>>,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        let seller_referrer = get_legacy_seller_referrer(self.akita_dao().value());
        self.new_auction_impl(
            payment,
            assetXfer,
            name,
            proof,
            bidAssetID,
            bidFee,
            startingBid,
            bidMinimumIncrease,
            startTimestamp,
            endTimestamp,
            gateID,
            marketplace,
            weightsListCount,
            seller_referrer,
        )
    }

    fn new_prize_box_auction_impl(
        &self,
        prizeBoxTransferTxn: AppCallTxn,
        payment: PaymentTransaction,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
        sellerReferrer: Address,
    ) -> u64 {
        puya_sdk::logged_assert!(
            prizeBoxTransferTxn.app_args(0) == SEL_PRIZE_BOX_TRANSFER()
                && prizeBoxTransferTxn.on_completion() == OnCompletion::NoOp as u64,
            "errBmpt"
        );
        let prize_box_id = prizeBoxTransferTxn.app_id().0;
        puya_sdk::logged_assert!(
            get_prize_box_owner(self.akita_dao().value(), prize_box_id)
                == global::current_application_address(),
            "errNpbo"
        );
        puya_sdk::logged_assert!(bidMinimumIncrease > 0, "errBinc");
        puya_sdk::logged_assert!(
            endTimestamp > startTimestamp + 300,
            "errEmfm"
        );
        puya_sdk::logged_assert!(self.boxed_contract().exists(), "errCnst");
        self.validate_raffle_config(bidFee, startingBid, weightsListCount);

        let is_algo_bid = bidAssetID == 0;
        puya_sdk::logged_assert!(
            is_algo_bid
                || global::current_application_address()
                    .is_opted_in_asset(AssetId(bidAssetID)),
            "errNopt"
        );
        let optin_mbr = if is_algo_bid {
            0
        } else {
            global::asset_opt_in_min_balance()
        };

        let disbursement_mbr = if is_algo_bid {
            disbursement_cost(1)
        } else {
            disbursement_cost(4)
                + rewards_opt_in_cost(self.akita_dao().value(), bidAssetID)
        };

        let child_app_mbr = global::min_balance()
            + optin_mbr
            + self.weights_mbr(weightsListCount)
            + disbursement_mbr;
        let total_mbr = self.child_pages_mbr(4)
            + (GLOBAL_STATE_KEY_UINT_COST * 25)
            + (GLOBAL_STATE_KEY_BYTES_COST * 10)
            + child_app_mbr;

        let creation_fee = self.creation_fee();
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(
            payment.amount() == total_mbr + creation_fee,
            "errIpay"
        );

        let empty_proof = puya_sdk::Array::<FixedBytes<32>>::new();
        let creator_royalty = royalties(
            self.akita_dao().value(),
            0,
            String::empty(),
            empty_proof,
        );

        self.pay_creation_fee(creation_fee);

        let auction_app = self.create_auction_app(
            prize_box_id,
            true,
            bidAssetID,
            bidFee,
            startingBid,
            bidMinimumIncrease,
            startTimestamp,
            endTimestamp,
            FunderInfo {
                account: payment.sender(),
                amount: total_mbr,
            },
            tx::sender(),
            creator_royalty,
            gateID,
            marketplace,
            AkitaConfig {
                akitaDAO: self.akita_dao().value(),
                akitaDAOEscrow: self.akita_dao_escrow().value(),
            },
            sellerReferrer,
        );

        let auction_address = auction_app.address();
        common::__puya_client_PrizeBoxAbi::transfer(AppId(prize_box_id), auction_address).submit();

        AbiPayment::new(auction_address, global::min_balance() + disbursement_mbr).submit();

        if !is_algo_bid {
            self.call_optin(auction_app, bidAssetID);
        }

        if bidFee > 0 {
            let weights_mbr = self.weights_mbr(weightsListCount);
            self.call_init(auction_app, weightsListCount, weights_mbr);
        }

        auction_app.0
    }

    #[puya_sdk::method(name = "newPrizeBoxAuction")]
    pub fn new_prize_box_auction(
        &self,
        prizeBoxTransferTxn: AppCallTxn,
        payment: PaymentTransaction,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
        wallet: u64,
    ) -> u64 {
        let seller_referrer = principal_of(self.akita_dao().value(), wallet).referrer;
        self.new_prize_box_auction_impl(
            prizeBoxTransferTxn,
            payment,
            bidAssetID,
            bidFee,
            startingBid,
            bidMinimumIncrease,
            startTimestamp,
            endTimestamp,
            gateID,
            marketplace,
            weightsListCount,
            seller_referrer,
        )
    }

    #[puya_sdk::method(name = "newPrizeBoxAuction")]
    pub fn legacy_new_prize_box_auction(
        &self,
        prizeBoxTransferTxn: AppCallTxn,
        payment: PaymentTransaction,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        let seller_referrer = get_legacy_seller_referrer(self.akita_dao().value());
        self.new_prize_box_auction_impl(
            prizeBoxTransferTxn,
            payment,
            bidAssetID,
            bidFee,
            startingBid,
            bidMinimumIncrease,
            startTimestamp,
            endTimestamp,
            gateID,
            marketplace,
            weightsListCount,
            seller_referrer,
        )
    }

    #[puya_sdk::method(name = "deleteAuctionApp")]
    pub fn delete_auction_app(&self, appId: u64) {
        puya_sdk::logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNauc"
        );
        let seller = Address::from_bytes_unchecked(app_global_bytes(appId, AUCTION_KEY_SELLER));
        puya_sdk::logged_assert!(seller == tx::sender(), "errNpbo");

        let balance_before = global::current_application_address().balance();
        let min_before = global::current_application_address().min_balance();
        let funder = get_funder(appId);

        self.call_delete_child(AppId(appId), SEL_AUCTION_DELETE());

        let refund = released_refund(funder.amount, balance_before, min_before, 0);
        if refund > 0 {
            AbiPayment::new(funder.account, refund).submit();
        }
    }

    #[puya_sdk::method(name = "cancelAuction")]
    pub fn cancel_auction(&self, appId: u64) {
        puya_sdk::logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNauc"
        );
        let seller = Address::from_bytes_unchecked(app_global_bytes(appId, AUCTION_KEY_SELLER));
        puya_sdk::logged_assert!(seller == tx::sender(), "errNpbo");

        let balance_before = global::current_application_address().balance();
        let min_before = global::current_application_address().min_balance();
        let funder = get_funder(appId);

        self.call_delete_child(AppId(appId), SEL_AUCTION_CANCEL());

        let refund = released_refund(funder.amount, balance_before, min_before, 0);
        if refund > 0 {
            AbiPayment::new(funder.account, refund).submit();
        }
    }

    #[puya_sdk::method(name = "newAuctionCost", readonly)]
    pub fn new_auction_cost(
        &self,
        isPrizeBox: bool,
        bidAssetID: u64,
        prizeAssetID: u64,
        weightsListCount: u64,
    ) -> u64 {
        let is_algo_bid = bidAssetID == 0;
        let optin_mbr = global::asset_opt_in_min_balance()
            * (if isPrizeBox {
                if is_algo_bid { 0 } else { 1 }
            } else if is_algo_bid {
                1
            } else {
                2
            });

        let mut disbursement_mbr: u64 = 0;
        if !isPrizeBox {
            disbursement_mbr +=
                disbursement_cost(1) + rewards_opt_in_cost(self.akita_dao().value(), prizeAssetID);
            if is_algo_bid {
                disbursement_mbr += disbursement_cost(1);
            } else {
                disbursement_mbr += disbursement_cost(5)
                    + rewards_opt_in_cost(self.akita_dao().value(), bidAssetID);
            }
        } else if is_algo_bid {
            disbursement_mbr = disbursement_cost(1);
        } else {
            disbursement_mbr =
                disbursement_cost(4) + rewards_opt_in_cost(self.akita_dao().value(), bidAssetID);
        }

        let child_app_mbr = global::min_balance()
            + optin_mbr
            + self.weights_mbr(weightsListCount)
            + disbursement_mbr;
        let total_mbr = self.child_pages_mbr(4)
            + (GLOBAL_STATE_KEY_UINT_COST * 25)
            + (GLOBAL_STATE_KEY_BYTES_COST * 10)
            + child_app_mbr;

        total_mbr + self.creation_fee()
    }
}

impl FactoryBase for AuctionFactory {}
impl AuctionFactoryMbr for AuctionFactory {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AuctionAbi {
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: u64, arg1: bool, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: u64, arg7: u64, arg8: (puya_sdk::Address, u64), arg9: puya_sdk::Address, arg10: u64, arg11: u64, arg12: puya_sdk::Address, arg13: puya_sdk::String, arg14: (u64, (puya_sdk::String, u64)), arg15: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct AuctionAbiMarker;
impl AuctionAbi for AuctionAbiMarker {}

