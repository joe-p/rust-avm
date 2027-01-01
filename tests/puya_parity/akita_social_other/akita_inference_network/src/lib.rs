//! Port of Akita's `InferenceNetwork` (`inference/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use puya_sdk::gtxn::{AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use puya_sdk::{
    Address,
    AppId,
    Array,
    AssetId,
    BoxMap,
    Bytes,
    FixedBytes,
    GlobalState,
    String,
    global,
    intrinsics,
    itxn,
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
    name = "InferenceNetwork",
)]
pub struct InferenceNetwork {
    admin: GlobalState<Address>,
    settings: GlobalState<InferenceSettings>,
    #[state(key = "providers", name = "providerCount")]
    provider_count: GlobalState<u64>,
    #[state(key = "tickets", name = "ticketCount")]
    ticket_count: GlobalState<u64>,
    #[state(key = "pools", name = "poolCount")]
    pool_count: GlobalState<u64>,
    #[state(key = "deposits", name = "unclaimedDeposits")]
    unclaimed_deposits: GlobalState<u64>,
    // The shared fee-generator state (`akitaDAOEscrow`, `version`, `akitaDAO`) comes
    // from the `FeeGeneratorState` trait implemented below.

    #[state(key_prefix = "p")]
    providers: BoxMap<u64, Provider>,
    #[state(key_prefix = "m")]
    metadata: BoxMap<u64, String>,
    #[state(key_prefix = "a")]
    attestations: BoxMap<u64, Attestation>,
    #[state(key_prefix = "t")]
    tickets: BoxMap<FixedBytes<32>, Ticket>,
    #[state(key_prefix = "o")]
    pools: BoxMap<u64, Pool>,
    #[state(key_prefix = "q", name = "poolProviders")]
    pool_providers: BoxMap<PoolProviderKey, u64>,
    #[state(key_prefix = "u")]
    usage: BoxMap<UsageKey, Usage>,
    #[state(key_prefix = "x")]
    assets: BoxMap<u64, PaymentAsset>,
}

impl AkitaBaseState for InferenceNetwork {}

// Raw-bytes views over box-encoded structs: matches the reference's lazy field
// extraction and keeps helper returns/parameters to a single value (C3).
#[derive(Copy, Clone)]
struct ProviderView(Bytes);

impl ProviderView {
    #[inline(always)]
    fn owner(self) -> Address { Address::from_bytes_unchecked(self.0.extract(0, 32)) }
    #[inline(always)]
    fn claimer(self) -> Address { Address::from_bytes_unchecked(self.0.extract(32, 32)) }
    #[inline(always)]
    fn payout(self) -> Address { Address::from_bytes_unchecked(self.0.extract(64, 32)) }
    #[inline(always)]
    fn bond(self) -> u64 { self.0.extract_u64(96) }
    #[inline(always)]
    fn bond_asset(self) -> u64 { self.0.extract_u64(104) }
    #[inline(always)]
    fn status(self) -> u64 { self.0.extract_u64(112) }
    #[inline(always)]
    fn unbond_at(self) -> u64 { self.0.extract_u64(120) }
}

#[derive(Copy, Clone)]
struct PoolView(Bytes);

impl PoolView {
    #[inline(always)]
    fn sponsor(self) -> Address { Address::from_bytes_unchecked(self.0.extract(0, 32)) }
    #[inline(always)]
    fn allocator(self) -> Address { Address::from_bytes_unchecked(self.0.extract(32, 32)) }
    #[inline(always)]
    fn merchant(self) -> Address { Address::from_bytes_unchecked(self.0.extract(64, 32)) }
    #[inline(always)]
    fn asset(self) -> u64 { self.0.extract_u64(96) }
    #[inline(always)]
    fn balance(self) -> u64 { self.0.extract_u64(104) }
    #[inline(always)]
    fn service_id(self) -> u64 { self.0.extract_u64(112) }
    #[inline(always)]
    fn per_payment(self) -> u64 { self.0.extract_u64(120) }
    #[inline(always)]
    fn credit(self) -> u64 { self.0.extract_u64(128) }
}

#[derive(Copy, Clone)]
struct TicketView(Bytes);

impl TicketView {
    #[inline(always)]
    fn payer(self) -> Address { Address::from_bytes_unchecked(self.0.extract(0, 32)) }
    #[inline(always)]
    fn principal(self) -> Address { Address::from_bytes_unchecked(self.0.extract(32, 32)) }
    #[inline(always)]
    fn depositor(self) -> Address { Address::from_bytes_unchecked(self.0.extract(64, 32)) }
    #[inline(always)]
    fn wallet(self) -> u64 { self.0.extract_u64(96) }
    #[inline(always)]
    fn provider(self) -> u64 { self.0.extract_u64(104) }
    #[inline(always)]
    fn asset(self) -> u64 { self.0.extract_u64(112) }
    #[inline(always)]
    fn amount(self) -> u64 { self.0.extract_u64(120) }
    #[inline(always)]
    fn fee_percentage(self) -> u64 { self.0.extract_u64(128) }
    #[inline(always)]
    fn expires_at(self) -> u64 { self.0.extract_u64(136) }
    #[inline(always)]
    fn pool(self) -> u64 { self.0.extract_u64(144) }
    #[inline(always)]
    fn subscription(self) -> u64 { self.0.extract_u64(152) }
    #[inline(always)]
    fn last_payment(self) -> u64 { self.0.extract_u64(160) }
}
impl FeeGeneratorState for InferenceNetwork {}

