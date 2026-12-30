#![no_std]

use puya_sdk::{Bytes, approval, base32, base64, clear, hex, log, log_val};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[approval]
pub fn approval() -> u64 {
    let base_64 = Bytes::from_slice(base64!("QmFzZSA2NCBlbmNvZGVk"));
    let base_32 = Bytes::from_slice(base32!("IJQXGZJAGMZCAZLOMNXWIZLE"));
    let base_16 = Bytes::from_slice(hex!("4261736520313620656E636F646564"));
    let utf8 = Bytes::from_slice(b"UTF-8 Encoded");
    let sep = Bytes::from_slice(b"|");

    let result = base_16 + sep + base_64 + sep + base_32 + sep + utf8;
    log(result);
    log_val(result.len());
    1
}

#[clear]
pub fn clear() -> bool {
    true
}
