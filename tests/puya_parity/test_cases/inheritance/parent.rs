#![no_std]

use avm_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub trait GrandParentBehavior {
    fn base_method(&self) -> bool {
        avm_sdk::log(Bytes::from_str("GrandParentContract.method called"));
        true
    }

    fn method(&self) -> bool {
        self.base_method()
    }
}

pub struct ParentContract;

impl GrandParentBehavior for ParentContract {
    fn method(&self) -> bool {
        avm_sdk::log(Bytes::from_str("ParentContract.method called"));
        self.base_method()
    }
}

#[avm_macros::approval]
pub extern "C" fn approval() -> u64 {
    ParentContract.method() as u64
}

#[avm_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
