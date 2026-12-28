#![no_std]

use avm_sdk::{AssetId, arc4, intrinsics};

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct UserStruct {
    pub name: arc4::String,
    pub id: arc4::UInt64,
    pub asset: arc4::UInt64,
}

#[avm_sdk::contract]
pub struct ExampleContract;

#[avm_sdk::contract]
impl ExampleContract {
    fn read_from_box(&self, user_id: arc4::UInt64) -> UserStruct {
        let (box_data, exists) = intrinsics::box_get(user_id.as_bytes());
        avm_sdk::assert(exists);
        UserStruct::from_bytes(box_data)
    }

    fn write_to_box(&self, user: UserStruct) {
        let box_key = user.id.as_bytes();
        let _ = intrinsics::box_del(box_key);
        intrinsics::box_put(box_key, user.to_bytes());
    }

    fn box_exists(&self, user_id: arc4::UInt64) -> bool {
        let (_data, exists) = intrinsics::box_get(user_id.as_bytes());
        exists
    }

    #[avm_sdk::method(abi = "add_user((string,uint64,uint64))void")]
    pub fn add_user(&self, user: UserStruct) {
        avm_sdk::assert(!self.box_exists(user.id));
        self.write_to_box(user);
    }

    #[avm_sdk::method(abi = "attach_asset_to_user(uint64,asset)void", resource_encoding = "index")]
    pub fn attach_asset_to_user(&self, user_id: arc4::UInt64, asset: AssetId) {
        let mut user = self.read_from_box(user_id);
        user.asset = arc4::UInt64::from_u64(asset.0);
        self.write_to_box(user);
    }

    #[avm_sdk::method(abi = "get_user(uint64)(string,uint64,uint64)")]
    pub fn get_user(&self, user_id: arc4::UInt64) -> UserStruct {
        self.read_from_box(user_id)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
