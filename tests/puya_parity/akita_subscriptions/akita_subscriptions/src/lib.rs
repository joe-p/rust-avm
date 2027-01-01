//! Port of Akita `Subscriptions`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/subscriptions/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiPayment};
use puya_sdk::gtxn::{AppCallTxn, AssetTransferTxn, PaymentTxn, TransactionBase};
use puya_sdk::{
    Address,
    AppId,
    Array,
    AssetId,
    Bytes,
    FixedBytes,
    GlobalState,
    OnCompletion,
    String,
    TxnType,
    global,
    gtxn,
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

#[puya_sdk::contract(
    name = "Subscriptions",
    state_totals(global_bytes = 56, global_uints = 8)
)]
pub struct Subscriptions {
    #[state(name = "passesRepricedAt")]
    passes_repriced_at: GlobalState<u64>,

    #[state(key_prefix = "s")]
    subscriptions: puya_sdk::BoxMap<SubscriptionKey, SubscriptionInfo>,
    #[state(key_prefix = "l")]
    subscriptionslist: puya_sdk::BoxMap<Address, u64>,
    #[state(key_prefix = "o")]
    services: puya_sdk::BoxMap<ServicesKey, Service>,
    #[state(key_prefix = "m")]
    serviceslist: puya_sdk::BoxMap<Address, u64>,
    #[state(key_prefix = "b")]
    blocks: puya_sdk::BoxMap<BlockListKey, Bytes>,
    #[state(key_prefix = "p")]
    passes: puya_sdk::BoxMap<SubscriptionKey, Array<Address>>,
    #[state(key_prefix = "i")]
    principals: puya_sdk::BoxMap<SubscriptionKey, SubscriptionPrincipal>,
    #[state(key_prefix = "f")]
    featured: puya_sdk::BoxMap<Address, u64>,
}

impl FeeGeneratorState for Subscriptions {}

#[puya_sdk::contract(
    name = "Subscriptions",
)]
impl Subscriptions {
    // --- Private helpers --------------------------------------------------------------------

    fn mbr(&self) -> MbrData {
        subscriptions_mbr()
    }

    fn getLatestWindowStart(&self, startDate: u64, interval: u64) -> u64 {
        let latest = global::latest_timestamp();
        latest - ((latest - startDate) % interval)
    }

    fn getBlockKey(&self, address: Address, blocked: Address) -> BlockListKey {
        BlockListKey {
            address: FixedBytes::<16>::from_bytes(address.as_bytes().extract(0, 16)),
            blocked: FixedBytes::<16>::from_bytes(blocked.as_bytes().extract(0, 16)),
        }
    }

    fn getPreviousWindowStart(&self, currentWindowStart: u64, interval: u64) -> u64 {
        if currentWindowStart >= interval {
            currentWindowStart - interval
        } else {
            0
        }
    }

    fn incrementStreakOnPayment(&self, key: SubscriptionKey) {
        let sub = self.subscriptions.box_at(key);
        let startDate = sub.field_startDate().get();
        let interval = sub.field_interval().get();
        let lastPayment = sub.field_lastPayment().get();
        let current_window_start = self.getLatestWindowStart(startDate, interval);
        let last_window_start = self.getPreviousWindowStart(current_window_start, interval);
        if lastPayment < last_window_start {
            sub.field_streak().set(1);
            return;
        }
        if lastPayment < current_window_start {
            sub.field_streak().set(sub.field_streak().get() + 1);
        }
    }

    fn passesCharged(&self, startDate: u64) -> u64 {
        if self.passes_repriced_at.exists() && startDate < self.passes_repriced_at.value() {
            LEGACY_PASSES_MBR
        } else {
            self.mbr().passes
        }
    }

    fn ensurePassesRepriced(&self) {
        if !self.passes_repriced_at.exists() {
            self.passes_repriced_at.set(global::latest_timestamp());
        }
    }

    fn getAmounts(&self, amount: u64) -> Amounts {
        let dao = self.akita_dao().value();
        let payment_percentage = subscription_payment_percentage(dao);
        let mut akita_fee: u64 = 0;
        if payment_percentage > 0 {
            akita_fee = calc_percent(amount, payment_percentage);
            if akita_fee == 0 && amount > 0 {
                akita_fee = 2;
            }
        }
        let trigger_percentage = subscription_trigger_percentage(dao);
        let mut trigger_fee: u64 = 0;
        if trigger_percentage > 0 {
            trigger_fee = calc_percent(amount, trigger_percentage);
            if trigger_fee == 0 && amount > 0 {
                trigger_fee = 1;
            }
        }
        let left_over = amount - (akita_fee + trigger_fee);
        Amounts {
            akitaFee: akita_fee,
            triggerFee: trigger_fee,
            leftOver: left_over,
        }
    }

    fn newServiceID(&self, address: Address) -> u64 {
        let id: u64 = if self.serviceslist.exists(address) {
            self.serviceslist.get(address)
        } else {
            1
        };
        self.serviceslist.set(address, id + 1);
        id
    }

    fn newSubscriptionID(&self, address: Address) -> u64 {
        let id: u64 = if self.subscriptionslist.exists(address) {
            self.subscriptionslist.get(address)
        } else {
            1
        };
        self.subscriptionslist.set(address, id + 1);
        id
    }

