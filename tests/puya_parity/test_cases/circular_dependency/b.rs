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
        AbiCall::new(a, puya_sdk::arc4::method_selector(<CircularDependencyBAbiMarker as CircularDependencyBAbi>::pong)).submit_ret::<String>()
    }

    #[puya_macros::method]
    pub fn create_a(&self, factory_id: AppId) -> AppId {
        AbiCall::new(factory_id, puya_sdk::arc4::method_selector(<CircularDependencyBAbiMarker as CircularDependencyBAbi>::deploy_a)).submit_ret::<AppId>()
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait CircularDependencyBAbi {
    #[puya_sdk::method(name = "pong")]
    fn pong(&self) -> puya_sdk::String;
    #[puya_sdk::method(name = "deploy_a")]
    fn deploy_a(&self) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct CircularDependencyBAbiMarker;
impl CircularDependencyBAbi for CircularDependencyBAbiMarker {}

