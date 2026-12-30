#![no_std]

use puya_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

pub trait GrandParentBehavior {
    fn gp_method(&self) -> bool {
        puya_sdk::log(Bytes::from_str("GrandParentContract.method called"));
        true
    }

    fn method(&self) -> bool {
        self.gp_method()
    }
}

pub struct ChildContract;

impl GrandParentBehavior for ChildContract {
    fn method(&self) -> bool {
        puya_sdk::log(Bytes::from_str("ChildContract.method called"));
        // Directly invokes GrandParentContract::method, bypassing ParentContract.
        self.gp_method()
    }
}

#[puya_macros::approval]
pub extern "C" fn approval() -> u64 {
    ChildContract.method() as u64
}

#[puya_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
