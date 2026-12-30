//! Port of Akita `HyperSwapPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/hyper-swap/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::{
    Address, AppId, AssetId, FixedBytes, GlobalState, String, DynamicArray, global, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

type Proof = DynamicArray<FixedBytes<32>>;

#[avm_sdk::contract(
    name = "HyperSwapPlugin",
    state_totals(global_bytes = 1, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct HyperSwapPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "HyperSwapPlugin")]
impl HyperSwapPlugin {
    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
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
        let costs = hyper_swap_mbr();
        let meta_merkle_cost = costs.mm.root + costs.mm.data;
        let offer_mbr = costs.offers + costs.participants + (meta_merkle_cost * 2);
        let app_id = AppId(get_akita_app_list(self.akitaDAO.get()).hyperSwap);
        emit_payment(
            true,
            true,
            sender,
            app_id.address(),
            offer_mbr,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            app_id,
            SEL_HYPER_SWAP_OFFER,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(root);
        push_arg(leaves);
        push_arg(participantsRoot);
        push_arg(participantLeaves);
        push_arg(expiration);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn accept(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        proof: Proof,
        terms: FixedBytes<32>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let app_id = AppId(get_akita_app_list(self.akitaDAO.get()).hyperSwap);
        let participants_mbr = hyper_swap_mbr().participants;
        emit_payment(
            true,
            true,
            sender,
            app_id.address(),
            participants_mbr,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            app_id,
            SEL_HYPER_SWAP_ACCEPT,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(id);
        push_arg(proof);
        push_arg(terms);
        submit_inner();
    }

    #[avm_sdk::method]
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
        let hyper_swap_app = AppId(get_akita_app_list(self.akitaDAO.get()).hyperSwap);
        let hyper_swap_addr = hyper_swap_app.address();
        let rekey = rekey_address(rekeyBack, wallet);
        if asset == 0 {
            let pay_amount = amount + hyper_swap_mbr().hashes;
            emit_payment(
                true,
                true,
                sender,
                hyper_swap_addr,
                pay_amount,
                false,
                Address::zero(),
            );
            emit_app_call(
                false,
                hyper_swap_app,
                SEL_HYPER_SWAP_ESCROW,
                true,
                sender,
                true,
                rekey,
                0,
            );
            push_arg(id);
            push_arg(receiver);
            push_arg(amount);
            push_arg(proof);
            submit_inner();
        } else {
            let mut mbr_amount = hyper_swap_mbr().hashes;
            if !receiver.is_opted_in_asset(AssetId(asset)) {
                mbr_amount += global::asset_opt_in_min_balance();
            }
            if !hyper_swap_addr.is_opted_in_asset(AssetId(asset)) {
                emit_payment(
                    true,
                    true,
                    sender,
                    hyper_swap_addr,
                    global::asset_opt_in_min_balance(),
                    false,
                    Address::zero(),
                );
                emit_app_call(
                    false,
                    hyper_swap_app,
                    SEL_HYPER_SWAP_OPT_IN,
                    true,
                    sender,
                    false,
                    Address::zero(),
                    0,
                );
                push_arg(asset);
                submit_inner();
            }
            emit_payment(
                true,
                true,
                sender,
                hyper_swap_addr,
                mbr_amount,
                false,
                Address::zero(),
            );
            emit_asset_transfer(
                false,
                true,
                sender,
                AssetId(asset),
                hyper_swap_addr,
                amount,
                false,
                Address::zero(),
            );
            emit_app_call(
                false,
                hyper_swap_app,
                SEL_HYPER_SWAP_ESCROW_ASA,
                true,
                sender,
                true,
                rekey,
                0,
            );
            push_arg(id);
            push_arg(receiver);
            push_arg(asset);
            push_arg(amount);
            push_arg(proof);
            submit_inner();
        }
    }

    #[avm_sdk::method]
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
        let app_id = AppId(get_akita_app_list(self.akitaDAO.get()).hyperSwap);
        emit_app_call(
            true,
            app_id,
            SEL_HYPER_SWAP_DISBURSE,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(id);
        push_arg(receiverWallet);
        push_arg(receiver);
        push_arg(asset);
        push_arg(amount);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn cancel(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        id: u64,
        proof: Proof,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let app_id = AppId(get_akita_app_list(self.akitaDAO.get()).hyperSwap);
        emit_app_call(
            true,
            app_id,
            SEL_HYPER_SWAP_CANCEL,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(id);
        push_arg(proof);
        submit_inner();
    }

    #[avm_sdk::method]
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
        let app_id = AppId(get_akita_app_list(self.akitaDAO.get()).hyperSwap);
        emit_app_call(
            true,
            app_id,
            SEL_HYPER_SWAP_WITHDRAW,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(id);
        push_arg(receiver);
        push_arg(asset);
        push_arg(amount);
        push_arg(proof);
        submit_inner();
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: AppId) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.get()).address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self) -> HyperSwapMBRData {
        hyper_swap_mbr()
    }
}
