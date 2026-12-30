//! Port of Akita's `StakingPoolFactory`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/staking-pool/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiCall, AbiPayment, Arc4Codec};
use avm_sdk::gtxn::PaymentTxn;
use avm_sdk::{
    Address, AppId, Bytes, OnCompletion, String, TxnType, global, interface_stub_impl, itxn,
    logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const STAKING_POOL_CLEAR_PROGRAM: &[u8] = &[0x0b, 0x81, 0x01, 0x43];

#[avm_sdk::contract(
    name = "StakingPoolFactory",
    state_totals(global_uints = 8, global_bytes = 56, local_uints = 0, local_bytes = 0)
)]
pub struct StakingPoolFactory {}

impl AkitaBaseState for StakingPoolFactory {}
impl FeeGeneratorState for StakingPoolFactory {}
impl FactoryState for StakingPoolFactory {}

#[avm_sdk::contract(
    name = "StakingPoolFactory",
    interfaces = [FactoryBase, FeeGeneratorBase, AkitaBase],
    method_order = "explicit_first"
)]
impl StakingPoolFactory {
    fn poolCreationFee(&self) -> u64 {
        if tx::sender() == self.daoWalletAddress() {
            return 0;
        }
        get_staking_fees(self.akitaDAO().value()).0
    }

    fn poolRoyalty(&self) -> u64 {
        if tx::sender() == self.daoWalletAddress() {
            return 0;
        }
        let fees = get_staking_fees(self.akitaDAO().value());
        let impact_app = get_akita_social_app_list(self.akitaDAO().value()).impact;
        let mut impact = 0u64;
        if impact_app != 0 {
            impact = get_user_impact(self.akitaDAO().value(), tx::sender());
        }
        impact_range(impact, fees.1, fees.2)
    }

    fn poolCost(&self, referralMbr: u64) -> u64 {
        let refundable_mbr = self.childPagesMbr(4)
            + (GLOBAL_STATE_KEY_UINT_COST * 14)
            + (GLOBAL_STATE_KEY_BYTES_COST * 10)
            + global::min_balance();
        self.poolCreationFee() + refundable_mbr + referralMbr
    }

    fn createPool(
        &self,
        payment: PaymentTxn,
        title: String,
        r#type: u8,
        marketplace: Address,
        stakeKey: RootKey,
        minimumStakeAmount: u64,
        allowLateSignups: bool,
        gateID: u64,
        maxEntries: u64,
        referrer: Address,
        legacy: bool,
    ) -> u64 {
        let dao = self.akitaDAO().value();
        logged_assert!(self.boxedContract().exists(), "errCnst");
        logged_assert!(
            r#type == POOL_STAKING_TYPE_NONE
                || r#type == POOL_STAKING_TYPE_HEARTBEAT
                || r#type == POOL_STAKING_TYPE_SOFT
                || r#type == POOL_STAKING_TYPE_HARD
                || r#type == POOL_STAKING_TYPE_LOCK,
            "errIvtp"
        );
        logged_assert!(
            r#type == POOL_STAKING_TYPE_NONE || stakeKey.address != Address::zero(),
            "errTyrq"
        );

        let childCreationMBR = self.childPagesMbr(4)
            + (GLOBAL_STATE_KEY_UINT_COST * 14)
            + (GLOBAL_STATE_KEY_BYTES_COST * 10);
        let refundableMBR = childCreationMBR + global::min_balance();

        let creationFee = self.poolCreationFee();
        let mut leftover = creationFee;
        let mut referralMbr = 0u64;
        let escrow_config = self.akitaDAOEscrow().value();
        if creationFee > 0 {
            let escrow_addr = AppId(escrow_config.app).address();
            let (l, m) = if legacy {
                legacy_send_referral_payment(dao, 0, creationFee, escrow_addr)
            } else {
                send_referral_payment_to(dao, referrer, 0, creationFee, escrow_addr)
            };
            leftover = l;
            referralMbr = m;
        }

        let totalMBR = creationFee + refundableMBR + referralMbr;
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == totalMBR, "errIpay");

        let akitaRoyalty = self.poolRoyalty();

        if leftover > 0 {
            AbiPayment::new(AppId(escrow_config.app).address(), leftover).submit();
        }

