#![no_std]

use avm_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub trait GpTrait {
    fn gp_init(&self) {
        avm_sdk::log(Bytes::from_str("gp.__init__"));
    }

    fn gp_method(&self) {
        avm_sdk::log(Bytes::from_str("gp.method"));
    }
}

pub trait Base2Trait: GpTrait {
    fn base2_init(&self) {
        avm_sdk::log(Bytes::from_str("base2.__init__"));
    }

    fn base2_method(&self) {
        avm_sdk::log(Bytes::from_str("base2.method"));
    }
}

#[avm_macros::contract]
pub struct Base2;

impl GpTrait for Base2 {}
impl Base2Trait for Base2 {}

#[avm_macros::contract]
impl Base2 {
    #[avm_macros::init]
    pub fn init(&self) {
        self.base2_init();
        self.gp_init();
    }

    #[avm_macros::method(create = "require")]
    pub fn create(&self) {}

    #[avm_macros::method]
    pub fn method(&self) {
        self.base2_method();
        self.gp_method();
    }
}
