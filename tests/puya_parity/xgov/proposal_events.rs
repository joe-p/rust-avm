//! ARC-28 events emitted by the Proposal contract
//! (`tests/references/xgov-beta-sc/smart_contracts/common/abi_types.py`).

#![allow(dead_code)]

use avm_sdk::Address;

/// The Proposal has been opened.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Opened {
    pub funding_type: u8,
    pub requested_amount: u64,
    pub category: u8,
    pub round: u64,
}

/// The Proposal has been submitted for voting.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Submitted {
    pub vote_opening: u64,
    pub vote_closing: u64,
    pub quorum_voters: u32,
    pub weighted_quorum_votes: u32,
    pub round: u64,
}

/// A vote has been cast on the Proposal.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Vote {
    pub xgov: Address,
    pub approvals: u32,
    pub rejections: u32,
    pub nulls: u32,
    pub boycotted: bool,
    pub total_voters: u32,
    pub total_boycott: u32,
    pub total_approvals: u32,
    pub total_rejections: u32,
    pub total_nulls: u32,
    pub round: u64,
}

/// The vote has been scrutinized.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Scrutiny {
    pub approved: bool,
    pub plebiscite: bool,
    pub round: u64,
}

/// The xGov Council has reviewed the Proposal.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Review {
    pub veto: bool,
    pub round: u64,
}