        // pool.call.create(...)
        itxn::begin();
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_global_num_byte_slice(10);
        itxn::field_global_num_uint(14);
        let extra_pages = self.childExtraPages(4);
        itxn::field_extra_program_pages(extra_pages);
        itxn::field_clear_state_program_pages(Bytes::from_slice(
            STAKING_POOL_CLEAR_PROGRAM,
        ));
        itxn::field_approval_program_pages(self.childApprovalChunk(0));
        itxn::field_approval_program_pages(self.childApprovalChunk(1));
        itxn::field_approval_program_pages(self.childApprovalChunk(2));
        itxn::field_approval_program_pages(self.childApprovalChunk(3));
        itxn::field_application_args(Bytes::from_slice(SEL_STAKING_POOL_CREATE));
        itxn::field_application_args(title.arc4_encode());
        itxn::field_application_args(r#type.arc4_encode());
        itxn::field_application_args(tx::sender().arc4_encode());
        itxn::field_application_args(
            FunderInfo {
                account: payment.sender(),
                amount: refundableMBR,
            }
            .arc4_encode(),
        );
        itxn::field_application_args(marketplace.arc4_encode());
        itxn::field_application_args(stakeKey.arc4_encode());
        itxn::field_application_args(minimumStakeAmount.arc4_encode());
        itxn::field_application_args(allowLateSignups.arc4_encode());
        itxn::field_application_args(gateID.arc4_encode());
        itxn::field_application_args(maxEntries.arc4_encode());
        itxn::field_application_args(dao.arc4_encode());
        itxn::field_application_args(escrow_config.arc4_encode());
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_fee(0);
        itxn::submit();
        let new_pool_app = itxn::group_created_application_id(0);

        AbiPayment::new(
            AppId(new_pool_app.0).address(),
            global::min_balance(),
        )
        .submit();
        AbiCall::new(AppId(new_pool_app.0), SEL_STAKING_POOL_INIT)
            .args((akitaRoyalty,))
            .submit();
        new_pool_app.0
    }

    // ========================================================================
    // Life cycle methods
    // ========================================================================

    #[avm_sdk::method(create = "require")]
    pub fn create(
        &self,
        version: String,
        childVersion: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.version().set(version);
        self.childContractVersion().set(childVersion);
        self.akitaDAO().set(akitaDAO);
        self.akitaDAOEscrow().set(akitaDAOEscrow);
    }

    // ========================================================================
    // Pool factory methods
    // ========================================================================

    #[avm_sdk::method]
    pub fn newPool(
        &self,
        payment: PaymentTxn,
        title: String,
        r#type: u8,
        marketplace: Address,
        stakeKey: RootKey,
        minimumStakeAmount: u64,
        allowLateSignups: bool,
        gateID: u64,
        maxEntries: u64,
        wallet: u64,
    ) -> u64 {
        let p = principal_of(self.akitaDAO().value(), wallet);
        self.createPool(
            payment,
            title,
            r#type,
            marketplace,
            stakeKey,
            minimumStakeAmount,
            allowLateSignups,
            gateID,
            maxEntries,
            p.referrer,
            false,
        )
    }

    #[avm_sdk::method(name = "newPool")]
    pub fn legacyNewPool(
        &self,
        payment: PaymentTxn,
        title: String,
        r#type: u8,
        marketplace: Address,
        stakeKey: RootKey,
        minimumStakeAmount: u64,
        allowLateSignups: bool,
        gateID: u64,
        maxEntries: u64,
    ) -> u64 {
        self.createPool(
            payment,
            title,
            r#type,
            marketplace,
            stakeKey,
            minimumStakeAmount,
            allowLateSignups,
            gateID,
            maxEntries,
            Address::zero(),
            true,
        )
    }

    #[avm_sdk::method]
    pub fn deletePool(&self, appId: u64) {
        logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNcre"
        );
        let funder = get_funder(appId);
        let self_addr = global::current_application_address();
        let balance_before = self_addr.balance();
        let min_before = self_addr.min_balance();

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(appId));
        itxn::field_application_args(Bytes::from_slice(SEL_STAKING_POOL_DELETE));
        itxn::field_application_args(tx::sender().arc4_encode());
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_fee(0);
        itxn::submit();

        refund_released(
            funder.account,
            funder.amount,
            balance_before,
            min_before,
            0,
        );
    }

    #[avm_sdk::method(readonly, name = "newPoolCost")]
    pub fn hintedNewPoolCost(&self, wallet: u64) -> u64 {
        let mut referral_mbr = 0u64;
        if self.poolCreationFee() > 0 {
            let referrer = quote_referrer_of(self.akitaDAO().value(), wallet);
            referral_mbr = referral_fee_to(self.akitaDAO().value(), referrer, 0);
        }
        self.poolCost(referral_mbr)
    }

    #[avm_sdk::method(readonly, name = "newPoolCost")]
    pub fn legacyNewPoolCost(&self) -> u64 {
        let mut referral_mbr = 0u64;
        if self.poolCreationFee() > 0 {
            referral_mbr = legacy_referral_fee(self.akitaDAO().value(), 0);
        }
        self.poolCost(referral_mbr)
    }

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self, winningTickets: u64) -> StakingPoolMBRData {
        StakingPoolMBRData {
            entries: POOL_ENTRIES_BASE_MBR,
            uniques: POOL_UNIQUES_MBR,
            entriesByAddress: POOL_ENTRIES_BY_ADDRESS_EXACT_MBR,
            rewards: rewards_mbr(winningTickets),
            disbursements: POOL_DISBURSEMENT_SMBR,
        }
    }


}

interface_stub_impl!(FactoryBase for StakingPoolFactory);
interface_stub_impl!(FeeGeneratorBase for StakingPoolFactory);
interface_stub_impl!(AkitaBase for StakingPoolFactory);
