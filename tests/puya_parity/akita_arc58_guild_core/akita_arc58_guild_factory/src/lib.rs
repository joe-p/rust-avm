//! Port of Akita ARC-58 `GuildFactory`
//! (`arc58/guilds/factory/contract.algo.ts` and `registry.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, AbiPayment};
use puya_sdk::gtxn::{PaymentTxn, Transaction, TransactionBase};
use puya_sdk::{
    AppId,
    Arc4Codec,
    Bytes,
    GlobalState,
    OnCompletion,
    String,
    TxnType,
    global,
    intrinsics,
    logged_assert,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "GuildFactory",
    avm_version = "13",
    state_totals(global_bytes = 56, global_uints = 8)
)]
pub struct GuildFactory {
    #[state(name = "childContractVersion")]
    child_contract_version: GlobalState<String>,
    #[state(name = "consensusFactory")]
    consensus_factory: GlobalState<AppId>,
}

impl AkitaBaseState for GuildFactory {}
impl FeeGeneratorState for GuildFactory {}
impl ProgramRegistryState for GuildFactory {}

#[puya_sdk::contract(
    name = "GuildFactory",
)]
impl GuildFactory {
    // =========================================================================
    // Private helpers
    // =========================================================================

    fn getAkitaAppList(&self) -> AkitaAppList {
        let (bytes, _) = intrinsics::app_global_get_ex_bytes(
            self.akita_dao().get().0,
            Bytes::from_str(GS_KEY_DAO_APP_LIST),
        );
        arc4::decode::<AkitaAppList>(bytes)
    }

    fn getGuildCreateFee(&self) -> u64 {
        let (fees, exists) = intrinsics::app_global_get_ex_bytes(
            self.akita_dao().get().0,
            Bytes::from_str(GS_KEY_DAO_GUILD_FEES),
        );
        logged_assert!(exists, "errGfgf");
        arc4::decode::<GuildFees>(fees).createFee
    }

    fn consensusCost(&self, name: String) -> u64 {
        AbiCall::new(self.consensus_factory.get(), SEL_CONSENSUS_FACTORY_COST())
            .args((name,))
            .submit_ret::<u64>()
    }

    fn guildMbr(&self) -> u64 {
        8 * MIN_PROGRAM_PAGES
            + GLOBAL_STATE_KEY_UINT_COST * GUILD_NUM_GLOBAL_UINTS
            + GLOBAL_STATE_KEY_BYTES_COST * GUILD_NUM_GLOBAL_BYTES
            + global::min_balance()
    }

    // =========================================================================
    // Program registry methods
    // =========================================================================

    #[puya_sdk::method]
    pub fn initProgram(&self, mbrPayment: PaymentTxn, programName: String, size: u64) {
        let name = programName;
        self.validate_program_name(name);
        logged_assert!(
            name == String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY),
            "errGfty"
        );
        let expectedSender = if self.programs().exists(name) {
            self.get_akita_dao_wallet().address()
        } else {
            global::creator_address()
        };
        logged_assert!(tx::sender() == expectedSender, "errNdao");
        let v = self.version().get();
        self.child_contract_version.set(v);
        self.initialize_program(mbrPayment, name, size);
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(
        &self,
        version: String,
        akitaDAO: AppId,
        akitaDAOEscrow: EscrowConfig,
        consensusFactory: AppId,
    ) {
        logged_assert!(!version.is_empty(), "errGfvr");
        logged_assert!(
            akitaDAO.0 > 0
                && akitaDAOEscrow.app.0 > 0
                && !akitaDAOEscrow.name.is_empty()
                && consensusFactory.0 > 0,
            "errGfcf"
        );
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.akita_dao_escrow().set(akitaDAOEscrow);
        self.consensus_factory.set(consensusFactory);
    }

