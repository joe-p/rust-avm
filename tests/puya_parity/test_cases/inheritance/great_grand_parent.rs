#![no_std]

use avm_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub trait GrandParentBehavior {
    fn method(&self) -> bool {
        avm_sdk::log(Bytes::from_str("GrandParentContract.method called"));
        true
    }
}

pub struct GreatGrandParentContract;
impl GrandParentBehavior for GreatGrandParentContract {}

#[avm_macros::approval]
pub extern "C" fn approval() -> u64 {
    GreatGrandParentContract.method() as u64
}

#[avm_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
