#![no_std]

use puya_sdk::arc4::UInt64;
use puya_sdk::{arc4_struct, contract, method};

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct MyStruct {
    pub foo: UInt64,
}

fn some_subroutine(_char: &mut MyStruct) {}

#[contract]
pub struct Jira142;

#[contract]
impl Jira142 {
    #[method]
    pub fn battle(&self) {
        let mut my_struct = MyStruct {
            foo: UInt64::from_u64(200),
        };
        if my_struct.foo > UInt64::from_u64(100) {
            some_subroutine(&mut my_struct);
        }
        puya_sdk::log(my_struct.to_bytes());
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
