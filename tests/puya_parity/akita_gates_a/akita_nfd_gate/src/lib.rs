//! Port of Akita `NFDGate` (`gates/sub-gates/nfd/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::AbiCall;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Bytes, GlobalState, String, global, intrinsics, logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "NFDGate",
    state_totals(global_bytes = 3, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct NFDGate {
    #[state(key = "registration_shape")]
    registrationShape: GlobalState<String>,
    #[state(key = "check_shape")]
    checkShape: GlobalState<String>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
}

#[avm_sdk::contract(name = "NFDGate")]
#[allow(non_snake_case)]
impl NFDGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registrationShape.set(String::from_str(""));
        self.checkShape.set(String::from_str("uint64"));
    }

    fn nfd_gate(&self, user: Address, appID: u64) -> bool {
        let (nfd_name, has_name) =
            intrinsics::app_global_get_ex_bytes(appID, Bytes::from_slice(NFDGlobalStateKeysName));
        if !has_name {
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
        0
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == 0, "errIpay");
        logged_assert!(args.len() == 0, "errIarg");
        0
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == Uint64ByteLength, "errIarg");
        logged_assert!(registryID == 0, "errIrga");
        self.nfd_gate(caller, args.as_u64())
    }

    #[avm_sdk::method(name = "getCheckShape")]
    pub fn get_check_shape(&self, shape: u64) -> u64 {
        shape
    }

    #[avm_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        Bytes::bzero(0)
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
