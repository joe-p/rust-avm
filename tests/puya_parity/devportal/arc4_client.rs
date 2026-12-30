#![no_std]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{AppId, String, assert, itxn};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

/// Typed client stub for an external HelloWorld contract.
pub struct HelloWorldClient;

impl HelloWorldClient {
    #[inline(always)]
    pub fn hello(app: AppId, name: String) -> String {
        AbiCall::new(app, puya_macros::selector!("hello(string)string"))
            .args((name,))
            .submit_ret::<String>()
    }

    #[inline(always)]
    pub fn add(app: AppId, a: u64, b: u64) -> u64 {
        AbiCall::new(app, puya_macros::selector!("add(uint64,uint64)uint64"))
            .args((a, b))
            .submit_ret::<u64>()
    }
}

#[puya_macros::contract]
pub struct ClientConsumer;

#[puya_macros::contract]
impl ClientConsumer {
    #[puya_macros::method]
    pub fn call_hello(&self, app: AppId, name: String) -> String {
        HelloWorldClient::hello(app, name)
    }

    #[puya_macros::method]
    pub fn call_add(&self, app: AppId, a: u64, b: u64) -> u64 {
        let result = HelloWorldClient::add(app, a, b);
        assert(itxn::num_logs() == 1);
        result
    }
}
