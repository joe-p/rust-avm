#![no_std]

use puya_sdk::{Bytes, TxnType, contract, itxn, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[contract]
pub struct BoolOnly;

#[contract]
impl BoolOnly {
    #[method]
    pub fn set_0_convert(&self, inp: Bytes) -> Bytes {
        inp.set_bit(0, tx::num_app_args() != 0)
    }

    #[method]
    pub fn set_0_compare(&self, inp: Bytes) -> Bytes {
        inp.set_bit(0, tx::num_app_args() > 0)
    }

    #[method]
    pub fn bool_only_properties(&self) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_default_frozen(tx::num_app_args() != 0);
        itxn::field_fee(0);
        itxn::submit();

        itxn::begin();
        itxn::field_type_enum(TxnType::KeyRegistration);
        itxn::field_nonparticipation(true);
        itxn::field_fee(0);
        itxn::submit();
    }
}
