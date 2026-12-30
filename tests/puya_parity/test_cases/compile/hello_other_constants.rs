#![no_std]

use puya_sdk::{Address, Bytes, GlobalState, String, BigUInt, template_var};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct HelloOtherConstants {
    pub greeting: GlobalState<String>,
    pub num: GlobalState<BigUInt>,
    pub address: GlobalState<Address>,
    pub method: GlobalState<Bytes>,
}

#[puya_macros::contract]
impl HelloOtherConstants {
    #[puya_macros::init]
    pub fn init(&self) {
        self.greeting.set(template_var::<String>("GREETING"));
        self.num.set(template_var::<BigUInt>("NUM"));
        self.address.set(template_var::<Address>("ACCOUNT"));
        self.method.set(template_var::<Bytes>("METHOD"));
    }

    #[puya_macros::method(create = "require")]
    pub fn create(&self) -> u64 {
        1
    }

    #[puya_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[puya_macros::method]
    pub fn greet(&self, name: String) -> Bytes {
        let num_bytes = (self.num.value() + BigUInt::from_u64(48)).as_bytes();
        let num_alpha = num_bytes.extract(num_bytes.len() - 1, 1);
        self.greeting
            .value()
            .as_bytes()
            .concat(Bytes::from_str(" "))
            .concat(name.as_bytes())
            .concat(num_alpha)
            .concat(self.address.value().as_bytes())
            .concat(self.method.value())
    }
}
