//! Port of Akita's `GuildPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/guild/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case, unused_variables)]

use avm_sdk::{Address, AppId, Array, Bytes, FixedBytes, GlobalState, String, intrinsics, selector};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

type GuildProposalAction = (u8, Bytes);
type GuildProposalCost = (u64, u64, u64, u64, u64, u64, u64, u64, u64);
type GuildProposalInfo = (
    u8,
    FixedBytes<36>,
    Address,
    Address,
    Address,
    u64,
    u64,
    u64,
    u64,
    u64,
    Array<GuildProposalAction>,
);

const COST_SEL: &[u8; 4] = &[0x48, 0x7c, 0x4d, 0x4e];
const NEWGUILD_SEL: &[u8; 4] = &[0xed, 0x2b, 0x3f, 0xba];
const CONSENSUSCONFIGURATIONMBR_SEL: &[u8; 4] = &[0x97, 0x88, 0x1e, 0x21];
const CONFIGURECONSENSUS_SEL: &[u8; 4] = &[0x50, 0x81, 0xf7, 0x93];
const SETUPCOST_SEL: &[u8; 4] = &[0x96, 0x99, 0xd1, 0x08];
const SETUP_SEL: &[u8; 4] = &[0xf8, 0xe1, 0x40, 0xaa];
const PROPOSALCOST_SEL: &[u8; 4] = &[0xb5, 0x6a, 0x64, 0xa4];
const NEWPROPOSAL_SEL: &[u8; 4] = &[0x34, 0x95, 0x78, 0x1a];
const NEWPROPOSALWITHFEEASSET_SEL: &[u8; 4] = &[0xb3, 0xcd, 0xc2, 0x26];
const GETPROPOSAL_SEL: &[u8; 4] = &[0x80, 0x9d, 0x9e, 0x95];
const EDITPROPOSALWITHFEEASSET_SEL: &[u8; 4] = &[0xb4, 0xf7, 0xde, 0x0d];
const EDITPROPOSALWITHPAYMENT_SEL: &[u8; 4] = &[0x88, 0x09, 0x50, 0xf9];
const EDITPROPOSAL_SEL: &[u8; 4] = &[0xd0, 0x46, 0xfb, 0x71];
const DELETEPROPOSAL_SEL: &[u8; 4] = &[0x28, 0xf8, 0x01, 0x54];
const SUBMITPROPOSAL_SEL: &[u8; 4] = &[0xa9, 0xe1, 0xf5, 0x7b];
const VOTECOST_SEL: &[u8; 4] = &[0x8b, 0x5f, 0x86, 0xe0];
const VOTEPROPOSAL_SEL: &[u8; 4] = &[0x37, 0x69, 0x98, 0x9f];
const FINALIZEPROPOSAL_SEL: &[u8; 4] = &[0x62, 0xce, 0x9b, 0x5b];
const CLEANUPPROPOSALCONSENSUS_SEL: &[u8; 4] = &[0xb5, 0x7a, 0x1e, 0xcd];
const CANCELPROPOSAL_SEL: &[u8; 4] = &[0xbf, 0xb5, 0x24, 0x8f];
const EXECUTEPROPOSAL_SEL: &[u8; 4] = &[0xf1, 0xff, 0x28, 0xaa];
const SWEEP_SEL: &[u8; 4] = &[0xbc, 0x0d, 0x58, 0xa7];
const SETPROPOSALSETTINGS_SEL: &[u8; 4] = &[0xce, 0x73, 0x14, 0x7b];
const SETPROPOSALACTIONLIMIT_SEL: &[u8; 4] = &[0x78, 0xb6, 0x43, 0xe8];
const SETCONSENSUSACTIONSETTINGS_SEL: &[u8; 4] = &[0x23, 0x6c, 0xb1, 0xbb];
const FEEASSETCOST_SEL: &[u8; 4] = &[0x92, 0x45, 0x80, 0x16];
const SETFEEASSET_SEL: &[u8; 4] = &[0x07, 0x09, 0xdb, 0xb2];
const LOCKPLUGINSET_SEL: &[u8; 4] = &[0x40, 0x98, 0x8c, 0xb9];
const PARTIALLYINITIALIZE_SEL: &[u8; 4] = &[0x53, 0xc4, 0x75, 0x66];
const INITIALIZE_SEL: &[u8; 4] = &[0xfd, 0x2c, 0x93, 0xcd];
const USEPLUGIN_SEL: &[u8; 4] = &[0xc1, 0xd6, 0x56, 0x50];

const _: &[u8; 4] = selector!("cost(string)uint64");

