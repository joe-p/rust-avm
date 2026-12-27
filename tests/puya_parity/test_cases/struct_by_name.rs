#![no_std]

use avm_sdk::{arc4_struct, contract, method};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

pub mod sub {
    use avm_sdk::arc4_struct;

    #[arc4_struct]
    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct StructTwo {
        pub x: u8,
        pub y: u8,
    }
}

use sub::StructTwo as StructThree;

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructOne {
    pub x: u8,
    pub y: u8,
}

#[arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct StructTwo {
    pub x: u8,
    pub y: u8,
}

#[contract]
pub struct DemoContract;

#[contract]
impl DemoContract {
    #[method(abi = "get_one()(uint8,uint8)")]
    pub fn get_one(&self) -> StructOne {
        StructOne { x: 1, y: 1 }
    }

    #[method(abi = "get_two()(uint8,uint8)")]
    pub fn get_two(&self) -> StructTwo {
        StructTwo { x: 1, y: 1 }
    }

    #[method(abi = "get_three()(uint8,uint8)")]
    pub fn get_three(&self) -> StructThree {
        StructThree { x: 1, y: 1 }
    }

    #[method]
    pub fn compare(&self) -> bool {
        let s1 = self.get_one();
        let s2 = self.get_two();
        let s3 = self.get_three();
        (s1.x, s1.y) == (s2.x, s2.y) && (s2.x, s2.y) == (s3.x, s3.y)
    }
}
