#![no_std]

use puya_sdk::{BoxRef, arc4};

#[puya_sdk::contract]
pub struct BoxReadCache {
    #[state(key = "k")]
    b: BoxRef,
}

#[puya_sdk::contract]
impl BoxReadCache {
    #[puya_sdk::method]
    pub fn repro(&self) -> (arc4::Bool, arc4::Bool, arc4::UInt64, arc4::UInt64) {
        let (v1, exists1) = self.b.maybe();
        let _ = self.b.create(16);
        let (v2, exists2) = self.b.maybe();
        (
            arc4::Bool::new(exists1),
            arc4::Bool::new(exists2),
            arc4::UInt64::from_u64(v1.len()),
            arc4::UInt64::from_u64(v2.len()),
        )
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
