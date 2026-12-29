//! ARC-28 events emitted by the xGov Registry
//! (`tests/references/xgov-beta-sc/smart_contracts/common/abi_types.py`).

#![allow(dead_code)]

use crate::common::Bytes32;
use avm_sdk::Address;

/// An xGov subscribed (either through self-onboarding or managed onboarding).
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovSubscribed {
    pub xgov: Address,
    pub delegate: Address,
    pub round: u64,
}

/// An xGov unsubscribed (either through self-onboarding or managed onboarding).
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct XGovUnsubscribed {
    pub xgov: Address,
    pub round: u64,
}

/// A Proposer subscribed.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ProposerSubscribed {
    pub proposer: Address,
    pub round: u64,
}

/// A Proposer KYC status update.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct ProposerKYC {
    pub proposer: Address,
    pub valid_kyc: bool,
    pub round: u64,
}

/// A new xGov Committee has been elected.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NewCommittee {
    pub committee_id: Bytes32,
    pub size: u32,
    pub votes: u32,
    pub round: u64,
}

/// A new Proposal has been opened.
#[avm_sdk::event]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct NewProposal {
    pub proposal_id: u64,
    pub proposer: Address,
    pub round: u64,
}
