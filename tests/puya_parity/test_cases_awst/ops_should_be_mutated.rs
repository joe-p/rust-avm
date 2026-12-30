#![no_std]

use puya_sdk::{BoxMap, String, arc4};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub last_valid_round: arc4::UInt64,
}

#[puya_sdk::contract]
pub struct MutableObjectDemo {
    plugins: BoxMap<String, PluginInfo>,
}

#[puya_sdk::contract]
impl MutableObjectDemo {
    #[puya_sdk::method(name = "setPlugin")]
    pub fn set_plugin(&mut self, key: String) {
        self.plugins.set(
            key,
            PluginInfo {
                last_valid_round: arc4::UInt64::from_u64(1),
            },
        );
    }
}
