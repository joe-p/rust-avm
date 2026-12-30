#![no_std]

use puya_sdk::{AppId, AssetId};
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

trait HasId {
    fn raw_id(self) -> u64;
}

impl HasId for AppId {
    #[inline(always)]
    fn raw_id(self) -> u64 {
        self.0
    }
}

impl HasId for AssetId {
    #[inline(always)]
    fn raw_id(self) -> u64 {
        self.0
    }
}

/// Generic helper monomorphized for both `AppId` and `AssetId`.
/// Both monomorphizations lower to identical TEAL and must be merged by ICF into 1 subroutine.
#[inline(never)]
fn hash_id<T: HasId>(id: T, salt: u64) -> u64 {
    let x = id.raw_id() + salt;
    x * 3 + 1
}

#[unsafe(no_mangle)]
pub fn approval() -> u64 {
    hash_id(AppId(100), 7) + hash_id(AssetId(200), 11)
}
