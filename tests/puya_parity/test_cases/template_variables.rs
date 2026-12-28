#![no_std]

use avm_sdk::{Bytes, UInt512, arc4, template_var, template_var_arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct ATuple {
    pub a: u64,
    pub b: u64,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct AStruct {
    pub a: u64,
    pub b: u64,
}

#[avm_macros::contract]
pub struct TemplateVariablesContract;

#[avm_macros::contract]
impl TemplateVariablesContract {
    #[avm_macros::method]
    pub fn get_bytes(&self) -> Bytes {
        self.receive_value(template_var::<Bytes>("SOME_BYTES"))
    }

    #[avm_macros::method]
    pub fn get_big_uint(&self) -> arc4::UInt512 {
        let x = template_var::<UInt512>("SOME_BIG_UINT");
        arc4::UInt512::from_biguint(x)
    }

    #[avm_macros::bare(allow_actions = ["UpdateApplication"])]
    pub fn on_update(&self) {
        avm_sdk::assert(template_var::<bool>("UPDATABLE"));
    }

    #[avm_macros::bare(allow_actions = ["DeleteApplication"])]
    pub fn on_delete(&self) {
        avm_sdk::assert(template_var::<u64>("DELETABLE") != 0);
    }

    fn receive_value(&self, value: Bytes) -> Bytes {
        value
    }

    #[avm_macros::method]
    pub fn get_a_named_tuple(&self) -> ATuple {
        template_var_arc4::<ATuple>("NAMED_TUPLE")
    }

    #[avm_macros::method]
    pub fn get_a_tuple(&self) -> (u64, u64) {
        template_var_arc4::<(u64, u64)>("TUPLE")
    }

    #[avm_macros::method]
    pub fn get_a_struct(&self) -> AStruct {
        template_var_arc4::<AStruct>("STRUCT")
    }
}
