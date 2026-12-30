//! Port of Akita `ModeratorActivityGate` (`gates/sub-gates/moderator-activity/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{Address, AppId, BoxMap, Bytes, String, arc4, global, logged_assert};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "ModeratorActivityGate",
)]
#[allow(non_snake_case)]
pub struct ModeratorActivityGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, ModeratorActivityGateRegistryInfo>,
}

impl AkitaBaseState for ModeratorActivityGate {}
impl GateBaseState for ModeratorActivityGate {}

#[puya_sdk::contract(
    name = "ModeratorActivityGate",
)]
#[allow(non_snake_case)]
impl ModeratorActivityGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape().set(String::from_str("(uint64,uint64)"));
        self.check_shape().set(String::from_str(""));
    }

    fn activity_gate(&self, user: Address, min_actions: u64, epochs_back: u64) -> bool {
        let moderation = social_app_list_moderation_id(self.akita_dao().value());
        let (exists, _last_active, _epoch, actions, previous_actions): (
            bool,
            u64,
            u64,
            u64,
            u64,
        ) = common::__puya_client_ModeratorModerationAbi::moderator_activity(AppId(moderation), user)
            .submit_ret();

        if !exists {
            return false;
        }

        let counted = if epochs_back == 0 {
            actions
        } else {
            actions + previous_actions
        };
        counted >= min_actions
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        ModeratorActivityGateRegistryMBR
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(
            args.len() == ModeratorActivityRegisterByteLength,
            "errIarg"
        );
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            mbrPayment.amount() == ModeratorActivityGateRegistryMBR,
            "errIpay"
        );

        let info = arc4::decode::<ModeratorActivityGateRegistryInfo>(args);
        logged_assert!(info.epochsBack <= ModeratorActivityMaxEpochsBack, "errIrga");

        let id = self.new_registry_id();
        self.registry.set(id, info);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        self.activity_gate(caller, info.minActions, info.epochsBack)
    }

    #[puya_sdk::method(name = "checkFor")]
    pub fn check_for(&self, ctx: GateCtx, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        if self.activity_gate(ctx.principal, info.minActions, info.epochsBack) {
            return true;
        }
        ctx.spender != ctx.principal
            && self.activity_gate(ctx.spender, info.minActions, info.epochsBack)
    }

    #[puya_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(
        &self,
        shape: ModeratorActivityGateRegistryInfo,
    ) -> ModeratorActivityGateRegistryInfo {
        shape
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

impl GateBase for ModeratorActivityGate {}
