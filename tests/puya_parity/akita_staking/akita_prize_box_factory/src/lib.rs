//! Port of akita-sc's `PrizeBoxFactory` (`smart_contracts/prize-box/factory.algo.ts`,
//! including the inherited `FactoryContract` / `AkitaFeeGeneratorContractWithOptIn` methods).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use avm_sdk::gtxn::{PaymentTransaction, Transaction};
use avm_sdk::{
    Address, AppId, Arc4Codec, Arc4Create, Array, AssetId, Box, Bytes, GlobalState,
    OnCompletion, String, TxnType, global, intrinsics, itxn, logged_assert, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

avm_sdk::compile_contract!(pub struct PrizeBox = "prize_box");

const INIT_BOXED_CONTRACT_SELECTOR: &[u8; 4] =
    selector!("initBoxedContract(string,uint64)void");
const DELETE_APPLICATION_SELECTOR: &[u8; 4] = selector!("deleteApplication(address)void");
const ARC58_GET_ESCROWS_SELECTOR: &[u8; 4] =
    selector!("arc58_getEscrows(string[])(uint64,address,bool)[]");
const ARC58_REKEY_TO_PLUGIN_SELECTOR: &[u8; 4] =
    selector!("arc58_rekeyToPlugin(uint64,uint64,string,uint64[],(uint64,uint64)[])void");
const REVENUE_MANAGER_OPTIN_SELECTOR: &[u8; 4] =
    selector!("optIn(uint64,bool,uint64[],pay)void");
const ARC58_VERIFY_AUTH_ADDRESS_SELECTOR: &[u8; 4] = selector!("arc58_verifyAuthAddress()void");

#[avm_sdk::contract(
    name = "PrizeBoxFactory",
    state_totals(global_uints = 8, global_bytes = 56, local_uints = 0, local_bytes = 0)
)]
pub struct PrizeBoxFactory {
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

#[avm_sdk::contract(name = "PrizeBoxFactory")]
impl PrizeBoxFactory {
    // LIFE CYCLE ----------------------------------------------------------------------------

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.childContractVersion.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    // FACTORY METHODS -----------------------------------------------------------------------

    #[avm_sdk::method(name = "mint")]
    pub fn mint(&self, payment: PaymentTransaction, owner: Address) -> u64 {
        let appMBR: u64 = MIN_PROGRAM_PAGES
            + (GLOBAL_STATE_KEY_UINT_COST * PrizeBox::GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * PrizeBox::GLOBAL_BYTES);

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount() == appMBR + global::min_balance(),
            "errIpay"
        );

        let prizeBoxApp = Arc4Create::new(&PrizeBox::CONTRACT, PrizeBox::METHOD_CREATE)
            .args((
                owner,
                FunderInfo {
                    account: payment.sender(),
                    amount: appMBR,
                },
            ))
            .submit_created();

        AbiPayment::new(prizeBoxApp.address(), global::min_balance()).submit();

        prizeBoxApp.0
    }

    #[avm_sdk::method(name = "deletePrizeBox")]
    pub fn delete_prize_box(&self, appId: u64) {
        let balanceBefore = global::current_application_address().balance();
        let minBefore = global::current_application_address().min_balance();

        logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNapb"
        );
        let funder = get_funder(appId);
        let receiver = funder.account;
        let recorded = funder.amount;

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_on_completion(OnCompletion::DeleteApplication);
        itxn::field_application_id(AppId(appId));
        itxn::field_application_args(Bytes::from_slice(DELETE_APPLICATION_SELECTOR));
        itxn::field_application_args(tx::sender().arc4_encode());
        itxn::field_fee(0);
        itxn::submit();

