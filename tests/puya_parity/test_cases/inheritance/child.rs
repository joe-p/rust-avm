#![no_std]

use avm_sdk::Bytes;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub trait GrandParentBehavior {
    fn gp_method(&self) -> bool {
        avm_sdk::log(Bytes::from_str("GrandParentContract.method called"));
        true
    }

    fn method(&self) -> bool {
        self.gp_method()
    }
}

pub struct ChildContract;

impl GrandParentBehavior for ChildContract {
    fn method(&self) -> bool {
        avm_sdk::log(Bytes::from_str("ChildContract.method called"));
        // Directly invokes GrandParentContract::method, bypassing ParentContract.
        self.gp_method()
    }
}

#[avm_macros::approval]
pub extern "C" fn approval() -> u64 {
    ChildContract.method() as u64
}

#[avm_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
