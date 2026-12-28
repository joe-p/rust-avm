#![no_std]

use avm_sdk::{Address, AssetId, BoxMap, Bytes, TxnType, global, gtxn, itxn, log, ops, tx};
use avm_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ListingKey {
    pub owner: Address,
    pub asset: u64,
    pub nonce: u64,
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ListingValue {
    pub deposited: u64,
    pub unitary_price: u64,
    pub bidder: Address,
    pub bid: u64,
    pub bid_unitary_price: u64,
}

#[avm_sdk::contract]
pub struct DigitalMarketplaceWithImmStruct {
    #[state(key_prefix = "listings")]
    listings: BoxMap<ListingKey, ListingValue>,
}

#[avm_sdk::contract]
impl DigitalMarketplaceWithImmStruct {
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

        let key = ListingKey {
            owner: tx::sender(),
            asset: xfer.xfer_asset().0,
            nonce,
        };
        avm_sdk::assert(!self.listings.contains(key));

        avm_sdk::assert(xfer.sender() == tx::sender());
        avm_sdk::assert(xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(xfer.asset_amount() > 0);

        self.listings.set(
            key,
            ListingValue {
                deposited: xfer.asset_amount(),
                unitary_price,
                bidder: Address::zero(),
                bid: 0,
                bid_unitary_price: 0,
            },
        );
    }

    #[avm_sdk::method]
    pub fn deposit(&mut self, xfer: gtxn::AssetTransferTransaction, nonce: u64) {
        let key = ListingKey {
            owner: tx::sender(),
            asset: xfer.xfer_asset().0,
            nonce,
        };
        avm_sdk::assert(xfer.sender() == tx::sender());
        avm_sdk::assert(xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(xfer.asset_amount() > 0);

        let existing = self.listings.get(key);
        self.listings.set(
            key,
            ListingValue {
                deposited: existing.deposited + xfer.asset_amount(),
                unitary_price: existing.unitary_price,
                bidder: existing.bidder,
                bid: existing.bid,
                bid_unitary_price: existing.bid_unitary_price,
            },
        );
    }

    #[avm_sdk::method(name = "setPrice")]
    pub fn set_price(&mut self, asset: AssetId, nonce: u64, unitary_price: u64) {
        let key = ListingKey {
            owner: tx::sender(),
            asset: asset.0,
            nonce,
        };
        let existing = self.listings.get(key);
        self.listings.set(
            key,
            ListingValue {
                deposited: existing.deposited,
                unitary_price,
                bidder: existing.bidder,
                bid: existing.bid,
                bid_unitary_price: existing.bid_unitary_price,
            },
        );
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
        let key = ListingKey {
            owner,
            asset: asset.0,
            nonce,
        };
        let listing = self.listings.get(key);
        let amount_to_be_paid =
            self.quantity_price(quantity, listing.unitary_price, asset.decimals());

        avm_sdk::assert(buy_pay.sender() == tx::sender());
        avm_sdk::assert(buy_pay.receiver() == owner);
        avm_sdk::assert(buy_pay.amount() == amount_to_be_paid);

        self.listings.set(
            key,
            ListingValue {
                deposited: listing.deposited - quantity,
                unitary_price: listing.unitary_price,
                bidder: listing.bidder,
                bid: listing.bid,
                bid_unitary_price: listing.bid_unitary_price,
            },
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
        let key = ListingKey {
            owner: tx::sender(),
            asset: asset.0,
            nonce,
        };
        let listing = self.listings.get(key);
        if listing.bidder != Address::zero() {
            let current_bid_deposit =
                self.quantity_price(listing.bid, listing.bid_unitary_price, asset.decimals());
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(listing.bidder);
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
        itxn::field_asset_amount(listing.deposited);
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
        let key = ListingKey {
            owner,
            asset: asset.0,
            nonce,
        };
        let listing = self.listings.get(key);
        if listing.bidder != Address::zero() {
            avm_sdk::assert(unitary_price > listing.bid_unitary_price);
            let current_bid_amount =
                self.quantity_price(listing.bid, listing.bid_unitary_price, asset.decimals());
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(listing.bidder);
            itxn::field_amount(current_bid_amount);
            itxn::field_fee(0);
            itxn::submit();
        }

        let amount_to_be_bid = self.quantity_price(quantity, unitary_price, asset.decimals());
        avm_sdk::assert(bid_pay.sender() == tx::sender());
        avm_sdk::assert(bid_pay.receiver() == global::current_application_address());
        avm_sdk::assert(bid_pay.amount() == amount_to_be_bid);

        self.listings.set(
            key,
            ListingValue {
                deposited: listing.deposited,
                unitary_price: listing.unitary_price,
                bidder: tx::sender(),
                bid: quantity,
                bid_unitary_price: unitary_price,
            },
        );
    }

    #[avm_sdk::method(name = "acceptBid")]
    pub fn accept_bid(&mut self, asset: AssetId, nonce: u64) {
        let key = ListingKey {
            owner: tx::sender(),
            asset: asset.0,
            nonce,
        };
        let listing = self.listings.get(key);
        avm_sdk::assert(listing.bidder != Address::zero());

        let min_quantity = if listing.deposited < listing.bid {
            listing.deposited
        } else {
            listing.bid
        };

        let best_bid_amount =
            self.quantity_price(min_quantity, listing.bid_unitary_price, asset.decimals());

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(tx::sender());
        itxn::field_amount(best_bid_amount);
        itxn::field_fee(0);
        itxn::submit();

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_receiver(listing.bidder);
        itxn::field_asset_amount(min_quantity);
        itxn::field_fee(0);
        itxn::submit();

        self.listings.set(
            key,
            ListingValue {
                deposited: listing.deposited - min_quantity,
                unitary_price: listing.unitary_price,
                bidder: listing.bidder,
                bid: listing.bid - min_quantity,
                bid_unitary_price: listing.bid_unitary_price,
            },
        );
    }
}
