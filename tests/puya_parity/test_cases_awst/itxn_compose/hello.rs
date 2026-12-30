#![no_std]

use puya_sdk::{GlobalState, String};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct Hello {
    pub greeting: GlobalState<String>,
}

#[puya_macros::contract]
impl Hello {
    #[puya_macros::method(name = "helloCreate", create = "require")]
    pub fn hello_create(&self, greeting: String) {
        self.greeting.set(greeting);
    }

    #[puya_macros::method]
    pub fn greet(&self, name: String) -> String {
        self.greeting.value().concat(String::from_str(" ")).concat(name)
    }

    #[puya_macros::method(name = "sendGreetings")]
    pub fn send_greetings(&self, pair: (String, String)) -> String {
        pair.0.concat(String::from_str(" ")).concat(pair.1)
    }

    #[puya_macros::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self) {}

    #[puya_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}
}
