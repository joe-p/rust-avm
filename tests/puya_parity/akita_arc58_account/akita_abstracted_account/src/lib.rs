//! Port of Akita's `AbstractedAccount` (`arc58/account/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall};
use puya_sdk::gtxn;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState, OnCompletion,
    String, TxnType, assert, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "AbstractedAccount",
    avm_version = 13,
    state_totals(global_bytes = 30, global_uints = 12)
)]
pub struct AbstractedAccount {
    version: GlobalState<String>,
    #[state(name = "akitaDAO")]
    akita_dao: GlobalState<AppId>,
    admin: GlobalState<Address>,
    domain: GlobalState<String>,
    #[state(name = "controlledAddress")]
    controlled_address: GlobalState<Address>,
    nickname: GlobalState<String>,
    avatar: GlobalState<AssetId>,
    banner: GlobalState<AssetId>,
    bio: GlobalState<String>,
    #[state(name = "lastUserInteraction")]
    last_user_interaction: GlobalState<u64>,
    #[state(name = "lastChange")]
    last_change: GlobalState<u64>,
    #[state(name = "spendingAddress")]
    spending_address: GlobalState<Address>,
    #[state(name = "currentPlugin")]
    current_plugin: GlobalState<PluginKey>,
    #[state(name = "rekeyIndex")]
    rekey_index: GlobalState<u64>,
    #[state(name = "escrowFactory")]
    escrow_factory: GlobalState<AppId>,
    #[state(name = "factoryApp")]
    factory_app: GlobalState<AppId>,
    revocation: GlobalState<AppId>,
    referrer: GlobalState<Address>,
    #[state(key = "update_settings", name = "factoryUpdateSettings")]
    factory_update_settings: GlobalState<FactoryUpdateSettings>,
    salt: GlobalState<FixedBytes<32>>,

    #[state(key_prefix = "p")]
    plugins: BoxMap<PluginKey, PluginInfo>,
    #[state(key_prefix = "n", name = "namedPlugins")]
    named_plugins: BoxMap<String, PluginKey>,
    #[state(key_prefix = "e")]
    escrows: BoxMap<String, EscrowInfo>,
    #[state(key_prefix = "r", name = "escrowRefs")]
    escrow_refs: BoxMap<String, u64>,
    #[state(key_prefix = "g", name = "defaultEscrows")]
    default_escrows: BoxMap<PluginKey, String>,
    #[state(key_prefix = "a")]
    allowances: BoxMap<AllowanceKey, AllowanceInfo>,
    #[state(key_prefix = "x")]
    executions: BoxMap<Bytes, ExecutionInfo>,
    #[state(key_prefix = "d", name = "domainKeys")]
    domain_keys: BoxMap<Address, String>,
}

#[inline(never)]
fn is_on_cooldown(epochRef: u64, lastCalled: u64, cooldown: u64) -> bool {
    if cooldown == 0 || lastCalled == 0 {
        return false;
    }
    if epochRef < lastCalled {
        return true;
    }
    (epochRef - lastCalled) < cooldown
}

#[puya_sdk::contract(name = "AbstractedAccount")]
impl AbstractedAccount {
    #[puya_sdk::init]
    pub fn init_state(&mut self) {
        self.rekey_index.set(0);
    }

    // ------------------------------------------------------------------------
    // Private helpers
    // ------------------------------------------------------------------------

    fn update_last_user_interaction(&self) {
        self.last_user_interaction.set(global::latest_timestamp());
    }

    fn update_last_change(&self) {
        self.last_change.set(global::latest_timestamp());
    }

    fn _touch_state(&self) {
        self.update_last_user_interaction();
        self.update_last_change();
    }

    fn _require_admin(&self) {
        puya_sdk::logged_assert!(self.is_admin(), "errAdmn");
    }

    fn _require_admin_or_revoke(&self) {
        puya_sdk::logged_assert!(
            self.is_admin() || self.can_revoke(),
            "errOarp"
        );
    }

    fn _require_escrow(&self, escrow: String) {
        puya_sdk::logged_assert!(self.escrows.exists(escrow), "errNesc");
    }

    fn _require_unlocked_escrow(&self, escrow: String) {
        puya_sdk::logged_assert!(
            !self.escrows.box_at(escrow).field_locked().get(),
            "errEscl"
        );
    }

    fn _require_plugin(&self, key: PluginKey) {
        puya_sdk::logged_assert!(self.plugins.exists(key), "errNplg");
    }

    fn _require_execution(&self, lease: Bytes) {
        puya_sdk::logged_assert!(
            self.executions.exists(lease),
            "errNexk"
        );
    }

    fn _require_allowance(&self, key: AllowanceKey) {
        puya_sdk::logged_assert!(
            self.allowances.exists(key),
            "errNalw"
        );
    }

    fn _require_allowance_amount(&self, available: u64, requested: u64) {
        puya_sdk::logged_assert!(available >= requested, "errAlex");
    }

    fn _require_plugin_ready(&self, expired: bool, onCooldown: bool) {
        puya_sdk::logged_assert!(!expired, "errPexp");
        puya_sdk::logged_assert!(!onCooldown, "errPcld");
    }

    fn _require_forbidden_admin(&self) {
        puya_sdk::logged_assert!(self.is_admin(), "errForb");
    }

    fn _require_plugin_caller(&self, key: PluginKey, allowGlobal: bool) {
        let sender = tx::sender();
        let currentApp = global::current_application_address();
        let zero = global::zero_address();
        puya_sdk::logged_assert!(
            sender == AppId(key.plugin).address()
                || (key.caller != zero && key.caller != currentApp && sender == key.caller)
                || (allowGlobal && key.caller == zero),
            "errForb"
        );
        puya_sdk::logged_assert!(!self.plugin_check(key).1, "errPexp");
    }

    fn _pay_mbr_from_controlled(&self, amount: u64) {
        let controlled = self.controlled_address.value();
        if controlled != global::current_application_address() {
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_sender(controlled);
            itxn::field_receiver(global::current_application_address());
            itxn::field_amount(amount);
            itxn::field_fee(0);
            itxn::submit();
        }
    }

    fn _refund_mbr_to_controlled(&self, amount: u64) {
        let controlled = self.controlled_address.value();
        if controlled != global::current_application_address() {
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_receiver(controlled);
            itxn::field_amount(amount);
            itxn::field_fee(0);
            itxn::submit();
        }
    }

