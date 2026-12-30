#![no_std]

use puya_sdk::{
    Bytes, OpUpFeeSource, contract, crypto, ensure_budget, ensure_budget_with_fee_source, method,
};

#[contract]
pub struct OpBudget;

#[contract]
impl OpBudget {
    #[method]
    pub fn many_hashes(&self, seed: Bytes, rounds: u64) -> Bytes {
        ensure_budget(rounds * 40 + 100);
        let mut digest = seed;
        let mut i = 0u64;
        while i < rounds {
            digest = crypto::sha256(digest);
            i += 1;
        }
        digest
    }

    #[method]
    pub fn many_hashes_group_credit(&self, seed: Bytes, rounds: u64) -> Bytes {
        ensure_budget_with_fee_source(rounds * 40 + 100, OpUpFeeSource::GroupCredit);
        let mut digest = seed;
        let mut i = 0u64;
        while i < rounds {
            digest = crypto::sha256(digest);
            i += 1;
        }
        digest
    }

    #[method]
    pub fn many_hashes_app_pays(&self, seed: Bytes, rounds: u64) -> Bytes {
        ensure_budget_with_fee_source(rounds * 40 + 100, OpUpFeeSource::AppAccount);
        let mut digest = seed;
        let mut i = 0u64;
        while i < rounds {
            digest = crypto::sha256(digest);
            i += 1;
        }
        digest
    }

    #[method]
    pub fn many_hashes_any(&self, seed: Bytes, rounds: u64) -> Bytes {
        ensure_budget_with_fee_source(rounds * 40 + 100, OpUpFeeSource::Any);
        let mut digest = seed;
        let mut i = 0u64;
        while i < rounds {
            digest = crypto::sha256(digest);
            i += 1;
        }
        digest
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
