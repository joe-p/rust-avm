//! Port of Akita `RevenueManagerPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/revenue-manager/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::gtxn::{PaymentTxn, Transaction};
use avm_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState, String,
    TxnType, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "RevenueManagerPlugin",
    state_totals(global_bytes = 1, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct RevenueManagerPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
    #[state(key_prefix = "e")]
    escrows: BoxMap<WalletEscrowKey, ReceiveEscrow>,
    #[state(key_prefix = "a")]
    receiveAssets: BoxMap<EscrowAssetKey, FixedBytes<0>>,
    #[state(key_prefix = "m")]
    managedAssets: BoxMap<ManagedAssetKey, FixedBytes<0>>,
    #[state(key_prefix = "s")]
    splits: BoxMap<WalletEscrowKey, DynamicArray<Split>>,
    #[state(key_prefix = "r")]
    splitRefs: BoxMap<WalletEscrowKey, SplitRef>,
}

#[avm_sdk::contract(name = "RevenueManagerPlugin")]
impl RevenueManagerPlugin {
    fn controls(&self, sender: Address) -> bool {
        sender.auth_address() == global::current_application_address()
    }

    fn validateEscrowName(&self, escrow: String) {
        avm_sdk::logged_assert!(escrow.len() != 0, "errNesc");
        avm_sdk::logged_assert!(escrow.len() <= REVENUE_ESCROW_NAME_MAX_BYTES, "errEnlg");
    }

    fn validateWallet(&self, wallet: AppId) {
        let factory = AppId(akita_app_list_u64(self.akitaDAO.get().0, 11));
        let (akita_dao, has_dao) =
            intrinsics::app_global_get_ex_u64(wallet.0, Bytes::from_slice(KEY_AKITA_DAO));
        let (factory_app, has_factory) =
            intrinsics::app_global_get_ex_u64(wallet.0, Bytes::from_slice(KEY_FACTORY_APP));
        let ok = has_dao
            && akita_dao == self.akitaDAO.get().0
            && has_factory
            && factory_app == factory.0
            && wallet.creator() == factory.address();
        avm_sdk::logged_assert!(ok, "errIwal");
    }

    fn requireDaoWallet(&self, wallet: AppId) {
        avm_sdk::logged_assert!(
            wallet.0 == app_global_u64(self.akitaDAO.get().0, KEY_WALLET),
            "errForb"
        );
    }

    fn namedEscrowAddress(&self, wallet: AppId, escrow: String) -> Address {
        let info = get_escrow_info(wallet, escrow);
        avm_sdk::logged_assert!(info.1 != Address::zero(), "errNesc");
        info.1
    }

    fn splitReceiverAddress(&self, receiver: SplitReceiver) -> Address {
        let (rw, rescrow) = receiver;
        self.validateWallet(AppId(rw));
        if rescrow.len() == 0 {
            return get_origin_account(AppId(rw));
        }
        let info = get_escrow_info(AppId(rw), rescrow);
        avm_sdk::logged_assert!(info.1 != Address::zero(), "errRnes");
        info.1
    }

