//! Port of Akita's `InferenceNetwork` (`inference/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiAssetTransfer, AbiCall, AbiPayment};
use avm_sdk::gtxn::{AssetTransferTxn, PaymentTxn, Transaction, TransactionBase};
use avm_sdk::{
    Address, AppId, Array, AssetId, BoxMap, Bytes, FixedBytes, GlobalState, String, global,
    intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "InferenceNetwork",
    state_totals(global_bytes = 4, global_uints = 5, local_bytes = 0, local_uints = 0)
)]
pub struct InferenceNetwork {
    #[state(key = "admin")]
    admin: GlobalState<Address>,
    #[state(key = "settings")]
    settings: GlobalState<InferenceSettings>,
    #[state(key = "providers")]
    providerCount: GlobalState<u64>,
    #[state(key = "tickets")]
    ticketCount: GlobalState<u64>,
    #[state(key = "pools")]
    poolCount: GlobalState<u64>,
    #[state(key = "deposits")]
    unclaimedDeposits: GlobalState<u64>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,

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
    #[state(key_prefix = "q")]
    poolProviders: BoxMap<PoolProviderKey, u64>,
    #[state(key_prefix = "u")]
    usage: BoxMap<UsageKey, Usage>,
    #[state(key_prefix = "x")]
    assets: BoxMap<u64, PaymentAsset>,
}

