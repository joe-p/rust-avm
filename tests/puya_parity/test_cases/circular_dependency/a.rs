#![no_std]

use puya_sdk::arc4::{self, AbiCall};
use puya_sdk::{AppId, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct MyInnerStruct {
    pub value: arc4::UInt64,
}

pub trait PingPongBase {
    fn contract_name(&self) -> String;
}

#[puya_macros::contract]
pub struct A;

impl PingPongBase for A {
    fn contract_name(&self) -> String {
        String::from_str("A")
    }
}

#[puya_macros::contract]
impl A {
    #[puya_macros::method]
    pub fn name(&self) -> String {
        self.contract_name()
    }

    #[puya_macros::method]
    pub fn ping(&self, b: AppId) -> String {
        AbiCall::new(b, puya_macros::selector!("ping()string")).submit_ret::<String>()
    }

    #[puya_macros::method]
    pub fn pong(&self) -> String {
        String::from_str("pong")
    }

    #[puya_macros::method]
    pub fn create_b(&self, factory_id: AppId) -> AppId {
        AbiCall::new(factory_id, puya_macros::selector!("deploy_b()uint64")).submit_ret::<AppId>()
    }
}
