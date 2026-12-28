#![no_std]

use avm_sdk::{Address, AssetId, BoxMap, Bytes, TxnType, global, gtxn, itxn, log, ops, tx};
use avm_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub type ListingKey = (Address, u64, u64);
pub type ListingValue = (u64, u64, Address, u64, u64);

#[avm_sdk::contract]
pub struct DigitalMarketplaceWithTups {
    #[state(key_prefix = "listings")]
    listings: BoxMap<ListingKey, ListingValue>,
}

#[avm_sdk::contract]
impl DigitalMarketplaceWithTups {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        log(Bytes::from_slice(b"init"));
    }

    fn listings_box_mbr(&self) -> u64 {
        2_500 + (8 + 32 + 8 + 8 + 8 + 8 + 32 + 8 + 8) * 400
    }

    fn quantity_price(&self, quantity: u64, price: u64, asset_decimals: u64) -> u64 {
        let (amount_hi, amount_lo) = ops::mulw(price, quantity);
        let (scale_hi, scale_lo) = ops::expw(10, asset_decimals);
        let (q_hi, amount_to_be_paid, _r_hi, _r_lo) =
            ops::divmodw(amount_hi, amount_lo, scale_hi, scale_lo);
        avm_sdk::assert(q_hi == 0);
        amount_to_be_paid
    }

    #[avm_sdk::method(readonly = true, name = "getListingsMbr")]
    pub fn get_listings_mbr(&self) -> u64 {
        self.listings_box_mbr()
    }

    #[avm_sdk::method(name = "allowAsset")]
    pub fn allow_asset(&self, mbr_pay: gtxn::PaymentTransaction, asset: AssetId) {
        avm_sdk::assert(!global::current_application_address().is_opted_in_asset(asset));
        avm_sdk::assert(mbr_pay.receiver() == global::current_application_address());
        avm_sdk::assert(mbr_pay.amount() == global::asset_opt_in_min_balance());

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "firstDeposit")]
    pub fn first_deposit(
        &mut self,
        mbr_pay: gtxn::PaymentTransaction,
        xfer: gtxn::AssetTransferTransaction,
        unitary_price: u64,
        nonce: u64,
    ) {
        avm_sdk::assert(mbr_pay.sender() == tx::sender());
        avm_sdk::assert(mbr_pay.receiver() == global::current_application_address());
        avm_sdk::assert(mbr_pay.amount() == self.listings_box_mbr());

        let key = (tx::sender(), xfer.xfer_asset().0, nonce);
        avm_sdk::assert(!self.listings.contains(key));

        avm_sdk::assert(xfer.sender() == tx::sender());
        avm_sdk::assert(xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(xfer.asset_amount() > 0);

        self.listings
            .set(key, (xfer.asset_amount(), unitary_price, Address::zero(), 0, 0));
    }

    #[avm_sdk::method]
    pub fn deposit(&mut self, xfer: gtxn::AssetTransferTransaction, nonce: u64) {
        let key = (tx::sender(), xfer.xfer_asset().0, nonce);
        avm_sdk::assert(xfer.sender() == tx::sender());
        avm_sdk::assert(xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(xfer.asset_amount() > 0);

        let existing = self.listings.get(key);
        self.listings.set(
            key,
            (
                existing.0 + xfer.asset_amount(),
                existing.1,
                existing.2,
                existing.3,
                existing.4,
            ),
        );
    }

    #[avm_sdk::method(name = "setPrice")]
    pub fn set_price(&mut self, asset: AssetId, nonce: u64, unitary_price: u64) {
        let key = (tx::sender(), asset.0, nonce);
        let existing = self.listings.get(key);
        self.listings
            .set(key, (existing.0, unitary_price, existing.2, existing.3, existing.4));
    }

    #[avm_sdk::method]
    pub fn buy(
        &mut self,
        owner: Address,
        asset: AssetId,
        nonce: u64,
        buy_pay: gtxn::PaymentTransaction,
        quantity: u64,
    ) {
        let key = (owner, asset.0, nonce);
        let listing = self.listings.get(key);
        let amount_to_be_paid = self.quantity_price(quantity, listing.1, asset.decimals());

        avm_sdk::assert(buy_pay.sender() == tx::sender());
        avm_sdk::assert(buy_pay.receiver() == owner);
        avm_sdk::assert(buy_pay.amount() == amount_to_be_paid);

        self.listings.set(
            key,
            (
                listing.0 - quantity,
                listing.1,
                listing.2,
                listing.3,
                listing.4,
            ),
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(tx::sender());
        itxn::field_asset_amount(quantity);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method]
    pub fn withdraw(&mut self, asset: AssetId, nonce: u64) {
        let key = (tx::sender(), asset.0, nonce);
        let listing = self.listings.get(key);
        if listing.2 != Address::zero() {
            let current_bid_deposit = self.quantity_price(listing.3, listing.4, asset.decimals());
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(listing.2);
            itxn::field_amount(current_bid_deposit);
            itxn::field_fee(0);
            itxn::submit();
        }

        let _ = self.listings.delete(key);

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(tx::sender());
        itxn::field_amount(self.listings_box_mbr());
        itxn::field_fee(0);
        itxn::submit();

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(tx::sender());
        itxn::field_asset_amount(listing.0);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method]
    pub fn bid(
        &mut self,
        owner: Address,
        asset: AssetId,
        nonce: u64,
        bid_pay: gtxn::PaymentTransaction,
        quantity: u64,
        unitary_price: u64,
    ) {
        let key = (owner, asset.0, nonce);
        let listing = self.listings.get(key);
        if listing.2 != Address::zero() {
            avm_sdk::assert(unitary_price > listing.4);
            let current_bid_amount = self.quantity_price(listing.3, listing.4, asset.decimals());
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(listing.2);
            itxn::field_amount(current_bid_amount);
            itxn::field_fee(0);
            itxn::submit();
        }

        let amount_to_be_bid = self.quantity_price(quantity, unitary_price, asset.decimals());
        avm_sdk::assert(bid_pay.sender() == tx::sender());
        avm_sdk::assert(bid_pay.receiver() == global::current_application_address());
        avm_sdk::assert(bid_pay.amount() == amount_to_be_bid);

        self.listings
            .set(key, (listing.0, listing.1, tx::sender(), quantity, unitary_price));
    }

    #[avm_sdk::method(name = "acceptBid")]
    pub fn accept_bid(&mut self, asset: AssetId, nonce: u64) {
        let key = (tx::sender(), asset.0, nonce);
        let listing = self.listings.get(key);
        avm_sdk::assert(listing.2 != Address::zero());

        let min_quantity = if listing.0 < listing.3 {
            listing.0
        } else {
            listing.3
        };

        let best_bid_amount = self.quantity_price(min_quantity, listing.4, asset.decimals());

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(tx::sender());
        itxn::field_amount(best_bid_amount);
        itxn::field_fee(0);
        itxn::submit();

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(listing.2);
        itxn::field_asset_amount(min_quantity);
        itxn::field_fee(0);
        itxn::submit();

        self.listings.set(
            key,
            (
                listing.0 - min_quantity,
                listing.1,
                listing.2,
                listing.3 - min_quantity,
                listing.4,
            ),
        );
    }
}
