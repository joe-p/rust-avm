//! Port of Akita `Arc58NfdRegistryMock`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/nfd/auto-renew-mock.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::{Address, GlobalState, String, assert};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Arc58NfdRegistryMock",
)]
pub struct Arc58NfdRegistryMock {
    #[state(name = "firstName")]
    first_name: GlobalState<String>,
    #[state(name = "firstApp")]
    first_app: GlobalState<u64>,
    #[state(name = "firstEnabled")]
    first_enabled: GlobalState<bool>,
    #[state(name = "secondName")]
    second_name: GlobalState<String>,
    #[state(name = "secondApp")]
    second_app: GlobalState<u64>,
    #[state(name = "secondEnabled")]
    second_enabled: GlobalState<bool>,
    #[state(name = "microAlgoPerCent")]
    micro_algo_per_cent: GlobalState<u64>,
    #[state(name = "leastCents")]
    least_cents: GlobalState<u64>,
}

#[puya_sdk::contract(name = "Arc58NfdRegistryMock")]
impl Arc58NfdRegistryMock {
    #[puya_sdk::method(create = "require")]
    pub fn create(&self) {
        self.first_name.set(String::empty());
        self.first_app.set(0);
        self.first_enabled.set(false);
        self.second_name.set(String::empty());
        self.second_app.set(0);
        self.second_enabled.set(false);
        self.micro_algo_per_cent.set(500);
        self.least_cents.set(500);
    }

    #[puya_sdk::method(name = "setPricing")]
    pub fn set_pricing(&self, microAlgoPerCent: u64, leastCents: u64) {
        self.micro_algo_per_cent.set(microAlgoPerCent);
        self.least_cents.set(leastCents);
    }

    #[puya_sdk::method(name = "usdInMicroAlgo")]
    pub fn usd_in_micro_algo(&self, usdCost: u64) -> u64 {
        usdCost * self.micro_algo_per_cent.get()
    }

    #[puya_sdk::method(name = "getConstraints")]
    pub fn get_constraints(&self) -> Constraints {
        Constraints {
            segmentPlatformCostInUsd: self.least_cents.get(),
            segmentPlatformCostInAlgo: self.least_cents.get() * self.micro_algo_per_cent.get(),
            maxYearsAllowed: 20,
            treasuryAddress: Address::zero(),
            expiredAuctionDuration: 28,
            expiredStartingPrice: 10_000_000,
            maxMintCarryCost: 2_164_600,
        }
    }

    #[puya_sdk::method]
    pub fn configure(&self, slot: u64, name: String, appId: u64, enabled: bool) {
        if slot == 0 {
            self.first_name.set(name);
            self.first_app.set(appId);
            self.first_enabled.set(enabled);
        } else {
            assert(slot == 1);
            self.second_name.set(name);
            self.second_app.set(appId);
            self.second_enabled.set(enabled);
        }
    }

    #[puya_sdk::method(name = "isValidNfdAppId")]
    pub fn is_valid_nfd_app_id(&self, nfdName: String, nfdAppId: u64) -> bool {
        (self.first_enabled.get()
            && nfdName == self.first_name.get()
            && nfdAppId == self.first_app.get())
            || (self.second_enabled.get()
                && nfdName == self.second_name.get()
                && nfdAppId == self.second_app.get())
    }
}
