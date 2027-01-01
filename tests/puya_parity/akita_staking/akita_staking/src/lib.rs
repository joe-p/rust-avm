//! Port of akita-sc's `Staking` (`smart_contracts/staking/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{AbiAssetTransfer, AbiPayment};
use puya_sdk::gtxn::{AssetTransferTxn, PaymentTransaction};
use puya_sdk::{
    Address,
    AppId,
    Array,
    AssetId,
    BigUInt,
    BoxMap,
    Bytes,
    GlobalState,
    String,
    assert,
    global,
    intrinsics,
    logged_assert,
    tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[inline(always)]
fn empty_heartbeat() -> Heartbeats {
    Heartbeats::full((0u64, 0u64, 0u64, 0u64))
}

#[inline(always)]
fn stake_as_tuple(s: Stake) -> (u64, u64, u64, u64) {
    (s.amount, s.lastUpdate, s.expiration, s.weightedAge)
}

#[puya_sdk::contract(
    name = "Staking",
)]
pub struct Staking {
    #[state(name = "heartbeatManagerAddress")]
    heartbeat_manager_address: GlobalState<Address>,
    #[state(key_prefix = "s")]
    stakes: BoxMap<StakeKey, Stake>,
    #[state(key_prefix = "a", name = "appStakes")]
    app_stakes: BoxMap<AppStakeKey, AppStake>,
    #[state(key_prefix = "h")]
    heartbeats: BoxMap<HeartbeatKey, Heartbeats>,
    #[state(key_prefix = "t")]
    totals: BoxMap<u64, TotalsInfo>,
    #[state(key_prefix = "e")]
    settings: BoxMap<u64, u64>,
}

impl AkitaBaseState for Staking {}

#[puya_sdk::contract(
    name = "Staking",
)]
impl Staking {
    // LIFE CYCLE METHODS -------------------------------------------------------------------

    #[puya_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method]
    pub fn init(&self) {
        logged_assert!(tx::sender() == global::creator_address(), "errNcre");
        logged_assert!(!self.totals.exists(0), "errInit");
        self.totals.set(
            0,
            TotalsInfo {
                locked: 0,
                escrowed: 0,
                liveLockedStake: 0,
            },
        );
    }

    // PRIVATE METHODS ----------------------------------------------------------------------

