#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use avm_sdk::gtxn::{AssetTransferTransaction, PaymentTransaction};
use avm_sdk::{
    Address, AppId, Array, AssetId, Bytes, GlobalState, String, TxnType, global, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(name = "Listing", avm_version = "11")]
pub struct Listing {
    #[state(key = "prize")]
    prize: GlobalState<u64>,
    #[state(key = "is_prize_box")]
    isPrizeBox: GlobalState<bool>,
    #[state(key = "price")]
    price: GlobalState<u64>,
    #[state(key = "payment_asset")]
    paymentAsset: GlobalState<AssetId>,
    #[state(key = "expiration")]
    expiration: GlobalState<u64>,
    #[state(key = "seller")]
    seller: GlobalState<Address>,
    #[state(key = "reserved_for")]
    reservedFor: GlobalState<Address>,
    #[state(key = "creator_royalty")]
    creatorRoyalty: GlobalState<u64>,
    #[state(key = "gate_id")]
    gateID: GlobalState<u64>,
    #[state(key = "marketplace")]
    marketplace: GlobalState<Address>,
    #[state(key = "marketplace_royalties")]
    marketplaceRoyalties: GlobalState<u64>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "prize_amount")]
    prizeAmount: GlobalState<u64>,
    #[state(key = "price_round")]
    lastPriceRound: GlobalState<u64>,
    #[state(key = "rev")]
    rev: GlobalState<u64>,
    #[state(key = "seller_referrer")]
    sellerReferrer: GlobalState<Address>,
    #[state(key = "factory_float")]
    factoryFloat: GlobalState<u64>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "funder")]
    funder: GlobalState<FunderInfo>,
}


#[avm_sdk::contract(name = "Listing")]
impl Listing {
    fn getAmounts(&self, amount: u64) -> RoyaltyAmounts {
        let fees = get_nft_fees(self.akitaDAO.value());
        let impact = get_user_impact(self.akitaDAO.value(), self.seller.value());
        let tax = impact_range(
            impact,
            fees.marketplace_sale_percentage_min,
            fees.marketplace_sale_percentage_max,
        );
        self.amountsAt(amount, tax)
    }

    fn assertPriceSettles(&self, price: u64) {
        let max = get_nft_fees(self.akitaDAO.value()).marketplace_sale_percentage_max;
        self.amountsAt(price, max);
    }

    fn amountsAt(&self, amount: u64, akitaTaxRate: u64) -> RoyaltyAmounts {
        let mut creatorAmount = calc_percent(amount, self.creatorRoyalty.value());
        if creatorAmount == 0 && self.creatorRoyalty.value() > 0 && amount > 0 {
            creatorAmount = 1;
        }
        let mut akitaAmount = calc_percent(amount, akitaTaxRate);
        if akitaAmount == 0 && amount > 0 {
            akitaAmount = 1;
        }
        let mut marketplaceAmount = calc_percent(amount, self.marketplaceRoyalties.value());
        if marketplaceAmount == 0 && self.marketplaceRoyalties.value() > 0 && amount > 0 {
            marketplaceAmount = 1;
        }
        let fees = creatorAmount + akitaAmount + (2 * marketplaceAmount);
        if amount < fees {
            avm_sdk::logged_err!("errPrlo");
        }
        let sellerAmount = amount - fees;
        RoyaltyAmounts {
            creator: creatorAmount,
            akita: akitaAmount,
            marketplace: marketplaceAmount,
            seller: sellerAmount,
        }
    }

    fn feeEscrow(&self) -> Address {
        let (config, exists) = avm_sdk::intrinsics::app_global_get_ex_bytes(
            global::caller_application_id().0,
            Bytes::from_slice(b"akita_escrow"),
        );
        let app_id = if exists {
            // EscrowConfig = (string,uint64); the app id is at offset 2 after the string tail pointer.
            config.extract_u64(2)
        } else {
            self.akitaDAOEscrow.value().app
        };
        AppId(app_id).address()
    }

