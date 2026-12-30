#![no_std]

use puya_sdk::{Address, AppId, AssetId, FixedBytes, assert, contract, method, packed, size_of};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[packed]
#[derive(Copy, Clone)]
pub struct WhatsMySize {
    pub foo: u64,
    pub bar: bool,
}

#[contract]
pub struct SizeOfContract;

#[contract]
impl SizeOfContract {
    #[method]
    pub fn test(&self) {
        assert(size_of::<u64>() == 8);
        assert(size_of::<Address>() == 32);
        assert(size_of::<AppId>() == 8);
        assert(size_of::<AssetId>() == 8);
        assert(size_of::<bool>() == 8);
        assert(size_of::<(bool,)>() == 1);
        assert(size_of::<(bool, bool, bool, bool, bool, bool, bool, bool)>() == 1);
        assert(size_of::<(bool, bool, bool, bool, bool, bool, bool, bool, bool)>() == 2);
        assert(size_of::<WhatsMySize>() == 9);
        assert(size_of::<FixedBytes<7>>() == 7);
        assert(size_of::<[u8; 2]>() == 2);
    }
}
