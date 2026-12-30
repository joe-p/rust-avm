//! Port of akita-sc's `PrizeBoxFactory` (`smart_contracts/prize-box/factory.algo.ts`,
//! including the inherited `FactoryContract` / `AkitaFeeGeneratorContractWithOptIn` methods).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::AbiPayment;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address,
    AppId,
    Arc4Codec,
    Arc4Create,
    Bytes,
    OnCompletion,
    String,
    TxnType,
    global,
    itxn,
    logged_assert,
    selector,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

puya_sdk::compile_contract!(pub struct PrizeBox = "prize_box");

#[inline(always)]
#[allow(non_snake_case)]
fn DELETE_APPLICATION_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaPrizeBoxFactoryAbiMarker as AkitaPrizeBoxFactoryAbi>::delete_application)
}

#[puya_sdk::contract(
    name = "PrizeBoxFactory",
    state_totals(global_uints = 8, global_bytes = 56)
)]
pub struct PrizeBoxFactory {}

impl AkitaBaseState for PrizeBoxFactory {}
impl FeeGeneratorState for PrizeBoxFactory {}
impl FactoryState for PrizeBoxFactory {}

#[puya_sdk::contract(
    name = "PrizeBoxFactory",
)]
impl PrizeBoxFactory {
    // LIFE CYCLE ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.child_contract_version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    // FACTORY METHODS -----------------------------------------------------------------------

    #[puya_sdk::method(name = "mint")]
    pub fn mint(&self, payment: PaymentTransaction, owner: Address) -> u64 {
        let appMBR: u64 = MIN_PROGRAM_PAGES
            + (GLOBAL_STATE_KEY_UINT_COST * PrizeBox::GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * PrizeBox::GLOBAL_BYTES);

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount() == appMBR + global::min_balance(),
            "errIpay"
        );

        let prizeBoxApp = Arc4Create::new(&PrizeBox::CONTRACT, PrizeBox::METHOD_CREATE)
            .args((
                owner,
                FunderInfo {
                    account: payment.sender(),
                    amount: appMBR,
                },
            ))
            .submit_created();

        AbiPayment::new(prizeBoxApp.address(), global::min_balance()).submit();

        prizeBoxApp.0
    }

    #[puya_sdk::method(name = "deletePrizeBox")]
    pub fn delete_prize_box(&self, appId: u64) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();

        logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNapb"
        );
        let funder = get_funder(appId);
        let receiver = funder.account;
        let recorded = funder.amount;

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_id(AppId(appId));
        itxn::field_application_args(DELETE_APPLICATION_SELECTOR());
        itxn::field_application_args(tx::sender().arc4_encode());
        itxn::field_fee(0);
        itxn::submit();

        let _ = self.refund_released(receiver, recorded, balanceBefore, minBefore, 0);
    }

    #[puya_sdk::method(name = "mintCost", readonly)]
    pub fn mint_cost(&self) -> u64 {
        MIN_PROGRAM_PAGES
            + (GLOBAL_STATE_KEY_UINT_COST * PrizeBox::GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * PrizeBox::GLOBAL_BYTES)
            + global::min_balance()
    }


}

impl FactoryBase for PrizeBoxFactory {}
impl FeeGeneratorBase for PrizeBoxFactory {}
impl AkitaBase for PrizeBoxFactory {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaPrizeBoxFactoryAbi {
    #[puya_sdk::method(name = "deleteApplication")]
    fn delete_application(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaPrizeBoxFactoryAbiMarker;
impl AkitaPrizeBoxFactoryAbi for AkitaPrizeBoxFactoryAbiMarker {}

