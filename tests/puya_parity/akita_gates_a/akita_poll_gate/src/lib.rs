//! Port of Akita `PollGate` (`gates/sub-gates/poll/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, BoxMap, Bytes, String, arc4, global, intrinsics, logged_assert,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "PollGate",
)]
#[allow(non_snake_case)]
pub struct PollGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, PollGateRegistryInfo>,
}

impl AkitaBaseState for PollGate {}
impl GateBaseState for PollGate {}

#[puya_sdk::contract(
    name = "PollGate",
)]
#[allow(non_snake_case)]
impl PollGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape().set(String::from_str("uint64"));
        self.check_shape().set(String::from_str(""));
    }

    fn poll_gate(&self, user: Address, poll_app: u64) -> bool {
        let poll_factory = other_app_list_poll_id(self.akita_dao().value());
        let (creator, exists) = intrinsics::app_params_creator(AppId(poll_app));
        if !exists || creator != AppId(poll_factory).address() {
            return false;
        }
        AbiCall::new(AppId(poll_app), POLL_HAS_VOTED_SELECTOR())
            .args((user,))
            .submit_ret()
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        PollGateRegistryMBR
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == 8, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == PollGateRegistryMBR, "errIpay");

        let id = self.new_registry_id();
        let info = arc4::decode::<PollGateRegistryInfo>(args);
        self.registry.set(id, info);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        let info = self.registry.get(registryID);
        self.poll_gate(caller, info.poll)
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

impl GateBase for PollGate {}
