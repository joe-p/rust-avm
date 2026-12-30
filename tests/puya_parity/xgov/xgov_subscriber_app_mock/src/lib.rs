//! Port of xgov-beta-sc's `XGovSubscriberAppMock`
//! (`tests/references/xgov-beta-sc/smart_contracts/xgov_subscriber_app_mock/contract.py`).

#![no_std]

use puya_sdk::arc4::{AbiCall, AbiPayment};
use puya_sdk::{Address, AppId, Bytes, global, intrinsics};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct XGovSubscriberAppMock {}

#[puya_sdk::contract]
impl XGovSubscriberAppMock {
    #[puya_sdk::method]
    pub fn subscribe_xgov(&self, app_id: u64, voting_address: Address) {
        let (xgov_fee, _xgov_min_balance_exists) =
            intrinsics::app_global_get_ex_u64(app_id, Bytes::from_slice(GS_KEY_XGOV_FEE));

        AbiCall::new(AppId(app_id), SUBSCRIBE_XGOV_SELECTOR())
            .args((voting_address,))
            .txns((AbiPayment::new(AppId(app_id).address(), xgov_fee),))
            .submit();
    }

    #[puya_sdk::method]
    pub fn unsubscribe_xgov(&self, app_id: u64) {
        AbiCall::new(AppId(app_id), UNSUBSCRIBE_XGOV_SELECTOR())
            .exact_fee(global::min_txn_fee() * 2)
            .submit();
    }
}
