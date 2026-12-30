//! Port of Akita `StakingAmountGate`
//! (`gates/sub-gates/staking-amount/contract.algo.ts`).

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

const RegisterByteLength: u64 = 19;

#[avm_sdk::contract(
    name = "StakingAmountGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct StakingAmountGate {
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
    registry: BoxMap<u64, StakingAmountGateRegistryInfo>,
}

#[avm_sdk::contract(name = "StakingAmountGate")]
#[allow(non_snake_case)]
impl StakingAmountGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape
            .set(String::from_str("(uint8,uint64,uint8,uint64,bool)"));
        self.checkShape.set(String::from_str(""));
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    fn staking_amount_gate(
        &self,
        user: Address,
        op: UInt8,
        asset: u64,
        amount: u64,
        r#type: UInt8,
        include_escrowed: bool,
    ) -> bool {
        let staked: u64;
        let app_id = akita_app_list_staking_id(self.akitaDAO.value());

        if r#type.as_u64() == STAKING_TYPE_HEARTBEAT as u64 {
            staked = AbiCall::new(AppId(app_id), STAKING_GET_HEARTBEAT_AVERAGE_SELECTOR)
                .args((user, asset, include_escrowed))
                .submit_ret();
        } else {
            let info: (u64, u64, u64, u64) =
                AbiCall::new(AppId(app_id), STAKING_GET_INFO_SELECTOR_FIXED)
                    .args((user, (asset, r#type)))
                    .submit_ret();
            let mut amount_staked = info.0;

            if r#type.as_u64() == STAKING_TYPE_SOFT as u64 && amount_staked > 0 {
                let (_valid, balance): (bool, u64) =
                    AbiCall::new(AppId(app_id), STAKING_SOFT_CHECK_SELECTOR)
                        .args((user, asset))
                        .submit_ret();
                if balance < amount_staked {
                    amount_staked = balance;
                }
            }
            staked = amount_staked;
        }

        compare_op(staked, op, amount)
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        StakingAmountGateRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == RegisterByteLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == StakingAmountGateRegistryMBR, "errIpay");

        let params = arc4::decode::<StakingAmountGateRegistryInfo>(args);
        logged_assert!(
            params.op.as_u64() >= Equal && params.op.as_u64() <= GreaterThanOrEqualTo,
            "errBopr"
        );
        logged_assert!(
            params.r#type.as_u64() == STAKING_TYPE_HEARTBEAT as u64
                || params.r#type.as_u64() == STAKING_TYPE_SOFT as u64
                || params.r#type.as_u64() == STAKING_TYPE_HARD as u64
                || params.r#type.as_u64() == STAKING_TYPE_LOCK as u64,
            "errBopr"
        );

        let id = self.new_registry_id();
        self.registry.set(id, params);
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        let info = self.registry.get(registryID);
        self.staking_amount_gate(
            caller,
            info.op,
            info.asset,
            info.amount,
            info.r#type,
            info.includeEscrowed,
        )
    }

    #[avm_sdk::method(name = "getRegistrationShape", readonly)]
    pub fn get_registration_shape(
        &self,
        shape: StakingAmountGateRegistryInfo,
    ) -> StakingAmountGateRegistryInfo {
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
