//! Port of Akita ARC-58 `Guild`
//! (`arc58/guilds/core/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AssetTransferTxn, PaymentTxn, TransactionBase};
use puya_sdk::{
    Address, AppId, Arc4Codec, AssetId, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState,
    String, TxnType, assert, global, intrinsics, itxn, logged_assert, logged_err, ops, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

/// Pass-through ARC-4 codec used to read raw ABI return bytes without flattening a
/// multi-field struct into scalar stack values at the call boundary.
#[derive(Copy, Clone)]
struct RawAbiBytes(Bytes);

impl Arc4Codec for RawAbiBytes {
    const IS_DYNAMIC: bool = false;
    const FIXED_LEN: u64 = 0;

    fn arc4_decode(bytes: Bytes) -> Self {
        Self(bytes)
    }

    fn arc4_encode(self) -> Bytes {
        self.0
    }

    fn arc4_default() -> Self {
        Self(Bytes::empty())
    }

    fn arc4_decode_unchecked(bytes: Bytes) -> Self {
        Self(bytes)
    }
}

fn invalidAction() -> ! {
    puya_sdk::log(Bytes::from_str("ERR:errGacn"));
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Guild",
    avm_version = "13",
    state_totals(global_bytes = 24, global_uints = 12)
)]
pub struct Guild {
    state: GlobalState<arc4::UInt8>,
    consensus: GlobalState<AppId>,
    version: GlobalState<String>,
    creator: GlobalState<Address>,
    wallet: GlobalState<AppId>,
    #[state(name = "walletFactory")]
    wallet_factory: GlobalState<AppId>,
    #[state(name = "proposalActionLimit")]
    proposal_action_limit: GlobalState<u64>,
    #[state(name = "proposalID")]
    proposal_id: GlobalState<u64>,
    #[state(key = "plugins_locked", name = "pluginSetLocked")]
    plugin_set_locked: GlobalState<u64>,
    reserved: GlobalState<u64>,
    #[state(key = "upgrade_app_ps", name = "upgradeAppProposalSettings")]
    upgrade_app_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "add_plugin_ps", name = "addPluginProposalSettings")]
    add_plugin_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "remove_execution_ps", name = "removeExecutionProposalSettings")]
    remove_execution_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "remove_plugin_ps", name = "removePluginProposalSettings")]
    remove_plugin_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "add_allowances_ps", name = "addAllowancesProposalSettings")]
    add_allowances_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "remove_allowances_ps", name = "removeAllowancesProposalSettings")]
    remove_allowances_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "new_escrow_ps", name = "newEscrowProposalSettings")]
    new_escrow_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "toggle_escrow_ps", name = "toggleEscrowLockProposalSettings")]
    toggle_escrow_lock_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(key = "update_guild_ps", name = "updateGuildProposalSettings")]
    update_guild_proposal_settings: GlobalState<GuildProposalSettings>,
    #[state(name = "feeAsset")]
    fee_asset: GlobalState<u64>,

    #[state(key_prefix = "g")]
    plugins: BoxMap<GuildPluginKey, GuildProposalSettings>,
    #[state(key_prefix = "l")]
    proposals: BoxMap<u64, GuildProposal>,
    #[state(key_prefix = "x")]
    executions: BoxMap<Bytes, GuildExecutionMetadata>,
    #[state(key_prefix = "c", name = "consensusActions")]
    consensus_actions: BoxMap<u64, GuildProposalSettings>,
    #[state(key_prefix = "f", name = "feeTokenReserves")]
    fee_token_reserves: BoxMap<u64, u64>,
}

#[puya_sdk::contract(name = "Guild")]
impl Guild {
    #[puya_sdk::init]
    pub fn init(&self) {
        self.state.set(arc4::UInt8::from_u64(GUILD_STATE_DRAFT));
        self.proposal_id.set(1);
        self.plugin_set_locked.set(0);
        self.reserved.set(0);
        self.fee_asset.set(0);
    }

    // =========================================================================
    // Lifecycle
    // =========================================================================

    #[puya_sdk::method(create = "require")]
    pub fn create(
        &self,
        version: String,
        creator: Address,
        walletFactory: AppId,
        consensus: AppId,
        config: GuildBaseConfig,
    ) {
        logged_assert!(
            global::caller_application_id().0 != 0,
            "errGfac"
        );
        logged_assert!(!version.is_empty(), "errGver");
        logged_assert!(consensus.0 > 0, "errGcns");
        logged_assert!(walletFactory.0 > 0, "errGwlf");
        logged_assert!(
            config.proposalActionLimit > 0 && config.proposalActionLimit <= MAX_GUILD_PROPOSAL_ACTIONS,
            "errGmax"
        );

        self.consensus.set(consensus);
        self.validateSettings(config.proposalSettings.upgradeApp);
        self.validateSettings(config.proposalSettings.addPlugin);
        self.validateSettings(config.proposalSettings.removeExecution);
        self.validateSettings(config.proposalSettings.removePlugin);
        self.validateSettings(config.proposalSettings.addAllowances);
        self.validateSettings(config.proposalSettings.removeAllowances);
        self.validateSettings(config.proposalSettings.newEscrow);
        self.validateSettings(config.proposalSettings.toggleEscrowLock);
        self.validateSettings(config.proposalSettings.updateGuild);

        self.version.set(version);
        self.creator.set(creator);
        self.proposal_action_limit.set(config.proposalActionLimit);
        self.upgrade_app_proposal_settings
            .set(config.proposalSettings.upgradeApp);
        self.add_plugin_proposal_settings
            .set(config.proposalSettings.addPlugin);
        self.remove_execution_proposal_settings
            .set(config.proposalSettings.removeExecution);
        self.remove_plugin_proposal_settings
            .set(config.proposalSettings.removePlugin);
        self.add_allowances_proposal_settings
            .set(config.proposalSettings.addAllowances);
        self.remove_allowances_proposal_settings
            .set(config.proposalSettings.removeAllowances);
        self.new_escrow_proposal_settings
            .set(config.proposalSettings.newEscrow);
        self.toggle_escrow_lock_proposal_settings
            .set(config.proposalSettings.toggleEscrowLock);
        self.update_guild_proposal_settings
            .set(config.proposalSettings.updateGuild);
        self.wallet_factory.set(walletFactory);
    }

    // =========================================================================
    // Private helpers
    // =========================================================================

    fn requireCreatorDraft(&self) {
        logged_assert!(
            self.state.get().as_u64() == GUILD_STATE_DRAFT,
            "errGdrf"
        );
        logged_assert!(tx::sender() == self.creator.get(), "errGcrt");
    }

