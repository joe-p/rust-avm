#![no_std]

use puya_sdk::{GlobalState, String, template_var_raw};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct HelloPrfx {
    pub greeting: GlobalState<String>,
}

#[puya_macros::contract]
impl HelloPrfx {
    #[puya_macros::init]
    pub fn init(&self) {
        self.greeting
            .set(template_var_raw::<String>("PRFX_GREETING"));
    }

    #[puya_macros::method(create = "require")]
    pub fn create(&self) {}

    #[puya_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[puya_macros::bare(allow_actions = ["UpdateApplication"])]
    pub fn update(&self) {}

    #[puya_macros::method]
    pub fn greet(&self, name: String) -> String {
        self.greeting.value().concat(String::from_str(" ")).concat(name)
    }
}
