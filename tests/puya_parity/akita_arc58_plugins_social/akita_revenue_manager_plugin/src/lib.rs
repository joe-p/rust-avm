//! Port of Akita `RevenueManagerPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/revenue-manager/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::gtxn::{PaymentTxn, Transaction};
use puya_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, DynamicArray, FixedBytes, String, TxnType, global,
    intrinsics, itxn,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "RevenueManagerPlugin",
)]
pub struct RevenueManagerPlugin {
    #[state(key_prefix = "e")]
    escrows: BoxMap<WalletEscrowKey, ReceiveEscrow>,
    #[state(key_prefix = "a", name = "receiveAssets")]
    receive_assets: BoxMap<EscrowAssetKey, FixedBytes<0>>,
    #[state(key_prefix = "m", name = "managedAssets")]
    managed_assets: BoxMap<ManagedAssetKey, FixedBytes<0>>,
    #[state(key_prefix = "s")]
    splits: BoxMap<WalletEscrowKey, DynamicArray<Split>>,
    #[state(key_prefix = "r", name = "splitRefs")]
    split_refs: BoxMap<WalletEscrowKey, SplitRef>,
}

impl AkitaBaseState for RevenueManagerPlugin {}

#[puya_sdk::contract(
    name = "RevenueManagerPlugin",
)]
impl RevenueManagerPlugin {
    fn controls(&self, sender: Address) -> bool {
        sender.auth_address() == global::current_application_address()
    }

    fn validateEscrowName(&self, escrow: String) {
        puya_sdk::logged_assert!(escrow.len() != 0, "errNesc");
        puya_sdk::logged_assert!(escrow.len() <= REVENUE_ESCROW_NAME_MAX_BYTES, "errEnlg");
    }

    fn validateWallet(&self, wallet: AppId) {
        let factory = AppId(akita_app_list_u64(self.akita_dao().get().0, 11));
        let (akita_dao, has_dao) =
            intrinsics::app_global_get_ex_u64(wallet.0, Bytes::from_slice(KEY_AKITA_DAO));
        let (factory_app, has_factory) =
            intrinsics::app_global_get_ex_u64(wallet.0, Bytes::from_slice(KEY_FACTORY_APP));
        let ok = has_dao
            && akita_dao == self.akita_dao().get().0
            && has_factory
            && factory_app == factory.0
            && wallet.creator() == factory.address();
        puya_sdk::logged_assert!(ok, "errIwal");
    }

    fn requireDaoWallet(&self, wallet: AppId) {
        puya_sdk::logged_assert!(
            wallet.0 == app_global_u64(self.akita_dao().get().0, KEY_WALLET),
            "errForb"
        );
    }

    fn namedEscrowAddress(&self, wallet: AppId, escrow: String) -> Address {
        let info = get_escrow_info(wallet, escrow);
        puya_sdk::logged_assert!(info != Address::zero(), "errNesc");
        info
    }

    fn splitReceiverAddress(&self, receiver: SplitReceiver) -> Address {
        let (rw, rescrow) = receiver;
        self.validateWallet(AppId(rw));
        if rescrow.len() == 0 {
            return get_origin_account(AppId(rw));
        }
        let info = get_escrow_info(AppId(rw), rescrow);
        puya_sdk::logged_assert!(info != Address::zero(), "errRnes");
        info
    }

    fn referencedSplits(&self, splitRef: SplitRef) -> DynamicArray<Split> {
        puya_sdk::logged_assert!(splitRef.app != 0 && splitRef.key.len() > 0, "errIsrf");
        let (ref_splits_bytes, exists) =
            intrinsics::app_global_get_ex_bytes(splitRef.app, splitRef.key);
        puya_sdk::logged_assert!(exists, "errNsrf");
        arc4::decode::<DynamicArray<Split>>(ref_splits_bytes)
    }

    fn resolveSplits(&self, wallet: AppId, escrow: String) -> DynamicArray<Split> {
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        if self.splits.exists(key) {
            return self.splits.get(key);
        }
        puya_sdk::logged_assert!(self.split_refs.exists(key), "errSpor");
        self.referencedSplits(self.split_refs.get(key))
    }