    fn updateTotals(&self, asset: u64, r#type: u8, amount: u64, isAdd: bool) {
        let totals_box = self.totals.box_at(asset);
        if r#type == STAKING_TYPE_HARD {
            let current = totals_box.field_escrowed().get();
            totals_box
                .field_escrowed()
                .set(if isAdd { current + amount } else { current - amount });
        } else if r#type == STAKING_TYPE_LOCK {
            let current = totals_box.field_locked().get();
            totals_box
                .field_locked()
                .set(if isAdd { current + amount } else { current - amount });
        }
    }

    fn updateLiveLockedStake(&self, asset: u64, amount: u64, isAdd: bool) {
        let totals_box = self.totals.box_at(asset);
        let current = totals_box.field_liveLockedStake().get();
        totals_box
            .field_liveLockedStake()
            .set(if isAdd { current + amount } else { current - amount });
    }

    fn calculateUpdatedWeightedAge(&self, info: Stake, newAmount: u64) -> u64 {
        let currentAge = info.weightedAge + (global::latest_timestamp() - info.lastUpdate);
        wide_div_mul(currentAge, info.amount, newAmount)
    }

    fn getWeightedAge(&self, info: Stake) -> u64 {
        info.weightedAge + (global::latest_timestamp() - info.lastUpdate)
    }

    fn getAppWeightedAge(&self, info: AppStake, acceptInherited: bool) -> u64 {
        let age = info.weightedAge + (global::latest_timestamp() - info.lastUpdate);
        if acceptInherited {
            age
        } else {
            age - info.inheritedAge
        }
    }

    fn calculateUpdatedAppStake(&self, info: AppStake, newAmount: u64) -> AppStake {
        let currentAge = self.getAppWeightedAge(info, true);
        AppStake {
            amount: newAmount,
            lastUpdate: global::latest_timestamp(),
            weightedAge: wide_div_mul(currentAge, info.amount, newAmount),
            inheritedAge: wide_div_mul(info.inheritedAge, info.amount, newAmount),
        }
    }

    fn getHeld(&self, address: Address, asset: u64) -> (u64, bool) {
        if asset == 0 {
            let (algo, _) = intrinsics::acct_params_balance(address);
            (algo, true)
        } else {
            intrinsics::asset_holding_balance(address, AssetId(asset))
        }
    }

    fn checkpointStake(&self, info: Stake, balance: u64) -> Stake {
        if balance >= info.amount {
            return info;
        }
        Stake {
            amount: balance,
            lastUpdate: global::latest_timestamp(),
            expiration: info.expiration,
            weightedAge: 0,
        }
    }

    fn emptyStake(&self) -> Stake {
        Stake {
            amount: 0,
            lastUpdate: 0,
            expiration: 0,
            weightedAge: 0,
        }
    }

    fn getInfoOrEmpty(&self, address: Address, stake: StakeInfo) -> Stake {
        let sk = StakeKey {
            address,
            asset: stake.asset,
            r#type: stake.r#type,
        };
        if !self.stakes.exists(sk) {
            return self.emptyStake();
        }
        self.clampSoft(address, stake.asset, stake.r#type, self.stakes.get(sk))
    }

    fn clampSoft(&self, address: Address, asset: u64, r#type: u8, info: Stake) -> Stake {
        if r#type != STAKING_TYPE_SOFT {
            return info;
        }
        let (balance, optedIn) = self.getHeld(address, asset);
        let backed = if optedIn { balance } else { 0 };
        if backed >= info.amount {
            return info;
        }
        Stake {
            amount: backed,
            lastUpdate: info.lastUpdate,
            expiration: info.expiration,
            weightedAge: 0,
        }
    }

    fn assertValidStakeType(&self, r#type: u8) {
        logged_assert!(
            r#type == STAKING_TYPE_HEARTBEAT
                || r#type == STAKING_TYPE_SOFT
                || r#type == STAKING_TYPE_HARD
                || r#type == STAKING_TYPE_LOCK,
            "errIstp"
        );
    }

    fn governanceAssets(&self) -> (u64, u64) {
        let dao = self.akita_dao().value();
        let (bytes, exists) = intrinsics::app_global_get_ex_bytes(
            dao,
            Bytes::from_slice(AKITA_DAO_GLOBAL_STATE_KEY_AKITA_ASSETS),
        );
        if !exists {
            return (0, 0);
        }
        (bytes.extract_u64(0), bytes.extract_u64(8))
    }

    fn get_akita_dao_wallet(&self) -> AppId {
        get_akita_dao_wallet(self.akita_dao().value())
    }

    fn getWeightedStakeForApp(
        &self,
        address: Address,
        asset: u64,
        app: u64,
        acceptInherited: bool,
    ) -> WeightedStake {
        let mut totalAmount: u64 = 0;
        let mut totalWeightedAge = BigUInt::zero();

        let softKey = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_SOFT,
        };
        let appKey = AppStakeKey {
            app,
            address,
            asset,
        };
        let held = self.getHeld(address, asset);
        if app == 0 {
            if self.stakes.exists(softKey) {
                let stake_box = self.stakes.box_at(softKey);
                let info_amount = stake_box.field_amount().get();
                if held.1 && held.0 >= info_amount {
                    let age = stake_box.field_weightedAge().get()
                        + (global::latest_timestamp() - stake_box.field_lastUpdate().get());
                    totalAmount = totalAmount + info_amount;
                    totalWeightedAge = totalWeightedAge
                        + BigUInt::from_u64(info_amount) * BigUInt::from_u64(age);
                }
            }
        } else if self.app_stakes.exists(appKey) {
            let info = self.app_stakes.get(appKey);
            if held.1 && held.0 >= info.amount {
                let age = self.getAppWeightedAge(info, acceptInherited);
                totalAmount = totalAmount + info.amount;
                totalWeightedAge = totalWeightedAge
                    + BigUInt::from_u64(info.amount) * BigUInt::from_u64(age);
            }
        }

        let hardKey = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_HARD,
        };
        if self.stakes.exists(hardKey) {
            let stake_box = self.stakes.box_at(hardKey);
            let info_amount = stake_box.field_amount().get();
            let age = stake_box.field_weightedAge().get()
                + (global::latest_timestamp() - stake_box.field_lastUpdate().get());
            totalAmount = totalAmount + info_amount;
            totalWeightedAge =
                totalWeightedAge + BigUInt::from_u64(info_amount) * BigUInt::from_u64(age);
        }

        let lockKey = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_LOCK,
        };
        if self.stakes.exists(lockKey) {
            let stake_box = self.stakes.box_at(lockKey);
            let info_amount = stake_box.field_amount().get();
            let age = stake_box.field_weightedAge().get()
                + (global::latest_timestamp() - stake_box.field_lastUpdate().get());
            totalAmount = totalAmount + info_amount;
            totalWeightedAge =
                totalWeightedAge + BigUInt::from_u64(info_amount) * BigUInt::from_u64(age);
        }

        if totalAmount == 0 {
            return WeightedStake {
                amount: 0,
                weightedAge: 0,
            };
        }

        let quotient = totalWeightedAge / BigUInt::from_u64(totalAmount);
        WeightedStake {
            amount: totalAmount,
            weightedAge: quotient.as_bytes().as_u64(),
        }
    }

    fn getHeartbeatAverage(&self, address: Address, asset: u64, includeEscrowed: bool) -> u64 {
        let hbk = HeartbeatKey { address, asset };
        if !self.heartbeats.exists(hbk) {
            return 0;
        }
        let heartbeats = self.heartbeats.get(hbk);
        let mut total: u64 = 0;
        let mut count: u64 = 0;
        let mut i: u64 = 0;
        while i < 4 {
            let hb = heartbeats.get(i);
            if hb.3 > 0 {
                count = count + 1;
                if includeEscrowed {
                    total = total + hb.0 + hb.1 + hb.2;
                } else {
                    total = total + hb.0;
                }
            }
            i = i + 1;
        }
        if count == 0 {
            return 0;
        }
        total / count
    }

    // STAKING METHODS ----------------------------------------------------------------------

    #[puya_sdk::method(name = "optIn")]
    pub fn opt_in(&self, payment: PaymentTransaction, asset: u64) {
        logged_assert!(
            !global::current_application_address().is_opted_in_asset(AssetId(asset)),
            "errAopt"
        );

        let mbr = TOTALS_MBR + global::asset_opt_in_min_balance();

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == mbr, "errIpay");

        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();

        self.totals.set(
            asset,
            TotalsInfo {
                locked: 0,
                escrowed: 0,
                liveLockedStake: 0,
            },
        );
    }

    #[puya_sdk::method(name = "stake")]
    pub fn stake(
        &self,
        payment: PaymentTransaction,
        r#type: u8,
        amount: u64,
        expiration: u64,
    ) {
        self.assertValidStakeType(r#type);
        assert_plain_payment(payment);
        let inTheFuture = expiration > global::latest_timestamp();
        let lessThanOneYearInTheFuture =
            expiration <= global::latest_timestamp() + ONE_YEAR;
        let locked = r#type == STAKING_TYPE_LOCK;
        let isEscrow = r#type == STAKING_TYPE_HARD || r#type == STAKING_TYPE_LOCK;
        let timestamp = global::latest_timestamp();

        logged_assert!(
            (inTheFuture && lessThanOneYearInTheFuture) || !locked,
            "errBexp"
        );

        let sk = StakeKey {
            address: tx::sender(),
            asset: 0,
            r#type,
        };

        let isUpdate = self.stakes.exists(sk);

        if !isUpdate {
            let sponsor = sponsor_cost(payment.sender(), tx::sender());
            if isEscrow {
                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpay"
                );
                logged_assert!(
                    payment.amount() == amount + STAKES_MBR + sponsor,
                    "errIpay"
                );

                self.updateTotals(0, r#type, amount, true);
                if locked {
                    self.updateLiveLockedStake(0, amount, true);
                }
            } else if r#type == STAKING_TYPE_HEARTBEAT {
                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpay"
                );
                logged_assert!(
                    payment.amount() == STAKES_MBR + HEARTBEATS_MBR + sponsor,
                    "errIpay"
                );

                let heartbeatKey = HeartbeatKey {
                    address: tx::sender(),
                    asset: 0,
                };
                self.heartbeats.set(heartbeatKey, empty_heartbeat());
            } else {
                logged_assert!(tx::sender().balance() >= amount, "errIbal");
                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpay"
                );
                logged_assert!(payment.amount() == STAKES_MBR + sponsor, "errIpay");
            }

            self.stakes.set(
                sk,
                Stake {
                    amount,
                    lastUpdate: timestamp,
                    expiration,
                    weightedAge: 0,
                },
            );
            record_payer(self.stakes.box_key(sk), payment.sender(), tx::sender());
        } else {
            logged_assert!(r#type != STAKING_TYPE_HEARTBEAT, "errHbcu");
            let currentStake = self.stakes.get(sk);
            let newAmount = currentStake.amount + amount;
            logged_assert!(
                expiration >= currentStake.expiration || !locked,
                "errBexu"
            );

            if isEscrow {
                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpmr"
                );
                logged_assert!(payment.amount() == amount, "errIpma");

                self.updateTotals(0, r#type, amount, true);
                if locked {
                    let live = if currentStake.expiration == 0 {
                        newAmount
                    } else {
                        amount
                    };
                    self.updateLiveLockedStake(0, live, true);
                }
            } else {
                logged_assert!(
                    tx::sender().balance() >= currentStake.amount + amount,
                    "errIbal"
                );
            }

            self.stakes.set(
                sk,
                Stake {
                    amount: newAmount,
                    lastUpdate: timestamp,
                    expiration,
                    weightedAge: self.calculateUpdatedWeightedAge(currentStake, newAmount),
                },
            );
        }
    }

    #[puya_sdk::method(name = "stakeAsa")]
    pub fn stake_asa(
        &self,
        payment: PaymentTransaction,
        assetXfer: AssetTransferTxn,
        r#type: u8,
        amount: u64,
        expiration: u64,
    ) {
        self.assertValidStakeType(r#type);
        assert_plain_payment(payment);
        assert_safe_asset_transfer(assetXfer, tx::sender());
        let inTheFuture = expiration > global::latest_timestamp();
        let asset = assetXfer.xfer_asset().0;
        let mut lessThanMaxLockup = expiration <= global::latest_timestamp() + ONE_YEAR;
        if self.settings.exists(asset) {
            lessThanMaxLockup = expiration <= global::latest_timestamp() + self.settings.get(asset);
        }
        let locked = r#type == STAKING_TYPE_LOCK;
        let isEscrow = r#type == STAKING_TYPE_HARD || r#type == STAKING_TYPE_LOCK;
        let timestamp = global::latest_timestamp();

        logged_assert!((inTheFuture && lessThanMaxLockup) || !locked, "errBexp");

        let sk = StakeKey {
            address: tx::sender(),
            asset,
            r#type,
        };

        let isUpdate = self.stakes.exists(sk);

        if !isUpdate {
            let sponsor = sponsor_cost(payment.sender(), tx::sender());
            if isEscrow {
                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpmr"
                );
                logged_assert!(payment.amount() == STAKES_MBR + sponsor, "errIpma");

                logged_assert!(
                    assetXfer.asset_receiver() == global::current_application_address(),
                    "errIaam"
                );
                logged_assert!(assetXfer.asset_amount() == amount, "errIaam");

                self.updateTotals(asset, r#type, amount, true);
                if locked {
                    self.updateLiveLockedStake(asset, amount, true);
                }
            } else if r#type == STAKING_TYPE_HEARTBEAT {
                let (holdingAmount, optedIn) =
                    intrinsics::asset_holding_balance(tx::sender(), AssetId(asset));
                logged_assert!(optedIn, "errNopt");
                logged_assert!(holdingAmount > 0, "errIaam");

                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpmr"
                );
                logged_assert!(
                    payment.amount() == STAKES_MBR + HEARTBEATS_MBR + sponsor,
                    "errIpma"
                );
                logged_assert!(assetXfer.asset_amount() == 0, "errIaam");

                let heartbeatKey = HeartbeatKey {
                    address: tx::sender(),
                    asset,
                };
                self.heartbeats.set(heartbeatKey, empty_heartbeat());
            } else {
                let (holdingAmount, optedIn) =
                    intrinsics::asset_holding_balance(tx::sender(), AssetId(asset));
                logged_assert!(optedIn, "errNopt");
                logged_assert!(holdingAmount >= amount, "errIbal");

                logged_assert!(
                    payment.receiver() == global::current_application_address(),
                    "errIpmr"
                );
                logged_assert!(payment.amount() == STAKES_MBR + sponsor, "errIpma");
                logged_assert!(assetXfer.asset_amount() == 0, "errIaam");
            }

            self.stakes.set(
                sk,
                Stake {
                    amount,
                    lastUpdate: timestamp,
                    expiration,
                    weightedAge: 0,
                },
            );
            record_payer(self.stakes.box_key(sk), payment.sender(), tx::sender());
        } else {
            logged_assert!(r#type != STAKING_TYPE_HEARTBEAT, "errHbcu");
            let currentStake = self.stakes.get(sk);
            let newAmount = currentStake.amount + amount;
            logged_assert!(
                expiration >= currentStake.expiration || !locked,
                "errBexu"
            );

            logged_assert!(
                payment.receiver() == global::current_application_address(),
                "errIpmr"
            );
            logged_assert!(payment.amount() == 0, "errIpma");

            if isEscrow {
                logged_assert!(
                    assetXfer.asset_receiver() == global::current_application_address(),
                    "errIaam"
                );
                logged_assert!(assetXfer.asset_amount() == amount, "errIaam");

                self.updateTotals(asset, r#type, amount, true);
                if locked {
                    let live = if currentStake.expiration == 0 {
                        newAmount
                    } else {
                        amount
                    };
                    self.updateLiveLockedStake(asset, live, true);
                }
            } else {
                let (holdingAmount, optedIn) =
                    intrinsics::asset_holding_balance(tx::sender(), AssetId(asset));
                logged_assert!(optedIn, "errNopt");
                logged_assert!(
                    holdingAmount >= currentStake.amount + amount,
                    "errIbal"
                );
                logged_assert!(assetXfer.asset_amount() == 0, "errIaam");
            }

            self.stakes.set(
                sk,
                Stake {
                    amount: newAmount,
                    lastUpdate: timestamp,
                    expiration,
                    weightedAge: self.calculateUpdatedWeightedAge(currentStake, newAmount),
                },
            );
        }
    }

    #[puya_sdk::method(name = "withdraw")]
    pub fn withdraw(&self, asset: u64, r#type: u8) {
        logged_assert!(
            r#type == STAKING_TYPE_HARD || r#type == STAKING_TYPE_LOCK,
            "errWhol"
        );

        let sk = StakeKey {
            address: tx::sender(),
            asset,
            r#type,
        };
        logged_assert!(self.stakes.exists(sk), "errNlck");

        let stake_box = self.stakes.box_at(sk);
        let expiration = stake_box.field_expiration().get();
        let amount = stake_box.field_amount().get();
        logged_assert!(
            r#type != STAKING_TYPE_LOCK || expiration < global::latest_timestamp(),
            "errLock"
        );

        let box_key = self.stakes.box_key(sk);
        let (receiver, refund) = release_deposit(box_key, tx::sender(), STAKES_MBR);
        if asset == 0 && receiver == tx::sender() {
            AbiPayment::new(tx::sender(), amount + refund).submit();
        } else {
            if asset == 0 {
                AbiPayment::new(tx::sender(), amount).submit();
            } else {
                AbiAssetTransfer::new(AssetId(asset), tx::sender(), amount).submit();
            }
            AbiPayment::new(receiver, refund).submit();
        }

        self.updateTotals(asset, r#type, amount, false);
        if r#type == STAKING_TYPE_LOCK && expiration != 0 {
            self.updateLiveLockedStake(asset, amount, false);
        }

        self.stakes.delete(sk);
    }

    #[puya_sdk::method(name = "checkpointExpiredLock")]
    pub fn checkpoint_expired_lock(&self, address: Address, asset: u64) -> bool {
        let sk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_LOCK,
        };
        if !self.stakes.exists(sk) {
            return false;
        }

        let stake_box = self.stakes.box_at(sk);
        let expiration = stake_box.field_expiration().get();
        if expiration == 0 || expiration >= global::latest_timestamp() {
            return false;
        }

        self.updateLiveLockedStake(asset, stake_box.field_amount().get(), false);
        stake_box.field_expiration().set(0);
        true
    }

    #[puya_sdk::method(name = "createHeartbeat")]
    pub fn create_heartbeat(&self, address: Address, asset: u64) {
        logged_assert!(
            tx::sender() == self.heartbeat_manager_address.value(),
            "errNhbm"
        );

        let hbk = HeartbeatKey { address, asset };
        logged_assert!(self.heartbeats.exists(hbk), "errHbnf");

        let timestamp = global::latest_timestamp();

        let held = self.getHeld(address, asset).0;

        let hardStakeKey = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_HARD,
        };
        let mut hard: u64 = 0;
        if self.stakes.exists(hardStakeKey) {
            hard = self.stakes.box_at(hardStakeKey).field_amount().get();
        }

        let lockStakeKey = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_LOCK,
        };
        let mut lock: u64 = 0;
        if self.stakes.exists(lockStakeKey) {
            lock = self.stakes.box_at(lockStakeKey).field_amount().get();
        }

        let mut i: u64 = 0;
        while i < 4 {
            let hb_time = self
                .heartbeats
                .read_at::<(u64, u64, u64, u64)>(hbk, i * 32)
                .3;
            if i == 3
                || hb_time
                    > self
                        .heartbeats
                        .read_at::<(u64, u64, u64, u64)>(hbk, (i + 1) * 32)
                        .3
            {
                let index_to_modify = if i == 3 { 0 } else { i + 1 };
                self.heartbeats
                    .write_at(hbk, index_to_modify * 32, (held, hard, lock, timestamp));
                return;
            }
            i = i + 1;
        }
    }

    #[puya_sdk::method(name = "checkpointSoftStake")]
    pub fn checkpoint_soft_stake(&self, address: Address, asset: u64) -> StakeCheck {
        let sk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_SOFT,
        };
        logged_assert!(self.stakes.exists(sk), "errSnex");

        let (balance, optedIn) = self.getHeld(address, asset);
        let stake_box = self.stakes.box_at(sk);
        let info_amount = stake_box.field_amount().get();
        let valid = optedIn && balance >= info_amount;
        if !valid {
            let backed = if optedIn { balance } else { 0 };
            if backed < info_amount {
                stake_box.field_amount().set(backed);
                stake_box
                    .field_lastUpdate()
                    .set(global::latest_timestamp());
                stake_box.field_weightedAge().set(0);
            }
        }

        StakeCheck {
            valid,
            balance: if optedIn { balance } else { 0 },
        }
    }

    #[puya_sdk::method(name = "commitAppSoftStake")]
    pub fn commit_app_soft_stake(
        &self,
        payment: PaymentTransaction,
        address: Address,
        asset: u64,
        amount: u64,
        inheritRoot: bool,
    ) {
        logged_assert!(global::caller_application_id().0 != 0, "errAcrq");
        let app = global::caller_application_id().0;
        let key = AppStakeKey {
            app,
            address,
            asset,
        };
        let (balance, optedIn) = self.getHeld(address, asset);
        logged_assert!(optedIn, "errNopt");

        let cost: u64 = if self.app_stakes.exists(key) {
            0
        } else {
            APP_STAKES_MBR
        };
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == cost, "errIpay");

        if !self.app_stakes.exists(key) {
            logged_assert!(balance >= amount, "errIbal");

            let mut inheritedAge: u64 = 0;
            if inheritRoot {
                let rootKey = StakeKey {
                    address,
                    asset,
                    r#type: STAKING_TYPE_SOFT,
                };
                logged_assert!(self.stakes.exists(rootKey), "errSnex");
                let root_box = self.stakes.box_at(rootKey);
                let root_amount = root_box.field_amount().get();
                logged_assert!(
                    balance >= root_amount && amount <= root_amount,
                    "errIbal"
                );
                inheritedAge = root_box.field_weightedAge().get()
                    + (global::latest_timestamp() - root_box.field_lastUpdate().get());
            }

            self.app_stakes.set(
                key,
                AppStake {
                    amount,
                    lastUpdate: global::latest_timestamp(),
                    weightedAge: inheritedAge,
                    inheritedAge,
                },
            );
            return;
        }

        let current = self.app_stakes.get(key);
        let newAmount = current.amount + amount;
        logged_assert!(balance >= newAmount, "errIbal");
        self.app_stakes
            .set(key, self.calculateUpdatedAppStake(current, newAmount));
    }

    #[puya_sdk::method(name = "checkpointAppSoftStake")]
    pub fn checkpoint_app_soft_stake(
        &self,
        app: u64,
        address: Address,
        asset: u64,
    ) -> StakeCheck {
        let key = AppStakeKey {
            app,
            address,
            asset,
        };
        let (balance, optedIn) = self.getHeld(address, asset);
        let held = if optedIn { balance } else { 0 };
        if !self.app_stakes.exists(key) {
            return StakeCheck {
                valid: false,
                balance: held,
            };
        }

        let app_stake_box = self.app_stakes.box_at(key);
        let info_amount = app_stake_box.field_amount().get();
        let valid = optedIn && balance >= info_amount;
        if !valid {
            let amount = if global::caller_application_id().0 == app {
                held
            } else {
                info_amount
            };
            app_stake_box.field_amount().set(amount);
            app_stake_box
                .field_lastUpdate()
                .set(global::latest_timestamp());
            app_stake_box.field_weightedAge().set(0);
            app_stake_box.field_inheritedAge().set(0);
        }
        StakeCheck {
            valid,
            balance: held,
        }
    }

    #[puya_sdk::method(name = "updateSettings")]
    pub fn update_settings(&self, payment: PaymentTransaction, asset: u64, value: u64) {
        let (akta, bones) = self.governanceAssets();
        if asset != 0 && (asset == akta || asset == bones) {
            logged_assert!(
                tx::sender() == self.get_akita_dao_wallet().address(),
                "errNdao"
            );
        } else {
            logged_assert!(tx::sender() == AssetId(asset).creator(), "errNacr");
        }

        logged_assert!(
            value >= MIN_MAX_LOCKUP && value <= MAX_MAX_LOCKUP,
            "errIlks"
        );
        let current: u64 = if self.settings.exists(asset) {
            self.settings.get(asset)
        } else {
            ONE_YEAR
        };
        logged_assert!(value >= current, "errLkdc");

        assert_plain_payment(payment);
        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(
            payment.amount()
                == if self.settings.exists(asset) {
                    0
                } else {
                    SETTINGS_MBR
                },
            "errIpay"
        );

        self.settings.set(asset, value);
    }

    #[puya_sdk::method(name = "setHeartbeatManager")]
    pub fn set_heartbeat_manager(&self, manager: Address) {
        logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.heartbeat_manager_address.set(manager);
    }

    #[puya_sdk::method(name = "closeSoftStake")]
    pub fn close_soft_stake(&self, asset: u64) {
        let sk = StakeKey {
            address: tx::sender(),
            asset,
            r#type: STAKING_TYPE_SOFT,
        };
        logged_assert!(self.stakes.exists(sk), "errSnex");
        let box_key = self.stakes.box_key(sk);
        self.stakes.delete(sk);

        let (receiver, refund) = release_deposit(box_key, tx::sender(), STAKES_MBR);
        AbiPayment::new(receiver, refund).submit();
    }

    #[puya_sdk::method(name = "closeHeartbeat")]
    pub fn close_heartbeat(&self, asset: u64) {
        let sk = StakeKey {
            address: tx::sender(),
            asset,
            r#type: STAKING_TYPE_HEARTBEAT,
        };
        logged_assert!(self.stakes.exists(sk), "errSnex");
        let box_key = self.stakes.box_key(sk);
        self.stakes.delete(sk);

        let mut boxes: u64 = STAKES_MBR;
        let hbk = HeartbeatKey {
            address: tx::sender(),
            asset,
        };
        if self.heartbeats.exists(hbk) {
            self.heartbeats.delete(hbk);
            boxes = boxes + HEARTBEATS_MBR;
        }

        let (receiver, refund) = release_deposit(box_key, tx::sender(), boxes);
        AbiPayment::new(receiver, refund).submit();
    }

    #[puya_sdk::method(name = "releaseAppStake")]
    pub fn release_app_stake(&self, app: u64, address: Address, asset: u64) {
        let key = AppStakeKey {
            app,
            address,
            asset,
        };
        logged_assert!(self.app_stakes.exists(key), "errSnex");

        let (_, appExists) = intrinsics::app_params_creator(AppId(app));
        logged_assert!(
            global::caller_application_id().0 == app || (!appExists && tx::sender() == address),
            "errAsiu"
        );

        self.app_stakes.delete(key);
        AbiPayment::new(address, APP_STAKES_MBR).submit();
    }

    #[puya_sdk::method(name = "reclaimAppStake")]
    pub fn reclaim_app_stake(&self, address: Address, asset: u64) {
        logged_assert!(global::caller_application_id().0 != 0, "errAcrq");
        let key = AppStakeKey {
            app: global::caller_application_id().0,
            address,
            asset,
        };
        logged_assert!(self.app_stakes.exists(key), "errSnex");

        self.app_stakes.delete(key);
        AbiPayment::new(global::caller_application_address(), APP_STAKES_MBR).submit();
    }

    // READ ONLY METHODS --------------------------------------------------------------------

    #[puya_sdk::method(name = "optInCost", readonly)]
    pub fn opt_in_cost(&self) -> u64 {
        TOTALS_MBR + global::asset_opt_in_min_balance()
    }

    #[puya_sdk::method(name = "stakeCost", readonly)]
    pub fn stake_cost(&self, asset: u64, r#type: u8) -> u64 {
        let sk = StakeKey {
            address: tx::sender(),
            asset,
            r#type,
        };
        let isUpdate = self.stakes.exists(sk);
        if r#type == STAKING_TYPE_HEARTBEAT {
            if isUpdate {
                0
            } else {
                STAKES_MBR + HEARTBEATS_MBR
            }
        } else if isUpdate {
            0
        } else {
            STAKES_MBR
        }
    }

    #[puya_sdk::method(name = "appStakeCost", readonly)]
    pub fn app_stake_cost(&self, address: Address, asset: u64) -> u64 {
        logged_assert!(global::caller_application_id().0 != 0, "errAcrq");
        let key = AppStakeKey {
            app: global::caller_application_id().0,
            address,
            asset,
        };
        if self.app_stakes.exists(key) {
            0
        } else {
            APP_STAKES_MBR
        }
    }

    #[puya_sdk::method(name = "getTimeLeft", readonly)]
    pub fn get_time_left(&self, address: Address, asset: u64) -> u64 {
        let sk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_LOCK,
        };
        if !self.stakes.exists(sk) {
            return 0;
        }
        let expiration = self.stakes.box_at(sk).field_expiration().get();
        if global::latest_timestamp() >= expiration {
            return 0;
        }
        expiration - global::latest_timestamp()
    }

    #[puya_sdk::method(name = "mustGetTimeLeft", readonly)]
    pub fn must_get_time_left(&self, address: Address, asset: u64) -> u64 {
        let sk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_LOCK,
        };
        logged_assert!(self.stakes.exists(sk), "errNlck");
        let expiration = self.stakes.box_at(sk).field_expiration().get();
        logged_assert!(global::latest_timestamp() < expiration, "errLock");
        expiration - global::latest_timestamp()
    }

    #[puya_sdk::method(name = "getInfo", readonly)]
    pub fn get_info(&self, address: Address, stake: StakeInfo) -> Stake {
        self.getInfoOrEmpty(address, stake)
    }

    #[puya_sdk::method(name = "mustGetInfo", readonly)]
    pub fn must_get_info(&self, address: Address, stake: StakeInfo) -> Stake {
        let sk = StakeKey {
            address,
            asset: stake.asset,
            r#type: stake.r#type,
        };
        logged_assert!(self.stakes.exists(sk), "errNlck");
        self.clampSoft(address, stake.asset, stake.r#type, self.stakes.get(sk))
    }

    #[puya_sdk::method(name = "getWeightedStake", readonly)]
    pub fn get_weighted_stake(&self, address: Address, asset: u64) -> WeightedStake {
        self.getWeightedStakeForApp(address, asset, 0, true)
    }

    #[puya_sdk::method(name = "softCheck", readonly)]
    pub fn soft_check(&self, address: Address, asset: u64) -> StakeCheck {
        let sk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_SOFT,
        };
        logged_assert!(self.stakes.exists(sk), "errSnex");

        let amount = self.stakes.box_at(sk).field_amount().get();
        if asset == 0 {
            let held = self.getHeld(address, asset).0;
            return StakeCheck {
                valid: held >= amount,
                balance: held,
            };
        }

        let (holdingAmount, optedIn) =
            intrinsics::asset_holding_balance(address, AssetId(asset));
        if !optedIn {
            return StakeCheck {
                valid: false,
                balance: 0,
            };
        }

        StakeCheck {
            valid: holdingAmount >= amount,
            balance: holdingAmount,
        }
    }

    #[puya_sdk::method(name = "getAppWeightedStake", readonly)]
    pub fn get_app_weighted_stake(
        &self,
        app: u64,
        address: Address,
        asset: u64,
        acceptInherited: bool,
    ) -> WeightedStake {
        self.getWeightedStakeForApp(address, asset, app, acceptInherited)
    }

    #[puya_sdk::method(name = "getInfoAtLeast", readonly)]
    pub fn get_info_at_least(
        &self,
        address: Address,
        stake: StakeInfo,
    ) -> Array<(u64, u64, u64, u64)> {
        let mut results = Array::<(u64, u64, u64, u64)>::new();

        if stake.r#type == STAKING_TYPE_SOFT {
            results.push(stake_as_tuple(self.getInfoOrEmpty(
                address,
                StakeInfo {
                    asset: stake.asset,
                    r#type: STAKING_TYPE_SOFT,
                },
            )));
        }

        if stake.r#type == STAKING_TYPE_SOFT || stake.r#type == STAKING_TYPE_HARD {
            results.push(stake_as_tuple(self.getInfoOrEmpty(
                address,
                StakeInfo {
                    asset: stake.asset,
                    r#type: STAKING_TYPE_HARD,
                },
            )));
        }

        if stake.r#type == STAKING_TYPE_SOFT
            || stake.r#type == STAKING_TYPE_HARD
            || stake.r#type == STAKING_TYPE_LOCK
        {
            results.push(stake_as_tuple(self.getInfoOrEmpty(
                address,
                StakeInfo {
                    asset: stake.asset,
                    r#type: STAKING_TYPE_LOCK,
                },
            )));
        }

        results
    }

    #[puya_sdk::method(name = "getEscrowInfo", readonly)]
    pub fn get_escrow_info(&self, address: Address, asset: u64) -> Escrow {
        let sk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_HARD,
        };
        let lk = StakeKey {
            address,
            asset,
            r#type: STAKING_TYPE_LOCK,
        };

        let mut hard: u64 = 0;
        if self.stakes.exists(sk) {
            hard = self.stakes.box_at(sk).field_amount().get();
        }

        let mut lock: u64 = 0;
        if self.stakes.exists(lk) {
            lock = self.stakes.box_at(lk).field_amount().get();
        }

        Escrow { hard, lock }
    }

    #[puya_sdk::method(name = "getHeartbeat", readonly)]
    pub fn get_heartbeat(&self, address: Address, asset: u64) -> Heartbeats {
        let hbk = HeartbeatKey { address, asset };
        if !self.heartbeats.exists(hbk) {
            return empty_heartbeat();
        }
        self.heartbeats.get(hbk)
    }

    #[puya_sdk::method(name = "mustGetHeartbeat", readonly)]
    pub fn must_get_heartbeat(&self, address: Address, asset: u64) -> Heartbeats {
        let hbk = HeartbeatKey { address, asset };
        logged_assert!(self.heartbeats.exists(hbk), "errHbnf");
        self.heartbeats.get(hbk)
    }

    #[puya_sdk::method(name = "getHeartbeatAverage", readonly)]
    pub fn get_heartbeat_average(
        &self,
        address: Address,
        asset: u64,
        includeEscrowed: bool,
    ) -> u64 {
        self.getHeartbeatAverage(address, asset, includeEscrowed)
    }

    #[puya_sdk::method(name = "mustGetHeartbeatAverage", readonly)]
    pub fn must_get_heartbeat_average(
        &self,
        address: Address,
        asset: u64,
        includeEscrowed: bool,
    ) -> u64 {
        let hbk = HeartbeatKey { address, asset };
        logged_assert!(self.heartbeats.exists(hbk), "errHbnf");

        let heartbeats = self.heartbeats.get(hbk);
        let mut total: u64 = 0;
        let mut count: u64 = 0;
        let mut i: u64 = 0;
        while i < 4 {
            let hb = heartbeats.get(i);
            if hb.3 > 0 {
                count = count + 1;
                if includeEscrowed {
                    total = total + hb.0 + hb.1 + hb.2;
                } else {
                    total = total + hb.0;
                }
            }
            i = i + 1;
        }

        if count == 0 {
            return 0;
        }
        total / count
    }

    #[puya_sdk::method(name = "getInfoList", readonly)]
    pub fn get_info_list(
        &self,
        address: Address,
        r#type: u8,
        assets: Array<u64>,
    ) -> Array<(u64, u64, u64, u64)> {
        let mut results = Array::<(u64, u64, u64, u64)>::new();
        let mut i: u64 = 0;
        while i < assets.len() {
            let asset = assets.get(i);
            let sk = StakeKey {
                address,
                asset,
                r#type,
            };
            if !self.stakes.exists(sk) {
                results.push(stake_as_tuple(self.emptyStake()));
                i = i + 1;
                continue;
            }
            results.push(stake_as_tuple(
                self.clampSoft(address, asset, r#type, self.stakes.get(sk)),
            ));
            i = i + 1;
        }
        results
    }

    #[puya_sdk::method(name = "mustGetInfoList", readonly)]
    pub fn must_get_info_list(
        &self,
        address: Address,
        r#type: u8,
        assets: Array<u64>,
    ) -> Array<(u64, u64, u64, u64)> {
        let mut results = Array::<(u64, u64, u64, u64)>::new();
        let mut i: u64 = 0;
        while i < assets.len() {
            let asset = assets.get(i);
            let sk = StakeKey {
                address,
                asset,
                r#type,
            };
            logged_assert!(self.stakes.exists(sk), "errSnfd");
            results.push(stake_as_tuple(
                self.clampSoft(address, asset, r#type, self.stakes.get(sk)),
            ));
            i = i + 1;
        }
        results
    }

    #[puya_sdk::method(name = "stakeCheck", readonly)]
    pub fn stake_check(
        &self,
        address: Address,
        checks: Array<(u64, u64)>,
        r#type: u8,
        includeEscrowed: bool,
    ) -> bool {
        let mut i: u64 = 0;
        while i < checks.len() {
            let check = checks.get(i);
            let asset = check.0;
            let sk = StakeKey {
                address,
                asset,
                r#type,
            };
            if !self.stakes.exists(sk) {
                return false;
            }

            let mut amountToCheck: u64 =
                self.clampSoft(address, asset, r#type, self.stakes.get(sk)).amount;
            if r#type == STAKING_TYPE_HEARTBEAT {
                amountToCheck = self.getHeartbeatAverage(address, asset, includeEscrowed);
            }

            if check.1 > amountToCheck {
                return false;
            }
            i = i + 1;
        }

        true
    }

    #[puya_sdk::method(name = "getTotals", readonly)]
    pub fn get_totals(&self, assets: Array<u64>) -> Array<(u64, u64, u64)> {
        let mut results = Array::<(u64, u64, u64)>::new();
        let mut i: u64 = 0;
        while i < assets.len() {
            let t = self.totals.get(assets.get(i));
            results.push((t.locked, t.escrowed, t.liveLockedStake));
            i = i + 1;
        }
        results
    }

    #[puya_sdk::method(name = "getSettings", readonly)]
    pub fn get_settings(&self, assets: Array<u64>) -> Array<(u64, bool)> {
        let mut results = Array::<(u64, bool)>::new();
        let mut i: u64 = 0;
        while i < assets.len() {
            let asset = assets.get(i);
            if !self.settings.exists(asset) {
                results.push((0, false));
                i = i + 1;
                continue;
            }
            results.push((self.settings.get(asset), true));
            i = i + 1;
        }
        results
    }
}

impl AkitaBase for Staking {}
