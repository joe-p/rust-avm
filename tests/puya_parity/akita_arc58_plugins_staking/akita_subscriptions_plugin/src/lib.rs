//! Port of Akita's `SubscriptionsPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/subscriptions/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case, unused_variables)]

use puya_sdk::gtxn::Transaction;
use puya_sdk::{
    Address,
    AppId,
    Array,
    BoxRef,
    Bytes,
    FixedBytes,
    OnCompletion,
    String,
    TxnType,
    global,
    selector,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

type GateArgs = Array<Bytes>;
type ServiceTuple = (
    u8,
    u64,
    u64,
    u64,
    u64,
    u64,
    Address,
    String,
    String,
    FixedBytes<36>,
    u8,
    FixedBytes<3>,
);
type SubscriptionInfoTuple = (
    bool,
    Address,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
);

#[inline(always)]
#[allow(non_snake_case)]
fn INIT_DESCRIPTION_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaSubscriptionsPluginAbiMarker as AkitaSubscriptionsPluginAbi>::init_description)
}
#[inline(always)]
#[allow(non_snake_case)]
fn LOAD_DESCRIPTION_SELECTOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AkitaSubscriptionsPluginAbiMarker as AkitaSubscriptionsPluginAbi>::load_description)
}

#[inline(always)]
#[allow(non_snake_case)]
fn SUB_OPT_IN_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::opt_in_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GET_SERVICE_LIST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::get_service_list)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_NEW_SERVICE_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::new_service_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_NEW_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::new_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_SET_SERVICE_DESCRIPTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::set_service_description)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_ACTIVATE_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::activate_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_UPDATE_SERVICE_TITLE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::update_service_title)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_UPDATE_SERVICE_HIGHLIGHT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::update_service_highlight)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GET_FEATURED_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::get_featured_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_SET_FEATURED_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::set_featured_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_CLEAR_FEATURED_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::clear_featured_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_PAUSE_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::pause_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_SHUTDOWN_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::shutdown_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_BLOCK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::block)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_UNBLOCK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::unblock)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_NEW_SUBSCRIPTION_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::new_subscription_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GET_SERVICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::get_service)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_SUBSCRIBE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::subscribe)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_SUBSCRIBE_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::subscribe_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GATED_SUBSCRIBE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::gated_subscribe)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GATED_SUBSCRIBE_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::gated_subscribe_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GATED_TRIGGER_PAYMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::gated_trigger_payment)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_TRIGGER_PAYMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::trigger_payment)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_TRIGGER_GATE_CTX() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::trigger_gate_ctx)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_GET_SUBSCRIPTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::get_subscription)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_DEPOSIT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::deposit)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_DEPOSIT_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::deposit_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_WITHDRAW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::withdraw)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_UNSUBSCRIBE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::unsubscribe)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_STREAK_CHECK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::streak_check)
}
#[inline(always)]
#[allow(non_snake_case)]
fn SUB_SET_PASSES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<SubAbiMarker as SubAbi>::set_passes)
}
#[inline(always)]
#[allow(non_snake_case)]
fn GATE_MUST_CHECK_FOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check_for)
}

#[puya_sdk::contract]
pub struct SubscriptionsPlugin {
    #[state(key = "d")]
    description: BoxRef,
}

impl AkitaBaseState for SubscriptionsPlugin {}

