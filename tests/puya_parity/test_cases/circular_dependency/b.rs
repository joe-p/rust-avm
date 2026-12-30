#![no_std]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{AppId, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

pub trait PingPongBase {
    fn contract_name(&self) -> String;
}

#[puya_macros::contract]
pub struct B;

impl PingPongBase for B {
    fn contract_name(&self) -> String {
        String::from_str("B")
    }
}

#[puya_macros::contract]
impl B {
    #[puya_macros::method]
    pub fn name(&self) -> String {
        self.contract_name()
    }

    #[puya_macros::method]
    pub fn ping(&self) -> String {
        String::from_str("ping")
    }

    #[puya_macros::method]
    pub fn pong(&self, a: AppId) -> String {
        AbiCall::new(a, puya_macros::selector!("pong()string")).submit_ret::<String>()
    }

    #[puya_macros::method]
    pub fn create_a(&self, factory_id: AppId) -> AppId {
        AbiCall::new(factory_id, puya_macros::selector!("deploy_a()uint64")).submit_ret::<AppId>()
    }
}
