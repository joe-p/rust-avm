//! Port of Akita `AssetGate` (`tests/references/akita-sc/projects/akita-sc/smart_contracts/gates/sub-gates/asset/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::{self, UInt8};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AssetId, BoxMap, Bytes, GlobalState, String, global, intrinsics,
    logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AssetGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct AssetGate {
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
    registry: BoxMap<u64, AssetGateRegistryInfo>,
}

#[avm_sdk::contract(name = "AssetGate")]
#[allow(non_snake_case)]
impl AssetGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape
            .set(String::from_str("(uint64,uint8,uint64)"));
        self.checkShape.set(String::from_str(""));
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    fn asset_gate(&self, user: Address, asset: u64, op: UInt8, value: u64) -> bool {
        let (algo, _) = intrinsics::acct_params_balance(user);
        let mut balance = algo;
        if asset != 0 {
            let (holding, opted_in) =
                intrinsics::asset_holding_balance(user, AssetId(asset));
            if !opted_in {
                return false;
            }
            balance = holding;
        }
        compare_op(balance, op, value)
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        AssetGateRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == AssetGateRegistryInfoByteLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == AssetGateRegistryMBR, "errIpay");

        let params = arc4::decode::<AssetGateRegistryInfo>(args);
        let op = params.op.as_u64();
        logged_assert!(op >= Equal && op <= GreaterThanOrEqualTo, "errBopr");
        let id = self.new_registry_id();
        self.registry.set(id, params);
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        let info = self.registry.get(registryID);
        self.asset_gate(caller, info.asset, info.op, info.value)
    }

    #[avm_sdk::method(name = "getRegistrationShape")]
    pub fn get_registration_shape(&self, shape: AssetGateRegistryInfo) -> AssetGateRegistryInfo {
        shape
    }

    #[avm_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: u64) {
        logged_assert!(tx::sender() == dao_wallet_address(self.akitaDAO.value()), "errNdao");
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
