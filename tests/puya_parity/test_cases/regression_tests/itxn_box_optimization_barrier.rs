#![no_std]

use puya_sdk::{BoxRef, intrinsics, itxn, ops, tx};

#[puya_sdk::contract(avm_version = 13)]
pub struct ITxnBoxOptBarrier;

#[puya_sdk::contract(avm_version = 13)]
impl ITxnBoxOptBarrier {
    #[puya_sdk::approval]
    pub fn approval_program(&mut self) -> bool {
        let arg0 = tx::app_arg(0);
        let arg1 = tx::app_arg(1);
        let (val, _exists) = intrinsics::box_get(arg0);
        puya_sdk::log(val);
        itxn::begin();
        itxn::submit();
        puya_sdk::log(BoxRef::from_bytes_key(arg0).get());
        ops::app_box_put(tx::application_id(), arg1, arg1);
        puya_sdk::log(BoxRef::from_bytes_key(arg0).get());
        true
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
