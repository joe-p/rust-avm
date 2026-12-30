//! Port of Akita's `SubscriptionsPlugin` ARC-58 plugin
//! (`smart_contracts/arc58/plugins/subscriptions/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case, unused_variables)]

use avm_sdk::gtxn::Transaction;
use avm_sdk::{
    Address, AppId, Array, BoxRef, Bytes, FixedBytes, GlobalState, OnCompletion, String, TxnType,
    global, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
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

const INIT_DESCRIPTION_SELECTOR: &[u8; 4] = selector!("initDescription(uint64,uint64)void");
const LOAD_DESCRIPTION_SELECTOR: &[u8; 4] = selector!("loadDescription(uint64,uint64,byte[])void");

const SUB_OPT_IN_COST: &[u8; 4] = selector!("optInCost(uint64)uint64");
const SUB_OPT_IN: &[u8; 4] = selector!("optIn(pay,uint64)void");
const SUB_GET_SERVICE_LIST: &[u8; 4] = selector!("getServiceList(address)uint64");
const SUB_NEW_SERVICE_COST: &[u8; 4] = selector!("newServiceCost(uint64,uint64)uint64");
const SUB_NEW_SERVICE: &[u8; 4] = selector!(
    "newService(pay,uint64,uint64,uint64,uint64,uint64,address,string,byte[36],uint8,byte[3],uint64)uint64"
);
const SUB_SET_SERVICE_DESCRIPTION: &[u8; 4] =
    selector!("setServiceDescription(uint64,uint64,byte[])void");
const SUB_ACTIVATE_SERVICE: &[u8; 4] = selector!("activateService()void");
const SUB_UPDATE_SERVICE_TITLE: &[u8; 4] = selector!("updateServiceTitle(uint64,string)void");
const SUB_UPDATE_SERVICE_HIGHLIGHT: &[u8; 4] =
    selector!("updateServiceHighlight(uint64,uint8,byte[3])void");
const SUB_GET_FEATURED_SERVICE: &[u8; 4] = selector!("getFeaturedService(address)uint64");
const SUB_SET_FEATURED_SERVICE: &[u8; 4] = selector!("setFeaturedService(pay,uint64)void");
const SUB_CLEAR_FEATURED_SERVICE: &[u8; 4] = selector!("clearFeaturedService()void");
const SUB_PAUSE_SERVICE: &[u8; 4] = selector!("pauseService(uint64)void");
const SUB_SHUTDOWN_SERVICE: &[u8; 4] = selector!("shutdownService(uint64)void");
const SUB_BLOCK: &[u8; 4] = selector!("block(pay,address)void");
const SUB_UNBLOCK: &[u8; 4] = selector!("unblock(address)void");
const SUB_NEW_SUBSCRIPTION_COST: &[u8; 4] =
    selector!("newSubscriptionCost(address,uint64,uint64,uint64)uint64");
const SUB_GET_SERVICE: &[u8; 4] = selector!(
    "getService(address,uint64)(uint8,uint64,uint64,uint64,uint64,uint64,address,string,string,byte[36],uint8,byte[3])"
);
const SUB_SUBSCRIBE: &[u8; 4] = selector!("subscribe(pay,address,uint64,uint64,uint64,uint64)uint64");
const SUB_SUBSCRIBE_ASA: &[u8; 4] =
    selector!("subscribeAsa(pay,axfer,address,uint64,uint64,uint64,uint64)uint64");
const SUB_GATED_SUBSCRIBE: &[u8; 4] =
    selector!("gatedSubscribe(pay,appl,address,uint64,uint64,uint64,uint64)uint64");
const SUB_GATED_SUBSCRIBE_ASA: &[u8; 4] =
    selector!("gatedSubscribeAsa(pay,axfer,appl,address,uint64,uint64,uint64,uint64)uint64");
const SUB_GATED_TRIGGER_PAYMENT: &[u8; 4] =
    selector!("gatedTriggerPayment(appl,(address,uint64),uint64)void");
const SUB_TRIGGER_PAYMENT: &[u8; 4] = selector!("triggerPayment((address,uint64))void");
const SUB_TRIGGER_GATE_CTX: &[u8; 4] =
    selector!("triggerGateCtx((address,uint64),uint64)(address,uint64,address)");
const SUB_GET_SUBSCRIPTION: &[u8; 4] = selector!(
    "getSubscription((address,uint64))(bool,address,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64,uint64)"
);
const SUB_DEPOSIT: &[u8; 4] = selector!("deposit(pay,uint64)void");
const SUB_DEPOSIT_ASA: &[u8; 4] = selector!("depositAsa(axfer,uint64)void");
const SUB_WITHDRAW: &[u8; 4] = selector!("withdraw(uint64,uint64)void");
const SUB_UNSUBSCRIBE: &[u8; 4] = selector!("unsubscribe(uint64)void");
const SUB_STREAK_CHECK: &[u8; 4] = selector!("streakCheck((address,uint64))void");
const SUB_SET_PASSES: &[u8; 4] = selector!("setPasses(uint64,address[])void");
const GATE_MUST_CHECK_FOR: &[u8; 4] =
    selector!("mustCheckFor((address,uint64,address),uint64,byte[][])void");

#[avm_sdk::contract]
pub struct SubscriptionsPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key = "d")]
    description: BoxRef,
}