    #[puya_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao_escrow().set(config);
    }

    #[puya_sdk::method]
    pub fn initBoxedContract(&self, version: String, size: u64) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        logged_assert!(!version.is_empty(), "errGfvr");
        logged_assert!(
            size > 0 && size <= MAX_GUILD_APPROVAL_PROGRAM_SIZE,
            "errGfcf"
        );
        self.require_program(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY));

        let chunks: u64 = (size + GUILD_FACTORY_PUSH_CHUNK_SIZE - 1) / GUILD_FACTORY_PUSH_CHUNK_SIZE;
        logged_assert!(
            tx::group_index() + chunks < global::group_size(),
            "errIcor"
        );
        let mut i = 0u64;
        while i < chunks {
            let txn = Transaction::from_group_index(tx::group_index() + i + 1);
            let remaining: u64 = size - i * GUILD_FACTORY_PUSH_CHUNK_SIZE;
            let chunkSize: u64 = if remaining > GUILD_FACTORY_PUSH_CHUNK_SIZE {
                GUILD_FACTORY_PUSH_CHUNK_SIZE
            } else {
                remaining
            };
            logged_assert!(
                txn.type_enum() == TxnType::ApplicationCall as u64
                    && txn.application_id() == global::current_application_id()
                    && txn.on_completion() == OnCompletion::NoOp as u64
                    && txn.sender() == tx::sender()
                    && txn.num_app_args() == 3
                    && txn.app_args(0) == SEL_LOAD_BOXED_CONTRACT()
                    && txn.app_args(1).as_u64() == i * GUILD_FACTORY_PUSH_CHUNK_SIZE
                    && txn.app_args(2).len() == chunkSize + 2,
                "errIcor"
            );
            i += 1;
        }

        self.child_contract_version.set(version);
        self.programs()
            .box_at(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY))
            .resize(size);
    }

    #[puya_sdk::method]
    pub fn loadBoxedContract(&self, offset: u64, data: Bytes) {
        logged_assert!(
            offset % GUILD_FACTORY_PUSH_CHUNK_SIZE == 0,
            "errIcor"
        );
        let previousCalls: u64 = offset / GUILD_FACTORY_PUSH_CHUNK_SIZE + 1;
        logged_assert!(
            tx::group_index() >= previousCalls,
            "errIcor"
        );
        let txn = Transaction::from_group_index(tx::group_index() - previousCalls);
        logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.sender() == tx::sender()
                && txn.num_app_args() == 3
                && txn.app_args(0) == SEL_INIT_BOXED_CONTRACT(),
            "errIcor"
        );
        self.programs()
            .box_at(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY))
            .replace(offset, data);
    }

    // =========================================================================
    // Guild factory methods
    // =========================================================================

    #[puya_sdk::method]
    pub fn updateGuild(&self, guild: AppId) {
        self.require_program(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY));
        let (creator, exists) = intrinsics::app_global_get_ex_bytes(
            guild.0,
            Bytes::from_str(GS_KEY_CREATOR),
        );
        logged_assert!(
            exists && tx::sender() == puya_sdk::Address::from_bytes(creator),
            "errGcrt"
        );

        let version = self.child_contract_version.get();
        let key = String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY);
        let p0 = self.program_chunk(key, 0);
        let p1 = self.program_chunk(key, MAX_AVM_BYTE_ARRAY_LENGTH);
        let p2 = self.program_chunk(key, MAX_AVM_BYTE_ARRAY_LENGTH * 2);
        let p3 = self.program_chunk(key, MAX_AVM_BYTE_ARRAY_LENGTH * 3);

        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_field_on_completion(OnCompletion::UpdateApplication as u64);
        intrinsics::itxn_field_application_id(guild);
        intrinsics::itxn_field_application_args(SEL_UPDATE_GUILD());
        intrinsics::itxn_field_application_args(version.arc4_encode());
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(STUB_CLEAR_PROGRAM));
        intrinsics::itxn_field_approval_program_pages(p0);
        intrinsics::itxn_field_approval_program_pages(p1);
        intrinsics::itxn_field_approval_program_pages(p2);
        intrinsics::itxn_field_approval_program_pages(p3);
        intrinsics::itxn_submit();
    }

    #[puya_sdk::method]
    pub fn newGuild(
        &self,
        payment: PaymentTxn,
        consensusName: String,
        baseConfig: GuildBaseConfig,
        governanceConfig: Bytes,
    ) -> GuildDeployment {
        self.require_program(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY));
        let consensusCost = self.consensusCost(consensusName);
        let createFee = self.getGuildCreateFee();
        let walletFactory = AppId(self.getAkitaAppList().wallet);
        logged_assert!(walletFactory.0 > 0, "errGfcf");
        logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == self.guildMbr() + consensusCost + createFee,
            "errGfpy"
        );
        let consensusFactory = self.consensus_factory.get();
        let consensus: AppId =
            AbiCall::new(consensusFactory, SEL_CONSENSUS_FACTORY_NEW_CONSENSUS())
                .txns((AbiPayment::new(consensusFactory.address(), consensusCost),))
                .args((consensusName, governanceConfig))
                .submit_ret::<AppId>();

        let version = self.child_contract_version.get();
        let key = String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY);
        let p0 = self.program_chunk(key, 0);
        let p1 = self.program_chunk(key, MAX_AVM_BYTE_ARRAY_LENGTH);
        let p2 = self.program_chunk(key, MAX_AVM_BYTE_ARRAY_LENGTH * 2);
        let p3 = self.program_chunk(key, MAX_AVM_BYTE_ARRAY_LENGTH * 3);

        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::ApplicationCall as u64);
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_field_on_completion(OnCompletion::NoOp as u64);
        intrinsics::itxn_field_global_num_byte_slice(GUILD_NUM_GLOBAL_BYTES);
        intrinsics::itxn_field_global_num_uint(GUILD_NUM_GLOBAL_UINTS);
        intrinsics::itxn_field_extra_program_pages(7);
        intrinsics::itxn_field_application_args(SEL_CREATE_GUILD());
        intrinsics::itxn_field_application_args(version.arc4_encode());
        intrinsics::itxn_field_application_args(tx::sender().arc4_encode());
        intrinsics::itxn_field_application_args(walletFactory.arc4_encode());
        intrinsics::itxn_field_application_args(consensus.arc4_encode());
        intrinsics::itxn_field_application_args(baseConfig.arc4_encode());
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(STUB_CLEAR_PROGRAM));
        intrinsics::itxn_field_approval_program_pages(p0);
        intrinsics::itxn_field_approval_program_pages(p1);
        intrinsics::itxn_field_approval_program_pages(p2);
        intrinsics::itxn_field_approval_program_pages(p3);
        intrinsics::itxn_submit();
        let guild = intrinsics::itxn_created_application_id();

        intrinsics::itxn_begin();
        intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
        intrinsics::itxn_field_receiver(guild.address());
        intrinsics::itxn_field_amount(global::min_balance());
        intrinsics::itxn_field_fee(0);
        intrinsics::itxn_submit();
        AbiCall::new(consensus, SEL_CONSENSUS_BIND_GUILD())
            .args((guild,))
            .submit();
        if createFee > 0 {
            intrinsics::itxn_begin();
            intrinsics::itxn_field_type_enum(TxnType::Payment as u64);
            intrinsics::itxn_field_receiver(self.akita_dao_escrow().get().app.address());
            intrinsics::itxn_field_amount(createFee);
            intrinsics::itxn_field_fee(0);
            intrinsics::itxn_submit();
        }
        GuildDeployment { guild, consensus }
    }

    // =========================================================================
    // Read-only methods
    // =========================================================================

    #[puya_sdk::method(readonly)]
    pub fn guildCreateFee(&self) -> u64 {
        self.getGuildCreateFee()
    }

    #[puya_sdk::method(readonly)]
    pub fn cost(&self, consensusName: String) -> u64 {
        self.require_program(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY));
        self.guildMbr() + self.consensusCost(consensusName) + self.getGuildCreateFee()
    }

    // =========================================================================
    // Shared base-contract methods (inherent to keep router flat)
    // =========================================================================

    fn validate_program_name(&self, name: String) {
        logged_assert!(
            !name.is_empty() && name.as_bytes().len() <= MAX_GUILD_PROGRAM_NAME_BYTES,
            "errGfty"
        );
    }

    fn require_program(&self, name: String) {
        self.validate_program_name(name);
        logged_assert!(self.programs().exists(name), "errCnst");
    }

    fn program_chunk(&self, name: String, offset: u64) -> Bytes {
        self.require_program(name);
        let len = self.programs().length(name);
        if offset >= len {
            return Bytes::empty();
        }
        let remaining = len - offset;
        let chunk_len = if remaining > MAX_AVM_BYTE_ARRAY_LENGTH {
            MAX_AVM_BYTE_ARRAY_LENGTH
        } else {
            remaining
        };
        self.programs().box_at(name).extract(offset, chunk_len)
    }

    fn pages_count(&self, approval_size: u64, clear_size: u64) -> u64 {
        (approval_size + clear_size + PROGRAM_PAGE_SIZE - 1) / PROGRAM_PAGE_SIZE
    }

    fn initialize_program(&self, mbrPayment: PaymentTxn, programName: String, size: u64) {
        self.validate_program_name(programName);
        logged_assert!(
            size > 0 && size <= MAX_GUILD_APPROVAL_PROGRAM_SIZE,
            "errGfcf"
        );
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == self.program_funding(programName, size),
            "errGfpy"
        );

        let chunks: u64 = (size + PROGRAM_UPLOAD_CHUNK_SIZE - 1) / PROGRAM_UPLOAD_CHUNK_SIZE;
        logged_assert!(
            tx::group_index() + chunks < global::group_size(),
            "errIcor"
        );
        let mut i = 0u64;
        while i < chunks {
            let txn = Transaction::from_group_index(tx::group_index() + i + 1);
            let remaining: u64 = size - i * PROGRAM_UPLOAD_CHUNK_SIZE;
            let chunkSize: u64 = if remaining > PROGRAM_UPLOAD_CHUNK_SIZE {
                PROGRAM_UPLOAD_CHUNK_SIZE
            } else {
                remaining
            };
            logged_assert!(
                txn.type_enum() == TxnType::ApplicationCall as u64
                    && txn.application_id() == global::current_application_id()
                    && txn.on_completion() == OnCompletion::NoOp as u64
                    && txn.sender() == tx::sender()
                    && txn.num_app_args() == 3
                    && txn.app_args(0) == SEL_LOAD_PROGRAM()
                    && txn.app_args(1).as_u64() == i * PROGRAM_UPLOAD_CHUNK_SIZE
                    && txn.app_args(2).len() == chunkSize + 2,
                "errIcor"
            );
            i += 1;
        }
        if self.programs().exists(programName) {
            self.programs().box_at(programName).resize(size);
        } else {
            let _ = self.programs().box_at(programName).create_with_size(size);
        }
    }

    #[puya_sdk::method(name = "loadProgram")]
    pub fn load_program(&self, offset: u64, data: Bytes) {
        logged_assert!(
            offset % PROGRAM_UPLOAD_CHUNK_SIZE == 0,
            "errIcor"
        );
        let previousCalls: u64 = offset / PROGRAM_UPLOAD_CHUNK_SIZE + 1;
        logged_assert!(
            tx::group_index() >= previousCalls,
            "errIcor"
        );
        let txn = Transaction::from_group_index(tx::group_index() - previousCalls);
        logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.sender() == tx::sender()
                && txn.num_app_args() == 3
                && txn.app_args(0) == SEL_INIT_PROGRAM(),
            "errIcor"
        );
        let name = arc4::decode::<String>(txn.app_args(1));
        self.require_program(name);
        logged_assert!(
            self.programs().length(name) == txn.app_args(2).as_u64(),
            "errGfcf"
        );
        self.programs().box_at(name).replace(offset, data);
    }

    #[puya_sdk::method(name = "programMbr", readonly)]
    pub fn program_mbr(&self, programName: String, size: u64) -> u64 {
        self.validate_program_name(programName);
        2_500 + 400 * (1 + programName.as_bytes().len() + size)
    }

    #[puya_sdk::method(name = "programFunding", readonly)]
    pub fn program_funding(&self, programName: String, size: u64) -> u64 {
        let requested = self.program_mbr(programName, size);
        if !self.programs().exists(programName) {
            return requested;
        }
        let current = self.program_mbr(programName, self.programs().length(programName));
        if requested > current {
            requested - current
        } else {
            0
        }
    }

    fn get_akita_dao_wallet(&self) -> AppId {
        let (walletID, _) = intrinsics::app_global_get_ex_u64(
            self.akita_dao().get().0,
            Bytes::from_str(GS_KEY_DAO_WALLET),
        );
        AppId(walletID)
    }

    #[puya_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let (plugins, _) = intrinsics::app_global_get_ex_bytes(
            self.akita_dao().get().0,
            Bytes::from_str(GS_KEY_DAO_PLUGIN_APP_LIST),
        );
        let pluginList = arc4::decode::<PluginAppList>(plugins);
        logged_assert!(
            global::caller_application_id().0 == pluginList.update,
            "errIupg"
        );
        self.version().set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: AppId) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
