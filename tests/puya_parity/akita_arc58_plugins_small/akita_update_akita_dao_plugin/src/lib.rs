//! Port of Akita's `UpdateAkitaDAOPlugin` (`arc58/plugins/update-akita-dao/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::gtxn::{Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Array, Arc4Codec, BoxRef, Bytes, FixedBytes, GlobalState, OnCompletion, String,
    TxnType, assert, global, intrinsics, itxn, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const FACTORY_LOAD_CHUNK_SIZE: u64 = 2032;
const MAX_AVM_BYTE_ARRAY_LENGTH: u64 = 4096;
const PROGRAM_PAGE_SIZE: u64 = 2048;
const MAX_PROGRAM_TOTAL_PAGES: u64 = 8;
const PROPOSAL_ACTION_TYPE_UPGRADE_APP: u8 = 10;
const UPGRADE_BINDING_NOTE_PROPOSAL: &[u8] = b"akita:upgrade-binding:proposal";

#[inline(always)]
#[allow(non_snake_case)]
fn SEL_DAO_GET_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::get_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_DAO_IS_UPGRADE_LEASE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::is_upgrade_lease)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_DAO_MUST_GET_EXECUTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::must_get_execution)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_DAO_OP_UP() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::op_up)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_UPDATE_AKITA_DAO() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaUpdateAkitaDaoPluginAbiMarker as AkitaUpdateAkitaDaoPluginAbi>::update_akita_dao)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_UPDATE_AKITA_DAO_ESCROW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaUpdateAkitaDaoPluginAbiMarker as AkitaUpdateAkitaDaoPluginAbi>::update_akita_daoescrow)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_UPDATE_REVOCATION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaUpdateAkitaDaoPluginAbiMarker as AkitaUpdateAkitaDaoPluginAbi>::update_revocation)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_FACTORY_INIT_BOXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::init_boxed_contract)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_FACTORY_LOAD_BOXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<FactoryAbiMarker as FactoryAbi>::load_boxed_contract)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_UPDATE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaUpdateAkitaDaoPluginAbiMarker as AkitaUpdateAkitaDaoPluginAbi>::update)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_PLUGIN_LOAD_BOXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PluginAbiMarker as PluginAbi>::load_boxed_contract)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_PLUGIN_INIT_BOXED() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PluginAbiMarker as PluginAbi>::init_boxed_contract)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_PLUGIN_UPDATE_APP() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PluginAbiMarker as PluginAbi>::update_app)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_PLUGIN_UPDATE_APP_SCHEMA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PluginAbiMarker as PluginAbi>::update_app_with_schema)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SEL_PLUGIN_UPDATE_FACTORY_CHILD() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PluginAbiMarker as PluginAbi>::update_factory_child_contract)
}

pub type ProposalAction = (u8, Bytes);
pub type ProposalDetails = (
    u8,
    FixedBytes<36>,
    (u64, u64, u64),
    Address,
    u64,
    u64,
    u64,
    Array<ProposalAction>,
);
pub type ProposalUpgradeApp = (u64, FixedBytes<32>, Array<FixedBytes<32>>, u64, u64);

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone)]
pub struct EscrowConfig {
    pub name: String,
    pub app: AppId,
}

#[puya_sdk::contract(name = "UpdateAkitaDAOPlugin")]
pub struct UpdateAkitaDAOPlugin {
    version: GlobalState<String>,
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<AppId>,
    #[state(name = "childContractVersion")]
    child_contract_version: GlobalState<String>,
    #[state(name = "clearProgram")]
    clear_program: GlobalState<Bytes>,
    #[state(key = "bc", name = "boxedContract")]
    boxed_contract: BoxRef,
}

#[puya_sdk::contract(name = "UpdateAkitaDAOPlugin")]
impl UpdateAkitaDAOPlugin {
    fn get_akita_dao_wallet(&self) -> AppId {
        akita_dao_wallet(self.akita_dao.value())
    }

