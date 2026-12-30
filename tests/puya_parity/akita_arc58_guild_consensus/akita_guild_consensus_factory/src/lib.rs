//! Port of Akita's `GuildConsensusFactory`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/guilds/consensus/factory.algo.ts`
//! and its `GuildProgramRegistry` / `UpgradeableAkitaBaseContract` bases).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::AbiPayment;
use puya_sdk::gtxn::{PaymentTransaction, Transaction};
use puya_sdk::{
    AppId,
    Arc4Codec,
    Bytes,
    OnCompletion,
    String,
    TxnType,
    global,
    intrinsics,
    itxn,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
#[allow(non_snake_case)]
fn CREATE_CONSENSUS() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaGuildConsensusFactoryAbiMarker as AkitaGuildConsensusFactoryAbi>::create)
}

/// Compiled-inside `GuildConsensusCreateStub.clearStateProgram` template
/// (`#pragma version 13; pushint 1; return`, base64 `DYEBQw==`).
const CLEAR_STUB_PROGRAM: [u8; 4] = [0x0d, 0x81, 0x01, 0x43];
const CLEAR_STUB_PROGRAM_LEN: u64 = 4;

#[puya_sdk::contract(
    name = "GuildConsensusFactory",
    avm_version = 13,
    state_totals(global_bytes = 56, global_uints = 8)
)]
pub struct GuildConsensusFactory {}

impl AkitaBaseState for GuildConsensusFactory {}
impl ProgramRegistryState for GuildConsensusFactory {}

#[puya_sdk::contract(
    name = "GuildConsensusFactory",
)]
impl GuildConsensusFactory {
    // LIFE CYCLE METHODS ---------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId) {
        puya_sdk::logged_assert!(
            !version.is_empty() && akitaDAO.0 > 0,
            "errGfcf"
        );
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    // PROGRAM REGISTRY METHODS ---------------------------------------------------------------------

    #[puya_sdk::method(name = "initProgram")]
    pub fn init_program(
        &self,
        mbrPayment: PaymentTransaction,
        programName: String,
        size: u64,
    ) {
        let name = programName;
        self.validate_program_name(name);
        puya_sdk::logged_assert!(
            name != String::from_str("guild"),
            "errGfty"
        );
        puya_sdk::logged_assert!(
            !self.programs().exists(name),
            "errGfex"
        );
        self.initialize_program(mbrPayment, name, size);
    }

    #[puya_sdk::method(name = "newConsensus")]
    pub fn new_consensus(
        &self,
        payment: PaymentTransaction,
        consensusName: String,
        governanceConfig: Bytes,
    ) -> AppId {
        puya_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errGfac"
        );
        puya_sdk::logged_assert!(
            payment_matches(
                payment,
                global::caller_application_address(),
                global::current_application_address(),
                self.cost(consensusName),
            ),
            "errGfpy"
        );

        let clear_program = Bytes::from_slice(&CLEAR_STUB_PROGRAM);
        let program_len = self.programs().length(consensusName);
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
        itxn::field_application_args(CREATE_CONSENSUS());
        itxn::field_application_args(governanceConfig.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();

        let consensus = itxn::created_application_id();
        AbiPayment::new(consensus.address(), global::min_balance()).submit();
        consensus
    }

    #[puya_sdk::method(name = "cost", readonly)]
    pub fn cost(&self, consensusName: String) -> u64 {
        puya_sdk::logged_assert!(
            consensusName != String::from_str("guild"),
            "errGfty"
        );
        self.require_program(consensusName);
        let first_byte = self.programs().box_at(consensusName).extract(0, 1);
        puya_sdk::logged_assert!(
            intrinsics::btoi(first_byte) == 13,
            "errGfcf"
        );
        self.pages_count(self.programs().length(consensusName), CLEAR_STUB_PROGRAM_LEN)
            * MIN_PROGRAM_PAGES
            + GLOBAL_STATE_KEY_UINT_COST * GUILD_CONSENSUS_GLOBAL_UINTS
            + GLOBAL_STATE_KEY_BYTES_COST * GUILD_CONSENSUS_GLOBAL_BYTES
            + global::min_balance()
    }
}

impl ProgramRegistryBase for GuildConsensusFactory {}
impl AkitaBase for GuildConsensusFactory {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaGuildConsensusFactoryAbi {
    #[puya_sdk::method(name = "create")]
    fn create(&self, arg0: puya_sdk::Bytes);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaGuildConsensusFactoryAbiMarker;
impl AkitaGuildConsensusFactoryAbi for AkitaGuildConsensusFactoryAbiMarker {}

