#![no_std]

use puya_sdk::{Bytes, FixedBytes, assert, contract, crypto, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn hash_b32(b: FixedBytes<32>) -> FixedBytes<32> {
    b.validate();
    FixedBytes::<32>::from_bytes_unchecked(crypto::sha512_256(b.as_bytes()))
}

#[contract]
pub struct StaticBytesAlgo;

#[contract]
impl StaticBytesAlgo {
    #[method(name = "hashAddresses")]
    pub fn hash_addresses(&self, a1: FixedBytes<32>, a2: FixedBytes<32>) -> FixedBytes<32> {
        FixedBytes::<32>::from_bytes_unchecked(crypto::sha512_256(a1.concat(a2)))
    }

    #[method(name = "receiveB32")]
    pub fn receive_b32(&self, b: FixedBytes<32>) -> FixedBytes<32> {
        hash_b32(b)
    }

    #[method(name = "receiveBytes")]
    pub fn receive_bytes(&self, b: Bytes, length: u64) {
        assert(b.len() == length);
    }

    #[method(name = "returnLength")]
    pub fn return_length(&self, b: FixedBytes<32>) -> u64 {
        b.len()
    }

    #[method]
    pub fn test(&self) {
        let sender_b32 = FixedBytes::<32>::from_bytes_unchecked(tx::sender().as_bytes());
        let _ = self.receive_b32(sender_b32);
        let const_b32 = FixedBytes::<32>::from_const_bytes(b"abcdefghabcdefghabcdefghabcdefgh");
        let _ = self.receive_b32(const_b32);
    }

    #[method(name = "testArray")]
    pub fn test_array(&self) {
        let sender_bytes = tx::sender().as_bytes();
        let arr = sender_bytes + sender_bytes;
        let elem0 = arr.extract(0, 32);
        assert((elem0 & sender_bytes) == sender_bytes);
    }
}