#[puya_sdk::contract(
    name = "InferenceNetwork",
)]
impl InferenceNetwork {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.unclaimed_deposits.set(0);
    }

    // ---- shared helpers ----

    fn get_escrow(&self, name: String) -> EscrowInfo {
        let wallet = get_akita_dao_wallet_app(self.akita_dao().value());
        let escrows: Array<EscrowInfo> =
            AbiCall::new(wallet, SEL_ARC58_GET_ESCROWS())
                .args((Array::<String>::from((name,)),))
                .submit_ret();
        let escrow = escrows.get(0);
        puya_sdk::logged_assert!(escrow.id != 0, "errNesc");
        escrow
    }

    fn opt_akita_escrow_in_and_send(&self, asset: u64, amount: u64) -> u64 {
        let wallet = get_akita_dao_wallet_app(self.akita_dao().value());
        let revenueManager = get_plugin_app_list(self.akita_dao().value()).revenueManager;
        let escrow = self.akita_dao_escrow().value();
        let escrow_info = self.get_escrow(escrow.name);
        puya_sdk::logged_assert!(escrow_info.id == escrow.app, "errWesc");

        // arc58_rekeyToPlugin(revenueManager, CallerTypeGlobal, escrow.name, [0], [])
        submit_app_call_with_args(
            wallet.0,
            SEL_ARC58_REKEY_TO_PLUGIN(),
            true,
            revenueManager,
            CALLER_TYPE_GLOBAL,
            escrow.name,
            Array::<u64>::from((0u64,)),
            Array::<(u64, u64)>::new(),
        );

        let opt_in_count = split_opt_in_count(
            AppId(escrow.app).address(),
            AssetId(asset),
        );
        let mbr_amount = global::asset_opt_in_min_balance() * opt_in_count;

        // payment covering the escrow opt-in, then RevenueManager optIn call
        itxn::next();
        itxn::field_receiver(AppId(escrow.app).address());
        itxn::field_amount(mbr_amount);
        itxn::field_type_enum(puya_sdk::TxnType::Payment);
        itxn::field_fee(0);

        itxn::next();
        itxn::field_application_id(AppId(revenueManager));
        itxn::field_application_args(SEL_OPTIN_PLUGIN_OPT_IN());
        push_itxn_arg(wallet.0);
        push_itxn_arg(true);
        push_itxn_arg(Array::<u64>::from((asset,)));
        itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
        itxn::field_fee(0);

        // arc58_verifyAuthAddress()
        itxn::next();
        itxn::field_application_id(wallet);
        itxn::field_application_args(SEL_ARC58_VERIFY_AUTH_ADDRESS());
        itxn::field_type_enum(puya_sdk::TxnType::ApplicationCall);
        itxn::field_fee(0);

        if amount > 0 {
            itxn::next();
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_asset_receiver(AppId(escrow.app).address());
            itxn::field_asset_amount(amount);
            itxn::field_type_enum(puya_sdk::TxnType::AssetTransfer);
            itxn::field_fee(0);
        }

        itxn::submit();
        mbr_amount
    }

    fn receive(&self, txn: Transaction, asset: u64) -> u64 {
        if asset == 0 {
            let pay = PaymentTxn::from_group_index(txn.group_index());
            puya_sdk::logged_assert!(
                pay.sender() == tx::sender()
                    && pay.receiver() == global::current_application_address()
                    && pay.close_remainder_to() == Address::zero()
                    && TransactionBase::rekey_to(pay) == Address::zero(),
                "errInbd"
            );
            return pay.amount();
        }
        let xfer = AssetTransferTxn::from_group_index(txn.group_index());
        puya_sdk::logged_assert!(
            xfer.sender() == tx::sender()
                && xfer.asset_receiver() == global::current_application_address()
                && xfer.xfer_asset().0 == asset
                && xfer.asset_sender() == Address::zero()
                && xfer.asset_close_to() == Address::zero()
                && TransactionBase::rekey_to(xfer) == Address::zero(),
            "errInbd"
        );
        xfer.asset_amount()
    }

    fn send(&self, receiver: Address, asset: u64, amount: u64) {
        if amount == 0 {
            return;
        }
        if asset == 0 {
            AbiPayment::new(receiver, amount).submit();
        } else {
            AbiAssetTransfer::new(AssetId(asset), receiver, amount).submit();
        }
    }

    fn metadata_cost(&self, metadata: String) -> u64 {
        let length = metadata.as_bytes().len();
        puya_sdk::logged_assert!(
            length > 0 && length <= INFERENCE_METADATA_MAX_BYTES,
            "errInbm"
        );
        INFERENCE_METADATA_BASE_MBR + 400 * length
    }

    fn require_admin(&self) {
        let admin = self.admin.value();
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akita_dao().value())
                || (admin != Address::zero() && tx::sender() == admin),
            "errInad"
        );
    }

    fn require_owner(&self, provider: u64) -> Address {
        let owner = self.must_get_provider(provider).owner();
        puya_sdk::logged_assert!(tx::sender() == owner, "errInow");
        owner
    }

    fn require_holds(&self, asset: u64) {
        puya_sdk::logged_assert!(
            asset == 0
                || global::current_application_address().is_opted_in_asset(AssetId(asset)),
            "errInoi"
        );
    }

    fn require_storage_payment(&self, payment: PaymentTxn, amount: u64) {
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == amount
                && payment.close_remainder_to() == Address::zero()
                && TransactionBase::rekey_to(payment) == Address::zero(),
            "errInbp"
        );
    }

    fn wallet_principal(&self, wallet: u64) -> Principal {
        let who = principal_of(self.akita_dao().value(), wallet);
        puya_sdk::logged_assert!(
            who.wallet != 0 && who.origin != Address::zero(),
            "errInwl"
        );
        who
    }

    fn new_ticket(
        &self,
        payer: Address,
        principal: Address,
        wallet: u64,
        depositor: Address,
        provider: u64,
        asset: u64,
        amount: u64,
        request: FixedBytes<32>,
        pool: u64,
        subscription: u64,
        lastPayment: u64,
    ) -> FixedBytes<32> {
        puya_sdk::logged_assert!(
            self.must_get_provider(provider).status() == PROVIDER_ACTIVE,
            "errInpi"
        );
        puya_sdk::logged_assert!(
            self.assets.exists(asset) && self.assets.get(asset).allowed == 1,
            "errInxa"
        );
        puya_sdk::logged_assert!(amount > 0, "errInzc");

        let mut percentage = get_inference_fees(self.akita_dao().value()).chargePercentage;
        if percentage > INFERENCE_MAX_FEE_PERCENTAGE {
            percentage = INFERENCE_MAX_FEE_PERCENTAGE;
        }
        let id = id_of(principal, request);
        puya_sdk::logged_assert!(!self.tickets.exists(id), "errInte");
        self.ticket_count.set(self.ticket_count.value() + 1);
        let expiresAt =
            global::latest_timestamp() + self.settings.value().settleWindow;
        self.tickets.set(
            id,
            Ticket {
                payer,
                principal,
                depositor,
                wallet,
                provider,
                asset,
                amount,
                feePercentage: percentage,
                expiresAt,
                pool,
                subscription,
                lastPayment,
            },
        );
        arc4::emit(InferenceTicketOpened {
            ticket: id,
            payer,
            principal,
            wallet,
            provider,
            asset,
            amount,
            request,
            expiresAt,
            pool,
        });
        id
    }

    fn pool_ticket(
        &self,
        pool: u64,
        info: PoolView,
        member: Address,
        wallet: u64,
        depositor: Address,
        subscription: SubscriptionKey,
        provider: u64,
        maxPrice: u64,
        request: FixedBytes<32>,
    ) -> FixedBytes<32> {
        puya_sdk::logged_assert!(
            self.pool_providers
                .exists(PoolProviderKey { pool, provider }),
            "errInpl"
        );
        let lastPayment = self.paid_subscription(info, subscription);
        let key = UsageKey {
            pool,
            subscriber: subscription.address,
            subscription: subscription.id,
        };
        let mut credit = info.credit();
        let mut used: u64 = 0;
        if self.usage.exists(key) {
            let u = self.usage.get(key);
            if u.lastPayment == lastPayment {
                used = u.used;
            }
        } else {
            puya_sdk::logged_assert!(credit >= INFERENCE_USAGE_MBR, "errInpx");
            credit -= INFERENCE_USAGE_MBR;
        }
        if depositor == Address::zero() {
            puya_sdk::logged_assert!(credit >= INFERENCE_TICKET_MBR, "errInpx");
            credit -= INFERENCE_TICKET_MBR;
        }
        puya_sdk::logged_assert!(
            maxPrice <= info.balance() && used + maxPrice <= info.per_payment(),
            "errInpx"
        );
        self.usage.set(
            key,
            Usage {
                lastPayment,
                used: used + maxPrice,
            },
        );
        let new_balance = info.balance() - maxPrice;
        self.pools.modify(pool, move |mut p| {
            p.credit = credit;
            p.balance = new_balance;
            p
        });
        self.new_ticket(
            subscription.address,
            member,
            wallet,
            depositor,
            provider,
            info.asset(),
            maxPrice,
            request,
            pool,
            subscription.id,
            lastPayment,
        )
    }

    fn paid_subscription(&self, info: PoolView, subscription: SubscriptionKey) -> u64 {
        let subscriptions = get_akita_app_list(self.akita_dao().value()).subscriptions;
        let sub: SubscriptionInfoWithExistence =
            AbiCall::new(AppId(subscriptions), SEL_SUBSCRIPTIONS_GET_SUBSCRIPTION())
                .args((subscription,))
                .submit_ret();
        puya_sdk::logged_assert!(
            sub.exists
                && sub.serviceID == info.service_id()
                && sub.recipient == info.merchant()
                && sub.interval != 0
                && sub.startDate <= global::latest_timestamp(),
            "errInns"
        );
        let shutdown = AbiCall::new(AppId(subscriptions), SEL_SUBSCRIPTIONS_IS_SHUTDOWN())
            .args((info.merchant(), info.service_id()))
            .submit_ret::<bool>();
        puya_sdk::logged_assert!(
            !shutdown && subscription_paid_up(sub.startDate, sub.interval, sub.lastPayment),
            "errInns"
        );
        sub.lastPayment
    }

    fn refund(&self, info: TicketView, amount: u64) {
        if info.depositor() == Address::zero() {
            self.pools.modify(info.pool(), |mut p| {
                p.credit = p.credit + INFERENCE_TICKET_MBR;
                p
            });
        } else if info.pool() == 0 && self.can_receive(info.depositor(), 0) {
            AbiPayment::new(info.depositor(), INFERENCE_TICKET_MBR).submit();
        } else if self.can_receive(info.principal(), 0) {
            AbiPayment::new(info.principal(), INFERENCE_TICKET_MBR).submit();
        } else {
            self.unclaimed_deposits
                .set(self.unclaimed_deposits.value() + INFERENCE_TICKET_MBR);
        }
        if info.pool() == 0 {
            if self.can_receive(info.payer(), info.asset()) {
                self.send(info.payer(), info.asset(), amount);
            } else if self.can_receive(info.principal(), info.asset()) {
                self.send(info.principal(), info.asset(), amount);
            } else {
                self.assets.modify(info.asset(), move |mut a| {
                    a.fees = a.fees + amount;
                    a
                });
            }
            return;
        }
        self.pools.modify(info.pool(), move |mut p| {
            p.balance = p.balance + amount;
            p
        });
        let key = UsageKey {
            pool: info.pool(),
            subscriber: info.payer(),
            subscription: info.subscription(),
        };
        if self.usage.get(key).lastPayment == info.last_payment() {
            let used = self.usage.get(key).used;
            let new_used = if used > amount { used - amount } else { 0 };
            self.usage.modify(key, move |mut u| {
                u.used = new_used;
                u
            });
        }
    }

    fn can_receive(&self, account: Address, asset: u64) -> bool {
        let (balance, exists) = intrinsics::acct_params_balance(account);
        if !exists || balance == 0 {
            return false;
        }
        if asset == 0 {
            return true;
        }
        let (frozen, holds) = intrinsics::asset_holding_frozen(account, AssetId(asset));
        holds && !frozen
    }

    fn must_get_pool(&self, pool: u64) -> PoolView {
        let key = self.pools.box_key(pool);
        let (raw, exists) = intrinsics::box_get(key);
        puya_sdk::logged_assert!(exists, "errInno");
        PoolView(raw)
    }

    fn require_sponsor(&self, pool: u64) -> PoolView {
        let info = self.must_get_pool(pool);
        puya_sdk::logged_assert!(tx::sender() == info.sponsor(), "errInsp");
        info
    }

    fn must_get_ticket(&self, ticket: FixedBytes<32>) -> TicketView {
        let key = self.tickets.box_key(ticket);
        let (raw, exists) = intrinsics::box_get(key);
        puya_sdk::logged_assert!(exists, "errInnt");
        TicketView(raw)
    }

    fn must_get_provider(&self, provider: u64) -> ProviderView {
        let key = self.providers.box_key(provider);
        let (raw, exists) = intrinsics::box_get(key);
        puya_sdk::logged_assert!(exists, "errInnp");
        ProviderView(raw)
    }

    fn escrow_opt_in_cost(&self, asset: u64) -> u64 {
        global::asset_opt_in_min_balance()
            * split_opt_in_count(
                AppId(self.akita_dao_escrow().value().app).address(),
                AssetId(asset),
            )
    }

    // ---- lifecycle ----

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64, admin: Address) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.admin.set(admin);
        self.akita_dao_escrow().set(EscrowConfig {
            name: String::empty(),
            app: 0,
        });
        self.settings.set(InferenceSettings {
            unbondDelay: INFERENCE_MIN_UNBOND_DELAY * 2,
            settleWindow: 3_600,
            openRegistration: false,
        });
        self.provider_count.set(0);
        self.ticket_count.set(0);
        self.pool_count.set(0);
    }

    // ---- admin ----

    #[puya_sdk::method]
    pub fn setAdmin(&self, admin: Address) {
        self.require_admin();
        self.admin.set(admin);
    }

    #[puya_sdk::method]
    pub fn setSettings(&self, settings: InferenceSettings) {
        self.require_admin();
        puya_sdk::logged_assert!(
            !settings.openRegistration
                || get_inference_fees(self.akita_dao().value()).providerBond > 0,
            "errInnb"
        );
        puya_sdk::logged_assert!(
            settings.settleWindow >= INFERENCE_MIN_SETTLE_WINDOW
                && settings.settleWindow <= INFERENCE_MAX_SETTLE_WINDOW,
            "errInbw"
        );
        puya_sdk::logged_assert!(
            settings.unbondDelay >= INFERENCE_MIN_UNBOND_DELAY
                && settings.unbondDelay <= INFERENCE_MAX_UNBOND_DELAY,
            "errInbw"
        );
        self.settings.set(settings);
    }

    #[puya_sdk::method]
    pub fn setPaymentAsset(
        &self,
        payment: PaymentTxn,
        asset: u64,
        allowed: bool,
    ) {
        self.require_admin();
        self.require_holds(asset);
        let allowed_value = if allowed { 1 } else { 0 };
        if self.assets.exists(asset) {
            self.require_storage_payment(payment, 0);
            self.assets.modify(asset, move |mut a| {
                a.allowed = allowed_value;
                a
            });
        } else {
            self.require_storage_payment(payment, INFERENCE_ASSET_MBR);
            self.assets.set(
                asset,
                PaymentAsset {
                    allowed: allowed_value,
                    fees: 0,
                },
            );
        }
    }

    #[puya_sdk::method(events = ["InferenceProviderStatus"])]
    pub fn setProviderStatus(&self, provider: u64, status: u64) {
        self.require_admin();
        let current = self.must_get_provider(provider).status();
        puya_sdk::logged_assert!(
            (status == PROVIDER_ACTIVE
                && (current == PROVIDER_PENDING || current == PROVIDER_PAUSED))
                || (status == PROVIDER_PAUSED
                    && (current == PROVIDER_PENDING
                        || current == PROVIDER_ACTIVE
                        || current == PROVIDER_FROZEN))
                || (status == PROVIDER_FROZEN
                    && current != PROVIDER_FROZEN
                    && current != PROVIDER_EXITED),
            "errInbs"
        );
        self.providers.modify(provider, move |mut p| {
            p.status = status;
            p
        });
        arc4::emit(InferenceProviderStatus { provider, status });
    }

    #[puya_sdk::method(events = ["InferenceSlashed"])]
    pub fn slash(&self, provider: u64, amount: u64, receiver: Address) {
        self.require_admin();
        let info = self.must_get_provider(provider);
        puya_sdk::logged_assert!(amount <= info.bond(), "errInsh");
        self.providers.modify(provider, move |mut p| {
            p.bond = info.bond() - amount;
            p
        });
        self.send(receiver, info.bond_asset(), amount);
        arc4::emit(InferenceSlashed {
            provider,
            asset: info.bond_asset(),
            amount,
            receiver,
        });
    }

    // ---- anyone ----

    #[puya_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        self.require_storage_payment(payment, global::asset_opt_in_min_balance());
        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();
    }

    #[puya_sdk::method]
    pub fn optInDaoEscrow(&self, payment: PaymentTxn, asset: u64) {
        puya_sdk::logged_assert!(self.akita_dao_escrow().value().app != 0, "errInne");
        let cost = self.escrow_opt_in_cost(asset);
        self.require_storage_payment(payment, cost);
        if cost > 0 {
            self.opt_akita_escrow_in_and_send(asset, 0);
        }
    }

    #[puya_sdk::method]
    pub fn sweepFees(&self, asset: u64) -> u64 {
        let escrow_id = self.akita_dao_escrow().value().app;
        let condition = if escrow_id != 0 {
            if asset == 0 {
                true
            } else {
                AppId(escrow_id)
                    .address()
                    .is_opted_in_asset(AssetId(asset))
            }
        } else {
            false
        };
        puya_sdk::logged_assert!(condition, "errInne");
        let mut fees = self.assets.get(asset).fees;
        self.assets.modify(asset, |mut a| {
            a.fees = 0;
            a
        });
        if asset == 0 {
            fees = fees + self.unclaimed_deposits.value();
            self.unclaimed_deposits.set(0);
        }
        let escrow_addr = AppId(escrow_id).address();
        self.send(escrow_addr, asset, fees);
        fees
    }

    // ---- providers ----

    #[puya_sdk::method(events = ["InferenceProviderRegistered"])]
    pub fn registerProvider(
        &self,
        payment: PaymentTxn,
        bond: Transaction,
        claimer: Address,
        payout: Address,
        metadata: String,
    ) -> u64 {
        let settings = self.settings.value();
        let bondAsset = get_akita_assets(self.akita_dao().value()).akta;
        puya_sdk::logged_assert!(
            claimer != Address::zero() && payout != Address::zero(),
            "errInza"
        );
        self.require_storage_payment(
            payment,
            INFERENCE_PROVIDER_MBR + self.metadata_cost(metadata),
        );
        let amount = self.receive(bond, bondAsset);
        let floor = get_inference_fees(self.akita_dao().value()).providerBond;
        puya_sdk::logged_assert!(amount >= floor, "errInbl");
        puya_sdk::logged_assert!(
            !settings.openRegistration || floor > 0,
            "errInnb"
        );

        let id = self.provider_count.value() + 1;
        self.provider_count.set(id);
        let status = if settings.openRegistration {
            PROVIDER_ACTIVE
        } else {
            PROVIDER_PENDING
        };
        self.providers.set(
            id,
            Provider {
                owner: tx::sender(),
                claimer,
                payout,
                bond: amount,
                bondAsset,
                status,
                unbondAt: 0,
            },
        );
        self.metadata.set(id, metadata);
        arc4::emit(InferenceProviderRegistered {
            provider: id,
            owner: tx::sender(),
            status,
            bond: amount,
        });
        id
    }

    #[puya_sdk::method]
    pub fn updateProvider(&self, provider: u64, claimer: Address, payout: Address) {
        let _ = self.require_owner(provider);
        puya_sdk::logged_assert!(
            claimer != Address::zero() && payout != Address::zero(),
            "errInza"
        );
        self.providers.modify(provider, move |mut p| {
            p.claimer = claimer;
            p.payout = payout;
            p
        });
    }

    #[puya_sdk::method]
    pub fn setMetadata(&self, payment: PaymentTxn, provider: u64, metadata: String) {
        let owner = self.require_owner(provider);
        self.require_storage_payment(payment, self.metadata_cost(metadata));
        let refund = self.metadata_cost(self.metadata.get(provider));
        self.metadata.delete(provider);
        self.metadata.set(provider, metadata);
        AbiPayment::new(owner, refund).submit();
    }

    #[puya_sdk::method]
    pub fn setAttestation(
        &self,
        payment: PaymentTxn,
        provider: u64,
        attestation: Attestation,
    ) {
        self.require_owner(provider);
        let cost = if self.attestations.exists(provider) {
            0
        } else {
            INFERENCE_ATTESTATION_MBR
        };
        self.require_storage_payment(payment, cost);
        self.attestations.set(provider, attestation);
    }

    #[puya_sdk::method]
    pub fn addBond(&self, provider: u64, bond: Transaction) {
        let info = self.must_get_provider(provider);
        puya_sdk::logged_assert!(
            info.status() != PROVIDER_UNBONDING && info.status() != PROVIDER_EXITED,
            "errInub"
        );
        let amount = self.receive(bond, info.bond_asset());
        self.providers.modify(provider, move |mut p| {
            p.bond = info.bond() + amount;
            p
        });
    }

    #[puya_sdk::method(events = ["InferenceProviderStatus"])]
    pub fn beginUnbond(&self, provider: u64) {
        self.require_owner(provider);
        let status = self.providers.get(provider).status;
        puya_sdk::logged_assert!(
            status != PROVIDER_UNBONDING && status != PROVIDER_EXITED,
            "errInub"
        );
        puya_sdk::logged_assert!(status != PROVIDER_FROZEN, "errInfz");
        let unbond_at =
            global::latest_timestamp() + self.settings.value().unbondDelay;
        self.providers.modify(provider, move |mut p| {
            p.status = PROVIDER_UNBONDING;
            p.unbondAt = unbond_at;
            p
        });
        arc4::emit(InferenceProviderStatus {
            provider,
            status: PROVIDER_UNBONDING,
        });
    }

    #[puya_sdk::method(events = ["InferenceProviderStatus"])]
    pub fn withdrawBond(&self, provider: u64) {
        let owner = self.require_owner(provider);
        let info = self.providers.get(provider);
        puya_sdk::logged_assert!(
            info.status == PROVIDER_UNBONDING
                && global::latest_timestamp() >= info.unbondAt,
            "errInub"
        );
        self.providers.modify(provider, |mut p| {
            p.bond = 0;
            p.status = PROVIDER_EXITED;
            p
        });
        self.send(owner, info.bondAsset, info.bond);
        arc4::emit(InferenceProviderStatus {
            provider,
            status: PROVIDER_EXITED,
        });
    }

    // ---- tickets ----

    #[puya_sdk::method(events = ["InferenceTicketOpened"])]
    pub fn open(
        &self,
        payment: PaymentTxn,
        lock: Transaction,
        provider: u64,
        asset: u64,
        request: FixedBytes<32>,
        wallet: u64,
    ) -> FixedBytes<32> {
        let who = self.wallet_principal(wallet);
        self.require_storage_payment(payment, INFERENCE_TICKET_MBR);
        let amount = self.receive(lock, asset);
        self.new_ticket(
            tx::sender(),
            who.principal,
            who.wallet,
            tx::sender(),
            provider,
            asset,
            amount,
            request,
            0,
            0,
            0,
        )
    }

    // ---- sponsor pools ----

    #[puya_sdk::method]
    pub fn createPool(
        &self,
        payment: PaymentTxn,
        asset: u64,
        allocator: Address,
        merchant: Address,
        serviceID: u64,
        perPayment: u64,
    ) -> u64 {
        puya_sdk::logged_assert!(
            self.assets.exists(asset) && self.assets.get(asset).allowed == 1,
            "errInxa"
        );
        puya_sdk::logged_assert!(
            serviceID != 0 && merchant != Address::zero(),
            "errInpe"
        );
        puya_sdk::logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() >= INFERENCE_POOL_MBR
                && payment.close_remainder_to() == Address::zero()
                && TransactionBase::rekey_to(payment) == Address::zero(),
            "errInbp"
        );
        let id = self.pool_count.value() + 1;
        self.pool_count.set(id);
        self.pools.set(
            id,
            Pool {
                sponsor: tx::sender(),
                allocator,
                merchant,
                asset,
                balance: 0,
                serviceID,
                perPayment,
                credit: payment.amount() - INFERENCE_POOL_MBR,
            },
        );
        id
    }

    #[puya_sdk::method]
    pub fn fundPool(&self, pool: u64, transfer: Transaction) {
        let info = self.must_get_pool(pool);
        let amount = self.receive(transfer, info.asset());
        self.pools.modify(pool, move |mut p| {
            p.balance = info.balance() + amount;
            p
        });
    }

    #[puya_sdk::method]
    pub fn addPoolCredit(&self, pool: u64, payment: Transaction) {
        let info = self.must_get_pool(pool);
        let amount = self.receive(payment, 0);
        self.pools.modify(pool, move |mut p| {
            p.credit = info.credit() + amount;
            p
        });
    }

    #[puya_sdk::method]
    pub fn updatePool(&self, pool: u64, allocator: Address, perPayment: u64) {
        let _ = self.require_sponsor(pool);
        self.pools.modify(pool, move |mut p| {
            p.allocator = allocator;
            p.perPayment = perPayment;
            p
        });
    }

    #[puya_sdk::method]
    pub fn setPoolProvider(
        &self,
        payment: PaymentTxn,
        pool: u64,
        provider: u64,
        allowed: bool,
    ) {
        let info = self.require_sponsor(pool);
        let key = PoolProviderKey { pool, provider };
        let listed = self.pool_providers.exists(key);
        if allowed && !listed {
            let _ = self.must_get_provider(provider);
            self.require_storage_payment(payment, INFERENCE_POOL_PROVIDER_MBR);
            self.pool_providers.set(key, 1);
            return;
        }
        self.require_storage_payment(payment, 0);
        if !allowed && listed {
            self.pool_providers.delete(key);
            AbiPayment::new(info.sponsor(), INFERENCE_POOL_PROVIDER_MBR).submit();
        }
    }

    #[puya_sdk::method]
    pub fn withdrawPool(&self, pool: u64, amount: u64, credit: u64) {
        let info = self.require_sponsor(pool);
        puya_sdk::logged_assert!(
            amount <= info.balance() && credit <= info.credit(),
            "errInpx"
        );
        self.pools.modify(pool, move |mut p| {
            p.balance = info.balance() - amount;
            p.credit = info.credit() - credit;
            p
        });
        self.send(info.sponsor(), info.asset(), amount);
        self.send(info.sponsor(), 0, credit);
    }

    #[puya_sdk::method(events = ["InferenceTicketOpened"])]
    pub fn openPooled(
        &self,
        payment: PaymentTxn,
        pool: u64,
        provider: u64,
        maxPrice: u64,
        request: FixedBytes<32>,
        subscription: SubscriptionKey,
        wallet: u64,
    ) -> FixedBytes<32> {
        let info = self.must_get_pool(pool);
        let who = self.wallet_principal(wallet);
        let ctx = (who.principal, who.wallet, who.spender);
        puya_sdk::logged_assert!(
            ctx_owns_of(self.akita_dao().value(), ctx, subscription.address),
            "errInpd"
        );
        self.require_storage_payment(payment, INFERENCE_TICKET_MBR);
        self.pool_ticket(
            pool,
            info,
            who.principal,
            who.wallet,
            tx::sender(),
            subscription,
            provider,
            maxPrice,
            request,
        )
    }

    #[puya_sdk::method(events = ["InferenceTicketOpened"])]
    pub fn openSponsored(
        &self,
        pool: u64,
        member: Address,
        memberWallet: u64,
        provider: u64,
        maxPrice: u64,
        request: FixedBytes<32>,
        subscription: SubscriptionKey,
    ) -> FixedBytes<32> {
        let info = self.must_get_pool(pool);
        puya_sdk::logged_assert!(
            info.allocator() != Address::zero() && tx::sender() == info.allocator(),
            "errInpd"
        );
        puya_sdk::logged_assert!(
            memberWallet != 0
                && member == AppId(memberWallet).address()
                && owns_at_rest_of(self.akita_dao().value(), memberWallet, member),
            "errInwl"
        );
        puya_sdk::logged_assert!(
            subscription.address == member
                || owns_at_rest_of(
                    self.akita_dao().value(),
                    memberWallet,
                    subscription.address
                ),
            "errInpd"
        );
        self.pool_ticket(
            pool,
            info,
            member,
            memberWallet,
            Address::zero(),
            subscription,
            provider,
            maxPrice,
            request,
        )
    }

    #[puya_sdk::method(events = ["InferenceTicketSettled"])]
    pub fn settle(&self, ticket: FixedBytes<32>, cost: u64) -> u64 {
        let info = self.must_get_ticket(ticket);
        let provider = self.must_get_provider(info.provider());
        puya_sdk::logged_assert!(
            tx::sender() == provider.claimer(),
            "errIncl"
        );
        puya_sdk::logged_assert!(
            provider.status() != PROVIDER_FROZEN,
            "errInfz"
        );
        puya_sdk::logged_assert!(
            global::latest_timestamp() < info.expires_at(),
            "errInex"
        );
        puya_sdk::logged_assert!(cost <= info.amount(), "errInol");

        let fee = divw(cost, info.fee_percentage(), INFERENCE_FEE_DIVISOR);
        let paid = cost - fee;
        if fee > 0 {
            self.assets.modify(info.asset(), move |mut a| {
                a.fees = a.fees + fee;
                a
            });
        }
        self.tickets.delete(ticket);
        self.send(provider.payout(), info.asset(), paid);
        self.refund(info, info.amount() - cost);
        arc4::emit(InferenceTicketSettled {
            ticket,
            principal: info.principal(),
            wallet: info.wallet(),
            provider: info.provider(),
            cost,
            paid,
            fee,
        });
        paid
    }

    #[puya_sdk::method(events = ["InferenceTicketSettled"])]
    pub fn refundExpired(&self, ticket: FixedBytes<32>) {
        let info = self.must_get_ticket(ticket);
        puya_sdk::logged_assert!(
            global::latest_timestamp() >= info.expires_at(),
            "errInnx"
        );
        self.tickets.delete(ticket);
        self.refund(info, info.amount());
        arc4::emit(InferenceTicketSettled {
            ticket,
            principal: info.principal(),
            wallet: info.wallet(),
            provider: info.provider(),
            cost: 0,
            paid: 0,
            fee: 0,
        });
    }

    // ---- read only ----

    #[puya_sdk::method(readonly)]
    pub fn getProvider(&self, provider: u64) -> Provider {
        arc4::decode_unchecked::<Provider>(self.must_get_provider(provider).0)
    }

    #[puya_sdk::method(readonly)]
    pub fn ticketId(&self, principal: Address, request: FixedBytes<32>) -> FixedBytes<32> {
        id_of(principal, request)
    }

    #[puya_sdk::method(readonly)]
    pub fn getTicket(&self, ticket: FixedBytes<32>) -> Ticket {
        arc4::decode_unchecked::<Ticket>(self.must_get_ticket(ticket).0)
    }

    #[puya_sdk::method(readonly)]
    pub fn getPool(&self, pool: u64) -> Pool {
        arc4::decode_unchecked::<Pool>(self.must_get_pool(pool).0)
    }

    #[puya_sdk::method(readonly)]
    pub fn poolUsage(&self, pool: u64, subscription: SubscriptionKey) -> Usage {
        let key = UsageKey {
            pool,
            subscriber: subscription.address,
            subscription: subscription.id,
        };
        if !self.usage.exists(key) {
            return Usage {
                lastPayment: 0,
                used: 0,
            };
        }
        self.usage.get(key)
    }

    #[puya_sdk::method(readonly)]
    pub fn poolPays(&self, pool: u64, provider: u64) -> bool {
        self.pool_providers
            .exists(PoolProviderKey { pool, provider })
    }

    #[puya_sdk::method(readonly)]
    pub fn escrowOptInCost(&self, asset: u64) -> u64 {
        self.escrow_opt_in_cost(asset)
    }

    #[puya_sdk::method(readonly)]
    pub fn providerCost(&self, metadata: String) -> u64 {
        INFERENCE_PROVIDER_MBR + self.metadata_cost(metadata)
    }

}

impl FeeGeneratorBase for InferenceNetwork {}

fn id_of(principal: Address, request: FixedBytes<32>) -> FixedBytes<32> {
    FixedBytes::<32>::from_bytes_unchecked(puya_sdk::crypto::sha256(
        principal.as_bytes().concat(request.as_bytes()),
    ))
}
