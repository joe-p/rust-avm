#![no_std]

use puya_sdk::{approval, clear, ops};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let mut a = 1u64;
    let mut sum_of_evens = 0u64;
    let mut product_of_odds = 0u64;
    while a < 100 {
        if a % 5 == 0 {
            continue;
        }
        if a % 21 == 0 {
            break;
        }
        if a % 2 == 0 {
            sum_of_evens += a;
        } else if product_of_odds == 0 {
            product_of_odds = a;
        } else {
            product_of_odds *= a;
        }
        a += 1;
    }
    product_of_odds - sum_of_evens
}

#[clear]
pub fn clear() -> u64 {
    let mut sum_of_squares = 0u64;
    let mut i = 1u64;
    while i < 100 {
        let square_root = ops::sqrt(i);
        if square_root * square_root == i {
            sum_of_squares += i;
        }
        if sum_of_squares > 200 {
            break;
        }
        i += 1;
    }
    sum_of_squares
}
