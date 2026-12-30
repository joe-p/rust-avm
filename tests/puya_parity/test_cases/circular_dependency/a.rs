#![no_std]

use avm_sdk::arc4::{self, AbiCall};
use avm_sdk::{AppId, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct MyInnerStruct {
    pub value: arc4::UInt64,
}

pub trait PingPongBase {
    fn contract_name(&self) -> String;
}

#[avm_macros::contract]
pub struct A;

impl PingPongBase for A {
    fn contract_name(&self) -> String {
        String::from_str("A")
    }
}

#[avm_macros::contract]
impl A {
    #[avm_macros::method]
    pub fn name(&self) -> String {
        self.contract_name()
    }

    #[avm_macros::method]
    pub fn ping(&self, b: AppId) -> String {
        AbiCall::new(b, avm_macros::selector!("ping()string")).submit_ret::<String>()
    }

    #[avm_macros::method]
    pub fn pong(&self) -> String {
        String::from_str("pong")
    }

    #[avm_macros::method]
    pub fn create_b(&self, factory_id: AppId) -> AppId {
        AbiCall::new(factory_id, avm_macros::selector!("deploy_b()uint64")).submit_ret::<AppId>()
    }
}
