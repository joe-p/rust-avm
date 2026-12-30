#![no_std]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::{Address, AppId, Arc4Codec, AssetId, Bytes, String, TxnType, global, itxn, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

// Minimal compiled HelloWorldContract approval/clear bytecode for deploy_app / arc4_deploy_app.
const HELLO_APPROVAL: &[u8] = puya_macros::base64!("C4EBQw==");
const HELLO_CLEAR: &[u8] = puya_macros::base64!("C4EBQw==");

#[puya_macros::contract]
pub struct InnerTransactions;

#[puya_macros::contract]
impl InnerTransactions {
    #[puya_macros::method]
    pub fn payment(&self) -> u64 {
        AbiPayment::new(tx::sender(), 5000).submit();
        itxn::amount()
    }

    #[puya_macros::method]
    pub fn fungible_asset_create(&self) -> u64 {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_total(100_000_000_000);
        itxn::field_config_asset_decimals(2);
        itxn::field_config_asset_unit_name(Bytes::from_str("RP"));
        itxn::field_config_asset_name(Bytes::from_str("Royalty Points"));
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_asset_id().0
    }

    #[puya_macros::method]
    pub fn non_fungible_asset_create(&self) -> u64 {
        let app_addr = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_total(100);
        itxn::field_config_asset_decimals(2);
        itxn::field_config_asset_unit_name(Bytes::from_str("ML"));
        itxn::field_config_asset_name(Bytes::from_str("Mona Lisa"));
        itxn::field_config_asset_url(Bytes::from_str("https://link_to_ipfs/Mona_Lisa"));
        itxn::field_config_asset_manager(app_addr);
        itxn::field_config_asset_reserve(app_addr);
        itxn::field_config_asset_freeze(app_addr);
        itxn::field_config_asset_clawback(app_addr);
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_asset_id().0
    }

    #[puya_macros::method]
    pub fn asset_opt_in(&self, asset: AssetId) {
        AbiAssetTransfer::new(asset, global::current_application_address(), 0).submit();
    }

    #[puya_macros::method]
    pub fn asset_transfer(&self, asset: AssetId, receiver: Address, amount: u64) {
        AbiAssetTransfer::new(asset, receiver, amount).submit();
    }

    #[puya_macros::method]
    pub fn asset_freeze(&self, acct_to_be_frozen: Address, asset: AssetId) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetFreeze);
        itxn::field_freeze_asset_account(acct_to_be_frozen);
        itxn::field_freeze_asset(asset);
        itxn::field_freeze_asset_frozen(true);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_macros::method]
    pub fn asset_revoke(&self, asset: AssetId, account_to_be_revoked: Address, amount: u64) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_xfer_asset(asset);
        itxn::field_asset_sender(account_to_be_revoked);
        itxn::field_asset_amount(amount);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_macros::method]
    pub fn asset_config(&self, asset: AssetId) {
        let app_addr = global::current_application_address();
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset(asset);
        itxn::field_config_asset_manager(app_addr);
        itxn::field_config_asset_reserve(app_addr);
        itxn::field_config_asset_freeze(tx::sender());
        itxn::field_config_asset_clawback(tx::sender());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_macros::method]
    pub fn asset_delete(&self, asset: AssetId) {
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset(asset);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_macros::method]
    pub fn multi_inner_txns(&self, app_id: AppId) -> (u64, String) {
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_amount(5000);
        itxn::field_receiver(tx::sender());
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app_id);
        itxn::field_application_args(puya_sdk::arc4::method_selector(<DevportalInnerTransactionsAbiMarker as DevportalInnerTransactionsAbi>::hello));
        itxn::field_application_args(String::from_str("World").arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
        let amount = itxn::group_amount(0);
        let res = arc4::abi_return::<String>();
        (amount, res)
    }

    #[puya_macros::method]
    pub fn deploy_app(&self) -> u64 {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(Bytes::from_slice(HELLO_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(HELLO_CLEAR));
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id().0
    }

    #[puya_macros::method]
    pub fn arc4_deploy_app(&self) -> u64 {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_approval_program_pages(Bytes::from_slice(HELLO_APPROVAL));
        itxn::field_clear_state_program_pages(Bytes::from_slice(HELLO_CLEAR));
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_application_id().0
    }

    #[puya_macros::method]
    pub fn noop_app_call(&self, app_id: AppId) -> (String, String) {
        let first = __puya_client_DevportalInnerTransactionsAbi::hello(app_id, String::from_str("World"))
            .submit_ret();
        let second = __puya_client_DevportalInnerTransactionsAbi::hello(app_id, String::from_str("again"))
            .submit_ret();
        (first, second)
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait DevportalInnerTransactionsAbi {
    #[puya_sdk::method(name = "hello")]
    fn hello(&self, arg0: puya_sdk::String) -> puya_sdk::String;
}

#[allow(dead_code, non_camel_case_types)]
struct DevportalInnerTransactionsAbiMarker;
impl DevportalInnerTransactionsAbi for DevportalInnerTransactionsAbiMarker {}

