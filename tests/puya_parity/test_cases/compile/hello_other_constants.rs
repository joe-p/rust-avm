#![no_std]

use avm_sdk::{Address, Bytes, GlobalState, String, BigUInt, template_var};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::contract]
pub struct HelloOtherConstants {
    pub greeting: GlobalState<String>,
    pub num: GlobalState<BigUInt>,
    pub address: GlobalState<Address>,
    pub method: GlobalState<Bytes>,
}

#[avm_macros::contract]
impl HelloOtherConstants {
    #[avm_macros::init]
    pub fn init(&self) {
        self.greeting.set(template_var::<String>("GREETING"));
        self.num.set(template_var::<BigUInt>("NUM"));
        self.address.set(template_var::<Address>("ACCOUNT"));
        self.method.set(template_var::<Bytes>("METHOD"));
    }

    #[avm_macros::method(create = "require")]
    pub fn create(&self) -> u64 {
        1
    }

    #[avm_macros::method(allow_actions = ["DeleteApplication"])]
    pub fn delete(&self) {}

    #[avm_macros::method]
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
