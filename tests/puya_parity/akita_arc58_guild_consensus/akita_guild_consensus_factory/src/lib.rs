//! Port of Akita's `GuildConsensusFactory`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/factory.algo.ts`
//! and its `GuildProgramRegistry` / `UpgradeableAkitaBaseContract` bases).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::AbiPayment;
use avm_sdk::gtxn::{PaymentTransaction, Transaction};
use avm_sdk::{
    AppId, Arc4Codec, BoxMap, Bytes, GlobalState, OnCompletion, String, TxnType, global,
    intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const INIT_PROGRAM: &[u8; 4] = avm_sdk::selector!("initProgram(pay,string,uint64)void");
const LOAD_PROGRAM: &[u8; 4] = avm_sdk::selector!("loadProgram(uint64,byte[])void");
const CREATE_CONSENSUS: &[u8; 4] = avm_sdk::selector!("create(byte[])void");

/// Compiled-inside `GuildConsensusCreateStub.clearStateProgram` template
/// (`#pragma version 13; pushint 1; return`, base64 `DYEBQw==`).
const CLEAR_STUB_PROGRAM: [u8; 4] = [0x0d, 0x81, 0x01, 0x43];
const CLEAR_STUB_PROGRAM_LEN: u64 = 4;

#[avm_sdk::contract(
    name = "GuildConsensusFactory",
    avm_version = 13,
    state_totals(global_bytes = 56, global_uints = 8, local_bytes = 0, local_uints = 0)
)]
pub struct GuildConsensusFactory {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
    #[state(key_prefix = "p")]
    programs: BoxMap<String, Bytes>,
}

#[avm_sdk::contract(name = "GuildConsensusFactory")]
impl GuildConsensusFactory {
    // PRIVATE METHODS ------------------------------------------------------------------------------

    fn validate_program_name(&self, name: String) {
        avm_sdk::logged_assert!(
            !name.is_empty() && name.len() <= MAX_GUILD_PROGRAM_NAME_BYTES,
            "errGfty"
        );
    }

    fn require_program(&self, name: String) {
        self.validate_program_name(name);
        avm_sdk::logged_assert!(self.programs.exists(name), "errCnst");
    }

    fn program_chunk(&self, name: String, offset: u64) -> Bytes {
        self.require_program(name);
        let len = self.programs.length(name);
        if offset >= len {
            return Bytes::empty();
        }
        let remaining = len - offset;
        let chunk_len = if remaining > MAX_AVM_BYTE_ARRAY_LENGTH {
            MAX_AVM_BYTE_ARRAY_LENGTH
        } else {
            remaining
        };
        self.programs.box_at(name).extract(offset, chunk_len)
    }

    fn pages_count(&self, approval_size: u64, clear_size: u64) -> u64 {
        (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE
    }

    fn initialize_program(
        &self,
        mbrPayment: PaymentTransaction,
        programName: String,
        size: u64,
    ) {
        self.validate_program_name(programName);
        avm_sdk::logged_assert!(
            size > 0 && size <= MAX_GUILD_APPROVAL_PROGRAM_SIZE,
            "errGfcf"
        );
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == self.program_funding(programName, size),
            "errGfpy"
        );

        let chunks = (size + PROGRAM_UPLOAD_CHUNK_SIZE - 1) / PROGRAM_UPLOAD_CHUNK_SIZE;
        avm_sdk::logged_assert!(
            tx::group_index() + chunks < global::group_size(),
            "errIcor"
        );
        let mut i = 0u64;
        while i < chunks {
            let txn = Transaction::from_group_index(tx::group_index() + i + 1);
            let remaining = size - i * PROGRAM_UPLOAD_CHUNK_SIZE;
            let chunkSize = if remaining > PROGRAM_UPLOAD_CHUNK_SIZE {
                PROGRAM_UPLOAD_CHUNK_SIZE
            } else {
                remaining
            };
            avm_sdk::logged_assert!(
                txn.type_enum() == TxnType::ApplicationCall as u64
                    && txn.application_id() == global::current_application_id()
                    && txn.on_completion() == OnCompletion::NoOp as u64
                    && txn.sender() == tx::sender()
                    && txn.num_app_args() == 3
                    && txn.app_args(0) == Bytes::from_slice(LOAD_PROGRAM)
                    && intrinsics::btoi(txn.app_args(1)) == i * PROGRAM_UPLOAD_CHUNK_SIZE
                    && txn.app_args(2).len() == chunkSize + 2,
                "errIcor"
            );
            i += 1;
        }
        if self.programs.exists(programName) {
            self.programs.box_at(programName).resize(size);
        } else {
            let _ = self.programs.box_at(programName).create_with_size(size);
        }
    }

