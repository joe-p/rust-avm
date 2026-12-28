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

#[avm_macros::contract]
pub struct GP;

impl GpTrait for GP {}

#[avm_macros::contract]
impl GP {
    #[avm_macros::init]
    pub fn init(&self) {
        self.gp_init();
    }

    #[avm_macros::method(create = "require")]
    pub fn create(&self) {}

    #[avm_macros::method]
    pub fn method(&self) {
        self.gp_method();
    }
}
