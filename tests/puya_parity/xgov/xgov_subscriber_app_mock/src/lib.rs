//! Port of xgov-beta-sc's `XGovSubscriberAppMock`
//! (`tests/references/xgov-beta-sc/smart_contracts/xgov_subscriber_app_mock/contract.py`).

#![no_std]

use avm_sdk::{Address, AppId, Bytes, arc4, global, intrinsics};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract]
pub struct XGovSubscriberAppMock {}

#[avm_sdk::contract]
impl XGovSubscriberAppMock {
    #[avm_sdk::method]
    pub fn subscribe_xgov(&self, app_id: u64, voting_address: Address) {
        let (xgov_fee, _xgov_min_balance_exists) =
            intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(GS_KEY_XGOV_FEE));

        arc4::abi_call_1_payment_arg::<Address>(
            AppId(app_id),
            SUBSCRIBE_XGOV_SELECTOR,
            voting_address,
            AppId(app_id).address(),
            xgov_fee,
        );
    }

    #[avm_sdk::method]
    pub fn unsubscribe_xgov(&self, app_id: u64) {
        arc4::abi_call_0_with_fee(
            AppId(app_id),
            UNSUBSCRIBE_XGOV_SELECTOR,
            global::min_txn_fee() * 2,
        );
    }
}
