#![no_std]

use puya_sdk::{BigUInt, contract, hex, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct ConstBigIntToIntOverflow;

#[contract]
impl ConstBigIntToIntOverflow {
    #[method]
    pub fn get_abs_bound1(&self, upper_bound: u64) -> u64 {
        let mut abs_bound = 0u64;
        if upper_bound != 0 {
            let pow_2_64 = BigUInt::from_slice(hex!("010000000000000000"));
            abs_bound = (pow_2_64 - BigUInt::zero()).as_bytes().as_u64();
        }
        abs_bound
    }

    #[method]
    pub fn get_abs_bound2(&self) -> u64 {
        let pow_2_64 = BigUInt::from_slice(hex!("010000000000000000"));
        (pow_2_64 - BigUInt::zero()).as_bytes().as_u64()
    }
}
