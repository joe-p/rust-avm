//! Port of Akita `HyperSwapPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/hyper-swap/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiCallArgs, AbiPayment};
use puya_sdk::{
    Address, AppId, AssetId, FixedBytes, GlobalState, String, DynamicArray, global, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

type Proof = DynamicArray<FixedBytes<32>>;

#[puya_sdk::contract(
    name = "HyperSwapPlugin",
)]
pub struct HyperSwapPlugin {
    version: GlobalState<String>,
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<AppId>,
}

#[puya_sdk::contract(name = "HyperSwapPlugin")]
impl HyperSwapPlugin {
    fn call_hyper_swap_with_rekey<A: AbiCallArgs>(
        &self,
        app_id: AppId,
        selector: puya_sdk::Bytes,
        sender: Address,
        rekey: Address,
        args: A,
    ) {
        AbiCall::new(app_id, selector)
            .args(args)
            .sender(sender)
            .rekey_to(rekey)
            .submit();
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId) {
        self.version.set(version);
        self.akita_dao.set(akitaDAO);
    }

    #[puya_sdk::method]
    pub fn offer(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        root: FixedBytes<32>,
        leaves: u64,
        participantsRoot: FixedBytes<32>,
        participantLeaves: u64,
        expiration: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let _ = (leaves, participantLeaves, expiration);
        let costs = hyper_swap_mbr();
        let meta_merkle_cost = costs.mm.root + costs.mm.data;
        let offer_mbr = costs.offers + costs.participants + (meta_merkle_cost * 2);
        let app_id = AppId(get_akita_app_list(self.akita_dao.get()).hyperSwap);
        AbiPayment::new(app_id.address(), offer_mbr)
            .sender(sender)
            .begin_group()
            .call(
                AbiCall::new(app_id, SEL_HYPER_SWAP_OFFER())
                    .args((
                        root,
                        RawAbiArg(puya_sdk::tx::application_args(4)),
                        participantsRoot,
                        RawAbiArg(puya_sdk::tx::application_args(6)),
                        RawAbiArg(puya_sdk::tx::application_args(7)),
                    ))
                    .sender(sender)
                    .rekey_to(rekey_address(rekeyBack, wallet)),
            )
            .submit();
    }

    #[puya_sdk::method]
    pub fn accept(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        proof: Proof,
        terms: FixedBytes<32>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let _ = id;
        let app_id = AppId(get_akita_app_list(self.akita_dao.get()).hyperSwap);
        let participants_mbr = hyper_swap_mbr().participants;
        AbiPayment::new(app_id.address(), participants_mbr)
            .sender(sender)
            .begin_group()
            .call(
                AbiCall::new(app_id, SEL_HYPER_SWAP_ACCEPT())
                    .args((
                        RawAbiArg(puya_sdk::tx::application_args(3)),
                        proof,
                        terms,
                    ))
                    .sender(sender)
                    .rekey_to(rekey_address(rekeyBack, wallet)),
            )
            .submit();
    }

    #[puya_sdk::method]
    pub fn escrow(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
        proof: Proof,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let _ = id;
        let hyper_swap_app = AppId(get_akita_app_list(self.akita_dao.get()).hyperSwap);
        let hyper_swap_addr = hyper_swap_app.address();
        let rekey = rekey_address(rekeyBack, wallet);
        if asset == 0 {
            let pay_amount = amount + hyper_swap_mbr().hashes;
            AbiPayment::new(hyper_swap_addr, pay_amount)
                .sender(sender)
                .begin_group()
                .call(
                    AbiCall::new(hyper_swap_app, SEL_HYPER_SWAP_ESCROW())
                        .args((
                            RawAbiArg(puya_sdk::tx::application_args(3)),
                            receiver,
                            RawAbiArg(puya_sdk::tx::application_args(6)),
                            proof,
                        ))
                        .sender(sender)
                        .rekey_to(rekey),
                )
                .submit();
        } else {
            let mut mbr_amount = hyper_swap_mbr().hashes;
            if !receiver.is_opted_in_asset(AssetId(asset)) {
                mbr_amount += global::asset_opt_in_min_balance();
            }
            if !hyper_swap_addr.is_opted_in_asset(AssetId(asset)) {
                AbiPayment::new(hyper_swap_addr, global::asset_opt_in_min_balance())
                    .sender(sender)
                    .begin_group()
                    .call(
                        AbiCall::new(hyper_swap_app, SEL_HYPER_SWAP_OPT_IN())
                            .args((RawAbiArg(puya_sdk::tx::application_args(5)),))
                            .sender(sender),
                    )
                    .submit();
            }
            AbiPayment::new(hyper_swap_addr, mbr_amount)
                .sender(sender)
                .begin_group()
                .next(AbiAssetTransfer::new(AssetId(asset), hyper_swap_addr, amount).sender(sender))
                .call(
                    AbiCall::new(hyper_swap_app, SEL_HYPER_SWAP_ESCROW_ASA())
                        .args((
                            RawAbiArg(puya_sdk::tx::application_args(3)),
                            receiver,
                            RawAbiArg(puya_sdk::tx::application_args(5)),
                            RawAbiArg(puya_sdk::tx::application_args(6)),
                            proof,
                        ))
                        .sender(sender)
                        .rekey_to(rekey),
                )
                .submit();
        }
    }

    #[puya_sdk::method]
    pub fn disburse(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        receiverWallet: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let app_id = AppId(get_akita_app_list(self.akita_dao.get()).hyperSwap);
        self.call_hyper_swap_with_rekey(
            app_id,
            SEL_HYPER_SWAP_DISBURSE(),
            sender,
            rekey_address(rekeyBack, wallet),
            (
                RawAbiArg(puya_sdk::tx::application_args(3)),
                RawAbiArg(puya_sdk::tx::application_args(4)),
                receiver,
                RawAbiArg(puya_sdk::tx::application_args(6)),
                RawAbiArg(puya_sdk::tx::application_args(7)),
            ),
        );
        let _ = (id, receiverWallet, asset, amount);
    }

    #[puya_sdk::method]
    pub fn cancel(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        proof: Proof,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let app_id = AppId(get_akita_app_list(self.akita_dao.get()).hyperSwap);
        self.call_hyper_swap_with_rekey(
            app_id,
            SEL_HYPER_SWAP_CANCEL(),
            sender,
            rekey_address(rekeyBack, wallet),
            (RawAbiArg(puya_sdk::tx::application_args(3)), proof),
        );
        let _ = id;
    }

    #[puya_sdk::method]
    pub fn withdraw(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
        proof: Proof,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let app_id = AppId(get_akita_app_list(self.akita_dao.get()).hyperSwap);
        self.call_hyper_swap_with_rekey(
            app_id,
            SEL_HYPER_SWAP_WITHDRAW(),
            sender,
            rekey_address(rekeyBack, wallet),
            (
                RawAbiArg(puya_sdk::tx::application_args(3)),
                receiver,
                RawAbiArg(puya_sdk::tx::application_args(5)),
                RawAbiArg(puya_sdk::tx::application_args(6)),
                proof,
            ),
        );
        let _ = (id, asset, amount);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: AppId) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akita_dao.get()).address(),
            "errNdao"
        );
        self.akita_dao.set(akitaDAO);
    }

    #[puya_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}

    #[puya_sdk::method(readonly)]
    pub fn mbr(&self) -> HyperSwapMBRData {
        hyper_swap_mbr()
    }
}
