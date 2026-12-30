#![no_std]

use puya_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

pub trait GrandParentBehavior {
    fn method(&self) -> bool {
        puya_sdk::log(Bytes::from_str("GrandParentContract.method called"));
        true
    }
}

pub struct GreatGrandParentContract;
impl GrandParentBehavior for GreatGrandParentContract {}

#[puya_macros::approval]
pub extern "C" fn approval() -> u64 {
    GreatGrandParentContract.method() as u64
}

#[puya_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
