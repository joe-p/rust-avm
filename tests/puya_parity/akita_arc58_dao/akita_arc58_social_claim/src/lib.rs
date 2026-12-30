//! Port of Akita's `SocialClaim`
//! (`smart_contracts/arc58/social-claim/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall, AbiPayment};
use avm_sdk::gtxn::{AppCallTxn, PaymentTxn};
use avm_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, FixedBytes, GlobalState, OnCompletion, TxnType,
    global, intrinsics, itxn, logged_assert, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "SocialClaim",
    state_totals(global_bytes = 2, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct SocialClaim {
    #[state(key = "welcome")]
    welcome: GlobalState<AppId>,
    #[state(key = "pay")]
    pay: GlobalState<AppId>,
    #[state(key = "attestor")]
    attestor: GlobalState<FixedBytes<32>>,
    #[state(key = "manager")]
    manager: GlobalState<Address>,
    #[state(key_prefix = "p")]
    pending: BoxMap<FixedBytes<32>, u64>,
    #[state(key_prefix = "d")]
    directory: BoxMap<FixedBytes<32>, u64>,
    #[state(key_prefix = "g")]
    gifts: BoxMap<GiftKey, Gift>,
}

#[avm_sdk::contract(name = "SocialClaim")]
impl SocialClaim {
    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(
        &self,
        welcome: AppId,
        pay: AppId,
        attestor: FixedBytes<32>,
        manager: Address,
    ) {
        logged_assert!(welcome.0 != 0, "socialClaimInvalidWelcome");
        logged_assert!(pay.0 != 0, "socialClaimInvalidPay");
        logged_assert!(manager != Address::zero(), "socialClaimInvalidManager");
        self.welcome.set(welcome);
        self.pay.set(pay);
        self.attestor.set(attestor);
        self.manager.set(manager);
    }

    #[avm_sdk::method(name = "setAttestor")]
    pub fn setAttestor(&self, attestor: FixedBytes<32>) {
        self.requireManager();
        self.attestor.set(attestor);
    }

    #[avm_sdk::method(name = "setManager")]
    pub fn setManager(&self, manager: Address) {
        self.requireManager();
        logged_assert!(manager != Address::zero(), "socialClaimInvalidManager");
        self.manager.set(manager);
    }

    #[avm_sdk::method(name = "bind", events = ["SocialClaimBound"])]
    pub fn bind(
        &self,
        mbrPayment: PaymentTxn,
        welcomeCallIndex: u64,
        subject: FixedBytes<32>,
        ttl: u64,
    ) -> u64 {
        self.requirePosition(welcomeCallIndex);
        self.requireStorage(
            mbrPayment,
            SOCIAL_CLAIM_SUBJECT_MBR + SOCIAL_CLAIM_GIFT_MBR,
        );
        let welcomeCall = AppCallTxn::from_group_index(welcomeCallIndex);
        logged_assert!(
            welcomeCall.app_id() == self.welcome.value(),
            "socialClaimNotWelcome"
        );
        logged_assert!(
            welcomeCall.on_completion() == OnCompletion::NoOp as u64,
            "socialClaimNotNoOp"
        );
        logged_assert!(
            welcomeCall.app_args(0) == Bytes::from_slice(SEL_WELCOME_SEND_TO_ANYONE),
            "socialClaimNotSendToAnyone"
        );
        logged_assert!(
            welcomeCall.app_args(3) == global::current_application_address().as_bytes(),
            "socialClaimAdminNotThisApp"
        );
        logged_assert!(!self.pending.exists(subject), "socialClaimAlreadyPending");
        logged_assert!(
            !self.directory.exists(subject),
            "socialClaimAlreadyClaimed"
        );
        self.requireTtl(ttl);

        let wallet = arc4::decode_log::<u64>(welcomeCall.last_log());
        let key = GiftKey {
            subject,
            senderWallet: welcomeCall.app_args(1).as_u64(),
            asset: welcomeCall.app_args(7).as_u64(),
        };
        self.requireAkitaWallet(key.senderWallet);
        let gift = Gift {
            amount: welcomeCall.app_args(8).as_u64(),
            expiry: global::latest_timestamp() + ttl,
            payer: mbrPayment.sender(),
        };
        self.pending.set(subject, wallet);
        self.gifts.set(key, gift);
        arc4::emit(SocialClaimBound {
            subject,
            wallet,
            senderWallet: key.senderWallet,
            asset: key.asset,
            amount: gift.amount,
            expiry: gift.expiry,
        });
        wallet
    }

    #[avm_sdk::method(name = "contribute", events = ["SocialClaimContributed"])]
    pub fn contribute(
        &self,
        mbrPayment: PaymentTxn,
        payCallIndex: u64,
        subject: FixedBytes<32>,
        ttl: u64,
    ) {
        self.requirePosition(payCallIndex);
        let payCall = AppCallTxn::from_group_index(payCallIndex);
        logged_assert!(payCall.app_id() == self.pay.value(), "socialClaimNotPay");
        logged_assert!(
            payCall.on_completion() == OnCompletion::NoOp as u64,
            "socialClaimNotNoOp"
        );
        logged_assert!(
            payCall.app_args(0) == Bytes::from_slice(SEL_PAY_PAY),
            "socialClaimNotPay"
        );
        logged_assert!(self.pending.exists(subject), "socialClaimNotPending");
        self.requireTtl(ttl);

        let payments = arc4::decode::<avm_sdk::Array<PayParams>>(payCall.app_args(3));
        logged_assert!(payments.len() == 1, "socialClaimNotOnePayment");
        let payment = payments.get(0);
        let wallet = self.pending.get(subject);
        logged_assert!(
            payment.0 == AppId(wallet).address(),
            "socialClaimWrongReceiver"
        );
        logged_assert!(payment.2 > 0, "socialClaimEmptyGift");

        let key = GiftKey {
            subject,
            senderWallet: payCall.app_args(1).as_u64(),
            asset: payment.1,
        };
        self.requireAkitaWallet(key.senderWallet);
        let mut gift = Gift {
            amount: 0,
            expiry: 0,
            payer: mbrPayment.sender(),
        };
        if self.gifts.exists(key) {
            gift = self.gifts.get(key);
            self.requireStorage(mbrPayment, 0);
        } else {
            self.requireStorage(mbrPayment, SOCIAL_CLAIM_GIFT_MBR);
        }
        gift.amount += payment.2;
        let expiry = global::latest_timestamp() + ttl;
        if expiry > gift.expiry {
            gift.expiry = expiry;
        }
        self.gifts.set(key, gift);
        arc4::emit(SocialClaimContributed {
            subject,
            wallet,
            senderWallet: key.senderWallet,
            asset: key.asset,
            amount: gift.amount,
            expiry: gift.expiry,
        });
    }

    #[avm_sdk::method(name = "claim", events = ["SocialClaimClaimed"])]
    pub fn claim(
        &self,
        subject: FixedBytes<32>,
        newAdmin: Address,
        expires: u64,
        signature: FixedBytes<64>,
    ) {
        logged_assert!(self.pending.exists(subject), "socialClaimNotPending");
        logged_assert!(
            global::latest_timestamp() <= expires,
            "socialClaimAttestationExpired"
        );
        logged_assert!(newAdmin != Address::zero(), "socialClaimInvalidNewAdmin");
        logged_assert!(
            newAdmin != global::current_application_address(),
            "socialClaimInvalidNewAdmin"
        );
        let wallet = self.pending.get(subject);

        let message = Bytes::from_slice(SOCIAL_CLAIM_ATTESTATION_DOMAIN.as_bytes())
            .concat(Bytes::from_u64(global::current_application_id().0))
            .concat(subject.as_bytes())
            .concat(newAdmin.as_bytes())
            .concat(Bytes::from_u64(expires));
        avm_sdk::ensure_budget(SOCIAL_CLAIM_VERIFY_BUDGET);
        let attestor = Address::from_bytes_unchecked(self.attestor.value().as_bytes());
        logged_assert!(
            intrinsics::ed25519_verify_bare(message, signature.as_bytes(), attestor),
            "socialClaimBadAttestation"
        );

        AbiCall::new(AppId(wallet), SEL_ARC58_CHANGE_ADMIN)
            .args((newAdmin,))
            .submit();
        self.pending.delete(subject);
        self.directory.set(subject, wallet);
        arc4::emit(SocialClaimClaimed {
            subject,
            wallet,
            newAdmin,
        });
    }

    #[avm_sdk::method(
        name = "refund",
        events = ["SocialClaimDropped", "SocialClaimRefunded"]
    )]
    pub fn refund(&self, subject: FixedBytes<32>, senderWallet: u64, asset: u64) {
        logged_assert!(self.pending.exists(subject), "socialClaimNotPending");
        let key = GiftKey {
            subject,
            senderWallet,
            asset,
        };
        logged_assert!(self.gifts.exists(key), "socialClaimNoGift");
        let gift = self.gifts.get(key);
        let (amount, expiry, payer) = (gift.amount, gift.expiry, gift.payer);
        logged_assert!(
            global::latest_timestamp() > expiry,
            "socialClaimNotExpired"
        );

        let wallet = AppId(self.pending.get(subject));
        let (controlledBytes, exists) = intrinsics::app_global_get_ex_bytes(
            AppId(senderWallet).0,
            Bytes::from_slice(ABSTRACT_ACCOUNT_GS_KEY_CONTROLLED_ADDRESS),
        );
        let refundedTo = Address::from_bytes_unchecked(controlledBytes);
        if !exists || !self.canReceive(refundedTo, asset, amount) {
            self.gifts.delete(key);
            self.returnGiftStorage(payer, senderWallet, wallet);
            arc4::emit(SocialClaimDropped {
                subject,
                wallet: wallet.0,
                senderWallet,
                asset,
                amount,
            });
            return;
        }

        AbiCall::new(wallet, SEL_ARC58_REKEY_TO)
            .args((global::current_application_address(), false))
            .submit();
        if asset == 0 {
            payment_inner(
                wallet.address(),
                refundedTo,
                amount,
                Some(wallet.address()),
            );
        } else {
            asset_transfer_inner(
                wallet.address(),
                refundedTo,
                asset,
                amount,
                Some(wallet.address()),
            );
        }

        self.gifts.delete(key);
        self.returnGiftStorage(payer, senderWallet, wallet);
        arc4::emit(SocialClaimRefunded {
            subject,
            wallet: wallet.0,
            senderWallet,
            asset,
            amount,
            refundedTo,
        });
    }

    #[avm_sdk::method(name = "prune")]
    pub fn prune(&self, subject: FixedBytes<32>, senderWallet: u64, asset: u64) {
        logged_assert!(
            !self.pending.exists(subject),
            "socialClaimStillPending"
        );
        let key = GiftKey {
            subject,
            senderWallet,
            asset,
        };
        if self.gifts.exists(key) {
            let payer = self.gifts.get(key).payer;
            self.gifts.delete(key);
            let wallet = AppId(self.directory.get(subject));
            self.returnGiftStorage(payer, senderWallet, wallet);
        }
    }

    #[avm_sdk::method(name = "getPending", readonly)]
    pub fn getPending(&self, subject: FixedBytes<32>) -> u64 {
        logged_assert!(self.pending.exists(subject), "socialClaimNotPending");
        self.pending.get(subject)
    }

    #[avm_sdk::method(name = "getGift", readonly)]
    pub fn getGift(&self, subject: FixedBytes<32>, senderWallet: u64, asset: u64) -> Gift {
        let key = GiftKey {
            subject,
            senderWallet,
            asset,
        };
        logged_assert!(self.gifts.exists(key), "socialClaimNoGift");
        self.gifts.get(key)
    }

    fn canReceive(&self, receiver: Address, asset: u64, amount: u64) -> bool {
        if asset == 0 {
            return can_receive_algo(receiver, amount);
        }
        let (_, optedIn) = intrinsics::asset_holding_balance(receiver, AssetId(asset));
        optedIn
    }

    fn requireStorage(&self, mbrPayment: PaymentTxn, amount: u64) {
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == amount,
            "socialClaimInvalidStoragePayment"
        );
    }

    fn returnGiftStorage(&self, payer: Address, senderWallet: u64, giftWallet: AppId) {
        let amount = SOCIAL_CLAIM_GIFT_MBR;
        if can_receive_algo(payer, amount) {
            AbiPayment::new(payer, amount).submit();
            return;
        }
        let (controlledBytes, exists) = intrinsics::app_global_get_ex_bytes(
            AppId(senderWallet).0,
            Bytes::from_slice(ABSTRACT_ACCOUNT_GS_KEY_CONTROLLED_ADDRESS),
        );
        let controlled = Address::from_bytes_unchecked(controlledBytes);
        if exists && can_receive_algo(controlled, amount) {
            AbiPayment::new(controlled, amount).submit();
        } else if can_receive_algo(giftWallet.address(), amount) {
            AbiPayment::new(giftWallet.address(), amount).submit();
        }
    }

    fn requireAkitaWallet(&self, senderWallet: u64) {
        let (factory, exists) = intrinsics::app_global_get_ex_u64(
            self.welcome.value().0,
            Bytes::from_slice(b"factory"),
        );
        logged_assert!(
            exists && is_akita_wallet(senderWallet, factory),
            "socialClaimSenderNotWallet"
        );
    }

    fn requirePosition(&self, pluginCallIndex: u64) {
        logged_assert!(
            pluginCallIndex + 3 == tx::group_index(),
            "socialClaimBadPosition"
        );
    }

    fn requireTtl(&self, ttl: u64) {
        logged_assert!(
            ttl >= SOCIAL_CLAIM_MIN_TTL && ttl <= SOCIAL_CLAIM_MAX_TTL,
            "socialClaimInvalidTtl"
        );
    }

    fn requireManager(&self) {
        logged_assert!(
            tx::sender() == self.manager.value(),
            "socialClaimManagerOnly"
        );
    }
}

fn payment_inner(sender: Address, receiver: Address, amount: u64, rekeyTo: Option<Address>) {
    itxn::begin();
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_sender(sender);
    itxn::field_receiver(receiver);
    itxn::field_amount(amount);
    if let Some(r) = rekeyTo {
        itxn::field_rekey_to(r);
    }
    itxn::field_fee(0);
    itxn::submit();
}

fn asset_transfer_inner(
    sender: Address,
    receiver: Address,
    asset: u64,
    amount: u64,
    rekeyTo: Option<Address>,
) {
    itxn::begin();
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_sender(sender);
    itxn::field_xfer_asset(AssetId(asset));
    itxn::field_asset_receiver(receiver);
    itxn::field_asset_amount(amount);
    if let Some(r) = rekeyTo {
        itxn::field_rekey_to(r);
    }
    itxn::field_fee(0);
    itxn::submit();
}
