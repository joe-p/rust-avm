//! Port of Akita `Arc58NfdRegistryMock`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/nfd/auto-renew-mock.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{Address, GlobalState, String, assert};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Arc58NfdRegistryMock",
    state_totals(global_bytes = 2, global_uints = 6, local_bytes = 0, local_uints = 0)
)]
pub struct Arc58NfdRegistryMock {
    #[state(key = "first_name")]
    firstName: GlobalState<String>,
    #[state(key = "first_app")]
    firstApp: GlobalState<u64>,
    #[state(key = "first_enabled")]
    firstEnabled: GlobalState<bool>,
    #[state(key = "second_name")]
    secondName: GlobalState<String>,
    #[state(key = "second_app")]
    secondApp: GlobalState<u64>,
    #[state(key = "second_enabled")]
    secondEnabled: GlobalState<bool>,
    #[state(key = "micro_algo_per_cent")]
    microAlgoPerCent: GlobalState<u64>,
    #[state(key = "least_cents")]
    leastCents: GlobalState<u64>,
}

#[avm_sdk::contract(name = "Arc58NfdRegistryMock")]
impl Arc58NfdRegistryMock {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self) {
        self.firstName.set(String::empty());
        self.firstApp.set(0);
        self.firstEnabled.set(false);
        self.secondName.set(String::empty());
        self.secondApp.set(0);
        self.secondEnabled.set(false);
        self.microAlgoPerCent.set(500);
        self.leastCents.set(500);
    }

    #[avm_sdk::method(name = "setPricing")]
    pub fn set_pricing(&self, microAlgoPerCent: u64, leastCents: u64) {
        self.microAlgoPerCent.set(microAlgoPerCent);
        self.leastCents.set(leastCents);
    }

    #[avm_sdk::method(name = "usdInMicroAlgo")]
    pub fn usd_in_micro_algo(&self, usdCost: u64) -> u64 {
        usdCost * self.microAlgoPerCent.get()
    }

    #[avm_sdk::method(name = "getConstraints")]
    pub fn get_constraints(&self) -> Constraints {
        Constraints {
            segmentPlatformCostInUsd: self.leastCents.get(),
            segmentPlatformCostInAlgo: self.leastCents.get() * self.microAlgoPerCent.get(),
            maxYearsAllowed: 20,
            treasuryAddress: Address::zero(),
            expiredAuctionDuration: 28,
            expiredStartingPrice: 10_000_000,
            maxMintCarryCost: 2_164_600,
        }
    }

    #[avm_sdk::method]
    pub fn configure(&self, slot: u64, name: String, appId: u64, enabled: bool) {
        if slot == 0 {
            self.firstName.set(name);
            self.firstApp.set(appId);
            self.firstEnabled.set(enabled);
        } else {
            assert(slot == 1);
            self.secondName.set(name);
            self.secondApp.set(appId);
            self.secondEnabled.set(enabled);
        }
    }

    #[avm_sdk::method(name = "isValidNfdAppId")]
    pub fn is_valid_nfd_app_id(&self, nfdName: String, nfdAppId: u64) -> bool {
        (self.firstEnabled.get()
            && nfdName == self.firstName.get()
            && nfdAppId == self.firstApp.get())
            || (self.secondEnabled.get()
                && nfdName == self.secondName.get()
                && nfdAppId == self.secondApp.get())
    }
}
