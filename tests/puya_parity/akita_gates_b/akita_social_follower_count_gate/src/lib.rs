//! Port of Akita `SocialFollowerCountGate`
//! (`gates/sub-gates/social-follower-count/contract.algo.ts`).

#![no_std]
#![allow(unused_variables, non_upper_case_globals)]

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

const RegisterByteLength: u64 = 9;

#[avm_sdk::contract(
    name = "SocialFollowerCountGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct SocialFollowerCountGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, OperatorAndValue>,
}

impl AkitaBaseState for SocialFollowerCountGate {}
impl GateBaseState for SocialFollowerCountGate {}

#[avm_sdk::contract(
    name = "SocialFollowerCountGate",
    interfaces = [GateBase],
    method_order = "explicit_first"
)]
#[allow(non_snake_case)]
impl SocialFollowerCountGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor().set(1);
        self.registrationShape().set(String::from_str("(uint8,uint64)"));
        self.checkShape().set(String::from_str(""));
    }

    fn follower_count_gate(&self, user: Address, op: UInt8, value: u64) -> bool {
        let social = social_app_list_social_id(self.akitaDAO().value());
        let has_meta: bool = AbiCall::new(AppId(social), SOCIAL_GET_META_EXISTS_SELECTOR)
            .args((user,))
            .submit_ret();
        if !has_meta {
            return false;
        }

        let (
            _initialized,
            _wallet,
            _streak,
            _start_date,
            _last_active,
            _follower_index,
            follower_count,
            _automated,
            _follow_gate_id,
            _address_gate_id,
            _default_paywall_id,
        ): (bool, u64, u64, u64, u64, u64, u64, bool, u64, u64, u64) =
            AbiCall::new(AppId(social), SOCIAL_GET_META_SELECTOR)
                .args((user,))
                .submit_ret();

        compare_op(follower_count, op, value)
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
        logged_assert!(args.len() == RegisterByteLength, "errIarg");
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
        self.follower_count_gate(caller, info.op, info.value)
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

interface_stub_impl!(GateBase for SocialFollowerCountGate);
