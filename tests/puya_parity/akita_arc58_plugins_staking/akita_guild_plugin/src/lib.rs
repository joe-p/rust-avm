//! Port of Akita's `GuildPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/guild/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case, unused_variables)]

use puya_sdk::{Address, AppId, Array, Bytes, FixedBytes, GlobalState, String, intrinsics, selector};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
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

#[inline(always)]
#[allow(non_snake_case)]
fn COST_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn NEWGUILD_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::new_guild)
}
#[inline(always)]
#[allow(non_snake_case)]
fn CONSENSUSCONFIGURATIONMBR_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::consensus_configuration_mbr)
}
#[inline(always)]
#[allow(non_snake_case)]
fn CONFIGURECONSENSUS_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::configure_consensus)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SETUPCOST_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::setup_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SETUP_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::setup)
}
#[inline(always)]
#[allow(non_snake_case)]
fn PROPOSALCOST_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::proposal_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn NEWPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::new_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn NEWPROPOSALWITHFEEASSET_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::new_proposal_with_fee_asset)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GETPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::get_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn EDITPROPOSALWITHFEEASSET_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::edit_proposal_with_fee_asset)
}
#[inline(always)]
#[allow(non_snake_case)]
fn EDITPROPOSALWITHPAYMENT_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::edit_proposal_with_payment)
}
#[inline(always)]
#[allow(non_snake_case)]
fn EDITPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::edit_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn DELETEPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::delete_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUBMITPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::submit_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn VOTECOST_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::vote_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn VOTEPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::vote_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn FINALIZEPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::finalize_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn CLEANUPPROPOSALCONSENSUS_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::cleanup_proposal_consensus)
}
#[inline(always)]
#[allow(non_snake_case)]
fn CANCELPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::cancel_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn EXECUTEPROPOSAL_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::execute_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SWEEP_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::sweep)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SETPROPOSALSETTINGS_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::set_proposal_settings)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SETPROPOSALACTIONLIMIT_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::set_proposal_action_limit)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SETCONSENSUSACTIONSETTINGS_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::set_consensus_action_settings)
}
#[inline(always)]
#[allow(non_snake_case)]
fn FEEASSETCOST_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::fee_asset_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SETFEEASSET_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::set_fee_asset)
}
#[inline(always)]
#[allow(non_snake_case)]
fn LOCKPLUGINSET_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::lock_plugin_set)
}
#[inline(always)]
#[allow(non_snake_case)]
fn PARTIALLYINITIALIZE_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::partially_initialize)
}
#[inline(always)]
#[allow(non_snake_case)]
fn INITIALIZE_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::initialize)
}
#[inline(always)]
#[allow(non_snake_case)]
fn USEPLUGIN_SEL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildPluginAbiMarker as AkitaGuildPluginAbi>::use_plugin)
}


#[puya_sdk::contract]
pub struct GuildPlugin {
    factory: GlobalState<u64>,
    guild: GlobalState<u64>,
}

