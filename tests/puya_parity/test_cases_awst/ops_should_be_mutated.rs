#![no_std]

use avm_sdk::{BoxMap, String, arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub last_valid_round: arc4::UInt64,
}

#[avm_sdk::contract]
pub struct MutableObjectDemo {
    #[state(key_prefix = "plugins")]
    plugins: BoxMap<String, PluginInfo>,
}

#[avm_sdk::contract]
impl MutableObjectDemo {
    #[avm_sdk::method(name = "setPlugin")]
    pub fn set_plugin(&mut self, key: String) {
        self.plugins.set(
            key,
            PluginInfo {
                last_valid_round: arc4::UInt64::from_u64(1),
            },
        );
    }
}
