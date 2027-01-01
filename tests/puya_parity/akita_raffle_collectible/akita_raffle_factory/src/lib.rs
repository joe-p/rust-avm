//! Port of Akita's `RaffleFactory`
//! (`tests/references/akita-sc/.../raffle/factory.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn};
use puya_sdk::{
    Address,
    AppId,
    Arc4Codec,
    Array,
    AssetId,
    Bytes,
    FixedBytes,
    OnCompletion,
    String,
    TxnType,
    global,
    itxn,
    logged_assert,
    selector,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

puya_sdk::compile_contract!(pub struct RaffleChild = "raffle");

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "RaffleFactory",
    avm_version = "11",
    state_totals(global_uints = 8, global_bytes = 56)
)]
pub struct RaffleFactory {}

impl AkitaBaseState for RaffleFactory {}
impl FeeGeneratorState for RaffleFactory {}
impl FactoryState for RaffleFactory {}

#[puya_sdk::contract(
    name = "RaffleFactory",
)]
impl RaffleFactory {
    // ---- CHILD PROGRAM HELPERS ----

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
                disbursement_cost(1) + rewards_opt_in_cost(self.akita_dao().get(), prizeID);
            if isAlgoTicket {
                disbursementMBR += disbursement_cost(1);
            } else {
                disbursementMBR +=
                    disbursement_cost(5) + rewards_opt_in_cost(self.akita_dao().get(), ticketAsset);
            }
        } else if isAlgoTicket {
            disbursementMBR = disbursement_cost(1);
        } else {
            disbursementMBR =
                disbursement_cost(4) + rewards_opt_in_cost(self.akita_dao().get(), ticketAsset);
        }

        let childAppMBR: u64 =
            global::min_balance() + optinMBR + disbursementMBR;
        let weightsMBR: u64 = WEIGHTS_MBR;
        let raffle_creation_fee = get_nft_fees_field::<88>(self.akita_dao().get());

        let clear_len = RaffleChild::CLEAR_STATE_PROGRAM_LEN;
        let totalMBR: u64 = raffle_creation_fee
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
        logged_assert!(self.boxed_contract().exists(), "errCnst");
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
        let raffle_creation_fee = get_nft_fees_field::<88>(self.akita_dao().get());

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == totalMBR, "errIpay");

        let escrow_app = self.akita_dao_escrow().get().app;
        AbiPayment::new(app_address_of(escrow_app), raffle_creation_fee).submit();

        let clearProgram = Bytes::from_slice(RaffleChild::CLEAR_STATE_PROGRAM);
        let tail = (self.akita_dao_escrow().get(), sellerReferrer);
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
        itxn::field_application_args(self.akita_dao().get().arc4_encode());
        itxn::field_application_args(tail.arc4_encode());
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

        AbiPayment::new(app_address_of(appId.0), global::min_balance() + disbursementMBR).submit();

        if !isAlgoTicket {
            self.call_raffle_optin(appId, ticketAsset);
        }
        self.call_raffle_init(appId, weightsMBR, weightsListCount);
        appId
    }

    // ---- LIFE CYCLE METHODS ----

    #[puya_sdk::method(create = "require")]
    pub fn create(
        &self,
        version: String,
        childVersion: String,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
    ) {
        self.version().set(version);
        self.child_contract_version().set(childVersion);
        self.akita_dao().set(akitaDAO);
        self.akita_dao_escrow().set(akitaDAOEscrow);
    }

    // ---- RAFFLE FACTORY METHODS ----

    #[puya_sdk::method]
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
        let dao = self.akita_dao().get();
        let sellerReferrer = principal_referrer_of(dao, wallet);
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
        AbiAssetTransfer::new(prize_asset, app_address_of(raffleApp.0), assetXfer.asset_amount()).submit();
        raffleApp.0
    }

    #[puya_sdk::method]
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
        let dao = self.akita_dao().get();
        let sellerReferrer = principal_referrer_of(dao, wallet);
        logged_assert!(
            prizeBoxTransferTxn.app_args(0) == puya_sdk::arc4::method_selector(<AkitaRaffleFactoryAbiMarker as AkitaRaffleFactoryAbi>::transfer)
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
        __puya_client_AkitaRaffleFactoryAbi::transfer(AppId(prizeBoxId), app_address_of(raffleApp.0)).submit();
        raffleApp.0
    }

    #[puya_sdk::method]
    pub fn deleteRaffle(&self, appId: u64) {
        logged_assert!(
            AppId(appId).creator() == global::current_application_address(),
            "errNraf"
        );
        let current = global::current_application_address();
        let balanceBefore: u64 = current.balance();
        let minBefore: u64 = current.min_balance();
        let funder = get_funder(appId);
        AbiCall::new(AppId(appId), RaffleChild::METHOD_DELETEAPPLICATION).on_delete().submit();
        let _ = self.refund_released(
            funder.account,
            funder.amount,
            balanceBefore,
            minBefore,
            0,
        );
    }

    // ---- READ ONLY METHODS ----

    #[puya_sdk::method(name = "newRaffleCost", readonly = true)]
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


}

impl FactoryBase for RaffleFactory {}
impl FeeGeneratorBase for RaffleFactory {}
impl AkitaBase for RaffleFactory {}
impl RaffleFactoryBase for RaffleFactory {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaRaffleFactoryAbi {
    #[puya_sdk::method(name = "transfer")]
    fn transfer(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaRaffleFactoryAbiMarker;
impl AkitaRaffleFactoryAbi for AkitaRaffleFactoryAbiMarker {}

