#![no_std]

use avm_sdk::{GlobalState, String, template_var_raw};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct HelloPrfx {
    pub greeting: GlobalState<String>,
}

#[avm_macros::contract]
impl HelloPrfx {
    #[avm_macros::init]
    pub fn init(&self) {
        self.greeting
            .set(template_var_raw::<String>("PRFX_GREETING"));
    }

    #[avm_macros::method(create = "require")]
    pub fn create(&self) {}

    #[avm_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[avm_macros::bare(allow_actions = ["UpdateApplication"])]
    pub fn update(&self) {}

    #[avm_macros::method]
    pub fn greet(&self, name: String) -> String {
        self.greeting.value().concat(String::from_str(" ")).concat(name)
    }
}
