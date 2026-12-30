#![no_std]

use puya_sdk::{GlobalMap, arc4};

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: arc4::String,
    pub score: arc4::UInt64,
}

#[puya_sdk::contract(state_totals(global_uints = 16, global_bytes = 16))]
pub struct GlobalStorageMap {
    scores: GlobalMap<arc4::String, u64>,
    #[state(key_prefix = "profile")]
    profiles: GlobalMap<u64, Profile>,
}

#[puya_sdk::contract]
impl GlobalStorageMap {
    #[puya_sdk::method]
    pub fn get_score(&self, name: arc4::String) -> u64 {
        self.scores.get(name)
    }

    #[puya_sdk::method]
    pub fn get_score_or_default(&self, name: arc4::String) -> u64 {
        self.scores.get_or(name, 0)
    }

    #[puya_sdk::method]
    pub fn maybe_score(&self, name: arc4::String) -> (u64, bool) {
        self.scores.maybe(name)
    }

    #[puya_sdk::method]
    pub fn has_profile(&self, user_id: u64) -> bool {
        self.profiles.contains(user_id)
    }

    #[puya_sdk::method]
    pub fn set_score(&self, name: arc4::String, score: u64) {
        self.scores.set(name, score);
    }

    #[puya_sdk::method]
    pub fn set_profile(&self, user_id: u64, profile: Profile) {
        self.profiles.set(user_id, profile);
    }

    #[puya_sdk::method]
    pub fn delete_score(&self, name: arc4::String) {
        self.scores.delete(name);
    }

    #[puya_sdk::method]
    pub fn get_slot_proxy(&self, name: arc4::String) -> u64 {
        let slot = self.scores.state(name);
        slot.value()
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
