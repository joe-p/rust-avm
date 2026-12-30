//! Port of Akita's `AbstractedAccountFactory`
//! (`arc58/account/factory.algo.ts` plus its shared base contracts).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, AssetId, BoxRef, Bytes, DynamicArray, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "AbstractedAccountFactory",
    state_totals(global_bytes = 56, global_uints = 8)
)]
pub struct AbstractedAccountFactory {
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<AppId>,
    #[state(key = "akita_escrow", name = "akitaDAOEscrow")]
    akita_dao_escrow: GlobalState<EscrowConfig>,
    version: GlobalState<String>,
    #[state(name = "childContractVersion")]
    child_contract_version: GlobalState<String>,
    #[state(name = "escrowFactory")]
    escrow_factory: GlobalState<AppId>,
    revocation: GlobalState<AppId>,
    domain: GlobalState<String>,
    #[state(key = "bc", name = "boxedContract")]
    boxed_contract: BoxRef,
}

#[puya_sdk::contract(name = "AbstractedAccountFactory")]
impl AbstractedAccountFactory {
    // ------------------------------------------------------------------------
    // Child program helpers (`utils/programs.ts` / `utils/base-contracts/factory.ts`)
    // ------------------------------------------------------------------------

    fn boxed_program_size(&self) -> u64 {
        let (size, exists) = intrinsics::box_len(Bytes::from_slice(KEY_BOXED_CONTRACT));
        puya_sdk::logged_assert!(exists, "errCnst");
        size
    }

    fn child_approval_size(&self) -> u64 {
        self.boxed_program_size()
    }

    fn child_approval_chunk(&self, index: u64) -> Bytes {
        let size = self.boxed_program_size();
        let offset = index * MAX_AVM_BYTE_ARRAY_LENGTH;
        if offset >= size {
            return Bytes::empty();
        }
        let remaining = size - offset;
        let len = if remaining > MAX_AVM_BYTE_ARRAY_LENGTH {
            MAX_AVM_BYTE_ARRAY_LENGTH
        } else {
            remaining
        };
        intrinsics::box_extract(Bytes::from_slice(KEY_BOXED_CONTRACT), offset, len)
    }

    fn child_extra_pages(&self, clearSize: u64) -> u64 {
        program_extra_pages(
            self.child_approval_size(),
            clearSize,
            LEGACY_CHILD_EXTRA_PROGRAM_PAGES,
        )
    }

    fn child_pages_mbr(&self, clearSize: u64) -> u64 {
        program_pages_mbr(self.child_extra_pages(clearSize))
    }

    fn get_akita_dao_wallet(&self) -> AppId {
        AppId(get_dao_wallet_id(self.akita_dao.value().0))
    }

    fn plugin_install_cost(&self, plugins: DynamicArray<PluginInstall>) -> u64 {
        let mut total = 0u64;
        let mut i = 0u64;
        while i < plugins.len() {
            let p = plugins.get(i);
            let escrow = p.escrow;
            let escrowBytes = escrow.len();

            total += MIN_PLUGIN_MBR
                + (BOX_COST_PER_BYTE
                    * ((METHOD_RESTRICTION_BYTE_LENGTH * p.methods.len())
                        + (if p.defaultToEscrow { 0 } else { escrowBytes })));
            if p.defaultToEscrow {
                total += MIN_DEFAULT_ESCROW_MBR + (BOX_COST_PER_BYTE * escrowBytes);
            }

            if escrow != String::empty() {
                let mut seen = false;
                let mut j = 0u64;
                while j < i {
                    if plugins.get(j).escrow == escrow {
                        seen = true;
                    }
                    j += 1;
                }
                if !seen {
                    total += NEW_COST_FOR_ARC58
                        + global::min_balance()
                        + MIN_ESCROWS_MBR
                        + MIN_ESCROW_REFS_MBR
                        + (BOX_COST_PER_BYTE * escrowBytes * 2);
                }
            }
            i += 1;
        }
        total
    }

