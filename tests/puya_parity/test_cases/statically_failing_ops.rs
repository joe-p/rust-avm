#![no_std]

use puya_sdk::{Bytes, BigUInt, global, intrinsics, log, ops, scratch, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(never)]
fn runtime_biguint() -> BigUInt {
    BigUInt::from_u64(1)
}

#[puya_sdk::contract(scratch_slots = "0")]
pub struct StaticallyFailingOps;

#[puya_sdk::contract]
impl StaticallyFailingOps {
    #[puya_sdk::approval]
    #[allow(arithmetic_overflow, unconditional_panic)]
    pub fn approval_program(&self) -> bool {
        let runtime_bytes = tx::app_arg(0);
        let runtime_uint64 = global::round();
        let longest = Bytes::from_slice(&[b' '; 4096]);
        let biggest = u64::MAX;

        // arithmetic overflow / underflow / div-zero / 0**0 / exp-overflow
        log(Bytes::from_u64(biggest + 1));
        log(Bytes::from_u64(biggest * 2));
        log(Bytes::from_u64(0u64 - 1));
        if runtime_uint64 == 1 {
            log(Bytes::from_u64(runtime_uint64 / 0));
        }
        if runtime_uint64 == 2 {
            log(Bytes::from_u64(runtime_uint64 % 0));
        }
        log(Bytes::from_u64(ops::exp(0, 0)));
        log(Bytes::from_u64(ops::exp(2, 64)));

        // biguint sub underflow / oversized constant / div-mod by zero
        log((BigUInt::from_u64(0) - BigUInt::from_u64(1)).as_bytes());
        let max_512 = BigUInt::from_bytes_unchecked(Bytes::from_slice(&[0xff; 64]));
        let huge = max_512 + BigUInt::from_u64(1);
        let one_big = runtime_biguint();
        log((one_big + huge).as_bytes());
        log((one_big / BigUInt::from_u64(0)).as_bytes());
        log((one_big % BigUInt::from_u64(0)).as_bytes());
        log(
            (BigUInt::from_bytes_unchecked(Bytes::from_slice(&[0xff; 65]))
                + BigUInt::from_bytes_unchecked(runtime_bytes))
            .as_bytes(),
        );
        log(
            (BigUInt::from_bytes_unchecked(Bytes::from_slice(&[0x00]))
                - BigUInt::from_bytes_unchecked(Bytes::from_slice(&[0x01])))
            .as_bytes(),
        );
        log((one_big / BigUInt::from_bytes_unchecked(Bytes::empty())).as_bytes());
        log((one_big % BigUInt::from_bytes_unchecked(Bytes::empty())).as_bytes());

        // shl / shr
        log(Bytes::from_u64(ops::shl(1, 64)));
        log(Bytes::from_u64(ops::shr(1, 64)));

        // btoi (len > 8) / bzero (len > 4096)
        log(Bytes::from_u64(Bytes::from_slice(b"123456789").as_u64()));
        log(Bytes::bzero(5000));

        // extract / extract3
        log(Bytes::from_slice(b"ab").extract(0, 5));
        log(Bytes::from_slice(b"ab").extract(5, 0));
        log(Bytes::from_slice(b"ab").extract(300, 5));

        // substring / substring3
        log(Bytes::from_slice(b"ab").substring(0, 5));
        log(Bytes::from_slice(b"ab").substring(300, 500));
        log(longest.substring(500, 0));
        log(runtime_bytes.substring(0, 5000));
        log(runtime_bytes.substring(runtime_uint64, 5000));

        // replace2 / replace3
        log(Bytes::empty().replace(0, Bytes::from_slice(b"abc")));
        log(Bytes::empty().replace(300, Bytes::from_slice(b"abc")));

        // extract_uint{16,32,64} OOB
        log(Bytes::from_u64(Bytes::from_slice(b"a").extract_u16(0) as u64));
        log(Bytes::from_u64(Bytes::from_slice(b"abc").extract_u32(0) as u64));
        log(Bytes::from_u64(Bytes::from_slice(b"abcdefg").extract_u64(0)));

        // getbit / setbit
        log(Bytes::from_u64(if ops::getbit_u64(0, 64) { 1 } else { 0 }));
        log(Bytes::from_u64(if Bytes::from_slice(b"a").get_bit(8) { 1 } else { 0 }));
        log(Bytes::from_u64(if runtime_bytes.get_bit(8 * 4096) { 1 } else { 0 }));
        log(Bytes::from_u64(ops::setbit_u64(0, 64, true)));
        log(Bytes::from_slice(b"a").set_bit(8, true));
        log(runtime_bytes.set_bit(8 * 4096, true));

        // getbyte / setbyte
        log(Bytes::from_u64(Bytes::from_slice(b"a").get_byte(1) as u64));
        log(Bytes::from_u64(runtime_bytes.get_byte(4096) as u64));
        log(Bytes::from_slice(b"a").set_byte(1, 0));
        log(runtime_bytes.set_byte(4096, 0));

        // runtime index forms
        log(Bytes::from_slice(b"ab").extract(runtime_uint64, 0));
        log(Bytes::from_slice(b"ab").substring(runtime_uint64, runtime_uint64));
        log(Bytes::empty().replace(runtime_uint64, Bytes::from_slice(b"abc")));

        // concat overflow
        log(longest.concat(Bytes::from_slice(b"toobig")));

        // scratch slot id > 255
        scratch::store_u64(256, 0);
        log(Bytes::from_u64(scratch::load_u64(256)));
        log(Bytes::from_u64(intrinsics::gload_u64(0, 256)));

        // box op constants exceeding limits
        let k = Bytes::from_slice(b"k");
        log(intrinsics::box_extract(k, 0, 5000));
        log(Bytes::from_u64(if intrinsics::box_create(k, 32769) { 1 } else { 0 }));
        log(intrinsics::box_extract(k, 32769, 0));
        log(intrinsics::box_extract(k, 32000, 1000));
        intrinsics::box_replace(k, 32769, Bytes::empty());
        intrinsics::box_replace(k, 32700, Bytes::from_slice(&[b'x'; 100]));
        intrinsics::box_resize(k, 32769);
        intrinsics::box_splice(k, 32769, 0, Bytes::empty());
        intrinsics::box_splice(k, 0, 32769, Bytes::empty());
        intrinsics::box_splice(k, 16000, 17000, Bytes::empty());

        // txn group index >= 16 — immediate & stack forms
        log(Bytes::from_u64(intrinsics::gtxn_fee(20)));
        log(intrinsics::gtxna_application_args(20, 0));
        log(intrinsics::gtxna_application_args(20, runtime_uint64));
        log(Bytes::from_u64(intrinsics::gitxn_fee(20)));
        log(intrinsics::gitxna_application_args(20, 0));
        log(intrinsics::gitxna_application_args(20, runtime_uint64));
        log(Bytes::from_u64(intrinsics::gaid(20)));
        log(Bytes::from_u64(intrinsics::gload_u64(20, 0)));

        log(Bytes::from_u64(intrinsics::gaid(256)));
        log(Bytes::from_u64(intrinsics::gload_u64(256, 0)));
        log(Bytes::from_u64(intrinsics::gtxn_fee(256)));
        log(intrinsics::gtxna_application_args(256, 0));
        log(intrinsics::gtxna_application_args(256, 256));

        // txn array field index > 255
        log(tx::app_arg(256));
        log(intrinsics::itxna_application_args(256));
        log(intrinsics::gtxna_application_args(0, 256));
        log(intrinsics::gitxna_application_args(0, 256));

        true
    }

    #[puya_sdk::clear]
    pub fn clear_state_program(&self) -> bool {
        true
    }
}
