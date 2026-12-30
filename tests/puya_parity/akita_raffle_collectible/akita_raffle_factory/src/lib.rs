//! Port of Akita's `RaffleFactory`
//! (`tests/references/akita-sc/.../raffle/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self};
use avm_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, AssetId, Box, Bytes, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, assert, global, intrinsics, itxn, logged_assert, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

avm_sdk::compile_contract!(pub struct RaffleChild = "raffle");

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "RaffleFactory",
    avm_version = "11",
    state_totals(
        global_uints = 8,
        global_bytes = 56,
        local_uints = 0,
        local_bytes = 0
    )
)]
pub struct RaffleFactory {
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

#[avm_sdk::contract(name = "RaffleFactory")]
impl RaffleFactory {
    // ---- CHILD PROGRAM HELPERS ----

    fn child_approval_chunk(&self, index: u64) -> Bytes {
        boxed_program_chunk(Bytes::from_slice(b"bc"), index)
    }

    fn child_approval_size(&self) -> u64 {
        boxed_program_size(Bytes::from_slice(b"bc"))
    }

    fn child_extra_pages(&self, clear_size: u64) -> u64 {
        program_extra_pages(
            self.child_approval_size(),
            clear_size,
            LEGACY_CHILD_EXTRA_PROGRAM_PAGES,
        )
    }

    fn child_pages_mbr(&self, clear_size: u64) -> u64 {
        program_pages_mbr(self.child_extra_pages(clear_size))
    }

    fn refund_released(
        &self,
        receiver: Address,
        recorded: u64,
        balance_before: u64,
        min_before: u64,
        forwarded: u64,
    ) -> u64 {
        let refund = released_refund(recorded, balance_before, min_before, forwarded);
        if refund > 0 {
            itxn::pay(receiver, refund);
        }
        refund
    }

