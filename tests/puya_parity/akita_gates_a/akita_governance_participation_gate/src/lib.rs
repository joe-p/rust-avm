//! Port of Akita `GovernanceParticipationGate` (`gates/sub-gates/governance-participation/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, BoxMap, Bytes, String, arc4, global, logged_assert,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "GovernanceParticipationGate",
)]
#[allow(non_snake_case)]
pub struct GovernanceParticipationGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, GovernanceParticipationGateRegistryInfo>,
}

impl AkitaBaseState for GovernanceParticipationGate {}
impl GateBaseState for GovernanceParticipationGate {}

#[puya_sdk::contract(
    name = "GovernanceParticipationGate",
)]
#[allow(non_snake_case)]
impl GovernanceParticipationGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape().set(String::from_str("(uint64,uint64)"));
        self.check_shape().set(String::from_str(""));
    }

    fn participation_gate(&self, user: Address, within_seconds: u64, min_votes: u64) -> bool {
        let (last_voted_ts, _last_proposal_id, votes): (u64, u64, u64) =
            AbiCall::new(
                AppId(self.akita_dao().value()),
                DAO_GET_GOVERNANCE_PARTICIPATION_SELECTOR(),
            )
            .args((user,))
            .submit_ret();

        if votes < min_votes {
            return false;
        }
        within_seconds == 0 || global::latest_timestamp() - last_voted_ts <= within_seconds
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        GovernanceParticipationGateRegistryMBR
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(
            args.len() == GovernanceParticipationRegisterByteLength,
            "errIarg"
        );
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            mbrPayment.amount() == GovernanceParticipationGateRegistryMBR,
            "errIpay"
        );

        let info = arc4::decode::<GovernanceParticipationGateRegistryInfo>(args);
        logged_assert!(info.minVotes > 0, "errIrga");

        let id = self.new_registry_id();
        self.registry.set(id, info);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        self.participation_gate(caller, info.withinSeconds, info.minVotes)
    }

    #[puya_sdk::method(name = "checkFor")]
    pub fn check_for(&self, ctx: GateCtx, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        if self.participation_gate(ctx.principal, info.withinSeconds, info.minVotes) {
            return true;
        }
        ctx.spender != ctx.principal
            && self.participation_gate(ctx.spender, info.withinSeconds, info.minVotes)
    }

    #[puya_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(
        &self,
        shape: GovernanceParticipationGateRegistryInfo,
    ) -> GovernanceParticipationGateRegistryInfo {
        shape
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

impl GateBase for GovernanceParticipationGate {}
