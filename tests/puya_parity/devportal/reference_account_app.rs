#![no_std]

use puya_sdk::intrinsics;
use puya_sdk::{Address, AppId, Bytes, assert, contract, method, template_var};

#[contract]
pub struct ReferenceAccountApp;

#[contract]
impl ReferenceAccountApp {
    #[method]
    pub fn get_my_counter(&self) -> u64 {
        let account: Address = template_var("KNOWN_ACCOUNT");
        let app: AppId = template_var("KNOWN_APP");
        let (my_count, exists) =
            intrinsics::app_local_get_ex_u64(account, app.0, Bytes::from_str("my_counter"));
        assert(exists);
        my_count
    }

    #[method]
    pub fn get_my_counter_with_arg(&self, account: Address, app: AppId) -> u64 {
        let (my_count, exists) =
            intrinsics::app_local_get_ex_u64(account, app.0, Bytes::from_str("my_counter"));
        assert(exists);
        my_count
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
