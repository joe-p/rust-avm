#![no_std]

use puya_sdk::{approval, clear};

mod shared_structs {
    use puya_sdk::arc4::Bool;
    use puya_sdk::arc4_struct;

    #[arc4_struct]
    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Flags {
        pub a: Bool,
        pub b: Bool,
        pub c: Bool,
        pub d: Bool,
    }
}

#[approval]
pub fn approval() -> u64 {
    let flags = shared_structs::Flags {
        a: puya_sdk::arc4::Bool::new(true),
        b: puya_sdk::arc4::Bool::new(false),
        c: puya_sdk::arc4::Bool::new(true),
        d: puya_sdk::arc4::Bool::new(false),
    };
    puya_sdk::log(flags.to_bytes());
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
