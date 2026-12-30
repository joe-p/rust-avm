//! Port of Akita `StakingPowerGate`
//! (`gates/sub-gates/staking-power/contract.algo.ts`).

#![no_std]
#![allow(unused_variables, non_upper_case_globals)]

use avm_sdk::arc4::{self, UInt8};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, BoxMap, Bytes, GlobalState, String, global, logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const CheckArgsBytesLength: u64 = 17;

#[avm_sdk::contract(
    name = "StakingPowerGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct StakingPowerGate {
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
    registry: BoxMap<u64, StakingPowerGateRegistryInfo>,
}

#[avm_sdk::contract(name = "StakingPowerGate")]
#[allow(non_snake_case)]
impl StakingPowerGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape
            .set(String::from_str("(uint8,uint64,uint64)"));
        self.checkShape.set(String::from_str(""));
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    fn staking_power_gate(&self, user: Address, op: UInt8, asset: u64, power: u64) -> bool {
        let user_power = get_staking_power(
            akita_app_list_staking_id(self.akitaDAO.value()),
            user,
            asset,
        );
        compare_op(user_power, op, power)
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        StakingPowerGateRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == CheckArgsBytesLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == StakingPowerGateRegistryMBR, "errIpay");

        let params = arc4::decode::<StakingPowerGateRegistryInfo>(args);
        logged_assert!(params.op.as_u64() <= 60, "errBopr");

        let id = self.new_registry_id();
        self.registry.set(id, params);
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        let info = self.registry.get(registryID);
        self.staking_power_gate(caller, info.op, info.asset, info.power)
    }

    #[avm_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(
        &self,
        shape: StakingPowerGateRegistryInfo,
    ) -> StakingPowerGateRegistryInfo {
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