#[avm_sdk::contract]
pub struct GuildPlugin {
    #[state(key = "factory")]
    factory: GlobalState<u64>,
    #[state(key = "guild")]
    guild: GlobalState<u64>,
}

#[avm_sdk::contract]
impl GuildPlugin {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, factory: u64, guild: u64) {
        avm_sdk::logged_assert!(factory > 0, "errGnff");
        if guild > 0 {
            avm_sdk::logged_assert!(
                AppId(guild).creator() == AppId(factory).address(),
                "errGnff"
            );
        }
        self.factory.set(factory);
        self.guild.set(guild);
    }

    fn requireGuild(&self, guild: u64) {
        avm_sdk::logged_assert!(guild != 0, "errGnff");
        if self.guild.get() > 0 {
            avm_sdk::logged_assert!(guild == self.guild.get(), "errGnff");
        }
        avm_sdk::logged_assert!(
            AppId(guild).creator() == AppId(self.factory.get()).address(),
            "errGnff"
        );
    }

    fn requireWithinQuote(&self, cost: u64, maxCost: u64) {
        avm_sdk::logged_assert!(cost <= maxCost, "errGcle");
    }

    #[avm_sdk::method]
    pub fn newGuild(
        &self,
        wallet: u64,
        rekeyBack: bool,
        consensusName: String,
        baseConfig: GuildBaseConfig,
        governanceConfig: Bytes,
        maxCost: u64,
    ) -> GuildDeployment {
        avm_sdk::logged_assert!(self.guild.get() == 0, "errGnff");
        let sender = get_controlled_spending_account(wallet);
        let factoryId = self.factory.get();

        begin_app_call(Some(sender), factoryId, None);
        app_selector(COST_SEL);
        app_arg(consensusName);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(factoryId).address(), cost, None);
        next_app_call(Some(sender), factoryId, Some(rekeyTo));
        app_selector(NEWGUILD_SEL);
        app_arg(consensusName);
        app_arg(baseConfig);
        app_arg(governanceConfig);
        submit();
        let deployment: (u64, u64) = abi_return::<(u64, u64)>();
        GuildDeployment {
            guild: deployment.0,
            consensus: deployment.1,
        }
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn createGuild(
        &self,
        wallet: u64,
        rekeyBack: bool,
        consensusName: String,
        baseConfig: GuildBaseConfig,
        governanceConfig: Bytes,
        consensusConfig: Bytes,
        nickname: String,
        salt: FixedBytes<32>,
        funding: u64,
        actions: Array<GuildProposalAction>,
        maxCost: u64,
    ) -> GuildCreated {
        avm_sdk::logged_assert!(self.guild.get() == 0, "errGnff");
        let sender = get_controlled_spending_account(wallet);
        let factoryId = self.factory.get();
        let factoryAddr = AppId(factoryId).address();

        begin_app_call(Some(sender), factoryId, None);
        app_selector(COST_SEL);
        app_arg(consensusName);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        begin_payment(Some(sender), factoryAddr, cost, None);
        next_app_call(Some(sender), factoryId, None);
        app_selector(NEWGUILD_SEL);
        app_arg(consensusName);
        app_arg(baseConfig);
        app_arg(governanceConfig);
        submit();
        let deployment: (u64, u64) = abi_return::<(u64, u64)>();
        let guild = deployment.0;
        let guildAddr = AppId(guild).address();

        begin_app_call(Some(sender), guild, None);
        app_selector(CONSENSUSCONFIGURATIONMBR_SEL);
        app_arg(consensusConfig);
        submit();
        let configurationMbr: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost + configurationMbr, maxCost);

        begin_payment(Some(sender), guildAddr, configurationMbr, None);
        next_app_call(Some(sender), guild, None);
        app_selector(CONFIGURECONSENSUS_SEL);
        app_arg(consensusConfig);
        submit();

        begin_app_call(Some(sender), guild, None);
        app_selector(SETUPCOST_SEL);
        submit();
        let setupCost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost + configurationMbr + setupCost, maxCost);

        begin_payment(Some(sender), guildAddr, setupCost, None);
        submit();

        begin_app_call(Some(sender), guild, None);
        app_selector(SETUP_SEL);
        app_arg(nickname);
        app_arg(salt);
        submit();
        let treasury: u64 = abi_return::<u64>();

        if funding > 0 {
            begin_payment(Some(sender), AppId(treasury).address(), funding, None);
            submit();
        }

        if actions.len() > 0 {
            begin_app_call(Some(sender), guild, None);
            app_selector(PROPOSALCOST_SEL);
            app_arg(actions);
            submit();
            let proposalCost: GuildProposalCost = abi_return::<GuildProposalCost>();
            self.requireWithinQuote(
                cost + configurationMbr + setupCost + proposalCost.1,
                maxCost,
            );
            if proposalCost.1 > 0 {
                begin_payment(Some(sender), guildAddr, proposalCost.1, None);
                submit();
            }

            begin_payment(Some(sender), guildAddr, 0, None);
            next_app_call(Some(sender), guild, None);
            app_selector(NEWPROPOSAL_SEL);
            app_arg(FixedBytes::<36>::zero());
            app_arg(actions);
            app_arg(Bytes::empty());
            submit();
            let proposalID: u64 = abi_return::<u64>();

            begin_app_call(Some(sender), guild, None);
            app_selector(EXECUTEPROPOSAL_SEL);
            app_arg(proposalID);
            submit();
        }

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), sender, 0, Some(rekeyTo));
        submit();

        GuildCreated {
            guild,
            consensus: deployment.1,
            wallet: treasury,
        }
    }

    #[avm_sdk::method]
    pub fn configureConsensus(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        config: Bytes,
        maxCost: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(CONSENSUSCONFIGURATIONMBR_SEL);
        app_arg(config);
        submit();
        let amount: u64 = abi_return::<u64>();
        self.requireWithinQuote(amount, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), amount, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(CONFIGURECONSENSUS_SEL);
        app_arg(config);
        submit();
    }

    #[avm_sdk::method]
    pub fn setup(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        nickname: String,
        salt: FixedBytes<32>,
        maxCost: u64,
    ) -> u64 {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(SETUPCOST_SEL);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        begin_payment(Some(sender), AppId(guild).address(), cost, None);
        submit();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETUP_SEL);
        app_arg(nickname);
        app_arg(salt);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn setProposalSettings(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        actionType: u8,
        settings: GuildProposalSettings,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETPROPOSALSETTINGS_SEL);
        app_arg(actionType);
        app_arg(settings);
        submit();
    }

    #[avm_sdk::method]
    pub fn setProposalActionLimit(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        limit: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETPROPOSALACTIONLIMIT_SEL);
        app_arg(limit);
        submit();
    }

    #[avm_sdk::method]
    pub fn setConsensusActionSettings(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        code: u64,
        settings: GuildProposalSettings,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETCONSENSUSACTIONSETTINGS_SEL);
        app_arg(code);
        app_arg(settings);
        submit();
    }

    #[avm_sdk::method]
    pub fn setFeeAsset(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        asset: u64,
        maxCost: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(FEEASSETCOST_SEL);
        app_arg(asset);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), cost, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETFEEASSET_SEL);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn lockPluginSet(&self, wallet: u64, rekeyBack: bool, guild: u64) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(LOCKPLUGINSET_SEL);
        submit();
    }

    #[avm_sdk::method]
    pub fn partiallyInitialize(&self, wallet: u64, rekeyBack: bool, guild: u64) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(PARTIALLYINITIALIZE_SEL);
        submit();
    }

    #[avm_sdk::method]
    pub fn initialize(&self, wallet: u64, rekeyBack: bool, guild: u64) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(INITIALIZE_SEL);
        submit();
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn newProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        cid: FixedBytes<36>,
        actions: Array<GuildProposalAction>,
        evidence: Bytes,
        maxCost: u64,
    ) -> u64 {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(PROPOSALCOST_SEL);
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();
        self.requireWithinQuote(cost.0, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), cost.0, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(NEWPROPOSAL_SEL);
        app_arg(cid);
        app_arg(actions);
        app_arg(evidence);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn newProposalWithFeeAsset(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        cid: FixedBytes<36>,
        actions: Array<GuildProposalAction>,
        evidence: Bytes,
        maxCost: u64,
        feeAsset: u64,
        maxFee: u64,
    ) -> u64 {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(PROPOSALCOST_SEL);
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();
        avm_sdk::logged_assert!(cost.8 == feeAsset, "errGcle");
        self.requireWithinQuote(cost.0, maxCost);
        self.requireWithinQuote(cost.2, maxFee);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        let guildAddr = AppId(guild).address();
        begin_payment(Some(sender), guildAddr, cost.0, None);
        next_asset_transfer(Some(sender), feeAsset, guildAddr, cost.2, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(NEWPROPOSALWITHFEEASSET_SEL);
        app_arg(cid);
        app_arg(actions);
        app_arg(evidence);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn editProposalWithFeeAsset(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
        cid: FixedBytes<36>,
        actions: Array<GuildProposalAction>,
        evidence: Bytes,
        maxCost: u64,
        feeAsset: u64,
        maxFee: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(GETPROPOSAL_SEL);
        app_arg(proposalID);
        submit();
        let proposal: GuildProposalInfo = abi_return::<GuildProposalInfo>();

        begin_app_call(Some(sender), guild, None);
        app_selector(PROPOSALCOST_SEL);
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();
        avm_sdk::logged_assert!(cost.8 == feeAsset, "errGcle");
        let algoTopUp = if cost.0 > proposal.7 { cost.0 - proposal.7 } else { 0 };
        let tokenTopUp = if feeAsset != 0 && cost.2 > proposal.9 {
            cost.2 - proposal.9
        } else {
            0
        };
        self.requireWithinQuote(algoTopUp, maxCost);
        self.requireWithinQuote(tokenTopUp, maxFee);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        let guildAddr = AppId(guild).address();
        if tokenTopUp > 0 {
            begin_payment(Some(sender), guildAddr, algoTopUp, None);
            next_asset_transfer(Some(sender), feeAsset, guildAddr, tokenTopUp, None);
            next_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSALWITHFEEASSET_SEL);
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        } else if algoTopUp > 0 {
            begin_payment(Some(sender), guildAddr, algoTopUp, None);
            next_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSALWITHPAYMENT_SEL);
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        } else {
            begin_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSAL_SEL);
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        }
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn editProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
        cid: FixedBytes<36>,
        actions: Array<GuildProposalAction>,
        evidence: Bytes,
        maxCost: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(GETPROPOSAL_SEL);
        app_arg(proposalID);
        submit();
        let proposal: GuildProposalInfo = abi_return::<GuildProposalInfo>();

        begin_app_call(Some(sender), guild, None);
        app_selector(PROPOSALCOST_SEL);
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        if proposal.7 < cost.0 {
            let topUp = cost.0 - proposal.7;
            self.requireWithinQuote(topUp, maxCost);
            begin_payment(Some(sender), AppId(guild).address(), topUp, None);
            next_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSALWITHPAYMENT_SEL);
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        } else {
            begin_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSAL_SEL);
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        }
    }

    #[avm_sdk::method]
    pub fn deleteProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(DELETEPROPOSAL_SEL);
        app_arg(proposalID);
        submit();
    }

    #[avm_sdk::method]
    pub fn submitProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
        evidence: Bytes,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SUBMITPROPOSAL_SEL);
        app_arg(proposalID);
        app_arg(evidence);
        submit();
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn voteProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
        vote: u8,
        evidence: Bytes,
        maxCost: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);

        begin_app_call(Some(sender), guild, None);
        app_selector(VOTECOST_SEL);
        app_arg(proposalID);
        app_arg(sender);
        submit();
        let voteMbr: u64 = abi_return::<u64>();
        self.requireWithinQuote(voteMbr, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), voteMbr, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(VOTEPROPOSAL_SEL);
        app_arg(proposalID);
        app_arg(vote);
        app_arg(evidence);
        submit();
    }

    #[avm_sdk::method]
    pub fn finalizeProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(FINALIZEPROPOSAL_SEL);
        app_arg(proposalID);
        submit();
    }

    #[avm_sdk::method]
    pub fn cleanupProposalConsensus(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
        voters: Array<Address>,
    ) -> u64 {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(CLEANUPPROPOSALCONSENSUS_SEL);
        app_arg(proposalID);
        app_arg(voters);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn cancelProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(CANCELPROPOSAL_SEL);
        app_arg(proposalID);
        submit();
    }

    #[avm_sdk::method]
    pub fn executeProposal(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        proposalID: u64,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(EXECUTEPROPOSAL_SEL);
        app_arg(proposalID);
        submit();
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn usePluginAsSigner(
        &self,
        wallet: u64,
        rekeyBack: bool,
        guild: u64,
        plugin: u64,
        escrow: String,
        methodOffsets: Array<u64>,
        fundsRequest: Array<(u64, u64)>,
        calls: Array<Array<Bytes>>,
    ) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let (consensus, exists) =
            intrinsics::app_global_get_ex_u64(guild, Bytes::from_slice(b"consensus"));
        avm_sdk::logged_assert!(exists, "errGnff");

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), consensus, Some(rekeyTo));
        app_selector(USEPLUGIN_SEL);
        app_arg(plugin);
        app_arg(escrow);
        app_arg(methodOffsets);
        app_arg(fundsRequest);
        app_arg(calls);
        submit();
    }

    #[avm_sdk::method]
    pub fn sweep(&self, wallet: u64, rekeyBack: bool, guild: u64) -> u64 {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SWEEP_SEL);
        submit();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn opUp(&self, wallet: u64, rekeyBack: bool, nonce: u64) {}
}
