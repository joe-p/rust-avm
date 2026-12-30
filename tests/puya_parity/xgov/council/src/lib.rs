//! Port of xgov-beta-sc's `Council`
//! (`tests/references/xgov-beta-sc/smart_contracts/council/contract.py`).

#![no_std]

use avm_sdk::arc4::AbiCall;
use avm_sdk::{Address, AppId, BoxMap, Bytes, DynamicArray, GlobalState, assert, intrinsics, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "Council",
    key_type = "AVMBytes",
    state_totals(global_bytes = 0, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct Council {
    #[state(key = "registry_app_id")]
    registry_app_id: GlobalState<u64>,
    #[state(key = "member_count")]
    member_count: GlobalState<u64>,
    #[state(key_prefix = "M", value_type = "byte[0]")]
    members: BoxMap<Address, Empty>,
    #[state(key_prefix = "V")]
    votes: BoxMap<u64, CouncilVotingBox>,
}

#[avm_sdk::contract(name = "Council")]
impl Council {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        // Preconditions (matching contract.py __init__ schema assertions).
        assert(tx::global_num_byte_slice() == COUNCIL_GLOBAL_BYTES);
        assert(tx::global_num_uint() == COUNCIL_GLOBAL_UINTS);
        assert(tx::local_num_byte_slice() == LOCAL_BYTES);
        assert(tx::local_num_uint() == LOCAL_UINTS);

        self.registry_app_id.set(0);
        self.member_count.set(0);
    }

    fn get_bytes_from_registry_config(&self, global_state_key: &[u8]) -> Bytes {
        registry_bytes(self.registry_app_id.get(), global_state_key)
    }

    fn is_manager(&self) -> bool {
        tx::sender()
            == Address::from_bytes(self.get_bytes_from_registry_config(GS_KEY_XGOV_MANAGER))
    }

    fn is_committee_manager(&self) -> bool {
        tx::sender()
            == Address::from_bytes(self.get_bytes_from_registry_config(GS_KEY_COMMITTEE_MANAGER))
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, registry_id: u64) {
        assert(registry_id > 0);
        self.registry_app_id.set(registry_id);
        self.member_count.set(0);
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update_council(&self) {
        assert(self.is_manager());
    }

    #[avm_sdk::method]
    pub fn add_member(&self, address: Address) {
        assert(self.is_committee_manager());
        assert(!self.members.contains(address));
        self.members.set(address, Empty::zero());
        self.member_count.set(self.member_count.value() + 1);
    }

    #[avm_sdk::method]
    pub fn remove_member(&self, address: Address) {
        assert(self.is_committee_manager());
        assert(self.members.contains(address));
        let _ = self.members.delete(address);
        self.member_count.set(self.member_count.value() - 1);
    }

    #[avm_sdk::method]
    pub fn vote(&self, proposal_id: u64, block: bool) {
        assert(self.members.contains(tx::sender()));

        if !self.votes.exists(proposal_id) {
            // no error handling needed here: invalid proposal ID fails the inner call
            AbiCall::new(
                AppId(self.registry_app_id.get()),
                IS_PROPOSAL_SELECTOR,
            )
            .args((proposal_id,))
            .submit();

            let (status, exists) =
                intrinsics::app_global_get_ex_u64(proposal_id, Bytes::from_slice(GS_KEY_STATUS));
            assert(exists);
            assert(status == STATUS_APPROVED);

            let mut votes = DynamicArray::<CouncilVote>::new();
            votes.push(CouncilVote {
                address: tx::sender(),
                block,
            });
            self.votes.set(proposal_id, votes);
        } else {
            let half_plus_one = (self.member_count.value() / 2) + 1;
            let mut approvals: u64 = if block { 0 } else { 1 };
            let mut rejections: u64 = if block { 1 } else { 0 };

            let existing = self.votes.get(proposal_id);
            let len = existing.len();
            let mut i = 0u64;
            while i < len {
                let cast = existing.get(i);
                assert(tx::sender() != cast.address);
                if cast.block {
                    rejections += 1;
                } else {
                    approvals += 1;
                }
                i += 1;
            }

            let mut votes = existing;
            votes.push(CouncilVote {
                address: tx::sender(),
                block,
            });
            self.votes.set(proposal_id, votes);

            if approvals >= half_plus_one || rejections >= half_plus_one {
                // this will allow the proposal to be reviewed
                let block_result = rejections >= half_plus_one;
                AbiCall::new(AppId(proposal_id), REVIEW_SELECTOR)
                    .args((block_result,))
                    .submit();
                let _ = self.votes.delete(proposal_id);
            }
        }
    }

    #[avm_sdk::method]
    pub fn op_up(&self) {}
}