    fn assertPriceSettled(&self) {
        let last = self.lastPriceRound.value();
        if last > 0 {
            if !(global::round() > last + LISTING_PRICE_CHANGE_COOLDOWN_ROUNDS) {
                avm_sdk::logged_err!("errPrcd");
            }
        }
    }

    fn transferPurchaseToBuyer(&self, buyer: Address) {
        if self.isPrizeBox.value() {
            AbiCall::new(AppId(self.prize.value()), SEL_PRIZE_BOX_TRANSFER).args((buyer,)).submit();
            return;
        }
        let prizeAsset = AssetId(self.prize.value());
        let balance = prizeAsset.balance(global::current_application_address());
        if balance < self.prizeAmount.value() {
            avm_sdk::logged_err!("errPchg");
        }
        if is_opted_in(buyer, prizeAsset.id()) {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(prizeAsset);
            itxn::field_asset_close_to(buyer);
            itxn::field_fee(0);
            itxn::submit();
        } else {
            let mut allocations = Array::<(Address, u64)>::new();
            allocations.push((buyer, balance));
            create_instant_disbursement(
                self.akitaDAO.value(),
                prizeAsset.id(),
                0,
                MAX_UINT64,
                allocations,
                balance,
                true,
                global::zero_address(),
            );
        }
    }

    fn completeAlgoPayments(&self, marketplace: Address) {
        let amounts = self.getAmounts(self.price.value());
        let escrow = self.feeEscrow();
        let referral = send_referral_payment_to(
            self.akitaDAO.value(),
            self.sellerReferrer.value(),
            0,
            amounts.akita,
            escrow,
        );
        AbiPayment::new(escrow, referral.leftover).submit();
        let listingMarket = self.marketplace.value();
        let receiver = if can_receive_algo(listingMarket, amounts.marketplace) {
            listingMarket
        } else {
            escrow
        };
        AbiPayment::new(receiver, amounts.marketplace).submit();
        let buyerMarket = if can_receive_algo(marketplace, amounts.marketplace) {
            marketplace
        } else {
            escrow
        };
        AbiPayment::new(buyerMarket, amounts.marketplace).submit();
        if self.isPrizeBox.value() {
            AbiPayment::new(self.seller.value(), amounts.seller).submit();
        } else {
            let assetPrize = AssetId(self.prize.value());
            AbiPayment::new(assetPrize.creator(), amounts.creator).submit();
            let note = assetPrize.name().concat(Bytes::from_str(" Sold"));
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(self.seller.value());
            itxn::field_amount(amounts.seller);
            itxn::field_note(note);
            itxn::field_fee(0);
            itxn::submit();
        }
    }

