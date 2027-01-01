//! Port of Akita's `AkitaDAO` (`smart_contracts/arc58/dao/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, AbiPayment, UInt8};
use puya_sdk::gtxn::PaymentTxn;
use puya_sdk::{
    Address, AppId, Arc4Codec, Array, BoxMap, Bytes, FixedBytes, GlobalState, String, global, intrinsics,
    logged_assert, logged_err, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "AkitaDAO",
    state_totals(global_bytes = 59)
)]
pub struct AkitaDAO {
    #[state(key = "initialized")]
    state: GlobalState<UInt8>,
    version: GlobalState<String>,
    wallet: GlobalState<AppId>,
    #[state(name = "proposalActionLimit")]
    proposal_action_limit: GlobalState<u64>,
    #[state(name = "contentPolicy")]
    content_policy: GlobalState<FixedBytes<36>>,
    #[state(name = "minRewardsImpact")]
    min_rewards_impact: GlobalState<u64>,
    #[state(key = "aal", name = "akitaAppList")]
    akita_app_list: GlobalState<AkitaAppList>,
    #[state(key = "sal", name = "akitaSocialAppList")]
    akita_social_app_list: GlobalState<AkitaSocialAppList>,
    #[state(key = "pal", name = "pluginAppList")]
    plugin_app_list: GlobalState<PluginAppList>,
    #[state(key = "oal", name = "otherAppList")]
    other_app_list: GlobalState<OtherAppList>,
    #[state(name = "walletFees")]
    wallet_fees: GlobalState<WalletFees>,
    #[state(name = "guildFees")]
    guild_fees: GlobalState<GuildFees>,
    #[state(name = "socialFees")]
    social_fees: GlobalState<SocialFees>,
    #[state(name = "stakingFees")]
    staking_fees: GlobalState<StakingFees>,
    #[state(name = "subscriptionFees")]
    subscription_fees: GlobalState<SubscriptionFees>,
    #[state(name = "nftFees")]
    nft_fees: GlobalState<NFTFees>,
    #[state(name = "swapFees")]
    swap_fees: GlobalState<SwapFees>,
    #[state(name = "inferenceFees")]
    inference_fees: GlobalState<InferenceFees>,
    #[state(name = "akitaAssets")]
    akita_assets: GlobalState<AkitaAssets>,
    #[state(name = "revenueSplits")]
    revenue_splits: GlobalState<Array<Split>>,
    #[state(key = "upgrade_app_ps", name = "upgradeAppProposalSettings")]
    upgrade_app_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "add_plugin_ps", name = "addPluginProposalSettings")]
    add_plugin_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "remove_plugin_ps", name = "removePluginProposalSettings")]
    remove_plugin_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "remove_execute_plugin_ps", name = "removeExecutePluginProposalSettings")]
    remove_execute_plugin_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "add_allowance_ps", name = "addAllowancesProposalSettings")]
    add_allowances_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "remove_allowance_ps", name = "removeAllowancesProposalSettings")]
    remove_allowances_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "new_escrow_ps", name = "newEscrowProposalSettings")]
    new_escrow_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "toggle_escrow_lock_ps", name = "toggleEscrowLockProposalSettings")]
    toggle_escrow_lock_proposal_settings: GlobalState<ProposalSettings>,
    #[state(key = "update_fields_ps", name = "updateFieldsProposalSettings")]
    update_fields_proposal_settings: GlobalState<ProposalSettings>,
    #[state(name = "proposalID")]
    proposal_id: GlobalState<u64>,
    #[state(name = "bootstrapKeyCount")]
    bootstrap_key_count: GlobalState<u64>,

    #[state(key_prefix = "p")]
    plugins: BoxMap<DAOPluginKey, ProposalSettings>,
    #[state(key_prefix = "l")]
    proposals: BoxMap<u64, ProposalDetails>,
    #[state(key_prefix = "v", name = "proposalVotes")]
    proposal_votes: BoxMap<ProposalVoteKey, ProposalVoteInfo>,
    #[state(key_prefix = "w", name = "voteReceipts")]
    vote_receipts: BoxMap<ProposalVoteKey, ProposalVoteReceipt>,
    #[state(key_prefix = "r")]
    participation: BoxMap<Address, GovernanceParticipation>,
    #[state(key_prefix = "x")]
    executions: BoxMap<FixedBytes<32>, ExecutionMetadata>,
    #[state(key_prefix = "t")]
    tallies: BoxMap<u64, ProposalTally>,
    #[state(key_prefix = "b", name = "bootstrapKeys")]
    bootstrap_keys: BoxMap<FixedBytes<32>, u64>,
    #[state(key_prefix = "u", name = "upgradeLeases")]
    upgrade_leases: BoxMap<u64, Array<UpgradeLease>>,
    #[state(key_prefix = "g", name = "bootstrapGrants")]
    bootstrap_grants: BoxMap<PluginKey, u64>,
}

#[puya_sdk::contract(name = "AkitaDAO")]
impl AkitaDAO {
    fn proposal_status(&self, proposalID: u64) -> u8 {
        self.proposals.box_at(proposalID).field_status().get()
    }

    fn proposal_creator(&self, proposalID: u64) -> Address {
        self.proposals.box_at(proposalID).field_creator().get()
    }

    fn proposal_voting_ts(&self, proposalID: u64) -> u64 {
        self.proposals.box_at(proposalID).field_votingTs().get()
    }

    fn proposal_fees_paid(&self, proposalID: u64) -> u64 {
        self.proposals.box_at(proposalID).field_feesPaid().get()
    }

    fn proposal_created(&self, proposalID: u64) -> u64 {
        self.proposals.box_at(proposalID).field_created().get()
    }

    fn proposal_actions(&self, proposalID: u64) -> Array<ProposalAction> {
        let b = self.proposals.box_at(proposalID);
        let offset = b.extract(117, 2).as_u64();
        let end = b.length_checked();
        Array::<ProposalAction>::from_bytes_unchecked(b.extract(offset, end - offset))
    }

