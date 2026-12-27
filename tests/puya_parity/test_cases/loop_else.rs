#![no_std]

use avm_sdk::{Address, Bytes, abort, approval, assert, clear, log, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[inline(never)]
fn test_empty_loop(count: u64) {
    let mut result = 0u64;
    let mut i = count;
    let mut broke = false;
    while i > 0 {
        i -= 1;
        if i == 999 {
            broke = true;
            break;
        }
    }
    if !broke {
        result += 1;
    }
    assert(result == 1);
}

#[approval]
pub fn approval() -> bool {
    test_empty_loop(0);

    let mut arg_idx = 0u64;
    let mut found_arg = false;
    let mut secret_index = 0u64;
    let mut found_account_idx = 0u64;

    while arg_idx < tx::num_app_args() {
        let mut inner = 0u64;
        while inner < 10 {
            if inner == 0 {
                break;
            }
            inner += 1;
        }
        if tx::app_arg(arg_idx) == Bytes::from_slice(b"while_secret") {
            secret_index = arg_idx;
            let mut acct_idx = 0u64;
            let mut found_acct = false;
            while acct_idx < tx::num_accounts() {
                if tx::accounts(acct_idx) == Address::zero() {
                    found_account_idx = acct_idx;
                    found_acct = true;
                    break;
                }
                acct_idx += 1;
            }
            if !found_acct {
                abort();
            }
            found_arg = true;
            break;
        }
        arg_idx += 1;
    }

    if !found_arg {
        abort();
    }

    let d1 = Bytes::from_u64(secret_index + 48).extract(7, 1);
    let d2 = Bytes::from_u64(found_account_idx + 48).extract(7, 1);
    log(Bytes::from_slice(b"found secret argument at idx=")
        + d1
        + Bytes::from_slice(b" and secret account at idx=")
        + d2);
    true
}

#[clear]
pub fn clear() -> bool {
    true
}
