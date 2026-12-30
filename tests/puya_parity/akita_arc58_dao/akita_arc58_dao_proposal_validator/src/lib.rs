//! Port of Akita's `AkitaDAOProposalValidator`
//! (`smart_contracts/arc58/dao/validator.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall};
use avm_sdk::{
    Address, AppId, Array, Bytes, FixedBytes, String, global, logged_assert, logged_err,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaDAOProposalValidator",
    state_totals(global_bytes = 0, global_uints = 0, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaDAOProposalValidator {}

#[avm_sdk::contract(name = "AkitaDAOProposalValidator")]
impl AkitaDAOProposalValidator {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self) {}

    #[avm_sdk::method(name = "validateActions")]
    pub fn validateActions(&self, wallet: u64, actions: Array<ProposalAction>) {
        logged_assert!(actions.len() > 0, "errNact");

        let mut i: u64 = 0;
        while i < actions.len() {
            let (action_type, data) = actions.get(i);
            match action_type {
                PROPOSAL_ACTION_TYPE_UPGRADE_APP => {
                    let a = arc4::decode::<ProposalUpgradeApp>(data);
                    logged_assert!(a.groups.len() > 0, "errNgrp");
                    logged_assert!(a.firstValid > 0, "errIfv");
                    logged_assert!(a.lastValid > a.firstValid, "errIlv");
                }
                PROPOSAL_ACTION_TYPE_ADD_PLUGIN => {
                    let a = arc4::decode::<ProposalAddPlugin>(data);
                    if a.useExecutionKey {
                        self.validateSettings(ProposalSettings {
                            fee: a.fee,
                            power: a.power,
                            duration: a.duration,
                            participation: a.participation,
                            approval: a.approval,
                        });
                    }
                    let escrow = if a.defaultToEscrow {
                        String::empty()
                    } else {
                        a.escrow
                    };
                    logged_assert!(
                        !self.pluginExists(
                            wallet,
                            PluginKey {
                                plugin: a.plugin,
                                caller: a.caller,
                                escrow,
                            }
                        ),
                        "errEplg"
                    );
                }
                PROPOSAL_ACTION_TYPE_ADD_NAMED_PLUGIN => {
                    let a = arc4::decode::<ProposalAddNamedPlugin>(data);
                    if a.useExecutionKey {
                        self.validateSettings(ProposalSettings {
                            fee: a.fee,
                            power: a.power,
                            duration: a.duration,
                            participation: a.participation,
                            approval: a.approval,
                        });
                    }
                    logged_assert!(!self.namedPluginExists(wallet, a.name), "errEplg");
                    let escrow = if a.defaultToEscrow {
                        String::empty()
                    } else {
                        a.escrow
                    };
                    logged_assert!(
                        !self.pluginExists(
                            wallet,
                            PluginKey {
                                plugin: a.plugin,
                                caller: a.caller,
                                escrow,
                            }
                        ),
                        "errEplg"
                    );
                }
                PROPOSAL_ACTION_TYPE_EXECUTE_PLUGIN => {
                    let a = arc4::decode::<ProposalExecutePlugin>(data);
                    let info = self.getPlugin(
                        wallet,
                        PluginKey {
                            plugin: a.plugin,
                            caller: Address::zero(),
                            escrow: a.escrow,
                        },
                    );
                    logged_assert!(info.11 != 0, "errNplg");
                    logged_assert!(info.7, "errNexe");
                    let epochRef = if info.6 {
                        global::round()
                    } else {
                        global::latest_timestamp()
                    };
                    logged_assert!(info.2 > epochRef, "errPexp");
                }
                PROPOSAL_ACTION_TYPE_REMOVE_EXECUTE_PLUGIN => {
                    let a = arc4::decode::<ProposalRemoveExecutePlugin>(data);
                    logged_assert!(self.executionExists(wallet, a.executionKey), "errNexk");
                }
                PROPOSAL_ACTION_TYPE_REMOVE_PLUGIN => {
                    let a = arc4::decode::<ProposalRemovePlugin>(data);
                    logged_assert!(
                        self.pluginExists(
                            wallet,
                            PluginKey {
                                plugin: a.plugin,
                                caller: a.caller,
                                escrow: a.escrow,
                            }
                        ),
                        "errNplg"
                    );
                }
                PROPOSAL_ACTION_TYPE_REMOVE_NAMED_PLUGIN => {
                    let a = arc4::decode::<ProposalRemoveNamedPlugin>(data);
                    logged_assert!(self.namedPluginExists(wallet, a.name), "errNplg");
                    let key: PluginKey = AbiCall::new(
                        AppId(wallet),
                        SEL_ARC58_GET_NAMED_PLUGIN_KEY,
                    )
                    .args((a.name,))
                    .submit_ret();
                    logged_assert!(
                        key.plugin == a.plugin && key.caller == a.caller && key.escrow == a.escrow,
                        "errIact"
                    );
                }
                PROPOSAL_ACTION_TYPE_ADD_ALLOWANCES => {
                    let a = arc4::decode::<ProposalAddAllowances>(data);
                    logged_assert!(a.allowances.len() > 0, "errLemp");
                    let mut assets = Array::<u64>::new();
                    let mut j = 0u64;
                    while j < a.allowances.len() {
                        assets.push(a.allowances.get(j).0);
                        j += 1;
                    }
                    let (anyExist, _) = self.allowanceCheck(wallet, a.escrow, assets);
                    logged_assert!(!anyExist, "errEalw");
                }
                PROPOSAL_ACTION_TYPE_REMOVE_ALLOWANCES => {
                    let a = arc4::decode::<ProposalRemoveAllowances>(data);
                    logged_assert!(a.assets.len() > 0, "errLemp");
                    let (_, allExist) = self.allowanceCheck(wallet, a.escrow, a.assets);
                    logged_assert!(allExist, "errNalw");
                }
                PROPOSAL_ACTION_TYPE_NEW_ESCROW => {
                    let a = arc4::decode::<ProposalNewEscrow>(data);
                    logged_assert!(!self.escrowExists(wallet, a.escrow), "errEesc");
                }
                PROPOSAL_ACTION_TYPE_TOGGLE_ESCROW_LOCK => {
                    let a = arc4::decode::<ProposalToggleEscrowLock>(data);
                    logged_assert!(self.escrowExists(wallet, a.escrow), "errNesc");
                }
                PROPOSAL_ACTION_TYPE_RECLAIM => {
                    let a = arc4::decode::<ProposalReclaim>(data);
                    logged_assert!(a.reclaims.len() > 0, "errRemp");
                    logged_assert!(self.escrowExists(wallet, a.escrow), "errNesc");
                }
                PROPOSAL_ACTION_TYPE_DELETE_ESCROW => {
                    let a = arc4::decode::<ProposalDeleteEscrow>(data);
                    logged_assert!(self.escrowExists(wallet, a.escrow), "errNesc");
                }
                PROPOSAL_ACTION_TYPE_CHANGE_ADMIN => {
                    let a = arc4::decode::<ProposalChangeAdmin>(data);
                    logged_assert!(a.admin != Address::zero(), "errIadm");
                    logged_assert!(
                        a.admin != AppId(wallet).address()
                            && a.admin != global::caller_application_address(),
                        "errIadm"
                    );
                    logged_assert!(i == actions.len() - 1, "errCanl");
                }
                PROPOSAL_ACTION_TYPE_UPDATE_FIELDS => {
                    let a = arc4::decode::<ProposalUpdateField>(data);
                    let fb = a.field.as_bytes();
                    if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_CONTENT_POLICY.as_bytes()) {
                        logged_assert!(a.value.len() == 36, "errIcid");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_PROPOSAL_ACTION_LIMIT.as_bytes()) {
                        logged_assert!(a.value.len() == 8, "errIpal");
                        logged_assert!(a.value.as_u64() > 0, "errAlz0");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_MIN_REWARDS_IMPACT.as_bytes()) {
                        logged_assert!(a.value.len() == 8, "errImri");
                        logged_assert!(a.value.as_u64() > 0, "errMri0");
                        logged_assert!(a.value.as_u64() <= 1000, "errMri1k");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_APP_LIST.as_bytes()) {
                        logged_assert!(a.value.len() == 96, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_SOCIAL_APP_LIST.as_bytes()) {
                        logged_assert!(a.value.len() == 32, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_PLUGIN_APP_LIST.as_bytes()) {
                        logged_assert!(a.value.len() == 24, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_OTHER_APP_LIST.as_bytes()) {
                        logged_assert!(a.value.len() == 56, "errIfvl");
                        logged_assert!(
                            arc4::decode::<OtherAppList>(a.value).daoProposalValidator != 0,
                            "errIfvl"
                        );
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_WALLET_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 16, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_GUILD_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 8, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_SOCIAL_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 32, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_STAKING_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 24, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_SUBSCRIPTION_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 24, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_NFT_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 120, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_SWAP_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 16, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_INFERENCE_FEES.as_bytes()) {
                        logged_assert!(a.value.len() == 16, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_AKITA_ASSETS.as_bytes()) {
                        logged_assert!(a.value.len() == 16, "errIfvl");
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_UPGRADE_APP_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_ADD_PLUGIN_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_PLUGIN_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_ADD_ALLOWANCES_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_ALLOWANCES_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_NEW_ESCROW_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_UPDATE_FIELDS_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REMOVE_EXECUTE_PLUGIN_PS.as_bytes())
                        || fb == Bytes::from_slice(AKITA_DAO_GS_KEY_TOGGLE_ESCROW_LOCK_PS.as_bytes())
                    {
                        logged_assert!(a.value.len() == 40, "errIfvl");
                        let settings = arc4::decode::<ProposalSettings>(a.value);
                        self.validateSettings(settings);
                    } else if fb == Bytes::from_slice(AKITA_DAO_GS_KEY_REVENUE_SPLITS.as_bytes()) {
                        logged_assert!(a.value.len() >= 2, "errIfvl");
                        let count = a.value.extract(0, 2).as_u64();
                        logged_assert!(count > 0 && count <= 10, "errIfvl");
                        let mut cursor = 2 + count * 2;
                        let mut s = 0u64;
                        while s < count {
                            logged_assert!(cursor + 23 <= a.value.len(), "errIfvl");
                            logged_assert!(
                                a.value.extract(2 + s * 2, 2).as_u64() == cursor - 2,
                                "errIfvl"
                            );
                            logged_assert!(a.value.extract(cursor, 2).as_u64() == 11, "errIfvl");
                            let split_type = a.value.extract(cursor + 2, 1).as_u64();
                            logged_assert!(
                                split_type == 10 || split_type == 20 || split_type == 30,
                                "errIfvl"
                            );
                            logged_assert!(
                                a.value.extract(cursor + 19, 2).as_u64() == 10,
                                "errIfvl"
                            );
                            cursor += 23 + a.value.extract(cursor + 21, 2).as_u64();
                            s += 1;
                        }
                        logged_assert!(cursor == a.value.len(), "errIfvl");
                    } else {
                        logged_err!("errUfld");
                    }
                }
                PROPOSAL_ACTION_TYPE_UPDATE_WALLET => {}
                _ => logged_err!("errIact"),
            }
            i += 1;
        }
    }

    fn validateSettings(&self, settings: ProposalSettings) {
        logged_assert!(settings.approval > 1_000, "errImna");
        logged_assert!(settings.approval <= 100_000, "errImxa");
        logged_assert!(settings.participation > 1_000, "errImnp");
        logged_assert!(settings.participation <= 100_000, "errImxp");
        logged_assert!(settings.duration > 0, "errIdur");
        logged_assert!(settings.power > 0, "errImnw");
        logged_assert!(settings.power <= MAX_PROPOSAL_POWER, "errImxw");
    }

    fn pluginExists(&self, wallet: u64, key: PluginKey) -> bool {
        let mut keys = Array::<PluginKey>::new();
        keys.push(key);
        let infos: Array<PluginInfo> = AbiCall::new(AppId(wallet), SEL_ARC58_GET_PLUGINS)
            .args((keys,))
            .submit_ret();
        infos.get(0).11 != 0
    }

    fn getPlugin(&self, wallet: u64, key: PluginKey) -> PluginInfo {
        let mut keys = Array::<PluginKey>::new();
        keys.push(key);
        let infos: Array<PluginInfo> = AbiCall::new(AppId(wallet), SEL_ARC58_GET_PLUGINS)
            .args((keys,))
            .submit_ret();
        infos.get(0)
    }

    fn namedPluginExists(&self, wallet: u64, name: String) -> bool {
        let mut names = Array::<String>::new();
        names.push(name);
        let infos: Array<PluginInfo> = AbiCall::new(AppId(wallet), SEL_ARC58_GET_NAMED_PLUGINS)
            .args((names,))
            .submit_ret();
        infos.get(0).11 != 0
    }

    fn escrowExists(&self, wallet: u64, escrow: String) -> bool {
        let mut escrows = Array::<String>::new();
        escrows.push(escrow);
        let infos: Array<EscrowInfo> = AbiCall::new(AppId(wallet), SEL_ARC58_GET_ESCROWS)
            .args((escrows,))
            .submit_ret();
        infos.get(0).1 != Address::zero()
    }

    fn allowanceCheck(&self, wallet: u64, escrow: String, assets: Array<u64>) -> (bool, bool) {
        let info: Array<AllowanceInfo> =
            AbiCall::new(AppId(wallet), SEL_ARC58_GET_ALLOWANCES)
                .args((escrow, assets))
                .submit_ret();
        let mut anyExist = false;
        let mut allExist = true;
        let mut i = 0u64;
        while i < info.len() {
            let exists = info.get(i).6 != 0;
            if exists {
                anyExist = true;
            } else {
                allExist = false;
            }
            i += 1;
        }
        (anyExist, allExist)
    }

    fn executionExists(&self, wallet: u64, lease: FixedBytes<32>) -> bool {
        let mut leases = Array::<FixedBytes<32>>::new();
        leases.push(lease);
        let infos: Array<ExecutionInfo> = AbiCall::new(AppId(wallet), SEL_ARC58_GET_EXECUTIONS)
            .args((leases,))
            .submit_ret();
        infos.get(0).0.len() > 0
    }
}
