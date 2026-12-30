//! Port of Akita `SocialFollowerIndexGate`
//! (`gates/sub-gates/social-follower-index/contract.algo.ts`).

#![no_std]
#![allow(unused_variables, non_upper_case_globals)]

use puya_sdk::arc4::{self, AbiCall, UInt8};
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, BoxMap, Bytes, String, global, logged_assert,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const RegisterByteLength: u64 = 41;

#[puya_sdk::contract(
    name = "SocialFollowerIndexGate",
)]
#[allow(non_snake_case)]
pub struct SocialFollowerIndexGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, SocialFollowerIndexGateRegistryInfo>,
}

impl AkitaBaseState for SocialFollowerIndexGate {}
impl GateBaseState for SocialFollowerIndexGate {}

#[puya_sdk::contract(
    name = "SocialFollowerIndexGate",
)]
#[allow(non_snake_case)]
impl SocialFollowerIndexGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape()
            .set(String::from_str("(address,uint8,uint64)"));
        self.check_shape().set(String::from_str(""));
    }

    fn follower_index_gate(
        &self,
        user: Address,
        follower: Address,
        op: UInt8,
        value: u64,
    ) -> bool {
        let graph = social_app_list_graph_id(self.akita_dao().value());

        let is_following: bool = AbiCall::new(AppId(graph), GRAPH_IS_FOLLOWING_SELECTOR)
            .args((follower, user))
            .submit_ret();
        if !is_following {
            return false;
        }

        let index: u64 = AbiCall::new(AppId(graph), GRAPH_GET_FOLLOW_INDEX_SELECTOR)
            .args((follower, user))
            .submit_ret();

        compare_op(index, op, value)
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.registry_cursor().set(1);
    }

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        UserOperatorValueRegistryMBR
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == RegisterByteLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == UserOperatorValueRegistryMBR, "errIpay");

        let id = self.new_registry_id();
        let info = arc4::decode::<SocialFollowerIndexGateRegistryInfo>(args);
        self.registry.set(id, info);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        let info = self.registry.get(registryID);
        self.follower_index_gate(info.user, caller, info.op, info.value)
    }

    #[puya_sdk::method(name = "getRegistrationShape")]
    pub fn get_registration_shape(
        &self,
        shape: SocialFollowerIndexGateRegistryInfo,
    ) -> SocialFollowerIndexGateRegistryInfo {
        shape
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

impl GateBase for SocialFollowerIndexGate {}