    fn referencedSplits(&self, splitRef: SplitRef) -> DynamicArray<Split> {
        avm_sdk::logged_assert!(splitRef.app != 0 && splitRef.key.len() > 0, "errIsrf");
        let (ref_splits_bytes, exists) =
            intrinsics::app_global_get_ex_bytes(splitRef.app, splitRef.key);
        avm_sdk::logged_assert!(exists, "errNsrf");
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
        avm_sdk::logged_assert!(self.splitRefs.exists(key), "errSpor");
        self.referencedSplits(self.splitRefs.get(key))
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
            avm_sdk::logged_assert!(
                ty == SPLIT_TYPE_PERCENTAGE
                    || ty == SPLIT_TYPE_FLAT
                    || ty == SPLIT_TYPE_REMAINDER,
                "errIspt"
            );
            self.splitReceiverAddress(split.0);
            avm_sdk::logged_assert!(
                value > 0 || ty == SPLIT_TYPE_REMAINDER,
                "errSpvr"
            );
            if ty == SPLIT_TYPE_PERCENTAGE {
                total_percentage += value;
            } else if ty == SPLIT_TYPE_FLAT {
                has_flat = true;
            } else if ty == SPLIT_TYPE_REMAINDER {
                avm_sdk::logged_assert!(is_last, "errRmlt");
                avm_sdk::logged_assert!(value == 0, "errRmvz");
                has_remainder = true;
            }
            i += 1;
        }
        avm_sdk::logged_assert!(total_percentage <= DIVISOR, "errPcgt");
        avm_sdk::logged_assert!(
            total_percentage != DIVISOR || !has_remainder,
            "errPcrm"
        );
        avm_sdk::logged_assert!(!has_flat || has_remainder, "errFprm");
        avm_sdk::logged_assert!(
            has_remainder || total_percentage == DIVISOR,
            "errSptr"
        );
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: AppId) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        avm_sdk::logged_assert!(assets.len() > 0, "errAlem");
        avm_sdk::logged_assert!(mbrPayment.receiver() == sender, "errIpay");
        avm_sdk::logged_assert!(
            mbrPayment.amount() >= global::asset_opt_in_min_balance() * assets.len(),
            "errIpay"
        );
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let mut info = self.escrows.get(key);
        let source = info.source;
        let initiator = Transaction::from_group_index(get_rekey_index(wallet)).sender();
        let caller_app = global::caller_application_id().0;
        let is_child = caller_app != 0 && AppId(caller_app).creator() == source;
        avm_sdk::logged_assert!(source == initiator || is_child, "errForb");
        avm_sdk::logged_assert!(info.optinAllowed, "errNeso");
        avm_sdk::logged_assert!(info.phase == ESCROW_PHASE_IDLE, "errEnid");

        let len = assets.len();
        let mut i = 0u64;
        while i < len {
            let asset = assets.get(i);
            let asset_key = ManagedAssetKey {
                wallet: wallet.0,
                escrow,
                asset,
            };
            avm_sdk::logged_assert!(asset != 0, "errIast");
            avm_sdk::logged_assert!(!self.managedAssets.exists(asset_key), "errAarg");
            avm_sdk::logged_assert!(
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
            let _ = self.managedAssets.box_at(asset_key).create();
            i += 1;
        }
        info.optinCount += len;
        self.escrows.set(key, info);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        self.validateEscrowName(escrow);
        let _ = self.namedEscrowAddress(wallet, escrow);
        avm_sdk::logged_assert!(!self.escrows.exists(key), "errEres");
        avm_sdk::logged_assert!(splits.len() > 0, "errSpem");
        avm_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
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

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        self.validateEscrowName(escrow);
        let _ = self.namedEscrowAddress(wallet, escrow);
        avm_sdk::logged_assert!(!self.escrows.exists(key), "errEres");
        let referenced_splits = self.referencedSplits(splitRef);
        avm_sdk::logged_assert!(referenced_splits.len() > 0, "errSpem");
        avm_sdk::logged_assert!(referenced_splits.len() <= 10, "errSpgt");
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
        self.splitRefs.set(key, splitRef);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        self.validateEscrowName(escrow);
        avm_sdk::logged_assert!(!self.escrows.exists(key), "errEres");
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        avm_sdk::logged_assert!(
            receiveEscrow.phase == ESCROW_PHASE_IDLE && receiveEscrow.allocationCounter == 0,
            "errEnid"
        );
        let latest = global::latest_timestamp();
        avm_sdk::logged_assert!(
            receiveEscrow.creationDate > 0
                && receiveEscrow.creationDate <= latest
                && receiveEscrow.lastDisbursement <= latest,
            "errImmd"
        );
        avm_sdk::logged_assert!(
            receiveEscrow.optinCount == assets.len(),
            "errMacm"
        );
        if useSplitRef {
            avm_sdk::logged_assert!(splits.len() == 0, "errSpor");
            let referenced_splits = self.referencedSplits(splitRef);
            avm_sdk::logged_assert!(referenced_splits.len() > 0, "errSpem");
            avm_sdk::logged_assert!(referenced_splits.len() <= 10, "errSpgt");
            self.validateSplits(referenced_splits);
            self.splitRefs.set(key, splitRef);
        } else {
            avm_sdk::logged_assert!(
                splitRef.app == 0 && splitRef.key.len() == 0,
                "errSpor"
            );
            avm_sdk::logged_assert!(splits.len() > 0, "errSpem");
            avm_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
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
            avm_sdk::logged_assert!(asset != 0, "errIast");
            avm_sdk::logged_assert!(!self.managedAssets.exists(asset_key), "errAarg");
            avm_sdk::logged_assert!(
                escrow_address.is_opted_in_asset(AssetId(asset)),
                "errIast"
            );
            let _ = self.managedAssets.box_at(asset_key).create();
            i += 1;
        }
        self.escrows.set(key, receiveEscrow);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
    pub fn startEscrowDisbursement(&self, wallet: AppId, rekeyBack: bool) {
        self.validateWallet(wallet);
        let escrow = get_escrow_name(wallet);
        self.validateEscrowName(escrow);
        let escrow_address = self.namedEscrowAddress(wallet, escrow);
        let sender = get_spending_account(wallet);
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        avm_sdk::logged_assert!(sender == escrow_address, "errCame");
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let mut info = self.escrows.get(key);
        avm_sdk::logged_assert!(info.phase == ESCROW_PHASE_IDLE, "errEnid");
        avm_sdk::logged_assert!(info.allocationCounter == 0, "errEnid");
        avm_sdk::logged_assert!(info.allocatable, "errEnal");
        let latest = global::latest_timestamp();
        let latest_window = latest - ((latest - info.creationDate) % ONE_DAY);
        avm_sdk::logged_assert!(latest_window > info.lastDisbursement, "errEnrd");
        info.phase = ESCROW_PHASE_ALLOCATION;
        info.lastDisbursement = latest_window;
        self.escrows.set(key, info);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        avm_sdk::logged_assert!(sender == escrow_address, "errCame");
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let mut info = self.escrows.get(key);
        let allocation_counter = info.allocationCounter;
        avm_sdk::logged_assert!(info.phase == ESCROW_PHASE_ALLOCATION, "errEnap");
        avm_sdk::logged_assert!(ids.len() > 0, "errAlem");
        let total_assets_to_process = info.optinCount + 1;
        avm_sdk::logged_assert!(
            allocation_counter + ids.len() <= total_assets_to_process,
            "errTmas"
        );
        let splits = self.resolveSplits(wallet, escrow);
        avm_sdk::logged_assert!(splits.len() > 0, "errSpem");
        avm_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
        self.validateSplits(splits);

        let ids_len = ids.len();
        let mut i = 0u64;
        while i < ids_len {
            let asset = ids.get(i);
            let receive_key = EscrowAssetKey {
                escrow: escrow_address,
                asset,
            };
            avm_sdk::logged_assert!(!self.receiveAssets.exists(receive_key), "errAala");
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
                avm_sdk::logged_assert!(self.managedAssets.exists(asset_key), "errAnrg");
                let (b, opted_in) =
                    intrinsics::asset_holding_balance(sender, AssetId(asset));
                balance = b;
                avm_sdk::logged_assert!(opted_in, "errIast");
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
                avm_sdk::logged_assert!(amount <= remaining, "errOval");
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
            let _ = self.receiveAssets.box_at(receive_key).create();
            i += 1;
        }

        info.allocationCounter += ids_len;
        if allocation_counter + ids_len == total_assets_to_process {
            info.phase = ESCROW_PHASE_FINALIZATION;
        }
        self.escrows.set(key, info);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    fn requireDaoMainAccount(&self, wallet: AppId) {
        self.requireDaoWallet(wallet);
        let sender = get_spending_account(wallet);
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        avm_sdk::logged_assert!(sender == get_origin_account(wallet), "errForb");
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let mut info = self.escrows.get(key);
        let allocation_counter = info.allocationCounter;
        avm_sdk::logged_assert!(info.phase == ESCROW_PHASE_ALLOCATION, "errEnap");
        avm_sdk::logged_assert!(ids.len() > 0, "errAlem");
        let total_assets_to_process = info.optinCount + 1;
        avm_sdk::logged_assert!(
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
            avm_sdk::logged_assert!(!self.receiveAssets.exists(receive_key), "errAala");
            if asset != 0 {
                let asset_key = ManagedAssetKey {
                    wallet: wallet.0,
                    escrow,
                    asset,
                };
                avm_sdk::logged_assert!(self.managedAssets.exists(asset_key), "errAnrg");
            }
            let _ = self.receiveAssets.box_at(receive_key).create();
            i += 1;
        }
        info.allocationCounter += ids_len;
        if allocation_counter + ids_len == total_assets_to_process {
            info.phase = ESCROW_PHASE_FINALIZATION;
        }
        self.escrows.set(key, info);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let mut info = self.escrows.get(key);
        avm_sdk::logged_assert!(
            info.phase == ESCROW_PHASE_IDLE && info.allocationCounter == 0,
            "errEnid"
        );
        let asset_key = ManagedAssetKey {
            wallet: wallet.0,
            escrow,
            asset,
        };
        avm_sdk::logged_assert!(self.managedAssets.exists(asset_key), "errAnrg");
        let _ = self.managedAssets.delete(asset_key);
        info.optinCount -= 1;
        self.escrows.set(key, info);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let info = self.escrows.get(key);
        avm_sdk::logged_assert!(
            info.phase == ESCROW_PHASE_IDLE && info.allocationCounter == 0,
            "errEnid"
        );
        avm_sdk::logged_assert!(splits.len() > 0, "errSpem");
        avm_sdk::logged_assert!(splits.len() <= 10, "errSpgt");
        self.validateSplits(splits);
        if self.splitRefs.exists(key) {
            let _ = self.splitRefs.delete(key);
        }
        if self.splits.exists(key) {
            let _ = self.splits.delete(key);
        }
        self.splits.set(key, splits);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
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
        avm_sdk::logged_assert!(self.controls(sender), "errForb");
        avm_sdk::logged_assert!(sender == escrow_address, "errCame");
        let key = WalletEscrowKey {
            wallet: wallet.0,
            escrow,
        };
        avm_sdk::logged_assert!(self.escrows.exists(key), "errNres");
        let mut info = self.escrows.get(key);
        let allocation_counter = info.allocationCounter;
        avm_sdk::logged_assert!(
            info.phase == ESCROW_PHASE_FINALIZATION,
            "errEnfp"
        );
        avm_sdk::logged_assert!(ids.len() > 0, "errAlem");
        avm_sdk::logged_assert!(ids.len() <= allocation_counter, "errTmas");
        let ids_len = ids.len();
        let mut i = 0u64;
        while i < ids_len {
            let asset = ids.get(i);
            let receive_key = EscrowAssetKey {
                escrow: escrow_address,
                asset,
            };
            avm_sdk::logged_assert!(self.receiveAssets.exists(receive_key), "errAnal");
            let _ = self.receiveAssets.delete(receive_key);
            i += 1;
        }
        info.allocationCounter -= ids_len;
        if allocation_counter - ids_len == 0 {
            info.phase = ESCROW_PHASE_IDLE;
        }
        self.escrows.set(key, info);
        rekey_back_if_necessary(rekeyBack, wallet);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: AppId) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akitaDAO.get()).address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