    fn count_escrow_refs(&self, escrow: String, added: u64, removed: u64) {
        if escrow == String::empty() || !self.escrow_refs.exists(escrow) {
            return;
        }
        let refs = self.escrow_refs.get(escrow) + added;
        self.escrow_refs
            .set(escrow, if refs > removed { refs - removed } else { 0 });
    }

    fn uncount_plugin(&self, key: PluginKey, id: u64) -> u64 {
        let mut escrow = key.escrow;
        let mut refund = 0u64;
        if escrow == String::empty() {
            if id == 0 || !self.default_escrows.exists(key) {
                return 0;
            }
            escrow = self.default_escrows.get(key);
            refund = default_escrow_mbr(escrow);
            let _ = self.default_escrows.delete(key);
        }
        if self.escrows.exists(escrow)
            && self.escrows.box_at(escrow).field_id().get() == id
        {
            self.count_escrow_refs(escrow, 0, 1);
        }
        refund
    }

    fn validate_allowance(r#type: u8, interval: u64) {
        let value = r#type as u64;
        assert(value >= 1 && value <= 3);
        assert(value == 1 || interval > 0);
    }

    fn delete_execution(&self, lease: Bytes, groups: u64) {
        let _ = self.executions.delete(lease);
        self._refund_mbr_to_controlled(executions_mbr(groups));
    }

    fn maybe_new_escrow(&self, escrow: String) -> u64 {
        if escrow == String::empty() {
            return 0;
        }
        if self.escrows.exists(escrow) {
            self.escrows.box_at(escrow).field_id().get()
        } else {
            self.new_escrow(escrow, global::zero_address())
        }
    }

    fn new_escrow(&self, escrow: String, mut address: Address) -> u64 {
        self._pay_mbr_from_controlled(escrows_mbr(escrow) + escrow_refs_mbr(escrow));

        let id = if address == global::zero_address() {
            let controlled = self.controlled_address.value();
            let factory = self.escrow_factory.value();
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_sender(controlled);
            itxn::field_receiver(AppId(factory.0).address());
            itxn::field_amount(NEW_COST_FOR_ARC58 + global::min_balance());
            itxn::field_fee(0);
            itxn::next();
            itxn::field_type_enum(TxnType::ApplicationCall);
            itxn::field_application_id(factory);
            itxn::field_sender(controlled);
            itxn::field_application_args(SELECTOR_ESCROW_FACTORY_NEW());
            itxn::field_fee(0);
            itxn::submit();
            let new_id = arc4::abi_return::<u64>();
            address = AppId(new_id).address();
            new_id
        } else {
            puya_sdk::logged_assert!(
                account_auth_address(address) == global::current_application_address(),
                "errAuam"
            );
            0
        };

        self.escrows.set(
            escrow,
            EscrowInfo {
                id,
                address,
                locked: false,
            },
        );
        self.escrow_refs.set(escrow, 0);
        id
    }

    fn is_admin(&self) -> bool {
        let sender = tx::sender();
        if sender == self.admin.value() {
            return true;
        }
        let domain = self.domain.value();
        domain != String::empty()
            && self.domain_keys.exists(sender)
            && self.domain_keys.get(sender) == domain
    }

    fn can_revoke(&self) -> bool {
        global::caller_application_address() == AppId(self.revocation.value().0).address()
    }

