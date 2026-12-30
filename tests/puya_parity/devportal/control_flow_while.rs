#![no_std]

use puya_sdk::{contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct WhileLoopExample;

#[contract]
impl WhileLoopExample {
    #[method(name = "loop")]
    pub fn run_loop(&self) -> u64 {
        let mut num = 10u64;
        let mut loop_count = 0u64;
        while num > 0 {
            if num > 5 {
                num -= 1;
                loop_count += 1;
                continue;
            }
            num -= 2;
            loop_count += 1;
            if num == 1 {
                break;
            }
        }
        loop_count
    }
}
