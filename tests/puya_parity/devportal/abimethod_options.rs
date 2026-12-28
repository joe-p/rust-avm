#![no_std]

use avm_sdk::arc4;
use avm_sdk::{
    Address, AppId, AssetId, GlobalState, LocalState, OnCompletion, contract, global, init, method,
    tx,
};

#[contract]
pub struct AbiMethodOptions {
    pub governor: GlobalState<Address>,
    pub fee_asset: GlobalState<AssetId>,
    pub join_event_count: GlobalState<u64>,
    pub leave_event_count: GlobalState<u64>,
    pub joined_round: LocalState<u64>,
}

#[contract]
impl AbiMethodOptions {
    #[init]
    pub fn init(&mut self) {
        self.join_event_count.set(0);
        self.leave_event_count.set(0);
    }

    #[method(create = "require")]
    pub fn create(&self, governor: Address, fee_asset: AssetId) {
        self.governor.set(governor);
        self.fee_asset.set(fee_asset);
    }

    #[method]
    pub fn public_governor_getter(&self) -> Address {
        self.governor.get()
    }

    #[method(name = "ping")]
    pub fn long_internal_name(&self) -> arc4::String {
        arc4::String::from_str("ping")
    }

    #[method(readonly = true)]
    pub fn get_join_event_count(&self) -> u64 {
        self.join_event_count.get()
    }

    #[method(default_args(
        fee_asset = "global:fee_asset",
        expected_join_event_count = "method:get_join_event_count"
    ))]
    pub fn admin_action(&self, fee_asset: AssetId, expected_join_event_count: u64) {
        avm_sdk::assert(tx::sender() == self.governor.get());
        if fee_asset != self.fee_asset.get() {
            return;
        }
        avm_sdk::assert(expected_join_event_count == self.join_event_count.get());
    }

    #[method(resource_encoding = "index")]
    pub fn eligible_balance(&self, asset: AssetId, app: AppId, account: Address) -> u64 {
        avm_sdk::assert(account.is_opted_in_app(app));
        avm_sdk::assert(account.is_opted_in_asset(asset));
        asset.balance(account)
    }

    #[method(allow_actions = ["NoOp", "OptIn"])]
    pub fn join(&self) {
        avm_sdk::assert(tx::sender().is_opted_in_asset(self.fee_asset.get()));
        if tx::on_completion() == OnCompletion::OptIn as u64 {
            self.join_event_count.set(self.join_event_count.get() + 1);
            self.joined_round.set(tx::sender(), global::round());
        }
    }

    #[method(allow_actions = ["CloseOut"])]
    pub fn opt_out(&self) {
        self.leave_event_count.set(self.leave_event_count.get() + 1);
    }

    #[method(allow_actions = ["DeleteApplication"])]
    pub fn shut_down(&self) {
        avm_sdk::assert(tx::sender() == self.governor.get());
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