    fn get_akita_dao_wallet(&self) -> AppId {
        let dao = self.akitaDAO.value();
        let (wallet_id, _) =
            intrinsics::app_global_get_ex_u64(dao.0, Bytes::from_slice(AKITA_DAO_WALLET_KEY));
        AppId(wallet_id)
    }

    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId) {
        avm_sdk::logged_assert!(
            !version.is_empty() && akitaDAO.0 > 0,
            "errGfcf"
        );
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    // PROGRAM REGISTRY METHODS ---------------------------------------------------------------------

    #[avm_sdk::method(name = "initProgram")]
    pub fn init_program(
        &self,
        mbrPayment: PaymentTransaction,
        programName: String,
        size: u64,
    ) {
        let name = programName;
        self.validate_program_name(name);
        avm_sdk::logged_assert!(
            name != String::from_str("guild"),
            "errGfty"
        );
        avm_sdk::logged_assert!(
            !self.programs.exists(name),
            "errGfex"
        );
        self.initialize_program(mbrPayment, name, size);
    }

    #[avm_sdk::method(name = "newConsensus")]
    pub fn new_consensus(
        &self,
        payment: PaymentTransaction,
        consensusName: String,
        governanceConfig: Bytes,
    ) -> AppId {
        avm_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errGfac"
        );
        avm_sdk::logged_assert!(
            payment_matches(
                payment,
                global::caller_application_address(),
                global::current_application_address(),
                self.cost(consensusName),
            ),
            "errGfpy"
        );

        let clear_program = Bytes::from_slice(&CLEAR_STUB_PROGRAM);
        let program_len = self.programs.length(consensusName);
        let extra_pages =
            self.pages_count(program_len, CLEAR_STUB_PROGRAM_LEN) - 1;
        itxn::begin();
        itxn::field_global_num_byte_slice(GUILD_CONSENSUS_GLOBAL_BYTES);
        itxn::field_global_num_uint(GUILD_CONSENSUS_GLOBAL_UINTS);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_extra_program_pages(extra_pages);
        itxn::field_clear_state_program_pages(clear_program);
        itxn::field_approval_program_pages(self.program_chunk(consensusName, 0));
        itxn::field_approval_program_pages(
            self.program_chunk(consensusName, MAX_AVM_BYTE_ARRAY_LENGTH),
        );
        itxn::field_approval_program_pages(
            self.program_chunk(consensusName, MAX_AVM_BYTE_ARRAY_LENGTH * 2),
        );
        itxn::field_approval_program_pages(
            self.program_chunk(consensusName, MAX_AVM_BYTE_ARRAY_LENGTH * 3),
        );
        itxn::field_application_args(Bytes::from_slice(CREATE_CONSENSUS));
        itxn::field_application_args(governanceConfig.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        let consensus = itxn::created_application_id();
        AbiPayment::new(consensus.address(), global::min_balance()).submit();
        consensus
    }

    #[avm_sdk::method(name = "cost", readonly)]
    pub fn cost(&self, consensusName: String) -> u64 {
        avm_sdk::logged_assert!(
            consensusName != String::from_str("guild"),
            "errGfty"
        );
        self.require_program(consensusName);
        let first_byte = self.programs.box_at(consensusName).extract(0, 1);
        avm_sdk::logged_assert!(
            intrinsics::btoi(first_byte) == 13,
            "errGfcf"
        );
        self.pages_count(self.programs.length(consensusName), CLEAR_STUB_PROGRAM_LEN)
            * MIN_PROGRAM_PAGES
            + GLOBAL_STATE_KEY_UINT_COST * GUILD_CONSENSUS_GLOBAL_UINTS
            + GLOBAL_STATE_KEY_BYTES_COST * GUILD_CONSENSUS_GLOBAL_BYTES
            + global::min_balance()
    }

    #[avm_sdk::method(name = "loadProgram")]
    pub fn load_program(&self, offset: u64, data: Bytes) {
        avm_sdk::logged_assert!(
            offset % PROGRAM_UPLOAD_CHUNK_SIZE == 0,
            "errIcor"
        );
        let previousCalls = offset / PROGRAM_UPLOAD_CHUNK_SIZE + 1;
        avm_sdk::logged_assert!(
            tx::group_index() >= previousCalls,
            "errIcor"
        );
        let txn = Transaction::from_group_index(tx::group_index() - previousCalls);
        avm_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.sender() == tx::sender()
                && txn.num_app_args() == 3
                && txn.app_args(0) == Bytes::from_slice(INIT_PROGRAM),
            "errIcor"
        );
        let name = String::from_bytes_unchecked(txn.app_args(1).extract_from(2));
        self.require_program(name);
        avm_sdk::logged_assert!(
            self.programs.length(name) == intrinsics::btoi(txn.app_args(2)),
            "errGfcf"
        );
        self.programs.box_at(name).replace(offset, data);
    }

    #[avm_sdk::method(name = "programMbr", readonly)]
    pub fn program_mbr(&self, programName: String, size: u64) -> u64 {
        self.validate_program_name(programName);
        2_500 + 400 * (1 + programName.len() + size)
    }

    #[avm_sdk::method(name = "programFunding", readonly)]
    pub fn program_funding(&self, programName: String, size: u64) -> u64 {
        let requested = self.program_mbr(programName, size);
        if !self.programs.exists(programName) {
            return requested;
        }
        let current = self.program_mbr(programName, self.programs.length(programName));
        if requested > current { requested - current } else { 0 }
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let dao = self.akitaDAO.value();
        let (plugins, _) = intrinsics::app_global_get_ex_bytes(
            dao.0,
            Bytes::from_slice(AKITA_DAO_PLUGIN_APP_LIST_KEY),
        );
        let updatePlugin = plugins.extract_u64(16);
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: AppId) {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
