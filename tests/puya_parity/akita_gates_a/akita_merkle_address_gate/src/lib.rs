//! Port of Akita `MerkleAddressGate` (`gates/sub-gates/merkle-address/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::AbiCall;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, BoxMap, Bytes, FixedBytes, GlobalState, String, arc4, crypto, global,
    logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const MinRegisterArgsLength: u64 = 35;
const MinCheckArgsLength: u64 = 2;

#[avm_sdk::contract(
    name = "MerkleAddressGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct MerkleAddressGate {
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
    registry: BoxMap<u64, MerkleAddressGateRegistryInfo>,
}

#[avm_sdk::contract(name = "MerkleAddressGate")]
#[allow(non_snake_case)]
impl MerkleAddressGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape.set(String::from_str("(address,string)"));
        self.checkShape.set(String::from_str("byte[32][]"));
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.registryCursor.set(1);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        logged_assert!(args.len() >= MinRegisterArgsLength, "errIarg");
        MinMetaMerkleRegistryMBR + (BoxCostPerBox * (args.len() - 32))
    }

    #[avm_sdk::method(name = "register")]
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

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() >= MinCheckArgsLength, "errIarg");
        let proof = arc4::decode::<Proof>(args);
        let info = self.registry.get(registryID);
        let leaf = FixedBytes::<32>::from_bytes_unchecked(crypto::sha256(crypto::sha256(
            caller.as_bytes(),
        )));
        let meta = akita_app_list_meta_merkles_id(self.akitaDAO.value());
        AbiCall::new(AppId(meta), META_VERIFY_SELECTOR)
            .args((
                info.creator,
                info.name,
                leaf,
                proof,
                MerkleTreeTypeUnspecified,
            ))
            .submit_ret()
    }

    #[avm_sdk::method(name = "getRegistrationShape")]
    pub fn get_registration_shape(
        &self,
        shape: MerkleAddressGateRegistryInfo,
    ) -> MerkleAddressGateRegistryInfo {
        shape
    }

    #[avm_sdk::method(name = "getCheckShape")]
    pub fn get_check_shape(&self, shape: Proof) -> Proof {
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
