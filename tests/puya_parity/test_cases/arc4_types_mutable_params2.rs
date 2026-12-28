#![no_std]

use avm_sdk::arc4::{Byte, DynamicBytes};
use avm_sdk::{contract, method};

fn maybe_modify_array(a: &mut DynamicBytes, assign_local: bool) {
    a.append(Byte::from_u64(1));
    if assign_local {
        let mut local = DynamicBytes::from_slice(&[9, 9]);
        local.append(Byte::from_u64(2));
        local = DynamicBytes::from_slice(&[8]);
        local.append(Byte::from_u64(4));
        avm_sdk::assert(local.len() == 2);
    } else {
        a.append(Byte::from_u64(42));
        a.append(Byte::from_u64(4));
    }
}

#[contract]
pub struct MutableParams2;

#[contract]
impl MutableParams2 {
    #[method]
    pub fn test_array_rebinding(&self) {
        let mut a = DynamicBytes::from_slice(&[0]);
        maybe_modify_array(&mut a, true);
        avm_sdk::assert(a == DynamicBytes::from_slice(&[0, 1]));

        let mut b = DynamicBytes::empty();
        maybe_modify_array(&mut b, false);
        avm_sdk::assert(b == DynamicBytes::from_slice(&[1, 42, 4]));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