    fn createSubscription(
        &self,
        payment: PaymentTxn,
        asa: bool,
        xfer: u64,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        referrer: Address,
        wallet: u64,
        principal: Address,
    ) -> u64 {
        self.ensurePassesRepriced();
        let blocks_key = self.getBlockKey(recipient, tx::sender());
        puya_sdk::logged_assert!(!self.blocks.exists(blocks_key), "errBlkd");

        let mut gateID: u64 = 0;
        let asset: u64 = if asa {
            AssetTransferTxn::from_group_index(xfer).xfer_asset().0
        } else {
            0
        };

        let costs = self.mbr();
        let mut mbr_amount = costs.subscriptions;
        let mut payout_target = recipient;
        let mut amount = amount;
        let mut interval = interval;
        if serviceID != 0 {
            let box_key = ServicesKey {
                address: recipient,
                id: serviceID,
            };
            puya_sdk::logged_assert!(
                self.services.exists(box_key),
                "errSdne"
            );
            let service = self.services.box_at(box_key);
            puya_sdk::logged_assert!(
                service.field_status().get() == SERVICE_STATUS_ACTIVE,
                "errSnac"
            );
            puya_sdk::logged_assert!(service.field_asset().get() == asset, "errAsam");
            amount = service.field_amount().get();
            interval = service.field_interval().get();
            gateID = service.field_gateID().get();
            let payoutAddress = service.field_payoutAddress().get();
            if payoutAddress != global::zero_address() {
                payout_target = payoutAddress;
            }
            if service.field_passes().get() > 0 {
                mbr_amount += costs.passes;
            }
        }

        let needs_subscriptions_list_box_mbr = !self.subscriptionslist.exists(tx::sender());
        let subscription_id = self.newSubscriptionID(tx::sender());
        let subscription_key = SubscriptionKey {
            address: tx::sender(),
            id: subscription_id,
        };
        if needs_subscriptions_list_box_mbr {
            mbr_amount += costs.subscriptionslist;
        }
        let stores_principal = wallet != 0 && gateID != 0;
        if stores_principal {
            mbr_amount += SUBSCRIPTION_PRINCIPAL_MBR;
        }

        let amounts = self.getAmounts(amount);
        let akita_fees = amounts.akitaFee + amounts.triggerFee;
        let escrow = self.akita_dao_escrow().value();
        let escrow_address = AppId(escrow.app).address();
        let referral = send_referral_payment_to(
            self.akita_dao().value(),
            referrer,
            asset,
            akita_fees,
            escrow_address,
        );
        let required = mbr_amount + referral.referralMbr + sponsor_cost(payment.sender(), tx::sender());

        let escrowed: u64;
        if asa {
            let asset_xfer = AssetTransferTxn::from_group_index(xfer);
            puya_sdk::logged_assert!(
                escrow_address.is_opted_in_asset(AssetId(asset)),
                "errNopt"
            );
            AbiAssetTransfer::new(AssetId(asset), escrow_address, referral.leftover).submit();
            assert_exact_payment(payment, global::current_application_address(), required);
            assert_safe_asset_transfer(asset_xfer, tx::sender());
            puya_sdk::logged_assert!(
                asset_xfer.asset_receiver() == global::current_application_address(),
                "errIxfr"
            );
            puya_sdk::logged_assert!(
                asset_xfer.asset_amount() >= amount,
                "errIxfr"
            );
            AbiAssetTransfer::new(AssetId(asset), payout_target, amounts.leftOver).submit();
            escrowed = asset_xfer.asset_amount() - amount;
        } else {
            assert_plain_payment(payment);
            puya_sdk::logged_assert!(
                payment.receiver() == global::current_application_address(),
                "errIpay"
            );
            puya_sdk::logged_assert!(
                payment.amount() >= (amount + required),
                "errIpay"
            );
            AbiPayment::new(escrow_address, referral.leftover).submit();
            AbiPayment::new(payout_target, amounts.leftOver).submit();
            escrowed = payment.amount() - (amount + required);
        }

        let now = global::latest_timestamp();
        let info = SubscriptionInfo {
            recipient,
            serviceID,
            startDate: now,
            amount,
            interval,
            asset,
            gateID,
            lastPayment: now,
            streak: 1,
            escrowed,
        };
        self.subscriptions.set(subscription_key, info);
        if stores_principal {
            self.principals.set(
                subscription_key,
                SubscriptionPrincipal { wallet, principal },
            );
        }
        record_payer(
            self.subscriptions.box_key(subscription_key),
            payment.sender(),
            tx::sender(),
        );
        subscription_id
    }

    fn canTrigger(&self, key: SubscriptionKey) -> bool {
        if !self.subscriptions.exists(key) {
            return false;
        }
        let sub = self.subscriptions.get(key);
        let blocks_key = self.getBlockKey(sub.recipient, key.address);
        if self.blocks.exists(blocks_key) {
            return false;
        }
        if sub.serviceID > 0 {
            let service_key = ServicesKey {
                address: sub.recipient,
                id: sub.serviceID,
            };
            if !self.services.exists(service_key)
                || self.services.box_at(service_key).field_status().get() == SERVICE_STATUS_SHUTDOWN
            {
                return false;
            }
        }
        if sub.lastPayment >= self.getLatestWindowStart(sub.startDate, sub.interval) {
            return false;
        }
        if sub.amount > sub.escrowed {
            return false;
        }
        true
    }

    fn verifyServiceActivation(&self) {
        let mut activated = false;
        let mut i: u64 = tx::group_index() + 1;
        while i < global::group_size() {
            let txn = gtxn::Transaction::from_group_index(i);
            if txn.type_enum() != TxnType::ApplicationCall as u64 {
                i += 1;
                continue;
            }
            puya_sdk::logged_assert!(
                txn.app_id() == global::current_application_id(),
                "errIseq"
            );
            puya_sdk::logged_assert!(
                txn.on_completion() == OnCompletion::NoOp as u64,
                "errIseq"
            );
            puya_sdk::logged_assert!(txn.sender() == tx::sender(), "errIseq");
            if txn.app_args(0) == puya_sdk::arc4::method_selector(<AkitaSubscriptionsAbiMarker as AkitaSubscriptionsAbi>::activate_service) {
                activated = true;
                break;
            }
            i += 1;
        }
        puya_sdk::logged_assert!(activated, "errSnav");
    }

    fn legacyReferrer(&self) -> Address {
        referrer_or_zero_address(legacy_wallet_of(self.akita_dao().value(), tx::sender()))
    }