    fn validateSettings(&self, settings: GuildProposalSettings) {
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_VALIDATE_SETTINGS())
            .args((settings,))
            .submit();
    }

    fn validateWallet(&self, wallet: AppId) {
        logged_assert!(wallet.0 > 0, "errGwlk");
        let admin: Address = AbiCall::new(wallet, SEL_ACCOUNT_GET_ADMIN()).submit_ret::<Address>();
        logged_assert!(
            admin == global::current_application_address(),
            "errGwlk"
        );
    }

    fn requireWallet(&self) {
        logged_assert!(self.wallet.exists(), "errGwlr");
        self.validateWallet(self.wallet.get());
    }

    fn treasury(&self) -> Address {
        let wallet = self.wallet.get();
        let (controlled, exists) = intrinsics::app_global_get_ex_bytes(
            wallet.0,
            Bytes::from_str(GS_KEY_WALLET_CONTROLLED_ADDRESS),
        );
        if exists {
            Address::from_bytes(controlled)
        } else {
            wallet.address()
        }
    }

    fn pay(&self, receiver: Address, amount: u64) {
        if amount > 0 {
            inner_pay(receiver, amount);
        }
    }

    fn canReceive(&self, receiver: Address, amount: u64) -> bool {
        can_receive(receiver, amount)
    }

    fn refund(&self, receiver: Address, amount: u64) {
        if amount == 0 {
            return;
        }
        if self.canReceive(receiver, amount) {
            inner_pay(receiver, amount);
        } else if self.wallet.exists() {
            let treasury = self.treasury();
            if self.canReceive(treasury, amount) {
                inner_pay(treasury, amount);
            }
        }
    }

    fn freeBalance(&self) -> u64 {
        let addr = global::current_application_address();
        let balance = addr.balance();
        let minimum = addr.min_balance();
        if balance > minimum { balance - minimum } else { 0 }
    }

    fn forwardFee(&self, fee: u64) {
        if fee > 0 && self.wallet.exists() {
            let treasury = self.treasury();
            self.pay(treasury, fee);
        }
    }

    fn algoFee(&self, cost: Bytes) -> u64 {
        if cost.extract_u64(64) == 0 { cost.extract_u64(16) } else { 0 }
    }

    fn tokenFee(&self, cost: Bytes) -> u64 {
        if cost.extract_u64(64) == 0 { 0 } else { cost.extract_u64(16) }
    }

    fn requireAsset(&self, asset: u64) {
        let (_, exists) = intrinsics::asset_params_creator(AssetId(asset));
        logged_assert!(exists, "errGast");
    }

    fn sendTokens(&self, receiver: Address, asset: u64, amount: u64) {
        inner_asset_transfer(AssetId(asset), receiver, amount);
    }

    fn forwardTokenFee(&self, asset: u64, amount: u64) {
        if amount > 0 && self.wallet.exists() {
            let treasury = self.treasury();
            if treasury.is_opted_in_asset(AssetId(asset)) {
                self.sendTokens(treasury, asset, amount);
            }
        }
    }

    fn refundTokens(&self, receiver: Address, asset: u64, amount: u64) {
        if amount == 0 {
            return;
        }
        if receiver.is_opted_in_asset(AssetId(asset)) {
            self.sendTokens(receiver, asset, amount);
        } else {
            self.forwardTokenFee(asset, amount);
        }
    }

    fn reserveTokens(&self, asset: u64, amount: u64) {
        if amount > 0 {
            let cur = self.fee_token_reserves.get(asset);
            self.fee_token_reserves.set(asset, cur + amount);
        }
    }

    fn releaseTokens(&self, asset: u64, amount: u64) {
        if amount > 0 {
            let cur = self.fee_token_reserves.get(asset);
            self.fee_token_reserves.set(asset, cur - amount);
        }
    }

    fn feeAssetMbr(&self, asset: u64) -> u64 {
        if asset == 0 {
            return 0;
        }
        let mut mbr: u64 = 0;
        let self_addr = global::current_application_address();
        if !self_addr.is_opted_in_asset(AssetId(asset)) {
            mbr += global::asset_opt_in_min_balance();
        }
        if !self.fee_token_reserves.exists(asset) {
            mbr += GUILD_FEE_TOKEN_RESERVE_MBR;
        }
        if self.wallet.exists() && !self.treasury().is_opted_in_asset(AssetId(asset)) {
            mbr += global::asset_opt_in_min_balance();
        }
        mbr
    }

    fn optInTreasury(&self, asset: u64) {
        let treasury = self.treasury();
        if treasury.is_opted_in_asset(AssetId(asset)) {
            return;
        }
        self.pay(treasury, global::asset_opt_in_min_balance());
        AbiCall::new(self.wallet.get(), SEL_ACCOUNT_REKEY_TO())
            .args((global::current_application_address(), false))
            .submit();
        let wallet = self.wallet.get();
        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::AssetTransfer as u64);
        intrinsics::itxn_field_sender(treasury);
        intrinsics::itxn_field_asset_receiver(treasury);
        intrinsics::itxn_field_xfer_asset(AssetId(asset));
        intrinsics::itxn_field_asset_amount(0);
        intrinsics::itxn_field_rekey_to(wallet.address());
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_submit();
    }

    fn applyFeeAsset(&self, asset: u64) {
        if asset != 0 {
            self.requireAsset(asset);
            let self_addr = global::current_application_address();
            if !self_addr.is_opted_in_asset(AssetId(asset)) {
                self.sendTokens(self_addr, asset, 0);
            }
            if !self.fee_token_reserves.exists(asset) {
                self.fee_token_reserves.set(asset, 0);
            }
            if self.wallet.exists() {
                self.optInTreasury(asset);
            }
        }
        self.fee_asset.set(asset);
    }

    fn releaseReserve(&self, proposalID: u64, payer: Address, held: u64, spent: u64) {
        if held == 0 {
            return;
        }
        self.reserved.set(self.reserved.get() - held);
        self.proposals
            .box_at(proposalID)
            .field_feesPaid()
            .set(0u64);
        if held > spent {
            self.refund(payer, held - spent);
        }
    }

    fn executionFunder(&self, proposalID: u64) -> Address {
        if self.proposals.exists(proposalID) {
            self.proposals.get(proposalID).payer
        } else {
            self.creator.get()
        }
    }

    fn voteRecord(&self, proposalID: u64, voter: Address) -> Bytes {
        Bytes::from_str(CONSENSUS_BOX_PREFIX_VOTES)
            .concat(Bytes::from_u64(proposalID))
            .concat(voter.as_bytes())
    }

    fn draftReserve(&self, feesPaid: u64, actions: DynamicArray<(u8, Bytes)>) -> u64 {
        feesPaid - self.proposalMbr(actions)
    }

    fn pluginMbr(&self, escrow: String) -> u64 {
        GUILD_PLUGIN_MBR + BOX_COST_PER_BYTE * escrow.as_bytes().len()
    }

    fn proposalMbr(&self, actions: DynamicArray<(u8, Bytes)>) -> u64 {
        let mut actionBytes: u64 = 0;
        let mut i = 0u64;
        while i < actions.len() {
            let action = actions.get(i);
            actionBytes += MIN_GUILD_PROPOSAL_ACTION_MBR + action.1.len();
            i += 1;
        }
        MIN_GUILD_PROPOSAL_MBR + BOX_COST_PER_BYTE * actionBytes
    }

    fn consensusActionCode(&self, data: Bytes) -> u64 {
        logged_assert!(!data.is_empty(), "errGcac");
        data.get_byte(0) as u64
    }

    fn consensusActionMbr(&self, data: Bytes) -> u64 {
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_ACTION_MBR())
            .args((data,))
            .submit_ret::<u64>()
    }

    #[inline(never)]
    fn isUpdateGuildAction(&self, t: u8) -> bool {
        let value = t as u64;
        (value >= GUILD_ACTION_SET_PROPOSAL_SETTINGS as u64
            && value <= GUILD_ACTION_SET_CONSENSUS_ACTION_SETTINGS as u64)
            || t == GUILD_ACTION_FULLY_INITIALIZE
            || t == GUILD_ACTION_LOCK_PLUGIN_SET
            || t == GUILD_ACTION_SET_FEE_ASSET
    }

    fn isConfigurableAction(&self, t: u8) -> bool {
        self.isUpdateGuildAction(t)
            || t == GUILD_ACTION_UPGRADE_APP
            || t == GUILD_ACTION_UPDATE_WALLET
            || t == GUILD_ACTION_CHANGE_ADMIN
            || t == GUILD_ACTION_ADD_PLUGIN
            || t == GUILD_ACTION_ADD_NAMED_PLUGIN
            || t == GUILD_ACTION_SET_PLUGIN_SETTINGS
            || t == GUILD_ACTION_REMOVE_EXECUTION
            || t == GUILD_ACTION_REMOVE_PLUGIN
            || t == GUILD_ACTION_REMOVE_NAMED_PLUGIN
            || t == GUILD_ACTION_ADD_ALLOWANCES
            || t == GUILD_ACTION_REMOVE_ALLOWANCES
            || t == GUILD_ACTION_NEW_ESCROW
            || t == GUILD_ACTION_TOGGLE_ESCROW_LOCK
            || t == GUILD_ACTION_RECLAIM
            || t == GUILD_ACTION_DELETE_ESCROW
    }

    fn raw_settings_global<K: puya_sdk::StorageKey>(
        state: GlobalState<GuildProposalSettings, K>,
    ) -> Bytes {
        intrinsics::app_global_get_bytes(state.key())
    }

    fn classSettings(&self, t: u8) -> Bytes {
        if self.isUpdateGuildAction(t) {
            return Self::raw_settings_global(self.update_guild_proposal_settings);
        }
        match t {
            GUILD_ACTION_UPGRADE_APP | GUILD_ACTION_UPDATE_WALLET | GUILD_ACTION_CHANGE_ADMIN => {
                Self::raw_settings_global(self.upgrade_app_proposal_settings)
            }
            GUILD_ACTION_ADD_PLUGIN
            | GUILD_ACTION_ADD_NAMED_PLUGIN
            | GUILD_ACTION_SET_PLUGIN_SETTINGS => {
                Self::raw_settings_global(self.add_plugin_proposal_settings)
            }
            GUILD_ACTION_REMOVE_EXECUTION => {
                Self::raw_settings_global(self.remove_execution_proposal_settings)
            }
            GUILD_ACTION_REMOVE_PLUGIN | GUILD_ACTION_REMOVE_NAMED_PLUGIN => {
                Self::raw_settings_global(self.remove_plugin_proposal_settings)
            }
            GUILD_ACTION_ADD_ALLOWANCES => {
                Self::raw_settings_global(self.add_allowances_proposal_settings)
            }
            GUILD_ACTION_REMOVE_ALLOWANCES => {
                Self::raw_settings_global(self.remove_allowances_proposal_settings)
            }
            GUILD_ACTION_NEW_ESCROW => Self::raw_settings_global(self.new_escrow_proposal_settings),
            GUILD_ACTION_TOGGLE_ESCROW_LOCK
            | GUILD_ACTION_RECLAIM
            | GUILD_ACTION_DELETE_ESCROW => {
                Self::raw_settings_global(self.toggle_escrow_lock_proposal_settings)
            }
            _ => invalidAction()
        }
    }

    #[inline(never)]
    fn strongerSettings(&self, a: Bytes, b: Bytes) -> Bytes {
        let af = a.extract_u64(0);
        let bf = b.extract_u64(0);
        let ap = a.extract_u64(8);
        let bp = b.extract_u64(8);
        let ad = a.extract_u64(16);
        let bd = b.extract_u64(16);
        let apart = a.extract_u64(24);
        let bpart = b.extract_u64(24);
        let aapp = a.extract_u64(32);
        let bapp = b.extract_u64(32);
        let amin = a.extract_u64(40);
        let bmin = b.extract_u64(40);
        Bytes::from_u64(if af > bf { af } else { bf })
            .concat(Bytes::from_u64(if ap > bp { ap } else { bp }))
            .concat(Bytes::from_u64(if ad > bd { ad } else { bd }))
            .concat(Bytes::from_u64(if apart > bpart { apart } else { bpart }))
            .concat(Bytes::from_u64(if aapp > bapp { aapp } else { bapp }))
            .concat(Bytes::from_u64(if amin > bmin { amin } else { bmin }))
    }

    fn getProposalSettings(&self, t: u8, data: Bytes) -> Bytes {
        if t == GUILD_ACTION_CONSENSUS {
            return self.consensus_action_settings_bytes(self.consensusActionCode(data));
        }
        if t == GUILD_ACTION_EXECUTE_PLUGIN {
            let action = arc4::decode::<GuildProposalExecution>(data);
            let key = GuildPluginKey {
                plugin: action.plugin,
                escrow: action.escrow,
            };
            logged_assert!(self.plugins.exists(key), "errGacn");
            return intrinsics::box_get(self.plugins.box_key(key)).0;
        }
        if t == GUILD_ACTION_SET_PROPOSAL_SETTINGS {
            let update = arc4::decode::<GuildProposalSetSettings>(data);
            let target = update.actionType;
            if self.isConfigurableAction(target) {
                return self.strongerSettings(
                    Self::raw_settings_global(self.update_guild_proposal_settings),
                    self.classSettings(target),
                );
            }
            return Self::raw_settings_global(self.update_guild_proposal_settings);
        }
        if t == GUILD_ACTION_SET_CONSENSUS_ACTION_SETTINGS {
            let action = arc4::decode::<GuildProposalConsensusActionSettings>(data);
            return self.strongerSettings(
                Self::raw_settings_global(self.update_guild_proposal_settings),
                self.consensus_action_settings_bytes(action.code),
            );
        }
        if t == GUILD_ACTION_SET_PLUGIN_SETTINGS {
            let update = arc4::decode::<GuildProposalSetPluginSettings>(data);
            let key = GuildPluginKey {
                plugin: update.plugin,
                escrow: update.escrow,
            };
            if self.plugins.exists(key) {
                return self.strongerSettings(
                    Self::raw_settings_global(self.add_plugin_proposal_settings),
                    intrinsics::box_get(self.plugins.box_key(key)).0,
                );
            }
            return Self::raw_settings_global(self.add_plugin_proposal_settings);
        }
        self.classSettings(t)
    }

    fn requireAttainable(
        &self,
        proposalID: u64,
        current: GuildProposalSettings,
        next: GuildProposalSettings,
    ) {
        if !self.proposals.exists(proposalID) || self.proposals.get(proposalID).votingTs == 0 {
            return;
        }
        let raisesMinimum = next.minimumApprovals > current.minimumApprovals;
        let raisesParticipation = next.participation > current.participation;
        let raisesApproval = next.approval > current.approval;
        if !raisesMinimum && !raisesParticipation && !raisesApproval {
            return;
        }
        let ballot = self.get_ballot_raw(proposalID);
        arc4::validate_bytes::<GuildConsensusBallot>(ballot);
        let approvals = ballot.extract_u64(49);
        let decisives = ballot.extract_u64(57);
        let abstains = ballot.extract_u64(65);
        let eligiblePower = ballot.extract_u64(9);
        let decisive = approvals + decisives;
        logged_assert!(
            !raisesMinimum || next.minimumApprovals <= approvals,
            "errGlko"
        );
        logged_assert!(
            !raisesParticipation
                || self.productAtLeast(
                    decisive + abstains,
                    ONE_HUNDRED_PERCENT,
                    eligiblePower,
                    next.participation
                ),
            "errGlko"
        );
        logged_assert!(
            !raisesApproval
                || self.productAtLeast(
                    approvals,
                    ONE_HUNDRED_PERCENT,
                    decisive,
                    next.approval
                ),
            "errGlko"
        );
    }

    fn productAtLeast(&self, a: u64, b: u64, c: u64, d: u64) -> bool {
        let (ah, al) = ops::mulw(a, b);
        let (ch, cl) = ops::mulw(c, d);
        ah > ch || (ah == ch && al >= cl)
    }

    fn requiresWallet(&self, action: (u8, Bytes)) -> bool {
        let t = action.0;
        if self.isUpdateGuildAction(t) || t == GUILD_ACTION_SET_PLUGIN_SETTINGS {
            return false;
        }
        if t == GUILD_ACTION_REMOVE_EXECUTION {
            let decoded = arc4::decode::<GuildProposalRemoveExecution>(action.1);
            return !self.executions.exists(decoded.executionKey.as_bytes());
        }
        true
    }

    fn validateAction(&self, action: (u8, Bytes)) {
        let t = action.0;
        let data = action.1;
        let _ = self.getProposalSettings(t, data);

        if self.state.get().as_u64() == GUILD_STATE_DRAFT {
            logged_assert!(
                t != GUILD_ACTION_UPGRADE_APP && t != GUILD_ACTION_EXECUTE_PLUGIN,
                "errGacn"
            );
        }

        if t == GUILD_ACTION_ADD_PLUGIN
            || t == GUILD_ACTION_ADD_NAMED_PLUGIN
            || t == GUILD_ACTION_REMOVE_PLUGIN
            || t == GUILD_ACTION_REMOVE_NAMED_PLUGIN
        {
            logged_assert!(self.plugin_set_locked.get() == 0, "errGplk");
        }

        if self.requiresWallet(action) {
            self.requireWallet();
        }

        match t {
            GUILD_ACTION_ADD_PLUGIN => {
                let plugin = arc4::decode::<GuildProposalAddPlugin>(data);
                self.validatePluginSettingsFields(
                    plugin.caller,
                    plugin.escrow,
                    plugin.delegationType,
                    plugin.useRounds,
                    plugin.useExecutionKey,
                    plugin.coverFees,
                    plugin.defaultToEscrow,
                    plugin.fee,
                    plugin.power,
                    plugin.duration,
                    plugin.participation,
                    plugin.approval,
                    plugin.minimumApprovals,
                );
            }
            GUILD_ACTION_ADD_NAMED_PLUGIN => {
                let plugin = arc4::decode::<GuildProposalAddNamedPlugin>(data);
                self.validatePluginSettingsFields(
                    plugin.caller,
                    plugin.escrow,
                    plugin.delegationType,
                    plugin.useRounds,
                    plugin.useExecutionKey,
                    plugin.coverFees,
                    plugin.defaultToEscrow,
                    plugin.fee,
                    plugin.power,
                    plugin.duration,
                    plugin.participation,
                    plugin.approval,
                    plugin.minimumApprovals,
                );
            }
            GUILD_ACTION_SET_PROPOSAL_SETTINGS => {
                let update = arc4::decode_unchecked::<GuildProposalSetSettings>(data);
                self.validateSettings(update.settings);
                logged_assert!(
                    self.isConfigurableAction(update.actionType),
                    "errGacn"
                );
            }
            GUILD_ACTION_SET_PROPOSAL_ACTION_LIMIT => {
                let limit = arc4::decode::<GuildProposalSetActionLimit>(data).limit;
                logged_assert!(
                    limit > 0 && limit <= MAX_GUILD_PROPOSAL_ACTIONS,
                    "errGmax"
                );
            }
            GUILD_ACTION_SET_CONSENSUS_ACTION_SETTINGS => {
                let action = arc4::decode_unchecked::<GuildProposalConsensusActionSettings>(data);
                self.validateSettings(action.settings);
            }
            GUILD_ACTION_SET_FEE_ASSET => {
                let asset = arc4::decode::<GuildProposalSetFeeAsset>(data).asset;
                if asset != 0 {
                    self.requireAsset(asset);
                }
            }
            GUILD_ACTION_CONSENSUS => {
                let _ = self.consensusActionMbr(data);
            }
            GUILD_ACTION_CHANGE_ADMIN => {
                let admin = arc4::decode::<GuildProposalChangeAdmin>(data).admin;
                logged_assert!(
                    admin != global::zero_address()
                        && admin != global::current_application_address(),
                    "errGadm"
                );
            }
            GUILD_ACTION_SET_PLUGIN_SETTINGS => {
                let update = arc4::decode_unchecked::<GuildProposalSetPluginSettings>(data);
                let key = GuildPluginKey {
                    plugin: update.plugin,
                    escrow: update.escrow,
                };
                logged_assert!(self.plugins.exists(key), "errGacn");
                self.validateSettings(update.settings);
            }
            GUILD_ACTION_UPGRADE_APP => {
                let upgrade = arc4::decode::<GuildProposalUpgradeApp>(data);
                self.validateUpgrade(upgrade);
            }
            GUILD_ACTION_EXECUTE_PLUGIN => {
                let execution = arc4::decode_unchecked::<GuildProposalExecution>(data);
                logged_assert!(
                    execution.groups.len() > 0 && execution.firstValid <= execution.lastValid,
                    "errGacn"
                );
            }
            _ => {}
        }
    }

    fn validateUpgrade(&self, upgrade: GuildProposalUpgradeApp) {
        logged_assert!(
            upgrade.app == global::current_application_id().0,
            "errGacn"
        );
        logged_assert!(
            upgrade.groups.len() > 0 && upgrade.firstValid <= upgrade.lastValid,
            "errGacn"
        );
        let mut i = 0u64;
        while i < upgrade.groups.len() {
            logged_assert!(
                upgrade.groups.get(i).as_bytes() != Bytes::bzero(32),
                "errGacn"
            );
            i += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn validatePluginSettingsFields(
        &self,
        caller: Address,
        escrow: String,
        delegationType: u8,
        _useRounds: bool,
        useExecutionKey: bool,
        coverFees: bool,
        defaultToEscrow: bool,
        fee: u64,
        power: u64,
        duration: u64,
        participation: u64,
        approval: u64,
        minimumApprovals: u64,
    ) {
        let openCaller = caller == global::zero_address();
        logged_assert!(
            !(delegationType == DELEGATION_TYPE_SELF && openCaller),
            "errGacn"
        );
        logged_assert!(
            !(useExecutionKey && !openCaller),
            "errGacn"
        );
        logged_assert!(
            !(coverFees && openCaller && !useExecutionKey),
            "errGacn"
        );
        logged_assert!(
            !(defaultToEscrow && escrow.is_empty()),
            "errGacn"
        );
        if useExecutionKey {
            self.validateSettings(GuildProposalSettings {
                fee,
                power,
                duration,
                participation,
                approval,
                minimumApprovals,
            });
        }
    }

    fn validateActions(&self, actions: DynamicArray<(u8, Bytes)>) {
        logged_assert!(actions.len() > 0, "errGacn");
        logged_assert!(
            actions.len() <= self.proposal_action_limit.get(),
            "errGmax"
        );
        self.validateEachAction(actions);
    }

    fn validateEachAction(&self, actions: DynamicArray<(u8, Bytes)>) {
        let mut i = 0u64;
        while i < actions.len() {
            self.validateAction(actions.get(i));
            i += 1;
        }
    }

    fn validEditOrSubmit(&self, proposalID: u64) -> bool {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        let proposal = self.proposals.get(proposalID);
        proposal.status == PROPOSAL_STATUS_DRAFT && tx::sender() == proposal.creator
    }

    fn nextProposalID(&self) -> u64 {
        let id = self.proposal_id.get();
        self.proposal_id.set(id + 1);
        id
    }

    fn governancePower(&self, account: Address, evidence: Bytes, requiredThrough: u64) -> u64 {
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_PROPOSAL_POWER())
            .args((account, evidence, requiredThrough))
            .submit_ret::<u64>()
    }

    #[allow(clippy::too_many_arguments)]
    fn createOrUpdateProposal(
        &self,
        mut id: u64,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        feesPaid: u64,
        feeTokensPaid: u64,
        payer: Address,
        feeTokenPayer: Address,
        powerRequired: u64,
        proposerPower: u64,
    ) -> u64 {
        if self.state.get().as_u64() == GUILD_STATE_DRAFT {
            self.requireCreatorDraft();
            id = self.nextProposalID();
            self.proposals.set(
                id,
                GuildProposal {
                    status: PROPOSAL_STATUS_APPROVED,
                    cid,
                    creator: tx::sender(),
                    payer,
                    feeTokenPayer,
                    votingTs: 0,
                    created: global::latest_timestamp(),
                    feesPaid,
                    feeAsset: self.fee_asset.get(),
                    feeTokensPaid,
                    actions,
                },
            );
            return id;
        }

        logged_assert!(
            proposerPower >= powerRequired,
            "errGpwr"
        );
        let created: u64;
        if id == 0 {
            id = self.nextProposalID();
            created = global::latest_timestamp();
        } else {
            created = self.proposals.get(id).created;
        }

        self.proposals.set(
            id,
            GuildProposal {
                status: PROPOSAL_STATUS_DRAFT,
                cid,
                creator: tx::sender(),
                payer,
                feeTokenPayer,
                votingTs: 0,
                created,
                feesPaid,
                feeAsset: self.fee_asset.get(),
                feeTokensPaid,
                actions,
            },
        );
        id
    }

    fn activate(&self, partial: bool) {
        self.requireCreatorDraft();
        if !partial {
            self.requireWallet();
        }
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_VALIDATE_ACTIVATION()).submit();
        self.state.set(arc4::UInt8::from_u64(if partial {
            GUILD_STATE_PARTIALLY_INITIALIZED
        } else {
            GUILD_STATE_FULLY_INITIALIZED
        }));
    }

    fn setSettingsForAction(
        &self,
        t: u8,
        settings: GuildProposalSettings,
        proposalID: u64,
    ) {
        self.validateSettings(settings);
        self.requireAttainable(
            proposalID,
            GuildProposalSettings::from_bytes_unchecked(self.classSettings(t)),
            settings,
        );
        if self.isUpdateGuildAction(t) {
            self.update_guild_proposal_settings.set(settings);
            return;
        }
        match t {
            GUILD_ACTION_UPGRADE_APP
            | GUILD_ACTION_UPDATE_WALLET
            | GUILD_ACTION_CHANGE_ADMIN => self.upgrade_app_proposal_settings.set(settings),
            GUILD_ACTION_ADD_PLUGIN
            | GUILD_ACTION_ADD_NAMED_PLUGIN
            | GUILD_ACTION_SET_PLUGIN_SETTINGS => self.add_plugin_proposal_settings.set(settings),
            GUILD_ACTION_REMOVE_EXECUTION => {
                self.remove_execution_proposal_settings.set(settings)
            }
            GUILD_ACTION_REMOVE_PLUGIN | GUILD_ACTION_REMOVE_NAMED_PLUGIN => {
                self.remove_plugin_proposal_settings.set(settings)
            }
            GUILD_ACTION_ADD_ALLOWANCES => self.add_allowances_proposal_settings.set(settings),
            GUILD_ACTION_REMOVE_ALLOWANCES => {
                self.remove_allowances_proposal_settings.set(settings)
            }
            GUILD_ACTION_NEW_ESCROW => self.new_escrow_proposal_settings.set(settings),
            GUILD_ACTION_TOGGLE_ESCROW_LOCK
            | GUILD_ACTION_RECLAIM
            | GUILD_ACTION_DELETE_ESCROW => {
                self.toggle_escrow_lock_proposal_settings.set(settings)
            }
            _ => logged_err!("errGacn"),
        }
    }

    fn addPlugin(&self, data: GuildProposalAddNamedPlugin) {
        logged_assert!(self.plugin_set_locked.get() == 0, "errGplk");
        let plugin = data;
        let escrowKey = if plugin.defaultToEscrow {
            String::empty()
        } else {
            plugin.escrow
        };
        if plugin.useExecutionKey && plugin.caller == global::zero_address() {
            self.plugins.set(
                GuildPluginKey {
                    plugin: plugin.plugin,
                    escrow: escrowKey,
                },
                GuildProposalSettings {
                    fee: plugin.fee,
                    power: plugin.power,
                    duration: plugin.duration,
                    participation: plugin.participation,
                    approval: plugin.approval,
                    minimumApprovals: plugin.minimumApprovals,
                },
            );
        }

        let wallet = self.wallet.get();
        if !plugin.name.is_empty() {
            AbiCall::new(wallet, SEL_ACCOUNT_ADD_NAMED_PLUGIN())
                .args((
                    plugin.name,
                    plugin.plugin,
                    plugin.caller,
                    plugin.escrow,
                    false,
                    plugin.delegationType,
                    plugin.lastValid,
                    plugin.cooldown,
                    plugin.methods,
                    plugin.useRounds,
                    plugin.useExecutionKey,
                    plugin.coverFees,
                    false,
                    plugin.defaultToEscrow,
                ))
                .submit();
        } else {
            AbiCall::new(wallet, SEL_ACCOUNT_ADD_PLUGIN())
                .args((
                    plugin.plugin,
                    plugin.caller,
                    plugin.escrow,
                    false,
                    plugin.delegationType,
                    plugin.lastValid,
                    plugin.cooldown,
                    plugin.methods,
                    plugin.useRounds,
                    plugin.useExecutionKey,
                    plugin.coverFees,
                    false,
                    plugin.defaultToEscrow,
                ))
                .submit();
        }

        if !plugin.escrow.is_empty() && plugin.allowances.len() > 0 {
            AbiCall::new(wallet, SEL_ACCOUNT_ADD_ALLOWANCES())
                .args((plugin.escrow, plugin.allowances))
                .submit();
        }
    }

    fn removePlugin(&self, data: GuildProposalRemoveNamedPlugin) {
        logged_assert!(self.plugin_set_locked.get() == 0, "errGplk");
        let wallet = self.wallet.get();
        if !data.name.is_empty() {
            let key: WalletPluginKey = AbiCall::new(wallet, SEL_ACCOUNT_GET_NAMED_PLUGIN_KEY())
                .args((data.name,))
                .submit_ret::<WalletPluginKey>();
            logged_assert!(
                key.plugin == data.plugin
                    && key.caller == data.caller
                    && key.escrow == data.escrow,
                "errGacn"
            );
        }
        let key = GuildPluginKey {
            plugin: data.plugin,
            escrow: data.escrow,
        };
        if data.caller == global::zero_address() && self.plugins.exists(key) {
            let _ = self.plugins.delete(key);
            self.forwardFee(self.pluginMbr(data.escrow));
        }
        if !data.name.is_empty() {
            AbiCall::new(wallet, SEL_ACCOUNT_REMOVE_NAMED_PLUGIN())
                .args((data.name,))
                .submit();
        } else {
            AbiCall::new(wallet, SEL_ACCOUNT_REMOVE_PLUGIN())
                .args((data.plugin, data.caller, data.escrow))
                .submit();
        }
    }

    fn createWallet(&self, nickname: String, salt: FixedBytes<32>) -> u64 {
        logged_assert!(!self.wallet.exists(), "errGwst");
        let walletFactory = self.wallet_factory.get();
        let cost = self.setupCost();
        let walletID: u64 = AbiCall::new(walletFactory, SEL_ACCOUNT_FACTORY_NEW_ACCOUNT())
            .txns((AbiPayment::new(walletFactory.address(), cost),))
            .args((
                global::zero_address(),
                global::current_application_address(),
                nickname,
                global::zero_address(),
                salt,
                String::empty(),
                false,
                0u64,
                DynamicArray::<u64>::new(),
                DynamicArray::<PluginInstall>::new(),
            ))
            .submit_ret::<u64>();

        self.wallet.set(AppId(walletID));
        if self.fee_asset.get() != 0 {
            self.optInTreasury(self.fee_asset.get());
        }
        walletID
    }

    // =========================================================================
    // Guild configuration methods
    // =========================================================================

    #[puya_sdk::method(readonly)]
    pub fn consensusConfigurationMbr(&self, config: Bytes) -> u64 {
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_CONFIGURATION_MBR())
            .args((config,))
            .submit_ret::<u64>()
    }

    #[puya_sdk::method]
    pub fn configureConsensus(&self, mbrPayment: PaymentTxn, config: Bytes) {
        self.requireCreatorDraft();
        let amount = self.consensusConfigurationMbr(config);
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == amount,
            "errGpay"
        );
        let before = global::current_application_address().balance();
        let consensus = self.consensus.get();
        AbiCall::new(consensus, SEL_CONSENSUS_CONFIGURE())
            .txns((AbiPayment::new(consensus.address(), amount),))
            .args((config,))
            .submit();
        let after = global::current_application_address().balance();
        self.refund(
            mbrPayment.sender(),
            if after + amount > before {
                after + amount - before
            } else {
                0
            },
        );
    }

    #[puya_sdk::method]
    pub fn setup(&self, nickname: String, salt: FixedBytes<32>) -> u64 {
        self.requireCreatorDraft();
        self.createWallet(nickname, salt)
    }

    #[puya_sdk::method]
    pub fn setProposalSettings(&self, actionType: u8, settings: GuildProposalSettings) {
        self.requireCreatorDraft();
        self.setSettingsForAction(actionType, settings, 0);
    }

    #[puya_sdk::method]
    pub fn setConsensusActionSettings(&self, code: u64, settings: GuildProposalSettings) {
        self.requireCreatorDraft();
        self.validateSettings(settings);
        self.consensus_actions.set(code, settings);
    }

    #[puya_sdk::method]
    pub fn setProposalActionLimit(&self, limit: u64) {
        self.requireCreatorDraft();
        logged_assert!(
            limit > 0 && limit <= MAX_GUILD_PROPOSAL_ACTIONS,
            "errGmax"
        );
        self.proposal_action_limit.set(limit);
    }

    #[puya_sdk::method]
    pub fn setFeeAsset(&self, mbrPayment: PaymentTxn, asset: u64) {
        self.requireCreatorDraft();
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == self.feeAssetMbr(asset),
            "errGpay"
        );
        self.applyFeeAsset(asset);
    }

    #[puya_sdk::method]
    pub fn lockPluginSet(&self) {
        self.requireCreatorDraft();
        self.plugin_set_locked.set(1);
    }

    #[puya_sdk::method]
    pub fn partiallyInitialize(&self) {
        self.activate(true);
    }

    #[puya_sdk::method]
    pub fn initialize(&self) {
        self.activate(false);
    }

    // =========================================================================
    // Proposal methods
    // =========================================================================

    #[puya_sdk::method]
    pub fn newProposal(
        &self,
        payment: PaymentTxn,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        evidence: Bytes,
    ) -> u64 {
        self.draftProposal(payment, tx::sender(), 0, cid, actions, evidence)
    }

    #[puya_sdk::method]
    pub fn newProposalWithFeeAsset(
        &self,
        payment: PaymentTxn,
        feePayment: AssetTransferTxn,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        evidence: Bytes,
    ) -> u64 {
        logged_assert!(self.fee_asset.get() != 0, "errGpay");
        let cost = self.proposal_cost_bytes(actions);
        self.requireTokenPayment(
            feePayment,
            self.fee_asset.get(),
            self.tokenFee(cost),
        );
        self.draftProposal(
            payment,
            feePayment.sender(),
            feePayment.asset_amount(),
            cid,
            actions,
            evidence,
        )
    }

    fn requireTokenPayment(&self, feePayment: AssetTransferTxn, asset: u64, amount: u64) {
        logged_assert!(
            feePayment.asset_sender() == global::zero_address()
                && feePayment.asset_receiver() == global::current_application_address()
                && feePayment.xfer_asset() == AssetId(asset)
                && feePayment.asset_amount() == amount
                && feePayment.asset_close_to() == global::zero_address()
                && feePayment.rekey_to() == global::zero_address(),
            "errGpay"
        );
    }

    fn draftProposal(
        &self,
        payment: PaymentTxn,
        tokenPayer: Address,
        tokensPaid: u64,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        evidence: Bytes,
    ) -> u64 {
        let cost = self.proposal_cost_bytes(actions);
        let total = cost.extract_u64(0);
        let bootstrap = self.state.get().as_u64() == GUILD_STATE_DRAFT;
        let fee: u64 = if bootstrap { 0 } else { total };
        logged_assert!(tokensPaid == self.tokenFee(cost), "errGpay");
        logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == fee,
            "errGpay"
        );
        self.validateActions(actions);
        let proposerPower: u64 = if bootstrap {
            0
        } else {
            self.governancePower(
                tx::sender(),
                evidence,
                global::latest_timestamp() + cost.extract_u64(32),
            )
        };
        let id = self.createOrUpdateProposal(
            0,
            cid,
            actions,
            fee,
            tokensPaid,
            if fee > 0 { payment.sender() } else { tx::sender() },
            if tokensPaid > 0 { tokenPayer } else { tx::sender() },
            cost.extract_u64(24),
            proposerPower,
        );
        if !bootstrap {
            self.reserved
                .set(self.reserved.get() + self.draftReserve(fee, actions));
            self.reserveTokens(cost.extract_u64(64), tokensPaid);
        }
        id
    }

    fn requireCurrentFeeAsset(&self, proposal: GuildProposal) {
        logged_assert!(
            proposal.feeAsset == self.fee_asset.get(),
            "errGfas"
        );
    }

    #[puya_sdk::method]
    pub fn editProposal(
        &self,
        id: u64,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        evidence: Bytes,
    ) {
        logged_assert!(self.validEditOrSubmit(id), "errGpst");
        let previous = self.proposals.get(id);
        self.requireCurrentFeeAsset(previous);
        let cost = self.proposal_cost_bytes(actions);
        logged_assert!(
            cost.extract_u64(0) <= previous.feesPaid
                && self.tokenFee(cost) <= previous.feeTokensPaid,
            "errGpay"
        );
        self.validateActions(actions);
        let proposerPower = self.governancePower(
            tx::sender(),
            evidence,
            global::latest_timestamp() + cost.extract_u64(32),
        );
        self.createOrUpdateProposal(
            id,
            cid,
            actions,
            previous.feesPaid,
            previous.feeTokensPaid,
            previous.payer,
            previous.feeTokenPayer,
            cost.extract_u64(24),
            proposerPower,
        );
        self.reserved.set(
            self.reserved.get() + self.draftReserve(previous.feesPaid, actions)
                - self.draftReserve(previous.feesPaid, previous.actions),
        );
    }

    #[puya_sdk::method]
    pub fn editProposalWithPayment(
        &self,
        payment: PaymentTxn,
        id: u64,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        evidence: Bytes,
    ) {
        logged_assert!(self.validEditOrSubmit(id), "errGpst");
        let previous = self.proposals.get(id);
        self.requireCurrentFeeAsset(previous);
        let cost = self.proposal_cost_bytes(actions);
        let total = cost.extract_u64(0);
        logged_assert!(
            total > previous.feesPaid
                && self.tokenFee(cost) <= previous.feeTokensPaid,
            "errGpay"
        );
        logged_assert!(payment.sender() == previous.payer, "errGpyr");
        logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == total - previous.feesPaid,
            "errGpay"
        );
        self.validateActions(actions);
        let proposerPower = self.governancePower(
            tx::sender(),
            evidence,
            global::latest_timestamp() + cost.extract_u64(32),
        );
        self.createOrUpdateProposal(
            id,
            cid,
            actions,
            total,
            previous.feeTokensPaid,
            previous.payer,
            previous.feeTokenPayer,
            cost.extract_u64(24),
            proposerPower,
        );
        self.reserved.set(
            self.reserved.get() + self.draftReserve(total, actions)
                - self.draftReserve(previous.feesPaid, previous.actions),
        );
    }

    #[puya_sdk::method]
    pub fn editProposalWithFeeAsset(
        &self,
        payment: PaymentTxn,
        feePayment: AssetTransferTxn,
        id: u64,
        cid: FixedBytes<36>,
        actions: DynamicArray<(u8, Bytes)>,
        evidence: Bytes,
    ) {
        logged_assert!(self.validEditOrSubmit(id), "errGpst");
        let previous = self.proposals.get(id);
        self.requireCurrentFeeAsset(previous);
        let cost = self.proposal_cost_bytes(actions);
        let total = cost.extract_u64(0);
        let tokenFee = self.tokenFee(cost);
        logged_assert!(
            tokenFee > previous.feeTokensPaid,
            "errGpay"
        );
        logged_assert!(
            previous.feeTokensPaid == 0 || feePayment.sender() == previous.feeTokenPayer,
            "errGpyr"
        );
        self.requireTokenPayment(
            feePayment,
            previous.feeAsset,
            tokenFee - previous.feeTokensPaid,
        );
        let feesPaid: u64 = if total > previous.feesPaid {
            total
        } else {
            previous.feesPaid
        };
        logged_assert!(
            feesPaid == previous.feesPaid || payment.sender() == previous.payer,
            "errGpyr"
        );
        logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == feesPaid - previous.feesPaid,
            "errGpay"
        );
        self.validateActions(actions);
        let proposerPower = self.governancePower(
            tx::sender(),
            evidence,
            global::latest_timestamp() + cost.extract_u64(32),
        );
        self.createOrUpdateProposal(
            id,
            cid,
            actions,
            feesPaid,
            tokenFee,
            previous.payer,
            feePayment.sender(),
            cost.extract_u64(24),
            proposerPower,
        );
        self.reserved.set(
            self.reserved.get() + self.draftReserve(feesPaid, actions)
                - self.draftReserve(previous.feesPaid, previous.actions),
        );
        self.reserveTokens(previous.feeAsset, tokenFee - previous.feeTokensPaid);
    }

    #[puya_sdk::method]
    pub fn deleteProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        let proposal = self.proposals.get(proposalID);
        let bootstrap = proposal.votingTs == 0
            && (proposal.status == PROPOSAL_STATUS_APPROVED
                || proposal.status == PROPOSAL_STATUS_EXECUTED);
        logged_assert!(
            proposal.status == PROPOSAL_STATUS_DRAFT || bootstrap,
            "errGpst"
        );
        logged_assert!(tx::sender() == proposal.creator, "errGcrt");

        let payer = proposal.payer;
        let feeTokenPayer = proposal.feeTokenPayer;
        let feeAsset = proposal.feeAsset;
        let mut refund: u64 = proposal.feesPaid;
        let mut tokenRefund: u64 = 0;
        if bootstrap {
            refund = self.proposalMbr(proposal.actions);
        } else {
            self.reserved.set(
                self.reserved.get() - self.draftReserve(proposal.feesPaid, proposal.actions),
            );
            tokenRefund = proposal.feeTokensPaid;
            self.releaseTokens(feeAsset, tokenRefund);
        }
        let _ = self.proposals.delete(proposalID);
        self.refund(payer, refund);
        self.refundTokens(feeTokenPayer, feeAsset, tokenRefund);
    }

    #[puya_sdk::method]
    pub fn submitProposal(&self, proposalID: u64, evidence: Bytes) {
        logged_assert!(
            self.state.get().as_u64() != GUILD_STATE_DRAFT,
            "errGact"
        );
        logged_assert!(self.validEditOrSubmit(proposalID), "errGpst");
        let proposal = self.proposals.get(proposalID);
        self.requireCurrentFeeAsset(proposal);
        let cost = self.proposal_cost_bytes(proposal.actions);
        let total = cost.extract_u64(0);
        let tokenFee = self.tokenFee(cost);
        let duration = cost.extract_u64(32);
        logged_assert!(
            proposal.feesPaid >= total && proposal.feeTokensPaid >= tokenFee,
            "errGpay"
        );
        logged_assert!(
            self.governancePower(
                tx::sender(),
                evidence,
                global::latest_timestamp() + duration
            ) >= cost.extract_u64(24),
            "errGpwr"
        );
        let requirements = GuildConsensusRequirements {
            participation: cost.extract_u64(40),
            approval: cost.extract_u64(48),
            minimumApprovals: cost.extract_u64(56),
        };
        let consensus = self.consensus.get();
        let ballotMbr: u64 = AbiCall::new(consensus, SEL_CONSENSUS_BALLOT_MBR())
            .submit_ret::<u64>();
        AbiCall::new(consensus, SEL_CONSENSUS_OPEN_PROPOSAL())
            .txns((AbiPayment::new(consensus.address(), ballotMbr),))
            .args((
                proposalID,
                global::latest_timestamp() + duration,
                requirements,
            ))
            .submit();

        let algoFee = self.algoFee(cost);
        let held: u64 = total - (self.proposalMbr(proposal.actions) + ballotMbr + algoFee);
        let surplus: u64 = proposal.feesPaid - total;
        self.reserved
            .set(self.reserved.get() - ballotMbr - algoFee - surplus);
        self.releaseTokens(proposal.feeAsset, proposal.feeTokensPaid);
        let votingTs = global::latest_timestamp();
        let proposalBox = self.proposals.box_at(proposalID);
        proposalBox.field_feesPaid().set(held);
        proposalBox.field_feeTokensPaid().set(0u64);
        proposalBox.field_votingTs().set(votingTs);
        proposalBox.field_status().set(PROPOSAL_STATUS_VOTING);
        self.refund(proposal.payer, surplus);
        self.refundTokens(
            proposal.feeTokenPayer,
            proposal.feeAsset,
            proposal.feeTokensPaid - tokenFee,
        );
        self.forwardFee(algoFee);
        self.forwardTokenFee(proposal.feeAsset, tokenFee);
    }

    #[puya_sdk::method]
    pub fn voteProposal(
        &self,
        mbrPayment: PaymentTxn,
        proposalID: u64,
        vote: u8,
        evidence: Bytes,
    ) {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        logged_assert!(
            self.proposals.get(proposalID).status == PROPOSAL_STATUS_VOTING,
            "errGpst"
        );
        let cost = self.nextVoteCost(proposalID, tx::sender());
        let sponsor: u64 = if cost > 0 {
            sponsor_cost(mbrPayment.sender(), tx::sender())
        } else {
            0
        };
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == cost + sponsor,
            "errGpay"
        );
        if sponsor > 0 {
            record_payer(
                self.voteRecord(proposalID, tx::sender()),
                mbrPayment.sender(),
                tx::sender(),
            );
        }
        let consensus = self.consensus.get();
        AbiCall::new(consensus, SEL_CONSENSUS_VOTE())
            .txns((AbiPayment::new(consensus.address(), cost),))
            .args((tx::sender(), proposalID, vote, evidence))
            .submit();
    }

    fn nextVoteCost(&self, proposalID: u64, voter: Address) -> u64 {
        let voted: bool = AbiCall::new(self.consensus.get(), SEL_CONSENSUS_HAS_VOTED())
            .args((proposalID, voter))
            .submit_ret::<bool>();
        if voted { 0 } else { GUILD_VOTE_MBR }
    }

    #[puya_sdk::method]
    pub fn finalizeProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        let proposal = self.proposals.get(proposalID);
        logged_assert!(
            proposal.status == PROPOSAL_STATUS_VOTING,
            "errGpst"
        );
        let result: GuildConsensusResult =
            AbiCall::new(self.consensus.get(), SEL_CONSENSUS_RESOLVE_PROPOSAL())
                .args((proposalID,))
                .submit_ret::<GuildConsensusResult>();
        if result.approved {
            self.proposals
                .box_at(proposalID)
                .field_status()
                .set(PROPOSAL_STATUS_APPROVED);
        } else {
            self.proposals
                .box_at(proposalID)
                .field_status()
                .set(PROPOSAL_STATUS_REJECTED);
            self.releaseReserve(proposalID, proposal.payer, proposal.feesPaid, 0);
        }
    }

    #[puya_sdk::method]
    pub fn cleanupProposalConsensus(&self, proposalID: u64, voters: DynamicArray<Address>) -> u64 {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        let proposal = self.proposals.get(proposalID);
        logged_assert!(
            proposal.status == PROPOSAL_STATUS_REJECTED
                || proposal.status == PROPOSAL_STATUS_EXECUTED
                || proposal.status == PROPOSAL_STATUS_INVALID,
            "errGpst"
        );
        let before = global::current_application_address().balance();
        let remaining: u64 =
            AbiCall::new(self.consensus.get(), SEL_CONSENSUS_CLEANUP_BALLOT())
                .args((proposalID, voters))
                .submit_ret::<u64>();
        let after = global::current_application_address().balance();
        let received: u64 = if after > before { after - before } else { 0 };
        let mut distributed: u64 = 0;
        let mut i = 0u64;
        while i < voters.len() {
            let voter = voters.get(i);
            let votePayer = release_payer(self.voteRecord(proposalID, voter), voter);
            self.refund(
                votePayer,
                GUILD_VOTE_MBR + sponsor_cost(votePayer, voter),
            );
            distributed += GUILD_VOTE_MBR;
            i += 1;
        }
        if received > distributed {
            self.refund(proposal.payer, received - distributed);
        }
        remaining
    }

    #[puya_sdk::method]
    pub fn cancelProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        let proposal = self.proposals.get(proposalID);
        logged_assert!(
            proposal.status == PROPOSAL_STATUS_APPROVED && proposal.votingTs != 0,
            "errGpst"
        );
        logged_assert!(tx::sender() == proposal.creator, "errGcrt");
        self.proposals
            .box_at(proposalID)
            .field_status()
            .set(PROPOSAL_STATUS_INVALID);
        self.releaseReserve(proposalID, proposal.payer, proposal.feesPaid, 0);
    }

    #[puya_sdk::method]
    pub fn executeProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        let proposal = self.proposals.get(proposalID);
        logged_assert!(
            proposal.status == PROPOSAL_STATUS_APPROVED,
            "errGpst"
        );

        if proposal.votingTs == 0 {
            self.requireCreatorDraft();
        }

        self.validateEachAction(proposal.actions);
        self.proposals
            .box_at(proposalID)
            .field_status()
            .set(PROPOSAL_STATUS_EXECUTED);
        let held = proposal.feesPaid;
        let freeBefore = self.freeBalance();
        let wallet = self.wallet.get();
        let mut i = 0u64;
        while i < proposal.actions.len() {
            let action = proposal.actions.get(i);
            let t = action.0;
            let data = action.1;
            match t {
                GUILD_ACTION_UPGRADE_APP => {
                    let upgrade = arc4::decode_unchecked::<GuildProposalUpgradeApp>(data);
                    self.validateUpgrade(upgrade);
                    let key = upgrade.executionKey.as_bytes();
                    logged_assert!(!self.executions.exists(key), "errGacn");
                    self.executions.set(
                        key,
                        GuildExecutionMetadata {
                            proposalID,
                            index: i,
                        },
                    );
                }
                GUILD_ACTION_EXECUTE_PLUGIN => {
                    let execution = arc4::decode_unchecked::<GuildProposalExecution>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_ADD_EXECUTION_KEY())
                        .args((
                            execution.executionKey,
                            execution.groups,
                            execution.firstValid,
                            execution.lastValid,
                        ))
                        .submit();
                }
                GUILD_ACTION_REMOVE_EXECUTION => {
                    let action = arc4::decode_unchecked::<GuildProposalRemoveExecution>(data);
                    let key = action.executionKey.as_bytes();
                    if self.executions.exists(key) {
                        let metadata = self.executions.get(key);
                        let funder = self.executionFunder(metadata.proposalID);
                        let _ = self.executions.delete(key);
                        self.refund(funder, GUILD_EXECUTION_MBR);
                    } else {
                        AbiCall::new(wallet, SEL_ACCOUNT_REMOVE_EXECUTION_KEY())
                            .args((action.executionKey,))
                            .submit();
                    }
                }
                GUILD_ACTION_ADD_PLUGIN => {
                    let plugin = arc4::decode_unchecked::<GuildProposalAddPlugin>(data);
                    self.addPlugin(GuildProposalAddNamedPlugin {
                        name: String::empty(),
                        plugin: plugin.plugin,
                        caller: plugin.caller,
                        escrow: plugin.escrow,
                        delegationType: plugin.delegationType,
                        lastValid: plugin.lastValid,
                        cooldown: plugin.cooldown,
                        methods: plugin.methods,
                        useRounds: plugin.useRounds,
                        useExecutionKey: plugin.useExecutionKey,
                        coverFees: plugin.coverFees,
                        defaultToEscrow: plugin.defaultToEscrow,
                        fee: plugin.fee,
                        power: plugin.power,
                        duration: plugin.duration,
                        participation: plugin.participation,
                        approval: plugin.approval,
                        minimumApprovals: plugin.minimumApprovals,
                        allowances: plugin.allowances,
                    });
                }
                GUILD_ACTION_ADD_NAMED_PLUGIN => {
                    let plugin = arc4::decode_unchecked::<GuildProposalAddNamedPlugin>(data);
                    self.addPlugin(plugin);
                }
                GUILD_ACTION_REMOVE_PLUGIN => {
                    let action = arc4::decode_unchecked::<GuildProposalRemovePlugin>(data);
                    self.removePlugin(GuildProposalRemoveNamedPlugin {
                        name: String::empty(),
                        plugin: action.plugin,
                        caller: action.caller,
                        escrow: action.escrow,
                    });
                }
                GUILD_ACTION_REMOVE_NAMED_PLUGIN => {
                    let action = arc4::decode_unchecked::<GuildProposalRemoveNamedPlugin>(data);
                    self.removePlugin(action);
                }
                GUILD_ACTION_SET_PLUGIN_SETTINGS => {
                    let action = arc4::decode_unchecked::<GuildProposalSetPluginSettings>(data);
                    let key = GuildPluginKey {
                        plugin: action.plugin,
                        escrow: action.escrow,
                    };
                    logged_assert!(self.plugins.exists(key), "errGacn");
                    self.plugins.set(key, action.settings);
                }
                GUILD_ACTION_ADD_ALLOWANCES => {
                    let action = arc4::decode_unchecked::<GuildProposalAddAllowances>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_ADD_ALLOWANCES())
                        .args((action.escrow, action.allowances))
                        .submit();
                }
                GUILD_ACTION_REMOVE_ALLOWANCES => {
                    let action = arc4::decode_unchecked::<GuildProposalRemoveAllowances>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_REMOVE_ALLOWANCES())
                        .args((action.escrow, action.assets))
                        .submit();
                }
                GUILD_ACTION_NEW_ESCROW => {
                    let action = arc4::decode_unchecked::<GuildProposalNewEscrow>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_NEW_ESCROW())
                        .args((action.escrow, action.address))
                        .submit();
                }
                GUILD_ACTION_TOGGLE_ESCROW_LOCK => {
                    let action = arc4::decode_unchecked::<GuildProposalToggleEscrowLock>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_TOGGLE_ESCROW_LOCK())
                        .args((action.escrow,))
                        .submit();
                }
                GUILD_ACTION_RECLAIM => {
                    let action = arc4::decode_unchecked::<GuildProposalReclaim>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_RECLAIM())
                        .args((action.escrow, action.reclaims))
                        .submit();
                }
                GUILD_ACTION_DELETE_ESCROW => {
                    let action = arc4::decode_unchecked::<GuildProposalDeleteEscrow>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_DELETE_ESCROW())
                        .args((action.escrow,))
                        .submit();
                }
                GUILD_ACTION_SET_PROPOSAL_SETTINGS => {
                    let action = arc4::decode_unchecked::<GuildProposalSetSettings>(data);
                    self.setSettingsForAction(action.actionType, action.settings, proposalID);
                }
                GUILD_ACTION_SET_PROPOSAL_ACTION_LIMIT => {
                    let limit = arc4::decode_unchecked::<GuildProposalSetActionLimit>(data).limit;
                    self.proposal_action_limit.set(limit);
                }
                GUILD_ACTION_NEW_WALLET => {
                    let action = arc4::decode_unchecked::<GuildProposalNewWallet>(data);
                    let _ = self.createWallet(action.nickname, action.salt);
                }
                GUILD_ACTION_CONSENSUS => {
                    let amount = self.consensusActionMbr(data);
                    let consensus = self.consensus.get();
                    AbiCall::new(consensus, SEL_CONSENSUS_APPLY_ACTION())
                        .txns((AbiPayment::new(consensus.address(), amount),))
                        .args((proposalID, data))
                        .submit();
                }
                GUILD_ACTION_SET_CONSENSUS_ACTION_SETTINGS => {
                    let action = arc4::decode_unchecked::<GuildProposalConsensusActionSettings>(data);
                    self.validateSettings(action.settings);
                    self.requireAttainable(
                        proposalID,
                        self.getConsensusActionSettings(action.code),
                        action.settings,
                    );
                    self.consensus_actions.set(action.code, action.settings);
                }
                GUILD_ACTION_UPDATE_WALLET => {
                    logged_assert!(
                        self.wallet_factory.exists(),
                        "errGwlf"
                    );
                    AbiCall::new(self.wallet_factory.get(), SEL_ACCOUNT_FACTORY_UPDATE_WALLET())
                        .args((self.wallet.get().0,))
                        .submit();
                }
                GUILD_ACTION_CHANGE_ADMIN => {
                    let action = arc4::decode_unchecked::<GuildProposalChangeAdmin>(data);
                    AbiCall::new(wallet, SEL_ACCOUNT_CHANGE_ADMIN())
                        .args((action.admin,))
                        .submit();
                    let _ = self.wallet.delete();
                }
                GUILD_ACTION_FULLY_INITIALIZE => {
                    logged_assert!(
                        self.state.get().as_u64() == GUILD_STATE_PARTIALLY_INITIALIZED,
                        "errGpst"
                    );
                    self.requireWallet();
                    self.state.set(arc4::UInt8::from_u64(GUILD_STATE_FULLY_INITIALIZED));
                }
                GUILD_ACTION_LOCK_PLUGIN_SET => {
                    self.plugin_set_locked.set(1);
                }
                GUILD_ACTION_SET_FEE_ASSET => {
                    let asset = arc4::decode_unchecked::<GuildProposalSetFeeAsset>(data).asset;
                    self.applyFeeAsset(asset);
                }
                _ => {
                    logged_err!("errGacn");
                }
            }
            i += 1;
        }

        let freeAfter = self.freeBalance();
        if proposal.votingTs != 0 {
            logged_assert!(freeAfter + held >= freeBefore, "errGpay");
        }
        let baseline: u64 = if freeBefore > held { freeBefore - held } else { 0 };
        let refund: u64 = if freeAfter > baseline { freeAfter - baseline } else { 0 };
        if held > 0 {
            self.reserved.set(self.reserved.get() - held);
            self.proposals
                .box_at(proposalID)
                .field_feesPaid()
                .set(0u64);
        }
        self.refund(proposal.payer, refund);
    }

    #[puya_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        if self.state.get().as_u64() == GUILD_STATE_DRAFT {
            logged_assert!(
                global::caller_application_address() == global::creator_address(),
                "errGfac"
            );
        } else {
            let lease = tx::lease();
            logged_assert!(self.executions.exists(lease), "errGacn");
            let metadata = self.executions.get(lease);
            let proposal = self.proposals.get(metadata.proposalID);
            logged_assert!(
                proposal.status == PROPOSAL_STATUS_EXECUTED,
                "errGpst"
            );
            let action = proposal.actions.get(metadata.index);
            logged_assert!(action.0 == GUILD_ACTION_UPGRADE_APP, "errGacn");
            let upgrade = arc4::decode::<GuildProposalUpgradeApp>(action.1);
            logged_assert!(
                upgrade.app == global::current_application_id().0
                    && upgrade.executionKey.as_bytes() == lease,
                "errGacn"
            );
            logged_assert!(
                global::round() >= upgrade.firstValid && global::round() <= upgrade.lastValid,
                "errGacn"
            );
            let group_id = global_group_id();
            logged_assert!(group_id != Bytes::bzero(32), "errGacn");
            let mut approvedGroup = false;
            let mut i = 0u64;
            while i < upgrade.groups.len() {
                if upgrade.groups.get(i).as_bytes() == group_id {
                    approvedGroup = true;
                }
                i += 1;
            }
            logged_assert!(approvedGroup, "errGacn");
            let _ = self.executions.delete(lease);
            self.refund(proposal.payer, GUILD_EXECUTION_MBR);
        }
        logged_assert!(!newVersion.is_empty(), "errGver");
        self.version.set(newVersion);
    }

    #[puya_sdk::method]
    pub fn sweep(&self) -> u64 {
        logged_assert!(
            self.state.get().as_u64() != GUILD_STATE_DRAFT
                || tx::sender() == self.creator.get(),
            "errGcrt"
        );
        self.requireWallet();
        let free = self.freeBalance();
        let amount: u64 = if free > self.reserved.get() {
            free - self.reserved.get()
        } else {
            0
        };
        let treasury = self.treasury();
        self.pay(treasury, amount);
        amount
    }

    #[puya_sdk::method]
    pub fn sweepFeeTokens(&self, asset: u64) -> u64 {
        logged_assert!(
            self.state.get().as_u64() != GUILD_STATE_DRAFT
                || tx::sender() == self.creator.get(),
            "errGcrt"
        );
        self.requireWallet();
        let amount = self.sweepableFeeTokens(asset);
        logged_assert!(
            amount == 0 || self.treasury().is_opted_in_asset(AssetId(asset)),
            "errGast"
        );
        self.forwardTokenFee(asset, amount);
        amount
    }

    // =========================================================================
    // Read-only methods
    // =========================================================================

    #[puya_sdk::method(readonly)]
    pub fn feeAssetCost(&self, asset: u64) -> u64 {
        self.feeAssetMbr(asset)
    }

    #[puya_sdk::method(readonly)]
    pub fn sweepableFeeTokens(&self, asset: u64) -> u64 {
        let (balance, optedIn) = intrinsics::asset_holding_balance(
            global::current_application_address(),
            AssetId(asset),
        );
        if !optedIn {
            return 0;
        }
        let held: u64 = if self.fee_token_reserves.exists(asset) {
            self.fee_token_reserves.get(asset)
        } else {
            0
        };
        if balance > held { balance - held } else { 0 }
    }

    #[puya_sdk::method(readonly)]
    pub fn setupCost(&self) -> u64 {
        AbiCall::new(self.wallet_factory.get(), SEL_ACCOUNT_FACTORY_COST())
            .submit_ret::<u64>()
    }

    fn proposal_cost_bytes(&self, actions: DynamicArray<(u8, Bytes)>) -> Bytes {
        let consensus = self.consensus.get();
        let ballotMbr: u64 = AbiCall::new(consensus, SEL_CONSENSUS_BALLOT_MBR())
            .submit_ret::<u64>();
        let mut mbr: u64 = self.proposalMbr(actions) + ballotMbr;
        let mut info = GuildProposalCostInfo {
            total: 0,
            mbr: 0,
            fee: 0,
            power: 0,
            duration: 0,
            participation: 0,
            approval: 0,
            minimumApprovals: 0,
            feeAsset: self.fee_asset.get(),
        };

        let mut i = 0u64;
        while i < actions.len() {
            let action = actions.get(i);
            let settings = self.getProposalSettings(action.0, action.1);
            let fee = settings.extract_u64(0);
            info.total += fee;
            info.fee += fee;

            if action.0 == GUILD_ACTION_UPGRADE_APP {
                mbr += GUILD_EXECUTION_MBR;
            } else if action.0 == GUILD_ACTION_NEW_WALLET {
                mbr += self.setupCost();
                if self.fee_asset.get() != 0 {
                    mbr += global::asset_opt_in_min_balance();
                }
            } else if action.0 == GUILD_ACTION_SET_FEE_ASSET {
                if arc4::decode::<GuildProposalSetFeeAsset>(action.1).asset != 0 {
                    mbr += 2 * global::asset_opt_in_min_balance() + GUILD_FEE_TOKEN_RESERVE_MBR;
                }
            } else if action.0 == GUILD_ACTION_ADD_PLUGIN {
                let plugin = arc4::decode::<GuildProposalAddPlugin>(action.1);
                if plugin.useExecutionKey && plugin.caller == global::zero_address() {
                    mbr += self.pluginMbr(if plugin.defaultToEscrow {
                        String::empty()
                    } else {
                        plugin.escrow
                    });
                }
            } else if action.0 == GUILD_ACTION_ADD_NAMED_PLUGIN {
                let plugin = arc4::decode::<GuildProposalAddNamedPlugin>(action.1);
                if plugin.useExecutionKey && plugin.caller == global::zero_address() {
                    mbr += self.pluginMbr(if plugin.defaultToEscrow {
                        String::empty()
                    } else {
                        plugin.escrow
                    });
                }
            } else if action.0 == GUILD_ACTION_CONSENSUS {
                mbr += self.consensusActionMbr(action.1);
            } else if action.0 == GUILD_ACTION_SET_CONSENSUS_ACTION_SETTINGS {
                let code =
                    arc4::decode_unchecked::<GuildProposalConsensusActionSettings>(action.1).code;
                if !self.consensus_actions.exists(code) {
                    mbr += GUILD_CONSENSUS_ACTION_SETTINGS_MBR;
                }
            }

            let power = settings.extract_u64(8);
            if power > info.power {
                info.power = power;
            }
            let duration = settings.extract_u64(16);
            if duration > info.duration {
                info.duration = duration;
            }
            let participation = settings.extract_u64(24);
            if participation > info.participation {
                info.participation = participation;
            }
            let approval = settings.extract_u64(32);
            if approval > info.approval {
                info.approval = approval;
            }
            let minimumApprovals = settings.extract_u64(40);
            if minimumApprovals > info.minimumApprovals {
                info.minimumApprovals = minimumApprovals;
            }
            i += 1;
        }

        info.mbr = mbr;
        info.total = mbr + if info.feeAsset == 0 { info.fee } else { 0 };
        if self.state.get().as_u64() == GUILD_STATE_DRAFT
            && tx::sender() == self.creator.get()
        {
            info.total = 0;
            info.fee = 0;
        }
        info.arc4_encode()
    }

    #[puya_sdk::method(readonly)]
    pub fn proposalCost(&self, actions: DynamicArray<(u8, Bytes)>) -> GuildProposalCostInfo {
        GuildProposalCostInfo::from_bytes_unchecked(self.proposal_cost_bytes(actions))
    }

    #[puya_sdk::method(readonly)]
    pub fn getProposal(&self, proposalID: u64) -> GuildProposal {
        logged_assert!(self.proposals.exists(proposalID), "errGprp");
        self.proposals.get(proposalID)
    }

    fn get_ballot_raw(&self, proposalID: u64) -> Bytes {
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_GET_BALLOT())
            .args((proposalID,))
            .submit_ret::<RawAbiBytes>()
            .0
    }

    #[puya_sdk::method(readonly)]
    pub fn getBallot(&self, proposalID: u64) -> GuildConsensusBallot {
        let raw = self.get_ballot_raw(proposalID);
        arc4::validate_bytes::<GuildConsensusBallot>(raw);
        GuildConsensusBallot::from_bytes_unchecked(raw)
    }

    #[puya_sdk::method(readonly)]
    pub fn mustGetExecution(&self, lease: FixedBytes<32>) -> GuildExecutionMetadata {
        let key = lease.as_bytes();
        logged_assert!(self.executions.exists(key), "errGacn");
        self.executions.get(key)
    }

    fn consensus_action_settings_bytes(&self, code: u64) -> Bytes {
        if self.consensus_actions.exists(code) {
            return intrinsics::box_get(self.consensus_actions.box_key(code)).0;
        }
        Self::raw_settings_global(self.update_guild_proposal_settings)
    }

    #[puya_sdk::method(readonly)]
    pub fn getConsensusActionSettings(&self, code: u64) -> GuildProposalSettings {
        GuildProposalSettings::from_bytes_unchecked(self.consensus_action_settings_bytes(code))
    }

    #[puya_sdk::method(readonly)]
    pub fn voteCost(&self, proposalID: u64, voter: Address) -> u64 {
        self.nextVoteCost(proposalID, voter)
    }

    #[puya_sdk::method(readonly)]
    pub fn voteMbr(&self) -> u64 {
        AbiCall::new(self.consensus.get(), SEL_CONSENSUS_VOTE_MBR()).submit_ret::<u64>()
    }

    #[puya_sdk::method(readonly)]
    pub fn sweepable(&self) -> u64 {
        let free = self.freeBalance();
        if free > self.reserved.get() {
            free - self.reserved.get()
        } else {
            0
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn canChangePluginSet(&self) -> bool {
        self.plugin_set_locked.get() == 0
    }

    #[puya_sdk::method]
    pub fn opUp(&self) {}
}
