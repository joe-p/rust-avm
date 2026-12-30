//! Port of Akita's `RafflePlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/raffle/contract.algo.ts`).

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
    name = "RafflePlugin",
    state_totals(global_bytes = 1, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct RafflePlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
    #[state(key = "raffle_factory")]
    factory: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "RafflePlugin")]
impl RafflePlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, factory: u64) {
        self.version.set(version);
        self.factory.set(AppId(factory));
        self.akitaDAO
            .set(AppId(app_global_u64_ignoring_existence(
                AppId(factory),
                KEY_AKITA_DAO,
            )));
    }

    fn assertRaffle(&self, appId: AppId) {
        avm_sdk::logged_assert!(
            appId.creator() == self.factory.value().address(),
            "errCnrf"
        );
    }

    fn ticketAssetOf(&self, appId: AppId) -> u64 {
        app_global_u64_ignoring_existence(appId, KEY_RAFFLE_TICKET_ASSET)
    }

    fn ensureFactoryOptedIn(&self, sender: Address, asset: u64) {
        ensure_factory_opted_in(
            self.factory.value(),
            SEL_RAFFLE_FACTORY_OPT_IN_COST,
            SEL_RAFFLE_FACTORY_OPT_IN,
            sender,
            asset,
        );
    }

    fn gateID(&self, appId: AppId) -> u64 {
        app_global_u64_ignoring_existence(appId, KEY_RAFFLE_GATE_ID)
    }

    fn hasPrincipalAbi(&self, appId: AppId) -> bool {
        has_seller_referrer(appId.0)
    }

    fn newRaffleImpl(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeID: u64,
        prizeAmount: u64,
        ticketAssetID: u64,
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
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));
        let sender_prize_balance = intrinsics::asset_holding_balance(sender, AssetId(prizeID)).0;
        avm_sdk::logged_assert!(sender_prize_balance >= prizeAmount, "errNena");

        self.ensureFactoryOptedIn(sender, prizeID);
        self.ensureFactoryOptedIn(sender, ticketAssetID);

        let factory = self.factory.value();
        let cost: u64 = app_call_ret::<_, u64>(
            false,
            Address::zero(),
            factory,
            false,
            Address::zero(),
            SEL_RAFFLE_FACTORY_NEW_RAFFLE_COST,
            (false, prizeID, ticketAssetID, weightsListCount),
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
            SEL_RAFFLE_FACTORY_NEW_RAFFLE,
            (
                ticketAssetID,
                startTimestamp,
                endTimestamp,
                minTickets,
                maxTickets,
                minEntries,
                gateID,
                marketplace,
                name,
                proof,
                weightsListCount,
                wallet,
            ),
        );
        submit_inner();
        abi_return::<u64>()
    }

    fn newPrizeBoxRaffleImpl(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeBox: u64,
        ticketAssetID: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        minTickets: u64,
        maxTickets: u64,
        minEntries: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(AppId(wallet));

        avm_sdk::logged_assert!(
            get_prize_box_owner(self.akitaDAO.value(), AppId(prizeBox)) == sender,
            "errNpbo"
        );

        self.ensureFactoryOptedIn(sender, ticketAssetID);

        let factory = self.factory.value();
        let cost: u64 = app_call_ret::<_, u64>(
            false,
            Address::zero(),
            factory,
            false,
            Address::zero(),
            SEL_RAFFLE_FACTORY_NEW_RAFFLE_COST,
            (true, prizeBox, ticketAssetID, weightsListCount),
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
            SEL_RAFFLE_FACTORY_NEW_PRIZE_BOX_RAFFLE,
            (
                ticketAssetID,
                startTimestamp,
                endTimestamp,
                minTickets,
                maxTickets,
                minEntries,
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
    pub fn newRaffle(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeID: u64,
        prizeAmount: u64,
        ticketAssetID: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        minTickets: u64,
        maxTickets: u64,
        gateID: u64,
        marketplace: Address,
        name: String,
        proof: Array<FixedBytes<32>>,
        weightsListCount: u64,
    ) -> u64 {
        self.newRaffleImpl(
            wallet,
            rekeyBack,
            prizeID,
            prizeAmount,
            ticketAssetID,
            startTimestamp,
            endTimestamp,
            minTickets,
            maxTickets,
            0,
            gateID,
            marketplace,
            name,
            proof,
            weightsListCount,
        )
    }

    #[avm_sdk::method(name = "newRaffle")]
    pub fn newRaffleWithMinEntries(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeID: u64,
        prizeAmount: u64,
        ticketAssetID: u64,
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
    ) -> u64 {
        self.newRaffleImpl(
            wallet,
            rekeyBack,
            prizeID,
            prizeAmount,
            ticketAssetID,
            startTimestamp,
            endTimestamp,
            minTickets,
            maxTickets,
            minEntries,
            gateID,
            marketplace,
            name,
            proof,
            weightsListCount,
        )
    }

    #[avm_sdk::method]
    pub fn newPrizeBoxRaffle(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeBox: u64,
        ticketAssetID: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        minTickets: u64,
        maxTickets: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        self.newPrizeBoxRaffleImpl(
            wallet,
            rekeyBack,
            prizeBox,
            ticketAssetID,
            startTimestamp,
            endTimestamp,
            minTickets,
            maxTickets,
            0,
            gateID,
            marketplace,
            weightsListCount,
        )
    }

    #[avm_sdk::method(name = "newPrizeBoxRaffle")]
    pub fn newPrizeBoxRaffleWithMinEntries(
        &self,
        wallet: u64,
        rekeyBack: bool,
        prizeBox: u64,
        ticketAssetID: u64,
        startTimestamp: u64,
        endTimestamp: u64,
        minTickets: u64,
        maxTickets: u64,
        minEntries: u64,
        gateID: u64,
        marketplace: Address,
        weightsListCount: u64,
    ) -> u64 {
        self.newPrizeBoxRaffleImpl(
            wallet,
            rekeyBack,
            prizeBox,
            ticketAssetID,
            startTimestamp,
            endTimestamp,
            minTickets,
            maxTickets,
            minEntries,
            gateID,
            marketplace,
            weightsListCount,
        )
    }

    #[avm_sdk::method]
    pub fn enter(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        amount: u64,
        marketplace: Address,
        args: Array<Bytes>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));

        self.assertRaffle(AppId(appId));

        let mbrData: RaffleMBRData = app_call_ret::<_, RaffleMBRData>(
            false,
            Address::zero(),
            AppId(appId),
            false,
            Address::zero(),
            SEL_RAFFLE_MBR,
            (),
        );
        let mbr = mbrData.entries + mbrData.entriesByAddress;

        let ticketAsset = self.ticketAssetOf(AppId(appId));
        let gated = args.len() > 0;
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = AppId(appId).address();

        if ticketAsset == 0 {
            if gated {
                let principalAbi = self.hasPrincipalAbi(AppId(appId));
                let gate = akita_app_gate(self.akitaDAO.value());
                let subject = raffle_gate_subject(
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
                    self.gateID(AppId(appId)),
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
                        SEL_RAFFLE_GATED_ENTER_PRINCIPAL,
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
                        SEL_RAFFLE_GATED_ENTER_LEGACY,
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
                    SEL_RAFFLE_ENTER,
                    (marketplace,),
                );
                submit_inner();
            }
        } else if gated {
            let principalAbi = self.hasPrincipalAbi(AppId(appId));
            let gate = akita_app_gate(self.akitaDAO.value());
            let subject = raffle_gate_subject(
                self.akitaDAO.value(),
                AppId(wallet),
                sender,
                principalAbi,
            );
            emit_gate_call(
                true,
                true,
                sender,
                gate,
                gate_selector(principalAbi),
                subject,
                self.gateID(AppId(appId)),
                args.arc4_encode(),
            );
            emit_payment(false, sender, receiver, mbr);
            emit_asset_transfer(false, sender, receiver, ticketAsset, amount);
            if principalAbi {
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_RAFFLE_GATED_ENTER_ASA_PRINCIPAL,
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
                    SEL_RAFFLE_GATED_ENTER_ASA_LEGACY,
                    (marketplace,),
                );
            }
            submit_inner();
        } else {
            emit_payment(true, sender, receiver, mbr);
            emit_asset_transfer(false, sender, receiver, ticketAsset, amount);
            emit_app_call(
                false,
                true,
                sender,
                AppId(appId),
                true,
                rekeyTo,
                SEL_RAFFLE_ENTER_ASA,
                (marketplace,),
            );
            submit_inner();
        }
    }

    #[avm_sdk::method]
    pub fn add(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        amount: u64,
        args: Array<Bytes>,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));

        self.assertRaffle(AppId(appId));

        let ticketAsset = self.ticketAssetOf(AppId(appId));
        let gated = args.len() > 0;
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let receiver = AppId(appId).address();

        if ticketAsset == 0 {
            if gated {
                let principalAbi = self.hasPrincipalAbi(AppId(appId));
                let gate = akita_app_gate(self.akitaDAO.value());
                let subject = raffle_gate_subject(
                    self.akitaDAO.value(),
                    AppId(wallet),
                    sender,
                    principalAbi,
                );
                emit_payment(true, sender, receiver, amount);
                emit_gate_call(
                    false,
                    true,
                    sender,
                    gate,
                    gate_selector(principalAbi),
                    subject,
                    self.gateID(AppId(appId)),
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
                        SEL_RAFFLE_GATED_ADD_PRINCIPAL,
                        (wallet,),
                    );
                } else {
                    emit_app_call(
                        false,
                        true,
                        sender,
                        AppId(appId),
                        true,
                        rekeyTo,
                        SEL_RAFFLE_GATED_ADD_LEGACY,
                        (),
                    );
                }
                submit_inner();
            } else {
                emit_payment(true, sender, receiver, amount);
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_RAFFLE_ADD,
                    (),
                );
                submit_inner();
            }
        } else if gated {
            let principalAbi = self.hasPrincipalAbi(AppId(appId));
            let gate = akita_app_gate(self.akitaDAO.value());
            let subject = raffle_gate_subject(
                self.akitaDAO.value(),
                AppId(wallet),
                sender,
                principalAbi,
            );
            emit_gate_call(
                true,
                true,
                sender,
                gate,
                gate_selector(principalAbi),
                subject,
                self.gateID(AppId(appId)),
                args.arc4_encode(),
            );
            emit_asset_transfer(false, sender, receiver, ticketAsset, amount);
            if principalAbi {
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_RAFFLE_GATED_ADD_ASA_PRINCIPAL,
                    (wallet,),
                );
            } else {
                emit_app_call(
                    false,
                    true,
                    sender,
                    AppId(appId),
                    true,
                    rekeyTo,
                    SEL_RAFFLE_GATED_ADD_ASA_LEGACY,
                    (),
                );
            }
            submit_inner();
        } else {
            emit_asset_transfer(true, sender, receiver, ticketAsset, amount);
            emit_app_call(
                false,
                true,
                sender,
                AppId(appId),
                true,
                rekeyTo,
                SEL_RAFFLE_ADD_ASA,
                (),
            );
            submit_inner();
        }
    }

    #[avm_sdk::method]
    pub fn setMinEntries(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        minEntries: u64,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_RAFFLE_SET_MIN_ENTRIES,
            (minEntries,),
        );
    }

    #[avm_sdk::method]
    pub fn raffle(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_RAFFLE_RAFFLE,
            (),
        );
    }

    #[avm_sdk::method]
    pub fn findWinner(
        &self,
        wallet: u64,
        rekeyBack: bool,
        appId: u64,
        iterationAmount: u64,
    ) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_RAFFLE_FIND_WINNER,
            (iterationAmount,),
        );
    }

    #[avm_sdk::method]
    pub fn claimRafflePrize(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_RAFFLE_CLAIM_RAFFLE_PRIZE,
            (),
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
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        app_call_void(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_RAFFLE_REFUND_MBR,
            (iterationAmount,),
        );
    }

    #[avm_sdk::method]
    pub fn clearWeightsBoxes(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let _: u64 = app_call_ret::<_, u64>(
            true,
            sender,
            AppId(appId),
            true,
            rekeyTo,
            SEL_RAFFLE_CLEAR_WEIGHTS_BOXES,
            (),
        );
    }

    #[avm_sdk::method]
    pub fn deleteRaffleApplication(&self, wallet: u64, rekeyBack: bool, appId: u64) {
        let sender = get_controlled_spending_account(AppId(wallet));
        self.assertRaffle(AppId(appId));
        let rekeyTo = rekey_address(rekeyBack, AppId(wallet));
        let factory = self.factory.value();
        app_call_void(
            true,
            sender,
            factory,
            true,
            rekeyTo,
            SEL_RAFFLE_FACTORY_DELETE_RAFFLE,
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
    pub fn mbr(&self) -> RaffleMBRData {
        RaffleMBRData {
            entries: RAFFLE_MBR_ENTRIES,
            weights: RAFFLE_MBR_WEIGHTS,
            entriesByAddress: RAFFLE_MBR_ENTRIES_BY_ADDRESS,
        }
    }
}
