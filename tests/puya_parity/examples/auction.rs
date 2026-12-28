#![no_std]

use avm_sdk::{
    Address, AssetId, GlobalState, LocalState, TxnType, global, gtxn, itxn, tx,
};
use avm_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract]
pub struct Auction {
    auction_end: GlobalState<u64>,
    previous_bid: GlobalState<u64>,
    asa_amount: GlobalState<u64>,
    asa: GlobalState<AssetId>,
    previous_bidder: GlobalState<Address>,
    #[state(key = "claim")]
    claimable_amount: LocalState<u64>,
}

#[avm_sdk::contract]
impl Auction {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.auction_end.set(0);
        self.previous_bid.set(0);
        self.asa_amount.set(0);
        self.asa.set(AssetId(0));
        self.previous_bidder.set(Address::zero());
    }

    #[avm_sdk::method]
    pub fn opt_into_asset(&mut self, asset: AssetId) {
        avm_sdk::assert(tx::sender() == global::creator_address());
        avm_sdk::assert(self.asa.value().0 == 0);
        self.asa.set(asset);

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_xfer_asset(asset);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method]
    pub fn start_auction(
        &mut self,
        starting_price: u64,
        length: u64,
        axfer: gtxn::AssetTransferTransaction,
    ) {
        avm_sdk::assert(tx::sender() == global::creator_address());
        avm_sdk::assert(self.auction_end.value() == 0);
        avm_sdk::assert(axfer.asset_receiver() == global::current_application_address());

        self.asa_amount.set(axfer.asset_amount());
        self.auction_end.set(global::latest_timestamp() + length);
        self.previous_bid.set(starting_price);
    }

    #[avm_sdk::method]
    pub fn opt_in(&self) {}

    #[avm_sdk::method]
    pub fn bid(&mut self, pay: gtxn::PaymentTransaction) {
        avm_sdk::assert(global::latest_timestamp() < self.auction_end.value());
        avm_sdk::assert(pay.sender() == tx::sender());
        avm_sdk::assert(pay.amount() > self.previous_bid.value());

        self.previous_bid.set(pay.amount());
        self.previous_bidder.set(pay.sender());
        self.claimable_amount.set(tx::sender(), pay.amount());
    }

    #[avm_sdk::method]
    pub fn claim_bids(&mut self) {
        let original_amount = self.claimable_amount.value(tx::sender());
        let mut amount = original_amount;

        if tx::sender() == self.previous_bidder.value() {
            amount -= self.previous_bid.value();
        }

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_amount(amount);
        itxn::field_receiver(tx::sender());
        itxn::field_fee(0);
        itxn::submit();

        self.claimable_amount.set(tx::sender(), original_amount - amount);
    }

    #[avm_sdk::method]
    pub fn claim_asset(&self, asset: AssetId) {
        avm_sdk::assert(global::latest_timestamp() > self.auction_end.value());

        let winner = self.previous_bidder.value();
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_xfer_asset(asset);
        itxn::field_asset_close_to(winner);
        itxn::field_asset_receiver(winner);
        itxn::field_asset_amount(self.asa_amount.value());
        itxn::field_fee(0);
        itxn::submit();
    }
}
