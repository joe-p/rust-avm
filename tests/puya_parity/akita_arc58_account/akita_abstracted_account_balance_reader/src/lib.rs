//! Port of Akita's `AbstractedAccountBalanceReader`
//! (`arc58/account/balance-reader.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::{Address, AppId, AssetId, DynamicArray, GlobalState, intrinsics};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "AbstractedAccountBalanceReader",
)]
pub struct AbstractedAccountBalanceReader {
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<AppId>,
}

#[puya_sdk::contract(name = "AbstractedAccountBalanceReader")]
impl AbstractedAccountBalanceReader {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, akitaDAO: u64) {
        self.akita_dao.set(AppId(akitaDAO));
    }

    #[puya_sdk::method(name = "balance", readonly)]
    pub fn balance(&self, address: Address, assets: DynamicArray<u64>) -> DynamicArray<u64> {
        let mut amounts = DynamicArray::<u64>::new();
        let mut i = 0u64;
        while i < assets.len() {
            let mut amount = 0u64;
            let asset_id = assets.get(i);

            if asset_id == 0 {
                // not `address.balance`: that read fails for an address that holds nothing.
                amount = intrinsics::acct_params_balance(address).0;
            } else {
                let (holding_amount, opted_in) =
                    intrinsics::asset_holding_balance(address, AssetId(asset_id));
                if opted_in {
                    amount = holding_amount;
                }
            }

            let staking_app = get_akita_app_staking(self.akita_dao.value().0);
            let (hard, lock): (u64, u64) =
                AbiCall::new(AppId(staking_app), SELECTOR_STAKING_GET_ESCROW_INFO)
                    .args((address, asset_id))
                    .submit_ret::<(u64, u64)>();

            amounts.push(amount + hard + lock);
            i += 1;
        }
        amounts
    }
}