    fn checkSubscribe(
        &self,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        gated: bool,
    ) -> u64 {
        puya_sdk::logged_assert!(amount >= MIN_AMOUNT, "errMamt");
        puya_sdk::logged_assert!(interval >= MIN_INTERVAL, "errMinv");
        if gated {
            puya_sdk::logged_assert!(serviceID != 0, "errNsvc");
        }
        if serviceID == 0 {
            return 0;
        }
        let service_key = ServicesKey {
            address: recipient,
            id: serviceID,
        };
        puya_sdk::logged_assert!(
            self.services.exists(service_key),
            "errSdne"
        );
        let gateID = self.services.box_at(service_key).field_gateID().get();
        if !gated {
            puya_sdk::logged_assert!(gateID == 0, "errHgte");
        }
        gateID
    }

    fn subscribeImpl(
        &self,
        payment: PaymentTxn,
        asa: bool,
        xfer: u64,
        gated: bool,
        gate: u64,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        wallet: u64,
        legacy: bool,
    ) -> u64 {
        let gate_id = self.checkSubscribe(recipient, amount, interval, serviceID, gated);
        let dao = self.akita_dao().value();
        if legacy {
            let legacy_wallet = legacy_wallet_of(dao, tx::sender());
            if gated {
                puya_sdk::logged_assert!(
                    gate_check(
                        gate,
                        dao,
                        legacy_origin_or_txn_sender(legacy_wallet),
                        gate_id
                    ),
                    "errFgte"
                );
            }
            return self.createSubscription(
                payment,
                asa,
                xfer,
                recipient,
                amount,
                interval,
                serviceID,
                referrer_or_zero_address(legacy_wallet),
                0,
                global::zero_address(),
            );
        }
        let p = principal_of(dao, wallet);
        if gated {
            puya_sdk::logged_assert!(
                gate_check_ctx(gate, dao, gate_ctx(p), gate_id),
                "errFgte"
            );
        }
        self.createSubscription(
            payment,
            asa,
            xfer,
            recipient,
            amount,
            interval,
            serviceID,
            p.referrer,
            p.wallet,
            p.principal,
        )
    }

    fn triggerGateID(&self, key: SubscriptionKey) -> u64 {
        puya_sdk::logged_assert!(
            self.subscriptions.exists(key),
            "errUdne"
        );
        let sub = self.subscriptions.get(key);
        puya_sdk::logged_assert!(sub.serviceID != 0, "errNsvc");
        let service_key = ServicesKey {
            address: sub.recipient,
            id: sub.serviceID,
        };
        puya_sdk::logged_assert!(
            self.services.exists(service_key),
            "errSdne"
        );
        self.services.box_at(service_key).field_gateID().get()
    }

    fn triggerCtx(&self, key: SubscriptionKey, p: Principal) -> GateCtx {
        let dao = self.akita_dao().value();
        let wallet: u64;
        let principal: Address;
        if self.principals.exists(key) {
            let stored = self.principals.get(key);
            if p.wallet != 0 && p.wallet == stored.wallet {
                return gate_ctx(p);
            }
            wallet = stored.wallet;
            principal = at_rest_principal_of(dao, key.address, stored.wallet, stored.principal);
        } else {
            let legacy_wallet = legacy_wallet_of(dao, key.address);
            wallet = legacy_wallet;
            principal = legacy_origin_at_rest_or(legacy_wallet, key.address);
        }
        GateCtx {
            principal,
            wallet: if owns_at_rest_of(dao, wallet, key.address) {
                wallet
            } else {
                0
            },
            spender: key.address,
        }
    }

    fn triggerImpl(&self, key: SubscriptionKey, gated: bool) {
        puya_sdk::logged_assert!(self.canTrigger(key), "errCtrg");
        let sub = self.subscriptions.get(key);
        if sub.gateID != 0 {
            puya_sdk::logged_assert!(gated, "errIseq");
        }
        let mut payout_target = sub.recipient;
        if sub.serviceID != 0 {
            let service_key = ServicesKey {
                address: sub.recipient,
                id: sub.serviceID,
            };
            if self.services.exists(service_key) {
                let payout_address = self.services.box_at(service_key).field_payoutAddress().get();
                if payout_address != global::zero_address() {
                    payout_target = payout_address;
                }
            }
        }
        let is_asa = sub.asset != 0;
        let amounts = self.getAmounts(sub.amount);
        let escrow_address = AppId(self.akita_dao_escrow().value().app).address();
        if is_asa {
            AbiAssetTransfer::new(AssetId(sub.asset), escrow_address, amounts.akitaFee).submit();
            AbiAssetTransfer::new(AssetId(sub.asset), tx::sender(), amounts.triggerFee).submit();
            AbiAssetTransfer::new(AssetId(sub.asset), payout_target, amounts.leftOver).submit();
        } else {
            AbiPayment::new(escrow_address, amounts.akitaFee).submit();
            AbiPayment::new(tx::sender(), amounts.triggerFee).submit();
            AbiPayment::new(payout_target, amounts.leftOver).submit();
        }
        self.incrementStreakOnPayment(key);
        let boxed = self.subscriptions.box_at(key);
        boxed.field_escrowed().set(boxed.field_escrowed().get() - sub.amount);
        boxed.field_lastPayment().set(global::latest_timestamp());
    }

