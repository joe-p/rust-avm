//! Port of akita-sc's `EscrowFactory` (`smart_contracts/escrow/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{AbiCall, AbiPayment};
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, Arc4Create, Array, BoxMap, Bytes, OnCompletion, TxnType, assert, global,
    intrinsics, itxn, logged_assert, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

puya_sdk::compile_contract!(pub struct Escrow = "escrow");

#[inline(always)]
#[allow(non_snake_case)]
fn ESCROW_REKEY_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowAbiMarker as EscrowAbi>::rekey)
}
#[inline(always)]
#[allow(non_snake_case)]
fn ESCROW_DELETE_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowAbiMarker as EscrowAbi>::delete)
}

#[puya_sdk::contract(
    name = "EscrowFactory",
)]
pub struct EscrowFactory {
    #[state(key_prefix = "", name = "walletIDsByAccounts")]
    wallet_ids_by_accounts: BoxMap<Bytes, Bytes>,
}

#[puya_sdk::contract(name = "EscrowFactory")]
impl EscrowFactory {
    fn mbr(&self, length: u64) -> u64 {
        MIN_WALLET_IDS_BY_ACCOUNTS_MBR + length * BOX_COST_PER_BYTE
    }

    fn getCreator(&self) -> Bytes {
        let nonAppCaller = global::caller_application_id().0 == 0;
        if nonAppCaller {
            bytes16(tx::sender())
        } else {
            Bytes::from_u64(global::caller_application_id().0)
        }
    }

    #[puya_sdk::method(name = "new")]
    pub fn new(&self, payment: PaymentTransaction) -> u64 {
        let nonAppCaller = global::caller_application_id().0 == 0;
        let creator = self.getCreator();

        let childAppMBR: u64 = MIN_PAGES + GLOBAL_STATE_KEY_BYTES_COST;

        assert_exact_payment(
            payment,
            global::current_application_address(),
            childAppMBR + global::min_balance(),
        );

        let newEscrow = Arc4Create::new(&Escrow::CONTRACT, Escrow::METHOD_CREATE)
            .args((creator,))
            .submit_created();

        AbiPayment::new(newEscrow.address(), global::min_balance()).submit();

        let rekeyTo = if nonAppCaller {
            tx::sender()
        } else {
            global::caller_application_address()
        };
        __puya_client_EscrowAbi::rekey(newEscrow, rekeyTo)
            .submit();

        newEscrow.0
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, payment: PaymentTransaction, app: u64) {
        logged_assert!(global::caller_application_id().0 != 0, "errOapp");
        logged_assert!(
            app == 0 || AppId(app).creator() == global::current_application_address(),
            "errIapp"
        );

        let mut creator = Bytes::empty();
        let mut app = app;
        if AppId(app).creator() == global::current_application_address() {
            let (creator_bytes, _) = intrinsics::app_global_get_ex_bytes(
                app,
                Bytes::from_slice(ESCROW_GLOBAL_STATE_KEYS_CREATOR),
            );
            creator = creator_bytes;
            logged_assert!(creator.as_u64() == global::caller_application_id().0, "errIcre");
        } else {
            creator = Bytes::from_u64(global::caller_application_id().0);
            app = global::caller_application_id().0;
        }

        let appAddress = bytes16(AppId(app).address());
        logged_assert!(!self.wallet_ids_by_accounts.exists(appAddress), "errEreg");

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == self.mbr(creator.len()), "errIpay");

        self.wallet_ids_by_accounts.set(appAddress, creator);
    }

    #[puya_sdk::method(name = "delete")]
    pub fn delete(&self, id: u64) {
        let caller = global::caller_application_id().0;
        let key = bytes16(AppId(id).address());
        logged_assert!(self.wallet_ids_by_accounts.exists(key), "errNreg");

        let creator = self.wallet_ids_by_accounts.get(key);
        if creator.len() == 8 {
            logged_assert!(caller == creator.as_u64(), "errForb");
        } else {
            logged_assert!(bytes16(tx::sender()) == creator, "errForb");
        }

        let (balanceBefore, okBefore) =
            intrinsics::acct_params_balance(global::current_application_address());
        assert(okBefore);

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_id(AppId(id));
        itxn::field_application_args(ESCROW_DELETE_SELECTOR());
        itxn::field_fee(0);
        itxn::submit();

        let (balanceAfter, okAfter) =
            intrinsics::acct_params_balance(global::current_application_address());
        assert(okAfter);
        let closed: u64 = if balanceAfter > balanceBefore {
            balanceAfter - balanceBefore
        } else {
            0
        };

        let refundAmount: u64 =
            MIN_PAGES + GLOBAL_STATE_KEY_BYTES_COST + self.mbr(creator.len()) + closed;

        self.wallet_ids_by_accounts.delete(key);

        let receiver = if creator.len() == 8 {
            global::caller_application_address()
        } else {
            tx::sender()
        };
        AbiPayment::new(receiver, refundAmount).submit();
    }

    #[puya_sdk::method(name = "cost", readonly)]
    pub fn cost(&self) -> u64 {
        MIN_PAGES + GLOBAL_STATE_KEY_BYTES_COST + global::min_balance()
    }

    #[puya_sdk::method(name = "registerCost", readonly)]
    pub fn register_cost(&self) -> u64 {
        self.mbr(8)
    }

    #[puya_sdk::method(name = "exists", readonly)]
    pub fn exists(&self, address: Address) -> bool {
        self.wallet_ids_by_accounts.exists(bytes16(address))
    }

    #[puya_sdk::method(name = "get", readonly)]
    pub fn get(&self, address: Address) -> Bytes {
        let key = bytes16(address);
        if !self.wallet_ids_by_accounts.exists(key) {
            return Bytes::empty();
        }
        self.wallet_ids_by_accounts.get(key)
    }

    #[puya_sdk::method(name = "mustGet", readonly)]
    pub fn must_get(&self, address: Address) -> Bytes {
        let key = bytes16(address);
        logged_assert!(self.wallet_ids_by_accounts.exists(key), "errNact");
        self.wallet_ids_by_accounts.get(key)
    }

    #[puya_sdk::method(name = "getList", readonly)]
    pub fn get_list(&self, addresses: Array<Address>) -> Array<Bytes> {
        let mut apps = Array::<Bytes>::new();
        let mut i: u64 = 0;
        while i < addresses.len() {
            let address = addresses.get(i);
            let key = bytes16(address);
            if self.wallet_ids_by_accounts.exists(key) {
                apps.push(self.wallet_ids_by_accounts.get(key));
            } else {
                apps.push(Bytes::empty());
            }
            i = i + 1;
        }
        apps
    }

    #[puya_sdk::method(name = "mustGetList", readonly)]
    pub fn must_get_list(&self, addresses: Array<Address>) -> Array<Bytes> {
        let mut apps = Array::<Bytes>::new();
        let mut i: u64 = 0;
        while i < addresses.len() {
            let address = addresses.get(i);
            let key = bytes16(address);
            logged_assert!(self.wallet_ids_by_accounts.exists(key), "errNact");
            apps.push(self.wallet_ids_by_accounts.get(key));
            i = i + 1;
        }
        apps
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowAbi {
    #[puya_sdk::method(name = "rekey")]
    fn rekey(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "delete")]
    fn delete(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowAbiMarker;
impl EscrowAbi for EscrowAbiMarker {}

