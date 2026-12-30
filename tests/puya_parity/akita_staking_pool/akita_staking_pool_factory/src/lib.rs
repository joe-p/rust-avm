//! Port of Akita's `StakingPoolFactory`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/staking-pool/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment, Arc4Codec};
use avm_sdk::gtxn::{PaymentTxn, TransactionBase};
use avm_sdk::{
    Address, AppId, AssetId, Box, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState,
    OnCompletion, String, TxnType, global, intrinsics, itxn, logged_assert, selector, tx,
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
pub struct StakingPoolFactory {
    #[state(key = "child_contract_version")]
    childContractVersion: GlobalState<String>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "bc")]
    boxedContract: Box<Bytes>,
}

#[avm_sdk::contract(name = "StakingPoolFactory")]
impl StakingPoolFactory {
    fn daoWalletAddress(&self) -> Address {
        AppId(get_akita_dao_wallet(self.akitaDAO.value())).address()
    }

    fn poolCreationFee(&self) -> u64 {
        if tx::sender() == self.daoWalletAddress() {
            return 0;
        }
        get_staking_fees(self.akitaDAO.value()).0
    }

    fn poolRoyalty(&self) -> u64 {
        if tx::sender() == self.daoWalletAddress() {
            return 0;
        }
        let fees = get_staking_fees(self.akitaDAO.value());
        let impact_app = get_akita_social_app_list(self.akitaDAO.value()).impact;
        let mut impact = 0u64;
        if impact_app != 0 {
            impact = get_user_impact(self.akitaDAO.value(), tx::sender());
        }
        impact_range(impact, fees.1, fees.2)
    }

    fn childApprovalSize(&self) -> u64 {
        boxed_program_size(b"bc")
    }

    fn childApprovalChunk(&self, index: u64) -> Bytes {
        boxed_program_chunk(b"bc", index)
    }

    fn childExtraPages(&self, clearSize: u64) -> u64 {
        program_extra_pages(
            self.childApprovalSize(),
            clearSize,
            LEGACY_CHILD_EXTRA_PROGRAM_PAGES,
        )
    }

    fn childPagesMbr(&self, clearSize: u64) -> u64 {
        program_pages_mbr(self.childExtraPages(clearSize))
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
        let dao = self.akitaDAO.value();
        logged_assert!(self.boxedContract.exists(), "errCnst");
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
        let escrow_config = self.akitaDAOEscrow.value();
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
        self.version.set(version);
        self.childContractVersion.set(childVersion);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);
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
        let p = principal_of(self.akitaDAO.value(), wallet);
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
            let referrer = quote_referrer_of(self.akitaDAO.value(), wallet);
            referral_mbr = referral_fee_to(self.akitaDAO.value(), referrer, 0);
        }
        self.poolCost(referral_mbr)
    }

    #[avm_sdk::method(readonly, name = "newPoolCost")]
    pub fn legacyNewPoolCost(&self) -> u64 {
        let mut referral_mbr = 0u64;
        if self.poolCreationFee() > 0 {
            referral_mbr = legacy_referral_fee(self.akitaDAO.value(), 0);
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

    #[avm_sdk::method]
    pub fn initBoxedContract(&self, version: String, size: u64) {
        let dao_wallet_id =
            intrinsics::app_global_get_ex_u64(self.akitaDAO.value(), Bytes::from_str("wallet")).0;
        if dao_wallet_id == 0 {
            logged_assert!(tx::sender() == global::creator_address(), "errNdao");
        } else {
            logged_assert!(
                tx::sender() == AppId(dao_wallet_id).address(),
                "errNdao"
            );
        }
        self.childContractVersion.set(version);
        if !self.boxedContract.exists() {
            let _ = self.boxedContract.create(size);
        } else {
            self.boxedContract.resize(size);
        }
    }

    #[avm_sdk::method]
    pub fn loadBoxedContract(&self, offset: u64, data: Bytes) {
        let expected_previous_calls = offset / 2032;
        let txn = avm_sdk::gtxn::Transaction::from_group_index(
            tx::group_index() - expected_previous_calls - 1,
        );
        let valid = txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id() == global::current_application_id()
            && txn.num_app_args() == 3
            && txn.on_completion() == OnCompletion::NoOp as u64
            && txn.app_args(0) == Bytes::from_slice(SEL_INIT_BOXED_CONTRACT)
            && txn.sender() == tx::sender();
        logged_assert!(valid, "errIcor");
        logged_assert!(self.boxedContract.exists(), "errCnst");
        self.boxedContract.replace(offset, data);
    }

    #[avm_sdk::method]
    pub fn deleteBoxedContract(&self) {
        logged_assert!(tx::sender() == self.daoWalletAddress(), "errNdao");
        let _ = self.boxedContract.delete();
    }

    #[avm_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        let escrow = self.akitaDAOEscrow.value();
        let escrow_addr = AppId(escrow.app).address();
        let count = split_opt_in_count(self.akitaDAO.value(), escrow_addr, asset);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );
        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();
        if count > 0 && escrow.name.as_bytes().len() != 0 {
            opt_akita_escrow_in_and_send(
                self.akitaDAO.value(),
                escrow,
                asset,
                0,
            );
        }
    }

    #[avm_sdk::method(readonly)]
    pub fn optInCost(&self, asset: u64) -> u64 {
        let escrow = self.akitaDAOEscrow.value();
        let count = split_opt_in_count(
            self.akitaDAO.value(),
            AppId(escrow.app).address(),
            asset,
        );
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        logged_assert!(
            tx::sender() == self.daoWalletAddress(),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        logged_assert!(
            tx::sender() == self.daoWalletAddress(),
            "errNdao"
        );
        let plugins = get_plugin_app_list(self.akitaDAO.value());
        logged_assert!(
            global::caller_application_id().0 == plugins.update,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        logged_assert!(
            tx::sender() == self.daoWalletAddress(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