    fn newServiceImpl(
        &self,
        payment: PaymentTxn,
        interval: u64,
        asset: u64,
        amount: u64,
        passes: u64,
        gateID: u64,
        payoutAddress: Address,
        title: String,
        bannerImage: FixedBytes<36>,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
        referrer: Address,
    ) -> u64 {
        let needs_services_list_box_mbr = !self.serviceslist.exists(tx::sender());
        let id = self.newServiceID(tx::sender());
        let box_key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(amount >= MIN_AMOUNT, "errMamt");
        puya_sdk::logged_assert!(interval >= MIN_INTERVAL, "errMinv");
        puya_sdk::logged_assert!(passes <= MAX_PASSES, "errMxps");
        puya_sdk::logged_assert!(
            title.as_bytes().len() <= MAX_TITLE_LENGTH,
            "errTtlg"
        );

        let dao = self.akita_dao().value();
        let service_creation_fee = subscription_service_creation_fee(dao);
        let costs = self.mbr();
        let mut required_amount = service_creation_fee + costs.services;
        if needs_services_list_box_mbr {
            required_amount += costs.serviceslist;
        }
        let escrow = self.akita_dao_escrow().value();
        let escrow_address = AppId(escrow.app).address();
        if asset != 0 {
            puya_sdk::logged_assert!(
                global::current_application_address().is_opted_in_asset(AssetId(asset)),
                "errNopt"
            );
            puya_sdk::logged_assert!(
                escrow_address.is_opted_in_asset(AssetId(asset)),
                "errNopt"
            );
        }
        let referral = send_referral_payment_to(dao, referrer, 0, service_creation_fee, escrow_address);
        assert_exact_payment(
            payment,
            global::current_application_address(),
            required_amount + referral.referralMbr,
        );
        AbiPayment::new(escrow_address, referral.leftover).submit();

        self.services.set(
            box_key,
            Service {
                status: SERVICE_STATUS_DRAFT,
                interval,
                asset,
                amount,
                passes,
                gateID,
                payoutAddress,
                title: arc4::String::from_native(title),
                description: arc4::String::empty(),
                bannerImage,
                highlightMessage,
                highlightColor,
            },
        );
        self.verifyServiceActivation();
        id
    }

    fn serviceCost(&self, referrer: Address) -> u64 {
        let dao = self.akita_dao().value();
        let service_creation_fee = subscription_service_creation_fee(dao);
        let costs = self.mbr();
        let mut required_amount = service_creation_fee + costs.services;
        if !self.serviceslist.exists(tx::sender()) {
            required_amount += costs.serviceslist;
        }
        required_amount + referral_fee_to(dao, referrer, 0)
    }

    fn subscriptionMbr(&self, recipient: Address, serviceID: u64) -> (u64, u64) {
        let costs = self.mbr();
        let mut mbr_amount = costs.subscriptions;
        let mut gateID: u64 = 0;
        if serviceID != 0 {
            let box_key = ServicesKey {
                address: recipient,
                id: serviceID,
            };
            puya_sdk::logged_assert!(
                self.services.exists(box_key),
                "errSdne"
            );
            let service = self.services.box_at(box_key);
            gateID = service.field_gateID().get();
            if service.field_passes().get() > 0 {
                mbr_amount += costs.passes;
            }
        }
        if !self.subscriptionslist.exists(tx::sender()) {
            mbr_amount += costs.subscriptionslist;
        }
        (mbr_amount, gateID)
    }

