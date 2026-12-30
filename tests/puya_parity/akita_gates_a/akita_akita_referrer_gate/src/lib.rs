//! Port of Akita `AkitaReferrerGate` (`gates/sub-gates/akita-referrer/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use avm_sdk::arc4::AbiCall;
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, BoxMap, Bytes, String, arc4, assert, global, intrinsics,
    logged_assert,
};

use avm_sdk::interface_stub_impl;

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaReferrerGate",
    state_totals(global_bytes = 3, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
#[allow(non_snake_case)]
pub struct AkitaReferrerGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, AkitaReferrerGateRegistryInfo>,
}

impl AkitaBaseState for AkitaReferrerGate {}
impl GateBaseState for AkitaReferrerGate {}

#[avm_sdk::contract(
    name = "AkitaReferrerGate",
    interfaces = [GateBase],
    method_order = "explicit_first"
)]
#[allow(non_snake_case)]
impl AkitaReferrerGate {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.registryCursor().set(1);
        self.registrationShape().set(String::from_str("address"));
        self.checkShape().set(String::from_str(""));
    }

    fn referrer_gate(&self, wallet: u64, referrer: Address) -> bool {
        let factory = akita_app_list_wallet_id(self.akitaDAO().value());
        if wallet == 0 || !is_genuine_wallet(wallet, factory) {
            return false;
        }
        let (raw, exists) =
            intrinsics::app_global_get_ex_bytes(wallet, Bytes::from_slice(PRINCIPAL_KEY_REFERRER));
        if !exists || bit_length_raw(raw) <= 64 {
            return referrer == global::zero_address();
        }
        let account = if raw.len() == 32 {
            Address::from_bytes_unchecked(raw)
        } else {
            global::zero_address()
        };
        account == referrer
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akitaDAO().set(akitaDAO);
    }

    #[avm_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        AkitaReferrerGateRegistryMBR
    }

    #[avm_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() == 32, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == AkitaReferrerGateRegistryMBR, "errIpay");

        let id = self.new_registry_id();
        let info = arc4::decode::<AkitaReferrerGateRegistryInfo>(args);
        self.registry.set(id, info);
        id
    }

    #[avm_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() == 8, "errIarg");
        logged_assert!(self.registry.exists(registryID), "errIrga");

        let info = self.registry.get(registryID);
        let escrow = other_app_list_escrow_id(self.akitaDAO().value());
        let registered: Bytes =
            AbiCall::new(AppId(escrow), ESCROW_GET_SELECTOR)
                .args((caller,))
                .submit_ret();
        if registered != args {
            return false;
        }
        self.referrer_gate(args.as_u64(), info.referrer)
    }

    #[avm_sdk::method(name = "checkFor")]
    pub fn check_for(&self, ctx: GateCtx, registryID: u64, args: Bytes) -> bool {
        logged_assert!(self.registry.exists(registryID), "errIrga");
        let info = self.registry.get(registryID);
        self.referrer_gate(ctx.wallet, info.referrer)
    }

    #[avm_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        arc4::encode(self.registry.get(registryID))
    }
}

interface_stub_impl!(GateBase for AkitaReferrerGate);