    fn resolve_caller_type(&self, r#type: u64, address: Address) -> Address {
        assert(r#type <= CALLER_TYPE_ADMIN);
        if r#type == CALLER_TYPE_GLOBAL {
            return global::zero_address();
        }
        if r#type == CALLER_TYPE_ADMIN || address == global::current_application_address() {
            self._require_admin();
            return global::current_application_address();
        }
        address
    }

    fn plugin_call_allowed(
        &self,
        plugin: u64,
        caller: Address,
        escrow: String,
        method: Bytes,
    ) -> bool {
        let key = PluginKey {
            plugin,
            caller,
            escrow,
        };
        let check = self.plugin_check(key);
        if !check.0 || check.1 || check.2 {
            return false;
        }
        let view = self.plugins.box_at(key);
        let epochRef = if view.field_useRounds().get() {
            global::round()
        } else {
            global::latest_timestamp()
        };
        let methods = view.field_methods();
        let mut methodAllowed = methods.len() == 0;
        let mut i = 0u64;
        while i < methods.len() {
            let m = methods.get_item(i);
            if m.selector.as_bytes() == method {
                methodAllowed = !is_on_cooldown(epochRef, m.lastCalled, m.cooldown);
                break;
            }
            i += 1;
        }
        !view.field_useExecutionKey().get() && methodAllowed
    }

    fn is_verify_auth_call(&self, txn: gtxn::Transaction) -> bool {
        txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id() == global::current_application_id()
            && txn.num_app_args() == 1
            && txn.on_completion() == OnCompletion::NoOp as u64
            && txn.app_args(0) == SELECTOR_VERIFY_AUTH()
    }

    fn assert_rekeys_back(&self) {
        let mut rekeysBack = false;
        let mut i = tx::group_index() + 1;
        let groupSize = global::group_size();
        while i < groupSize {
            let txn = gtxn::Transaction::from_group_index(i);
            if (txn.sender() == self.controlled_address.value()
                && txn.rekey_to() == global::current_application_address())
                || (self.spending_address.value() == self.controlled_address.value()
                    && self.is_verify_auth_call(txn))
            {
                rekeysBack = true;
                break;
            }
            i += 1;
        }
        puya_sdk::logged_assert!(rekeysBack, "errNrkb");
    }

    /// (exists, expired, onCooldown, hasMethodRestrictions)
    fn plugin_check(&self, key: PluginKey) -> (bool, bool, bool, bool) {
        let exists = self.plugins.exists(key);
        if !exists {
            return (false, true, true, false);
        }
        let info = self.plugins.get(key);
        let epochRef = if info.useRounds {
            global::round()
        } else {
            global::latest_timestamp()
        };
        (
            exists,
            epochRef > info.lastValid,
            is_on_cooldown(epochRef, info.lastCalled, info.cooldown),
            info.methods.len() > 0,
        )
    }

    fn method_check(&self, key: PluginKey, txn: gtxn::Transaction, offset: u64) -> (bool, bool) {
        let args0 = txn.app_args(0);
        puya_sdk::logged_assert!(args0.len() == 4, "errImsl");
        let selectorArg = FixedBytes::<4>::from_bytes(args0);

        let view = self.plugins.box_at(key);
        let methods = view.field_methods();
        let method = methods.get_item(offset);
        let useRounds = view.field_useRounds().get();
        let epochRef = if useRounds {
            global::round()
        } else {
            global::latest_timestamp()
        };
        let methodOnCooldown = is_on_cooldown(epochRef, method.lastCalled, method.cooldown);

        if method.selector == selectorArg && !methodOnCooldown {
            if method.cooldown > 0 {
                let lastCalled = if useRounds {
                    global::round()
                } else {
                    global::latest_timestamp()
                };
                methods.set_item(
                    offset,
                    MethodInfo {
                        selector: method.selector,
                        cooldown: method.cooldown,
                        lastCalled,
                    },
                );
            }
            return (true, methodOnCooldown);
        }
        (false, true)
    }

    fn assert_valid_group(&self, key: PluginKey, methodOffsets: DynamicArray<u64>) {
        let info = self.plugins.get(key);
        let useRounds = info.useRounds;
        let useExecutionKey = info.useExecutionKey;

        if useExecutionKey && !self.is_admin() {
            let lease = tx::lease();
            self._require_execution(lease);
            let execution = self.executions.get(lease);
            puya_sdk::logged_assert!(
                execution.firstValid <= global::round(),
                "errExnr"
            );
            puya_sdk::logged_assert!(
                execution.lastValid >= global::round(),
                "errExxp"
            );

            let groups = execution.groups;
            let groupId = global_group_id();
            let mut foundGroup = false;
            let mut j = 0u64;
            while j < groups.len() {
                if groups.get(j).as_bytes() == groupId {
                    foundGroup = true;
                }
                j += 1;
            }
            puya_sdk::logged_assert!(foundGroup, "errNgrp");
            self.delete_execution(lease, groups.len());
        }

        let initialCheck = self.plugin_check(key);
        self._require_plugin(key);
        self._require_plugin_ready(initialCheck.1, initialCheck.2);

        let epochRef = if useRounds {
            global::round()
        } else {
            global::latest_timestamp()
        };

        let mut rekeysBack = false;
        let mut methodIndex = 0u64;
        let mut i = tx::group_index() + 1;
        let groupSize = global::group_size();
        while i < groupSize {
            let txn = gtxn::Transaction::from_group_index(i);

            if self.is_verify_auth_call(txn) {
                rekeysBack = true;
                break;
            }

            if txn.type_enum() != TxnType::ApplicationCall as u64 {
                i += 1;
                continue;
            }

            puya_sdk::logged_assert!(
                txn.application_id().0 == key.plugin,
                "errCcor"
            );
            puya_sdk::logged_assert!(
                txn.application_id().version() == 0,
                "errIplv"
            );
            puya_sdk::logged_assert!(
                txn.on_completion() == OnCompletion::NoOp as u64,
                "errIocn"
            );
            puya_sdk::logged_assert!(txn.num_app_args() > 1, "errIsag");
            puya_sdk::logged_assert!(
                intrinsics::btoi(txn.app_args(1)) == global::current_application_id().0,
                "errIsvl"
            );

            let check = self.plugin_check(key);
            self._require_plugin_ready(check.1, check.2);

            if check.3 {
                puya_sdk::logged_assert!(
                    methodIndex < methodOffsets.len(),
                    "errMoff"
                );
                let methodValidation =
                    self.method_check(key, txn, methodOffsets.get(methodIndex));
                puya_sdk::logged_assert!(
                    methodValidation.0 && !methodValidation.1,
                    "errMcld"
                );
            }

            let mut latest = self.plugins.get(key);
            latest.lastCalled = epochRef;
            self.plugins.set(key, latest);
            methodIndex += 1;
            i += 1;
        }

        puya_sdk::logged_assert!(rekeysBack, "errNrkb");
    }

    fn opt_in_escrow(&self, escrow: String, assets: DynamicArray<u64>) {
        let escrowAddress = self.escrows.get(escrow).address;
        let controlled = self.controlled_address.value();

        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(controlled);
        itxn::field_receiver(escrowAddress);
        itxn::field_amount(global::asset_opt_in_min_balance() * assets.len());
        itxn::field_fee(0);
        itxn::submit();

        let mut i = 0u64;
        while i < assets.len() {
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(escrowAddress);
            itxn::field_asset_receiver(escrowAddress);
            itxn::field_asset_amount(0);
            itxn::field_xfer_asset(AssetId(assets.get(i)));
            itxn::field_fee(0);
            itxn::submit();
            i += 1;
        }
    }

    fn reclaim(&self, escrow: String, reclaims: DynamicArray<EscrowReclaim>, allowCloseOut: bool) {
        let sender = self.escrows.get(escrow).address;
        let controlled = self.controlled_address.value();

        let mut i = 0u64;
        while i < reclaims.len() {
            let reclaim = reclaims.get(i);
            if reclaim.asset == 0 {
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_sender(sender);
                itxn::field_receiver(controlled);
                itxn::field_amount(reclaim.amount);
                itxn::field_fee(0);
                itxn::submit();
            } else {
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_sender(sender);
                itxn::field_asset_receiver(controlled);
                itxn::field_asset_amount(reclaim.amount);
                itxn::field_xfer_asset(AssetId(reclaim.asset));
                if allowCloseOut && reclaim.closeOut {
                    itxn::field_asset_close_to(controlled);
                }
                itxn::field_fee(0);
                itxn::submit();
            }
            i += 1;
        }
    }

    fn transfer_funds(
        &self,
        escrow: String,
        escrowAddress: Address,
        fundsRequests: DynamicArray<FundsRequest>,
    ) {
        let mut i = 0u64;
        while i < fundsRequests.len() {
            let req = fundsRequests.get(i);
            let allowanceKey = AllowanceKey {
                escrow,
                asset: req.asset,
            };
            self.verify_allowance(allowanceKey, req);

            let controlled = self.controlled_address.value();
            if req.asset != 0 {
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_sender(controlled);
                itxn::field_asset_receiver(escrowAddress);
                itxn::field_asset_amount(req.amount);
                itxn::field_xfer_asset(AssetId(req.asset));
                itxn::field_fee(0);
                itxn::submit();
            } else {
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_sender(controlled);
                itxn::field_receiver(escrowAddress);
                itxn::field_amount(req.amount);
                itxn::field_fee(0);
                itxn::submit();
            }
            i += 1;
        }
    }

    fn get_latest_window_start(&self, useRounds: bool, start: u64, interval: u64) -> u64 {
        if useRounds {
            global::round() - ((global::round() - start) % interval)
        } else {
            global::latest_timestamp() - ((global::latest_timestamp() - start) % interval)
        }
    }

    fn verify_allowance(&self, key: AllowanceKey, fundRequest: FundsRequest) {
        self._require_allowance(key);
        let mut info = self.allowances.get(key);
        Self::validate_allowance(info.r#type, info.interval);
        let newLast = if info.useRounds {
            global::round()
        } else {
            global::latest_timestamp()
        };

        let view = self.allowances.box_at(key);
        if info.r#type == SPEND_ALLOWANCE_TYPE_FLAT {
            let leftover = info.amount - info.spent;
            self._require_allowance_amount(leftover, fundRequest.amount);
            info.spent += fundRequest.amount;
            view.field_spent().set(info.spent);
        } else if info.r#type == SPEND_ALLOWANCE_TYPE_WINDOW {
            let currentWindowStart =
                self.get_latest_window_start(info.useRounds, info.start, info.interval);
            if currentWindowStart > info.last {
                self._require_allowance_amount(info.amount, fundRequest.amount);
                info.spent = fundRequest.amount;
            } else {
                let leftover = info.amount - info.spent;
                self._require_allowance_amount(leftover, fundRequest.amount);
                info.spent += fundRequest.amount;
            }
            view.field_spent().set(info.spent);
        } else if info.r#type == SPEND_ALLOWANCE_TYPE_DRIP {
            let accrualStart = if info.last == 0 { info.start } else { info.last };
            let intervals = (newLast - accrualStart) / info.interval;
            let mut available = if info.spent < info.max {
                info.spent
            } else {
                info.max
            };
            if info.amount > 0 && intervals > 0 {
                let headroom = info.max - available;
                if intervals > headroom / info.amount {
                    available = info.max;
                } else {
                    available += intervals * info.amount;
                }
            }
            self._require_allowance_amount(available, fundRequest.amount);
            view.field_spent().set(available - fundRequest.amount);
            view.field_last()
                .set(accrualStart + (intervals * info.interval));
            return;
        }
        view.field_last().set(newLast);
    }

    fn get_auth_address(&self) -> Address {
        let spending = self.spending_address.value();
        let controlled = self.controlled_address.value();
        if spending == controlled && controlled == global::current_application_address() {
            global::zero_address()
        } else {
            global::current_application_address()
        }
    }

    fn _add_plugin(
        &self,
        name: String,
        plugin: u64,
        caller: Address,
        escrow: String,
        admin: bool,
        delegationType: u8,
        lastValid: u64,
        cooldown: u64,
        methods: DynamicArray<MethodRestriction>,
        useRounds: bool,
        useExecutionKey: bool,
        coverFees: bool,
        canReclaim: bool,
        defaultToEscrow: bool,
    ) {
        self._require_admin();

        let isNamed = name != String::empty();
        if isNamed {
            puya_sdk::logged_assert!(
                !self.named_plugins.exists(name),
                "errEplg"
            );
        }

        let zero = global::zero_address();
        puya_sdk::logged_assert!(
            !(delegationType == DELEGATION_TYPE_SELF && caller == zero),
            "errZadt"
        );
        puya_sdk::logged_assert!(
            !(useExecutionKey && caller != zero),
            "errUekg"
        );
        puya_sdk::logged_assert!(
            !(coverFees && caller == zero && !useExecutionKey),
            "errCfgl"
        );

        let mut escrowKey = escrow;
        if defaultToEscrow {
            puya_sdk::logged_assert!(
                escrow != String::empty(),
                "errErsd"
            );
            escrowKey = String::empty();
        }

        let key = PluginKey {
            plugin,
            caller,
            escrow: escrowKey,
        };
        puya_sdk::logged_assert!(!self.plugins.exists(key), "errEplg");

        let mut methodInfos = DynamicArray::<MethodInfo>::new();
        let mut i = 0u64;
        while i < methods.len() {
            let m = methods.get(i);
            methodInfos.push(MethodInfo {
                selector: m.selector,
                cooldown: m.cooldown,
                lastCalled: 0,
            });
            i += 1;
        }

        let mut totalMbr = plugins_mbr(escrowKey, methodInfos.len());
        if isNamed {
            totalMbr += named_plugins_mbr(name, escrowKey);
        }
        if defaultToEscrow {
            totalMbr += default_escrow_mbr(escrow);
        }
        self._pay_mbr_from_controlled(totalMbr);

        let escrowID = self.maybe_new_escrow(escrow);
        if defaultToEscrow {
            assert(escrowID != 0);
            self.default_escrows.set(key, escrow);
        }
        self.count_escrow_refs(escrow, 1, 0);
        let epochRef = if useRounds {
            global::round()
        } else {
            global::latest_timestamp()
        };

        self.plugins.set(
            key,
            PluginInfo {
                escrow: escrowID,
                delegationType,
                lastValid,
                cooldown,
                methods: methodInfos,
                admin,
                useRounds,
                useExecutionKey,
                coverFees,
                canReclaim: if escrow != String::empty() {
                    canReclaim
                } else {
                    false
                },
                lastCalled: 0,
                start: epochRef,
            },
        );

        if isNamed {
            self.named_plugins.set(name, key);
        }

        self._touch_state();
    }

    // ------------------------------------------------------------------------
    // Lifecycle methods
    // ------------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        &self,
        version: String,
        akitaDAO: u64,
        controlledAddress: Address,
        admin: Address,
        domain: String,
        escrowFactory: u64,
        revocationApp: u64,
        nickname: String,
        referrer: Address,
        salt: FixedBytes<32>,
        automaticUpdates: bool,
    ) {
        puya_sdk::logged_assert!(
            global::caller_application_id().0 != 0,
            "errBdep"
        );
        puya_sdk::logged_assert!(
            admin != controlledAddress,
            "errAcbc"
        );

        self.version.set(version);
        self.akita_dao.set(AppId(akitaDAO));
        self.admin.set(admin);
        self.domain.set(domain);
        self.controlled_address.set(if controlledAddress == global::zero_address() {
            global::current_application_address()
        } else {
            controlledAddress
        });
        self.escrow_factory.set(AppId(escrowFactory));
        self.spending_address.set(global::zero_address());
        self.revocation.set(AppId(revocationApp));
        self.nickname.set(nickname);
        self.factory_app.set(global::caller_application_id());
        self.referrer.set(referrer);
        self.factory_update_settings.set(FactoryUpdateSettings {
            allowed: true,
            automatic: automaticUpdates,
        });
        self.salt.set(salt);

        self._touch_state();
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, escrow: String) {
        let mut app = 0u64;
        if escrow != String::empty() {
            self._require_admin();
            self._require_escrow(escrow);
            app = self.escrows.box_at(escrow).field_id().get();
            assert(app != 0);
        }

        let factory = self.escrow_factory.value();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_receiver(AppId(factory.0).address());
        itxn::field_amount(ARC58_WALLET_IDS_BY_ACCOUNTS_MBR);
        itxn::field_fee(0);
        itxn::next();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(factory);
        itxn::field_application_args(SELECTOR_ESCROW_FACTORY_REGISTER());
        arg(app);
        itxn::field_fee(0);
        itxn::submit();
    }

    #[puya_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, version: String) {
        let allowed = self.is_admin()
            || (self.factory_update_settings.value().allowed
                && tx::sender() == AppId(self.factory_app.value().0).address());
        puya_sdk::logged_assert!(allowed, "errOacu");
        self.version.set(version);
    }

    // ------------------------------------------------------------------------
    // Abstracted account methods
    // ------------------------------------------------------------------------

    #[puya_sdk::method(name = "setDomain")]
    pub fn set_domain(&self, domain: String) {
        self._require_admin();
        self.domain.set(domain);
    }

    #[puya_sdk::method(name = "setRevocationApp")]
    pub fn set_revocation_app(&self, app: u64) {
        self._require_admin();
        self.revocation.set(AppId(app));
    }

    #[puya_sdk::method(name = "setAkitaDAO")]
    pub fn set_akita_dao(&self, akitaDAO: u64) {
        self._require_admin();
        self.akita_dao.set(AppId(akitaDAO));
    }

    #[puya_sdk::method(name = "setNickname")]
    pub fn set_nickname(&self, nickname: String) {
        self._require_admin();
        self.nickname.set(nickname);
    }

    #[puya_sdk::method(name = "setAvatar")]
    pub fn set_avatar(&self, avatar: u64) {
        self._require_admin();
        self.avatar.set(AssetId(avatar));
    }

    #[puya_sdk::method(name = "setBanner")]
    pub fn set_banner(&self, banner: u64) {
        self._require_admin();
        self.banner.set(AssetId(banner));
    }

    #[puya_sdk::method(name = "setBio")]
    pub fn set_bio(&self, bio: String) {
        self._require_admin();
        self.bio.set(bio);
    }

    #[puya_sdk::method(name = "setFactoryUpdateSettings")]
    pub fn set_factory_update_settings(&self, allowed: bool, automatic: bool) {
        self._require_admin();
        self.factory_update_settings
            .set(FactoryUpdateSettings { allowed, automatic });
    }

    #[puya_sdk::method(name = "arc58_changeAdmin")]
    pub fn arc58_change_admin(&self, newAdmin: Address) {
        self._require_admin();
        puya_sdk::logged_assert!(
            newAdmin != self.controlled_address.value(),
            "errAcbc"
        );
        self.admin.set(newAdmin);
        self._touch_state();
    }

    #[puya_sdk::method(name = "arc58_pluginChangeAdmin")]
    pub fn arc58_plugin_change_admin(&self, newAdmin: Address) {
        let key = self.current_plugin.value();
        let plugin = key.plugin;
        let escrow = key.escrow;
        puya_sdk::logged_assert!(escrow == String::empty(), "errApne");
        puya_sdk::logged_assert!(
            tx::sender() == AppId(plugin).address(),
            "errSmap"
        );
        puya_sdk::logged_assert!(
            account_auth_address(self.controlled_address.value()) == AppId(plugin).address(),
            "errPdcw"
        );
        puya_sdk::logged_assert!(
            self.plugins.exists(key) && self.plugins.box_at(key).field_admin().get(),
            "errPdap"
        );
        puya_sdk::logged_assert!(
            newAdmin != self.controlled_address.value(),
            "errAcbc"
        );
        self.admin.set(newAdmin);
        self.domain.set(String::empty());
        if self.plugins.box_at(key).field_delegationType().get() == DELEGATION_TYPE_SELF {
            self.update_last_user_interaction();
        }
        self.update_last_change();
    }

    #[puya_sdk::method(name = "arc58_verifyAuthAddress")]
    pub fn arc58_verify_auth_address(&self) {
        puya_sdk::logged_assert!(
            account_auth_address(self.spending_address.value()) == self.get_auth_address(),
            "errAuam"
        );
        self.spending_address.set(global::zero_address());
        self.current_plugin.set(PluginKey {
            plugin: 0,
            caller: global::current_application_address(),
            escrow: String::empty(),
        });
        self.rekey_index.set(0);
    }

    #[puya_sdk::method(name = "arc58_rekeyTo")]
    pub fn arc58_rekey_to(&self, address: Address, flash: bool) {
        self._require_admin();
        let controlled = self.controlled_address.value();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(controlled);
        itxn::field_receiver(address);
        itxn::field_amount(0);
        itxn::field_rekey_to(address);
        itxn::field_fee(0);
        itxn::submit();

        if flash {
            self.assert_rekeys_back();
        }
        self.update_last_user_interaction();
    }

    #[puya_sdk::method(name = "arc58_canCall", readonly)]
    pub fn arc58_can_call(
        &self,
        plugin: u64,
        r#type: u64,
        address: Address,
        escrow: String,
        method: FixedBytes<4>,
    ) -> bool {
        let caller = self.resolve_caller_type(r#type, address);
        self.plugin_call_allowed(plugin, caller, escrow, method.as_bytes())
    }

    #[puya_sdk::method(name = "arc58_rekeyToPlugin")]
    pub fn arc58_rekey_to_plugin(
        &self,
        plugin: u64,
        r#type: u64,
        escrow: String,
        methodOffsets: DynamicArray<u64>,
        fundsRequest: DynamicArray<FundsRequest>,
    ) {
        let pluginApp = AppId(plugin);
        let caller = self.resolve_caller_type(r#type, tx::sender());
        let key = PluginKey {
            plugin,
            caller,
            escrow,
        };

        self._require_plugin(key);
        self.current_plugin.set(key);
        let escrowID = self.plugins.box_at(key).field_escrow().get();

        if escrow != String::empty() || escrowID != 0 {
            let spendingAddress = if escrowID != 0 {
                AppId(escrowID).address()
            } else {
                self.escrows.get(escrow).address
            };
            self.spending_address.set(spendingAddress);
            self.transfer_funds(escrow, spendingAddress, fundsRequest);
        } else {
            self.spending_address.set(self.controlled_address.value());
        }

        self.assert_valid_group(key, methodOffsets);

        if self.plugins.box_at(key).field_coverFees().get()
            && global::caller_application_id().0 == 0
        {
            let maxFee = (MAX_INNER_TXN_COUNT + MAX_OUTER_TXN_COUNT) * global::min_txn_fee();
            let fee = tx::fee();
            let reimbursement = if fee < maxFee { fee } else { maxFee };
            let spending = self.spending_address.value();
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_sender(spending);
            itxn::field_receiver(tx::sender());
            itxn::field_amount(reimbursement);
            itxn::field_rekey_to(pluginApp.address());
            itxn::field_fee(0);
            itxn::submit();
        } else {
            let spending = self.spending_address.value();
            itxn::begin();
            itxn::field_type_enum(TxnType::Payment);
            itxn::field_sender(spending);
            itxn::field_receiver(spending);
            itxn::field_amount(0);
            itxn::field_rekey_to(pluginApp.address());
            itxn::field_fee(0);
            itxn::submit();
        }

        self.rekey_index.set(tx::group_index());

        if self.plugins.box_at(key).field_delegationType().get() == DELEGATION_TYPE_SELF {
            self.update_last_user_interaction();
        }
    }

    #[puya_sdk::method(name = "arc58_rekeyToNamedPlugin")]
    pub fn arc58_rekey_to_named_plugin(
        &self,
        name: String,
        r#type: u64,
        escrow: String,
        methodOffsets: DynamicArray<u64>,
        fundsRequest: DynamicArray<FundsRequest>,
    ) {
        let plugin = self.named_plugins.box_at(name).field_plugin().get();
        self.arc58_rekey_to_plugin(plugin, r#type, escrow, methodOffsets, fundsRequest);
    }

    #[puya_sdk::method(name = "arc58_addPlugin")]
    #[allow(clippy::too_many_arguments)]
    pub fn arc58_add_plugin(
        &self,
        plugin: u64,
        caller: Address,
        escrow: String,
        admin: bool,
        delegationType: u8,
        lastValid: u64,
        cooldown: u64,
        methods: DynamicArray<MethodRestriction>,
        useRounds: bool,
        useExecutionKey: bool,
        coverFees: bool,
        canReclaim: bool,
        defaultToEscrow: bool,
    ) {
        self._add_plugin(
            String::empty(),
            plugin,
            caller,
            escrow,
            admin,
            delegationType,
            lastValid,
            cooldown,
            methods,
            useRounds,
            useExecutionKey,
            coverFees,
            canReclaim,
            defaultToEscrow,
        );
    }

    #[puya_sdk::method(name = "assignDomain")]
    pub fn assign_domain(&self, caller: Address, domain: String) {
        puya_sdk::logged_assert!(self.is_admin(), "errOaap");

        if self.domain_keys.exists(caller) {
            let old = self.domain_keys.get(caller);
            self._refund_mbr_to_controlled(domain_keys_mbr(old));
            let _ = self.domain_keys.delete(caller);
        }

        if domain != String::empty() {
            self._pay_mbr_from_controlled(domain_keys_mbr(domain));
            self.domain_keys.set(caller, domain);
        }
    }

    #[puya_sdk::method(name = "arc58_removePlugin")]
    pub fn arc58_remove_plugin(&self, plugin: u64, caller: Address, escrow: String) {
        let sender = tx::sender();
        if sender == caller && caller != global::current_application_address() {
            self.update_last_change();
        } else {
            self._require_admin_or_revoke();
            self._touch_state();
        }

        let key = PluginKey {
            plugin,
            caller,
            escrow,
        };
        self._require_plugin(key);
        let view = self.plugins.box_at(key);
        let methodsLength = view.field_methods().len();
        let uncounted = self.uncount_plugin(key, view.field_escrow().get());
        let _ = self.plugins.delete(key);
        self._refund_mbr_to_controlled(plugins_mbr(escrow, methodsLength) + uncounted);
    }

    #[puya_sdk::method(name = "arc58_addNamedPlugin")]
    #[allow(clippy::too_many_arguments)]
    pub fn arc58_add_named_plugin(
        &self,
        name: String,
        plugin: u64,
        caller: Address,
        escrow: String,
        admin: bool,
        delegationType: u8,
        lastValid: u64,
        cooldown: u64,
        methods: DynamicArray<MethodRestriction>,
        useRounds: bool,
        useExecutionKey: bool,
        coverFees: bool,
        canReclaim: bool,
        defaultToEscrow: bool,
    ) {
        self._add_plugin(
            name,
            plugin,
            caller,
            escrow,
            admin,
            delegationType,
            lastValid,
            cooldown,
            methods,
            useRounds,
            useExecutionKey,
            coverFees,
            canReclaim,
            defaultToEscrow,
        );
    }

    #[puya_sdk::method(name = "arc58_removeNamedPlugin")]
    pub fn arc58_remove_named_plugin(&self, name: String) {
        self._require_admin_or_revoke();
        puya_sdk::logged_assert!(
            self.named_plugins.exists(name),
            "errNplg"
        );
        let app = self.named_plugins.get(name);
        let appEscrow = app.escrow;

        let mut refund = named_plugins_mbr(name, appEscrow);
        if self.plugins.exists(app) {
            let view = self.plugins.box_at(app);
            refund += plugins_mbr(appEscrow, view.field_methods().len());
            refund += self.uncount_plugin(app, view.field_escrow().get());
            let _ = self.plugins.delete(app);
        }

        let _ = self.named_plugins.delete(name);
        self._refund_mbr_to_controlled(refund);
        self._touch_state();
    }

    #[puya_sdk::method(name = "arc58_newEscrow")]
    pub fn arc58_new_escrow(&self, escrow: String, address: Address) -> u64 {
        self._require_admin();
        puya_sdk::logged_assert!(
            !self.escrows.exists(escrow),
            "errEesc"
        );
        puya_sdk::logged_assert!(
            escrow != String::empty(),
            "errEnrq"
        );
        self.new_escrow(escrow, address)
    }

    #[puya_sdk::method(name = "arc58_toggleEscrowLock")]
    pub fn arc58_toggle_escrow_lock(&self, escrow: String) -> EscrowInfo {
        self._require_forbidden_admin();
        self._require_escrow(escrow);

        let mut info = self.escrows.get(escrow);
        info.locked = !info.locked;
        self.escrows.set(escrow, info);

        self._touch_state();
        info
    }

    #[puya_sdk::method(name = "arc58_reclaim")]
    pub fn arc58_reclaim(&self, escrow: String, reclaims: DynamicArray<EscrowReclaim>) {
        self._require_forbidden_admin();
        self._require_escrow(escrow);
        self.reclaim(escrow, reclaims, true);
    }

    #[puya_sdk::method(name = "arc58_closeFrozenToCreator")]
    pub fn arc58_close_frozen_to_creator(&self, escrow: String, assets: DynamicArray<u64>) {
        self._require_forbidden_admin();
        self._require_escrow(escrow);

        let sender = self.escrows.get(escrow).address;
        let mut i = 0u64;
        while i < assets.len() {
            let asset = assets.get(i);
            let (frozen, optedIn) =
                intrinsics::asset_holding_frozen(sender, AssetId(asset));
            puya_sdk::logged_assert!(optedIn && frozen, "errNfrz");

            let creator = AssetId(asset).creator();
            itxn::begin();
            itxn::field_type_enum(TxnType::AssetTransfer);
            itxn::field_sender(sender);
            itxn::field_asset_receiver(creator);
            itxn::field_asset_amount(0);
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_asset_close_to(creator);
            itxn::field_fee(0);
            itxn::submit();
            i += 1;
        }
    }

    #[puya_sdk::method(name = "arc58_deleteEscrow")]
    pub fn arc58_delete_escrow(&self, escrow: String) {
        self._require_forbidden_admin();
        self._require_escrow(escrow);
        self._require_unlocked_escrow(escrow);

        let info = self.escrows.get(escrow);
        let id = info.id;
        let address = info.address;

        let mut boxRefund = escrows_mbr(escrow);
        if self.escrow_refs.exists(escrow) {
            puya_sdk::logged_assert!(
                self.escrow_refs.get(escrow) == 0,
                "errEuse"
            );
            let _ = self.escrow_refs.delete(escrow);
            boxRefund += escrow_refs_mbr(escrow);
        }

        let controlled = self.controlled_address.value();
        itxn::begin();
        itxn::field_type_enum(TxnType::Payment);
        itxn::field_sender(address);
        itxn::field_receiver(controlled);
        itxn::field_close_remainder_to(controlled);
        itxn::field_fee(0);
        itxn::submit();

        if id != 0 {
            let factory = self.escrow_factory.value();
            let mut factoryRefund = NEW_COST_FOR_ARC58;

            let onRecord: bool = common::__puya_client_SelectorEscrowFactoryAbi::exists(factory, address)
                .submit_ret();
            if !onRecord {
                let controlled = self.controlled_address.value();
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_sender(controlled);
                itxn::field_receiver(AppId(factory.0).address());
                itxn::field_amount(ARC58_WALLET_IDS_BY_ACCOUNTS_MBR);
                itxn::field_fee(0);
                itxn::next();
                itxn::field_type_enum(TxnType::ApplicationCall);
                itxn::field_application_id(factory);
                itxn::field_application_args(SELECTOR_ESCROW_FACTORY_REGISTER());
                arg(id);
                itxn::field_fee(0);
                itxn::submit();
                factoryRefund += ARC58_WALLET_IDS_BY_ACCOUNTS_MBR;
            }

            common::__puya_client_SelectorEscrowFactoryAbi::delete(factory, id)
                .submit();
            self._refund_mbr_to_controlled(factoryRefund);
        }

        let _ = self.escrows.delete(escrow);
        self._refund_mbr_to_controlled(boxRefund);
        self._touch_state();
    }

    #[puya_sdk::method(name = "arc58_pluginReclaim")]
    pub fn arc58_plugin_reclaim(
        &self,
        plugin: u64,
        caller: Address,
        escrow: String,
        reclaims: DynamicArray<EscrowReclaim>,
    ) {
        let key = PluginKey {
            plugin,
            caller,
            escrow,
        };

        self._require_plugin(key);
        puya_sdk::logged_assert!(
            self.plugins.box_at(key).field_canReclaim().get(),
            "errForb"
        );
        self._require_escrow(escrow);
        self._require_plugin_caller(key, false);
        let locked = self.escrows.box_at(escrow).field_locked().get();
        self.reclaim(escrow, reclaims, !locked);
    }

    #[puya_sdk::method(name = "arc58_optInEscrow")]
    pub fn arc58_opt_in_escrow(&self, escrow: String, assets: DynamicArray<u64>) {
        self._require_forbidden_admin();
        self._require_escrow(escrow);
        self._require_unlocked_escrow(escrow);
        self.opt_in_escrow(escrow, assets);
    }

    #[puya_sdk::method(name = "arc58_pluginOptInEscrow")]
    pub fn arc58_plugin_opt_in_escrow(
        &self,
        plugin: u64,
        caller: Address,
        escrow: String,
        assets: DynamicArray<u64>,
        mbrPayment: PaymentTransaction,
    ) {
        let key = PluginKey {
            plugin,
            caller,
            escrow,
        };

        self._require_plugin(key);
        self._require_escrow(escrow);
        self._require_unlocked_escrow(escrow);
        self._require_plugin_caller(key, true);

        puya_sdk::logged_assert!(
            mbrPayment.receiver() == self.controlled_address.value()
                && mbrPayment.amount()
                    == global::asset_opt_in_min_balance() * assets.len(),
            "errIpay"
        );

        self.opt_in_escrow(escrow, assets);
    }

    #[puya_sdk::method(name = "arc58_addAllowances")]
    pub fn arc58_add_allowances(
        &self,
        escrow: String,
        allowances: DynamicArray<AddAllowanceInfo>,
    ) {
        self._require_admin();
        self._require_escrow(escrow);
        self._require_unlocked_escrow(escrow);

        self._pay_mbr_from_controlled(allowances_mbr(escrow) * allowances.len());
        self.count_escrow_refs(escrow, allowances.len(), 0);

        let mut i = 0u64;
        while i < allowances.len() {
            let allowance = allowances.get(i);
            let asset = allowance.asset;
            let r#type = allowance.r#type;
            let amount = allowance.amount;
            let max = allowance.max;
            let interval = allowance.interval;
            let useRounds = allowance.useRounds;
            Self::validate_allowance(r#type, interval);
            let key = AllowanceKey { escrow, asset };
            puya_sdk::logged_assert!(
                !self.allowances.exists(key),
                "errEalw"
            );
            let start = if useRounds {
                global::round()
            } else {
                global::latest_timestamp()
            };
            let initialAvailable = if r#type == SPEND_ALLOWANCE_TYPE_DRIP {
                max
            } else {
                0
            };

            self.allowances.set(
                key,
                AllowanceInfo {
                    r#type,
                    spent: initialAvailable,
                    amount,
                    last: start,
                    max,
                    interval,
                    start,
                    useRounds,
                },
            );
            i += 1;
        }

        self._touch_state();
    }

    #[puya_sdk::method(name = "arc58_removeAllowances")]
    pub fn arc58_remove_allowances(&self, escrow: String, assets: DynamicArray<u64>) {
        puya_sdk::logged_assert!(
            self.is_admin() || self.can_revoke(),
            "errOarm"
        );
        if self.escrows.exists(escrow) {
            self._require_unlocked_escrow(escrow);
            self.count_escrow_refs(escrow, 0, assets.len());
        }

        self._refund_mbr_to_controlled(allowances_mbr(escrow) * assets.len());

        let mut i = 0u64;
        while i < assets.len() {
            let key = AllowanceKey {
                escrow,
                asset: assets.get(i),
            };
            self._require_allowance(key);
            let _ = self.allowances.delete(key);
            i += 1;
        }

        self._touch_state();
    }

    #[puya_sdk::method(name = "arc58_addExecutionKey")]
    pub fn arc58_add_execution_key(
        &self,
        lease: FixedBytes<32>,
        groups: DynamicArray<FixedBytes<32>>,
        firstValid: u64,
        lastValid: u64,
    ) {
        self._require_admin();
        puya_sdk::logged_assert!(
            groups.len() > 0 && firstValid <= lastValid,
            "errExnr"
        );
        let leaseKey = lease.as_bytes();
        if !self.executions.exists(leaseKey) {
            self._pay_mbr_from_controlled(executions_mbr(groups.len()));
            self.executions.set(
                leaseKey,
                ExecutionInfo {
                    groups,
                    firstValid,
                    lastValid,
                },
            );
        } else {
            let mut existing = self.executions.get(leaseKey);
            puya_sdk::logged_assert!(
                existing.firstValid == firstValid,
                "errEkfv"
            );
            puya_sdk::logged_assert!(
                existing.lastValid == lastValid,
                "errEklv"
            );
            self._pay_mbr_from_controlled(executions_mbr(groups.len()) - MIN_EXECUTIONS_MBR);
            existing.groups.extend(groups);
            self.executions.set(leaseKey, existing);
        }

        self._touch_state();
    }

    #[puya_sdk::method(name = "arc58_removeExecutionKey")]
    pub fn arc58_remove_execution_key(&self, lease: FixedBytes<32>) {
        let leaseKey = lease.as_bytes();
        self._require_execution(leaseKey);
        let view = self.executions.box_at(leaseKey);
        puya_sdk::logged_assert!(
            self.is_admin() || view.field_lastValid().get() < global::round(),
            "errAdmn"
        );
        self.delete_execution(leaseKey, view.field_groups().len());
        self._touch_state();
    }

    // ------------------------------------------------------------------------
    // Read-only methods
    // ------------------------------------------------------------------------

    #[puya_sdk::method(name = "arc58_getAdmin", readonly)]
    pub fn arc58_get_admin(&self) -> Address {
        self.admin.value()
    }

    #[puya_sdk::method(name = "arc58_getPlugins", readonly)]
    pub fn arc58_get_plugins(&self, keys: DynamicArray<PluginKey>) -> DynamicArray<PluginInfo> {
        let mut result = DynamicArray::<PluginInfo>::new();
        let mut i = 0u64;
        while i < keys.len() {
            let key = keys.get(i);
            if self.plugins.exists(key) {
                result.push(self.plugins.get(key));
            } else {
                result.push(empty_plugin_info());
            }
            i += 1;
        }
        result
    }

    #[puya_sdk::method(name = "arc58_getNamedPlugins", readonly)]
    pub fn arc58_get_named_plugins(
        &self,
        names: DynamicArray<String>,
    ) -> DynamicArray<PluginInfo> {
        let mut result = DynamicArray::<PluginInfo>::new();
        let mut i = 0u64;
        while i < names.len() {
            let name = names.get(i);
            if self.named_plugins.exists(name) {
                let nameKey = self.named_plugins.get(name);
                if self.plugins.exists(nameKey) {
                    result.push(self.plugins.get(nameKey));
                    i += 1;
                    continue;
                }
            }
            result.push(empty_plugin_info());
            i += 1;
        }
        result
    }

    #[puya_sdk::method(name = "arc58_getNamedPluginKey", readonly)]
    pub fn arc58_get_named_plugin_key(&self, name: String) -> PluginKey {
        puya_sdk::logged_assert!(
            self.named_plugins.exists(name),
            "errNplg"
        );
        self.named_plugins.get(name)
    }

    #[puya_sdk::method(name = "arc58_getEscrows", readonly)]
    pub fn arc58_get_escrows(&self, escrows: DynamicArray<String>) -> DynamicArray<EscrowInfo> {
        let mut result = DynamicArray::<EscrowInfo>::new();
        let mut i = 0u64;
        while i < escrows.len() {
            let name = escrows.get(i);
            if self.escrows.exists(name) {
                result.push(self.escrows.get(name));
            } else {
                result.push(empty_escrow_info());
            }
            i += 1;
        }
        result
    }

    #[puya_sdk::method(name = "arc58_getAllowances", readonly)]
    pub fn arc58_get_allowances(
        &self,
        escrow: String,
        assets: DynamicArray<u64>,
    ) -> DynamicArray<AllowanceInfo> {
        let mut result = DynamicArray::<AllowanceInfo>::new();
        let mut i = 0u64;
        while i < assets.len() {
            let key = AllowanceKey {
                escrow,
                asset: assets.get(i),
            };
            if self.allowances.exists(key) {
                result.push(self.allowances.get(key));
            } else {
                result.push(empty_allowance_info());
            }
            i += 1;
        }
        result
    }

    #[puya_sdk::method(name = "arc58_getExecutions", readonly)]
    pub fn arc58_get_executions(
        &self,
        leases: DynamicArray<FixedBytes<32>>,
    ) -> DynamicArray<ExecutionInfo> {
        let mut result = DynamicArray::<ExecutionInfo>::new();
        let mut i = 0u64;
        while i < leases.len() {
            let key = leases.get(i).as_bytes();
            if self.executions.exists(key) {
                result.push(self.executions.get(key));
            } else {
                result.push(empty_execution_info());
            }
            i += 1;
        }
        result
    }

    #[puya_sdk::method(name = "arc58_getDomainKeys", readonly)]
    pub fn arc58_get_domain_keys(
        &self,
        addresses: DynamicArray<Address>,
    ) -> DynamicArray<String> {
        let mut result = DynamicArray::<String>::new();
        let mut i = 0u64;
        while i < addresses.len() {
            let address = addresses.get(i);
            if self.domain_keys.exists(address) {
                result.push(self.domain_keys.get(address));
            } else {
                result.push(String::empty());
            }
            i += 1;
        }
        result
    }
}