#[avm_sdk::contract]
impl SubscriptionsPlugin {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, akitaDAO: u64, version: String) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn optIn(&self, wallet: u64, rekeyBack: bool, asset: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_OPT_IN_COST);
        app_arg(asset);
        submit();
        let cost: u64 = abi_return::<u64>();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, cost, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_OPT_IN);
        app_arg(asset);
        submit();
    }

    #[avm_sdk::method]
    pub fn initDescription(&self, wallet: u64, size: u64) {
        avm_sdk::logged_assert!(size <= MAX_DESCRIPTION_LENGTH, "errBdln");
        if !self.description.exists() {
            self.description.create(size);
        } else {
            self.description.resize(size);
        }
    }

    #[avm_sdk::method]
    pub fn loadDescription(&self, wallet: u64, offset: u64, data: Bytes) {
        avm_sdk::logged_assert!(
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
            && txn.app_args(0) == Bytes::from_slice(INIT_DESCRIPTION_SELECTOR)
            && txn.sender() == tx::sender();
        avm_sdk::logged_assert!(valid, "errIcor");
        avm_sdk::logged_assert!(self.description.exists(), "errDnit");

        self.description.replace(offset, data);
    }

    #[avm_sdk::method]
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
            && txn.app_args(0) == Bytes::from_slice(LOAD_DESCRIPTION_SELECTOR);
        avm_sdk::logged_assert!(valid, "errIcor");

        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_GET_SERVICE_LIST);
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
        app_selector(SUB_NEW_SERVICE_COST);
        app_arg(asset);
        app_arg(hint);
        submit();
        let cost: u64 = abi_return::<u64>();

        begin_payment(Some(sender), appAddr, cost, None);
        next_app_call(Some(sender), appId, None);
        app_selector(SUB_NEW_SERVICE);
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
            app_selector(SUB_SET_SERVICE_DESCRIPTION);
            app_arg(serviceId);
            app_arg(0u64);
            app_arg(chunk);

            let rest = self
                .description
                .extract(MAX_LOAD_DESCRIPTION_CHUNK_SIZE, size - MAX_LOAD_DESCRIPTION_CHUNK_SIZE);
            next_app_call(Some(sender), appId, None);
            app_selector(SUB_SET_SERVICE_DESCRIPTION);
            app_arg(serviceId);
            app_arg(MAX_LOAD_DESCRIPTION_CHUNK_SIZE);
            app_arg(rest);
        } else {
            let chunk = self.description.extract(0, size);
            next_app_call(Some(sender), appId, None);
            app_selector(SUB_SET_SERVICE_DESCRIPTION);
            app_arg(serviceId);
            app_arg(0u64);
            app_arg(chunk);
        }

        next_app_call(Some(sender), appId, None);
        app_selector(SUB_ACTIVATE_SERVICE);
        submit();

        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_GET_SERVICE_LIST);
        app_arg(sender);
        submit();
        let id: u64 = abi_return::<u64>();
        id - 1
    }

    #[avm_sdk::method]
    pub fn updateServiceTitle(&self, wallet: u64, rekeyBack: bool, id: u64, title: String) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UPDATE_SERVICE_TITLE);
        app_arg(id);
        app_arg(title);
        submit();
    }

    #[avm_sdk::method]
    pub fn updateServiceHighlight(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UPDATE_SERVICE_HIGHLIGHT);
        app_arg(id);
        app_arg(highlightMessage);
        app_arg(highlightColor);
        submit();
    }

    #[avm_sdk::method]
    pub fn setFeaturedService(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_GET_FEATURED_SERVICE);
        app_arg(sender);
        submit();
        let current: u64 = abi_return::<u64>();

        let cost = if current == 0 { FEATURED_SERVICE_MBR } else { 0 };
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, cost, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SET_FEATURED_SERVICE);
        app_arg(id);
        submit();
    }

    #[avm_sdk::method]
    pub fn clearFeaturedService(&self, wallet: u64, rekeyBack: bool) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_CLEAR_FEATURED_SERVICE);
        submit();
    }

    #[avm_sdk::method]
    pub fn setServiceDescription(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        offset: u64,
        data: Bytes,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SET_SERVICE_DESCRIPTION);
        app_arg(id);
        app_arg(offset);
        app_arg(data);
        submit();
    }

    #[avm_sdk::method]
    pub fn pauseService(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_PAUSE_SERVICE);
        app_arg(id);
        submit();
    }

    #[avm_sdk::method]
    pub fn shutdownService(&self, wallet: u64, rekeyBack: bool, index: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SHUTDOWN_SERVICE);
        app_arg(index);
        submit();
    }

    #[avm_sdk::method]
    pub fn block(&self, wallet: u64, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_payment(Some(sender), appAddr, BLOCKS_MBR, None);
        next_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_BLOCK);
        app_arg(address);
        submit();
    }

    #[avm_sdk::method]
    pub fn unblock(&self, wallet: u64, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UNBLOCK);
        app_arg(address);
        submit();
    }

    #[avm_sdk::method]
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
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_NEW_SUBSCRIPTION_COST);
        app_arg(recipient);
        app_arg(asset);
        app_arg(index);
        app_arg(hint);
        submit();
        let subscriptionCost: u64 = abi_return::<u64>();

        let isAsa = asset != 0;
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if args.len() > 0 {
            let gate = get_akita_app_list(self.akitaDAO.get()).gate;
            begin_app_call(Some(sender), appId, None);
            app_selector(SUB_GET_SERVICE);
            app_arg(recipient);
            app_arg(index);
            submit();
            let service: ServiceTuple = abi_return::<ServiceTuple>();
            let gateID = service.5;

            let ctx = gate_ctx(plugin_principal_of(self.akitaDAO.get(), wallet));

            if isAsa {
                begin_payment(Some(sender), appAddr, subscriptionCost, None);
                next_asset_transfer(Some(sender), asset, appAddr, amount, None);
                next_app_call(Some(sender), gate, None);
                app_selector(GATE_MUST_CHECK_FOR);
                app_arg(ctx);
                app_arg(gateID);
                app_arg(args);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_GATED_SUBSCRIBE_ASA);
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            } else {
                begin_payment(Some(sender), appAddr, amount + subscriptionCost, None);
                next_app_call(Some(sender), gate, None);
                app_selector(GATE_MUST_CHECK_FOR);
                app_arg(ctx);
                app_arg(gateID);
                app_arg(args);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_GATED_SUBSCRIBE);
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
                app_selector(SUB_SUBSCRIBE_ASA);
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            } else {
                begin_payment(Some(sender), appAddr, amount + subscriptionCost, None);
                next_app_call(Some(sender), appId, Some(rekeyTo));
                app_selector(SUB_SUBSCRIBE);
                app_arg(recipient);
                app_arg(amount);
                app_arg(interval);
                app_arg(index);
                app_arg(hint);
                submit();
            }
        }
    }

    #[avm_sdk::method]
    pub fn triggerPayment(
        &self,
        wallet: u64,
        rekeyBack: bool,
        address: Address,
        id: u64,
        args: GateArgs,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let key = SubscriptionKey { address, id };
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if args.len() > 0 {
            let gate = get_akita_app_list(self.akitaDAO.get()).gate;
            let hint = wallet;

            begin_app_call(Some(sender), appId, None);
            app_selector(SUB_TRIGGER_GATE_CTX);
            app_arg(key);
            app_arg(hint);
            submit();
            let ctx: (Address, u64, Address) = abi_return::<(Address, u64, Address)>();

            begin_app_call(Some(sender), appId, None);
            app_selector(SUB_GET_SUBSCRIPTION);
            app_arg(key);
            submit();
            let sub: SubscriptionInfoTuple = abi_return::<SubscriptionInfoTuple>();
            let gateID = sub.7;

            begin_app_call(Some(sender), gate, None);
            app_selector(GATE_MUST_CHECK_FOR);
            app_arg(ctx);
            app_arg(gateID);
            app_arg(args);

            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_GATED_TRIGGER_PAYMENT);
            app_arg(key);
            app_arg(hint);
            submit();
        } else {
            begin_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_TRIGGER_PAYMENT);
            app_arg(key);
            submit();
        }
    }

    #[avm_sdk::method]
    pub fn fundTriggerPayment(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();
        let key = SubscriptionKey {
            address: sender,
            id,
        };

        begin_app_call(Some(sender), appId, None);
        app_selector(SUB_GET_SUBSCRIPTION);
        app_arg(key);
        submit();
        let sub: SubscriptionInfoTuple = abi_return::<SubscriptionInfoTuple>();

        avm_sdk::logged_assert!(sub.0, "errUdne");
        let latest = global::latest_timestamp();
        let latestWindowStart = latest - ((latest - sub.3) % sub.5);
        avm_sdk::logged_assert!(sub.8 < latestWindowStart, "errCtrg");

        let fundAmount = if sub.4 > sub.10 { sub.4 - sub.10 } else { 0 };
        avm_sdk::logged_assert!(fundAmount > 0, "errCtrg");

        let rekeyTo = rekey_address(rekeyBack, wallet);
        if sub.6 == 0 {
            begin_payment(Some(sender), appAddr, fundAmount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT);
            app_arg(id);
            submit();
        } else {
            begin_asset_transfer(Some(sender), sub.6, appAddr, fundAmount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT_ASA);
            app_arg(id);
            submit();
        }
    }

    #[avm_sdk::method]
    pub fn deposit(&self, wallet: u64, rekeyBack: bool, asset: u64, id: u64, amount: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let appAddr = AppId(appId).address();
        let rekeyTo = rekey_address(rekeyBack, wallet);

        if asset == 0 {
            begin_payment(Some(sender), appAddr, amount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT);
            app_arg(id);
            submit();
        } else {
            begin_asset_transfer(Some(sender), asset, appAddr, amount, None);
            next_app_call(Some(sender), appId, Some(rekeyTo));
            app_selector(SUB_DEPOSIT_ASA);
            app_arg(id);
            submit();
        }
    }

    #[avm_sdk::method]
    pub fn withdraw(&self, wallet: u64, rekeyBack: bool, id: u64, amount: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_WITHDRAW);
        app_arg(id);
        app_arg(amount);
        submit();
    }

    #[avm_sdk::method]
    pub fn unsubscribe(&self, wallet: u64, rekeyBack: bool, id: u64) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_UNSUBSCRIBE);
        app_arg(id);
        submit();
    }

    #[avm_sdk::method]
    pub fn streakCheck(&self, wallet: u64, rekeyBack: bool, key: SubscriptionKey) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_STREAK_CHECK);
        app_arg(key);
        submit();
    }

    #[avm_sdk::method]
    pub fn setPasses(
        &self,
        wallet: u64,
        rekeyBack: bool,
        id: u64,
        addresses: Array<Address>,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let appId = get_akita_app_list(self.akitaDAO.get()).subscriptions;
        let rekeyTo = rekey_address(rekeyBack, wallet);
        begin_app_call(Some(sender), appId, Some(rekeyTo));
        app_selector(SUB_SET_PASSES);
        app_arg(id);
        app_arg(addresses);
        submit();
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        require_akita_dao_wallet(self.akitaDAO.get());
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