    fn set_proposal_status(&self, proposalID: u64, status: u8) {
        self.proposals.box_at(proposalID).field_status().set(status);
    }

    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.state.set(UInt8::from_u64(DAO_STATE_DRAFT as u64));
        self.version.set(String::empty());
    }

    fn validate_and_set_global<T: Arc4Codec, K: puya_sdk::StorageKey>(
        &self,
        state: GlobalState<T, K>,
        value: Bytes,
    ) {
        T::arc4_validate(value);
        intrinsics::app_global_put_bytes(state.key(), value);
    }

    fn raw_settings_global<K: puya_sdk::StorageKey>(
        state: GlobalState<ProposalSettings, K>,
    ) -> Bytes {
        let (raw, exists) = intrinsics::app_global_get_ex_bytes(0, state.key());
        puya_sdk::assert(exists);
        raw
    }

    // PRIVATE HELPERS ---------------------------------------------------------

    fn pluginsMbr(&self, escrow: String) -> u64 {
        MIN_DAO_PLUGIN_MBR + BOX_COST_PER_BYTE * escrow.len()
    }

    fn proposalsMbr(&self, actions: Array<ProposalAction>) -> u64 {
        let mut totalActionDataLength: u64 = 0;
        let mut i = 0u64;
        while i < actions.len() {
            let action = actions.get(i);
            totalActionDataLength += MIN_DAO_PROPOSAL_ACTION_MBR + action.1.len();
            i += 1;
        }
        MIN_DAO_PROPOSAL_MBR + BOX_COST_PER_BYTE * totalActionDataLength
    }

    fn validateActions(&self, actions: Array<ProposalAction>) {
        let walletApp: u64 = if self.wallet.exists() {
            self.wallet.value().0
        } else {
            0
        };
        AbiCall::new(
            AppId(self.other_app_list.value().daoProposalValidator),
            SEL_VALIDATE_ACTIONS(),
        )
        .args((walletApp, actions))
        .submit();
    }

    fn validEditOrSubmit(&self, proposalID: u64) -> bool {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        self.proposal_status(proposalID) == PROPOSAL_STATUS_DRAFT
            && tx::sender() == self.proposal_creator(proposalID)
    }

    fn lockedThrough(&self, account: Address, asset: u64, through: u64) -> (u64, u64) {
        let info: (u64, u64, u64, u64) = AbiCall::new(
            AppId(self.akita_app_list.value().staking),
            SEL_STAKING_GET_INFO(),
        )
        .args((account, (asset, 40u8)))
        .submit_ret();
        let amount = info.0;
        let expiration = info.2;
        if expiration <= through {
            return (0, 0);
        }
        let remaining = expiration - global::latest_timestamp();
        if remaining < ONE_WEEK {
            return (0, amount);
        }
        let mut days = remaining / ONE_DAY;
        if days > MAX_GOVERNANCE_LOCK_DAYS {
            days = MAX_GOVERNANCE_LOCK_DAYS;
        }
        (
            wide_ratio(amount, days, MAX_GOVERNANCE_LOCK_DAYS),
            amount,
        )
    }

    fn governanceWeight(&self, account: Address, through: u64) -> Bytes {
        let assets = self.akita_assets.value();
        if assets.akta == 0 || assets.bones == 0 {
            return Bytes::bzero(16);
        }
        let a = self.lockedThrough(account, assets.akta, through);
        let b = self.lockedThrough(account, assets.bones, through);
        Bytes::from_u64(if a.0 < b.0 { a.0 } else { b.0 })
            .concat(Bytes::from_u64(if a.1 < b.1 { a.1 } else { b.1 }))
    }

    fn lockedStake(&self) -> u64 {
        let assets = self.akita_assets.value();
        if assets.akta == 0 || assets.bones == 0 {
            return 0;
        }
        let mut list = Array::<u64>::new();
        list.push(assets.akta);
        list.push(assets.bones);
        let totals: Array<(u64, u64, u64)> = AbiCall::new(
            AppId(self.akita_app_list.value().staking),
            SEL_STAKING_GET_TOTALS(),
        )
        .args((list,))
        .submit_ret();
        let lockedAkta = totals.get(0).2;
        let lockedBones = totals.get(1).2;
        if lockedAkta < lockedBones {
            lockedAkta
        } else {
            lockedBones
        }
    }

    fn bootstrapKeysOutstanding(&self) -> u64 {
        self.bootstrap_key_count.get()
    }

    fn trackBootstrapKey(&self, lease: FixedBytes<32>, lastValid: u64) {
        logged_assert!(
            lastValid <= global::round() + MAX_BOOTSTRAP_KEY_ROUNDS,
            "errBsfb"
        );
        if self.bootstrap_keys.exists(lease) {
            if lastValid > self.bootstrap_keys.get(lease) {
                self.bootstrap_keys.set(lease, lastValid);
            }
            return;
        }
        self.bootstrap_keys.set(lease, lastValid);
        self.bootstrap_key_count
            .set(self.bootstrapKeysOutstanding() + 1);
    }

    fn assertFreshLease(&self, lease: FixedBytes<32>) {
        logged_assert!(!self.executions.exists(lease), "errExkr");
        let mut leases = Array::<FixedBytes<32>>::new();
        leases.push(lease);
        let infos: Array<ExecutionInfo> =
            AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_GET_EXECUTIONS())
                .args((leases,))
                .submit_ret();
        logged_assert!(infos.get(0).0.len() == 0, "errExkr");
    }

    fn recordUpgradeLease(&self, app: u64, lease: FixedBytes<32>, lastValid: u64) {
        let box_ref = self.upgrade_leases.box_at(app);
        let mut count = 0u64;
        let mut body = Bytes::empty();
        if self.upgrade_leases.exists(app) {
            let len = box_ref.extract(0, 2).as_u64();
            let mut i = 0u64;
            while i < len {
                let entry = box_ref.extract(2 + i * 40, 40);
                if entry.extract_u64(32) >= global::round() {
                    body = body.concat(entry);
                    count += 1;
                }
                i += 1;
            }
        }
        body = body
            .concat(lease.as_bytes())
            .concat(Bytes::from_u64(lastValid));
        count += 1;
        let kept = Bytes::from_u64(count)
            .extract(6, 2)
            .concat(body);
        self.upgrade_leases
            .set(app, Array::<UpgradeLease>::from_bytes_unchecked(kept));
    }

    #[inline(never)]
    fn maxSettings(&self, a: Bytes, b: Bytes) -> Bytes {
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
        Bytes::from_u64(if af > bf { af } else { bf })
            .concat(Bytes::from_u64(if ap > bp { ap } else { bp }))
            .concat(Bytes::from_u64(if ad > bd { ad } else { bd }))
            .concat(Bytes::from_u64(if apart > bpart { apart } else { bpart }))
            .concat(Bytes::from_u64(if aapp > bapp { aapp } else { bapp }))
    }

    fn updateFieldSettings(&self, field: String) -> Bytes {
        let base = Self::raw_settings_global(self.update_fields_proposal_settings);
        let fb = field.as_bytes();
        if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_APP_LIST.as_bytes())
            || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_SOCIAL_APP_LIST.as_bytes())
            || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_OTHER_APP_LIST.as_bytes())
            || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_PLUGIN_APP_LIST.as_bytes())
            || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_ASSETS.as_bytes())
            || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REVENUE_SPLITS.as_bytes())
            || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_UPGRADE_APP_PS.as_bytes())
        {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.upgrade_app_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_ADD_PLUGIN_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.add_plugin_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_PLUGIN_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.remove_plugin_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_EXECUTE_PLUGIN_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.remove_execute_plugin_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_ADD_ALLOWANCES_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.add_allowances_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_ALLOWANCES_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.remove_allowances_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_NEW_ESCROW_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.new_escrow_proposal_settings),
            )
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_TOGGLE_ESCROW_LOCK_PS.as_bytes()) {
            self.maxSettings(
                base,
                Self::raw_settings_global(self.toggle_escrow_lock_proposal_settings),
            )
        } else {
            base
        }
    }

    fn votingRules(&self, proposalID: u64, actions: Array<ProposalAction>) -> Bytes {
        if self.tallies.exists(proposalID) {
            return intrinsics::box_get(self.tallies.box_key(proposalID)).0;
        }
        let cost = self.proposal_cost_bytes(actions);
        Bytes::from_u64(cost.extract_u64(32))
            .concat(Bytes::from_u64(cost.extract_u64(40)))
            .concat(Bytes::from_u64(cost.extract_u64(48)))
            .concat(Bytes::from_u64(0))
            .concat(Bytes::from_u64(0))
            .concat(Bytes::from_u64(0))
    }

    fn tallyVote(&self, votes: Bytes, vote_type: u8, power: u64, add: bool) -> Bytes {
        let mut approvals = votes.extract_u64(0);
        let mut rejections = votes.extract_u64(8);
        let mut abstains = votes.extract_u64(16);
        if vote_type == PROPOSAL_VOTE_TYPE_APPROVE {
            approvals = if add {
                approvals + power
            } else {
                approvals - power
            };
        } else if vote_type == PROPOSAL_VOTE_TYPE_REJECT {
            rejections = if add {
                rejections + power
            } else {
                rejections - power
            };
        } else if vote_type == PROPOSAL_VOTE_TYPE_ABSTAIN {
            abstains = if add {
                abstains + power
            } else {
                abstains - power
            };
        } else {
            logged_err!("errIact");
        }
        Bytes::from_u64(approvals)
            .concat(Bytes::from_u64(rejections))
            .concat(Bytes::from_u64(abstains))
    }

    fn createOrUpdateProposal(
        &self,
        id: u64,
        cid: FixedBytes<36>,
        actions: Array<ProposalAction>,
        feesPaid: u64,
        powerRequired: u64,
    ) -> u64 {
        logged_assert!(actions.len() > 0, "errNact");
        logged_assert!(
            actions.len() <= self.proposal_action_limit.value(),
            "errMxac"
        );

        if self.state.value().as_u64() != DAO_STATE_FULLY_INITIALIZED as u64 {
            logged_assert!(tx::sender() == global::creator_address(), "errForb");
            let mut i = 0u64;
            while i < actions.len() {
                logged_assert!(
                    actions.get(i).0 != PROPOSAL_ACTION_TYPE_CHANGE_ADMIN,
                    "errBsfb"
                );
                i += 1;
            }
            let new_id = self.newProposalID();
            self.proposals.set(
                new_id,
                ProposalDetails {
                    status: PROPOSAL_STATUS_APPROVED,
                    cid,
                    votes: ProposalVoteTotals {
                        approvals: 0,
                        rejections: 0,
                        abstains: 0,
                    },
                    creator: tx::sender(),
                    votingTs: 0,
                    created: global::latest_timestamp(),
                    feesPaid,
                    actions,
                },
            );
            return new_id;
        }

        let userPower = self
            .governanceWeight(tx::sender(), global::latest_timestamp() + ONE_WEEK)
            .extract_u64(0);
        logged_assert!(userPower >= powerRequired, "errLpow");

        let mut out_id = id;
        let created: u64;
        if out_id == 0 {
            out_id = self.newProposalID();
            created = global::latest_timestamp();
        } else {
            created = self.proposal_created(out_id);
        }
        self.proposals.set(
            out_id,
            ProposalDetails {
                status: PROPOSAL_STATUS_DRAFT,
                cid,
                votes: ProposalVoteTotals {
                    approvals: 0,
                    rejections: 0,
                    abstains: 0,
                },
                creator: tx::sender(),
                votingTs: 0,
                created,
                feesPaid,
                actions,
            },
        );
        out_id
    }

    fn getProposalSettings(&self, action_type: u8, data: Bytes) -> Bytes {
        match action_type {
            PROPOSAL_ACTION_TYPE_UPGRADE_APP
            | PROPOSAL_ACTION_TYPE_UPDATE_WALLET
            | PROPOSAL_ACTION_TYPE_CHANGE_ADMIN => {
                Self::raw_settings_global(self.upgrade_app_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_EXECUTE_PLUGIN => {
                arc4::validate_bytes::<ProposalExecutePlugin>(data);
                let plugin = data.extract_u64(ProposalExecutePlugin::offset_plugin);
                let escrowStart = data.extract_u16(ProposalExecutePlugin::offset_escrow) as u64;
                let escrowEnd = data.extract_u16(ProposalExecutePlugin::offset_groups) as u64;
                let escrow =
                    String::from_bytes_unchecked(data.substring(escrowStart, escrowEnd).extract_from(2));
                logged_assert!(
                    plugin != self.plugin_app_list.value().update,
                    "errIact"
                );
                let key = DAOPluginKey { plugin, escrow };
                logged_assert!(self.plugins.exists(key), "errNprp");
                intrinsics::box_get(self.plugins.box_key(key)).0
            }
            PROPOSAL_ACTION_TYPE_REMOVE_EXECUTE_PLUGIN => {
                Self::raw_settings_global(self.remove_execute_plugin_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_REMOVE_PLUGIN | PROPOSAL_ACTION_TYPE_REMOVE_NAMED_PLUGIN => {
                Self::raw_settings_global(self.remove_plugin_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_ADD_ALLOWANCES => {
                Self::raw_settings_global(self.add_allowances_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_REMOVE_ALLOWANCES => {
                Self::raw_settings_global(self.remove_allowances_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_NEW_ESCROW => {
                Self::raw_settings_global(self.new_escrow_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_TOGGLE_ESCROW_LOCK
            | PROPOSAL_ACTION_TYPE_RECLAIM
            | PROPOSAL_ACTION_TYPE_DELETE_ESCROW => {
                Self::raw_settings_global(self.toggle_escrow_lock_proposal_settings)
            }
            PROPOSAL_ACTION_TYPE_UPDATE_FIELDS => {
                let a = arc4::decode::<ProposalUpdateField>(data);
                self.updateFieldSettings(a.field)
            }
            _ => logged_err!("errIact"),
        }
    }

    fn addPlugin(&self, data: ProposalAddNamedPlugin, bootstrap: bool) {
        let name = data.name;
        let plugin = data.plugin;
        let caller = data.caller;
        let escrow = data.escrow;
        let defaultToEscrow = data.defaultToEscrow;
        let effectiveEscrow = if defaultToEscrow {
            String::empty()
        } else {
            escrow
        };

        if plugin == self.plugin_app_list.value().update {
            logged_assert!(
                caller == Address::zero() && data.useExecutionKey,
                "errIact"
            );
        }

        if bootstrap && caller != Address::zero() {
            self.bootstrap_grants.set(
                PluginKey {
                    plugin,
                    caller,
                    escrow: effectiveEscrow,
                },
                global::round(),
            );
        }

        if data.useExecutionKey && caller == Address::zero() {
            self.plugins.set(
                DAOPluginKey {
                    plugin,
                    escrow: effectiveEscrow,
                },
                ProposalSettings {
                    fee: data.fee,
                    power: data.power,
                    duration: data.duration,
                    participation: data.participation,
                    approval: data.approval,
                },
            );
        }

        if !name.is_empty() {
            AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_ADD_NAMED_PLUGIN())
                .args((
                    name,
                    plugin,
                    caller,
                    escrow,
                    false,
                    data.delegationType,
                    data.lastValid,
                    data.cooldown,
                    data.methods,
                    data.useRounds,
                    data.useExecutionKey,
                    data.coverFees,
                    false,
                    defaultToEscrow,
                ))
                .submit();
        } else {
            AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_ADD_PLUGIN())
                .args((
                    plugin,
                    caller,
                    escrow,
                    false,
                    data.delegationType,
                    data.lastValid,
                    data.cooldown,
                    data.methods,
                    data.useRounds,
                    data.useExecutionKey,
                    data.coverFees,
                    false,
                    defaultToEscrow,
                ))
                .submit();
        }

        if !escrow.is_empty() && data.allowances.len() > 0 {
            self.addAllowances(escrow, data.allowances);
        }
    }

    fn addAllowances(&self, escrow: String, allowances: Array<AddAllowanceInfo>) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_ADD_ALLOWANCES())
            .args((escrow, allowances))
            .submit();
    }

    fn removeAllowances(&self, escrow: String, assets: Array<u64>) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_REMOVE_ALLOWANCES())
            .args((escrow, assets))
            .submit();
    }

    fn removePlugin(&self, data: ProposalRemoveNamedPlugin) {
        let name = data.name;
        let plugin = data.plugin;
        let caller = data.caller;
        let escrow = data.escrow;
        if !name.is_empty() {
            let key: PluginKey =
                AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_GET_NAMED_PLUGIN_KEY())
                    .args((name,))
                    .submit_ret();
            logged_assert!(
                key.plugin == plugin && key.caller == caller && key.escrow == escrow,
                "errIact"
            );
        }
        let plugin_key = DAOPluginKey { plugin, escrow };
        if caller == Address::zero() && self.plugins.exists(plugin_key) {
            self.plugins.delete(plugin_key);
        }
        let grant_key = PluginKey {
            plugin,
            caller,
            escrow,
        };
        if self.bootstrap_grants.exists(grant_key) {
            self.bootstrap_grants.delete(grant_key);
        }

        if !name.is_empty() {
            AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_REMOVE_NAMED_PLUGIN())
                .args((name,))
                .submit();
            return;
        }
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_REMOVE_PLUGIN())
            .args((plugin, caller, escrow))
            .submit();
    }

    fn newEscrow(&self, escrow: String, address: Address) -> u64 {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_NEW_ESCROW())
            .args((escrow, address))
            .submit_ret()
    }

    fn toggleEscrowLock(&self, escrow: String) -> EscrowInfo {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_TOGGLE_ESCROW_LOCK())
            .args((escrow,))
            .submit_ret()
    }

    fn reclaim(&self, escrow: String, reclaims: Array<EscrowReclaim>) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_RECLAIM())
            .args((escrow, reclaims))
            .submit();
    }

    fn deleteEscrow(&self, escrow: String) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_DELETE_ESCROW())
            .args((escrow,))
            .submit();
    }

    fn changeAdmin(&self, admin: Address) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_CHANGE_ADMIN())
            .args((admin,))
            .submit();
    }

    fn updateField(&self, field: String, value: Bytes) {
        let fb = field.as_bytes();
        if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_CONTENT_POLICY.as_bytes()) {
            self.validate_and_set_global::<FixedBytes<36>, _>(self.content_policy, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_PROPOSAL_ACTION_LIMIT.as_bytes()) {
            self.proposal_action_limit.set(value.as_u64());
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_MIN_REWARDS_IMPACT.as_bytes()) {
            self.min_rewards_impact.set(value.as_u64());
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_APP_LIST.as_bytes()) {
            self.validate_and_set_global::<AkitaAppList, _>(self.akita_app_list, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_SOCIAL_APP_LIST.as_bytes()) {
            self.validate_and_set_global::<AkitaSocialAppList, _>(self.akita_social_app_list, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_PLUGIN_APP_LIST.as_bytes()) {
            self.validate_and_set_global::<PluginAppList, _>(self.plugin_app_list, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_OTHER_APP_LIST.as_bytes()) {
            self.validate_and_set_global::<OtherAppList, _>(self.other_app_list, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_WALLET_FEES.as_bytes()) {
            self.validate_and_set_global::<WalletFees, _>(self.wallet_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_GUILD_FEES.as_bytes()) {
            self.validate_and_set_global::<GuildFees, _>(self.guild_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_SOCIAL_FEES.as_bytes()) {
            self.validate_and_set_global::<SocialFees, _>(self.social_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_STAKING_FEES.as_bytes()) {
            self.validate_and_set_global::<StakingFees, _>(self.staking_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_SUBSCRIPTION_FEES.as_bytes()) {
            self.validate_and_set_global::<SubscriptionFees, _>(self.subscription_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_NFT_FEES.as_bytes()) {
            self.validate_and_set_global::<NFTFees, _>(self.nft_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_SWAP_FEES.as_bytes()) {
            self.validate_and_set_global::<SwapFees, _>(self.swap_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_INFERENCE_FEES.as_bytes()) {
            self.validate_and_set_global::<InferenceFees, _>(self.inference_fees, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_ASSETS.as_bytes()) {
            self.validate_and_set_global::<AkitaAssets, _>(self.akita_assets, value);
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_UPGRADE_APP_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.upgrade_app_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_ADD_PLUGIN_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.add_plugin_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_PLUGIN_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.remove_plugin_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_ADD_ALLOWANCES_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.add_allowances_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_ALLOWANCES_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.remove_allowances_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_NEW_ESCROW_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.new_escrow_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_EXECUTE_PLUGIN_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.remove_execute_plugin_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_TOGGLE_ESCROW_LOCK_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.toggle_escrow_lock_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_UPDATE_FIELDS_PS.as_bytes()) {
            self.validate_and_set_global::<ProposalSettings, _>(
                self.update_fields_proposal_settings,
                value,
            );
        } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REVENUE_SPLITS.as_bytes()) {
            self.validate_and_set_global::<Array<Split>, _>(self.revenue_splits, value);
        }
    }

    fn newExecution(
        &self,
        key: FixedBytes<32>,
        groups: Array<FixedBytes<32>>,
        firstValid: u64,
        lastValid: u64,
    ) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_ADD_EXECUTION_KEY())
            .args((key, groups, firstValid, lastValid))
            .submit();
    }

    fn removeExecution(&self, key: FixedBytes<32>) {
        AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_REMOVE_EXECUTION_KEY())
            .args((key,))
            .submit();
    }

    fn newProposalID(&self) -> u64 {
        let id = self.proposal_id.value();
        self.proposal_id.set(id + 1);
        id
    }

    fn updateWallet(&self) {
        let factoryAppId = self.akita_app_list.value().wallet;
        AbiCall::new(AppId(factoryAppId), SEL_FACTORY_UPDATE_WALLET())
            .args((self.wallet.value().0,))
            .submit();
    }

    // LIFE CYCLE METHODS ------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        version: String,
        akta: u64,
        contentPolicy: FixedBytes<36>,
        minRewardsImpact: u64,
        apps: AkitaDAOApps,
        fees: AkitaDAOFees,
        proposalSettings: Object752A5B25,
        revenueSplits: Array<Split>,
    ) {
        logged_assert!(self.version.value().len() == 0, "errInit");
        logged_assert!(version.len() != 0, "errIver");

        self.version.set(version);
        self.proposal_action_limit.set(5);
        self.akita_assets.set(AkitaAssets { akta, bones: 0 });
        self.content_policy.set(contentPolicy);
        self.min_rewards_impact.set(minRewardsImpact);

        self.akita_app_list.set(AkitaAppList {
            staking: apps.staking,
            rewards: apps.rewards,
            pool: apps.pool,
            prizeBox: apps.prizeBox,
            subscriptions: apps.subscriptions,
            gate: apps.gate,
            auction: apps.auction,
            hyperSwap: apps.hyperSwap,
            raffle: apps.raffle,
            metaMerkles: apps.metaMerkles,
            marketplace: apps.marketplace,
            wallet: apps.wallet,
        });
        self.akita_social_app_list.set(AkitaSocialAppList {
            social: apps.social,
            graph: apps.graph,
            impact: apps.impact,
            moderation: apps.moderation,
        });
        self.plugin_app_list.set(PluginAppList {
            optin: apps.optin,
            revenueManager: apps.revenueManager,
            update: apps.update,
        });
        self.other_app_list.set(OtherAppList {
            vrfBeacon: apps.vrfBeacon,
            nfdRegistry: apps.nfdRegistry,
            assetInbox: apps.assetInbox,
            escrow: apps.escrow,
            poll: apps.poll,
            akitaNfd: apps.akitaNfd,
            daoProposalValidator: apps.daoProposalValidator,
        });
        self.wallet_fees.set(WalletFees {
            createFee: fees.walletCreateFee,
            referrerPercentage: fees.walletReferrerPercentage,
        });
        self.guild_fees.set(GuildFees { createFee: 0 });
        self.social_fees.set(SocialFees {
            postFee: fees.postFee,
            reactFee: fees.reactFee,
            impactTaxMin: fees.impactTaxMin,
            impactTaxMax: fees.impactTaxMax,
        });
        self.staking_fees.set(StakingFees {
            creationFee: fees.poolCreationFee,
            impactTaxMin: fees.poolImpactTaxMin,
            impactTaxMax: fees.poolImpactTaxMax,
        });
        self.subscription_fees.set(SubscriptionFees {
            serviceCreationFee: fees.subscriptionServiceCreationFee,
            paymentPercentage: fees.subscriptionPaymentPercentage,
            triggerPercentage: fees.subscriptionTriggerPercentage,
        });
        self.nft_fees.set(NFTFees {
            marketplaceSalePercentageMin: fees.marketplaceSalePercentageMin,
            marketplaceSalePercentageMax: fees.marketplaceSalePercentageMax,
            marketplaceComposablePercentage: fees.marketplaceComposablePercentage,
            marketplaceRoyaltyDefaultPercentage: fees.marketplaceRoyaltyDefaultPercentage,
            shuffleSalePercentage: fees.shuffleSalePercentage,
            omnigemSaleFee: fees.omnigemSaleFee,
            auctionCreationFee: fees.auctionCreationFee,
            auctionSaleImpactTaxMin: fees.auctionSaleImpactTaxMin,
            auctionSaleImpactTaxMax: fees.auctionSaleImpactTaxMax,
            auctionComposablePercentage: fees.auctionComposablePercentage,
            auctionRafflePercentage: fees.auctionRafflePercentage,
            raffleCreationFee: fees.raffleCreationFee,
            raffleSaleImpactTaxMin: fees.raffleSaleImpactTaxMin,
            raffleSaleImpactTaxMax: fees.raffleSaleImpactTaxMax,
            raffleComposablePercentage: fees.raffleComposablePercentage,
        });
        self.swap_fees.set(SwapFees {
            impactTaxMin: fees.swapFeeImpactTaxMin,
            impactTaxMax: fees.swapFeeImpactTaxMax,
        });
        self.upgrade_app_proposal_settings
            .set(proposalSettings.upgradeApp);
        self.add_plugin_proposal_settings.set(proposalSettings.addPlugin);
        self.remove_execute_plugin_proposal_settings
            .set(proposalSettings.removeExecutePlugin);
        self.remove_plugin_proposal_settings
            .set(proposalSettings.removePlugin);
        self.add_allowances_proposal_settings
            .set(proposalSettings.addAllowance);
        self.remove_allowances_proposal_settings
            .set(proposalSettings.removeAllowance);
        self.new_escrow_proposal_settings
            .set(proposalSettings.newEscrow);
        self.toggle_escrow_lock_proposal_settings
            .set(proposalSettings.toggleEscrowLock);
        self.update_fields_proposal_settings
            .set(proposalSettings.updateFields);

        self.revenue_splits.set(revenueSplits);
        self.proposal_id.set(1);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        logged_assert!(
            tx::sender() == self.wallet.value().address(),
            "errNdao"
        );
        let updatePlugin = self.plugin_app_list.value().update;
        logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[puya_sdk::method(name = "setup")]
    pub fn setup(&self, nickname: String, salt: FixedBytes<32>) -> u64 {
        logged_assert!(tx::sender() == global::creator_address(), "errForb");
        logged_assert!(
            self.state.value().as_u64() != DAO_STATE_FULLY_INITIALIZED as u64,
            "errInit"
        );
        logged_assert!(!self.wallet.exists(), "errWsup");

        let appId = self.akita_app_list.value().wallet;
        let cost = self.setupCost();
        let walletID: u64 =
            AbiCall::new(AppId(appId), SEL_FACTORY_NEW_ACCOUNT())
                .txns((AbiPayment::new(AppId(appId).address(), cost),))
                .args((
                    Address::zero(),
                    global::current_application_address(),
                    nickname,
                    Address::zero(),
                    salt,
                    String::empty(),
                    true,
                    0u64,
                    Array::<u64>::new(),
                    Array::<PluginInstall>::new(),
                ))
                .submit_ret();
        self.wallet.set(AppId(walletID));
        walletID
    }

    #[puya_sdk::method(name = "partiallyInitialize")]
    pub fn partiallyInitialize(&self) {
        logged_assert!(tx::sender() == global::creator_address(), "errForb");
        logged_assert!(self.state.value().as_u64() == DAO_STATE_DRAFT as u64, "errInit");
        self.state.set(UInt8::from_u64(DAO_STATE_PARTIALLY_INITIALIZED as u64));
    }

    #[puya_sdk::method(name = "initialize")]
    pub fn initialize(&self) {
        logged_assert!(tx::sender() == global::creator_address(), "errForb");
        logged_assert!(
            self.state.value().as_u64() != DAO_STATE_FULLY_INITIALIZED as u64,
            "errInit"
        );
        logged_assert!(self.bootstrapKeysOutstanding() == 0, "errBsko");
        let assets = self.akita_assets.value();
        logged_assert!(
            assets.akta != 0
                && assets.bones != 0
                && self.akita_app_list.value().staking != 0,
            "errGnrd"
        );
        self.state.set(UInt8::from_u64(DAO_STATE_FULLY_INITIALIZED as u64));
    }

    #[puya_sdk::method(name = "clearBootstrapKeys")]
    pub fn clearBootstrapKeys(&self, leases: Array<FixedBytes<32>>) {
        let mut i = 0u64;
        while i < leases.len() {
            let lease = leases.get(i);
            logged_assert!(self.bootstrap_keys.exists(lease), "errNexk");
            let lastValid = self.bootstrap_keys.get(lease);
            let mut lease_arr = Array::<FixedBytes<32>>::new();
            lease_arr.push(lease);
            let infos: Array<ExecutionInfo> =
                AbiCall::new(AppId(self.wallet.value().0), SEL_ARC58_GET_EXECUTIONS())
                    .args((lease_arr,))
                    .submit_ret();
            let info = infos.get(0);
            if info.0.len() > 0 {
                logged_assert!(
                    lastValid < global::round()
                        || tx::sender() == global::creator_address(),
                    "errBska"
                );
                self.removeExecution(lease);
            }
            self.bootstrap_keys.delete(lease);
            self.bootstrap_key_count
                .set(self.bootstrapKeysOutstanding() - 1);
            i += 1;
        }
    }

    // AKITA DAO METHODS -------------------------------------------------------

    #[puya_sdk::method(name = "newProposal")]
    pub fn newProposal(
        &self,
        payment: PaymentTxn,
        cid: FixedBytes<36>,
        actions: Array<ProposalAction>,
    ) -> u64 {
        let cost = self.proposal_cost_bytes(actions);
        let mut fee: u64 = 0;
        if self.state.value().as_u64() == DAO_STATE_FULLY_INITIALIZED as u64
            || (self.state.value().as_u64() == DAO_STATE_PARTIALLY_INITIALIZED as u64
                && tx::sender() != global::creator_address())
        {
            fee = cost.extract_u64(0);
        }
        let sponsor: u64 = if fee > 0 {
            sponsor_cost(payment.sender(), tx::sender())
        } else {
            0
        };
        logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == fee + sponsor,
            "errIpay"
        );

        self.validateActions(actions);
        let id = self.createOrUpdateProposal(0, cid, actions, fee, cost.extract_u64(24));
        if sponsor > 0 {
            record_payer(self.proposals.box_key(id), payment.sender(), tx::sender());
        }
        id
    }

    #[puya_sdk::method(name = "editProposal")]
    pub fn editProposal(
        &self,
        id: u64,
        cid: FixedBytes<36>,
        actions: Array<ProposalAction>,
    ) {
        logged_assert!(self.validEditOrSubmit(id), "errIpst");
        let feesPaid = self.proposal_fees_paid(id);
        let cost = self.proposal_cost_bytes(actions);
        let total = cost.extract_u64(0);
        logged_assert!(total <= feesPaid, "errRpay");
        self.validateActions(actions);
        self.createOrUpdateProposal(id, cid, actions, total, cost.extract_u64(24));
        if feesPaid > total {
            let payer = payer_of(self.proposals.box_key(id), tx::sender());
            let diff = feesPaid - total;
            let receiver = if can_receive_algo(payer, diff) {
                payer
            } else {
                tx::sender()
            };
            AbiPayment::new(receiver, diff).submit();
        }
    }

    #[puya_sdk::method(name = "editProposalWithPayment")]
    pub fn editProposalWithPayment(
        &self,
        payment: PaymentTxn,
        id: u64,
        cid: FixedBytes<36>,
        actions: Array<ProposalAction>,
    ) {
        logged_assert!(self.validEditOrSubmit(id), "errIpst");
        let feesPaid = self.proposal_fees_paid(id);
        let cost = self.proposal_cost_bytes(actions);
        let total = cost.extract_u64(0);
        logged_assert!(total > feesPaid, "errNpay");
        logged_assert!(
            payment.sender() == payer_of(self.proposals.box_key(id), tx::sender()),
            "errIpyr"
        );
        logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == total - feesPaid,
            "errIpay"
        );
        self.validateActions(actions);
        self.createOrUpdateProposal(id, cid, actions, total, cost.extract_u64(24));
    }

    #[puya_sdk::method(name = "deleteProposal")]
    pub fn deleteProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        let status = self.proposal_status(proposalID);
        let votingTs = self.proposal_voting_ts(proposalID);
        let creator = self.proposal_creator(proposalID);
        let feesPaid = self.proposal_fees_paid(proposalID);
        let actions = self.proposal_actions(proposalID);
        let bootstrapLeftover = status == PROPOSAL_STATUS_APPROVED && votingTs == 0;
        logged_assert!(
            status == PROPOSAL_STATUS_DRAFT
                || status == PROPOSAL_STATUS_EXECUTED
                || status == PROPOSAL_STATUS_REJECTED
                || status == PROPOSAL_STATUS_INVALID
                || bootstrapLeftover,
            "errIpst"
        );
        logged_assert!(tx::sender() == creator, "errIsnd");

        let mut storage = self.proposalsMbr(actions);
        if self.tallies.exists(proposalID) {
            logged_assert!(
                self.tallies.box_at(proposalID).field_voteCount().get() == 0,
                "errVout"
            );
            self.tallies.delete(proposalID);
            storage += DAO_PROPOSAL_TALLY_MBR;
        } else {
            logged_assert!(votingTs == 0, "errVout");
        }

        let mut refund: u64 = feesPaid;
        if status != PROPOSAL_STATUS_DRAFT {
            refund = if feesPaid < storage {
                feesPaid
            } else {
                storage
            };
        }

        let key = self.proposals.box_key(proposalID);
        self.proposals.delete(proposalID);
        let (receiver, amount) = release_deposit(key, creator, refund);
        if amount > 0 {
            AbiPayment::new(receiver, amount).submit();
        }
    }

    #[puya_sdk::method(name = "submitProposal")]
    pub fn submitProposal(&self, proposalID: u64) {
        logged_assert!(self.validEditOrSubmit(proposalID), "errIpst");
        let actions = self.proposal_actions(proposalID);
        let cost = self.proposal_cost_bytes(actions);
        self.tallies.set(
            proposalID,
            ProposalTally {
                duration: cost.extract_u64(32),
                participation: cost.extract_u64(40),
                approval: cost.extract_u64(48),
                voteCount: 0,
                locked: self.lockedStake(),
                weight: 0,
            },
        );
        self.proposals
            .box_at(proposalID)
            .field_votingTs()
            .set(global::latest_timestamp());
        self.set_proposal_status(proposalID, PROPOSAL_STATUS_VOTING);
    }

    #[puya_sdk::method(name = "cancelProposal")]
    pub fn cancelProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        logged_assert!(
            self.proposal_status(proposalID) == PROPOSAL_STATUS_APPROVED
                && self.proposal_voting_ts(proposalID) != 0,
            "errIpst"
        );
        logged_assert!(tx::sender() == self.proposal_creator(proposalID), "errIsnd");
        self.set_proposal_status(proposalID, PROPOSAL_STATUS_INVALID);
    }

    #[puya_sdk::method(name = "voteProposal")]
    pub fn voteProposal(&self, mbrPayment: PaymentTxn, proposalID: u64, vote: u8) {
        logged_assert!(
            self.state.value().as_u64() != DAO_STATE_DRAFT as u64,
            "errNinit"
        );
        logged_assert!(self.proposals.exists(proposalID), "errNprp");

        logged_assert!(
            self.proposal_status(proposalID) == PROPOSAL_STATUS_VOTING,
            "errIpst"
        );

        let actions = self.proposal_actions(proposalID);
        let mut rules = self.votingRules(proposalID, actions);
        let votingEnds = self.proposal_voting_ts(proposalID) + rules.extract_u64(0);
        logged_assert!(
            global::latest_timestamp() <= votingEnds,
            "errVdur"
        );

        let key = ProposalVoteKey {
            proposalID,
            voter: tx::sender(),
        };
        let mut previous = ProposalVoteReceipt {
            r#type: PROPOSAL_VOTE_TYPE_APPROVE,
            power: 0,
            weight: 0,
        };
        let revote = self.vote_receipts.exists(key);
        let mut cost: u64 = 0;
        let mut released: u64 = 0;
        if revote {
            previous = self.vote_receipts.get(key);
        } else {
            cost += DAO_PROPOSAL_VOTES_MBR;
            if self.proposal_votes.exists(key) {
                let legacy = self.proposal_votes.get(key);
                previous = ProposalVoteReceipt {
                    r#type: legacy.r#type,
                    power: legacy.power,
                    weight: 0,
                };
                self.proposal_votes.delete(key);
                released = DAO_LEGACY_PROPOSAL_VOTES_MBR;
            } else {
                rules = rules.replace(24, Bytes::from_u64(rules.extract_u64(24) + 1));
            }
        }

        let hasRecord = self.participation.exists(tx::sender());
        let mut counted: u64 = if hasRecord {
            self.participation
                .box_at(tx::sender())
                .field_votes()
                .get()
        } else {
            0
        };
        if !hasRecord {
            cost += DAO_PARTICIPATION_MBR;
        }

        if !revote {
            cost += sponsor_cost(mbrPayment.sender(), tx::sender());
        }
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() >= cost,
            "errIpay"
        );

        let governanceWeight = self.governanceWeight(tx::sender(), votingEnds);
        let power = governanceWeight.extract_u64(0);
        let weight = governanceWeight.extract_u64(8);
        logged_assert!(power > 0, "errNpow");

        let proposalVotes = self.proposals.box_at(proposalID).extract(37, 24);
        let votes = self.tallyVote(proposalVotes, previous.r#type, previous.power, false);
        let new_votes = self.tallyVote(votes, vote, power, true);
        self.proposals.box_at(proposalID).replace(37, new_votes);
        self.vote_receipts.set(
            key,
            ProposalVoteReceipt {
                r#type: vote,
                power,
                weight,
            },
        );
        if !revote {
            record_payer(
                self.vote_receipts.box_key(key),
                mbrPayment.sender(),
                tx::sender(),
            );
        }

        if self.tallies.exists(proposalID) {
            let new_weight = rules.extract_u64(40) - previous.weight + weight;
            rules = rules.replace(40, Bytes::from_u64(new_weight));
            self.tallies.box_at(proposalID).replace(0, rules);
        }

        if !revote {
            counted += 1;
        }
        self.participation.set(
            tx::sender(),
            GovernanceParticipation {
                lastVotedTs: global::latest_timestamp(),
                lastProposalID: proposalID,
                votes: counted,
            },
        );

        let surplus = mbrPayment.amount() - cost;
        let mut toVoter = released;
        if mbrPayment.sender() == tx::sender() {
            toVoter += surplus;
        } else if surplus > 0 {
            AbiPayment::new(mbrPayment.sender(), surplus).submit();
        }
        if toVoter > 0 {
            AbiPayment::new(tx::sender(), toVoter).submit();
        }
    }

    #[puya_sdk::method(name = "finalizeProposal")]
    pub fn finalizeProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        let status = self.proposal_status(proposalID);
        let votes = self.proposals.box_at(proposalID).field_votes().get();
        let votingTs = self.proposal_voting_ts(proposalID);
        let actions = self.proposal_actions(proposalID);
        logged_assert!(status == PROPOSAL_STATUS_VOTING, "errIpst");
        let rules = self.votingRules(proposalID, actions);
        let duration = rules.extract_u64(0);
        let participation = rules.extract_u64(8);
        let approval = rules.extract_u64(16);
        let locked = rules.extract_u64(32);
        let weight = rules.extract_u64(40);
        let tallied = self.tallies.exists(proposalID);

        let mut turnout = weight;
        let mut denominator = locked;
        let live = self.lockedStake();
        if !tallied {
            turnout = votes.approvals + votes.rejections + votes.abstains;
            denominator = live;
        } else if live > denominator {
            denominator = live;
        }
        let quorumAt = calc_percent(denominator, participation);
        let passes = turnout >= quorumAt
            && self.approvalMet(votes.approvals, votes.rejections, approval);

        if global::latest_timestamp() <= votingTs + duration {
            logged_assert!(tallied, "errVdur");
            let remaining = if live > weight { live - weight } else { 0 };
            let decided = if passes {
                self.approvalMet(
                    votes.approvals,
                    votes.rejections + remaining,
                    approval,
                )
            } else {
                !(weight + remaining >= quorumAt
                    && self.approvalMet(
                        votes.approvals + remaining,
                        votes.rejections,
                        approval,
                    ))
            };
            logged_assert!(decided, "errVdur");
        }

        self.set_proposal_status(
            proposalID,
            if passes {
                PROPOSAL_STATUS_APPROVED
            } else {
                PROPOSAL_STATUS_REJECTED
            },
        );
    }

    fn approvalMet(&self, approvals: u64, rejections: u64, approval: u64) -> bool {
        if approvals == 0 {
            return false;
        }
        if rejections == 0 {
            return ONE_HUNDRED_PERCENT >= approval;
        }
        percentage_of(approvals, approvals + rejections) >= approval
    }

    #[puya_sdk::method(name = "executeProposal")]
    pub fn executeProposal(&self, proposalID: u64) {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        let status = self.proposal_status(proposalID);
        let actions = self.proposal_actions(proposalID);
        let votingTs = self.proposal_voting_ts(proposalID);
        logged_assert!(status == PROPOSAL_STATUS_APPROVED, "errIpst");
        let bootstrap = votingTs == 0;
        if bootstrap {
            logged_assert!(
                self.state.value().as_u64() != DAO_STATE_FULLY_INITIALIZED as u64,
                "errBsex"
            );
        } else {
            let rules = self.votingRules(proposalID, actions);
            logged_assert!(
                global::latest_timestamp()
                    <= votingTs + rules.extract_u64(0) + PROPOSAL_EXECUTION_WINDOW,
                "errPrex"
            );
        }

        let mut i = 0u64;
        while i < actions.len() {
            let (action_type, data) = actions.get(i);
            match action_type {
                PROPOSAL_ACTION_TYPE_UPGRADE_APP => {
                    let a = arc4::decode::<ProposalUpgradeApp>(data);
                    logged_assert!(
                        a.app != 0 && a.executionKey != FixedBytes::<32>::zero(),
                        "errIact"
                    );
                    self.assertFreshLease(a.executionKey);
                    if bootstrap {
                        self.trackBootstrapKey(a.executionKey, a.lastValid);
                    }
                    self.executions.set(
                        a.executionKey,
                        ExecutionMetadata {
                            proposalID,
                            index: i,
                        },
                    );
                    self.recordUpgradeLease(a.app, a.executionKey, a.lastValid);
                    self.newExecution(
                        a.executionKey,
                        a.groups,
                        a.firstValid,
                        a.lastValid,
                    );
                }
                PROPOSAL_ACTION_TYPE_EXECUTE_PLUGIN => {
                    arc4::validate_bytes::<ProposalExecutePlugin>(data);
                    let plugin = data.extract_u64(ProposalExecutePlugin::offset_plugin);
                    let executionKey = FixedBytes::<32>::from_bytes_unchecked(data.extract(
                        ProposalExecutePlugin::offset_executionKey,
                        32,
                    ));
                    let groupsStart = data.extract_u16(ProposalExecutePlugin::offset_groups) as u64;
                    let groups = Array::<FixedBytes<32>>::from_bytes_unchecked(
                        data.substring(groupsStart, data.len()),
                    );
                    let firstValid =
                        data.extract_u64(ProposalExecutePlugin::offset_firstValid);
                    let lastValid =
                        data.extract_u64(ProposalExecutePlugin::offset_lastValid);
                    logged_assert!(
                        plugin != self.plugin_app_list.value().update,
                        "errIact"
                    );
                    self.assertFreshLease(executionKey);
                    if bootstrap {
                        self.trackBootstrapKey(executionKey, lastValid);
                    }
                    self.newExecution(executionKey, groups, firstValid, lastValid);
                }
                PROPOSAL_ACTION_TYPE_REMOVE_EXECUTE_PLUGIN => {
                    let a = arc4::decode::<ProposalRemoveExecutePlugin>(data);
                    self.removeExecution(a.executionKey);
                }
                PROPOSAL_ACTION_TYPE_ADD_PLUGIN => {
                    let a = arc4::decode::<ProposalAddPlugin>(data);
                    self.addPlugin(
                        ProposalAddNamedPlugin {
                            name: String::empty(),
                            plugin: a.plugin,
                            caller: a.caller,
                            escrow: a.escrow,
                            delegationType: a.delegationType,
                            lastValid: a.lastValid,
                            cooldown: a.cooldown,
                            methods: a.methods,
                            useRounds: a.useRounds,
                            useExecutionKey: a.useExecutionKey,
                            coverFees: a.coverFees,
                            defaultToEscrow: a.defaultToEscrow,
                            fee: a.fee,
                            power: a.power,
                            duration: a.duration,
                            participation: a.participation,
                            approval: a.approval,
                            sourceLink: a.sourceLink,
                            allowances: a.allowances,
                        },
                        bootstrap,
                    );
                }
                PROPOSAL_ACTION_TYPE_ADD_NAMED_PLUGIN => {
                    let a = arc4::decode::<ProposalAddNamedPlugin>(data);
                    self.addPlugin(a, bootstrap);
                }
                PROPOSAL_ACTION_TYPE_REMOVE_PLUGIN => {
                    let a = arc4::decode::<ProposalRemovePlugin>(data);
                    self.removePlugin(ProposalRemoveNamedPlugin {
                        name: String::empty(),
                        plugin: a.plugin,
                        caller: a.caller,
                        escrow: a.escrow,
                    });
                }
                PROPOSAL_ACTION_TYPE_REMOVE_NAMED_PLUGIN => {
                    let a = arc4::decode::<ProposalRemoveNamedPlugin>(data);
                    self.removePlugin(a);
                }
                PROPOSAL_ACTION_TYPE_ADD_ALLOWANCES => {
                    let a = arc4::decode::<ProposalAddAllowances>(data);
                    self.addAllowances(a.escrow, a.allowances);
                }
                PROPOSAL_ACTION_TYPE_REMOVE_ALLOWANCES => {
                    let a = arc4::decode::<ProposalRemoveAllowances>(data);
                    self.removeAllowances(a.escrow, a.assets);
                }
                PROPOSAL_ACTION_TYPE_NEW_ESCROW => {
                    let a = arc4::decode::<ProposalNewEscrow>(data);
                    self.newEscrow(a.escrow, a.address);
                }
                PROPOSAL_ACTION_TYPE_TOGGLE_ESCROW_LOCK => {
                    let a = arc4::decode::<ProposalToggleEscrowLock>(data);
                    self.toggleEscrowLock(a.escrow);
                }
                PROPOSAL_ACTION_TYPE_RECLAIM => {
                    let a = arc4::decode::<ProposalReclaim>(data);
                    self.reclaim(a.escrow, a.reclaims);
                }
                PROPOSAL_ACTION_TYPE_DELETE_ESCROW => {
                    let a = arc4::decode::<ProposalDeleteEscrow>(data);
                    self.deleteEscrow(a.escrow);
                }
                PROPOSAL_ACTION_TYPE_CHANGE_ADMIN => {
                    let a = arc4::decode::<ProposalChangeAdmin>(data);
                    self.changeAdmin(a.admin);
                }
                PROPOSAL_ACTION_TYPE_UPDATE_FIELDS => {
                    let a = arc4::decode::<ProposalUpdateField>(data);
                    self.updateField(a.field, a.value);
                }
                PROPOSAL_ACTION_TYPE_UPDATE_WALLET => {
                    self.updateWallet();
                }
                _ => {}
            }
            i += 1;
        }

        self.set_proposal_status(proposalID, PROPOSAL_STATUS_EXECUTED);
    }

    #[puya_sdk::method(name = "deleteProposalVotes")]
    pub fn deleteProposalVotes(&self, proposalID: u64, voters: Array<Address>) {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        let status = self.proposal_status(proposalID);
        logged_assert!(
            status == PROPOSAL_STATUS_APPROVED
                || status == PROPOSAL_STATUS_REJECTED
                || status == PROPOSAL_STATUS_EXECUTED
                || status == PROPOSAL_STATUS_INVALID,
            "errIpst"
        );

        let mut i = 0u64;
        while i < voters.len() {
            let voter = voters.get(i);
            let key = ProposalVoteKey {
                proposalID,
                voter,
            };
            let mut receiver = voter;
            let mut deposit: u64 = DAO_PROPOSAL_VOTES_MBR;
            if self.vote_receipts.exists(key) {
                let receipt_key = self.vote_receipts.box_key(key);
                self.vote_receipts.delete(key);
                let (payer, amount) =
                    release_deposit(receipt_key, voter, DAO_PROPOSAL_VOTES_MBR);
                receiver = payer;
                deposit = amount;
            } else {
                logged_assert!(self.proposal_votes.exists(key), "errNpvt");
                self.proposal_votes.delete(key);
                deposit = DAO_LEGACY_PROPOSAL_VOTES_MBR;
            }
            if can_receive_algo(receiver, deposit) {
                AbiPayment::new(receiver, deposit).submit();
            }
            i += 1;
        }

        if self.tallies.exists(proposalID) {
            let tally = self.tallies.box_at(proposalID);
            let voteCount = tally.field_voteCount().get();
            tally.field_voteCount().set(voteCount - voters.len());
        }
    }

    #[puya_sdk::method(name = "setupCost", readonly)]
    pub fn setupCost(&self) -> u64 {
        let appId = self.akita_app_list.value().wallet;
        AbiCall::new(AppId(appId), SEL_FACTORY_COST()).submit_ret()
    }

    fn proposal_cost_bytes(&self, actions: Array<ProposalAction>) -> Bytes {
        let mut mbr: u64 = self.proposalsMbr(actions);
        let mut info = ProposalCostInfo {
            total: 0,
            mbr: 0,
            fee: 0,
            power: 0,
            duration: 0,
            participation: 0,
            approval: 0,
        };

        let mut i = 0u64;
        while i < actions.len() {
            let (action_type, data) = actions.get(i);
            let settings = if action_type == PROPOSAL_ACTION_TYPE_ADD_PLUGIN {
                let a = arc4::decode::<ProposalAddPlugin>(data);
                if a.useExecutionKey && a.caller == Address::zero() {
                    let escrow = if a.defaultToEscrow {
                        String::empty()
                    } else {
                        a.escrow
                    };
                    mbr += self.pluginsMbr(escrow);
                }
                if a.plugin == self.plugin_app_list.value().update {
                    self.maxSettings(
                        Self::raw_settings_global(self.add_plugin_proposal_settings),
                        Self::raw_settings_global(self.upgrade_app_proposal_settings),
                    )
                } else {
                    Self::raw_settings_global(self.add_plugin_proposal_settings)
                }
            } else if action_type == PROPOSAL_ACTION_TYPE_ADD_NAMED_PLUGIN {
                let a = arc4::decode::<ProposalAddNamedPlugin>(data);
                if a.useExecutionKey && a.caller == Address::zero() {
                    let escrow = if a.defaultToEscrow {
                        String::empty()
                    } else {
                        a.escrow
                    };
                    mbr += self.pluginsMbr(escrow);
                }
                if a.plugin == self.plugin_app_list.value().update {
                    self.maxSettings(
                        Self::raw_settings_global(self.add_plugin_proposal_settings),
                        Self::raw_settings_global(self.upgrade_app_proposal_settings),
                    )
                } else {
                    Self::raw_settings_global(self.add_plugin_proposal_settings)
                }
            } else {
                self.getProposalSettings(action_type, data)
            };
            let fee = settings.extract_u64(0);
            info.total += fee;
            info.fee += fee;

            if action_type == PROPOSAL_ACTION_TYPE_UPGRADE_APP {
                mbr += DAO_EXECUTION_MBR + DAO_UPGRADE_LEASE_MBR;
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
            i += 1;
        }

        if self.state.value().as_u64() == DAO_STATE_FULLY_INITIALIZED as u64 {
            mbr += DAO_PROPOSAL_TALLY_MBR;
        }

        if info.total < mbr {
            info.total = mbr;
            info.mbr = mbr;
            info.fee = 0;
        } else {
            info.mbr = mbr;
            info.fee = info.total - mbr;
        }

        if self.state.value().as_u64() != DAO_STATE_FULLY_INITIALIZED as u64
            && tx::sender() == global::creator_address()
        {
            info.total = 0;
            info.fee = 0;
        }

        info.arc4_encode()
    }

    #[puya_sdk::method(name = "proposalCost", readonly)]
    pub fn proposalCost(&self, actions: Array<ProposalAction>) -> ProposalCostInfo {
        ProposalCostInfo::from_bytes_unchecked(self.proposal_cost_bytes(actions))
    }

    #[puya_sdk::method(name = "getProposal", readonly)]
    pub fn getProposal(&self, proposalID: u64) -> ProposalDetails {
        logged_assert!(self.proposals.exists(proposalID), "errNprp");
        self.proposals.get(proposalID)
    }

    #[puya_sdk::method(name = "isUpgradeLease", readonly)]
    pub fn isUpgradeLease(&self, app: u64, lease: FixedBytes<32>) -> bool {
        if !self.upgrade_leases.exists(app) {
            return false;
        }
        let box_ref = self.upgrade_leases.box_at(app);
        let len = box_ref.extract(0, 2).as_u64();
        let leaseBytes = lease.as_bytes();
        let mut i = 0u64;
        while i < len {
            let offset = 2 + i * 40;
            if box_ref.extract(offset, 32) == leaseBytes
                && box_ref.extract(offset + 32, 8).as_u64() >= global::round()
            {
                return true;
            }
            i += 1;
        }
        false
    }

    #[puya_sdk::method(name = "getGovernanceParticipation", readonly)]
    pub fn getGovernanceParticipation(&self, account: Address) -> GovernanceParticipation {
        let (v, _) = self.participation.maybe(account);
        v
    }

    #[puya_sdk::method(name = "getProposalTally", readonly)]
    pub fn getProposalTally(&self, proposalID: u64) -> ProposalTally {
        logged_assert!(self.tallies.exists(proposalID), "errNprp");
        self.tallies.get(proposalID)
    }

    #[puya_sdk::method(name = "mustGetExecution", readonly)]
    pub fn mustGetExecution(&self, lease: FixedBytes<32>) -> ExecutionMetadata {
        logged_assert!(self.executions.exists(lease), "errNexk");
        self.executions.get(lease)
    }

    #[puya_sdk::method(name = "opUp")]
    pub fn opUp(&self) {}
}
