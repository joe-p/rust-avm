//! Port of Akita `Arc58NfdInstanceMock`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/nfd/auto-renew-mock.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::gtxn::PaymentTxn;
use puya_sdk::{Address, Bytes, GlobalState, String, assert, global, tx};

#[path = "../../common.rs"]
mod common;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Arc58NfdInstanceMock",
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
    #[state(key = "i.parentAppID", name = "parentAppId")]
    parent_app_id: GlobalState<Bytes>,
    #[state(name = "renewCount")]
    renew_count: GlobalState<u64>,
    #[state(name = "lastPayment")]
    last_payment: GlobalState<u64>,
    #[state(name = "ownershipCalls")]
    ownership_calls: GlobalState<u64>,
    #[state(name = "failPrice")]
    fail_price: GlobalState<bool>,
    #[state(name = "failRenew")]
    fail_renew: GlobalState<bool>,
    #[state(key = "i.sellamt", name = "saleAmount")]
    sale_amount: GlobalState<Bytes>,
    #[state(name = "purchaseCount")]
    purchase_count: GlobalState<u64>,
}

#[puya_sdk::contract(name = "Arc58NfdInstanceMock")]
impl Arc58NfdInstanceMock {
    #[puya_sdk::method(create = "require")]
    pub fn create(&self, name: String, owner: Address, expiration: u64, price: u64) {
        self.name.set(name);
        self.owner.set(owner);
        self.expiration.set(Bytes::from_u64(expiration));
        self.price.set(price);
        self.renew_count.set(0);
        self.last_payment.set(0);
        self.ownership_calls.set(0);
        self.fail_price.set(false);
        self.fail_renew.set(false);
        self.purchase_count.set(0);
    }

    #[puya_sdk::method]
    pub fn configure(&self, name: String, owner: Address, expiration: u64, price: u64) {
        self.name.set(name);
        self.owner.set(owner);
        self.expiration.set(Bytes::from_u64(expiration));
        self.price.set(price);
        self.renew_count.set(0);
        self.last_payment.set(0);
        self.ownership_calls.set(0);
        self.fail_price.set(false);
        self.fail_renew.set(false);
    }

    #[puya_sdk::method(name = "setName")]
    pub fn set_name(&self, name: String) {
        self.name.set(name);
    }

    #[puya_sdk::method(name = "setOwner")]
    pub fn set_owner(&self, owner: Address) {
        self.owner.set(owner);
    }

    #[puya_sdk::method(name = "setExpiration")]
    pub fn set_expiration(&self, expiration: u64) {
        self.expiration.set(Bytes::from_u64(expiration));
    }

    #[puya_sdk::method(name = "setParent")]
    pub fn set_parent(&self, parentAppId: u64) {
        self.parent_app_id.set(Bytes::from_u64(parentAppId));
    }

    #[puya_sdk::method(name = "setPrice")]
    pub fn set_price(&self, price: u64) {
        self.price.set(price);
    }

    #[puya_sdk::method(name = "setSaleAmount")]
    pub fn set_sale_amount(&self, amount: u64) {
        self.sale_amount.set(Bytes::from_u64(amount));
    }

    #[puya_sdk::method(name = "setFailure")]
    pub fn set_failure(&self, failPrice: bool, failRenew: bool) {
        self.fail_price.set(failPrice);
        self.fail_renew.set(failRenew);
    }

    #[puya_sdk::method(name = "getRenewPrice")]
    pub fn get_renew_price(&self) -> u64 {
        assert(!self.fail_price.get());
        self.price.get()
    }

    #[puya_sdk::method]
    pub fn renew(&self, payment: PaymentTxn) {
        assert(!self.fail_renew.get());
        assert(payment.sender() == tx::sender());
        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == self.price.get());
        self.last_payment.set(payment.amount());
        self.renew_count.set(self.renew_count.get() + 1);
    }

    #[puya_sdk::method(name = "offerForSale")]
    pub fn offer_for_sale(&self, _sellAmount: u64, _reservedFor: Address) {
        self.ownership_calls.set(self.ownership_calls.get() + 1);
    }

    #[puya_sdk::method]
    pub fn purchase(&self, payment: PaymentTxn) {
        assert(payment.sender() == tx::sender());
        assert(payment.receiver() == global::current_application_address());
        assert(payment.amount() == self.sale_amount.get().as_u64());
        self.owner.set(payment.sender());
        self.purchase_count.set(self.purchase_count.get() + 1);
    }
}
