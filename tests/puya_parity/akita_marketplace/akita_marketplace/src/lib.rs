#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use avm_sdk::gtxn::{
    ApplicationCallTransaction, AssetTransferTransaction, PaymentTransaction, Transaction,
    TransactionBase,
};
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Box, Bytes, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Marketplace",
    avm_version = "11",
    state_totals(
        global_bytes = 56,
        global_uints = 8,
        local_bytes = 0,
        local_uints = 0
    )
)]
pub struct Marketplace {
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

#[avm_sdk::contract(name = "Marketplace")]
impl Marketplace {
    fn key_bc(&self) -> Bytes {
        Bytes::from_slice(GLOBAL_KEY_BOXED_CONTRACT)
    }

    fn listingCost(
        &self,
        prize: u64,
        paymentAsset: u64,
        isPrizeBox: bool,
    ) -> ListingCostInfo {
        listing_cost(
            self.akitaDAO.value(),
            self.akitaDAOEscrow.value(),
            self.key_bc(),
            prize,
            paymentAsset,
            isPrizeBox,
        )
    }

    fn isLegacyListing(&self, appId: u64) -> bool {
        listing_is_legacy(appId)
    }

    fn refundListingFunder(
        &self,
        legacy: bool,
        receiver: Address,
        amount: u64,
        float: u64,
        balanceBefore: u64,
        minBefore: u64,
        forwarded: u64,
    ) {
        refund_listing_funder(
            legacy,
            receiver,
            amount,
            float,
            balanceBefore,
            minBefore,
            forwarded,
        );
    }

    fn listingFloat(&self, appId: u64) -> u64 {
        listing_float(appId)
    }

    fn assertIsListing(&self, appId: u64) {
        if AppId(appId).creator() != global::current_application_address() {
            avm_sdk::logged_err!("errNals");
        }
    }

    fn assertUngated(&self, appId: u64) {
        let gateID = intrinsics::app_global_get_ex_u64(appId, Bytes::from_slice(LISTING_KEY_GATE_ID)).0;
        if gateID != 0 {
            avm_sdk::logged_err!("errHgte");
        }
    }

    fn assertGatePassed(&self, gateTxn: ApplicationCallTransaction, appId: u64, wallet: u64) {
        let p = principal_of(self.akitaDAO.value(), wallet);
        let gateID = intrinsics::app_global_get_ex_u64(appId, Bytes::from_slice(LISTING_KEY_GATE_ID)).0;
        if !gate_check_ctx(
            gateTxn,
            self.akitaDAO.value(),
            gate_ctx(p),
            gateID,
        ) {
            avm_sdk::logged_err!("errFgte");
        }
    }

    fn assertLegacyGatePassed(&self, gateTxn: ApplicationCallTransaction, appId: u64) {
        let wallet = legacy_wallet_of(self.akitaDAO.value(), tx::sender());
        let origin = legacy_origin_or_txn_sender(wallet);
        let gateID = intrinsics::app_global_get_ex_u64(appId, Bytes::from_slice(LISTING_KEY_GATE_ID)).0;
        if !gate_check(gateTxn, self.akitaDAO.value(), origin, gateID) {
            avm_sdk::logged_err!("errFgte");
        }
    }

    fn legacySellerReferrer(&self) -> Address {
        legacy_seller_referrer(self.akitaDAO.value())
    }

    fn assertListingPayment(
        &self,
        payment: PaymentTransaction,
        cost: ListingCostInfo,
        isAlgoPayment: bool,
        isPrizeBox: bool,
        legacyPayment: bool,
    ) -> u64 {
        assert_listing_payment(
            payment,
            cost,
            isAlgoPayment,
            isPrizeBox,
            legacyPayment,
        )
    }

    fn legacyListingFloat(&self, cost: ListingCostInfo, isPrizeBox: bool) -> u64 {
        legacy_listing_float(cost, isPrizeBox)
    }

