#![no_std]

use puya_sdk::{Bytes, BigUInt, arc4, assert, template_var, template_var_arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct ATuple {
    pub a: u64,
    pub b: u64,
}

#[puya_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct AStruct {
    pub a: u64,
    pub b: u64,
}

#[puya_macros::contract]
pub struct TemplateVariablesContract;

#[puya_macros::contract]
impl TemplateVariablesContract {
    #[puya_macros::method]
    pub fn get_bytes(&self) -> Bytes {
        self.receive_value(template_var::<Bytes>("SOME_BYTES"))
    }

    #[puya_macros::method]
    pub fn get_big_uint(&self) -> arc4::UInt512 {
        let x = template_var::<BigUInt>("SOME_BIG_UINT");
        arc4::UInt512::from_biguint(x)
    }

    #[puya_macros::bare(allow_actions = ["UpdateApplication"])]
    pub fn on_update(&self) {
        assert(template_var::<bool>("UPDATABLE"));
    }

    #[puya_macros::bare(allow_actions = ["DeleteApplication"])]
    pub fn on_delete(&self) {
        assert(template_var::<u64>("DELETABLE") != 0);
    }

    fn receive_value(&self, value: Bytes) -> Bytes {
        value
    }

    #[puya_macros::method]
    pub fn get_a_named_tuple(&self) -> ATuple {
        template_var_arc4::<ATuple>("NAMED_TUPLE")
    }

    #[puya_macros::method]
    pub fn get_a_tuple(&self) -> (u64, u64) {
        template_var_arc4::<(u64, u64)>("TUPLE")
    }

    #[puya_macros::method]
    pub fn get_a_struct(&self) -> AStruct {
        template_var_arc4::<AStruct>("STRUCT")
    }
}
