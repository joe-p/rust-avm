//! Port of Akita's `TestProxyRekeyPlugin` (`arc58/plugins/test-proxy-rekey/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, AppId, Array, Arc4Codec, Bytes, TxnType, global, itxn, selector};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const PAY_SELECTOR: &[u8; 4] = selector!("pay(uint64,bool,(address,uint64,uint64)[])void");

#[puya_sdk::contract(name = "TestProxyRekeyPlugin")]
pub struct TestProxyRekeyPlugin {}

#[puya_sdk::contract(name = "TestProxyRekeyPlugin")]
impl TestProxyRekeyPlugin {
    #[puya_sdk::method]
    pub fn proxyPay(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        payPlugin: AppId,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        let sender = get_spending_account(wallet);

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(sender);
        itxn::field_receiver(global::current_application_address());
        itxn::field_amount(0);
        itxn::field_rekey_to(payPlugin.address());
        itxn::field_fee(0);
        itxn::submit();

        let mut payments = Array::<(Address, u64, u64)>::new();
        payments.push((receiver, asset, amount));

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(payPlugin);
        itxn::field_application_args(Bytes::from_slice(PAY_SELECTOR));
        itxn::field_application_args(wallet.0.arc4_encode());
        itxn::field_application_args(rekeyBack.arc4_encode());
        itxn::field_application_args(payments.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }
}
