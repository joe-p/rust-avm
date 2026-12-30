//! Port of Akita `MerkleAddressGate` (`gates/sub-gates/merkle-address/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, BoxMap, Bytes, FixedBytes, String, arc4, crypto, global,
    logged_assert,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const MinRegisterArgsLength: u64 = 35;
const MinCheckArgsLength: u64 = 2;

#[puya_sdk::contract(
    name = "MerkleAddressGate",
)]
#[allow(non_snake_case)]
pub struct MerkleAddressGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, MerkleAddressGateRegistryInfo>,
}

impl AkitaBaseState for MerkleAddressGate {}
impl GateBaseState for MerkleAddressGate {}

#[puya_sdk::contract(
    name = "MerkleAddressGate",
)]
#[allow(non_snake_case)]
impl MerkleAddressGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape().set(String::from_str("(address,string)"));
        self.check_shape().set(String::from_str("byte[32][]"));
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.registry_cursor().set(1);
    }

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        logged_assert!(args.len() >= MinRegisterArgsLength, "errIarg");
        MinMetaMerkleRegistryMBR + (BoxCostPerBox * (args.len() - 32))
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() >= MinRegisterArgsLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == self.cost(args), "errIpay");

        let id = self.new_registry_id();
        let info = arc4::decode::<MerkleAddressGateRegistryInfo>(args);
        self.registry.set(id, info);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() >= MinCheckArgsLength, "errIarg");
        let proof = arc4::decode::<Proof>(args);
        let info = self.registry.get(registryID);
        let leaf = FixedBytes::<32>::from_bytes_unchecked(crypto::sha256(crypto::sha256(
            caller.as_bytes(),
        )));
        let meta = akita_app_list_meta_merkles_id(self.akita_dao().value());
        AbiCall::new(AppId(meta), META_VERIFY_SELECTOR())
            .args((
                info.creator,
                info.name,
                leaf,
                proof,
                MerkleTreeTypeUnspecified,
            ))
            .submit_ret()
    }

    #[puya_sdk::method(name = "getRegistrationShape")]
    pub fn get_registration_shape(
        &self,
        shape: MerkleAddressGateRegistryInfo,
    ) -> MerkleAddressGateRegistryInfo {
        shape
    }

    #[puya_sdk::method(name = "getCheckShape")]
    pub fn get_check_shape(&self, shape: Proof) -> Proof {
        shape
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

impl GateBase for MerkleAddressGate {}
