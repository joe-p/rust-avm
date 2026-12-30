#![no_std]

use avm_sdk::arc4::AbiCall;
use avm_sdk::{AppId, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub trait PingPongBase {
    fn contract_name(&self) -> String;
}

#[avm_macros::contract]
pub struct B;

impl PingPongBase for B {
    fn contract_name(&self) -> String {
        String::from_str("B")
    }
}

#[avm_macros::contract]
impl B {
    #[avm_macros::method]
    pub fn name(&self) -> String {
        self.contract_name()
    }

    #[avm_macros::method]
    pub fn ping(&self) -> String {
        String::from_str("ping")
    }

    #[avm_macros::method]
    pub fn pong(&self, a: AppId) -> String {
        AbiCall::new(a, avm_macros::selector!("pong()string")).submit_ret::<String>()
    }

    #[avm_macros::method]
    pub fn create_a(&self, factory_id: AppId) -> AppId {
        AbiCall::new(factory_id, avm_macros::selector!("deploy_a()uint64")).submit_ret::<AppId>()
    }
}