    fn call_raffle_optin(&self, app_id: AppId, asset: u64) {
        let child_addr = app_address_of(app_id.0);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(child_addr);
        itxn::field_amount(global::asset_opt_in_min_balance());
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app_id);
        itxn::field_application_args(Bytes::from_slice(RaffleChild::METHOD_OPTIN));
        itxn::field_application_args(asset.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    fn call_raffle_init(&self, app_id: AppId, weights_mbr: u64, weights_list_count: u64) {
        let child_addr = app_address_of(app_id.0);
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(child_addr);
        itxn::field_amount(weights_mbr);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(app_id);
        itxn::field_application_args(Bytes::from_slice(RaffleChild::METHOD_INIT));
        itxn::field_application_args(weights_list_count.arc4_encode());
        itxn::field_fee(0);
        itxn::submit();
    }

    // ---- PRIVATE METHODS ----

    fn child_costs(
        &self,
        isPrizeBox: bool,
        prizeID: u64,
        ticketAsset: u64,
        weightsListCount: u64,
    ) -> (u64, u64, u64) {
        let _ = weightsListCount;
        let mut optinMBR: u64 = 0;
        let isAlgoOrPrizeBox = prizeID == 0 || isPrizeBox;
        if !isAlgoOrPrizeBox {
            optinMBR = global::asset_opt_in_min_balance();
        }
        let isAlgoTicket = ticketAsset == 0;
        if !isAlgoTicket {
            optinMBR += global::asset_opt_in_min_balance();
        }

        let mut disbursementMBR: u64 = 0;
        if !isPrizeBox {
            disbursementMBR +=
                disbursement_cost(1) + rewards_opt_in_cost(self.akitaDAO.get(), prizeID);
            if isAlgoTicket {
                disbursementMBR += disbursement_cost(1);
            } else {
                disbursementMBR +=
                    disbursement_cost(5) + rewards_opt_in_cost(self.akitaDAO.get(), ticketAsset);
            }
        } else if isAlgoTicket {
            disbursementMBR = disbursement_cost(1);
        } else {
            disbursementMBR =
                disbursement_cost(4) + rewards_opt_in_cost(self.akitaDAO.get(), ticketAsset);
        }

        let childAppMBR: u64 =
            global::min_balance() + optinMBR + disbursementMBR;
        let weightsMBR: u64 = WEIGHTS_MBR;
        let fees = get_nft_fees(self.akitaDAO.get());

        let clear_len = RaffleChild::CLEAR_STATE_PROGRAM_LEN;
        let totalMBR: u64 = fees.raffleCreationFee
            + self.child_pages_mbr(clear_len)
            + (GLOBAL_STATE_KEY_UINT_COST * RaffleChild::GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * RaffleChild::GLOBAL_BYTES)
            + childAppMBR
            + weightsMBR;
        (disbursementMBR, weightsMBR, totalMBR)
    }

    fn create_child_app(
        &self,
        isPrizeBox: bool,
        payment: PaymentTxn,
        prizeID: u64,
        ticketAsset: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        creatorRoyalty: u64,
        minTickets: u64,
        maxTickets: u64,
        minEntries: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
        sellerReferrer: Address,
    ) -> AppId {
        logged_assert!(self.boxedContract.exists(), "errCnst");
        logged_assert!(
            endTimestamp > startTimestamp
                && endTimestamp > global::latest_timestamp(),
            "errIenr"
        );
        logged_assert!(
            maxTickets > 0 && maxTickets >= minTickets,
            "errItbd"
        );
        let isAlgoTicket = ticketAsset == 0;
        logged_assert!(
            isAlgoTicket
                || global::current_application_address()
                    .is_opted_in_asset(AssetId(ticketAsset)),
            "errNopt"
        );

        let costs = self.child_costs(isPrizeBox, prizeID, ticketAsset, weightsListCount);
        let disbursementMBR = costs.0;
        let weightsMBR = costs.1;
        let totalMBR = costs.2;
        let fees = get_nft_fees(self.akitaDAO.get());

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == totalMBR, "errIpay");

        let escrow_app = self.akitaDAOEscrow.get().app;
        itxn::pay(app_address_of(escrow_app), fees.raffleCreationFee);

        let clearProgram = Bytes::from_slice(RaffleChild::CLEAR_STATE_PROGRAM);
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_args(Bytes::from_slice(RaffleChild::METHOD_CREATE));
        itxn::field_application_args(prizeID.arc4_encode());
        itxn::field_application_args(isPrizeBox.arc4_encode());
        itxn::field_application_args(ticketAsset.arc4_encode());
        itxn::field_application_args(startTimestamp.arc4_encode());
        itxn::field_application_args(endTimestamp.arc4_encode());
        itxn::field_application_args(tx::sender().arc4_encode());
        itxn::field_application_args(
            FunderInfo {
                account: payment.sender(),
                amount: totalMBR,
            }
            .arc4_encode(),
        );
        itxn::field_application_args(creatorRoyalty.arc4_encode());
        itxn::field_application_args(minTickets.arc4_encode());
        itxn::field_application_args(maxTickets.arc4_encode());
        itxn::field_application_args(minEntries.arc4_encode());
        itxn::field_application_args(gateID.arc4_encode());
        itxn::field_application_args(marketplace.arc4_encode());
        itxn::field_application_args(self.akitaDAO.get().arc4_encode());
        itxn::field_application_args(self.akitaDAOEscrow.get().arc4_encode());
        itxn::field_application_args(sellerReferrer.arc4_encode());
        let mut chunk_i: u64 = 0;
        while chunk_i < 4 {
            itxn::field_approval_program_pages(self.child_approval_chunk(chunk_i));
            chunk_i += 1;
        }
        itxn::field_clear_state_program_pages(clearProgram);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_extra_program_pages(
            self.child_extra_pages(RaffleChild::CLEAR_STATE_PROGRAM_LEN),
        );
        if RaffleChild::GLOBAL_UINTS != 0 {
            itxn::field_global_num_uint(RaffleChild::GLOBAL_UINTS);
        }
        if RaffleChild::GLOBAL_BYTES != 0 {
            itxn::field_global_num_byte_slice(RaffleChild::GLOBAL_BYTES);
        }
        itxn::field_fee(0);
        itxn::submit();
        let appId = itxn::created_application_id();

        itxn::pay(
            app_address_of(appId.0),
            global::min_balance() + disbursementMBR,
        );

        if !isAlgoTicket {
            self.call_raffle_optin(appId, ticketAsset);
        }
        self.call_raffle_init(appId, weightsMBR, weightsListCount);
        appId
    }

    // ---- LIFE CYCLE METHODS ----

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

    // ---- RAFFLE FACTORY METHODS ----

    #[avm_sdk::method]
    pub fn newRaffle(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        ticketAsset: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        minTickets: u64,
        maxTickets: u64,
        minEntries: u64,
        gateID: u64,
        marketplace: Address,
        name: String,
        proof: Array<FixedBytes<32>>,
        weightsListCount: u64,
        wallet: u64,
    ) -> u64 {
        let dao = self.akitaDAO.get();
        let sellerReferrer = principal_of(dao, wallet).referrer;
        assert_safe_asset_transfer(assetXfer, tx::sender());
        logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        logged_assert!(assetXfer.asset_amount() > 0, "errIxfr");
        logged_assert!(
            assetXfer.xfer_asset().0 != ticketAsset,
            "errPita"
        );
        let prize_asset = assetXfer.xfer_asset();
        logged_assert!(
            prize_asset.clawback() == global::zero_address()
                && prize_asset.freeze() == global::zero_address(),
            "errPszb"
        );
        let creatorRoyalty = royalties(dao, prize_asset, name, proof);
        let raffleApp = self.create_child_app(
            false,
            payment,
            prize_asset.0,
            ticketAsset,
            startTimestamp,
            endTimestamp,
            creatorRoyalty,
            minTickets,
            maxTickets,
            minEntries,
            gateID,
            marketplace,
            weightsListCount,
            sellerReferrer,
        );
        self.call_raffle_optin(raffleApp, prize_asset.0);
        itxn::asset_transfer(
            prize_asset,
            app_address_of(raffleApp.0),
            assetXfer.asset_amount(),
        );
        raffleApp.0
    }