    // --- Lifecycle --------------------------------------------------------------------------

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64, akitaDAOEscrow: EscrowConfig) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.akita_dao_escrow().set(akitaDAOEscrow);
    }

    // --- Services ---------------------------------------------------------------------------

    #[puya_sdk::method(name = "newService")]
    pub fn newService_with_wallet(
        &self,
        payment: PaymentTxn,
        interval: u64,
        asset: u64,
        amount: u64,
        passes: u64,
        gateID: u64,
        payoutAddress: Address,
        title: String,
        bannerImage: FixedBytes<36>,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
        wallet: u64,
    ) -> u64 {
        let p = principal_of(self.akita_dao().value(), wallet);
        self.newServiceImpl(
            payment,
            interval,
            asset,
            amount,
            passes,
            gateID,
            payoutAddress,
            title,
            bannerImage,
            highlightMessage,
            highlightColor,
            p.referrer,
        )
    }

    #[puya_sdk::method(name = "newService")]
    pub fn newService_legacy(
        &self,
        payment: PaymentTxn,
        interval: u64,
        asset: u64,
        amount: u64,
        passes: u64,
        gateID: u64,
        payoutAddress: Address,
        title: String,
        bannerImage: FixedBytes<36>,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
    ) -> u64 {
        self.newServiceImpl(
            payment,
            interval,
            asset,
            amount,
            passes,
            gateID,
            payoutAddress,
            title,
            bannerImage,
            highlightMessage,
            highlightColor,
            self.legacyReferrer(),
        )
    }

    #[puya_sdk::method]
    pub fn setServiceDescription(&self, id: u64, offset: u64, data: Bytes) {
        let key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(key),
            "errSdne"
        );
        puya_sdk::logged_assert!(
            offset + data.len() <= MAX_DESCRIPTION_LENGTH,
            "errBdln"
        );
        let service = self.services.get(key);
        let mut desc_bytes = service.description.native().as_bytes();
        puya_sdk::logged_assert!(offset <= desc_bytes.len(), "errBofs");
        if offset < desc_bytes.len() {
            desc_bytes = desc_bytes.extract(0, offset);
        }
        let mut updated = service;
        updated.description = arc4::String::from_native(String::from_bytes_unchecked(desc_bytes.concat(data)));
        self.services.set(key, updated);
    }

    #[puya_sdk::method]
    pub fn updateServiceTitle(&self, id: u64, title: String) {
        let key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(key),
            "errSdne"
        );
        puya_sdk::logged_assert!(
            title.as_bytes().len() <= MAX_TITLE_LENGTH,
            "errTtlg"
        );
        let mut service = self.services.get(key);
        service.title = arc4::String::from_native(title);
        self.services.set(key, service);
    }

    #[puya_sdk::method]
    pub fn updateServiceHighlight(
        &self,
        id: u64,
        highlightMessage: u8,
        highlightColor: FixedBytes<3>,
    ) {
        let key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(key),
            "errSdne"
        );
        let service = self.services.box_at(key);
        service.field_highlightMessage().set(highlightMessage);
        service.field_highlightColor().set(highlightColor);
    }

    #[puya_sdk::method]
    pub fn setFeaturedService(&self, payment: PaymentTxn, id: u64) {
        let key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(key),
            "errSdne"
        );
        puya_sdk::logged_assert!(
            self.services.box_at(key).field_status().get() != SERVICE_STATUS_SHUTDOWN,
            "errFshd"
        );
        if self.featured.exists(tx::sender()) {
            assert_exact_payment(payment, global::current_application_address(), 0);
        } else {
            assert_exact_payment(
                payment,
                global::current_application_address(),
                FEATURED_SERVICE_MBR + sponsor_cost(payment.sender(), tx::sender()),
            );
            record_payer(
                self.featured.box_key(tx::sender()),
                payment.sender(),
                tx::sender(),
            );
        }
        self.featured.set(tx::sender(), id);
    }

    #[puya_sdk::method]
    pub fn clearFeaturedService(&self) {
        puya_sdk::logged_assert!(
            self.featured.exists(tx::sender()),
            "errNfsv"
        );
        let record_key = self.featured.box_key(tx::sender());
        let _ = self.featured.delete(tx::sender());
        let (receiver, amount) = release_deposit(record_key, tx::sender(), FEATURED_SERVICE_MBR);
        AbiPayment::new(receiver, amount).submit();
    }

    #[puya_sdk::method]
    pub fn activateService(&self) {
        let id = self.serviceslist.get(tx::sender()) - 1;
        let box_key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(box_key),
            "errSdne"
        );
        let service = self.services.box_at(box_key);
        puya_sdk::logged_assert!(
            service.field_status().get() == SERVICE_STATUS_DRAFT,
            "errSndr"
        );
        service.field_status().set(SERVICE_STATUS_ACTIVE);
    }

    #[puya_sdk::method]
    pub fn pauseService(&self, id: u64) {
        let box_key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(box_key),
            "errSdne"
        );
        let service = self.services.box_at(box_key);
        puya_sdk::logged_assert!(
            service.field_status().get() == SERVICE_STATUS_ACTIVE,
            "errSnac"
        );
        service.field_status().set(SERVICE_STATUS_PAUSED);
    }

    #[puya_sdk::method]
    pub fn unpauseService(&self, id: u64) {
        let box_key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(box_key),
            "errSdne"
        );
        let service = self.services.box_at(box_key);
        puya_sdk::logged_assert!(
            service.field_status().get() == SERVICE_STATUS_PAUSED,
            "errSnpa"
        );
        service.field_status().set(SERVICE_STATUS_ACTIVE);
    }

    #[puya_sdk::method]
    pub fn shutdownService(&self, id: u64) {
        let box_key = ServicesKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(box_key),
            "errSdne"
        );
        let service = self.services.box_at(box_key);
        puya_sdk::logged_assert!(
            service.field_status().get() != SERVICE_STATUS_SHUTDOWN,
            "errSshd"
        );
        service.field_status().set(SERVICE_STATUS_SHUTDOWN);
    }

    #[puya_sdk::method]
    pub fn block(&self, payment: PaymentTxn, blocked: Address) {
        let box_key = self.getBlockKey(tx::sender(), blocked);
        puya_sdk::logged_assert!(
            !self.blocks.exists(box_key),
            "errUabl"
        );
        let costs = self.mbr();
        assert_exact_payment(
            payment,
            global::current_application_address(),
            costs.blocks + sponsor_cost(payment.sender(), tx::sender()),
        );
        let _ = self.blocks.box_at(box_key).create();
        record_payer(
            self.blocks.box_key(box_key),
            payment.sender(),
            tx::sender(),
        );
    }

    #[puya_sdk::method]
    pub fn unblock(&self, blocked: Address) {
        let box_key = self.getBlockKey(tx::sender(), blocked);
        puya_sdk::logged_assert!(self.blocks.exists(box_key), "errUnbl");
        let record_key = self.blocks.box_key(box_key);
        let _ = self.blocks.delete(box_key);
        let costs = self.mbr();
        let (receiver, amount) = release_deposit(record_key, tx::sender(), costs.blocks);
        AbiPayment::new(receiver, amount).submit();
    }

    // --- Subscriptions ----------------------------------------------------------------------

    #[puya_sdk::method(name = "gatedSubscribe")]
    pub fn gatedSubscribe_with_wallet(
        &self,
        payment: PaymentTxn,
        gateTxn: AppCallTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        wallet: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            false,
            0,
            true,
            gateTxn.group_index(),
            recipient,
            amount,
            interval,
            serviceID,
            wallet,
            false,
        )
    }

    #[puya_sdk::method(name = "gatedSubscribe")]
    pub fn gatedSubscribe_legacy(
        &self,
        payment: PaymentTxn,
        gateTxn: AppCallTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            false,
            0,
            true,
            gateTxn.group_index(),
            recipient,
            amount,
            interval,
            serviceID,
            0,
            true,
        )
    }

    #[puya_sdk::method(name = "subscribe")]
    pub fn subscribe_with_wallet(
        &self,
        payment: PaymentTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        wallet: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            false,
            0,
            false,
            0,
            recipient,
            amount,
            interval,
            serviceID,
            wallet,
            false,
        )
    }

    #[puya_sdk::method(name = "subscribe")]
    pub fn subscribe_legacy(
        &self,
        payment: PaymentTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            false,
            0,
            false,
            0,
            recipient,
            amount,
            interval,
            serviceID,
            0,
            true,
        )
    }

    #[puya_sdk::method(name = "gatedSubscribeAsa")]
    pub fn gatedSubscribeAsa_with_wallet(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        gateTxn: AppCallTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        wallet: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            true,
            assetXfer.group_index(),
            true,
            gateTxn.group_index(),
            recipient,
            amount,
            interval,
            serviceID,
            wallet,
            false,
        )
    }

    #[puya_sdk::method(name = "gatedSubscribeAsa")]
    pub fn gatedSubscribeAsa_legacy(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        gateTxn: AppCallTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            true,
            assetXfer.group_index(),
            true,
            gateTxn.group_index(),
            recipient,
            amount,
            interval,
            serviceID,
            0,
            true,
        )
    }

    #[puya_sdk::method(name = "subscribeAsa")]
    pub fn subscribeAsa_with_wallet(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
        wallet: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            true,
            assetXfer.group_index(),
            false,
            0,
            recipient,
            amount,
            interval,
            serviceID,
            wallet,
            false,
        )
    }

    #[puya_sdk::method(name = "subscribeAsa")]
    pub fn subscribeAsa_legacy(
        &self,
        payment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        recipient: Address,
        amount: u64,
        interval: u64,
        serviceID: u64,
    ) -> u64 {
        self.subscribeImpl(
            payment,
            true,
            assetXfer.group_index(),
            false,
            0,
            recipient,
            amount,
            interval,
            serviceID,
            0,
            true,
        )
    }

    #[puya_sdk::method]
    pub fn deposit(&self, payment: PaymentTxn, id: u64) {
        let sub_key = SubscriptionKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.subscriptions.exists(sub_key),
            "errUdne"
        );
        let sub = self.subscriptions.box_at(sub_key);
        puya_sdk::logged_assert!(sub.field_asset().get() == 0, "errAsam");
        assert_safe_payment(payment, tx::sender());
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        sub.field_escrowed().set(sub.field_escrowed().get() + payment.amount());
    }

    #[puya_sdk::method]
    pub fn depositAsa(&self, assetXfer: AssetTransferTxn, id: u64) {
        let sub_key = SubscriptionKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.subscriptions.exists(sub_key),
            "errUdne"
        );
        let sub = self.subscriptions.box_at(sub_key);
        puya_sdk::logged_assert!(sub.field_asset().get() == assetXfer.xfer_asset().0, "errAsam");
        assert_safe_asset_transfer(assetXfer, tx::sender());
        puya_sdk::logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIare"
        );
        sub.field_escrowed().set(sub.field_escrowed().get() + assetXfer.asset_amount());
    }

    #[puya_sdk::method]
    pub fn withdraw(&self, id: u64, amount: u64) {
        let sub_key = SubscriptionKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.subscriptions.exists(sub_key),
            "errUdne"
        );
        let sub = self.subscriptions.box_at(sub_key);
        let escrowed = sub.field_escrowed().get();
        puya_sdk::logged_assert!(escrowed >= amount, "errNefn");
        let asset = sub.field_asset().get();
        if asset != 0 {
            AbiAssetTransfer::new(AssetId(asset), tx::sender(), amount).submit();
        } else {
            AbiPayment::new(tx::sender(), amount).submit();
        }
        sub.field_escrowed().set(escrowed - amount);
    }

    #[puya_sdk::method]
    pub fn unsubscribe(&self, id: u64) {
        let sub_key = SubscriptionKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.subscriptions.exists(sub_key),
            "errUdne"
        );
        let sub = self.subscriptions.get(sub_key);
        self.ensurePassesRepriced();
        let costs = self.mbr();
        let mut mbr_refund = costs.subscriptions;
        if sub.serviceID > 0 {
            let service_key = ServicesKey {
                address: sub.recipient,
                id: sub.serviceID,
            };
            let passes = self.services.box_at(service_key).field_passes().get();
            if passes > 0 {
                let _ = self.passes.delete(sub_key);
                mbr_refund += self.passesCharged(sub.startDate);
            }
        }
        if self.principals.delete(sub_key) {
            mbr_refund += SUBSCRIPTION_PRINCIPAL_MBR;
        }
        let (receiver, refund) = release_deposit(
            self.subscriptions.box_key(sub_key),
            tx::sender(),
            mbr_refund,
        );
        if sub.asset != 0 {
            if sub.escrowed > 0 {
                AbiAssetTransfer::new(AssetId(sub.asset), tx::sender(), sub.escrowed).submit();
            }
            AbiPayment::new(receiver, refund).submit();
        } else if receiver == tx::sender() {
            AbiPayment::new(tx::sender(), sub.escrowed + refund).submit();
        } else {
            if sub.escrowed > 0 {
                AbiPayment::new(tx::sender(), sub.escrowed).submit();
            }
            AbiPayment::new(receiver, refund).submit();
        }
        let _ = self.subscriptions.delete(sub_key);
    }

    #[puya_sdk::method(name = "gatedTriggerPayment")]
    pub fn gatedTriggerPayment_with_wallet(
        &self,
        gateTxn: AppCallTxn,
        key: SubscriptionKey,
        wallet: u64,
    ) {
        let gate_id = self.triggerGateID(key);
        let dao = self.akita_dao().value();
        let ctx = self.triggerCtx(key, principal_of(dao, wallet));
        puya_sdk::logged_assert!(
            gate_check_ctx(gateTxn.group_index(), dao, ctx, gate_id),
            "errFgte"
        );
        self.triggerImpl(key, true);
    }

    #[puya_sdk::method(name = "gatedTriggerPayment")]
    pub fn gatedTriggerPayment_legacy(&self, gateTxn: AppCallTxn, key: SubscriptionKey) {
        let gate_id = self.triggerGateID(key);
        let dao = self.akita_dao().value();
        let wallet = legacy_wallet_of(dao, key.address);
        let origin = legacy_origin_at_rest_or(wallet, key.address);
        puya_sdk::logged_assert!(
            gate_check(gateTxn.group_index(), dao, origin, gate_id),
            "errFgte"
        );
        self.triggerImpl(key, true);
    }

    #[puya_sdk::method]
    pub fn triggerPayment(&self, key: SubscriptionKey) {
        self.triggerImpl(key, false);
    }

    #[puya_sdk::method]
    pub fn adoptPrincipal(&self, payment: PaymentTxn, key: SubscriptionKey) {
        puya_sdk::logged_assert!(
            self.subscriptions.exists(key),
            "errUdne"
        );
        puya_sdk::logged_assert!(
            self.subscriptions.box_at(key).field_gateID().get() != 0,
            "errNgtd"
        );
        puya_sdk::logged_assert!(!self.principals.exists(key), "errPexs");
        let dao = self.akita_dao().value();
        let wallet = legacy_wallet_of(dao, key.address);
        puya_sdk::logged_assert!(wallet != 0, "errNlwl");
        assert_exact_payment(
            payment,
            global::current_application_address(),
            SUBSCRIPTION_PRINCIPAL_MBR,
        );
        self.principals.set(
            key,
            SubscriptionPrincipal {
                wallet,
                principal: legacy_origin_at_rest_or(wallet, key.address),
            },
        );
    }

    #[puya_sdk::method]
    pub fn streakCheck(&self, key: SubscriptionKey) {
        puya_sdk::logged_assert!(
            self.subscriptions.exists(key),
            "errUdne"
        );
        let sub = self.subscriptions.box_at(key);
        let startDate = sub.field_startDate().get();
        let interval = sub.field_interval().get();
        let current_window_start = self.getLatestWindowStart(startDate, interval);
        if sub.field_lastPayment().get()
            < self.getPreviousWindowStart(current_window_start, interval)
        {
            sub.field_streak().set(0);
        }
    }

    #[puya_sdk::method]
    pub fn setPasses(&self, id: u64, addresses: Array<Address>) {
        let subscriptions_key = SubscriptionKey {
            address: tx::sender(),
            id,
        };
        puya_sdk::logged_assert!(
            self.subscriptions.exists(subscriptions_key),
            "errUdne"
        );
        let sub = self.subscriptions.box_at(subscriptions_key);
        let service_id = sub.field_serviceID().get();
        let recipient = sub.field_recipient().get();
        puya_sdk::logged_assert!(service_id > 0, "errNodn");
        let service_key = ServicesKey {
            address: recipient,
            id: service_id,
        };
        puya_sdk::logged_assert!(
            self.services.exists(service_key),
            "errSdne"
        );
        let service = self.services.box_at(service_key);
        puya_sdk::logged_assert!(
            service.field_status().get() != SERVICE_STATUS_SHUTDOWN,
            "errSshd"
        );
        let passes = service.field_passes().get();
        puya_sdk::logged_assert!(
            passes > 0 && passes >= addresses.len(),
            "errPcof"
        );
        let len = addresses.len();
        let mut i: u64 = 0;
        while i < len {
            let block_key = self.getBlockKey(recipient, addresses.get(i));
            puya_sdk::logged_assert!(!self.blocks.exists(block_key), "errBlkd");
            i += 1;
        }
        self.passes.set(subscriptions_key, addresses);
    }

    #[puya_sdk::method]
    pub fn clearOrphanPasses(&self, key: SubscriptionKey) {
        puya_sdk::logged_assert!(
            !self.subscriptions.exists(key),
            "errUdne"
        );
        puya_sdk::logged_assert!(
            self.passes.delete(key),
            "errUdne"
        );
    }

    // --- Read-only methods ------------------------------------------------------------------

    #[puya_sdk::method(readonly)]
    pub fn triggerList(&self, req: Array<(Address, Array<u64>)>) -> Array<bool> {
        let mut results = Array::<bool>::new();
        let req_len = req.len();
        let mut i: u64 = 0;
        while i < req_len {
            let entry = req.get(i);
            let address = entry.0;
            let ids = entry.1;
            let ids_len = ids.len();
            let mut j: u64 = 0;
            while j < ids_len {
                let key = SubscriptionKey {
                    address,
                    id: ids.get(j),
                };
                results.push(self.canTrigger(key));
                j += 1;
            }
            i += 1;
        }
        results
    }

    #[puya_sdk::method(readonly)]
    pub fn isBlocked(&self, address: Address, blocked: Address) -> bool {
        self.blocks.exists(self.getBlockKey(address, blocked))
    }

    #[puya_sdk::method(readonly)]
    pub fn isShutdown(&self, address: Address, id: u64) -> bool {
        let key = ServicesKey { address, id };
        self.services.exists(key)
            && self.services.box_at(key).field_status().get() == SERVICE_STATUS_SHUTDOWN
    }

    #[puya_sdk::method(name = "newServiceCost", readonly)]
    pub fn newServiceCost_with_wallet(&self, asset: u64, wallet: u64) -> u64 {
        let _ = asset;
        let dao = self.akita_dao().value();
        self.serviceCost(quote_referrer_of(dao, wallet))
    }

    #[puya_sdk::method(name = "newServiceCost", readonly)]
    pub fn newServiceCost_legacy(&self, asset: u64) -> u64 {
        let _ = asset;
        self.serviceCost(self.legacyReferrer())
    }

    #[puya_sdk::method(name = "newSubscriptionCost", readonly)]
    pub fn newSubscriptionCost_with_wallet(
        &self,
        recipient: Address,
        asset: u64,
        serviceID: u64,
        wallet: u64,
    ) -> u64 {
        let (mbr_amount, gate_id) = self.subscriptionMbr(recipient, serviceID);
        let principal_mbr: u64 = if wallet != 0 && gate_id != 0 {
            SUBSCRIPTION_PRINCIPAL_MBR
        } else {
            0
        };
        let dao = self.akita_dao().value();
        mbr_amount
            + principal_mbr
            + referral_fee_to(dao, quote_referrer_of(dao, wallet), asset)
    }

    #[puya_sdk::method(name = "newSubscriptionCost", readonly)]
    pub fn newSubscriptionCost_legacy(
        &self,
        recipient: Address,
        asset: u64,
        serviceID: u64,
    ) -> u64 {
        let (mbr_amount, _gate_id) = self.subscriptionMbr(recipient, serviceID);
        let dao = self.akita_dao().value();
        mbr_amount + referral_fee_to(dao, self.legacyReferrer(), asset)
    }

    #[puya_sdk::method(readonly)]
    pub fn triggerGateCtx(&self, key: SubscriptionKey, wallet: u64) -> GateCtx {
        let p = principal_of(self.akita_dao().value(), wallet);
        self.triggerCtx(key, p)
    }

    #[puya_sdk::method(readonly)]
    pub fn blockCost(&self) -> u64 {
        self.mbr().blocks
    }

    #[puya_sdk::method(readonly)]
    pub fn getService(&self, address: Address, id: u64) -> Service {
        let key = ServicesKey { address, id };
        puya_sdk::logged_assert!(
            self.services.exists(key),
            "errSdne"
        );
        self.services.get(key)
    }

    #[puya_sdk::method(readonly)]
    pub fn getFeaturedService(&self, address: Address) -> u64 {
        if self.featured.exists(address) {
            self.featured.get(address)
        } else {
            0
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn getServicesByAddress(
        &self,
        address: Address,
        start: u64,
        windowSize: u64,
    ) -> Array<Service> {
        let mut result = Array::<Service>::new();
        let mut i = start;
        let end = start + windowSize;
        while i < end {
            let key = ServicesKey { address, id: i };
            if self.services.exists(key) {
                result.push(self.services.get(key));
            } else {
                break;
            }
            i += 1;
        }
        result
    }

    #[puya_sdk::method(readonly)]
    pub fn getSubscription(&self, key: SubscriptionKey) -> SubscriptionInfoWithExistence {
        if !self.subscriptions.exists(key) {
            return SubscriptionInfoWithExistence {
                exists: false,
                recipient: global::zero_address(),
                serviceID: 0,
                startDate: 0,
                amount: 0,
                interval: 0,
                asset: 0,
                gateID: 0,
                lastPayment: 0,
                streak: 0,
                escrowed: 0,
            };
        }
        let s = self.subscriptions.get(key);
        SubscriptionInfoWithExistence {
            exists: true,
            recipient: s.recipient,
            serviceID: s.serviceID,
            startDate: s.startDate,
            amount: s.amount,
            interval: s.interval,
            asset: s.asset,
            gateID: s.gateID,
            lastPayment: s.lastPayment,
            streak: s.streak,
            escrowed: s.escrowed,
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn mustGetSubscription(&self, key: SubscriptionKey) -> SubscriptionInfo {
        puya_sdk::logged_assert!(
            self.subscriptions.exists(key),
            "errUdne"
        );
        self.subscriptions.get(key)
    }

    #[puya_sdk::method(readonly)]
    pub fn getSubscriptionWithDetails(
        &self,
        key: SubscriptionKey,
    ) -> SubscriptionInfoWithDetails {
        puya_sdk::logged_assert!(
            self.subscriptions.exists(key),
            "errUdne"
        );
        let sub = self.subscriptions.get(key);
        let mut status: u8 = SERVICE_STATUS_NONE;
        let mut payout_address = sub.recipient;
        let mut title = arc4::String::empty();
        let mut description = arc4::String::empty();
        let mut banner_image = FixedBytes::<36>::zero();
        let mut highlight_message: u8 = HIGHLIGHT_MESSAGE_NONE;
        let mut highlight_color = FixedBytes::<3>::from_slice(b"000");
        if sub.serviceID != 0 {
            let service_key = ServicesKey {
                address: sub.recipient,
                id: sub.serviceID,
            };
            puya_sdk::logged_assert!(
                self.services.exists(service_key),
                "errSdne"
            );
            let service = self.services.get(service_key);
            status = service.status;
            payout_address = service.payoutAddress;
            title = service.title;
            description = service.description;
            banner_image = service.bannerImage;
            highlight_message = service.highlightMessage;
            highlight_color = service.highlightColor;
            if payout_address == global::zero_address() {
                payout_address = sub.recipient;
            }
        }
        let mut passes = Array::<Address>::new();
        if self.passes.exists(key) {
            passes = self.passes.get(key);
        }
        SubscriptionInfoWithDetails {
            recipient: sub.recipient,
            startDate: sub.startDate,
            amount: sub.amount,
            interval: sub.interval,
            asset: sub.asset,
            gateID: sub.gateID,
            serviceID: sub.serviceID,
            status,
            payoutAddress: payout_address,
            title,
            description,
            bannerImage: banner_image,
            highlightMessage: highlight_message,
            highlightColor: highlight_color,
            lastPayment: sub.lastPayment,
            streak: sub.streak,
            escrowed: sub.escrowed,
            passes,
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn isFirstSubscription(&self, address: Address) -> bool {
        !self.subscriptionslist.exists(address)
    }

    #[puya_sdk::method(readonly)]
    pub fn getServiceList(&self, address: Address) -> u64 {
        if self.serviceslist.exists(address) {
            self.serviceslist.get(address)
        } else {
            0
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn getSubscriptionList(&self, address: Address) -> u64 {
        if self.subscriptionslist.exists(address) {
            self.subscriptionslist.get(address)
        } else {
            0
        }
    }

    // --- Opt-in and base contract methods ---------------------------------------------------

    #[puya_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        let escrow = self.akita_dao_escrow().value();
        let escrow_address = AppId(escrow.app).address();
        let count = split_opt_in_count(escrow_address, asset);
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        puya_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance() * (1 + count),
            "errIpma"
        );
        AbiAssetTransfer::new(AssetId(asset), global::current_application_address(), 0).submit();
        if count > 0 && escrow.name.len() > 0 {
            let _ = opt_akita_escrow_in_and_send(
                self.akita_dao().value(),
                escrow,
                asset,
                0,
            );
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn optInCost(&self, asset: u64) -> u64 {
        let escrow = self.akita_dao_escrow().value();
        let count = split_opt_in_count(AppId(escrow.app).address(), asset);
        global::asset_opt_in_min_balance() * (1 + count)
    }

}

impl FeeGeneratorBase for Subscriptions {}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaSubscriptionsAbi {
    #[puya_sdk::method(name = "activateService")]
    fn activate_service(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaSubscriptionsAbiMarker;
impl AkitaSubscriptionsAbi for AkitaSubscriptionsAbiMarker {}

