//! Port of Akita ARC-58 `GuildFactory`
//! (`arc58/guilds/factory/contract.algo.ts` and `registry.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall, AbiPayment};
use avm_sdk::gtxn::{PaymentTxn, Transaction, TransactionBase};
use avm_sdk::{
    AppId, Arc4Codec, Bytes, GlobalState, OnCompletion, String, TxnType, global,
    interface_stub_impl, intrinsics, logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "GuildFactory",
    avm_version = "13",
    state_totals(
        global_bytes = 56,
        global_uints = 8,
        local_bytes = 0,
        local_uints = 0
    )
)]
pub struct GuildFactory {
    #[state(key = "child_contract_version")]
    childContractVersion: GlobalState<String>,
    #[state(key = "consensus_factory")]
    consensusFactory: GlobalState<AppId>,
}

impl AkitaBaseState for GuildFactory {}
impl FeeGeneratorState for GuildFactory {}
impl ProgramRegistryState for GuildFactory {}

#[avm_sdk::contract(
    name = "GuildFactory",
    interfaces = [ProgramRegistryBase, FeeGeneratorBase, AkitaBase],
    method_order = "explicit_first"
)]
impl GuildFactory {
    // =========================================================================
    // Private helpers
    // =========================================================================

    fn getAkitaAppList(&self) -> AkitaAppList {
        let (bytes, _) = intrinsics::app_global_get_ex_bytes(
            self.akitaDAO().get().0,
            Bytes::from_str(GS_KEY_DAO_APP_LIST),
        );
        arc4::decode::<AkitaAppList>(bytes)
    }

    fn getGuildCreateFee(&self) -> u64 {
        let (fees, exists) = intrinsics::app_global_get_ex_bytes(
            self.akitaDAO().get().0,
            Bytes::from_str(GS_KEY_DAO_GUILD_FEES),
        );
        logged_assert!(exists, "errGfgf");
        arc4::decode::<GuildFees>(fees).createFee
    }

    fn consensusCost(&self, name: String) -> u64 {
        AbiCall::new(self.consensusFactory.get(), SEL_CONSENSUS_FACTORY_COST)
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

    #[avm_sdk::method]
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
        self.childContractVersion.set(v);
        self.initialize_program(mbrPayment, name, size);
    }

    #[avm_sdk::method(create = "require")]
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
        self.akitaDAO().set(akitaDAO);
        self.akitaDAOEscrow().set(akitaDAOEscrow);
        self.consensusFactory.set(consensusFactory);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akitaDAOEscrow().set(config);
    }

    #[avm_sdk::method]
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
                    && txn.app_args(0) == Bytes::from_slice(SEL_LOAD_BOXED_CONTRACT)
                    && txn.app_args(1).as_u64() == i * GUILD_FACTORY_PUSH_CHUNK_SIZE
                    && txn.app_args(2).len() == chunkSize + 2,
                "errIcor"
            );
            i += 1;
        }

        self.childContractVersion.set(version);
        self.programs()
            .box_at(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY))
            .resize(size);
    }

    #[avm_sdk::method]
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
                && txn.app_args(0) == Bytes::from_slice(SEL_INIT_BOXED_CONTRACT),
            "errIcor"
        );
        self.programs()
            .box_at(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY))
            .replace(offset, data);
    }

    // =========================================================================
    // Guild factory methods
    // =========================================================================

    #[avm_sdk::method]
    pub fn updateGuild(&self, guild: AppId) {
        self.require_program(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY));
        let (creator, exists) = intrinsics::app_global_get_ex_bytes(
            guild.0,
            Bytes::from_str(GS_KEY_CREATOR),
        );
        logged_assert!(
            exists && tx::sender() == avm_sdk::Address::from_bytes(creator),
            "errGcrt"
        );

        let version = self.childContractVersion.get();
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
        intrinsics::itxn_field_application_args(Bytes::from_slice(SEL_UPDATE_GUILD));
        intrinsics::itxn_field_application_args(version.arc4_encode());
        intrinsics::itxn_field_clear_state_program_pages(Bytes::from_slice(STUB_CLEAR_PROGRAM));
        intrinsics::itxn_field_approval_program_pages(p0);
        intrinsics::itxn_field_approval_program_pages(p1);
        intrinsics::itxn_field_approval_program_pages(p2);
        intrinsics::itxn_field_approval_program_pages(p3);
        intrinsics::itxn_submit();
    }

    #[avm_sdk::method]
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
        let consensusFactory = self.consensusFactory.get();
        let consensus: AppId =
            AbiCall::new(consensusFactory, SEL_CONSENSUS_FACTORY_NEW_CONSENSUS)
                .txns((AbiPayment::new(consensusFactory.address(), consensusCost),))
                .args((consensusName, governanceConfig))
                .submit_ret::<AppId>();

        let version = self.childContractVersion.get();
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
        intrinsics::itxn_field_application_args(Bytes::from_slice(SEL_CREATE_GUILD));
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

        inner_pay(guild.address(), global::min_balance());
        AbiCall::new(consensus, SEL_CONSENSUS_BIND_GUILD)
            .args((guild,))
            .submit();
        if createFee > 0 {
            inner_pay(self.akitaDAOEscrow().get().app.address(), createFee);
        }
        GuildDeployment { guild, consensus }
    }

    // =========================================================================
    // Read-only methods
    // =========================================================================

    #[avm_sdk::method(readonly)]
    pub fn guildCreateFee(&self) -> u64 {
        self.getGuildCreateFee()
    }

    #[avm_sdk::method(readonly)]
    pub fn cost(&self, consensusName: String) -> u64 {
        self.require_program(String::from_str(GUILD_FACTORY_GUILD_PROGRAM_KEY));
        self.guildMbr() + self.consensusCost(consensusName) + self.getGuildCreateFee()
    }
}

interface_stub_impl!(FeeGeneratorBase for GuildFactory);
interface_stub_impl!(ProgramRegistryBase for GuildFactory);
interface_stub_impl!(AkitaBase for GuildFactory);
