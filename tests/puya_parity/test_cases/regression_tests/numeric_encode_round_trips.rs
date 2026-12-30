#![no_std]

use puya_sdk::{BigUInt, arc4, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct NumericEncodeRoundTrips;

#[contract]
impl NumericEncodeRoundTrips {
    #[method]
    pub fn arc4_uint32_via_uint64(&self, x: u32) -> u32 {
        arc4::checked_u64_to_u32(x as u64)
    }

    #[method]
    pub fn arc4_uint64_via_uint64(&self, x: u64) -> u64 {
        x
    }

    #[method]
    pub fn arc4_uint128_via_uint64(&self, x: arc4::UInt128) -> arc4::UInt128 {
        arc4::UInt128::from_u64(x.as_u64())
    }

    #[method]
    pub fn uint64_via_arc4_uint32(&self, x: u64) -> u64 {
        arc4::checked_u64_to_u32(x) as u64
    }

    #[method]
    pub fn uint64_via_arc4_uint64(&self, x: u64) -> u64 {
        x
    }

    #[method]
    pub fn uint64_via_arc4_uint128(&self, x: u64) -> u64 {
        arc4::UInt128::from_u64(x).as_u64()
    }

    #[method]
    pub fn arc4_uint32_via_biguint(&self, x: u32) -> u32 {
        arc4::checked_biguint_to_u32(BigUInt::from_u64(x as u64))
    }

    #[method]
    pub fn arc4_uint64_via_biguint(&self, x: u64) -> u64 {
        arc4::checked_biguint_to_u64(BigUInt::from_u64(x))
    }

    #[method]
    pub fn arc4_uint128_via_biguint(&self, x: arc4::UInt128) -> arc4::UInt128 {
        arc4::UInt128::from_biguint(x.as_biguint())
    }

    #[method]
    pub fn biguint_via_arc4_uint32(&self, x: BigUInt) -> BigUInt {
        BigUInt::from_u64(arc4::checked_biguint_to_u32(x) as u64)
    }

    #[method]
    pub fn biguint_via_arc4_uint64(&self, x: BigUInt) -> BigUInt {
        BigUInt::from_u64(arc4::checked_biguint_to_u64(x))
    }

    #[method]
    pub fn biguint_via_arc4_uint128(&self, x: BigUInt) -> BigUInt {
        arc4::UInt128::from_biguint(x).as_biguint()
    }
}