    fn creation_fee_leftover(&self, creationFee: u64, referrer: Address) -> u64 {
        if creationFee == 0 || referrer == global::zero_address() {
            return creationFee;
        }
        let dao = self.akita_dao.value().0;
        let fees = get_wallet_fees(dao);
        let mut cut = calc_percent(creationFee, fees.referrerPercentage);
        if cut == 0 {
            cut = 1;
        }
        if creationFee < cut + cost_instant_disbursement(dao, 0, 1) {
            return creationFee;
        }
        let escrowApp = self.akita_dao_escrow.value().app;
        let (leftover, referralMbr) = send_referral_payment_to(
            dao,
            referrer,
            0,
            creationFee,
            AppId(escrowApp).address(),
        );
        leftover - referralMbr
    }

    fn opt_akita_escrow_in_and_send(&self, asset: u64, amount: u64) -> u64 {
        let dao = self.akita_dao.value().0;
        let wallet = self.get_akita_dao_wallet();
        let revenueManager = get_plugin_app_revenue_manager(dao);

        let escrow = self.akita_dao_escrow.value();
        let mut names = DynamicArray::<String>::new();
        names.push(escrow.name);
        let infos: DynamicArray<EscrowInfo> =
            AbiCall::new(wallet, SELECTOR_GET_ESCROWS)
                .args((names,))
                .submit_ret::<DynamicArray<EscrowInfo>>();
        let first = infos.get(0);
        puya_sdk::logged_assert!(first.id != 0, "errNesc");
        puya_sdk::logged_assert!(first.id == escrow.app, "errWesc");

        let optInCount = split_opt_in_count(dao, AppId(escrow.app).address(), AssetId(asset));
        let mbrAmount = global::asset_opt_in_min_balance() * optInCount;

        let mut offsets = DynamicArray::<u64>::new();
        offsets.push(0);
        let funds = DynamicArray::<FundsRequest>::new();
        let mut assets = DynamicArray::<u64>::new();
        assets.push(asset);

        // itxnCompose.begin(arc58_rekeyToPlugin)
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(SELECTOR_REKEY_TO_PLUGIN));
        arg(revenueManager);
        arg(CALLER_TYPE_GLOBAL);
        arg(escrow.name);
        arg(offsets);
        arg(funds);
        itxn::field_fee(0);

