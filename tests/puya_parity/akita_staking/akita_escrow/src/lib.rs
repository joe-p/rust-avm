//! Port of akita-sc's `Escrow` (`smart_contracts/escrow/contract.algo.ts`).

#![no_std]

use avm_sdk::{Address, Bytes, GlobalState, TxnType, global, itxn, logged_assert, tx};

#[path = "../../common.rs"]
mod common;
#[allow(unused_imports)]
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Escrow",
    state_totals(global_uints = 0, global_bytes = 1, local_uints = 0, local_bytes = 0)
)]
pub struct Escrow {
    #[state(key = "creator")]
    creator: GlobalState<Bytes>,
}

#[avm_sdk::contract(name = "Escrow")]
impl Escrow {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, creator: Bytes) {
        self.creator.set(creator);
    }

    #[avm_sdk::method(name = "rekey")]
    pub fn rekey(&self, rekeyTo: Address) {
        logged_assert!(tx::sender() == global::creator_address(), "errOccr");

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(global::current_application_address());
        itxn::field_amount(0);
        itxn::field_rekey_to(rekeyTo);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[avm_sdk::method(name = "delete", allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {
        logged_assert!(tx::sender() == global::creator_address(), "errOfcd");

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_close_remainder_to(global::creator_address());
        itxn::field_fee(0);
        itxn::submit();
    }
}
