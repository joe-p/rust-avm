//! Port of Akita's `AuctionFactory` (`smart_contracts/auction/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::gtxn::{
    AppCallTxn, AssetTransferTxn, PaymentTransaction, Transaction, TransactionBase,
};
use avm_sdk::{
    Address, AppId, Arc4Codec, AssetId, Box, Bytes, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, global, itxn, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const SEL_AUCTION_CREATE: &[u8; 4] = selector!(
    "create(uint64,bool,uint64,uint64,uint64,uint64,uint64,uint64,(address,uint64),address,uint64,uint64,address,string,(uint64,(string,uint64)),address)void"
);

#[avm_sdk::contract(
    name = "AuctionFactory",
    state_totals(global_bytes = 56, global_uints = 8, local_bytes = 0, local_uints = 0)
)]
pub struct AuctionFactory {
    #[state(key = "child_contract_version")]
    childContractVersion: GlobalState<String>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "bc")]
    boxedContract: Box<Bytes>,
}

#[avm_sdk::contract(name = "AuctionFactory")]
impl AuctionFactory {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        childVersion: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.version.set(version);
        self.childContractVersion.set(childVersion);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);
    }

    fn validate_raffle_config(&self, bidFee: u64, startingBid: u64, weightsListCount: u64) {
        if bidFee > 0 {
            avm_sdk::logged_assert!(startingBid > 0, "errSbrq");
            avm_sdk::logged_assert!(weightsListCount > 0, "errFanw");
        } else {
            avm_sdk::logged_assert!(weightsListCount == 0, "errWnbf");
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
        get_nft_fees(self.akitaDAO.value()).auctionCreationFee
    }

    fn pay_creation_fee(&self, fee: u64) {
        if fee > 0 {
            let escrow_address = AppId(self.akitaDAOEscrow.value().app).address();
            itxn::pay(escrow_address, fee);
        }
    }

    fn child_extra_pages(&self, clear_size: u64) -> u64 {
        let approval_size = boxed_program_size(self.boxedContract.key());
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
        itxn::field_application_args(Bytes::from_slice(SEL_AUCTION_OPTIN));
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
        itxn::field_application_args(Bytes::from_slice(SEL_AUCTION_INIT));
        itxn::field_application_args(weightsListCount.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    fn call_delete_child(&self, child: AppId, selector_bytes: &[u8; 4]) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_id(child);
        itxn::field_application_args(Bytes::from_slice(selector_bytes));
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
        let chunk0 = boxed_program_chunk(self.boxedContract.key(), 0);
        let chunk1 = boxed_program_chunk(self.boxedContract.key(), 1);
        let chunk2 = boxed_program_chunk(self.boxedContract.key(), 2);
        let chunk3 = boxed_program_chunk(self.boxedContract.key(), 3);
        let extra_pages = self.child_extra_pages(4);
        let version = self.childContractVersion.value();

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
        itxn::field_application_args(Bytes::from_slice(SEL_AUCTION_CREATE));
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
        proof: avm_sdk::Array<FixedBytes<32>>,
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
        avm_sdk::logged_assert!(bidMinimumIncrease > 0, "errBinc");
        avm_sdk::logged_assert!(
            endTimestamp > startTimestamp + 300,
            "errEmfm"
        );
        avm_sdk::logged_assert!(self.boxedContract.exists(), "errCnst");
        self.validate_raffle_config(bidFee, startingBid, weightsListCount);

        let is_algo_bid = bidAssetID == 0;
        avm_sdk::logged_assert!(
            is_algo_bid
                || global::current_application_address()
                    .is_opted_in_asset(AssetId(bidAssetID)),
            "errNopt"
        );

        let optin_mbr = global::asset_opt_in_min_balance() * (if is_algo_bid { 1 } else { 2 });

        let axfer_asset = assetXfer.xfer_asset().0;
        let mut disbursement_mbr = disbursement_cost(1)
            + rewards_opt_in_cost(self.akitaDAO.value(), axfer_asset);
        if is_algo_bid {
            disbursement_mbr += disbursement_cost(1);
        } else {
            disbursement_mbr += disbursement_cost(5)
                + rewards_opt_in_cost(self.akitaDAO.value(), bidAssetID);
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
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            payment.amount() == total_mbr + creation_fee,
            "errIpay"
        );

        avm_sdk::logged_assert!(assetXfer.sender() == tx::sender(), "errIxfr");
        avm_sdk::logged_assert!(axfer_asset != bidAssetID, "errPiba");
        avm_sdk::logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        avm_sdk::logged_assert!(assetXfer.asset_amount() > 0, "errIxfr");
        let axfer_asset_id = AssetId(axfer_asset);
        avm_sdk::logged_assert!(
            axfer_asset_id.clawback() == global::zero_address()
                && axfer_asset_id.freeze() == global::zero_address(),
            "errPszb"
        );

        let creator_royalty = royalties(
            self.akitaDAO.value(),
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
                akitaDAO: self.akitaDAO.value(),
                akitaDAOEscrow: self.akitaDAOEscrow.value(),
            },
            sellerReferrer,
        );

        let auction_address = auction_app.address();
        itxn::pay(
            auction_address,
            global::min_balance() + disbursement_mbr,
        );

        self.call_optin(auction_app, axfer_asset);

        itxn::asset_transfer(
            axfer_asset_id,
            auction_address,
            assetXfer.asset_amount(),
        );

        if !is_algo_bid {
            self.call_optin(auction_app, bidAssetID);
        }

        if bidFee > 0 {
            let weights_mbr = self.weights_mbr(weightsListCount);
            self.call_init(auction_app, weightsListCount, weights_mbr);
        }

        auction_app.0
    }

    #[avm_sdk::method(name = "newAuction")]
    pub fn new_auction(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        name: String,
        proof: avm_sdk::Array<FixedBytes<32>>,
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
        let seller_referrer = principal_of(self.akitaDAO.value(), wallet).referrer;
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

    #[avm_sdk::method(name = "newAuction")]
    pub fn legacy_new_auction(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        name: String,
        proof: avm_sdk::Array<FixedBytes<32>>,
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
        let seller_referrer = get_legacy_seller_referrer(self.akitaDAO.value());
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
        avm_sdk::logged_assert!(
            prizeBoxTransferTxn.app_args(0) == Bytes::from_slice(SEL_PRIZE_BOX_TRANSFER)
                && prizeBoxTransferTxn.on_completion() == OnCompletion::NoOp as u64,
            "errBmpt"
        );
        let prize_box_id = prizeBoxTransferTxn.app_id().0;
        avm_sdk::logged_assert!(
            get_prize_box_owner(self.akitaDAO.value(), prize_box_id)
                == global::current_application_address(),
            "errNpbo"
        );
        avm_sdk::logged_assert!(bidMinimumIncrease > 0, "errBinc");
        avm_sdk::logged_assert!(
            endTimestamp > startTimestamp + 300,
            "errEmfm"
        );
        avm_sdk::logged_assert!(self.boxedContract.exists(), "errCnst");
        self.validate_raffle_config(bidFee, startingBid, weightsListCount);

        let is_algo_bid = bidAssetID == 0;
        avm_sdk::logged_assert!(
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
                + rewards_opt_in_cost(self.akitaDAO.value(), bidAssetID)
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
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            payment.amount() == total_mbr + creation_fee,
            "errIpay"
        );

        let empty_proof = avm_sdk::Array::<FixedBytes<32>>::new();
        let creator_royalty = royalties(
            self.akitaDAO.value(),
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
                akitaDAO: self.akitaDAO.value(),
                akitaDAOEscrow: self.akitaDAOEscrow.value(),
            },
            sellerReferrer,
        );

        let auction_address = auction_app.address();
        arc4::abi_call_1::<Address>(
            AppId(prize_box_id),
            SEL_PRIZE_BOX_TRANSFER,
            auction_address,
        );

        itxn::pay(
            auction_address,
            global::min_balance() + disbursement_mbr,
        );

        if !is_algo_bid {
            self.call_optin(auction_app, bidAssetID);
        }

        if bidFee > 0 {
            let weights_mbr = self.weights_mbr(weightsListCount);
            self.call_init(auction_app, weightsListCount, weights_mbr);
        }

        auction_app.0
    }

    #[avm_sdk::method(name = "newPrizeBoxAuction")]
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
        let seller_referrer = principal_of(self.akitaDAO.value(), wallet).referrer;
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

    #[avm_sdk::method(name = "newPrizeBoxAuction")]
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
        let seller_referrer = get_legacy_seller_referrer(self.akitaDAO.value());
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

    #[avm_sdk::method(name = "deleteAuctionApp")]
    pub fn delete_auction_app(&self, appId: u64) {
        avm_sdk::logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNauc"
        );
        let seller = Address::from_bytes_unchecked(app_global_bytes(appId, AUCTION_KEY_SELLER));
        avm_sdk::logged_assert!(seller == tx::sender(), "errNpbo");

        let balance_before = global::current_application_address().balance();
        let min_before = global::current_application_address().min_balance();
        let funder = get_funder(appId);

        self.call_delete_child(AppId(appId), SEL_AUCTION_DELETE);

        let refund = released_refund(funder.amount, balance_before, min_before, 0);
        if refund > 0 {
            itxn::pay(funder.account, refund);
        }
    }

    #[avm_sdk::method(name = "cancelAuction")]
    pub fn cancel_auction(&self, appId: u64) {
        avm_sdk::logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNauc"
        );
        let seller = Address::from_bytes_unchecked(app_global_bytes(appId, AUCTION_KEY_SELLER));
        avm_sdk::logged_assert!(seller == tx::sender(), "errNpbo");

        let balance_before = global::current_application_address().balance();
        let min_before = global::current_application_address().min_balance();
        let funder = get_funder(appId);

        self.call_delete_child(AppId(appId), SEL_AUCTION_CANCEL);

        let refund = released_refund(funder.amount, balance_before, min_before, 0);
        if refund > 0 {
            itxn::pay(funder.account, refund);
        }
    }

    #[avm_sdk::method(name = "newAuctionCost", readonly)]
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
                disbursement_cost(1) + rewards_opt_in_cost(self.akitaDAO.value(), prizeAssetID);
            if is_algo_bid {
                disbursement_mbr += disbursement_cost(1);
            } else {
                disbursement_mbr += disbursement_cost(5)
                    + rewards_opt_in_cost(self.akitaDAO.value(), bidAssetID);
            }
        } else if is_algo_bid {
            disbursement_mbr = disbursement_cost(1);
        } else {
            disbursement_mbr =
                disbursement_cost(4) + rewards_opt_in_cost(self.akitaDAO.value(), bidAssetID);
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

    #[avm_sdk::method(name = "initBoxedContract")]
    pub fn init_boxed_contract(&self, version: String, size: u64) {
        let dao_wallet_id = get_akita_dao_wallet_id(self.akitaDAO.value());
        let authorized = if dao_wallet_id == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(dao_wallet_id).address()
        };
        avm_sdk::logged_assert!(authorized, "errNdao");
        self.childContractVersion.set(version);
        if !self.boxedContract.exists() {
            let _ = self.boxedContract.create(size);
        } else {
            self.boxedContract.resize(size);
        }
    }

    #[avm_sdk::method(name = "loadBoxedContract")]
    pub fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expected_previous_calls = offset / 2032;
        let txn = Transaction::from_group_index(
            tx::group_index() - expected_previous_calls - 1,
        );
        avm_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == Bytes::from_slice(SEL_FACTORY_INIT_BOXED)
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        avm_sdk::logged_assert!(self.boxedContract.exists(), "errCnst");
        self.boxedContract.replace(offset, data);
    }

    #[avm_sdk::method(name = "deleteBoxedContract")]
    pub fn delete_boxed_contract(&self) {
        avm_sdk::logged_assert!(
            tx::sender() == get_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        let _ = self.boxedContract.delete();
    }

    #[avm_sdk::method(name = "optIn")]
    pub fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akitaDAOEscrow.value();
        let escrow_address = AppId(escrow.app).address();
        let count = split_opt_in_count(escrow_address, asset);
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        avm_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();

        if count > 0 && escrow.name.len() > 0 {
            let _ = opt_akita_escrow_in_and_send(self.akitaDAO.value(), escrow, asset, 0);
        }
    }

    #[avm_sdk::method(name = "optInCost", readonly)]
    pub fn opt_in_cost(&self, asset: u64) -> u64 {
        let escrow = self.akitaDAOEscrow.value();
        let count = split_opt_in_count(AppId(escrow.app).address(), asset);
        global::asset_opt_in_min_balance() * (1 + count)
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

    #[avm_sdk::method(name = "mbr", readonly)]
    pub fn mbr(&self) -> AuctionMBRData {
        AuctionMBRData {
            bids: AUCTION_MBR_BIDS,
            weights: AUCTION_MBR_WEIGHTS,
            bidsByAddress: AUCTION_MBR_BIDS_BY_ADDRESS,
            locations: AUCTION_MBR_LOCATIONS,
        }
    }
}