#[puya_sdk::contract]
impl SubscriptionsPlugin {
    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, akitaDAO: u64, version: String) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    pub fn optIn(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_OPT_IN_COST());
        app_arg(asset);
        submit();
        let cost: u64 = abi_return::<u64>();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, cost, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_OPT_IN());
        app_arg(asset);
        submit();
    }

    #[puya_sdk::method]
    pub fn initDescription(&self, wallet: u64, size: u64) {
        puya_sdk::logged_assert!(size <= MAX_DESCRIPTION_LENGTH, "errBdln");
        if !self.description.exists() {
            self.description.create(size);
        } else {
            self.description.resize(size);
        }
    }

    #[puya_sdk::method]
    pub fn loadDescription(&self, wallet: u64, offset: u64, data: Bytes) {
        puya_sdk::logged_assert!(
            offset + data.len() <= MAX_DESCRIPTION_LENGTH,
            "errBdln"
        );
        let expectedPreviousCalls = offset / MAX_LOAD_DESCRIPTION_CHUNK_SIZE;
        let txn = Transaction::from_group_index(
            tx::group_index() - expectedPreviousCalls - 1,
        );
        let valid = txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id().0 == global::current_application_id().0
            && txn.num_app_args() == 3
            && txn.on_completion() == OnCompletion::NoOp as u64
            && txn.app_args(0) == INIT_DESCRIPTION_SELECTOR()
            && txn.sender() == tx::sender();
        puya_sdk::logged_assert!(valid, "errIcor");
        puya_sdk::logged_assert!(self.description.exists(), "errDnit");

        self.description.replace(offset, data);
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn newService(
        &self,
        wallet: u64,
        rekeyBack: bool,
        interval: u64,
        asset: u64,
        amount: u64,
        passes: u64,
        gate: u64,
        payoutAddress: Address,
        title: String,
        bannerImage: FixedBytes<36>,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);

        let txn = Transaction::from_group_index(tx::group_index() - 1);
        let valid = tx::group_index() > 2
            && txn.type_enum() == TxnType::ApplicationCall as u64
            && txn.application_id().0 == global::current_application_id().0
            && txn.num_app_args() == 4
            && txn.on_completion() == OnCompletion::NoOp as u64
            && txn.app_args(0) == LOAD_DESCRIPTION_SELECTOR();
        puya_sdk::logged_assert!(valid, "errIcor");

        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_GET_SERVICE_LIST());
        app_arg(sender);
        submit();
        let currentServiceList: u64 = abi_return::<u64>();
        let serviceId: u64 = if currentServiceList == 0 {
            1
        } else {
            currentServiceList
        };

        let hint = wallet;
        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_NEW_SERVICE_COST());
        app_arg(asset);
        app_arg(hint);
        submit();
        let cost: u64 = abi_return::<u64>();

        begin_payment(Some(sender), appAddr, cost, None);
        next_app_call(Some(sender), appId, None);
        app_selector(SUB_NEW_SERVICE());
        app_arg(interval);
        app_arg(asset);
        app_arg(amount);
        app_arg(passes);
        app_arg(gate);
        app_arg(payoutAddress);
        app_arg(title);
        app_arg(bannerImage);
        app_arg(highlightMessage);
        app_arg(highlightColor);
        app_arg(hint);

        let size = self.description.length();
        if size > MAX_LOAD_DESCRIPTION_CHUNK_SIZE {
            let chunk = self.description.extract(0, MAX_LOAD_DESCRIPTION_CHUNK_SIZE);
            next_app_call(Some(sender), appId, None);
            app_selector(SUB_SET_SERVICE_DESCRIPTION());
            app_arg(serviceId);
            app_arg(0u64);
            app_arg(chunk);

            let rest = self
                .description
                .extract(MAX_LOAD_DESCRIPTION_CHUNK_SIZE, size - MAX_LOAD_DESCRIPTION_CHUNK_SIZE);
            next_app_call(Some(sender), appId, None);
            app_selector(SUB_SET_SERVICE_DESCRIPTION());
            app_arg(serviceId);
            app_arg(MAX_LOAD_DESCRIPTION_CHUNK_SIZE);
            app_arg(rest);
        } else {
            let chunk = self.description.extract(0, size);
            next_app_call(Some(sender), appId, None);
            app_selector(SUB_SET_SERVICE_DESCRIPTION());
            app_arg(serviceId);
            app_arg(0u64);
            app_arg(chunk);
        }

        next_app_call(Some(sender), appId, None);
        app_selector(SUB_ACTIVATE_SERVICE());
        submit();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_GET_SERVICE_LIST());
        app_arg(sender);
        submit();
        let id: u64 = abi_return::<u64>();
        id - 1
    }

    #[puya_sdk::method]
    pub fn updateServiceTitle(&self, wallet: u64, rekeyBack: bool, id: u64, title: String) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UPDATE_SERVICE_TITLE());
        app_arg(id);
        app_arg(title);
        submit();
    }

    #[puya_sdk::method]
    pub fn updateServiceHighlight(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UPDATE_SERVICE_HIGHLIGHT());
        app_arg(id);
        app_arg(highlightMessage);
        app_arg(highlightColor);
        submit();
    }

    #[puya_sdk::method]
    pub fn setFeaturedService(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_GET_FEATURED_SERVICE());
        app_arg(sender);
        submit();
        let current: u64 = abi_return::<u64>();

        let cost = if current == 0 { FEATURED_SERVICE_MBR } else { 0 };
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, cost, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SET_FEATURED_SERVICE());
        app_arg(id);
        submit();
    }

    #[puya_sdk::method]
    pub fn clearFeaturedService(&self, wallet: u64, rekeyBack: bool) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_CLEAR_FEATURED_SERVICE());
        submit();
    }

    #[puya_sdk::method]
    pub fn setServiceDescription(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        offset: u64,
        data: Bytes,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SET_SERVICE_DESCRIPTION());
        app_arg(id);
        app_arg(offset);
        app_arg(data);
        submit();
    }

    #[puya_sdk::method]
    pub fn pauseService(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_PAUSE_SERVICE());
        app_arg(id);
        submit();
    }

    #[puya_sdk::method]
    pub fn shutdownService(&self, wallet: u64, rekeyBack: bool, index: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SHUTDOWN_SERVICE());
        app_arg(index);
        submit();
    }

    #[puya_sdk::method]
    pub fn block(&self, wallet: u64, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, BLOCKS_MBR, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_BLOCK());
        app_arg(address);
        submit();
    }

    #[puya_sdk::method]
    pub fn unblock(&self, wallet: u64, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UNBLOCK());
        app_arg(address);
        submit();
    }

    #[puya_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn subscribe(
        &self,
        wallet: u64,
        rekeyBack: bool,
        asset: u64,
        recipient: Address,
        amount: u64,
        interval: u64,
        index: u64,
        args: GateArgs,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let hint = wallet;
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_NEW_SUBSCRIPTION_COST());
        app_arg(recipient);
        app_arg(asset);
        app_arg(index);
        app_arg(hint);
        submit();
        let subscriptionCost: u64 = abi_return::<u64>();

        let isAsa = asset != 0;
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if args.len() > 0 {
            let gate = get_akita_app_list(self.akita_dao().get()).gate;
            begin_app_call(Some(sender), appId, None);
            app_selector(SUB_GET_SERVICE());
            app_arg(recipient);
            app_arg(index);
            submit();
            let service: ServiceTuple = abi_return::<ServiceTuple>();
            let gateID = service.5;

            let ctx = gate_ctx(plugin_principal_of(self.akita_dao().get(), wallet));

            if isAsa {
                begin_payment(Some(sender), appAddr, subscriptionCost, None);
                next_asset_transfer(Some(sender), asset, appAddr, amount, None);
                next_app_call(Some(sender), gate, None);
                app_selector(GATE_MUST_CHECK_FOR());
                app_arg(ctx);
                app_arg(gateID);
                app_arg(args);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_GATED_SUBSCRIBE_ASA());
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            } else {
                begin_payment(Some(sender), appAddr, amount + subscriptionCost, None);
                next_app_call(Some(sender), gate, None);
                app_selector(GATE_MUST_CHECK_FOR());
                app_arg(ctx);
                app_arg(gateID);
                app_arg(args);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_GATED_SUBSCRIBE());
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            }
        } else {
            if isAsa {
                begin_payment(Some(sender), appAddr, subscriptionCost, None);
                next_asset_transfer(Some(sender), asset, appAddr, amount, None);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_SUBSCRIBE_ASA());
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            } else {
                begin_payment(Some(sender), appAddr, amount + subscriptionCost, None);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_SUBSCRIBE());
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            }
        }
    }

    #[puya_sdk::method]
    pub fn triggerPayment(
        &self,
        wallet: u64,
        rekeyBack: bool,
        address: Address,
        id: u64,
        args: GateArgs,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let key = SubscriptionKey { address, id };
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if args.len() > 0 {
            let gate = get_akita_app_list(self.akita_dao().get()).gate;
            let hint = wallet;

            begin_app_call(Some(sender), appId, None);
            app_selector(SUB_TRIGGER_GATE_CTX());
            app_arg(key);
            app_arg(hint);
            submit();
            let ctx: (Address, u64, Address) = abi_return::<(Address, u64, Address)>();

            begin_app_call(Some(sender), appId, None);
            app_selector(SUB_GET_SUBSCRIPTION());
            app_arg(key);
            submit();
            let sub: SubscriptionInfoTuple = abi_return::<SubscriptionInfoTuple>();
            let gateID = sub.7;

            begin_app_call(Some(sender), gate, None);
            app_selector(GATE_MUST_CHECK_FOR());
            app_arg(ctx);
            app_arg(gateID);
            app_arg(args);

            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_GATED_TRIGGER_PAYMENT());
            app_arg(key);
            app_arg(hint);
            submit();
        } else {
            begin_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_TRIGGER_PAYMENT());
            app_arg(key);
            submit();
        }
    }

    #[puya_sdk::method]
    pub fn fundTriggerPayment(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();
        let key = SubscriptionKey {
            address: sender,
            id,
        };

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_GET_SUBSCRIPTION());
        app_arg(key);
        submit();
        let sub: SubscriptionInfoTuple = abi_return::<SubscriptionInfoTuple>();

        puya_sdk::logged_assert!(sub.0, "errUdne");
        let latest = global::latest_timestamp();
        let latestWindowStart = latest - ((latest - sub.3) % sub.5);
        puya_sdk::logged_assert!(sub.8 < latestWindowStart, "errCtrg");

        let fundAmount = if sub.4 > sub.10 { sub.4 - sub.10 } else { 0 };
        puya_sdk::logged_assert!(fundAmount > 0, "errCtrg");

        let rekeyTo = rekey_address(rekeyBack, wallet);
        if sub.6 == 0 {
            begin_payment(Some(sender), appAddr, fundAmount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT());
            app_arg(id);
            submit();
        } else {
            begin_asset_transfer(Some(sender), sub.6, appAddr, fundAmount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT_ASA());
            app_arg(id);
            submit();
        }
    }

    #[puya_sdk::method]
    pub fn deposit(&self, wallet: u64, rekeyBack: bool, asset: u64, id: u64, amount: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if asset == 0 {
            begin_payment(Some(sender), appAddr, amount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT());
            app_arg(id);
            submit();
        } else {
            begin_asset_transfer(Some(sender), asset, appAddr, amount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT_ASA());
            app_arg(id);
            submit();
        }
    }

    #[puya_sdk::method]
    pub fn withdraw(&self, wallet: u64, rekeyBack: bool, id: u64, amount: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_WITHDRAW());
        app_arg(id);
        app_arg(amount);
        submit();
    }

    #[puya_sdk::method]
    pub fn unsubscribe(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UNSUBSCRIBE());
        app_arg(id);
        submit();
    }

    #[puya_sdk::method]
    pub fn streakCheck(&self, wallet: u64, rekeyBack: bool, key: SubscriptionKey) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_STREAK_CHECK());
        app_arg(key);
        submit();
    }

    #[puya_sdk::method]
    pub fn setPasses(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        addresses: Array<Address>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akita_dao().get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SET_PASSES());
        app_arg(id);
        app_arg(addresses);
        submit();
    }

}