    fn op_up_call(&self, app_id: AppId) {
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app_id);
        itxn::field_application_args(SEL_DAO_OP_UP());
        itxn::field_fee(0);
        itxn::submit();
    }

    fn require_upgrade_execution(&self, wallet: AppId, target: u64) -> Address {
        let sender = get_spending_account(wallet);
        let dao_wallet = self.get_akita_dao_wallet();
        puya_sdk::logged_assert!(wallet == dao_wallet, "errNdao");
        puya_sdk::logged_assert!(sender == dao_wallet.address(), "errNdao");

        let mut lease = tx::lease();
        let mut rekey_sender = tx::sender();
        let mut rekey_type: u64 = 0;
        let mut rekey_escrow = Bytes::empty();
        let mut found = false;
        let mut i: u64 = 0;
        while i < tx::group_index() {
            let txn = Transaction(i);
            if txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == dao_wallet
                && txn.num_app_args() > 1
                && txn.app_args(0) == SEL_REKEY_TO_PLUGIN()
                && intrinsics::btoi(txn.app_args(1)) == global::current_application_id().0
            {
                lease = txn.lease();
                rekey_sender = txn.sender();
                rekey_type = intrinsics::btoi(txn.app_args(2));
                rekey_escrow = txn.app_args(3);
                found = true;
            }
            i += 1;
        }
        puya_sdk::logged_assert!(found, "errNupx");

        let read_proposal = tx::note() == Bytes::from_slice(UPGRADE_BINDING_NOTE_PROPOSAL);
        let (admin, _) = intrinsics::app_global_get_ex_bytes(
            dao_wallet.0,
            Bytes::from_slice(b"admin"),
        );
        if rekey_sender.as_bytes() == admin {
            let dao = self.akita_dao.value();
            self.op_up_call(dao);
            self.op_up_call(dao);
            if read_proposal {
                self.op_up_call(dao);
            }
            return sender;
        }

        puya_sdk::logged_assert!(lease != Bytes::bzero(32), "errNupx");
        puya_sdk::logged_assert!(
            rekey_type == CALLER_TYPE_GLOBAL && rekey_escrow == Bytes::from_slice(&[0, 0]),
            "errNupx"
        );
        let mut keys = Array::<PluginKey>::new();
        keys.push(PluginKey {
            plugin: global::current_application_id().0,
            caller: Address::zero(),
            escrow: String::empty(),
        });
        let infos = arc58_get_plugins(dao_wallet, keys);
        let grant = infos.get(0);
        puya_sdk::logged_assert!(grant.useExecutionKey, "errNupx");

        let lease32 = FixedBytes::<32>::from_bytes_unchecked(lease);
        if read_proposal {
            let dao = self.akita_dao.value();
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(dao);
            itxn::field_application_args(SEL_DAO_MUST_GET_EXECUTION());
            itxn::field_application_args(lease32.arc4_encode());
            itxn::field_fee(0);
            itxn::submit();
            let execution = arc4::abi_return::<(u64, u64)>();

            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(dao);
            itxn::field_application_args(SEL_DAO_GET_PROPOSAL());
            itxn::field_application_args(execution.0.arc4_encode());
            itxn::field_fee(0);
            itxn::submit();
            let proposal = arc4::abi_return::<ProposalDetails>();

            puya_sdk::logged_assert!(execution.1 < proposal.7.len(), "errNupx");
            let action = proposal.7.get(execution.1);
            puya_sdk::logged_assert!(
                action.0 == PROPOSAL_ACTION_TYPE_UPGRADE_APP,
                "errNupx"
            );
            let upgrade = arc4::decode::<ProposalUpgradeApp>(action.1);
            puya_sdk::logged_assert!(
                upgrade.0 == target && upgrade.1 == lease32 && upgrade.4 >= global::round(),
                "errNupx"
            );
        } else {
            let dao = self.akita_dao.value();
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(dao);
            itxn::field_application_args(SEL_DAO_IS_UPGRADE_LEASE());
            itxn::field_application_args(target.arc4_encode());
            itxn::field_application_args(lease32.arc4_encode());
            itxn::field_fee(0);
            itxn::submit();
            let authorized = arc4::abi_return::<bool>();
            puya_sdk::logged_assert!(authorized, "errNupx");
        }
        sender
    }

    fn require_terminal_update(&self, wallet: AppId) {
        let sender = get_spending_account(wallet);
        let dao_wallet = self.get_akita_dao_wallet();
        puya_sdk::logged_assert!(wallet == dao_wallet, "errNdao");
        puya_sdk::logged_assert!(sender == dao_wallet.address(), "errNdao");

        let mut found = false;
        let mut i: u64 = tx::group_index() + 1;
        while i < global::group_size() {
            let txn = Transaction(i);
            if txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.sender() == tx::sender()
                && txn.num_app_args() > 0
                && (txn.app_args(0) == SEL_PLUGIN_UPDATE_APP()
                    || txn.app_args(0) == SEL_PLUGIN_UPDATE_APP_SCHEMA()
                    || txn.app_args(0) == SEL_PLUGIN_UPDATE_FACTORY_CHILD())
            {
                found = true;
            }
            i += 1;
        }
        puya_sdk::logged_assert!(found, "errNupx");
    }

    fn program_pages(&self, approval_size: u64, clear_size: u64) -> u64 {
        let pages =
            (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE;
        puya_sdk::logged_assert!(pages <= MAX_PROGRAM_TOTAL_PAGES, "errPtlg");
        pages
    }

    fn program_extra_pages(&self, approval_size: u64, clear_size: u64, min_extra: u64) -> u64 {
        let pages = self.program_pages(approval_size, clear_size);
        let extra = if pages > 0 { pages - 1 } else { 0 };
        if extra > min_extra { extra } else { min_extra }
    }

    fn extra_pages_to_grow(&self, app_id: AppId, approval_size: u64, clear_size: u64) -> u64 {
        let needed = self.program_extra_pages(approval_size, clear_size, 0);
        let (current, _) = intrinsics::app_params_extra_program_pages(app_id);
        if needed > current { needed } else { 0 }
    }

    fn boxed_program_size(&self, key: Bytes) -> u64 {
        let (size, exists) = intrinsics::box_len(key);
        puya_sdk::logged_assert!(exists, "errCnst");
        size
    }

    fn boxed_program_chunk(&self, key: Bytes, index: u64) -> Bytes {
        let size = self.boxed_program_size(key);
        let offset: u64 = index * MAX_AVM_BYTE_ARRAY_LENGTH;
        if offset >= size {
            return Bytes::empty();
        }
        let remaining: u64 = size - offset;
        let len = if remaining > MAX_AVM_BYTE_ARRAY_LENGTH {
            MAX_AVM_BYTE_ARRAY_LENGTH
        } else {
            remaining
        };
        intrinsics::box_extract(key, offset, len)
    }

    #[allow(clippy::too_many_arguments)]
    fn push_update(
        &self,
        sender: Address,
        wallet: AppId,
        rekeyBack: bool,
        app_id: AppId,
        global_num_uint: u64,
        global_num_bytes: u64,
    ) {
        let key = Bytes::from_slice(b"bc");
        let clear_program = self.clear_program.value();
        let grow_to = self.extra_pages_to_grow(app_id, self.boxed_program_size(key), clear_program.len());

        let (current_uints, _) = intrinsics::app_params_global_num_uint(app_id);
        let (current_bytes, _) = intrinsics::app_params_global_num_byte_slice(app_id);
        let uints = if global_num_uint > current_uints { global_num_uint } else { current_uints };
        let byte_slices = if global_num_bytes > current_bytes { global_num_bytes } else { current_bytes };
        let grow_schema = uints > current_uints || byte_slices > current_bytes;

        let chunk0 = self.boxed_program_chunk(key, 0);
        let chunk1 = self.boxed_program_chunk(key, 1);
        let chunk2 = self.boxed_program_chunk(key, 2);
        let chunk3 = self.boxed_program_chunk(key, 3);
        let version = self.child_contract_version.value();
        let rekey_to = rekey_address_shared(rekeyBack, wallet);

        if grow_schema || grow_to > 0 {
            let (current_pages, _) = intrinsics::app_params_extra_program_pages(app_id);
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_sender(sender);
            itxn::field_application_id(app_id);
            itxn::field_on_completion(OnCompletion::UpdateApplication);
            itxn::field_rekey_to(rekey_to);
            itxn::field_application_args(SEL_UPDATE());
            itxn::field_application_args(version.arc4_encode());
            itxn::field_approval_program_pages(chunk0);
            itxn::field_approval_program_pages(chunk1);
            itxn::field_approval_program_pages(chunk2);
            itxn::field_approval_program_pages(chunk3);
            itxn::field_clear_state_program_pages(clear_program);
            itxn::field_extra_program_pages(if grow_to > 0 { grow_to } else { current_pages });
            itxn::field_global_num_uint(uints);
            itxn::field_global_num_byte_slice(byte_slices);
            itxn::field_fee(0);
            itxn::submit();
        } else {
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_sender(sender);
            itxn::field_application_id(app_id);
            itxn::field_on_completion(OnCompletion::UpdateApplication);
            itxn::field_rekey_to(rekey_to);
            itxn::field_application_args(SEL_UPDATE());
            itxn::field_application_args(version.arc4_encode());
            itxn::field_approval_program_pages(chunk0);
            itxn::field_approval_program_pages(chunk1);
            itxn::field_approval_program_pages(chunk2);
            itxn::field_approval_program_pages(chunk3);
            itxn::field_clear_state_program_pages(clear_program);
            itxn::field_fee(0);
            itxn::submit();
        }
    }

    fn require_preceding_load(&self) {
        let txn = Transaction(tx::group_index() - 1);
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 4
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == SEL_PLUGIN_LOAD_BOXED()
                && txn.sender() == tx::sender(),
            "errIcor"
        );
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId, clearProgram: Bytes) {
        self.version.set(version);
        self.akita_dao.set(akitaDAO);
        self.clear_program.set(clearProgram);
    }

    #[puya_sdk::method]
    pub fn setClearProgram(&self, wallet: AppId, rekeyBack: bool, clearProgram: Bytes) {
        self.require_terminal_update(wallet);
        self.clear_program.set(clearProgram);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn initBoxedContract(&self, wallet: AppId, version: String, size: u64) {
        self.require_terminal_update(wallet);
        self.child_contract_version.set(version);
        if !self.boxed_contract.exists() {
            self.boxed_contract.create(size);
        } else {
            self.boxed_contract.resize(size);
        }
    }

    #[puya_sdk::method]
    pub fn loadBoxedContract(&self, wallet: AppId, offset: u64, data: Bytes) {
        let sender = get_spending_account(wallet);
        let dao_wallet = self.get_akita_dao_wallet();
        puya_sdk::logged_assert!(wallet == dao_wallet, "errNdao");
        puya_sdk::logged_assert!(sender == dao_wallet.address(), "errNdao");

        let expected_previous_calls: u64 = offset / 2026;
        let txn = Transaction(tx::group_index() - expected_previous_calls - 1);
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 4
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == SEL_PLUGIN_INIT_BOXED()
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        puya_sdk::logged_assert!(self.boxed_contract.exists(), "errCnst");
        self.boxed_contract.replace(offset, data);
    }

    #[puya_sdk::method]
    pub fn deleteBoxedContract(&self, wallet: AppId, rekeyBack: bool) {
        let sender = get_spending_account(wallet);
        let dao_wallet = self.get_akita_dao_wallet();
        puya_sdk::logged_assert!(wallet == dao_wallet, "errNdao");
        puya_sdk::logged_assert!(sender == dao_wallet.address(), "errNdao");
        self.boxed_contract.delete();
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn updateApp(&self, wallet: AppId, rekeyBack: bool, appId: AppId) {
        let sender = self.require_upgrade_execution(wallet, appId.0);
        self.require_preceding_load();
        self.push_update(sender, wallet, rekeyBack, appId, 0, 0);
    }

    #[puya_sdk::method]
    pub fn updateAppWithSchema(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        globalNumUint: u64,
        globalNumBytes: u64,
    ) {
        let sender = self.require_upgrade_execution(wallet, appId.0);
        self.require_preceding_load();
        self.push_update(
            sender,
            wallet,
            rekeyBack,
            appId,
            globalNumUint,
            globalNumBytes,
        );
    }

    #[puya_sdk::method]
    pub fn updateAkitaDaoAppIDForApp(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        newAkitaDAOAppID: AppId,
    ) {
        let sender = self.require_upgrade_execution(wallet, appId.0);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(appId);
        itxn::field_rekey_to(rekey_address_shared(rekeyBack, wallet));
        itxn::field_application_args(SEL_UPDATE_AKITA_DAO());
        // Pass through the already-router-validated ABI argument bytes verbatim.
        itxn::field_application_args(tx::application_args(4));
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn updateAkitaDaoEscrowForApp(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        appId: AppId,
        newEscrow: EscrowConfig,
    ) {
        let sender = self.require_upgrade_execution(wallet, appId.0);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(appId);
        itxn::field_rekey_to(rekey_address_shared(rekeyBack, wallet));
        itxn::field_application_args(SEL_UPDATE_AKITA_DAO_ESCROW());
        itxn::field_application_args(newEscrow.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn updateRevocation(&self, wallet: AppId, rekeyBack: bool, app: AppId) {
        let appId = akita_app_list_u64(self.akita_dao.value(), 11);
        let sender = self.require_upgrade_execution(wallet, appId);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(AppId(appId));
        itxn::field_rekey_to(rekey_address_shared(rekeyBack, wallet));
        itxn::field_application_args(SEL_UPDATE_REVOCATION());
        // Pass through the already-router-validated ABI argument bytes verbatim.
        itxn::field_application_args(tx::application_args(3));
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method]
    pub fn updateFactoryChildContract(&self, wallet: AppId, rekeyBack: bool, factoryAppId: AppId) {
        let sender = self.require_upgrade_execution(wallet, factoryAppId.0);
        self.require_preceding_load();
        puya_sdk::logged_assert!(self.boxed_contract.exists(), "errCnst");
        let contract_size = self.boxed_contract.length();
        let version = self.child_contract_version.value();

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_sender(sender);
        itxn::field_application_id(factoryAppId);
        itxn::field_application_args(SEL_FACTORY_INIT_BOXED());
        itxn::field_application_args(version.arc4_encode());
        itxn::field_application_args(contract_size.arc4_encode());
        itxn::field_fee(0);

        let mut offset: u64 = 0;
        while offset < contract_size {
            let remaining = contract_size - offset;
            let chunk_size = if remaining < FACTORY_LOAD_CHUNK_SIZE {
                remaining
            } else {
                FACTORY_LOAD_CHUNK_SIZE
            };
            let chunk = self.boxed_contract.extract(offset, chunk_size);
            let is_last_chunk = offset + chunk_size >= contract_size;
            itxn::next();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_sender(sender);
            itxn::field_application_id(factoryAppId);
            itxn::field_rekey_to(if is_last_chunk {
                rekey_address_shared(rekeyBack, wallet)
            } else {
                Address::zero()
            });
            itxn::field_application_args(SEL_FACTORY_LOAD_BOXED());
            itxn::field_application_args(offset.arc4_encode());
            itxn::field_application_args(chunk.arc4_encode());
            itxn::field_fee(0);
            offset += FACTORY_LOAD_CHUNK_SIZE;
        }
        itxn::submit();
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaUpdateAkitaDaoPluginAbi {
    #[puya_sdk::method(name = "updateAkitaDAO")]
    fn update_akita_dao(&self, arg0: u64);
    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    fn update_akita_daoescrow(&self, arg0: (puya_sdk::String, u64));
    #[puya_sdk::method(name = "updateRevocation")]
    fn update_revocation(&self, arg0: u64);
    #[puya_sdk::method(name = "update")]
    fn update(&self, arg0: puya_sdk::String);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaUpdateAkitaDaoPluginAbiMarker;
impl AkitaUpdateAkitaDaoPluginAbi for AkitaUpdateAkitaDaoPluginAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait DaoAbi {
    #[puya_sdk::method(name = "getProposal")]
    fn get_proposal(&self, arg0: u64) -> (u8, puya_sdk::FixedBytes<36>, (u64, u64, u64), puya_sdk::Address, u64, u64, u64, puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>);
    #[puya_sdk::method(name = "isUpgradeLease")]
    fn is_upgrade_lease(&self, arg0: u64, arg1: puya_sdk::FixedBytes<32>) -> bool;
    #[puya_sdk::method(name = "mustGetExecution")]
    fn must_get_execution(&self, arg0: puya_sdk::FixedBytes<32>) -> (u64, u64);
    #[puya_sdk::method(name = "opUp")]
    fn op_up(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct DaoAbiMarker;
impl DaoAbi for DaoAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait FactoryAbi {
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: puya_sdk::String, arg1: u64);
    #[puya_sdk::method(name = "loadBoxedContract")]
    fn load_boxed_contract(&self, arg0: u64, arg1: puya_sdk::Bytes);
}

#[allow(dead_code, non_camel_case_types)]
struct FactoryAbiMarker;
impl FactoryAbi for FactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PluginAbi {
    #[puya_sdk::method(name = "loadBoxedContract")]
    fn load_boxed_contract(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Bytes);
    #[puya_sdk::method(name = "initBoxedContract")]
    fn init_boxed_contract(&self, arg0: u64, arg1: puya_sdk::String, arg2: u64);
    #[puya_sdk::method(name = "updateApp")]
    fn update_app(&self, arg0: u64, arg1: bool, arg2: u64);
    #[puya_sdk::method(name = "updateAppWithSchema")]
    fn update_app_with_schema(&self, arg0: u64, arg1: bool, arg2: u64, arg3: u64, arg4: u64);
    #[puya_sdk::method(name = "updateFactoryChildContract")]
    fn update_factory_child_contract(&self, arg0: u64, arg1: bool, arg2: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct PluginAbiMarker;
impl PluginAbi for PluginAbiMarker {}

