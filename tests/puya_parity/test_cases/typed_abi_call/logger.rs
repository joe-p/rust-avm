#![no_std]

use avm_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, DynamicBytes, String, UInt512, arc4, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LogMessage {
    pub level: u64,
    pub message: String,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct LogStruct {
    pub level: arc4::UInt64,
    pub message: arc4::String,
}

#[avm_macros::contract]
pub struct Logger;

#[avm_macros::contract]
impl Logger {
    #[avm_macros::method]
    pub fn is_a_b(&self, a: Bytes, b: Bytes) {
        avm_sdk::assert(a == Bytes::from_str("a"));
        avm_sdk::assert(b == Bytes::from_str("b"));
    }

    #[avm_macros::method]
    pub fn echo(&self, value: arc4::String) -> arc4::String {
        arc4::String::from_native(String::from_str("echo: ").concat(value.native()))
    }

    #[avm_macros::method]
    pub fn no_args(&self) -> u64 {
        42
    }

    #[avm_macros::method(name = "log")]
    pub fn log_uint64(&self, value: arc4::UInt64) {
        avm_sdk::log(value.as_bytes());
    }

    #[avm_macros::method(name = "log")]
    pub fn log_uint512(&self, value: arc4::UInt512) {
        avm_sdk::log(value.as_bytes());
    }

    #[avm_macros::method(name = "log")]
    pub fn log_string(&self, value: arc4::String) {
        avm_sdk::log(value.native().as_bytes());
    }

    #[avm_macros::method(name = "log")]
    pub fn log_bool(&self, value: arc4::Bool) {
        avm_sdk::log(if value.native() {
            Bytes::from_str("True")
        } else {
            Bytes::from_str("False")
        });
    }

    #[avm_macros::method(name = "log")]
    pub fn log_bytes(&self, value: DynamicBytes) {
        avm_sdk::log(value.native());
    }

    #[avm_macros::method(name = "log")]
    pub fn log_asset_account_app(&self, asset: AssetId, account: Address, app: AppId) {
        avm_sdk::log_many!(asset.name(), account.as_bytes(), app.address().as_bytes());
    }

    #[avm_macros::method(name = "log")]
    pub fn log_address(&self, address: Address) {
        avm_sdk::log(address.as_bytes());
    }

    #[avm_macros::method]
    pub fn echo_native_string(&self, value: String) -> String {
        String::from_str("echo: ").concat(value)
    }

    #[avm_macros::method]
    pub fn echo_native_bytes(&self, value: Bytes) -> Bytes {
        Bytes::from_str("echo: ").concat(value)
    }

    #[avm_macros::method]
    pub fn echo_native_uint64(&self, value: u64) -> u64 {
        value + 1
    }

    #[avm_macros::method]
    pub fn echo_native_biguint(&self, value: UInt512) -> UInt512 {
        value + UInt512::from_u64(1)
    }

    #[avm_macros::method(resource_encoding = "index")]
    pub fn echo_resource_by_index(
        &self,
        asset: AssetId,
        app: AppId,
        acc: Address,
    ) -> (AssetId, AppId, Address) {
        let asset_idx = tx::app_arg(1).as_u64();
        avm_sdk::assert(asset == tx::assets(asset_idx));
        let app_idx = tx::app_arg(2).as_u64();
        avm_sdk::assert(app == tx::applications(app_idx));
        let acc_idx = tx::app_arg(3).as_u64();
        avm_sdk::assert(acc == tx::accounts(acc_idx));
        (asset, app, acc)
    }

    #[avm_macros::method(resource_encoding = "value")]
    pub fn echo_resource_by_value(
        &self,
        asset: AssetId,
        app: AppId,
        acc: Address,
    ) -> (AssetId, AppId, Address) {
        let asset_id = tx::app_arg(1).as_u64();
        avm_sdk::assert(asset.0 == asset_id);
        let app_id = tx::app_arg(2).as_u64();
        avm_sdk::assert(app.0 == app_id);
        let address = tx::app_arg(3);
        avm_sdk::assert(acc.as_bytes() == address);
        (asset, app, acc)
    }

    #[avm_macros::method]
    pub fn echo_native_tuple(
        &self,
        s: String,
        b: Bytes,
        u: u64,
        bu: UInt512,
    ) -> (String, Bytes, u64, UInt512) {
        (
            String::from_str("echo: ").concat(s),
            Bytes::from_str("echo: ").concat(b),
            u + 1,
            bu + UInt512::from_u64(1),
        )
    }

    #[avm_macros::method]
    pub fn echo_nested_tuple(
        &self,
        tuple_of_tuples: ((String, arc4::String), (u64, arc4::UInt64, Bytes)),
    ) -> ((String, arc4::String), (u64, arc4::UInt64, Bytes)) {
        let ((string, arc4_string), (u64_v, arc4_u64, bytez)) = tuple_of_tuples;
        (
            (
                String::from_str("echo: ").concat(string),
                arc4::String::from_native(String::from_str("echo: ").concat(arc4_string.native())),
            ),
            (
                u64_v + 1,
                arc4::UInt64::from_u64(arc4_u64.as_u64() + 1),
                Bytes::from_str("echo: ").concat(bytez),
            ),
        )
    }

    #[avm_macros::method]
    #[allow(clippy::too_many_arguments)]
    pub fn return_args_after_14th(
        &self,
        _a1: arc4::UInt64,
        _a2: arc4::UInt64,
        _a3: arc4::UInt64,
        _a4: arc4::UInt64,
        _a5: arc4::UInt64,
        _a6: arc4::UInt64,
        _a7: arc4::UInt64,
        _a8: arc4::UInt64,
        _a9: arc4::UInt64,
        _a10: arc4::UInt64,
        _a11: arc4::UInt64,
        _a12: arc4::UInt64,
        _a13: arc4::UInt64,
        _a14: arc4::UInt64,
        a15: arc4::UInt8,
        a16: arc4::UInt8,
        a17: arc4::UInt8,
        a18: arc4::UInt8,
        a19: (arc4::UInt8, arc4::UInt8, arc4::UInt8, arc4::UInt8),
        a20: arc4::UInt8,
    ) -> DynamicBytes {
        let last_arg = (a15, a16, a17, a18, a19, a20).arc4_encode();
        avm_sdk::assert(tx::app_arg(15) == last_arg);
        DynamicBytes::new(last_arg)
    }

    #[avm_macros::method]
    pub fn logs_are_equal(&self, log_1: LogMessage, log_2: LogMessage) -> bool {
        log_1 == log_2
    }

    #[avm_macros::method]
    pub fn echo_log_struct(&self, log: LogStruct) -> LogStruct {
        log
    }
}
