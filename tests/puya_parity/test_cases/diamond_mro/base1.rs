#![no_std]

use puya_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

pub trait GpTrait {
    fn gp_init(&self) {
        puya_sdk::log(Bytes::from_str("gp.__init__"));
    }

    fn gp_method(&self) {
        puya_sdk::log(Bytes::from_str("gp.method"));
    }
}

pub trait Base1Trait: GpTrait {
    fn base1_init(&self) {
        puya_sdk::log(Bytes::from_str("base1.__init__"));
    }

    fn base1_method(&self) {
        puya_sdk::log(Bytes::from_str("base1.method"));
    }
}

#[puya_macros::contract]
pub struct Base1;

impl GpTrait for Base1 {}
impl Base1Trait for Base1 {}

#[puya_macros::contract]
impl Base1 {
    #[puya_macros::init]
    pub fn init(&self) {
        self.base1_init();
        self.gp_init();
    }

    #[puya_macros::method(create = "require")]
    pub fn create(&self) {}

    #[puya_macros::method]
    pub fn method(&self) {
        self.base1_method();
        self.gp_method();
    }
}
