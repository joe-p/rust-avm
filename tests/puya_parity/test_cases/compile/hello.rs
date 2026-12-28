#![no_std]

use avm_sdk::{GlobalState, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct Hello {
    pub greeting: GlobalState<String>,
}

#[avm_macros::contract]
impl Hello {
    #[avm_macros::method(create = "require")]
    pub fn create(&self, greeting: String) {
        self.greeting.set(greeting);
    }

    #[avm_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[avm_macros::bare(allow_actions = ["UpdateApplication"])]
    pub fn update(&self) {}

    #[avm_macros::method]
    pub fn greet(&self, name: String) -> String {
        self.greeting.value().concat(String::from_str(" ")).concat(name)
    }
}
