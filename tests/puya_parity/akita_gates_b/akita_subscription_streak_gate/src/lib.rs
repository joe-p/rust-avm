//! Port of Akita `SubscriptionStreakGate`
//! (`gates/sub-gates/subscription-streak/contract.algo.ts`).

#![no_std]
#![allow(unused_variables, non_upper_case_globals)]

use avm_sdk::arc4::{self, AbiCall, UInt8};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, BoxMap, Bytes, GlobalState, String, global, logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const RegisterByteLength: u64 = 49;
const CheckArgsByteLength: u64 = 40;

#[avm_sdk::contract(
    name = "SubscriptionStreakGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct SubscriptionStreakGate {
    #[state(key = "registry_cursor")]
    registryCursor: GlobalState<u64>,
    #[state(key = "registration_shape")]
    registrationShape: GlobalState<String>,
    #[state(key = "check_shape")]
    checkShape: GlobalState<String>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key_prefix = "")]
    registry: BoxMap<u64, SubscriptionStreakGateRegistryInfo>,
}

#[avm_sdk::contract(name = "SubscriptionStreakGate")]
#[allow(non_snake_case)]
impl SubscriptionStreakGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape
            .set(String::from_str("(address,uint64,uint8,uint64)"));
        self.checkShape.set(String::from_str("(address,uint64)"));
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    fn streak_passes(&self, sub: ActiveSubscription, op: UInt8, streak: u64) -> bool {
        if !sub.active {
            return false;
        }
        compare_op(sub.streak, op, streak)
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        SubscriptionStreakGateRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == RegisterByteLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            mbrPayment.amount() == SubscriptionStreakGateRegistryMBR,
            "errIpay"
        );

        let info = arc4::decode::<SubscriptionStreakGateRegistryInfo>(args);
        logged_assert!(info.serviceID != 0, "errIrga");
        logged_assert!(
            info.op.as_u64() >= Equal && info.op.as_u64() <= GreaterThanOrEqualTo,
            "errBopr"
        );
        let _service: Service =
            AbiCall::new(
                AppId(akita_app_list_subscriptions_id(self.akitaDAO.value())),
                SUBSCRIPTIONS_GET_SERVICE_SELECTOR,
            )
            .args((info.merchant, info.serviceID))
            .submit_ret();

        let id = self.new_registry_id();
        self.registry.set(id, info);
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == CheckArgsByteLength, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        let params = arc4::decode::<SubscriptionGateCheckParams>(args);

        if !subscriber_controlled_by(self.akitaDAO.value(), params.subscriber, caller) {
            return false;
        }

        let sub = get_active_subscription(
            self.akitaDAO.value(),
            params.subscriber,
            params.id,
            info.merchant,
            info.serviceID,
        );
        self.streak_passes(sub, info.op, info.streak)
    }

    #[avm_sdk::method(name = "checkFor")]
    pub fn check_for(&self, ctx: GateCtx, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == CheckArgsByteLength, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        let params = arc4::decode::<SubscriptionGateCheckParams>(args);

        if !ctx_owns_of(self.akitaDAO.value(), ctx, params.subscriber) {
            return false;
        }

        let sub = get_active_subscription(
            self.akitaDAO.value(),
            params.subscriber,
            params.id,
            info.merchant,
            info.serviceID,
        );
        self.streak_passes(sub, info.op, info.streak)
    }

    #[avm_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(
        &self,
        shape: SubscriptionStreakGateRegistryInfo,
    ) -> SubscriptionStreakGateRegistryInfo {
        shape
    }

    #[avm_sdk::method(name = "getCheckShape", readonly)]
    pub fn get_check_shape(
        &self,
        shape: SubscriptionGateCheckParams,
    ) -> SubscriptionGateCheckParams {
        shape
    }

    #[avm_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: u64) {
        logged_assert!(
            tx::sender() == dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
