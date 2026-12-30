//! Port of Akita's `AkitaDAOPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/dao/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{Address, AppId, Array, Bytes, FixedBytes, GlobalState, String};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaDAOPlugin",
    state_totals(global_bytes = 0, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaDAOPlugin {
    #[state(key = "dao_id")]
    daoAppID: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "AkitaDAOPlugin")]
impl AkitaDAOPlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, daoAppID: u64) {
        self.daoAppID.set(AppId(daoAppID));
    }

    #[avm_sdk::method]
    pub fn setup(&self, wallet: u64, rekeyBack: bool, nickname: String, salt: FixedBytes<32>) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let _: u64 = app_call_ret::<_, u64>(
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_SETUP,
            (nickname, salt),
        );
    }

    #[avm_sdk::method]
    pub fn newProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        cid: FixedBytes<36>,
        actions: Array<(u8, Bytes)>,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();

        let costs: ProposalCostInfo = app_call_ret::<_, ProposalCostInfo>(
            true,
            sender,
            dao,
            false,
            Address::zero(),
            SEL_DAO_PROPOSAL_COST,
            (actions,),
        );
        let total = costs.0;

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        emit_payment(true, sender, dao.address(), total);
        emit_app_call(
            false,
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_NEW_PROPOSAL,
            (cid, actions),
        );
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn editProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        cid: FixedBytes<36>,
        actions: Array<(u8, Bytes)>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();

        let proposal: ProposalDetails = app_call_ret::<_, ProposalDetails>(
            true,
            sender,
            dao,
            false,
            Address::zero(),
            SEL_DAO_GET_PROPOSAL,
            (id,),
        );
        let status = proposal.0;
        let feesPaid = proposal.6;

        avm_sdk::logged_assert!(status == PROPOSAL_STATUS_DRAFT, "errIpst");

        let costs: ProposalCostInfo = app_call_ret::<_, ProposalCostInfo>(
            true,
            sender,
            dao,
            false,
            Address::zero(),
            SEL_DAO_PROPOSAL_COST,
            (actions,),
        );
        let total = costs.0;
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));

        if feesPaid < total {
            emit_payment(true, sender, dao.address(), total - feesPaid);
            emit_app_call(
                false,
                true,
                sender,
                dao,
                true,
                rekeyTo,
                SEL_DAO_EDIT_PROPOSAL_WITH_PAYMENT,
                (id, cid, actions),
            );
            submit_inner();
        } else {
            app_call_void(
                true,
                sender,
                dao,
                true,
                rekeyTo,
                SEL_DAO_EDIT_PROPOSAL,
                (id, cid, actions),
            );
        }
    }

    #[avm_sdk::method]
    pub fn submitProposal(&self, wallet: u64, rekeyBack: bool, proposalID: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_SUBMIT_PROPOSAL,
            (proposalID,),
        );
    }

    #[avm_sdk::method]
    pub fn voteProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        proposalID: u64,
        vote: u8,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();

        let participation: GovernanceParticipation = app_call_ret::<_, GovernanceParticipation>(
            true,
            sender,
            dao,
            false,
            Address::zero(),
            SEL_DAO_GET_GOVERNANCE_PARTICIPATION,
            (sender,),
        );
        let votes = participation.2;

        let amount = if votes == 0 {
            DAO_PROPOSAL_VOTES_MBR + DAO_PARTICIPATION_MBR
        } else {
            DAO_PROPOSAL_VOTES_MBR
        };

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        emit_payment(true, sender, dao.address(), amount);
        emit_app_call(
            false,
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_VOTE_PROPOSAL,
            (proposalID, vote),
        );
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn finalizeProposal(&self, wallet: u64, rekeyBack: bool, proposalID: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_FINALIZE_PROPOSAL,
            (proposalID,),
        );
    }

    #[avm_sdk::method]
    pub fn executeProposal(&self, wallet: u64, rekeyBack: bool, proposalID: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_EXECUTE_PROPOSAL,
            (proposalID,),
        );
    }

    #[avm_sdk::method]
    pub fn deleteProposal(&self, wallet: u64, rekeyBack: bool, proposalID: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_DELETE_PROPOSAL,
            (proposalID,),
        );
    }

    #[avm_sdk::method]
    pub fn cancelProposal(&self, wallet: u64, rekeyBack: bool, proposalID: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        let dao = self.daoAppID.value();
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            dao,
            true,
            rekeyTo,
            SEL_DAO_CANCEL_PROPOSAL,
            (proposalID,),
        );
    }
}
