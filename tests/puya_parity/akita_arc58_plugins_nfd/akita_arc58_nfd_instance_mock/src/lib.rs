//! Port of Akita `Arc58NfdInstanceMock`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/nfd/auto-renew-mock.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::gtxn::PaymentTxn;
use avm_sdk::{Address, Bytes, GlobalState, String, assert, global, tx};

#[path = "../../common.rs"]
mod common;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Arc58NfdInstanceMock",
    state_totals(global_bytes = 5, global_uints = 7, local_bytes = 0, local_uints = 0)
)]
pub struct Arc58NfdInstanceMock {
    #[state(key = "i.name")]
    name: GlobalState<String>,
    #[state(key = "i.owner.a")]
    owner: GlobalState<Address>,
    #[state(key = "i.expirationTime")]
    expiration: GlobalState<Bytes>,
    #[state(key = "test_price")]
    price: GlobalState<u64>,
    #[state(key = "i.parentAppID")]
    parentAppId: GlobalState<Bytes>,
    #[state(key = "renew_count")]
    renewCount: GlobalState<u64>,
    #[state(key = "last_payment")]
    lastPayment: GlobalState<u64>,
    #[state(key = "ownership_calls")]
    ownershipCalls: GlobalState<u64>,
    #[state(key = "fail_price")]
    failPrice: GlobalState<bool>,
    #[state(key = "fail_renew")]
    failRenew: GlobalState<bool>,
    #[state(key = "i.sellamt")]
    saleAmount: GlobalState<Bytes>,
    #[state(key = "purchase_count")]
    purchaseCount: GlobalState<u64>,
}

#[avm_sdk::contract(name = "Arc58NfdInstanceMock")]
impl Arc58NfdInstanceMock {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, name: String, owner: Address, expiration: u64, price: u64) {
        self.name.set(name);
        self.owner.set(owner);
        self.expiration.set(Bytes::from_u64(expiration));
        self.price.set(price);
        self.renewCount.set(0);
        self.lastPayment.set(0);
        self.ownershipCalls.set(0);
        self.failPrice.set(false);
        self.failRenew.set(false);
        self.purchaseCount.set(0);
    }

    #[avm_sdk::method]
    pub fn configure(&self, name: String, owner: Address, expiration: u64, price: u64) {
        self.name.set(name);
        self.owner.set(owner);
        self.expiration.set(Bytes::from_u64(expiration));
        self.price.set(price);
        self.renewCount.set(0);
        self.lastPayment.set(0);
        self.ownershipCalls.set(0);
        self.failPrice.set(false);
        self.failRenew.set(false);
    }

    #[avm_sdk::method(name = "setName")]
    pub fn set_name(&self, name: String) {
        self.name.set(name);
    }

    #[avm_sdk::method(name = "setOwner")]
    pub fn set_owner(&self, owner: Address) {
        self.owner.set(owner);
    }

    #[avm_sdk::method(name = "setExpiration")]
    pub fn set_expiration(&self, expiration: u64) {
        self.expiration.set(Bytes::from_u64(expiration));
    }

    #[avm_sdk::method(name = "setParent")]
    pub fn set_parent(&self, parentAppId: u64) {
        self.parentAppId.set(Bytes::from_u64(parentAppId));
    }

    #[avm_sdk::method(name = "setPrice")]
    pub fn set_price(&self, price: u64) {
        self.price.set(price);
    }

    #[avm_sdk::method(name = "setSaleAmount")]
    pub fn set_sale_amount(&self, amount: u64) {
        self.saleAmount.set(Bytes::from_u64(amount));
    }

    #[avm_sdk::method(name = "setFailure")]
    pub fn set_failure(&self, failPrice: bool, failRenew: bool) {
        self.failPrice.set(failPrice);
        self.failRenew.set(failRenew);
    }

    #[avm_sdk::method(name = "getRenewPrice")]
    pub fn get_renew_price(&self) -> u64 {
        assert(!self.failPrice.get());
        self.price.get()
    }

    #[avm_sdk::method]
    pub fn renew(&self, payment: PaymentTxn) {
        assert(!self.failRenew.get());
        assert(payment.sender() == tx::sender());
        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == self.price.get());
        self.lastPayment.set(payment.amount());
        self.renewCount.set(self.renewCount.get() + 1);
    }

    #[avm_sdk::method(name = "offerForSale")]
    pub fn offer_for_sale(&self, _sellAmount: u64, _reservedFor: Address) {
        self.ownershipCalls.set(self.ownershipCalls.get() + 1);
    }

    #[avm_sdk::method]
    pub fn purchase(&self, payment: PaymentTxn) {
        assert(payment.sender() == tx::sender());
        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == self.saleAmount.get().as_u64());
        self.owner.set(payment.sender());
        self.purchaseCount.set(self.purchaseCount.get() + 1);
    }
}
