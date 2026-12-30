//! Port of Akita `AssetGate` (`tests/references/akita-sc/projects/akita-sc/smart_contracts/gates/sub-gates/asset/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::{self, UInt8};
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AssetId, BoxMap, Bytes, String, global, intrinsics,
    logged_assert,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "AssetGate",
)]
#[allow(non_snake_case)]
pub struct AssetGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, AssetGateRegistryInfo>,
}

impl AkitaBaseState for AssetGate {}
impl GateBaseState for AssetGate {}

#[puya_sdk::contract(
    name = "AssetGate",
)]
#[allow(non_snake_case)]
impl AssetGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape()
            .set(String::from_str("(uint64,uint8,uint64)"));
        self.check_shape().set(String::from_str(""));
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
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

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        AssetGateRegistryMBR
    }

    #[puya_sdk::method(name = "register")]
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

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 0, "errIarg");
        let info = self.registry.get(registryID);
        self.asset_gate(caller, info.asset, info.op, info.value)
    }

    #[puya_sdk::method(name = "getRegistrationShape")]
    pub fn get_registration_shape(&self, shape: AssetGateRegistryInfo) -> AssetGateRegistryInfo {
        shape
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

impl GateBase for AssetGate {}