impl AkitaBase for SubscriptionsPlugin {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaSubscriptionsPluginAbi {
    #[puya_sdk::method(name = "initDescription")]
    fn init_description(&self, arg0: u64, arg1: u64);
    #[puya_sdk::method(name = "loadDescription")]
    fn load_description(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Bytes);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaSubscriptionsPluginAbiMarker;
impl AkitaSubscriptionsPluginAbi for AkitaSubscriptionsPluginAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GateAbi {
    #[puya_sdk::method(name = "mustCheckFor")]
    fn must_check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
}

#[allow(dead_code, non_camel_case_types)]
struct GateAbiMarker;
impl GateAbi for GateAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait SubAbi {
    #[puya_sdk::method(name = "optInCost")]
    fn opt_in_cost(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "getServiceList")]
    fn get_service_list(&self, arg0: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "newServiceCost")]
    fn new_service_cost(&self, arg0: u64, arg1: u64) -> u64;
    #[puya_sdk::method(name = "newService")]
    fn new_service(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: puya_sdk::Address, arg7: puya_sdk::String, arg8: puya_sdk::FixedBytes<36>, arg9: u8, arg10: puya_sdk::FixedBytes<3>, arg11: u64) -> u64;
    #[puya_sdk::method(name = "setServiceDescription")]
    fn set_service_description(&self, arg0: u64, arg1: u64, arg2: puya_sdk::Bytes);
    #[puya_sdk::method(name = "activateService")]
    fn activate_service(&self);
    #[puya_sdk::method(name = "updateServiceTitle")]
    fn update_service_title(&self, arg0: u64, arg1: puya_sdk::String);
    #[puya_sdk::method(name = "updateServiceHighlight")]
    fn update_service_highlight(&self, arg0: u64, arg1: u8, arg2: puya_sdk::FixedBytes<3>);
    #[puya_sdk::method(name = "getFeaturedService")]
    fn get_featured_service(&self, arg0: puya_sdk::Address) -> u64;
    #[puya_sdk::method(name = "setFeaturedService")]
    fn set_featured_service(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "clearFeaturedService")]
    fn clear_featured_service(&self);
    #[puya_sdk::method(name = "pauseService")]
    fn pause_service(&self, arg0: u64);
    #[puya_sdk::method(name = "shutdownService")]
    fn shutdown_service(&self, arg0: u64);
    #[puya_sdk::method(name = "block")]
    fn block(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address);
    #[puya_sdk::method(name = "unblock")]
    fn unblock(&self, arg0: puya_sdk::Address);
    #[puya_sdk::method(name = "newSubscriptionCost")]
    fn new_subscription_cost(&self, arg0: puya_sdk::Address, arg1: u64, arg2: u64, arg3: u64) -> u64;
    #[puya_sdk::method(name = "getService")]
    fn get_service(&self, arg0: puya_sdk::Address, arg1: u64) -> (u8, u64, u64, u64, u64, u64, puya_sdk::Address, puya_sdk::String, puya_sdk::String, puya_sdk::FixedBytes<36>, u8, puya_sdk::FixedBytes<3>);
    #[puya_sdk::method(name = "subscribe")]
    fn subscribe(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> u64;
    #[puya_sdk::method(name = "subscribeAsa")]
    fn subscribe_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::Address, arg3: u64, arg4: u64, arg5: u64, arg6: u64) -> u64;
    #[puya_sdk::method(name = "gatedSubscribe")]
    fn gated_subscribe(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: puya_sdk::Address, arg3: u64, arg4: u64, arg5: u64, arg6: u64) -> u64;
    #[puya_sdk::method(name = "gatedSubscribeAsa")]
    fn gated_subscribe_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::gtxn::AppCallTxn, arg3: puya_sdk::Address, arg4: u64, arg5: u64, arg6: u64, arg7: u64) -> u64;
    #[puya_sdk::method(name = "gatedTriggerPayment")]
    fn gated_trigger_payment(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: (puya_sdk::Address, u64), arg2: u64);
    #[puya_sdk::method(name = "triggerPayment")]
    fn trigger_payment(&self, arg0: (puya_sdk::Address, u64));
    #[puya_sdk::method(name = "triggerGateCtx")]
    fn trigger_gate_ctx(&self, arg0: (puya_sdk::Address, u64), arg1: u64) -> (puya_sdk::Address, u64, puya_sdk::Address);
    #[puya_sdk::method(name = "getSubscription")]
    fn get_subscription(&self, arg0: (puya_sdk::Address, u64)) -> (bool, puya_sdk::Address, u64, u64, u64, u64, u64, u64, u64, u64, u64);
    #[puya_sdk::method(name = "deposit")]
    fn deposit(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "depositAsa")]
    fn deposit_asa(&self, arg0: puya_sdk::gtxn::AssetTransferTxn, arg1: u64);
    #[puya_sdk::method(name = "withdraw")]
    fn withdraw(&self, arg0: u64, arg1: u64);
    #[puya_sdk::method(name = "unsubscribe")]
    fn unsubscribe(&self, arg0: u64);
    #[puya_sdk::method(name = "streakCheck")]
    fn streak_check(&self, arg0: (puya_sdk::Address, u64));
    #[puya_sdk::method(name = "setPasses")]
    fn set_passes(&self, arg0: u64, arg1: puya_sdk::DynamicArray<puya_sdk::Address>);
}

#[allow(dead_code, non_camel_case_types)]
struct SubAbiMarker;
impl SubAbi for SubAbiMarker {}