        let _ = self.refund_released(receiver, recorded, balanceBefore, minBefore, 0);
    }

    fn released_refund(
        &self,
        recorded: u64,
        balanceBefore: u64,
        minBefore: u64,
        forwarded: u64,
    ) -> u64 {
        let me = global::current_application_address();
        let gross = me.balance() + forwarded;
        let received = if gross > balanceBefore {
            gross - balanceBefore
        } else {
            0
        };
        let minAfter = me.min_balance();
        let released = if minBefore > minAfter {
            minBefore - minAfter
        } else {
            0
        };
        let refund = received + released;
        if refund > recorded { recorded } else { refund }
    }

    fn refund_released(
        &self,
        receiver: Address,
        recorded: u64,
        balanceBefore: u64,
        minBefore: u64,
        forwarded: u64,
    ) -> u64 {
        let refund = self.released_refund(recorded, balanceBefore, minBefore, forwarded);
        if refund > 0 {
            AbiPayment::new(receiver, refund).submit();
        }
        refund
    }

    #[avm_sdk::method(name = "mintCost", readonly)]
    pub fn mint_cost(&self) -> u64 {
        MIN_PROGRAM_PAGES
            + (GLOBAL_STATE_KEY_UINT_COST * PrizeBox::GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * PrizeBox::GLOBAL_BYTES)
            + global::min_balance()
    }

    // INHERITED FACTORY METHODS -------------------------------------------------------------

    #[avm_sdk::method(name = "initBoxedContract")]
    pub fn init_boxed_contract(&self, version: String, size: u64) {
        let (daoWalletId, _) = intrinsics::app_global_get_ex_u64(
            self.akitaDAO.value(),
            Bytes::from_slice(AKITA_DAO_GLOBAL_STATE_KEY_WALLET),
        );
        let authorized = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(daoWalletId).address()
        };
        logged_assert!(authorized, "errNdao");

        self.childContractVersion.set(version);
        if !self.boxedContract.exists() {
            self.boxedContract.create(size);
        } else {
            self.boxedContract.resize(size);
        }
    }

    #[avm_sdk::method(name = "loadBoxedContract")]
    pub fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls: u64 = offset / 2032;
        let txn = Transaction::from_group_index(tx::group_index() - expectedPreviousCalls - 1);
        logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == Bytes::from_slice(INIT_BOXED_CONTRACT_SELECTOR)
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        logged_assert!(self.boxedContract.exists(), "errCnst");
        self.boxedContract.replace(offset, data);
    }

    #[avm_sdk::method(name = "deleteBoxedContract")]
    pub fn delete_boxed_contract(&self) {
        logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.boxedContract.delete();
    }

    // INHERITED OPT-IN METHODS --------------------------------------------------------------

    #[avm_sdk::method(name = "optIn")]
    pub fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akitaDAOEscrow.value();
        let _ = self.akitaDAO.value();
        let count = split_opt_in_count(escrow.app.address(), AssetId(asset));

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

        if count > 0 && !escrow.name.is_empty() {
            let _ = self.opt_akita_escrow_in_and_send(AssetId(asset), 0);
        }
    }

    #[avm_sdk::method(name = "optInCost", readonly)]
    pub fn opt_in_cost(&self, asset: u64) -> u64 {
        let _ = self.akitaDAO.value();
        let escrow = self.akitaDAOEscrow.value();
        let count = split_opt_in_count(escrow.app.address(), AssetId(asset));
        global::asset_opt_in_min_balance() * (1 + count)
    }

    fn get_escrow(&self, name: String) -> u64 {
        let wallet = get_akita_dao_wallet(self.akitaDAO.value());
        let mut names = Array::<String>::new();
        names.push(name);
        let escrows: Array<(u64, Address, bool)> =
            AbiCall::new(wallet, ARC58_GET_ESCROWS_SELECTOR)
                .args((names,))
                .submit_ret::<Array<(u64, Address, bool)>>();
        let escrow = escrows.get(0);
        let id = escrow.0;
        logged_assert!(id != 0, "errNesc");
        id
    }

    fn opt_akita_escrow_in_and_send(&self, asset: AssetId, amount: u64) -> u64 {
        let wallet = get_akita_dao_wallet(self.akitaDAO.value());
        let revenueManager = get_plugin_app_list_revenue_manager(self.akitaDAO.value());

        let escrow = self.akitaDAOEscrow.value();
        let id = self.get_escrow(escrow.name);
        logged_assert!(id == escrow.app.0, "errWesc");

        let optInCount = split_opt_in_count(escrow.app.address(), asset);
        let mbrAmount = global::asset_opt_in_min_balance() * optInCount;

        let mut methodRestrictions = Array::<u64>::new();
        methodRestrictions.push(0);
        let emptyPairs = Array::<(u64, u64)>::new();

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(ARC58_REKEY_TO_PLUGIN_SELECTOR));
        itxn::field_application_args(revenueManager.arc4_encode());
        itxn::field_application_args(1u64.arc4_encode());
        itxn::field_application_args(escrow.name.arc4_encode());
        itxn::field_application_args(methodRestrictions.arc4_encode());
        itxn::field_application_args(emptyPairs.arc4_encode());
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(escrow.app.address());
        itxn::field_amount(mbrAmount);
        itxn::field_fee(0);

        let mut assetIds = Array::<u64>::new();
        assetIds.push(asset.0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(revenueManager));
        itxn::field_application_args(Bytes::from_slice(REVENUE_MANAGER_OPTIN_SELECTOR));
        itxn::field_application_args(wallet.0.arc4_encode());
        itxn::field_application_args(true.arc4_encode());
        itxn::field_application_args(assetIds.arc4_encode());
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(ARC58_VERIFY_AUTH_ADDRESS_SELECTOR));
        itxn::field_fee(0);

        if amount > 0 {
            itxn::next();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_xfer_asset(asset);
            itxn::field_asset_receiver(escrow.app.address());
            itxn::field_asset_amount(amount);
            itxn::field_fee(0);
        }

        itxn::submit();

        mbrAmount
    }

    #[avm_sdk::method(name = "updateAkitaDAOEscrow")]
    pub fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    // INHERITED UPGRADEABLE BASE METHODS ----------------------------------------------------

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        let updatePlugin = get_plugin_app_list_update(self.akitaDAO.value());
        logged_assert!(global::caller_application_id().0 == updatePlugin, "errIupg");
        self.version.set(newVersion);
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: u64) {
        logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}
}
