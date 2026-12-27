#![no_std]

use avm_sdk::{Bytes, String, UInt512, arc4_struct, contract, log_val, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct TestTuple {
    pub a: u64,
    pub b: UInt512,
    pub c: String,
    pub d: Bytes,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct UIntTestTuple {
    pub a: u64,
    pub b: u64,
    pub c: u64,
}

#[contract]
pub struct NamedTuplesContract;

#[contract]
impl NamedTuplesContract {
    #[method(abi = "build_tuple(uint64,uint512,string,byte[])(uint64,uint512,string,byte[])")]
    pub fn build_tuple(&self, a: u64, b: UInt512, c: String, d: Bytes) -> TestTuple {
        let t1 = self.build_tuple_by_name(a, b, c, d);
        let t2 = self.build_tuple_by_position(a, b, c, d);
        avm_sdk::assert(t1 == t2);
        t1
    }

    fn build_tuple_by_name(&self, a: u64, b: UInt512, c: String, d: Bytes) -> TestTuple {
        TestTuple { a, b, c, d }
    }

    fn build_tuple_by_position(&self, a: u64, b: UInt512, c: String, d: Bytes) -> TestTuple {
        TestTuple { a, b, c, d }
    }

    #[method(abi = "build_tuple_side_effects()(uint64,uint64,uint64)")]
    pub fn build_tuple_side_effects(&self) -> UIntTestTuple {
        let c = echo(1);
        let a = echo(2);
        let b = echo(3);
        UIntTestTuple { a, b, c }
    }

    #[method(abi = "test_tuple((uint64,uint512,string,byte[]))void")]
    pub fn test_tuple(&self, value: TestTuple) {
        avm_sdk::assert(value.a < 1000);
        let two_pow_65 = UInt512::from_bytes_unchecked(Bytes::from_slice(&[
            0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ]));
        avm_sdk::assert(value.b < two_pow_65);
        avm_sdk::assert(value.c.as_bytes().len() > 1);
        avm_sdk::assert(value.d == tx::sender().as_bytes());
    }
}

fn echo(value: u64) -> u64 {
    log_val(value);
    value
}