    fn completeAsaPayments(&self, marketplace: Address) {
        let amounts = self.getAmounts(self.price.value());
        let escrow = self.feeEscrow();
        let payAsset = self.paymentAsset.value();
        let payAssetId = payAsset.id();
        let referral = send_referral_payment_to(
            self.akitaDAO.value(),
            self.sellerReferrer.value(),
            payAssetId,
            amounts.akita,
            escrow,
        );
        AbiAssetTransfer::new(payAsset, escrow, referral.leftover).submit();
        if !self.isPrizeBox.value() {
            let creator = AssetId(self.prize.value()).creator();
            if is_opted_in(creator, payAssetId) {
                AbiAssetTransfer::new(payAsset, creator, amounts.creator).submit();
            } else {
                let mut allocations = Array::<(Address, u64)>::new();
                allocations.push((creator, amounts.creator));
                create_instant_disbursement(
                    self.akitaDAO.value(),
                    payAssetId,
                    0,
                    MAX_UINT64,
                    allocations,
                    amounts.creator,
                    false,
                    global::zero_address(),
                );
            }
        }
        let listingMarket = self.marketplace.value();
        if is_opted_in(listingMarket, payAssetId) {
            AbiAssetTransfer::new(payAsset, listingMarket, amounts.marketplace).submit();
        } else {
            let mut allocations = Array::<(Address, u64)>::new();
            allocations.push((listingMarket, amounts.marketplace));
            create_instant_disbursement(
                self.akitaDAO.value(),
                payAssetId,
                0,
                MAX_UINT64,
                allocations,
                amounts.marketplace,
                false,
                global::zero_address(),
            );
        }
        if is_opted_in(marketplace, payAssetId) {
            AbiAssetTransfer::new(payAsset, marketplace, amounts.marketplace).submit();
        } else {
            let mut allocations = Array::<(Address, u64)>::new();
            allocations.push((marketplace, amounts.marketplace));
            create_instant_disbursement(
                self.akitaDAO.value(),
                payAssetId,
                0,
                MAX_UINT64,
                allocations,
                amounts.marketplace,
                false,
                global::zero_address(),
            );
        }
        let seller = self.seller.value();
        if is_opted_in(seller, payAssetId) {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(payAsset);
            itxn::field_asset_close_to(seller);
            itxn::field_fee(0);
            itxn::submit();
        } else {
            let remaining = payAsset.balance(global::current_application_address());
            let mut allocations = Array::<(Address, u64)>::new();
            allocations.push((seller, remaining));
            create_instant_disbursement(
                self.akitaDAO.value(),
                payAssetId,
                0,
                MAX_UINT64,
                allocations,
                remaining,
                true,
                global::zero_address(),
            );
        }
    }

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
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
        version: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
        prizeAmount: u64,
        sellerReferrer: Address,
        factoryFloat: u64,
    ) {
        if global::caller_application_id().0 == 0 {
            avm_sdk::logged_err!("errMbff");
        }
        self.prize.set(prize);
        self.isPrizeBox.set(isPrizeBox);
        self.price.set(price);
        self.paymentAsset.set(AssetId(paymentAsset));
        if !(expiration == 0 || expiration > global::latest_timestamp()) {
            avm_sdk::logged_err!("errIexp");
        }
        self.expiration.set(expiration);
        self.seller.set(seller);
        self.funder.set(funder);
        self.reservedFor.set(reservedFor);
        self.creatorRoyalty.set(creatorRoyalty);
        self.gateID.set(gateID);
        self.marketplace.set(marketplace);
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);
        self.prizeAmount.set(prizeAmount);
        self.lastPriceRound.set(0);
        self.rev.set(LISTING_REVISION);
        self.sellerReferrer.set(sellerReferrer);
        self.factoryFloat.set(factoryFloat);
        self.marketplaceRoyalties
            .set(get_nft_fees(akitaDAO).marketplace_composable_percentage);
        self.assertPriceSettles(price);
    }

    #[avm_sdk::method(name = "purchase", allow_actions = ["DeleteApplication"])]
    pub fn purchase(&self, payment: PaymentTransaction, buyer: Address, marketplace: Address) {
        if tx::sender() != global::creator_address() {
            avm_sdk::logged_err!("errMbff");
        }
        if self.paymentAsset.value().id() != 0 {
            avm_sdk::logged_err!("errPama");
        }
        if !(self.expiration.value() == 0
            || self.expiration.value() > global::latest_timestamp())
        {
            avm_sdk::logged_err!("errLexp");
        }
        self.assertPriceSettled();
        if self.reservedFor.value() != global::zero_address() {
            if buyer != self.reservedFor.value() {
                avm_sdk::logged_err!("errRfda");
            }
        }
        if payment.sender() != global::creator_address() {
            avm_sdk::logged_err!("errIpay");
        }
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpay");
        }
        if payment.amount() != self.price.value() {
            avm_sdk::logged_err!("errIpay");
        }
        self.transferPurchaseToBuyer(buyer);
        self.completeAlgoPayments(marketplace);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "purchaseAsa", allow_actions = ["DeleteApplication"])]
    pub fn purchaseAsa(
        &self,
        assetXfer: AssetTransferTransaction,
        buyer: Address,
        marketplace: Address,
    ) {
        if tx::sender() != global::creator_address() {
            avm_sdk::logged_err!("errMbff");
        }
        if self.paymentAsset.value().id() == 0 {
            avm_sdk::logged_err!("errPana");
        }
        if !(self.expiration.value() == 0
            || self.expiration.value() > global::latest_timestamp())
        {
            avm_sdk::logged_err!("errLexp");
        }
        self.assertPriceSettled();
        if self.reservedFor.value() != global::zero_address() {
            if buyer != self.reservedFor.value() {
                avm_sdk::logged_err!("errRfda");
            }
        }
        if assetXfer.xfer_asset().id() != self.paymentAsset.value().id() {
            avm_sdk::logged_err!("errIxfr");
        }
        if assetXfer.asset_receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIxfr");
        }
        if assetXfer.asset_amount() != self.price.value() {
            avm_sdk::logged_err!("errIxfr");
        }
        self.transferPurchaseToBuyer(buyer);
        self.completeAsaPayments(marketplace);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "delist", allow_actions = ["DeleteApplication"])]
    pub fn delist(&self, caller: Address) {
        if tx::sender() != global::creator_address() {
            avm_sdk::logged_err!("errMbff");
        }
        if self.seller.value() != caller {
            avm_sdk::logged_err!("errOscd");
        }
        let prizeAsset = AssetId(self.prize.value());
        let payAsset = self.paymentAsset.value();
        if payAsset.id() != 0 {
            let closeTarget = if is_opted_in(self.seller.value(), payAsset.id()) {
                self.seller.value()
            } else {
                payAsset.creator()
            };
            if self.isPrizeBox.value() {
                AbiCall::new(AppId(self.prize.value()), SEL_PRIZE_BOX_TRANSFER).args((self.seller.value(),)).submit();
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_xfer_asset(payAsset);
                itxn::field_asset_close_to(closeTarget);
                itxn::field_fee(0);
                itxn::next();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_close_remainder_to(global::creator_address());
                itxn::field_fee(0);
                itxn::submit();
            } else {
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_xfer_asset(prizeAsset);
                itxn::field_asset_close_to(self.seller.value());
                itxn::field_fee(0);
                itxn::next();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_xfer_asset(payAsset);
                itxn::field_asset_close_to(closeTarget);
                itxn::field_fee(0);
                itxn::next();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_close_remainder_to(global::creator_address());
                itxn::field_fee(0);
                itxn::submit();
            }
        } else if self.isPrizeBox.value() {
            AbiCall::new(AppId(self.prize.value()), SEL_PRIZE_BOX_TRANSFER).args((self.seller.value(),)).submit();
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_close_remainder_to(global::creator_address());
            itxn::field_fee(0);
            itxn::submit();
        } else {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(prizeAsset);
            itxn::field_asset_close_to(self.seller.value());
            itxn::field_fee(0);
            itxn::next();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_close_remainder_to(global::creator_address());
            itxn::field_fee(0);
            itxn::submit();
        }
    }

    #[avm_sdk::method(name = "changePrice")]
    pub fn changePrice(&self, price: u64) {
        if tx::sender() != self.seller.value() {
            avm_sdk::logged_err!("errMbsl");
        }
        if price < LISTING_MINIMUM_PRICE {
            avm_sdk::logged_err!("errPrlo");
        }
        self.assertPriceSettles(price);
        self.price.set(price);
        self.lastPriceRound.set(global::round());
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

    #[avm_sdk::method(name = "optin")]
    pub fn optin(&self, payment: PaymentTransaction, asset: u64) {
        if tx::sender() != global::creator_address() {
            avm_sdk::logged_err!("errForb");
        }
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpmr");
        }
        if payment.amount() != global::asset_opt_in_min_balance() {
            avm_sdk::logged_err!("errIpma");
        }
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
    }
}
