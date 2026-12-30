//! Port of Akita `SocialModeratorGate`
//! (`gates/sub-gates/social-moderator/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::{self, AbiCall, UInt8};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, BoxMap, Bytes, String, global, logged_assert,
};

use avm_sdk::interface_stub_impl;

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "SocialModeratorGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct SocialModeratorGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, OperatorAndValue>,
}

impl AkitaBaseState for SocialModeratorGate {}
impl GateBaseState for SocialModeratorGate {}

#[avm_sdk::contract(
    name = "SocialModeratorGate",
    interfaces = [GateBase],
    method_order = "explicit_first"
)]
#[allow(non_snake_case)]
impl SocialModeratorGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor().set(1);
        self.registrationShape().set(String::from_str("(uint8,uint64)"));
        self.checkShape().set(String::from_str(""));
    }

    fn moderator_gate(&self, user: Address, op: UInt8, value: u64) -> bool {
        let moderation = social_app_list_moderation_id(self.akitaDAO().value());
        let (exists, last_active): (bool, u64) =
            AbiCall::new(AppId(moderation), MODERATOR_META_SELECTOR)
                .args((user,))
                .submit_ret();

        if !exists {
            return false;
        }

        let latest = global::latest_timestamp();
        let since = if value <= latest { latest - value } else { 0 };

        compare_op(last_active, op, since)
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akitaDAO().set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        OperatorAndValueRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == OperatorAndValueByteLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == OperatorAndValueRegistryMBR, "errIpay");

        let id = self.new_registry_id();
        let info = arc4::decode::<OperatorAndValue>(args);
        self.registry.set(id, info);
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        let info = self.registry.get(registryID);
        self.moderator_gate(caller, info.op, info.value)
    }

    #[avm_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(&self, shape: OperatorAndValue) -> OperatorAndValue {
        shape
    }

    #[avm_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

interface_stub_impl!(GateBase for SocialModeratorGate);
