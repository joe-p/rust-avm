#![no_std]

use avm_sdk::arc4::{Byte, DynamicBytes, UInt8};
use avm_sdk::{Bytes, approval, clear, tx};

#[approval]
pub fn approval() -> u64 {
    let mut db1 = DynamicBytes::empty();
    db1.append(Byte::from_u64(2));
    db1.append(UInt8::from_u64(3));
    db1.append(UInt8::from_u64(1));
    avm_sdk::assert(db1.native() == Bytes::from_slice(&[2, 3, 1]));
    avm_sdk::assert(db1.as_bytes() == Bytes::from_slice(&[0, 3, 2, 3, 1]));

    let db2 = DynamicBytes::from_slice(&[3, 4]);
    let db3 = DynamicBytes::new(db2.native());
    avm_sdk::assert(db2 == db3);

    let cond_elem = if tx::num_app_args() > 0 {
        UInt8::from_u64(5)
    } else {
        UInt8::from_u64(6)
    };
    let mut db4 = DynamicBytes::empty();
    db4.append(cond_elem);
    avm_sdk::assert(db4.len() == 1);

    let cond_db = if tx::num_app_args() > 0 { db1 } else { db2 };
    let mut sum = 0u64;
    for b in cond_db {
        sum += b.as_u64();
    }
    avm_sdk::assert(sum > 0);

    db1.extend(DynamicBytes::from_slice(b"abc"));
    avm_sdk::assert(db1.len() == 6);
    avm_sdk::assert(db1.native() == Bytes::from_slice(&[2, 3, 1, b'a', b'b', b'c']));
    1
}

#[clear]
pub fn clear() -> u64 {
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