    #[avm_sdk::method]
    pub fn newPrizeBoxRaffle(
        &self,
        prizeBoxTransferTxn: AppCallTxn,
        payment: PaymentTxn,
        ticketAsset: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        minTickets: u64,
        maxTickets: u64,
        minEntries: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
        wallet: u64,
    ) -> u64 {
        let dao = self.akitaDAO.get();
        let sellerReferrer = principal_of(dao, wallet).referrer;
        logged_assert!(
            prizeBoxTransferTxn.app_args(0) == Bytes::from_slice(selector!("transfer(address)void"))
                && prizeBoxTransferTxn.on_completion() == OnCompletion::NoOp as u64,
            "errBmpt"
        );
        let prizeBoxId = prizeBoxTransferTxn.app_id().0;
        logged_assert!(
            get_prize_box_owner(dao, prizeBoxId)
                == global::current_application_address(),
            "errNpbo"
        );
        let raffleApp = self.create_child_app(
            true,
            payment,
            prizeBoxId,
            ticketAsset,
            startTimestamp,
            endTimestamp,
            0,
            minTickets,
            maxTickets,
            minEntries,
            gateID,
            marketplace,
            weightsListCount,
            sellerReferrer,
        );
        arc4::abi_call_1(
            AppId(prizeBoxId),
            selector!("transfer(address)void"),
            app_address_of(raffleApp.0),
        );
        raffleApp.0
    }

    #[avm_sdk::method]
    pub fn deleteRaffle(&self, appId: u64) {
        logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNraf"
        );
        let current = global::current_application_address();
        let balanceBefore: u64 = current.balance();
        let minBefore: u64 = current.min_balance();
        let funder = get_funder(appId);
        arc4::abi_call_0(AppId(appId), RaffleChild::METHOD_DELETEAPPLICATION);
        let _ = self.refund_released(
            funder.account,
            funder.amount,
            balanceBefore,
            minBefore,
            0,
        );
    }

    // ---- READ ONLY METHODS ----

    #[avm_sdk::method(name = "newRaffleCost", readonly = true)]
    pub fn newRaffleCost(
        &self,
        isPrizeBox: bool,
        prizeID: u64,
        ticketAsset: u64,
        weightsListCount: u64,
    ) -> u64 {
        self.child_costs(isPrizeBox, prizeID, ticketAsset, weightsListCount)
            .2
    }

    #[avm_sdk::method]
    pub fn initBoxedContract(&self, version: String, size: u64) {
        let dao = self.akitaDAO.get();
        let (daoWalletId, _) = intrinsics::app_global_get_ex_u64(
            dao,
            Bytes::from_slice(b"wallet"),
        );
        let allowed = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == app_address_of(daoWalletId)
        };
        logged_assert!(allowed, "errNdao");
        self.childContractVersion.set(version);
        if !self.boxedContract.exists() {
            let _ = self.boxedContract.create(size);
        } else {
            self.boxedContract.resize(size);
        }
    }

    #[avm_sdk::method]
    pub fn loadBoxedContract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls: u64 = offset / 2032;
        let txn = Transaction::from_group_index(
            tx::group_index() - expectedPreviousCalls - 1,
        );
        logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.app_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0)
                    == Bytes::from_slice(selector!("initBoxedContract(string,uint64)void"))
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        logged_assert!(self.boxedContract.exists(), "errCnst");
        self.boxedContract.replace(offset, data);
    }

    #[avm_sdk::method]
    pub fn deleteBoxedContract(&self) {
        let dao = self.akitaDAO.get();
        let wallet = get_akita_dao_wallet_id(dao);
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        let _ = self.boxedContract.delete();
    }

    #[avm_sdk::method(name = "optIn")]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        let dao = self.akitaDAO.get();
        let escrow = self.akitaDAOEscrow.get();
        let count = split_opt_in_count(app_address_of(escrow.app), asset);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );
        itxn::asset_transfer(
            AssetId(asset),
            global::current_application_address(),
            0,
        );
        if count > 0 && !escrow.name.is_empty() {
            let _ = opt_akita_escrow_in_and_send(dao, escrow, asset, 0);
        }
    }

    #[avm_sdk::method(name = "optInCost", readonly = true)]
    pub fn optInCost(&self, asset: u64) -> u64 {
        let dao = self.akitaDAO.get();
        let escrow = self.akitaDAOEscrow.get();
        let count = split_opt_in_count(app_address_of(escrow.app), asset);
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        let dao = self.akitaDAO.get();
        let wallet = get_akita_dao_wallet_id(dao);
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.get();
        let wallet = get_akita_dao_wallet_id(dao);
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        let updatePlugin = get_plugin_app_list(dao).update;
        logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        let wallet = get_akita_dao_wallet_id(self.akitaDAO.get());
        logged_assert!(
            tx::sender() == app_address_of(wallet),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}

    #[avm_sdk::method(readonly = true)]
    pub fn mbr(&self) -> RaffleMBRData {
        RaffleMBRData {
            entries: ENTRIES_MBR,
            weights: WEIGHTS_MBR,
            entriesByAddress: ENTRIES_BY_ADDRESS_MBR,
        }
    }
}
