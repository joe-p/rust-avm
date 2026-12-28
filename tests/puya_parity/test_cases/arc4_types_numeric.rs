#![no_std]

use avm_sdk::arc4::{
    self, BigUFixed, BigUIntN, Byte, UFixed, UInt, UInt8, UInt16, UInt32, UInt64, UInt512,
};
use avm_sdk::{Bytes, OnCompletion, UInt512 as NativeBigUInt, approval, clear, tx};

type Decimal = UFixed<64, 10>;

#[approval]
pub fn approval() -> u64 {
    let u8_v = UInt8::from_u64(255);
    avm_sdk::assert(u8_v.as_u64() == 255);
    avm_sdk::assert(u8_v.as_biguint() == NativeBigUInt::from_u64(255));

    let b8 = Bytes::from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02]);
    avm_sdk::assert(UInt8::from_bytes(b8.extract(7, 1)).as_u64() == 2);
    avm_sdk::assert(UInt16::from_bytes(b8.extract(6, 2)).as_u64() == 0x0102);
    avm_sdk::assert(UInt::<24>::from_bytes(b8.extract(5, 3)).as_u64() == 0x0102);
    avm_sdk::assert(UInt32::from_bytes(b8.extract(4, 4)).as_u64() == 0x0102);
    avm_sdk::assert(UInt64::from_bytes(b8).as_u64() == 0x0102);

    let cond8 = UInt8::from_u64(if tx::num_app_args() > 0 { 1 } else { 2 });
    let cond512 = UInt512::from_u64(if tx::num_app_args() > 0 { 1 } else { 2 });
    let from_args = UInt512::from_u64(tx::num_app_args());
    avm_sdk::assert(cond8.as_u64() > 0);
    avm_sdk::assert(cond512.as_u64() > 0);
    avm_sdk::assert(from_args.as_u64() == tx::num_app_args());

    let d1: Decimal = avm_sdk::ufixed!("145.6853943940", 64, 10);
    avm_sdk::assert(d1.as_bytes() == Bytes::from_u64(1456853943940));
    avm_sdk::assert(d1.len() == 8);
    avm_sdk::assert(avm_sdk::ufixed!("145.0", 64, 10).as_bytes() == Bytes::from_u64(1450000000000));
    avm_sdk::assert(avm_sdk::ufixed!("1e3", 64, 10).as_bytes() == Bytes::from_u64(10000000000000));
    avm_sdk::assert(avm_sdk::ufixed!("1.0", 64, 10).as_bytes() == Bytes::from_u64(10000000000));
    avm_sdk::assert(avm_sdk::ufixed!("0.0", 64, 10) == Decimal::default());
    avm_sdk::assert(avm_sdk::ufixed!("0.00000001", 64, 10).as_bytes() == Bytes::from_u64(100));
    avm_sdk::assert(avm_sdk::ufixed!("1E-9", 64, 10).as_bytes() == Bytes::from_u64(10));
    avm_sdk::assert(avm_sdk::ufixed!("0.0000000001", 64, 10).as_bytes() == Bytes::from_u64(1));
    avm_sdk::assert(
        avm_sdk::ufixed!("1844674407.3709551615", 64, 10).as_bytes() == Bytes::from_u64(u64::MAX),
    );

    let max_512_bytes = !Bytes::bzero(64);
    let max_512 = BigUIntN::<512>::from_bytes(max_512_bytes);
    let max_ufixed = BigUFixed::<512, 2>::from_bytes(max_512_bytes);
    avm_sdk::assert(max_512.len() == 64);
    avm_sdk::assert(max_ufixed.len() == 64);

    let one_512 = UInt512::from_u64(1);
    let two_512 = UInt512::from_biguint(one_512.as_biguint() + NativeBigUInt::from_u64(1));
    avm_sdk::assert(two_512.as_u64() == 2);
    avm_sdk::assert(BigUIntN::<32>::from_u64(1).as_biguint() == NativeBigUInt::from_u64(1));

    let max_u64_512 = UInt512::from_u64(u64::MAX);
    avm_sdk::assert(max_u64_512.as_u64() == u64::MAX);
    avm_sdk::assert(max_u64_512.as_biguint() == NativeBigUInt::from_u64(u64::MAX));

    let tup = (UInt64::from_u64(OnCompletion::ClearState as u64),);
    avm_sdk::assert(arc4::encode(tup) == Bytes::from_u64(3));
    1
}

#[clear]
pub fn clear() -> u64 {
    avm_sdk::assert(Decimal::default().as_bytes() == Bytes::bzero(8));
    avm_sdk::assert(BigUFixed::<512, 5>::default().as_bytes() == Bytes::bzero(64));
    avm_sdk::assert(Byte::default().as_u64() == 0);
    avm_sdk::assert(UInt64::default().as_u64() == 0);
    avm_sdk::assert(UInt512::default().as_u64() == 0);
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