    fn assertBuyerAsaPayment(&self, assetXfer: AssetTransferTransaction, appId: u64) {
        assert_safe_asset_transfer(assetXfer, tx::sender());
        if assetXfer.asset_receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIxfr");
        }
        if assetXfer.asset_amount() == 0 {
            avm_sdk::logged_err!("errIxfr");
        }
        let paymentAsset = intrinsics::app_global_get_ex_u64(
            appId,
            Bytes::from_slice(LISTING_KEY_PAYMENT_ASSET),
        )
        .0;
        if assetXfer.xfer_asset().id() != paymentAsset {
            avm_sdk::logged_err!("errIxfr");
        }
    }

    fn assertBuyerPayment(&self, payment: PaymentTransaction) {
        assert_safe_payment(payment, tx::sender());
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpay");
        }
    }

    fn settleAlgo(
        &self,
        payment: PaymentTransaction,
        appId: u64,
        marketplace: Address,
        balanceBefore: u64,
        minBefore: u64,
    ) {
        let legacy = self.isLegacyListing(appId);
        let funder = app_funder(appId);
        let float = self.listingFloat(appId);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(AppId(appId).address());
        itxn::field_amount(payment.amount());
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(appId));
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_slice(SEL_LISTING_PURCHASE));
        itxn::field_application_args(tx::sender().as_bytes());
        itxn::field_application_args(marketplace.as_bytes());
        itxn::field_fee(0);
        itxn::submit();
        self.refundListingFunder(
            legacy,
            funder.account,
            funder.amount,
            float,
            balanceBefore,
            minBefore,
            payment.amount(),
        );
    }

    fn settleAsa(
        &self,
        assetXfer: AssetTransferTransaction,
        appId: u64,
        marketplace: Address,
        balanceBefore: u64,
        minBefore: u64,
    ) {
        if self.isLegacyListing(appId) {
            avm_sdk::logged_err!("errLgcy");
        }
        let funder = app_funder(appId);
        let float = self.listingFloat(appId);
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(assetXfer.xfer_asset());
        itxn::field_asset_receiver(AppId(appId).address());
        itxn::field_asset_amount(assetXfer.asset_amount());
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(appId));
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_slice(SEL_LISTING_PURCHASE_ASA));
        itxn::field_application_args(tx::sender().as_bytes());
        itxn::field_application_args(marketplace.as_bytes());
        itxn::field_fee(0);
        itxn::submit();
        self.refundListingFunder(
            false,
            funder.account,
            funder.amount,
            float,
            balanceBefore,
            minBefore,
            0,
        );
    }

    fn createListingChild(
        &self,
        prize: u64,
        isPrizeBox: bool,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        seller: Address,
        funder: FunderInfo,
        reservedFor: Address,
        creatorRoyalty: u64,
        gateID: u64,
        marketplace: Address,
        prizeAmount: u64,
        sellerReferrer: Address,
        float: u64,
    ) -> u64 {
        let key_bc = self.key_bc();
        let clear_program = Bytes::from_slice(LISTING_CLEAR_PROGRAM);
        let size = boxed_program_size(key_bc);
        let extra = program_extra_pages(size, clear_program.len() as u64, 1);
        let childVersion = self.childContractVersion.value();
        let dao = self.akitaDAO.value();
        let escrow = self.akitaDAOEscrow.value();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_global_num_uint(13);
        itxn::field_global_num_byte_slice(7);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_extra_program_pages(extra);
        itxn::field_clear_state_program_pages(clear_program);
        itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 0));
        itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 1));
        itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 2));
        itxn::field_approval_program_pages(boxed_program_chunk(key_bc, 3));
        itxn::field_application_args(Bytes::from_slice(SEL_LISTING_CREATE));
        itxn::field_application_args(prize.arc4_encode());
        itxn::field_application_args(isPrizeBox.arc4_encode());
        itxn::field_application_args(price.arc4_encode());
        itxn::field_application_args(paymentAsset.arc4_encode());
        itxn::field_application_args(expiration.arc4_encode());
        itxn::field_application_args(seller.as_bytes());
        itxn::field_application_args(funder.arc4_encode());
        itxn::field_application_args(reservedFor.as_bytes());
        itxn::field_application_args(creatorRoyalty.arc4_encode());
        itxn::field_application_args(gateID.arc4_encode());
        itxn::field_application_args(marketplace.as_bytes());
        itxn::field_application_args(childVersion.arc4_encode());
        itxn::field_application_args(dao.arc4_encode());
        itxn::field_application_args(escrow.arc4_encode());
        itxn::field_application_args(prizeAmount.arc4_encode());
        itxn::field_application_args(sellerReferrer.as_bytes());
        itxn::field_application_args(float.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id().0
    }

    fn optinChild(&self, listingAppId: u64, asset: u64) {
        let listingAddr = AppId(listingAppId).address();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(listingAddr);
        itxn::field_amount(global::asset_opt_in_min_balance());
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(listingAppId));
        itxn::field_application_args(Bytes::from_slice(SEL_LISTING_OPTIN));
        itxn::field_application_args(asset.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    fn listImpl(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTransaction,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
        name: String,
        proof: Array<FixedBytes<32>>,
        sellerReferrer: Address,
        legacyPayment: bool,
        maxCreatorRoyalty: u64,
    ) -> u64 {
        if price < LISTING_MINIMUM_PRICE {
            avm_sdk::logged_err!("errPrlo");
        }
        if !self.boxedContract.exists() {
            avm_sdk::logged_err!("errCnst");
        }
        assert_safe_asset_transfer(assetXfer, tx::sender());
        if assetXfer.asset_receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpay");
        }
        if assetXfer.asset_amount() == 0 {
            avm_sdk::logged_err!("errIpay");
        }
        if paymentAsset == assetXfer.xfer_asset().id() {
            avm_sdk::logged_err!("errPbdl");
        }
        let isAlgoPayment = paymentAsset == 0;
        let cost = self.listingCost(assetXfer.xfer_asset().id(), paymentAsset, false);
        let float = self.assertListingPayment(payment, cost, isAlgoPayment, false, legacyPayment);
        let creatorRoyalty = royalties(
            self.akitaDAO.value(),
            assetXfer.xfer_asset().id(),
            name,
            proof,
        );
        if creatorRoyalty > maxCreatorRoyalty {
            avm_sdk::logged_err!("errRamx");
        }
        let funder = FunderInfo {
            account: payment.sender(),
            amount: payment.amount() - cost.escrow_opt_in,
        };
        let listingAppId = self.createListingChild(
            assetXfer.xfer_asset().id(),
            false,
            price,
            paymentAsset,
            expiration,
            tx::sender(),
            funder,
            reservedFor,
            creatorRoyalty,
            gateID,
            marketplace,
            assetXfer.asset_amount(),
            sellerReferrer,
            float,
        );
        let listingAddr = AppId(listingAppId).address();
        AbiPayment::new(listingAddr, global::min_balance() + cost.disbursement).submit();
        self.optinChild(listingAppId, assetXfer.xfer_asset().id());
        AbiAssetTransfer::new(assetXfer.xfer_asset(), listingAddr, assetXfer.asset_amount()).submit();
        if !isAlgoPayment {
            self.optinChild(listingAppId, paymentAsset);
            let escrow = self.akitaDAOEscrow.value();
            let escrowAddr = AppId(escrow.app).address();
            if !is_opted_in(escrowAddr, paymentAsset) {
                opt_akita_escrow_in_and_send(
                    self.akitaDAO.value(),
                    escrow,
                    paymentAsset,
                    0,
                );
            }
        }
        listingAppId
    }

    fn listPrizeBoxImpl(
        &self,
        prizeBoxTransferTxn: ApplicationCallTransaction,
        payment: PaymentTransaction,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
        sellerReferrer: Address,
        legacyPayment: bool,
    ) -> u64 {
        if price < LISTING_MINIMUM_PRICE {
            avm_sdk::logged_err!("errPrlo");
        }
        if !self.boxedContract.exists() {
            avm_sdk::logged_err!("errCnst");
        }
        if !(prizeBoxTransferTxn.app_args(0) == Bytes::from_slice(SEL_PRIZE_BOX_TRANSFER)
            && prizeBoxTransferTxn.on_completion() == 0)
        {
            avm_sdk::logged_err!("errBmpt");
        }
        if prizeBoxTransferTxn.sender() != tx::sender() {
            avm_sdk::logged_err!("errNpbo");
        }
        let prizeBoxId = prizeBoxTransferTxn.app_id().0;
        if get_prize_box_owner(self.akitaDAO.value(), prizeBoxId)
            != global::current_application_address()
        {
            avm_sdk::logged_err!("errNpbo");
        }
        let isAlgoPayment = paymentAsset == 0;
        let cost = self.listingCost(0, paymentAsset, true);
        let float = self.assertListingPayment(payment, cost, isAlgoPayment, true, legacyPayment);
        let funder = FunderInfo {
            account: payment.sender(),
            amount: payment.amount() - cost.escrow_opt_in,
        };
        let listingAppId = self.createListingChild(
            prizeBoxId,
            true,
            price,
            paymentAsset,
            expiration,
            tx::sender(),
            funder,
            reservedFor,
            0,
            gateID,
            marketplace,
            0,
            sellerReferrer,
            float,
        );
        let listingAddr = AppId(listingAppId).address();
        AbiPayment::new(listingAddr, global::min_balance() + cost.disbursement).submit();
        AbiCall::new(prizeBoxTransferTxn.app_id(), SEL_PRIZE_BOX_TRANSFER).args((listingAddr,)).submit();
        if !isAlgoPayment {
            self.optinChild(listingAppId, paymentAsset);
            let escrow = self.akitaDAOEscrow.value();
            let escrowAddr = AppId(escrow.app).address();
            if !is_opted_in(escrowAddr, paymentAsset) {
                opt_akita_escrow_in_and_send(
                    self.akitaDAO.value(),
                    escrow,
                    paymentAsset,
                    0,
                );
            }
        }
        listingAppId
    }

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

    #[avm_sdk::method(name = "optInPrize")]
    pub fn optInPrize(&self, payment: PaymentTransaction, asset: u64) {
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpay");
        }
        if payment.amount() != global::asset_opt_in_min_balance() {
            avm_sdk::logged_err!("errIpay");
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "list")]
    pub fn list(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTransaction,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
        name: String,
        proof: Array<FixedBytes<32>>,
        wallet: u64,
        maxCreatorRoyalty: u64,
    ) -> u64 {
        let p = principal_of(self.akitaDAO.value(), wallet);
        self.listImpl(
            payment,
            assetXfer,
            price,
            paymentAsset,
            expiration,
            reservedFor,
            gateID,
            marketplace,
            name,
            proof,
            p.referrer,
            false,
            maxCreatorRoyalty,
        )
    }

    #[avm_sdk::method(name = "list")]
    pub fn legacyList(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTransaction,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
        name: String,
        proof: Array<FixedBytes<32>>,
    ) -> u64 {
        let referrer = self.legacySellerReferrer();
        self.listImpl(
            payment,
            assetXfer,
            price,
            paymentAsset,
            expiration,
            reservedFor,
            gateID,
            marketplace,
            name,
            proof,
            referrer,
            true,
            CREATOR_ROYALTY_MAX_SINGLE,
        )
    }

    #[avm_sdk::method(name = "listPrizeBox")]
    pub fn listPrizeBox(
        &self,
        prizeBoxTransferTxn: ApplicationCallTransaction,
        payment: PaymentTransaction,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
        wallet: u64,
    ) -> u64 {
        let p = principal_of(self.akitaDAO.value(), wallet);
        self.listPrizeBoxImpl(
            prizeBoxTransferTxn,
            payment,
            price,
            paymentAsset,
            expiration,
            reservedFor,
            gateID,
            marketplace,
            p.referrer,
            false,
        )
    }

    #[avm_sdk::method(name = "listPrizeBox")]
    pub fn legacyListPrizeBox(
        &self,
        prizeBoxTransferTxn: ApplicationCallTransaction,
        payment: PaymentTransaction,
        price: u64,
        paymentAsset: u64,
        expiration: u64,
        reservedFor: Address,
        gateID: u64,
        marketplace: Address,
    ) -> u64 {
        let referrer = self.legacySellerReferrer();
        self.listPrizeBoxImpl(
            prizeBoxTransferTxn,
            payment,
            price,
            paymentAsset,
            expiration,
            reservedFor,
            gateID,
            marketplace,
            referrer,
            true,
        )
    }

    #[avm_sdk::method(name = "gatedPurchase")]
    pub fn gatedPurchase(
        &self,
        payment: PaymentTransaction,
        gateTxn: ApplicationCallTransaction,
        appId: u64,
        marketplace: Address,
        wallet: u64,
    ) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        self.assertGatePassed(gateTxn, appId, wallet);
        self.assertBuyerPayment(payment);
        self.settleAlgo(payment, appId, marketplace, balanceBefore, minBefore);
    }

    #[avm_sdk::method(name = "gatedPurchase")]
    pub fn legacyGatedPurchase(
        &self,
        payment: PaymentTransaction,
        gateTxn: ApplicationCallTransaction,
        appId: u64,
        marketplace: Address,
    ) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        self.assertLegacyGatePassed(gateTxn, appId);
        self.assertBuyerPayment(payment);
        self.settleAlgo(payment, appId, marketplace, balanceBefore, minBefore);
    }

    #[avm_sdk::method(name = "purchase")]
    pub fn purchase(&self, payment: PaymentTransaction, appId: u64, marketplace: Address) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        self.assertUngated(appId);
        self.assertBuyerPayment(payment);
        self.settleAlgo(payment, appId, marketplace, balanceBefore, minBefore);
    }

    #[avm_sdk::method(name = "gatedPurchaseAsa")]
    pub fn gatedPurchaseAsa(
        &self,
        assetXfer: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        appId: u64,
        marketplace: Address,
        wallet: u64,
    ) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        self.assertGatePassed(gateTxn, appId, wallet);
        self.assertBuyerAsaPayment(assetXfer, appId);
        self.settleAsa(assetXfer, appId, marketplace, balanceBefore, minBefore);
    }

    #[avm_sdk::method(name = "gatedPurchaseAsa")]
    pub fn legacyGatedPurchaseAsa(
        &self,
        assetXfer: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        appId: u64,
        marketplace: Address,
    ) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        self.assertLegacyGatePassed(gateTxn, appId);
        self.assertBuyerAsaPayment(assetXfer, appId);
        self.settleAsa(assetXfer, appId, marketplace, balanceBefore, minBefore);
    }

    #[avm_sdk::method(name = "purchaseAsa")]
    pub fn purchaseAsa(
        &self,
        assetXfer: AssetTransferTransaction,
        appId: u64,
        marketplace: Address,
    ) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        self.assertUngated(appId);
        self.assertBuyerAsaPayment(assetXfer, appId);
        self.settleAsa(assetXfer, appId, marketplace, balanceBefore, minBefore);
    }

    #[avm_sdk::method(name = "delist")]
    pub fn delist(&self, appId: u64) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();
        self.assertIsListing(appId);
        let legacy = self.isLegacyListing(appId);
        let funder = app_funder(appId);
        let float = self.listingFloat(appId);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(appId));
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_args(Bytes::from_slice(SEL_LISTING_DELIST));
        itxn::field_application_args(tx::sender().as_bytes());
        itxn::field_fee(0);
        itxn::submit();
        self.refundListingFunder(
            legacy,
            funder.account,
            funder.amount,
            float,
            balanceBefore,
            minBefore,
            0,
        );
    }

    #[avm_sdk::method(name = "listCost", readonly)]
    pub fn listCost(&self, prize: u64, paymentAsset: u64, isPrizeBox: bool) -> u64 {
        self.listingCost(prize, paymentAsset, isPrizeBox).total
    }

    #[avm_sdk::method(name = "initBoxedContract")]
    pub fn initBoxedContract(&self, version: String, size: u64) {
        let daoWalletId = get_dao_wallet_id(self.akitaDAO.value());
        let authorized = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(daoWalletId).address()
        };
        if !authorized {
            avm_sdk::logged_err!("errNdao");
        }
        self.childContractVersion.set(version);
        if !self.boxedContract.exists() {
            self.boxedContract.create(size);
        } else {
            self.boxedContract.resize(size);
        }
    }

    #[avm_sdk::method(name = "loadBoxedContract")]
    pub fn loadBoxedContract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls = offset / 2032;
        let idx = tx::group_index() - expectedPreviousCalls - 1;
        let txn = Transaction::from_group_index(idx);
        if !(txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id() == AppId(global::current_application_id().0)
            && txn.num_app_args() == 3
            && txn.on_completion() == 0
            && txn.app_args(0) == Bytes::from_slice(SEL_FACTORY_INIT_BOXED)
            && txn.sender() == tx::sender())
        {
            avm_sdk::logged_err!("errIcor");
        }
        if !self.boxedContract.exists() {
            avm_sdk::logged_err!("errCnst");
        }
        self.boxedContract.replace(offset, data);
    }

    #[avm_sdk::method(name = "deleteBoxedContract")]
    pub fn deleteBoxedContract(&self) {
        if tx::sender() != dao_wallet_address(self.akitaDAO.value()) {
            avm_sdk::logged_err!("errNdao");
        }
        self.boxedContract.delete();
    }

    #[avm_sdk::method(name = "optIn")]
    pub fn optIn(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akitaDAOEscrow.value();
        let count = split_opt_in_count(
            self.akitaDAO.value(),
            AppId(escrow.app).address(),
            asset,
        );
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpmr");
        }
        if payment.amount() != global::asset_opt_in_min_balance() * (1 + count) {
            avm_sdk::logged_err!("errIpma");
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
        if count > 0 && escrow.name.len() != 0 {
            opt_akita_escrow_in_and_send(self.akitaDAO.value(), escrow, asset, 0);
        }
    }

    #[avm_sdk::method(name = "optInCost", readonly)]
    pub fn optInCost(&self, asset: u64) -> u64 {
        let count = split_opt_in_count(
            self.akitaDAO.value(),
            AppId(self.akitaDAOEscrow.value().app).address(),
            asset,
        );
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[avm_sdk::method(name = "updateAkitaDAOEscrow")]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        if tx::sender() != dao_wallet_address(self.akitaDAO.value()) {
            avm_sdk::logged_err!("errNdao");
        }
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.value();
        if tx::sender() != dao_wallet_address(dao) {
            avm_sdk::logged_err!("errNdao");
        }
        let updatePlugin = get_plugin_app_list(dao).update;
        if global::caller_application_id().0 != updatePlugin {
            avm_sdk::logged_err!("errIupg");
        }
        self.version.set(newVersion);
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        if tx::sender() != dao_wallet_address(self.akitaDAO.value()) {
            avm_sdk::logged_err!("errNdao");
        }
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn opUp(&self) {}
}
