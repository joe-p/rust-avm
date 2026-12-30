#![no_std]

use puya_sdk::{approval, clear, log_val};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let mut total = 0u64;
    let mut a = 0u64;
    while a < 2 {
        let mut b = 0u64;
        while b < 2 {
            let mut c = 0u64;
            while c < 2 {
                let mut d = 0u64;
                while d < 2 {
                    let mut e = 0u64;
                    while e < 2 {
                        let mut f = 0u64;
                        while f < 2 {
                            let mut inner_a = a;
                            inner_a += 1;
                            total += inner_a + b + c + d + e + f;
                            f += 1;
                        }
                        e += 1;
                    }
                    d += 1;
                }
                c += 1;
            }
            b += 1;
        }
        a += 1;
    }
    log_val(total);

    let mut enum_sum = 0u64;
    let mut idx = 0u64;
    while idx < 10 {
        enum_sum += idx * idx;
        idx += 1;
    }
    log_val(enum_sum);
    total
}

#[clear]
pub fn clear() -> u64 {
    1
}
