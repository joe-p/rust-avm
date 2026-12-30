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

#[puya_macros::contract]
pub struct GP;

impl GpTrait for GP {}

#[puya_macros::contract]
impl GP {
    #[puya_macros::init]
    pub fn init(&self) {
        self.gp_init();
    }

    #[puya_macros::method(create = "require")]
    pub fn create(&self) {}

    #[puya_macros::method]
    pub fn method(&self) {
        self.gp_method();
    }
}
