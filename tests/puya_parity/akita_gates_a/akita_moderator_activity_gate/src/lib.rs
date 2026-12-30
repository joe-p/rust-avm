//! Port of Akita `ModeratorActivityGate` (`gates/sub-gates/moderator-activity/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::AbiCall;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{Address, AppId, BoxMap, Bytes, GlobalState, String, arc4, global, logged_assert, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "ModeratorActivityGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct ModeratorActivityGate {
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
    registry: BoxMap<u64, ModeratorActivityGateRegistryInfo>,
}

#[avm_sdk::contract(name = "ModeratorActivityGate")]
#[allow(non_snake_case)]
impl ModeratorActivityGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape.set(String::from_str("(uint64,uint64)"));
        self.checkShape.set(String::from_str(""));
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    fn activity_gate(&self, user: Address, min_actions: u64, epochs_back: u64) -> bool {
        let moderation = social_app_list_moderation_id(self.akitaDAO.value());
        let (exists, _last_active, _epoch, actions, previous_actions): (
            bool,
            u64,
            u64,
            u64,
            u64,
        ) = AbiCall::new(AppId(moderation), MODERATION_ACTIVITY_SELECTOR)
            .args((user,))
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

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        ModeratorActivityGateRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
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

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        self.activity_gate(caller, info.minActions, info.epochsBack)
    }

    #[avm_sdk::method(name = "checkFor")]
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

    #[avm_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(
        &self,
        shape: ModeratorActivityGateRegistryInfo,
    ) -> ModeratorActivityGateRegistryInfo {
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
