//! Port of akita-sc's `EscrowFactory` (`smart_contracts/escrow/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiCall, AbiPayment};
use avm_sdk::gtxn::PaymentTransaction;
use avm_sdk::{
    Address, AppId, Arc4Create, Array, BoxMap, Bytes, OnCompletion, TxnType, assert, global,
    intrinsics, itxn, logged_assert, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

avm_sdk::compile_contract!(pub struct Escrow = "escrow");

const ESCROW_REKEY_SELECTOR: &[u8; 4] = selector!("rekey(address)void");
const ESCROW_DELETE_SELECTOR: &[u8; 4] = selector!("delete()void");

#[avm_sdk::contract(
    name = "EscrowFactory",
    state_totals(global_uints = 0, global_bytes = 0, local_uints = 0, local_bytes = 0)
)]
pub struct EscrowFactory {
    #[state(key_prefix = "")]
    walletIDsByAccounts: BoxMap<Bytes, Bytes>,
}

#[avm_sdk::contract(name = "EscrowFactory")]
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

    #[avm_sdk::method(name = "new")]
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
        AbiCall::new(newEscrow, ESCROW_REKEY_SELECTOR)
            .args((rekeyTo,))
            .submit();

        newEscrow.0
    }

    #[avm_sdk::method(name = "register")]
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
        logged_assert!(!self.walletIDsByAccounts.exists(appAddress), "errEreg");

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == self.mbr(creator.len()), "errIpay");

        self.walletIDsByAccounts.set(appAddress, creator);
    }

    #[avm_sdk::method(name = "delete")]
    pub fn delete(&self, id: u64) {
        let caller = global::caller_application_id().0;
        let key = bytes16(AppId(id).address());
        logged_assert!(self.walletIDsByAccounts.exists(key), "errNreg");

        let creator = self.walletIDsByAccounts.get(key);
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
        itxn::field_application_args(Bytes::from_slice(ESCROW_DELETE_SELECTOR));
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

        self.walletIDsByAccounts.delete(key);

        let receiver = if creator.len() == 8 {
            global::caller_application_address()
        } else {
            tx::sender()
        };
        AbiPayment::new(receiver, refundAmount).submit();
    }

    #[avm_sdk::method(name = "cost", readonly)]
    pub fn cost(&self) -> u64 {
        MIN_PAGES + GLOBAL_STATE_KEY_BYTES_COST + global::min_balance()
    }

    #[avm_sdk::method(name = "registerCost", readonly)]
    pub fn register_cost(&self) -> u64 {
        self.mbr(8)
    }

    #[avm_sdk::method(name = "exists", readonly)]
    pub fn exists(&self, address: Address) -> bool {
        self.walletIDsByAccounts.exists(bytes16(address))
    }

    #[avm_sdk::method(name = "get", readonly)]
    pub fn get(&self, address: Address) -> Bytes {
        let key = bytes16(address);
        if !self.walletIDsByAccounts.exists(key) {
            return Bytes::empty();
        }
        self.walletIDsByAccounts.get(key)
    }

    #[avm_sdk::method(name = "mustGet", readonly)]
    pub fn must_get(&self, address: Address) -> Bytes {
        let key = bytes16(address);
        logged_assert!(self.walletIDsByAccounts.exists(key), "errNact");
        self.walletIDsByAccounts.get(key)
    }

    #[avm_sdk::method(name = "getList", readonly)]
    pub fn get_list(&self, addresses: Array<Address>) -> Array<Bytes> {
        let mut apps = Array::<Bytes>::new();
        let mut i: u64 = 0;
        while i < addresses.len() {
            let address = addresses.get(i);
            let key = bytes16(address);
            if self.walletIDsByAccounts.exists(key) {
                apps.push(self.walletIDsByAccounts.get(key));
            } else {
                apps.push(Bytes::empty());
            }
            i = i + 1;
        }
        apps
    }

    #[avm_sdk::method(name = "mustGetList", readonly)]
    pub fn must_get_list(&self, addresses: Array<Address>) -> Array<Bytes> {
        let mut apps = Array::<Bytes>::new();
        let mut i: u64 = 0;
        while i < addresses.len() {
            let address = addresses.get(i);
            let key = bytes16(address);
            logged_assert!(self.walletIDsByAccounts.exists(key), "errNact");
            apps.push(self.walletIDsByAccounts.get(key));
            i = i + 1;
        }
        apps
    }
}
