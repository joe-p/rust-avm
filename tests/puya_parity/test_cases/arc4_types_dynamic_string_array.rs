#![no_std]

use puya_sdk::arc4::{self, Byte};
use puya_sdk::{DynamicArray, contract, method};

#[contract]
pub struct Arc4DynamicStringArrayContract;

#[contract]
impl Arc4DynamicStringArrayContract {
    #[method]
    pub fn xyz(&self) -> DynamicArray<arc4::String> {
        DynamicArray::from((
            arc4::String::from_str("X"),
            arc4::String::from_str("Y"),
            arc4::String::from_str("Z"),
        ))
    }

    #[method]
    pub fn xyz_raw(&self) -> DynamicArray<arc4::String> {
        let raw = DynamicArray::from((
            DynamicArray::from((Byte::from_u64(88),)),
            DynamicArray::from((Byte::from_u64(89),)),
            DynamicArray::from((Byte::from_u64(90),)),
        ));
        DynamicArray::<arc4::String>::from_bytes_unchecked(raw.as_bytes())
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
