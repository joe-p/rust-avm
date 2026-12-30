#![no_std]

use puya_sdk::{Bytes, assert, block, contract, crypto, global, method, tx, voter};

#[contract(avm_version = 11)]
pub struct Contract;

#[contract]
impl Contract {
    #[method]
    pub fn test_new_ops(&self) {
        assert(crypto::online_stake() != 0);
        assert(crypto::mimc_bn254mp110(Bytes::bzero(32)).to_bool());

        let (_a, _b) = tx::sender().incentive_eligible_maybe();
        let (_c, _d) = tx::sender().last_proposed_maybe();
        let (_e, _f) = tx::sender().last_heartbeat_maybe();

        assert(!block::proposer(0).to_bool());
        assert(block::fees_collected(0) != 0);
        assert(block::bonus(0) != 0);
        assert(block::branch(0).to_bool());
        assert(block::fee_sink(0).to_bool());
        assert(block::protocol(0).to_bool());
        assert(block::txn_counter(0) != 0);
        assert(block::proposer_payout(0) != 0);

        assert(global::payouts_enabled());
        assert(global::payouts_go_online_fee() != 0);
        assert(global::payouts_percent() != 0);
        assert(global::payouts_min_balance() != 0);
        assert(global::payouts_max_balance() != 0);

        let (_g, _h) = voter::balance_offset(0);
        let (_i, _j) = voter::incentive_eligible_offset(0);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