#[puya_sdk::contract]
impl GuildPlugin {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, factory: u64, guild: u64) {
        puya_sdk::logged_assert!(factory > 0, "errGnff");
        if guild > 0 {
            puya_sdk::logged_assert!(
                AppId(guild).creator() == AppId(factory).address(),
                "errGnff"
            );
        }
        self.factory.set(factory);
        self.guild.set(guild);
    }

    fn requireGuild(&self, guild: u64) {
        puya_sdk::logged_assert!(guild != 0, "errGnff");
        if self.guild.get() > 0 {
            puya_sdk::logged_assert!(guild == self.guild.get(), "errGnff");
        }
        puya_sdk::logged_assert!(
            AppId(guild).creator() == AppId(self.factory.get()).address(),
            "errGnff"
        );
    }

    fn requireWithinQuote(&self, cost: u64, maxCost: u64) {
        puya_sdk::logged_assert!(cost <= maxCost, "errGcle");
    }

    #[puya_sdk::method]
    pub fn newGuild(
        &self,
        wallet: u64,
        rekeyBack: bool,
        consensusName: String,
        baseConfig: GuildBaseConfig,
        governanceConfig: Bytes,
        maxCost: u64,
    ) -> GuildDeployment {
        puya_sdk::logged_assert!(self.guild.get() == 0, "errGnff");
        let sender = get_controlled_spending_account(wallet);
        let factoryId = self.factory.get();

        begin_app_call(Some(sender), factoryId, None);
        app_selector(COST_SEL());
        app_arg(consensusName);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(factoryId).address(), cost, None);
        next_app_call(Some(sender), factoryId, Some(rekeyTo));
        app_selector(NEWGUILD_SEL());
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

    #[puya_sdk::method]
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
        puya_sdk::logged_assert!(self.guild.get() == 0, "errGnff");
        let sender = get_controlled_spending_account(wallet);
        let factoryId = self.factory.get();
        let factoryAddr = AppId(factoryId).address();

        begin_app_call(Some(sender), factoryId, None);
        app_selector(COST_SEL());
        app_arg(consensusName);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        begin_payment(Some(sender), factoryAddr, cost, None);
        next_app_call(Some(sender), factoryId, None);
        app_selector(NEWGUILD_SEL());
        app_arg(consensusName);
        app_arg(baseConfig);
        app_arg(governanceConfig);
        submit();
        let deployment: (u64, u64) = abi_return::<(u64, u64)>();
        let guild = deployment.0;
        let guildAddr = AppId(guild).address();

        begin_app_call(Some(sender), guild, None);
        app_selector(CONSENSUSCONFIGURATIONMBR_SEL());
        app_arg(consensusConfig);
        submit();
        let configurationMbr: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost + configurationMbr, maxCost);

        begin_payment(Some(sender), guildAddr, configurationMbr, None);
        next_app_call(Some(sender), guild, None);
        app_selector(CONFIGURECONSENSUS_SEL());
        app_arg(consensusConfig);
        submit();

        begin_app_call(Some(sender), guild, None);
        app_selector(SETUPCOST_SEL());
        submit();
        let setupCost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost + configurationMbr + setupCost, maxCost);

        begin_payment(Some(sender), guildAddr, setupCost, None);
        submit();

        begin_app_call(Some(sender), guild, None);
        app_selector(SETUP_SEL());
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
            app_selector(PROPOSALCOST_SEL());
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
            app_selector(NEWPROPOSAL_SEL());
            app_arg(FixedBytes::<36>::zero());
            app_arg(actions);
            app_arg(Bytes::empty());
            submit();
            let proposalID: u64 = abi_return::<u64>();

            begin_app_call(Some(sender), guild, None);
            app_selector(EXECUTEPROPOSAL_SEL());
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

    #[puya_sdk::method]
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
        app_selector(CONSENSUSCONFIGURATIONMBR_SEL());
        app_arg(config);
        submit();
        let amount: u64 = abi_return::<u64>();
        self.requireWithinQuote(amount, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), amount, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(CONFIGURECONSENSUS_SEL());
        app_arg(config);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(SETUPCOST_SEL());
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        begin_payment(Some(sender), AppId(guild).address(), cost, None);
        submit();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETUP_SEL());
        app_arg(nickname);
        app_arg(salt);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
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
        app_selector(SETPROPOSALSETTINGS_SEL());
        app_arg(actionType);
        app_arg(settings);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(SETPROPOSALACTIONLIMIT_SEL());
        app_arg(limit);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(SETCONSENSUSACTIONSETTINGS_SEL());
        app_arg(code);
        app_arg(settings);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(FEEASSETCOST_SEL());
        app_arg(asset);
        submit();
        let cost: u64 = abi_return::<u64>();
        self.requireWithinQuote(cost, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), cost, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SETFEEASSET_SEL());
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn lockPluginSet(&self, wallet: u64, rekeyBack: bool, guild: u64) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(LOCKPLUGINSET_SEL());
        submit();
    }

    #[puya_sdk::method]
    pub fn partiallyInitialize(&self, wallet: u64, rekeyBack: bool, guild: u64) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(PARTIALLYINITIALIZE_SEL());
        submit();
    }

    #[puya_sdk::method]
    pub fn initialize(&self, wallet: u64, rekeyBack: bool, guild: u64) {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(INITIALIZE_SEL());
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(PROPOSALCOST_SEL());
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();
        self.requireWithinQuote(cost.0, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), cost.0, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(NEWPROPOSAL_SEL());
        app_arg(cid);
        app_arg(actions);
        app_arg(evidence);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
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
        app_selector(PROPOSALCOST_SEL());
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();
        puya_sdk::logged_assert!(cost.8 == feeAsset, "errGcle");
        self.requireWithinQuote(cost.0, maxCost);
        self.requireWithinQuote(cost.2, maxFee);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        let guildAddr = AppId(guild).address();
        begin_payment(Some(sender), guildAddr, cost.0, None);
        next_asset_transfer(Some(sender), feeAsset, guildAddr, cost.2, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(NEWPROPOSALWITHFEEASSET_SEL());
        app_arg(cid);
        app_arg(actions);
        app_arg(evidence);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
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
        app_selector(GETPROPOSAL_SEL());
        app_arg(proposalID);
        submit();
        let proposal: GuildProposalInfo = abi_return::<GuildProposalInfo>();

        begin_app_call(Some(sender), guild, None);
        app_selector(PROPOSALCOST_SEL());
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();
        puya_sdk::logged_assert!(cost.8 == feeAsset, "errGcle");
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
            app_selector(EDITPROPOSALWITHFEEASSET_SEL());
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        } else if algoTopUp > 0 {
            begin_payment(Some(sender), guildAddr, algoTopUp, None);
            next_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSALWITHPAYMENT_SEL());
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        } else {
            begin_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSAL_SEL());
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        }
    }

    #[puya_sdk::method]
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
        app_selector(GETPROPOSAL_SEL());
        app_arg(proposalID);
        submit();
        let proposal: GuildProposalInfo = abi_return::<GuildProposalInfo>();

        begin_app_call(Some(sender), guild, None);
        app_selector(PROPOSALCOST_SEL());
        app_arg(actions);
        submit();
        let cost: GuildProposalCost = abi_return::<GuildProposalCost>();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        if proposal.7 < cost.0 {
            let topUp = cost.0 - proposal.7;
            self.requireWithinQuote(topUp, maxCost);
            begin_payment(Some(sender), AppId(guild).address(), topUp, None);
            next_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSALWITHPAYMENT_SEL());
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        } else {
            begin_app_call(Some(sender), guild, Some(rekeyTo));
            app_selector(EDITPROPOSAL_SEL());
            app_arg(proposalID);
            app_arg(cid);
            app_arg(actions);
            app_arg(evidence);
            submit();
        }
    }

    #[puya_sdk::method]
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
        app_selector(DELETEPROPOSAL_SEL());
        app_arg(proposalID);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(SUBMITPROPOSAL_SEL());
        app_arg(proposalID);
        app_arg(evidence);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(VOTECOST_SEL());
        app_arg(proposalID);
        app_arg(sender);
        submit();
        let voteMbr: u64 = abi_return::<u64>();
        self.requireWithinQuote(voteMbr, maxCost);

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), AppId(guild).address(), voteMbr, None);
        next_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(VOTEPROPOSAL_SEL());
        app_arg(proposalID);
        app_arg(vote);
        app_arg(evidence);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(FINALIZEPROPOSAL_SEL());
        app_arg(proposalID);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(CLEANUPPROPOSALCONSENSUS_SEL());
        app_arg(proposalID);
        app_arg(voters);
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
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
        app_selector(CANCELPROPOSAL_SEL());
        app_arg(proposalID);
        submit();
    }

    #[puya_sdk::method]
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
        app_selector(EXECUTEPROPOSAL_SEL());
        app_arg(proposalID);
        submit();
    }

    #[puya_sdk::method]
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
        puya_sdk::logged_assert!(exists, "errGnff");

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), consensus, Some(rekeyTo));
        app_selector(USEPLUGIN_SEL());
        app_arg(plugin);
        app_arg(escrow);
        app_arg(methodOffsets);
        app_arg(fundsRequest);
        app_arg(calls);
        submit();
    }

    #[puya_sdk::method]
    pub fn sweep(&self, wallet: u64, rekeyBack: bool, guild: u64) -> u64 {
        self.requireGuild(guild);
        let sender = get_controlled_spending_account(wallet);
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), guild, Some(rekeyTo));
        app_selector(SWEEP_SEL());
        submit();
        abi_return::<u64>()
    }

    #[puya_sdk::method]
    pub fn opUp(&self, wallet: u64, rekeyBack: bool, nonce: u64) {}
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaGuildPluginAbi {
    #[puya_sdk::method(name = "cost")]
    fn cost(&self, arg0: puya_sdk::String) -> u64;
    #[puya_sdk::method(name = "newGuild")]
    fn new_guild(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: (u64, ((u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64), (u64, u64, u64, u64, u64, u64))), arg3: puya_sdk::Bytes) -> (u64, u64);
    #[puya_sdk::method(name = "consensusConfigurationMbr")]
    fn consensus_configuration_mbr(&self, arg0: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "configureConsensus")]
    fn configure_consensus(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Bytes);
    #[puya_sdk::method(name = "setupCost")]
    fn setup_cost(&self) -> u64;
    #[puya_sdk::method(name = "setup")]
    fn setup(&self, arg0: puya_sdk::String, arg1: puya_sdk::FixedBytes<32>) -> u64;
    #[puya_sdk::method(name = "proposalCost")]
    fn proposal_cost(&self, arg0: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>) -> (u64, u64, u64, u64, u64, u64, u64, u64, u64);
    #[puya_sdk::method(name = "newProposal")]
    fn new_proposal(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::FixedBytes<36>, arg2: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>, arg3: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "newProposalWithFeeAsset")]
    fn new_proposal_with_fee_asset(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::FixedBytes<36>, arg3: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>, arg4: puya_sdk::Bytes) -> u64;
    #[puya_sdk::method(name = "getProposal")]
    fn get_proposal(&self, arg0: u64) -> (u8, puya_sdk::FixedBytes<36>, puya_sdk::Address, puya_sdk::Address, puya_sdk::Address, u64, u64, u64, u64, u64, puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>);
    #[puya_sdk::method(name = "editProposalWithFeeAsset")]
    fn edit_proposal_with_fee_asset(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: puya_sdk::FixedBytes<36>, arg4: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>, arg5: puya_sdk::Bytes);
    #[puya_sdk::method(name = "editProposalWithPayment")]
    fn edit_proposal_with_payment(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::FixedBytes<36>, arg3: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>, arg4: puya_sdk::Bytes);
    #[puya_sdk::method(name = "editProposal")]
    fn edit_proposal(&self, arg0: u64, arg1: puya_sdk::FixedBytes<36>, arg2: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>, arg3: puya_sdk::Bytes);
    #[puya_sdk::method(name = "deleteProposal")]
    fn delete_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "submitProposal")]
    fn submit_proposal(&self, arg0: u64, arg1: puya_sdk::Bytes);
    #[puya_sdk::method(name = "voteCost")]
    fn vote_cost(&self, arg0: u64, arg1: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "voteProposal")]
    fn vote_proposal(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u8, arg3: puya_sdk::Bytes);
    #[puya_sdk::method(name = "finalizeProposal")]
    fn finalize_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "cleanupProposalConsensus")]
    fn cleanup_proposal_consensus(&self, arg0: u64, arg1: puya_sdk::DynamicArray<puya_sdk::Address>) -> u64;
    #[puya_sdk::method(name = "cancelProposal")]
    fn cancel_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "executeProposal")]
    fn execute_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "sweep")]
    fn sweep(&self) -> u64;
    #[puya_sdk::method(name = "setProposalSettings")]
    fn set_proposal_settings(&self, arg0: u8, arg1: (u64, u64, u64, u64, u64, u64));
    #[puya_sdk::method(name = "setProposalActionLimit")]
    fn set_proposal_action_limit(&self, arg0: u64);
    #[puya_sdk::method(name = "setConsensusActionSettings")]
    fn set_consensus_action_settings(&self, arg0: u64, arg1: (u64, u64, u64, u64, u64, u64));
    #[puya_sdk::method(name = "feeAssetCost")]
    fn fee_asset_cost(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "setFeeAsset")]
    fn set_fee_asset(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "lockPluginSet")]
    fn lock_plugin_set(&self);
    #[puya_sdk::method(name = "partiallyInitialize")]
    fn partially_initialize(&self);
    #[puya_sdk::method(name = "initialize")]
    fn initialize(&self);
    #[puya_sdk::method(name = "usePlugin")]
    fn use_plugin(&self, arg0: u64, arg1: puya_sdk::String, arg2: puya_sdk::DynamicArray<u64>, arg3: puya_sdk::DynamicArray<(u64, u64)>, arg4: puya_sdk::DynamicArray<puya_sdk::DynamicArray<puya_sdk::Bytes>>);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaGuildPluginAbiMarker;
impl AkitaGuildPluginAbi for AkitaGuildPluginAbiMarker {}

