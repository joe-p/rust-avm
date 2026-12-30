#![no_std]

use puya_sdk::{Bytes, template_var};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::contract]
pub struct DebugContract;

#[puya_macros::contract]
impl DebugContract {
    #[puya_macros::method]
    pub fn test(&self, x: u64, y: u64, z: u64) -> u64 {
        let mut a = x * template_var::<u64>("A_MULT");
        let mut b = x + y;
        let mut c = b * z;
        if b < c {
            a += y;
        } else if a < c {
            a += z;
        } else if b < a {
            a *= 3;
        } else if b > a {
            b += a;
        }

        if a + b < c {
            a *= some_func(a, y);
        } else {
            b *= some_func(b, z);
        }

        let bee = itoa(b);
        c = a + b;
        let cea = itoa(c);

        if a < c {
            a += c;
        }
        if a < b {
            a += b;
        }
        if a < b + c {
            a *= z;
        }

        let aye = itoa(a);
        puya_sdk::log_many!(sep = Bytes::from_str(" "); aye, bee, cea);

        a
    }
}

fn some_func(mut a: u64, mut b: u64) -> u64 {
    a += b;
    b *= a;
    a += b;
    a *= 2;
    let x = a + b;
    let y = a * b;
    if x < y { x } else { y }
}

fn itoa(i: u64) -> Bytes {
    let digits = Bytes::from_str("0123456789");
    let radix = digits.len();
    if i < radix {
        return digits.extract(i, 1);
    }
    itoa(i / radix).concat(digits.extract(i % radix, 1))
}
