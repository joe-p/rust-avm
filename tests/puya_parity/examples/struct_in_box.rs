#![no_std]

use puya_sdk::{AssetId, arc4, assert, intrinsics};

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct UserStruct {
    pub name: arc4::String,
    pub id: arc4::UInt64,
    pub asset: arc4::UInt64,
}

#[puya_sdk::contract]
pub struct ExampleContract;

#[puya_sdk::contract]
impl ExampleContract {
    fn read_from_box(&self, user_id: arc4::UInt64) -> UserStruct {
        let (box_data, exists) = intrinsics::box_get(user_id.as_bytes());
        assert(exists);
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

    #[puya_sdk::method]
    pub fn add_user(&self, user: UserStruct) {
        assert(!self.box_exists(user.id));
        self.write_to_box(user);
    }

    #[puya_sdk::method(resource_encoding = "index")]
    pub fn attach_asset_to_user(&self, user_id: arc4::UInt64, asset: AssetId) {
        let mut user = self.read_from_box(user_id);
        user.asset = arc4::UInt64::from_u64(asset.0);
        self.write_to_box(user);
    }

    #[puya_sdk::method]
    pub fn get_user(&self, user_id: arc4::UInt64) -> UserStruct {
        self.read_from_box(user_id)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
