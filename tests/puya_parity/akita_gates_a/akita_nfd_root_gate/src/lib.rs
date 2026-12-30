//! Port of Akita `NFDRootGate` (`gates/sub-gates/nfd-root/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::AbiCall;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, BoxMap, Bytes, GlobalState, String, global, intrinsics, logged_assert,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "NFDRootGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct NFDRootGate {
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
    registry: BoxMap<u64, String>,
}

#[avm_sdk::contract(name = "NFDRootGate")]
#[allow(non_snake_case)]
impl NFDRootGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor.set(1);
        self.registrationShape.set(String::from_str("string"));
        self.checkShape.set(String::from_str("uint64"));
    }

    fn new_registry_id(&self) -> u64 {
        let id = self.registryCursor.value();
        self.registryCursor.set(id + 1);
        id
    }

    fn nfd_gate(&self, user: Address, appID: u64, root: String) -> bool {
        let (nfd_name, has_name) =
            intrinsics::app_global_get_ex_bytes(appID, Bytes::from_slice(NFDGlobalStateKeysName));
        if !has_name {
            return false;
        }

        let exact = root.as_bytes().concat(Bytes::from_slice(b".algo"));
        let suffix = Bytes::from_slice(b".").concat(exact);
        let is_root = nfd_name == exact;
        let is_segment = nfd_name.len() > suffix.len()
            && nfd_name.extract_from(nfd_name.len() - suffix.len()) == suffix;
        if !is_root && !is_segment {
            return false;
        }

        let verified: bool =
            AbiCall::new(
                AppId(other_app_list_nfd_registry_id(self.akitaDAO.value())),
                NFD_REGISTRY_IS_VALID_SELECTOR,
            )
            .args((String::from_bytes_unchecked(nfd_name), appID))
            .submit_ret();
        if !verified {
            return false;
        }

        let ca_algo_data: Bytes = AbiCall::new(AppId(appID), NFD_READ_FIELD_SELECTOR)
            .args((Bytes::from_slice(NFDMetaKeyVerifiedAddresses),))
            .submit_ret();

        let user_bytes = user.as_bytes();
        let mut i = 0u64;
        while i + 32 <= ca_algo_data.len() {
            if ca_algo_data.extract(i, 32) == user_bytes {
                return true;
            }
            i += 32;
        }
        false
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        MinNFDRootGateRegistryMBR + (BoxCostPerByte * (2 + args.len()))
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() > 0 && args.len() <= MaxRootLength, "errIarg");
        let mut i = 0u64;
        while i < args.len() {
            logged_assert!(
                args.extract(i, 1) != Bytes::from_slice(b"."),
                "errIrga"
            );
            i += 1;
        }
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == self.cost(args), "errIpay");

        let id = self.new_registry_id();
        self.registry.set(id, String::from_bytes_unchecked(args));
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == Uint64ByteLength, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let root = self.registry.get(registryID);
        self.nfd_gate(caller, args.as_u64(), root)
    }

    #[avm_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        self.registry.get(registryID).as_bytes()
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