#[avm_sdk::contract(name = "InferenceNetwork")]
impl InferenceNetwork {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.unclaimedDeposits.set(0);
    }

    // ---- shared helpers ----

    fn get_escrow(&self, name: String) -> EscrowInfo {
        let wallet = get_akita_dao_wallet_app(self.akitaDAO.value());
        let escrows: Array<EscrowInfo> =
            AbiCall::new(wallet, SEL_ARC58_GET_ESCROWS)
                .args((Array::<String>::from((name,)),))
                .submit_ret();
        let escrow = escrows.get(0);
        avm_sdk::logged_assert!(escrow.id != 0, "errNesc");
        escrow
    }

    fn opt_akita_escrow_in_and_send(&self, asset: u64, amount: u64) -> u64 {
        let wallet = get_akita_dao_wallet_app(self.akitaDAO.value());
        let revenueManager = get_plugin_app_list(self.akitaDAO.value()).revenueManager;
        let escrow = self.akitaDAOEscrow.value();
        let escrow_info = self.get_escrow(escrow.name);
        avm_sdk::logged_assert!(escrow_info.id == escrow.app, "errWesc");

        // arc58_rekeyToPlugin(revenueManager, CallerTypeGlobal, escrow.name, [0], [])
        submit_app_call_with_args(
            wallet.0,
            SEL_ARC58_REKEY_TO_PLUGIN,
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
        itxn::field_type_enum(avm_sdk::TxnType::Payment);
        itxn::field_fee(0);

        itxn::next();
        itxn::field_application_id(AppId(revenueManager));
        itxn::field_application_args(Bytes::from_slice(SEL_OPTIN_PLUGIN_OPT_IN));
        push_itxn_arg(wallet.0);
        push_itxn_arg(true);
        push_itxn_arg(Array::<u64>::from((asset,)));
        itxn::field_type_enum(avm_sdk::TxnType::ApplicationCall);
        itxn::field_fee(0);

        // arc58_verifyAuthAddress()
        itxn::next();
        itxn::field_application_id(wallet);
        itxn::field_application_args(Bytes::from_slice(SEL_ARC58_VERIFY_AUTH_ADDRESS));
        itxn::field_type_enum(avm_sdk::TxnType::ApplicationCall);
        itxn::field_fee(0);

        if amount > 0 {
            itxn::next();
            itxn::field_xfer_asset(AssetId(asset));
            itxn::field_asset_receiver(AppId(escrow.app).address());
            itxn::field_asset_amount(amount);
            itxn::field_type_enum(avm_sdk::TxnType::AssetTransfer);
            itxn::field_fee(0);
        }

        itxn::submit();
        mbr_amount
    }

    fn receive(&self, txn: Transaction, asset: u64) -> u64 {
        if asset == 0 {
            let pay = PaymentTxn::from_group_index(txn.group_index());
            avm_sdk::logged_assert!(
                pay.sender() == tx::sender()
                    && pay.receiver() == global::current_application_address()
                    && pay.close_remainder_to() == Address::zero()
                    && TransactionBase::rekey_to(pay) == Address::zero(),
                "errInbd"
            );
            return pay.amount();
        }
        let xfer = AssetTransferTxn::from_group_index(txn.group_index());
        avm_sdk::logged_assert!(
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
        avm_sdk::logged_assert!(
            length > 0 && length <= INFERENCE_METADATA_MAX_BYTES,
            "errInbm"
        );
        INFERENCE_METADATA_BASE_MBR + 400 * length
    }

    fn require_admin(&self) {
        let admin = self.admin.value();
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value())
                || (admin != Address::zero() && tx::sender() == admin),
            "errInad"
        );
    }

    fn require_owner(&self, provider: u64) -> Address {
        let owner = self.must_get_provider(provider).owner;
        avm_sdk::logged_assert!(tx::sender() == owner, "errInow");
        owner
    }

    fn require_holds(&self, asset: u64) {
        avm_sdk::logged_assert!(
            asset == 0
                || global::current_application_address().is_opted_in_asset(AssetId(asset)),
            "errInoi"
        );
    }

    fn require_storage_payment(&self, payment: PaymentTxn, amount: u64) {
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() == amount
                && payment.close_remainder_to() == Address::zero()
                && TransactionBase::rekey_to(payment) == Address::zero(),
            "errInbp"
        );
    }

    fn wallet_principal(&self, wallet: u64) -> Principal {
        let who = principal_of(self.akitaDAO.value(), wallet);
        avm_sdk::logged_assert!(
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
        avm_sdk::logged_assert!(
            self.must_get_provider(provider).status == PROVIDER_ACTIVE,
            "errInpi"
        );
        avm_sdk::logged_assert!(
            self.assets.exists(asset) && self.assets.get(asset).allowed == 1,
            "errInxa"
        );
        avm_sdk::logged_assert!(amount > 0, "errInzc");

        let mut percentage = get_inference_fees(self.akitaDAO.value()).chargePercentage;
        if percentage > INFERENCE_MAX_FEE_PERCENTAGE {
            percentage = INFERENCE_MAX_FEE_PERCENTAGE;
        }
        let id = id_of(principal, request);
        avm_sdk::logged_assert!(!self.tickets.exists(id), "errInte");
        self.ticketCount.set(self.ticketCount.value() + 1);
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
        info: Pool,
        member: Address,
        wallet: u64,
        depositor: Address,
        subscription: SubscriptionKey,
        provider: u64,
        maxPrice: u64,
        request: FixedBytes<32>,
    ) -> FixedBytes<32> {
        avm_sdk::logged_assert!(
            self.poolProviders
                .exists(PoolProviderKey { pool, provider }),
            "errInpl"
        );
        let lastPayment = self.paid_subscription(info, subscription);
        let key = UsageKey {
            pool,
            subscriber: subscription.address,
            subscription: subscription.id,
        };
        let mut credit = info.credit;
        let mut used: u64 = 0;
        if self.usage.exists(key) {
            let u = self.usage.get(key);
            if u.lastPayment == lastPayment {
                used = u.used;
            }
        } else {
            avm_sdk::logged_assert!(credit >= INFERENCE_USAGE_MBR, "errInpx");
            credit -= INFERENCE_USAGE_MBR;
        }
        if depositor == Address::zero() {
            avm_sdk::logged_assert!(credit >= INFERENCE_TICKET_MBR, "errInpx");
            credit -= INFERENCE_TICKET_MBR;
        }
        avm_sdk::logged_assert!(
            maxPrice <= info.balance && used + maxPrice <= info.perPayment,
            "errInpx"
        );
        self.usage.set(
            key,
            Usage {
                lastPayment,
                used: used + maxPrice,
            },
        );
        let new_balance = info.balance - maxPrice;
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
            info.asset,
            maxPrice,
            request,
            pool,
            subscription.id,
            lastPayment,
        )
    }

    fn paid_subscription(&self, info: Pool, subscription: SubscriptionKey) -> u64 {
        let subscriptions = get_akita_app_list(self.akitaDAO.value()).subscriptions;
        let sub: SubscriptionInfoWithExistence =
            AbiCall::new(AppId(subscriptions), SEL_SUBSCRIPTIONS_GET_SUBSCRIPTION)
                .args((subscription,))
                .submit_ret();
        avm_sdk::logged_assert!(
            sub.exists
                && sub.serviceID == info.serviceID
                && sub.recipient == info.merchant
                && sub.interval != 0
                && sub.startDate <= global::latest_timestamp(),
            "errInns"
        );
        let shutdown = AbiCall::new(AppId(subscriptions), SEL_SUBSCRIPTIONS_IS_SHUTDOWN)
            .args((info.merchant, info.serviceID))
            .submit_ret::<bool>();
        avm_sdk::logged_assert!(
            !shutdown && subscription_paid_up(sub.startDate, sub.interval, sub.lastPayment),
            "errInns"
        );
        sub.lastPayment
    }

    fn refund(&self, info: Ticket, amount: u64) {
        if info.depositor == Address::zero() {
            self.pools.modify(info.pool, |mut p| {
                p.credit = p.credit + INFERENCE_TICKET_MBR;
                p
            });
        } else if info.pool == 0 && self.can_receive(info.depositor, 0) {
            AbiPayment::new(info.depositor, INFERENCE_TICKET_MBR).submit();
        } else if self.can_receive(info.principal, 0) {
            AbiPayment::new(info.principal, INFERENCE_TICKET_MBR).submit();
        } else {
            self.unclaimedDeposits
                .set(self.unclaimedDeposits.value() + INFERENCE_TICKET_MBR);
        }
        if info.pool == 0 {
            if self.can_receive(info.payer, info.asset) {
                self.send(info.payer, info.asset, amount);
            } else if self.can_receive(info.principal, info.asset) {
                self.send(info.principal, info.asset, amount);
            } else {
                self.assets.modify(info.asset, move |mut a| {
                    a.fees = a.fees + amount;
                    a
                });
            }
            return;
        }
        self.pools.modify(info.pool, move |mut p| {
            p.balance = p.balance + amount;
            p
        });
        let key = UsageKey {
            pool: info.pool,
            subscriber: info.payer,
            subscription: info.subscription,
        };
        if self.usage.get(key).lastPayment == info.lastPayment {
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

    fn must_get_pool(&self, pool: u64) -> Pool {
        avm_sdk::logged_assert!(self.pools.exists(pool), "errInno");
        self.pools.get(pool)
    }

    fn require_sponsor(&self, pool: u64) -> Pool {
        let info = self.must_get_pool(pool);
        avm_sdk::logged_assert!(tx::sender() == info.sponsor, "errInsp");
        info
    }

    fn must_get_ticket(&self, ticket: FixedBytes<32>) -> Ticket {
        avm_sdk::logged_assert!(self.tickets.exists(ticket), "errInnt");
        self.tickets.get(ticket)
    }

    fn must_get_provider(&self, provider: u64) -> Provider {
        avm_sdk::logged_assert!(self.providers.exists(provider), "errInnp");
        self.providers.get(provider)
    }

    fn escrow_opt_in_cost(&self, asset: u64) -> u64 {
        global::asset_opt_in_min_balance()
            * split_opt_in_count(
                AppId(self.akitaDAOEscrow.value().app).address(),
                AssetId(asset),
            )
    }

    // ---- lifecycle ----

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64, admin: Address) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.admin.set(admin);
        self.akitaDAOEscrow.set(EscrowConfig {
            name: String::empty(),
            app: 0,
        });
        self.settings.set(InferenceSettings {
            unbondDelay: INFERENCE_MIN_UNBOND_DELAY * 2,
            settleWindow: 3_600,
            openRegistration: false,
        });
        self.providerCount.set(0);
        self.ticketCount.set(0);
        self.poolCount.set(0);
    }

    // ---- admin ----

    #[avm_sdk::method]
    pub fn setAdmin(&self, admin: Address) {
        self.require_admin();
        self.admin.set(admin);
    }

    #[avm_sdk::method]
    pub fn setSettings(&self, settings: InferenceSettings) {
        self.require_admin();
        avm_sdk::logged_assert!(
            !settings.openRegistration
                || get_inference_fees(self.akitaDAO.value()).providerBond > 0,
            "errInnb"
        );
        avm_sdk::logged_assert!(
            settings.settleWindow >= INFERENCE_MIN_SETTLE_WINDOW
                && settings.settleWindow <= INFERENCE_MAX_SETTLE_WINDOW,
            "errInbw"
        );
        avm_sdk::logged_assert!(
            settings.unbondDelay >= INFERENCE_MIN_UNBOND_DELAY
                && settings.unbondDelay <= INFERENCE_MAX_UNBOND_DELAY,
            "errInbw"
        );
        self.settings.set(settings);
    }

    #[avm_sdk::method]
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

    #[avm_sdk::method(events = ["InferenceProviderStatus"])]
    pub fn setProviderStatus(&self, provider: u64, status: u64) {
        self.require_admin();
        let current = self.must_get_provider(provider).status;
        avm_sdk::logged_assert!(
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

    #[avm_sdk::method(events = ["InferenceSlashed"])]
    pub fn slash(&self, provider: u64, amount: u64, receiver: Address) {
        self.require_admin();
        let info = self.must_get_provider(provider);
        avm_sdk::logged_assert!(amount <= info.bond, "errInsh");
        self.providers.modify(provider, move |mut p| {
            p.bond = info.bond - amount;
            p
        });
        self.send(receiver, info.bondAsset, amount);
        arc4::emit(InferenceSlashed {
            provider,
            asset: info.bondAsset,
            amount,
            receiver,
        });
    }

    // ---- anyone ----

    #[avm_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        self.require_storage_payment(payment, global::asset_opt_in_min_balance());
        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();
    }

    #[avm_sdk::method]
    pub fn optInDaoEscrow(&self, payment: PaymentTxn, asset: u64) {
        avm_sdk::logged_assert!(self.akitaDAOEscrow.value().app != 0, "errInne");
        let cost = self.escrow_opt_in_cost(asset);
        self.require_storage_payment(payment, cost);
        if cost > 0 {
            self.opt_akita_escrow_in_and_send(asset, 0);
        }
    }

    #[avm_sdk::method]
    pub fn sweepFees(&self, asset: u64) -> u64 {
        let escrow_id = self.akitaDAOEscrow.value().app;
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
        avm_sdk::logged_assert!(condition, "errInne");
        let mut fees = self.assets.get(asset).fees;
        self.assets.modify(asset, |mut a| {
            a.fees = 0;
            a
        });
        if asset == 0 {
            fees = fees + self.unclaimedDeposits.value();
            self.unclaimedDeposits.set(0);
        }
        let escrow_addr = AppId(escrow_id).address();
        self.send(escrow_addr, asset, fees);
        fees
    }

    // ---- providers ----

    #[avm_sdk::method(events = ["InferenceProviderRegistered"])]
    pub fn registerProvider(
        &self,
        payment: PaymentTxn,
        bond: Transaction,
        claimer: Address,
        payout: Address,
        metadata: String,
    ) -> u64 {
        let settings = self.settings.value();
        let bondAsset = get_akita_assets(self.akitaDAO.value()).akta;
        avm_sdk::logged_assert!(
            claimer != Address::zero() && payout != Address::zero(),
            "errInza"
        );
        self.require_storage_payment(
            payment,
            INFERENCE_PROVIDER_MBR + self.metadata_cost(metadata),
        );
        let amount = self.receive(bond, bondAsset);
        let floor = get_inference_fees(self.akitaDAO.value()).providerBond;
        avm_sdk::logged_assert!(amount >= floor, "errInbl");
        avm_sdk::logged_assert!(
            !settings.openRegistration || floor > 0,
            "errInnb"
        );

        let id = self.providerCount.value() + 1;
        self.providerCount.set(id);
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

    #[avm_sdk::method]
    pub fn updateProvider(&self, provider: u64, claimer: Address, payout: Address) {
        let _ = self.require_owner(provider);
        avm_sdk::logged_assert!(
            claimer != Address::zero() && payout != Address::zero(),
            "errInza"
        );
        self.providers.modify(provider, move |mut p| {
            p.claimer = claimer;
            p.payout = payout;
            p
        });
    }

    #[avm_sdk::method]
    pub fn setMetadata(&self, payment: PaymentTxn, provider: u64, metadata: String) {
        let owner = self.require_owner(provider);
        self.require_storage_payment(payment, self.metadata_cost(metadata));
        let refund = self.metadata_cost(self.metadata.get(provider));
        self.metadata.delete(provider);
        self.metadata.set(provider, metadata);
        AbiPayment::new(owner, refund).submit();
    }

    #[avm_sdk::method]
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

    #[avm_sdk::method]
    pub fn addBond(&self, provider: u64, bond: Transaction) {
        let info = self.must_get_provider(provider);
        avm_sdk::logged_assert!(
            info.status != PROVIDER_UNBONDING && info.status != PROVIDER_EXITED,
            "errInub"
        );
        let amount = self.receive(bond, info.bondAsset);
        self.providers.modify(provider, move |mut p| {
            p.bond = info.bond + amount;
            p
        });
    }

    #[avm_sdk::method(events = ["InferenceProviderStatus"])]
    pub fn beginUnbond(&self, provider: u64) {
        self.require_owner(provider);
        let status = self.providers.get(provider).status;
        avm_sdk::logged_assert!(
            status != PROVIDER_UNBONDING && status != PROVIDER_EXITED,
            "errInub"
        );
        avm_sdk::logged_assert!(status != PROVIDER_FROZEN, "errInfz");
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

    #[avm_sdk::method(events = ["InferenceProviderStatus"])]
    pub fn withdrawBond(&self, provider: u64) {
        let owner = self.require_owner(provider);
        let info = self.providers.get(provider);
        avm_sdk::logged_assert!(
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

    #[avm_sdk::method(events = ["InferenceTicketOpened"])]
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

    #[avm_sdk::method]
    pub fn createPool(
        &self,
        payment: PaymentTxn,
        asset: u64,
        allocator: Address,
        merchant: Address,
        serviceID: u64,
        perPayment: u64,
    ) -> u64 {
        avm_sdk::logged_assert!(
            self.assets.exists(asset) && self.assets.get(asset).allowed == 1,
            "errInxa"
        );
        avm_sdk::logged_assert!(
            serviceID != 0 && merchant != Address::zero(),
            "errInpe"
        );
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address()
                && payment.amount() >= INFERENCE_POOL_MBR
                && payment.close_remainder_to() == Address::zero()
                && TransactionBase::rekey_to(payment) == Address::zero(),
            "errInbp"
        );
        let id = self.poolCount.value() + 1;
        self.poolCount.set(id);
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

    #[avm_sdk::method]
    pub fn fundPool(&self, pool: u64, transfer: Transaction) {
        let info = self.must_get_pool(pool);
        let amount = self.receive(transfer, info.asset);
        self.pools.modify(pool, move |mut p| {
            p.balance = info.balance + amount;
            p
        });
    }

    #[avm_sdk::method]
    pub fn addPoolCredit(&self, pool: u64, payment: Transaction) {
        let info = self.must_get_pool(pool);
        let amount = self.receive(payment, 0);
        self.pools.modify(pool, move |mut p| {
            p.credit = info.credit + amount;
            p
        });
    }

    #[avm_sdk::method]
    pub fn updatePool(&self, pool: u64, allocator: Address, perPayment: u64) {
        let _ = self.require_sponsor(pool);
        self.pools.modify(pool, move |mut p| {
            p.allocator = allocator;
            p.perPayment = perPayment;
            p
        });
    }

    #[avm_sdk::method]
    pub fn setPoolProvider(
        &self,
        payment: PaymentTxn,
        pool: u64,
        provider: u64,
        allowed: bool,
    ) {
        let info = self.require_sponsor(pool);
        let key = PoolProviderKey { pool, provider };
        let listed = self.poolProviders.exists(key);
        if allowed && !listed {
            let _ = self.must_get_provider(provider);
            self.require_storage_payment(payment, INFERENCE_POOL_PROVIDER_MBR);
            self.poolProviders.set(key, 1);
            return;
        }
        self.require_storage_payment(payment, 0);
        if !allowed && listed {
            self.poolProviders.delete(key);
            AbiPayment::new(info.sponsor, INFERENCE_POOL_PROVIDER_MBR).submit();
        }
    }

    #[avm_sdk::method]
    pub fn withdrawPool(&self, pool: u64, amount: u64, credit: u64) {
        let info = self.require_sponsor(pool);
        avm_sdk::logged_assert!(
            amount <= info.balance && credit <= info.credit,
            "errInpx"
        );
        self.pools.modify(pool, move |mut p| {
            p.balance = info.balance - amount;
            p.credit = info.credit - credit;
            p
        });
        self.send(info.sponsor, info.asset, amount);
        self.send(info.sponsor, 0, credit);
    }

    #[avm_sdk::method(events = ["InferenceTicketOpened"])]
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
        avm_sdk::logged_assert!(
            ctx_owns_of(self.akitaDAO.value(), ctx, subscription.address),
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

    #[avm_sdk::method(events = ["InferenceTicketOpened"])]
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
        avm_sdk::logged_assert!(
            info.allocator != Address::zero() && tx::sender() == info.allocator,
            "errInpd"
        );
        avm_sdk::logged_assert!(
            memberWallet != 0
                && member == AppId(memberWallet).address()
                && owns_at_rest_of(self.akitaDAO.value(), memberWallet, member),
            "errInwl"
        );
        avm_sdk::logged_assert!(
            subscription.address == member
                || owns_at_rest_of(
                    self.akitaDAO.value(),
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

    #[avm_sdk::method(events = ["InferenceTicketSettled"])]
    pub fn settle(&self, ticket: FixedBytes<32>, cost: u64) -> u64 {
        let info = self.must_get_ticket(ticket);
        let provider = self.must_get_provider(info.provider);
        avm_sdk::logged_assert!(
            tx::sender() == provider.claimer,
            "errIncl"
        );
        avm_sdk::logged_assert!(
            provider.status != PROVIDER_FROZEN,
            "errInfz"
        );
        avm_sdk::logged_assert!(
            global::latest_timestamp() < info.expiresAt,
            "errInex"
        );
        avm_sdk::logged_assert!(cost <= info.amount, "errInol");

        let fee = divw(cost, info.feePercentage, INFERENCE_FEE_DIVISOR);
        let paid = cost - fee;
        if fee > 0 {
            self.assets.modify(info.asset, move |mut a| {
                a.fees = a.fees + fee;
                a
            });
        }
        self.tickets.delete(ticket);
        self.send(provider.payout, info.asset, paid);
        self.refund(info, info.amount - cost);
        arc4::emit(InferenceTicketSettled {
            ticket,
            principal: info.principal,
            wallet: info.wallet,
            provider: info.provider,
            cost,
            paid,
            fee,
        });
        paid
    }

    #[avm_sdk::method(events = ["InferenceTicketSettled"])]
    pub fn refundExpired(&self, ticket: FixedBytes<32>) {
        let info = self.must_get_ticket(ticket);
        avm_sdk::logged_assert!(
            global::latest_timestamp() >= info.expiresAt,
            "errInnx"
        );
        self.tickets.delete(ticket);
        self.refund(info, info.amount);
        arc4::emit(InferenceTicketSettled {
            ticket,
            principal: info.principal,
            wallet: info.wallet,
            provider: info.provider,
            cost: 0,
            paid: 0,
            fee: 0,
        });
    }

    // ---- read only ----

    #[avm_sdk::method(readonly)]
    pub fn getProvider(&self, provider: u64) -> Provider {
        self.must_get_provider(provider)
    }

    #[avm_sdk::method(readonly)]
    pub fn ticketId(&self, principal: Address, request: FixedBytes<32>) -> FixedBytes<32> {
        id_of(principal, request)
    }

    #[avm_sdk::method(readonly)]
    pub fn getTicket(&self, ticket: FixedBytes<32>) -> Ticket {
        self.must_get_ticket(ticket)
    }

    #[avm_sdk::method(readonly)]
    pub fn getPool(&self, pool: u64) -> Pool {
        self.must_get_pool(pool)
    }

    #[avm_sdk::method(readonly)]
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

    #[avm_sdk::method(readonly)]
    pub fn poolPays(&self, pool: u64, provider: u64) -> bool {
        self.poolProviders
            .exists(PoolProviderKey { pool, provider })
    }

    #[avm_sdk::method(readonly)]
    pub fn escrowOptInCost(&self, asset: u64) -> u64 {
        self.escrow_opt_in_cost(asset)
    }

    #[avm_sdk::method(readonly)]
    pub fn providerCost(&self, metadata: String) -> u64 {
        INFERENCE_PROVIDER_MBR + self.metadata_cost(metadata)
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.value();
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(dao),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(dao).update;
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}

fn id_of(principal: Address, request: FixedBytes<32>) -> FixedBytes<32> {
    FixedBytes::<32>::from_bytes_unchecked(avm_sdk::crypto::sha256(
        principal.as_bytes().concat(request.as_bytes()),
    ))
}
