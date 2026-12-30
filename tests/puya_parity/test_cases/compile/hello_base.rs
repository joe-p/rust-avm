#![no_std]

use puya_sdk::{GlobalState, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct HelloBase {
    pub greeting: GlobalState<String>,
}

#[puya_macros::contract]
impl HelloBase {
    #[puya_macros::init]
    pub fn init(&self) {
        self.greeting.set(String::empty());
    }

    #[puya_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[puya_macros::bare(allow_actions = ["UpdateApplication"])]
    pub fn update(&self) {}

    #[puya_macros::method]
    pub fn greet(&self, name: String) -> String {
        self.greeting.value().concat(String::from_str(" ")).concat(name)
    }
}
