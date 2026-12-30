//! Port of Akita's `AuctionPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/auction/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::Arc4Codec;
use avm_sdk::{
    Address, AppId, Array, AssetId, Bytes, FixedBytes, GlobalState, String, intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AuctionPlugin",
    state_totals(global_bytes = 1, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct AuctionPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
    #[state(key = "auction_factory")]
    factory: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "AuctionPlugin")]
impl AuctionPlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, factory: u64, akitaDAO: u64) {
        self.version.set(version);
        self.factory.set(AppId(factory));
        self.akitaDAO.set(AppId(akitaDAO));
    }

    fn assertAuction(&self, appId: AppId) {
        avm_sdk::logged_assert!(
            appId.creator() == self.factory.value().address(),
            "errCnaf"
        );
    }

    fn ensureFactoryOptedIn(&self, sender: Address, asset: u64) {
        ensure_factory_opted_in(
            self.factory.value(),
            SEL_AUCTION_FACTORY_OPT_IN_COST,
            SEL_AUCTION_FACTORY_OPT_IN,
            sender,
            asset,
        );
    }

    #[avm_sdk::method]
    pub fn new(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeID: u64,
        prizeAmount: u64,
        name: String,
        proof: Array<FixedBytes<32>>,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endtimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));

        avm_sdk::logged_assert!(prizeID != 0, "errPcba");
        let sender_prize_balance = intrinsics::asset_holding_balance(sender, AssetId(prizeID)).0;
        avm_sdk::logged_assert!(sender_prize_balance >= prizeAmount, "errNena");

        self.ensureFactoryOptedIn(sender, prizeID);
        self.ensureFactoryOptedIn(sender, bidAssetID);

        let factory = self.factory.value();
        let cost: u64 = app_call_ret::<_, u64>(
            false,
            Address::zero(),
            factory,
            false,
            Address::zero(),
            SEL_AUCTION_FACTORY_NEW_AUCTION_COST,
            (false, bidAssetID, prizeID, weightsListCount),
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = factory.address();
        emit_payment(true, sender, receiver, cost);
        emit_asset_transfer(false, sender, receiver, prizeID, prizeAmount);
        emit_app_call(
            false,
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_AUCTION_FACTORY_NEW_AUCTION,
            (
                name,
                proof,
                bidAssetID,
                bidFee,
                startingBid,
                bidMinimumIncrease,
                startTimestamp,
                endtimestamp,
                gateID,
                marketplace,
                weightsListCount,
                wallet,
            ),
        );
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn listPrizeBox(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeBox: u64,
        bidAssetID: u64,
        bidFee: u64,
        startingBid: u64,
        bidMinimumIncrease: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));

        avm_sdk::logged_assert!(
            get_prize_box_owner(self.akitaDAO.value(), AppId(prizeBox)) == sender,
            "errNpbo"
        );

        self.ensureFactoryOptedIn(sender, bidAssetID);

        let factory = self.factory.value();
        let cost: u64 = app_call_ret::<_, u64>(
            false,
            Address::zero(),
            factory,
            false,
            Address::zero(),
            SEL_AUCTION_FACTORY_NEW_AUCTION_COST,
            (true, bidAssetID, 0u64, weightsListCount),
        );

        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = factory.address();
        emit_prize_box_transfer(true, sender, prizeBox, receiver);
        emit_payment(false, sender, receiver, cost);
        emit_app_call(
            false,
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_AUCTION_FACTORY_NEW_PRIZE_BOX_AUCTION,
            (
                bidAssetID,
                bidFee,
                startingBid,
                bidMinimumIncrease,
                startTimestamp,
                endTimestamp,
                gateID,
                marketplace,
                weightsListCount,
                wallet,
            ),
        );
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn clearWeightsBoxes(
        &self,
        wallet: u64,
        rekeyBack: bool,
        auctionAppID: u64,
        iterationAmount: u64,
    ) {
        self.assertAuction(AppId(auctionAppID));
        let sender = get_controlled_spending_account(AppId(wallet));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let _: u64 = app_call_ret::<_, u64>(
            true,
            sender,
            AppId(auctionAppID),
            true,
            rekeyTo,
            SEL_AUCTION_CLEAR_WEIGHTS_BOXES,
            (iterationAmount,),
        );
    }

    #[avm_sdk::method]
    pub fn deleteAuctionApp(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let factory = self.factory.value();
        app_call_void(
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_AUCTION_FACTORY_DELETE_AUCTION_APP,
            (appId,),
        );
    }

    #[avm_sdk::method]
    pub fn bid(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        amount: u64,
        args: Array<Bytes>,
        marketplace: Address,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));

        let mbrData: AuctionMBRData = app_call_ret::<_, AuctionMBRData>(
            false,
            Address::zero(),
            AppId(appId),
            false,
            Address::zero(),
            SEL_AUCTION_MBR,
            (),
        );
        let bidFee = app_global_u64_ignoring_existence(AppId(appId), KEY_AUCTION_BID_FEE);
        let hasBid: bool = app_call_ret::<_, bool>(
            false,
            Address::zero(),
            AppId(appId),
            false,
            Address::zero(),
            SEL_AUCTION_HAS_BID,
            (sender,),
        );

        let mut mbr = mbrData.bids;
        if !hasBid {
            mbr += mbrData.bidsByAddress;
            if bidFee > 0 {
                mbr += mbrData.locations;
            }
        }

        let bidAsset = app_global_u64_ignoring_existence(AppId(appId), KEY_AUCTION_BID_ASSET);
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = AppId(appId).address();

        if bidAsset == 0 {
            if args.len() > 0 {
                let principalAbi = has_seller_referrer(appId);
                let gate = akita_app_gate(self.akitaDAO.value());
                let gateID =
                    app_global_u64_ignoring_existence(AppId(appId), KEY_AUCTION_GATE_ID);
                let subject = auction_gate_subject(
                    self.akitaDAO.value(),
                    AppId(wallet),
                    sender,
                    principalAbi,
                );
                emit_payment(true, sender, receiver, amount + mbr);
                emit_gate_call(
                    false,
                    true,
                    sender,
                    gate,
                    gate_selector(principalAbi),
                    subject,
                    gateID,
                    args.arc4_encode(),
                );
                if principalAbi {
                    emit_app_call(
                        false,
                        true,
                        sender,
                        AppId(appId),
                        true,
                        rekeyTo,
                        SEL_AUCTION_GATED_BID_PRINCIPAL,
                        (marketplace, wallet),
                    );
                } else {
                    emit_app_call(
                        false,
                        true,
                        sender,
                        AppId(appId),
                        true,
                        rekeyTo,
                        SEL_AUCTION_GATED_BID_LEGACY,
                        (marketplace,),
                    );
                }
                submit_inner();
            } else {
                emit_payment(true, sender, receiver, amount + mbr);
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_AUCTION_BID,
                    (marketplace,),
                );
                submit_inner();
            }
        } else if args.len() > 0 {
            let principalAbi = has_seller_referrer(appId);
            let gate = akita_app_gate(self.akitaDAO.value());
            let gateID = app_global_u64_ignoring_existence(AppId(appId), KEY_AUCTION_GATE_ID);
            let subject = auction_gate_subject(
                self.akitaDAO.value(),
                AppId(wallet),
                sender,
                principalAbi,
            );
            emit_payment(true, sender, receiver, mbr);
            emit_asset_transfer(false, sender, receiver, bidAsset, amount);
            emit_gate_call(
                false,
                true,
                sender,
                gate,
                gate_selector(principalAbi),
                subject,
                gateID,
                args.arc4_encode(),
            );
            if principalAbi {
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_AUCTION_GATED_BID_ASA_PRINCIPAL,
                    (marketplace, wallet),
                );
            } else {
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_AUCTION_GATED_BID_ASA_LEGACY,
                    (marketplace,),
                );
            }
            submit_inner();
        } else {
            emit_payment(true, sender, receiver, mbr);
            emit_asset_transfer(false, sender, receiver, bidAsset, amount);
            emit_app_call(
                false,
                true,
                sender,
                AppId(appId),
                true,
                rekeyTo,
                SEL_AUCTION_BID_ASA,
                (marketplace,),
            );
            submit_inner();
        }
    }

    #[avm_sdk::method]
    pub fn refundBid(&self, wallet: u64, rekeyBack: bool, appId: u64, id: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_AUCTION_REFUND_BID,
            (id,),
        );
    }

    #[avm_sdk::method]
    pub fn refundMBR(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        iterationAmount: u64,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_AUCTION_REFUND_MBR,
            (iterationAmount,),
        );
    }

    #[avm_sdk::method]
    pub fn claimPrize(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_AUCTION_CLAIM_PRIZE,
            (),
        );
    }

    #[avm_sdk::method]
    pub fn claimRafflePrize(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_AUCTION_CLAIM_RAFFLE_PRIZE,
            (),
        );
    }

    #[avm_sdk::method]
    pub fn raffle(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        self.assertAuction(AppId(appId));
        let sender = get_controlled_spending_account(AppId(wallet));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_AUCTION_RAFFLE,
            (),
        );
    }

    #[avm_sdk::method]
    pub fn findWinner(
        &self,
        wallet: u64,
        rekeyBack: bool,
        auctionAppID: u64,
        iterationAmount: u64,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(auctionAppID));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(auctionAppID),
            true,
            rekeyTo,
            SEL_AUCTION_FIND_WINNER,
            (iterationAmount,),
        );
    }

    #[avm_sdk::method(name = "deleteApplication", allow_actions = ["NoOp"])]
    pub fn legacyDeleteApplication(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        self.deleteAuctionApp(wallet, rekeyBack, appId);
    }

    #[avm_sdk::method]
    pub fn cancel(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertAuction(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let factory = self.factory.value();
        app_call_void(
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_AUCTION_FACTORY_CANCEL_AUCTION,
            (appId,),
        );
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.value()).address(),
            "errNdao"
        );
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self) -> AuctionMBRData {
        AuctionMBRData {
            bids: AUCTION_MBR_BIDS,
            weights: AUCTION_MBR_WEIGHTS,
            bidsByAddress: AUCTION_MBR_BIDS_BY_ADDRESS,
            locations: AUCTION_MBR_LOCATIONS,
        }
    }
}
