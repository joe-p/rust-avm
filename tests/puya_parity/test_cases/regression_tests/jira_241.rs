#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract]
pub struct Jira241;

#[puya_sdk::contract]
impl Jira241 {
    #[puya_sdk::method(default_args(wrong_size = "literal:false"))]
    pub fn oh_no(&self, _wrong_size: bool) {}

    #[puya_sdk::method(default_args(wrong_size = "literal:true"))]
    pub fn oh_yes(&self, _wrong_size: bool) {}
}