    fn validateSplits(&self, splits: DynamicArray<Split>) {
        let mut total_percentage: u64 = 0;
        let mut has_remainder = false;
        let mut has_flat = false;
        let len = splits.len();
        let mut i = 0u64;
        while i < len {
            let split = splits.get(i);
            let ty = split.1;
            let value = split.2;
            let is_last = i == len - 1;
            puya_sdk::logged_assert!(
                ty == SPLIT_TYPE_PERCENTAGE
                    || ty == SPLIT_TYPE_FLAT
                    || ty == SPLIT_TYPE_REMAINDER,
                "errIspt"
            );
            self.splitReceiverAddress(split.0);
            puya_sdk::logged_assert!(
                value > 0 || ty == SPLIT_TYPE_REMAINDER,
                "errSpvr"
            );
            if ty == SPLIT_TYPE_PERCENTAGE {
                total_percentage += value;
            } else if ty == SPLIT_TYPE_FLAT {
                has_flat = true;
            } else if ty == SPLIT_TYPE_REMAINDER {
                puya_sdk::logged_assert!(is_last, "errRmlt");
                puya_sdk::logged_assert!(value == 0, "errRmvz");
                has_remainder = true;
            }
            i += 1;
        }
        puya_sdk::logged_assert!(total_percentage <= DIVISOR, "errPcgt");
        puya_sdk::logged_assert!(
            total_percentage != DIVISOR || !has_remainder,
            "errPcrm"
        );
        puya_sdk::logged_assert!(!has_flat || has_remainder, "errFprm");
        puya_sdk::logged_assert!(
            has_remainder || total_percentage == DIVISOR,
            "errSptr"
        );
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    pub fn optIn(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        assets: DynamicArray<u64>,
        mbrPayment: PaymentTxn,
    ) {
        self.validateWallet(wallet);
        let escrow = get_escrow_name(wallet);
        self.validateEscrowName(escrow);
        let sender = get_spending_account(wallet);
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        puya_sdk::logged_assert!(assets.len() > 0, "errAlem");
        puya_sdk::logged_assert!(mbrPayment.receiver() == sender, "errIpay");
        puya_sdk::logged_assert!(
            mbrPayment.amount() >= global::asset_opt_in_min_balance() * assets.len(),
            "errIpay"
        );
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        let info = escrow_box.get();
        let source = info.source;
        let initiator = Transaction::from_group_index(get_rekey_index(wallet)).sender();
        let caller_app = global::caller_application_id().0;
        let is_child = caller_app != 0 && AppId(caller_app).creator() == source;
        puya_sdk::logged_assert!(source == initiator || is_child, "errForb");
        puya_sdk::logged_assert!(info.optinAllowed, "errNeso");
        puya_sdk::logged_assert!(info.phase == ESCROW_PHASE_IDLE, "errEnid");

        let len = assets.len();
        let mut i = 0u64;
        while i < len {
            let asset = assets.get(i);
            let asset_key = ManagedAssetKey {
                wallet: wallet.0,
                escrow,
                asset,
            };
            puya_sdk::logged_assert!(asset != 0, "errIast");
            puya_sdk::logged_assert!(!self.managed_assets.exists(asset_key), "errAarg");
            puya_sdk::logged_assert!(
                !sender.is_opted_in_asset(AssetId(asset)),
                "errAopt"
            );
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(sender);
            itxn::field_asset_receiver(sender);
            itxn::field_asset_amount(0);
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_rekey_to(if rekeyBack && i == len - 1 {
                wallet.address()
            } else {
                Address::zero()
            });
            itxn::field_fee(0);
            itxn::submit();
            let _ = self.managed_assets.box_at(asset_key).create();
            i += 1;
        }
        escrow_box.field_optinCount().set(info.optinCount + len);
    }

    #[puya_sdk::method]
    pub fn newReceiveEscrow(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        escrow: String,
        source: Address,
        allocatable: bool,
        optinAllowed: bool,
        splits: DynamicArray<Split>,
    ) {
        self.validateWallet(wallet);
        self.requireDaoWallet(wallet);
        let sender = get_spending_account(wallet);
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        self.validateEscrowName(escrow);
        let _ = self.namedEscrowAddress(wallet, escrow);
        puya_sdk::logged_assert!(!self.escrows.exists(key), "errEres");
        puya_sdk::logged_assert!(splits.len() > 0, "errSpem");
        puya_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
        self.validateSplits(splits);
        self.escrows.set(
            key,
            ReceiveEscrow {
                source,
                allocatable,
                optinAllowed,
                optinCount: 0,
                phase: ESCROW_PHASE_IDLE,
                allocationCounter: 0,
                lastDisbursement: 0,
                creationDate: global::latest_timestamp(),
            },
        );
        self.splits.set(key, splits);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn newReceiveEscrowWithRef(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        escrow: String,
        source: Address,
        allocatable: bool,
        optinAllowed: bool,
        splitRef: SplitRef,
    ) {
        self.validateWallet(wallet);
        self.requireDaoWallet(wallet);
        let sender = get_spending_account(wallet);
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        self.validateEscrowName(escrow);
        let _ = self.namedEscrowAddress(wallet, escrow);
        puya_sdk::logged_assert!(!self.escrows.exists(key), "errEres");
        let referenced_splits = self.referencedSplits(splitRef);
        puya_sdk::logged_assert!(referenced_splits.len() > 0, "errSpem");
        puya_sdk::logged_assert!(referenced_splits.len() <= 10, "errSpgt");
        self.validateSplits(referenced_splits);
        self.escrows.set(
            key,
            ReceiveEscrow {
                source,
                allocatable,
                optinAllowed,
                optinCount: 0,
                phase: ESCROW_PHASE_IDLE,
                allocationCounter: 0,
                lastDisbursement: 0,
                creationDate: global::latest_timestamp(),
            },
        );
        self.split_refs.set(key, splitRef);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn migrateReceiveEscrow(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        escrow: String,
        receiveEscrow: ReceiveEscrow,
        assets: DynamicArray<u64>,
        splits: DynamicArray<Split>,
        splitRef: SplitRef,
        useSplitRef: bool,
    ) {
        self.validateWallet(wallet);
        self.requireDaoWallet(wallet);
        let sender = get_spending_account(wallet);
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        self.validateEscrowName(escrow);
        puya_sdk::logged_assert!(!self.escrows.exists(key), "errEres");
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        puya_sdk::logged_assert!(
            receiveEscrow.phase == ESCROW_PHASE_IDLE && receiveEscrow.allocationCounter == 0,
            "errEnid"
        );
        let latest = global::latest_timestamp();
        puya_sdk::logged_assert!(
            receiveEscrow.creationDate > 0
                && receiveEscrow.creationDate <= latest
                && receiveEscrow.lastDisbursement <= latest,
            "errImmd"
        );
        puya_sdk::logged_assert!(
            receiveEscrow.optinCount == assets.len(),
            "errMacm"
        );
        if useSplitRef {
            puya_sdk::logged_assert!(splits.len() == 0, "errSpor");
            let referenced_splits = self.referencedSplits(splitRef);
            puya_sdk::logged_assert!(referenced_splits.len() > 0, "errSpem");
            puya_sdk::logged_assert!(referenced_splits.len() <= 10, "errSpgt");
            self.validateSplits(referenced_splits);
            self.split_refs.set(key, splitRef);
        } else {
            puya_sdk::logged_assert!(
                splitRef.app == 0 && splitRef.key.len() == 0,
                "errSpor"
            );
            puya_sdk::logged_assert!(splits.len() > 0, "errSpem");
            puya_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
            self.validateSplits(splits);
            self.splits.set(key, splits);
        }

        let len = assets.len();
        let mut i = 0u64;
        while i < len {
            let asset = assets.get(i);
            let asset_key = ManagedAssetKey {
                wallet: wallet.0,
                escrow,
                asset,
            };
            puya_sdk::logged_assert!(asset != 0, "errIast");
            puya_sdk::logged_assert!(!self.managed_assets.exists(asset_key), "errAarg");
            puya_sdk::logged_assert!(
                escrow_address.is_opted_in_asset(AssetId(asset)),
                "errIast"
            );
            let _ = self.managed_assets.box_at(asset_key).create();
            i += 1;
        }
        self.escrows.set(key, receiveEscrow);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn startEscrowDisbursement(&self, wallet: AppId, rekeyBack: bool) {
        self.validateWallet(wallet);
        let escrow = get_escrow_name(wallet);
        self.validateEscrowName(escrow);
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        let sender = get_spending_account(wallet);
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        puya_sdk::logged_assert!(sender == escrow_address, "errCame");
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        let info = escrow_box.get();
        puya_sdk::logged_assert!(info.phase == ESCROW_PHASE_IDLE, "errEnid");
        puya_sdk::logged_assert!(info.allocationCounter == 0, "errEnid");
        puya_sdk::logged_assert!(info.allocatable, "errEnal");
        let latest = global::latest_timestamp();
        let latest_window = latest - ((latest - info.creationDate) % ONE_DAY);
        puya_sdk::logged_assert!(latest_window > info.lastDisbursement, "errEnrd");
        escrow_box.field_phase().set(ESCROW_PHASE_ALLOCATION);
        escrow_box.field_lastDisbursement().set(latest_window);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn processEscrowAllocation(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        ids: DynamicArray<u64>,
    ) {
        self.validateWallet(wallet);
        let escrow = get_escrow_name(wallet);
        self.validateEscrowName(escrow);
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        let sender = get_spending_account(wallet);
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        puya_sdk::logged_assert!(sender == escrow_address, "errCame");
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        let info = escrow_box.get();
        let allocation_counter = info.allocationCounter;
        puya_sdk::logged_assert!(info.phase == ESCROW_PHASE_ALLOCATION, "errEnap");
        puya_sdk::logged_assert!(ids.len() > 0, "errAlem");
        let total_assets_to_process = info.optinCount + 1;
        puya_sdk::logged_assert!(
            allocation_counter + ids.len() <= total_assets_to_process,
            "errTmas"
        );
        let splits = self.resolveSplits(wallet, escrow);
        puya_sdk::logged_assert!(splits.len() > 0, "errSpem");
        puya_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
        self.validateSplits(splits);

        let ids_len = ids.len();
        let mut i = 0u64;
        while i < ids_len {
            let asset = ids.get(i);
            let receive_key = EscrowAssetKey {
                escrow: escrow_address,
                asset,
            };
            puya_sdk::logged_assert!(!self.receive_assets.exists(receive_key), "errAala");
            let balance: u64;
            let mut frozen = false;
            if asset == 0 {
                balance = sender.balance() - sender.min_balance();
            } else {
                let asset_key = ManagedAssetKey {
                    wallet: wallet.0,
                    escrow,
                    asset,
                };
                puya_sdk::logged_assert!(self.managed_assets.exists(asset_key), "errAnrg");
                let (b, opted_in) =
                    intrinsics::asset_holding_balance(sender, AssetId(asset));
                balance = b;
                puya_sdk::logged_assert!(opted_in, "errIast");
                frozen = intrinsics::asset_holding_frozen(sender, AssetId(asset)).0;
            }

            let mut remaining = balance;
            let splits_len = splits.len();
            let mut j = 0u64;
            while j < splits_len {
                let split = splits.get(j);
                let receiver = split.0;
                let ty = split.1;
                let value = split.2;
                let amount = if ty == SPLIT_TYPE_FLAT {
                    if value < remaining { value } else { remaining }
                } else if ty == SPLIT_TYPE_PERCENTAGE {
                    if j == splits_len - 1 {
                        remaining
                    } else {
                        calc_percent(balance, value)
                    }
                } else if ty == SPLIT_TYPE_REMAINDER {
                    remaining
                } else {
                    0
                };
                puya_sdk::logged_assert!(amount <= remaining, "errOval");
                remaining -= amount;
                if amount != 0 {
                    let receiver_address = self.splitReceiverAddress(receiver);
                    if asset == 0
                        || (!frozen
                            && receiver_address.is_opted_in_asset(AssetId(asset))
                            && !intrinsics::asset_holding_frozen(
                                receiver_address,
                                AssetId(asset),
                            )
                            .0)
                    {
                        if asset == 0 {
                            itxn::begin();
                            itxn::field_type_enum(TxnType::Payment);
                            itxn::field_sender(sender);
                            itxn::field_receiver(receiver_address);
                            itxn::field_amount(amount);
                            itxn::field_fee(0);
                            itxn::submit();
                        } else {
                            itxn::begin();
                            itxn::field_type_enum(TxnType::AssetTransfer);
                            itxn::field_sender(sender);
                            itxn::field_xfer_asset(AssetId(asset));
                            itxn::field_asset_receiver(receiver_address);
                            itxn::field_asset_amount(amount);
                            itxn::field_fee(0);
                            itxn::submit();
                        }
                    }
                }
                j += 1;
            }
            let _ = self.receive_assets.box_at(receive_key).create();
            i += 1;
        }

        escrow_box.field_allocationCounter().set(info.allocationCounter + ids_len);
        if allocation_counter + ids_len == total_assets_to_process {
            escrow_box.field_phase().set(ESCROW_PHASE_FINALIZATION);
        }
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    fn requireDaoMainAccount(&self, wallet: AppId) {
        self.requireDaoWallet(wallet);
        let sender = get_spending_account(wallet);
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        puya_sdk::logged_assert!(sender == get_origin_account(wallet), "errForb");
    }

    #[puya_sdk::method]
    pub fn skipEscrowAllocation(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        escrow: String,
        ids: DynamicArray<u64>,
    ) {
        self.validateWallet(wallet);
        self.requireDaoMainAccount(wallet);
        self.validateEscrowName(escrow);
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        let info = escrow_box.get();
        let allocation_counter = info.allocationCounter;
        puya_sdk::logged_assert!(info.phase == ESCROW_PHASE_ALLOCATION, "errEnap");
        puya_sdk::logged_assert!(ids.len() > 0, "errAlem");
        let total_assets_to_process = info.optinCount + 1;
        puya_sdk::logged_assert!(
            allocation_counter + ids.len() <= total_assets_to_process,
            "errTmas"
        );
        let ids_len = ids.len();
        let mut i = 0u64;
        while i < ids_len {
            let asset = ids.get(i);
            let receive_key = EscrowAssetKey {
                escrow: escrow_address,
                asset,
            };
            puya_sdk::logged_assert!(!self.receive_assets.exists(receive_key), "errAala");
            if asset != 0 {
                let asset_key = ManagedAssetKey {
                    wallet: wallet.0,
                    escrow,
                    asset,
                };
                puya_sdk::logged_assert!(self.managed_assets.exists(asset_key), "errAnrg");
            }
            let _ = self.receive_assets.box_at(receive_key).create();
            i += 1;
        }
        escrow_box.field_allocationCounter().set(info.allocationCounter + ids_len);
        if allocation_counter + ids_len == total_assets_to_process {
            escrow_box.field_phase().set(ESCROW_PHASE_FINALIZATION);
        }
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn removeManagedAsset(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        escrow: String,
        asset: u64,
    ) {
        self.validateWallet(wallet);
        self.requireDaoMainAccount(wallet);
        self.validateEscrowName(escrow);
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        let info = escrow_box.get();
        puya_sdk::logged_assert!(
            info.phase == ESCROW_PHASE_IDLE && info.allocationCounter == 0,
            "errEnid"
        );
        let asset_key = ManagedAssetKey {
            wallet: wallet.0,
            escrow,
            asset,
        };
        puya_sdk::logged_assert!(self.managed_assets.exists(asset_key), "errAnrg");
        let _ = self.managed_assets.delete(asset_key);
        escrow_box.field_optinCount().set(info.optinCount - 1);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn updateSplits(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        escrow: String,
        splits: DynamicArray<Split>,
    ) {
        self.validateWallet(wallet);
        self.requireDaoMainAccount(wallet);
        self.validateEscrowName(escrow);
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        puya_sdk::logged_assert!(
            escrow_box.field_phase().get() == ESCROW_PHASE_IDLE
                && escrow_box.field_allocationCounter().get() == 0,
            "errEnid"
        );
        puya_sdk::logged_assert!(splits.len() > 0, "errSpem");
        puya_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
        self.validateSplits(splits);
        let _ = self.split_refs.delete(key);
        let _ = self.splits.delete(key);
        self.splits.set(key, splits);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[puya_sdk::method]
    pub fn finalizeEscrowDisbursement(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        ids: DynamicArray<u64>,
    ) {
        self.validateWallet(wallet);
        let escrow = get_escrow_name(wallet);
        self.validateEscrowName(escrow);
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        let sender = get_spending_account(wallet);
        puya_sdk::logged_assert!(self.controls(sender), "errForb");
        puya_sdk::logged_assert!(sender == escrow_address, "errCame");
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        let escrow_box = self.escrows.box_at(key);
        puya_sdk::logged_assert!(escrow_box.exists(), "errNres");
        let info = escrow_box.get();
        let allocation_counter = info.allocationCounter;
        puya_sdk::logged_assert!(
            info.phase == ESCROW_PHASE_FINALIZATION,
            "errEnfp"
        );
        puya_sdk::logged_assert!(ids.len() > 0, "errAlem");
        puya_sdk::logged_assert!(ids.len() <= allocation_counter, "errTmas");
        let ids_len = ids.len();
        let mut i = 0u64;
        while i < ids_len {
            let asset = ids.get(i);
            let receive_key = EscrowAssetKey {
                escrow: escrow_address,
                asset,
            };
            puya_sdk::logged_assert!(self.receive_assets.exists(receive_key), "errAnal");
            let _ = self.receive_assets.delete(receive_key);
            i += 1;
        }
        escrow_box.field_allocationCounter().set(info.allocationCounter - ids_len);
        if allocation_counter - ids_len == 0 {
            escrow_box.field_phase().set(ESCROW_PHASE_IDLE);
        }
        rekey_back_if_necessary(rekeyBack, wallet);
    }

}

impl AkitaBase for RevenueManagerPlugin {}