        // itxnCompose.next(RevenueManager.optIn with payment argument): payment precedes the call.
        itxn::next();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(AppId(escrow.app).address());
        itxn::field_amount(mbrAmount);
        itxn::field_fee(0);

        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(revenueManager));
        itxn::field_application_args(Bytes::from_slice(SELECTOR_REVENUE_MANAGER_OPTIN));
        arg(wallet.0);
        arg(true);
        arg(assets);
        itxn::field_fee(0);

        // itxnCompose.next(arc58_verifyAuthAddress)
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(SELECTOR_VERIFY_AUTH));
        itxn::field_fee(0);

        if amount > 0 {
            itxn::next();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_asset_receiver(AppId(escrow.app).address());
            itxn::field_asset_amount(amount);
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_fee(0);
        }

        itxn::submit();
        mbrAmount
    }

    // ------------------------------------------------------------------------
    // Lifecycle
    // ------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        akitaDAO: u64,
        akitaDAOEscrow: EscrowConfig,
        version: String,
        escrowFactory: u64,
        revocation: u64,
        domain: String,
    ) {
        self.akita_dao.set(AppId(akitaDAO));
        self.akita_dao_escrow.set(akitaDAOEscrow);
        self.version.set(version);
        self.escrow_factory.set(AppId(escrowFactory));
        self.revocation.set(AppId(revocation));
        self.domain.set(domain);
    }

    // ------------------------------------------------------------------------
    // Factory methods
    // ------------------------------------------------------------------------

    #[puya_sdk::method(name = "updateRevocation")]
    pub fn update_revocation(&self, app: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.revocation.set(AppId(app));
    }

    #[puya_sdk::method(name = "newAccount")]
    #[allow(clippy::too_many_arguments)]
    pub fn new_account(
        &self,
        payment: PaymentTransaction,
        controlledAddress: Address,
        admin: Address,
        nickname: String,
        referrer: Address,
        salt: FixedBytes<32>,
        bio: String,
        automaticUpdates: bool,
        extraFunding: u64,
        assets: DynamicArray<u64>,
        plugins: DynamicArray<PluginInstall>,
    ) -> u64 {
        let dao = self.akita_dao.value().0;
        let creationFee = get_wallet_fees(dao).createFee;
        let extraPages = self.child_extra_pages(ABSTRACTED_ACCOUNT_CLEAR_LEN);

        let childMBR = program_pages_mbr(extraPages)
            + (GLOBAL_STATE_KEY_UINT_COST * ABSTRACTED_ACCOUNT_GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * ABSTRACTED_ACCOUNT_GLOBAL_BYTES)
            + global::min_balance()
            + ARC58_WALLET_IDS_BY_ACCOUNTS_MBR
            + creationFee;

        let assetMBR = global::asset_opt_in_min_balance() * assets.len();
        let pluginMBR = self.plugin_install_cost(plugins);

        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        puya_sdk::logged_assert!(
            payment.amount() == childMBR + extraFunding + assetMBR + pluginMBR,
            "errIpay"
        );

        let leftover = self.creation_fee_leftover(creationFee, referrer);

        if controlledAddress != global::zero_address() {
            let mut proven = false;
            let mut i = 0u64;
            while i < tx::group_index() {
                let txn = gtxn::Transaction::from_group_index(i);
                if txn.sender() == controlledAddress
                    && txn.rekey_to() == global::current_application_address()
                {
                    proven = true;
                }
                i += 1;
            }
            puya_sdk::logged_assert!(proven, "errCnap");
        }

        let useSetup = bio != String::empty() || plugins.len() > 0 || assets.len() > 0;
        let initialAdmin = if useSetup {
            global::current_application_address()
        } else {
            admin
        };

        // Create the child wallet with the boxed approval program and compile-time clear program.
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_args(Bytes::from_slice(SELECTOR_CREATE));
        arg(self.child_contract_version.value());
        arg(dao);
        arg(controlledAddress);
        arg(initialAdmin);
        arg(self.domain.value());
        arg(self.escrow_factory.value().0);
        arg(self.revocation.value().0);
        arg(nickname);
        arg(referrer);
        arg(salt);
        arg(automaticUpdates);
        itxn::field_global_num_byte_slice(ABSTRACTED_ACCOUNT_GLOBAL_BYTES);
        itxn::field_global_num_uint(ABSTRACTED_ACCOUNT_GLOBAL_UINTS);
        itxn::field_on_completion(OnCompletion::NoOp);
        itxn::field_extra_program_pages(extraPages);
        itxn::field_clear_state_program_pages(Bytes::from_slice(
            &ABSTRACTED_ACCOUNT_CLEAR_PROGRAM,
        ));
        let mut chunkIdx = 0u64;
        while chunkIdx < 4 {
            itxn::field_approval_program_pages(self.child_approval_chunk(chunkIdx));
            chunkIdx += 1;
        }
        itxn::field_fee(0);
        itxn::submit();
        let walletID = itxn::created_application_id().0;

        let walletApp = AppId(walletID).address();
        let isExternalControlled = controlledAddress != global::zero_address();

        let spendable = pluginMBR + extraFunding + assetMBR;
        let walletFunding = global::min_balance()
            + ARC58_WALLET_IDS_BY_ACCOUNTS_MBR
            + (if isExternalControlled { 0 } else { spendable });
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(walletApp);
        itxn::field_amount(walletFunding);
        itxn::field_fee(0);
        itxn::submit();

        if isExternalControlled && spendable > 0 {
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(controlledAddress);
            itxn::field_amount(spendable);
            itxn::field_fee(0);
            itxn::submit();
        }

        if bio != String::empty() {
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(AppId(walletID));
            itxn::field_application_args(Bytes::from_slice(SELECTOR_SET_BIO));
            arg(bio);
            itxn::field_fee(0);
            itxn::submit();
        }

        let assetAccount = if isExternalControlled {
            controlledAddress
        } else {
            walletApp
        };

        if assets.len() > 0 {
            if !isExternalControlled {
                itxn::begin();
                itxn::field_type_enum(TxnType::ApplicationCall);
                itxn::field_application_id(AppId(walletID));
                itxn::field_application_args(Bytes::from_slice(SELECTOR_REKEY_TO));
                arg(global::current_application_address());
                arg(false);
                itxn::field_fee(0);
                itxn::submit();
            }

            let mut i = 0u64;
            while i < assets.len() {
                let rekeyTo = if assets.len() - 1 == i {
                    walletApp
                } else {
                    global::zero_address()
                };
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_sender(assetAccount);
                itxn::field_asset_receiver(assetAccount);
                itxn::field_asset_amount(0);
                itxn::field_xfer_asset(AssetId(assets.get(i)));
                itxn::field_rekey_to(rekeyTo);
                itxn::field_fee(0);
                itxn::submit();
                i += 1;
            }
        } else if isExternalControlled {
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_sender(controlledAddress);
            itxn::field_receiver(controlledAddress);
            itxn::field_amount(0);
            itxn::field_rekey_to(walletApp);
            itxn::field_fee(0);
            itxn::submit();
        }

        let mut i = 0u64;
        while i < plugins.len() {
            let p = plugins.get(i);
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(AppId(walletID));
            itxn::field_application_args(Bytes::from_slice(SELECTOR_ADD_PLUGIN));
            arg(p.plugin);
            arg(p.caller);
            arg(p.escrow);
            arg(p.admin);
            arg(p.delegationType);
            arg(p.lastValid);
            arg(p.cooldown);
            arg(p.methods);
            arg(p.useRounds);
            arg(p.useExecutionKey);
            arg(p.coverFees);
            arg(p.canReclaim);
            arg(p.defaultToEscrow);
            itxn::field_fee(0);
            itxn::submit();
            i += 1;
        }

        if useSetup {
            itxn::begin();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(AppId(walletID));
            itxn::field_application_args(Bytes::from_slice(SELECTOR_CHANGE_ADMIN));
            arg(admin);
            itxn::field_fee(0);
            itxn::submit();
        }

        if leftover > 0 {
            let escrowApp = self.akita_dao_escrow.value().app;
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(AppId(escrowApp).address());
            itxn::field_amount(leftover);
            itxn::field_fee(0);
            itxn::submit();
        }

        walletID
    }

    #[puya_sdk::method(name = "cost", readonly)]
    pub fn cost(&self) -> u64 {
        let dao = self.akita_dao.value().0;
        self.child_pages_mbr(ABSTRACTED_ACCOUNT_CLEAR_LEN)
            + (GLOBAL_STATE_KEY_UINT_COST * ABSTRACTED_ACCOUNT_GLOBAL_UINTS)
            + (GLOBAL_STATE_KEY_BYTES_COST * ABSTRACTED_ACCOUNT_GLOBAL_BYTES)
            + global::min_balance()
            + ARC58_WALLET_IDS_BY_ACCOUNTS_MBR
            + get_wallet_fees(dao).createFee
    }

    #[puya_sdk::method(name = "updateWallet")]
    pub fn update_wallet(&self, wallet: u64) {
        let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
        puya_sdk::logged_assert!(
            exists && creator == global::current_application_address(),
            "errNwal"
        );

        let updateSettingsBytes = app_global_bytes_ignore_ex(wallet, KEY_UPDATE_SETTINGS);
        let settings = FactoryUpdateSettings::from_bytes_unchecked(updateSettingsBytes);
        puya_sdk::logged_assert!(settings.allowed, "errFuna");

        if !settings.automatic {
            let adminBytes = app_global_bytes_ignore_ex(wallet, KEY_ADMIN);
            puya_sdk::logged_assert!(
                tx::sender() == Address::from_bytes_unchecked(adminBytes),
                "errAdmn"
            );
        }

        let clearProgram = Bytes::from_slice(&ABSTRACTED_ACCOUNT_CLEAR_PROGRAM);
        let growTo = extra_pages_to_grow(
            wallet,
            self.child_approval_size(),
            ABSTRACTED_ACCOUNT_CLEAR_LEN,
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(wallet));
        itxn::field_application_args(Bytes::from_slice(SELECTOR_UPDATE));
        arg(self.child_contract_version.value());
        itxn::field_clear_state_program_pages(clearProgram);
        let mut chunkIdx = 0u64;
        while chunkIdx < 4 {
            itxn::field_approval_program_pages(self.child_approval_chunk(chunkIdx));
            chunkIdx += 1;
        }
        if growTo > 0 {
            itxn::field_global_num_byte_slice(ABSTRACTED_ACCOUNT_GLOBAL_BYTES);
            itxn::field_global_num_uint(ABSTRACTED_ACCOUNT_GLOBAL_UINTS);
            itxn::field_extra_program_pages(growTo);
        }
        itxn::field_on_completion(OnCompletion::UpdateApplication);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "opUp")]
    pub fn op_up(&self) {}

    #[puya_sdk::method(name = "initBoxedContract")]
    pub fn init_boxed_contract(&self, version: String, size: u64) {
        let daoWalletId = get_dao_wallet_id(self.akita_dao.value().0);
        let authorized = if daoWalletId == 0 {
            tx::sender() == global::creator_address()
        } else {
            tx::sender() == AppId(daoWalletId).address()
        };
        puya_sdk::logged_assert!(authorized, "errNdao");
        self.child_contract_version.set(version);
        if !self.boxed_contract.exists() {
            let _ = self.boxed_contract.create(size);
        } else {
            self.boxed_contract.resize(size);
        }
    }

    #[puya_sdk::method(name = "loadBoxedContract")]
    pub fn load_boxed_contract(&self, offset: u64, data: Bytes) {
        let expectedPreviousCalls = offset / 2032;
        let txn = gtxn::Transaction::from_group_index(
            tx::group_index() - expectedPreviousCalls - 1,
        );
        puya_sdk::logged_assert!(
            txn.type_enum() == TxnType::ApplicationCall as u64
                && txn.application_id() == global::current_application_id()
                && txn.num_app_args() == 3
                && txn.on_completion() == OnCompletion::NoOp as u64
                && txn.app_args(0) == Bytes::from_slice(SELECTOR_INIT_BOXED_CONTRACT)
                && txn.sender() == tx::sender(),
            "errIcor"
        );
        puya_sdk::logged_assert!(self.boxed_contract.exists(), "errCnst");
        self.boxed_contract.replace(offset, data);
    }

    #[puya_sdk::method(name = "deleteBoxedContract")]
    pub fn delete_boxed_contract(&self) {
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let _ = self.boxed_contract.delete();
    }

    #[puya_sdk::method(name = "optIn")]
    pub fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        let escrow = self.akita_dao_escrow.value();
        let dao = self.akita_dao.value().0;
        let count = split_opt_in_count(dao, AppId(escrow.app).address(), AssetId(asset));

        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        puya_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetTransfer);
        itxn::field_asset_receiver(global::current_application_address());
        itxn::field_asset_amount(0);
        itxn::field_xfer_asset(AssetId(asset));
        itxn::field_fee(0);
        itxn::submit();

        if count > 0 && escrow.name != String::empty() {
            self.opt_akita_escrow_in_and_send(asset, 0);
        }
    }

    #[puya_sdk::method(name = "optInCost", readonly)]
    pub fn opt_in_cost(&self, asset: u64) -> u64 {
        let dao = self.akita_dao.value().0;
        let escrow = self.akita_dao_escrow.value();
        let count = split_opt_in_count(dao, AppId(escrow.app).address(), AssetId(asset));
        global::asset_opt_in_min_balance() * (1 + count)
    }

    #[puya_sdk::method(name = "updateAkitaDAOEscrow")]
    pub fn update_akita_dao_escrow(&self, config: EscrowConfig) {
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao_escrow.set(config);
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akita_dao.value().0;
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let updatePlugin = get_plugin_app_update(dao);
        puya_sdk::logged_assert!(
            global::caller_application_id().0 == updatePlugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[puya_sdk::method(name = "updateAkitaDAO")]
    pub fn update_akita_dao(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akita_dao.set(AppId(akitaDAO));
    }
}
