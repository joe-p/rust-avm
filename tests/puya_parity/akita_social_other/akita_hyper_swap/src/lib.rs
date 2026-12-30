//! Port of Akita's `HyperSwap` (`hyper-swap/contract.algo.ts`, `hyper-swap/base.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{AbiAssetTransfer, AbiCall, AbiPayment};
use avm_sdk::gtxn::{AssetTransferTxn, PaymentTxn};
use avm_sdk::{
    Address, AppId, Array, AssetId, BoxMap, Bytes, FixedBytes, GlobalState, String, crypto,
    global, intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "HyperSwap",
    state_totals(global_bytes = 1, global_uints = 2, local_bytes = 0, local_uints = 0)
)]
pub struct HyperSwap {
    #[state(key = "offer_cursor")]
    offerCursor: GlobalState<u64>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,

    #[state(key_prefix = "o")]
    offers: BoxMap<u64, OfferValue>,
    #[state(key_prefix = "p")]
    participants: BoxMap<ParticipantKey, RefundValue>,
    #[state(key_prefix = "h")]
    hashes: BoxMap<HashKey, RefundValue>,
    #[state(key_prefix = "f")]
    offerRefunds: BoxMap<u64, RefundValue>,
    #[state(key_prefix = "r")]
    offerRegistry: BoxMap<u64, u64>,
}

#[avm_sdk::contract(name = "HyperSwap")]
impl HyperSwap {
    fn mbr_data(&self) -> HyperSwapMBRData {
        HyperSwapMBRData {
            offers: OFFERS_MBR + OFFER_REFUNDS_MBR + OFFER_REGISTRY_MBR,
            participants: PARTICIPANTS_MBR,
            hashes: HASHES_MBR,
            mm: Object57CB3C34 {
                root: META_MERKLE_HYPER_SWAP_ROOT_MBR,
                data: META_MERKLE_HYPER_SWAP_DATA_MBR,
            },
        }
    }

    fn root_name(&self, id: u64, participants: bool) -> String {
        let tag = if participants {
            Bytes::from_slice(b"p")
        } else {
            Bytes::from_slice(b"t")
        };
        String::from_bytes_unchecked(tag.concat(Bytes::from_u64(id)))
    }

    fn new_offer_id(&self) -> u64 {
        let id = self.offerCursor.value();
        self.offerCursor.set(id + 1);
        id
    }

    fn terms(&self, id: u64) -> FixedBytes<32> {
        let offer = self.offers.get(id);
        let digest = crypto::sha256(
            Bytes::from_u64(id)
                .concat(offer.root.as_bytes())
                .concat(Bytes::from_u64(offer.leaves))
                .concat(offer.participantsRoot.as_bytes())
                .concat(Bytes::from_u64(offer.participantsLeaves))
                .concat(Bytes::from_u64(offer.expiration)),
        );
        FixedBytes::<32>::from_bytes_unchecked(digest)
    }

    fn verify_leaf(
        &self,
        id: u64,
        participants: bool,
        leaf: FixedBytes<32>,
        proof: Array<FixedBytes<32>>,
    ) -> bool {
        let registry = self.offerRegistry.get(id);
        AbiCall::new(AppId(registry), SEL_META_VERIFY)
            .args((
                global::current_application_address(),
                self.root_name(id, participants),
                leaf,
                proof,
                MERKLE_TREE_TYPE_TRADE,
            ))
            .submit_ret::<bool>()
    }

    fn refund_storage(&self, payor: Address, owner: Address, amount: u64) {
        if can_receive_algo(payor, amount) {
            AbiPayment::new(payor, amount).submit();
        } else if can_receive_algo(owner, amount) {
            AbiPayment::new(owner, amount).submit();
        }
    }

    fn release(
        &self,
        id: u64,
        from: Address,
        receiverWallet: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        avm_sdk::logged_assert!(offer.state == STATE_DISBURSING, "errIste");

        let hash = crypto::sha256(crypto::sha256(
            from.as_bytes()
                .concat(receiver.as_bytes())
                .concat(Bytes::from_u64(asset))
                .concat(Bytes::from_u64(amount)),
        ));
        let hashKey = HashKey {
            id,
            hash: FixedBytes::<32>::from_bytes_unchecked(hash),
        };
        avm_sdk::logged_assert!(self.hashes.exists(hashKey), "errLnes");

        let hash_value = self.hashes.get(hashKey);
        let payor = hash_value.payor;
        let refundAmount = hash_value.amount;
        self.hashes.delete(hashKey);

        if asset == 0 {
            AbiPayment::new(receiver, amount).submit();
            self.refund_storage(payor, from, refundAmount);
        } else {
            let (_, is_opted_in) =
                intrinsics::asset_holding_balance(receiver, AssetId(asset));

            if !is_opted_in {
                avm_sdk::logged_assert!(receiverWallet != 0, "errRnoi");
                avm_sdk::logged_assert!(
                    AppId(receiverWallet).address() == receiver,
                    "errRwmm"
                );
                avm_sdk::logged_assert!(
                    refundAmount >= global::asset_opt_in_min_balance(),
                    "errRnoi"
                );

                let optin_plugin = get_plugin_app_list(self.akitaDAO.value()).optin;
                let can_opt_in = AbiCall::new(AppId(receiverWallet), SEL_ARC58_CAN_CALL)
                    .args((
                        optin_plugin,
                        CALLER_TYPE_GLOBAL,
                        global::current_application_address(),
                        String::empty(),
                        FixedBytes::<4>::zero(),
                    ))
                    .submit_ret::<bool>();
                avm_sdk::logged_assert!(can_opt_in, "errRnoi");

                arc58_opt_in_and_send(
                    self.akitaDAO.value(),
                    AppId(receiverWallet),
                    String::empty(),
                    Array::from((asset,)),
                    Array::from((amount,)),
                );

                let optInCost = global::asset_opt_in_min_balance();
                if refundAmount > optInCost {
                    self.refund_storage(payor, from, refundAmount - optInCost);
                }
            } else {
                AbiAssetTransfer::new(AssetId(asset), receiver, amount).submit();
                self.refund_storage(payor, from, refundAmount);
            }
        }

        let newEscrowed = offer.escrowed - 1;
        self.offers.modify(id, move |mut v| {
            v.escrowed = newEscrowed;
            if newEscrowed == 0 {
                v.state = STATE_COMPLETED;
            }
            v
        });
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.offerCursor.set(0);
    }

    #[avm_sdk::method]
    pub fn offer(
        &self,
        payment: PaymentTxn,
        root: FixedBytes<32>,
        leaves: u64,
        participantsRoot: FixedBytes<32>,
        participantsLeaves: u64,
        expiration: u64,
    ) {
        avm_sdk::logged_assert!(root != participantsRoot, "errBrot");
        avm_sdk::logged_assert!(expiration > global::latest_timestamp(), "errOfex");
        avm_sdk::logged_assert!(
            expiration - global::latest_timestamp() <= MAX_OFFER_DURATION,
            "errOtlg"
        );

        let costs = self.mbr_data();
        let metaMerklesCost = costs.mm.root + costs.mm.data;
        let hyperSwapOfferMBRAmount =
            costs.offers + costs.participants + (metaMerklesCost * 2);
        let payor = payment.sender();

        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            payment.amount() == hyperSwapOfferMBRAmount,
            "errIpay"
        );

        let id = self.new_offer_id();
        let metaMerklesAppID = get_akita_app_list(self.akitaDAO.value()).metaMerkles;
        self.offerRegistry.set(id, metaMerklesAppID);

        AbiCall::new(AppId(metaMerklesAppID), SEL_META_ADD_ROOT)
            .txns((AbiPayment::new(
                AppId(metaMerklesAppID).address(),
                metaMerklesCost,
            ),))
            .args((
                self.root_name(id, false),
                root,
                MERKLE_TREE_TYPE_TRADE,
            ))
            .submit();

        AbiCall::new(AppId(metaMerklesAppID), SEL_META_ADD_ROOT)
            .txns((AbiPayment::new(
                AppId(metaMerklesAppID).address(),
                metaMerklesCost,
            ),))
            .args((
                self.root_name(id, true),
                participantsRoot,
                MERKLE_TREE_TYPE_TRADE,
            ))
            .submit();

        self.participants.set(
            ParticipantKey {
                id,
                address: tx::sender(),
            },
            RefundValue {
                amount: costs.participants,
                payor,
            },
        );
        self.offerRefunds.set(
            id,
            RefundValue {
                amount: costs.offers + (metaMerklesCost * 2),
                payor,
            },
        );

        self.offers.set(
            id,
            OfferValue {
                state: if participantsLeaves == 1 {
                    STATE_ESCROWING
                } else {
                    STATE_OFFERED
                },
                root,
                leaves,
                escrowed: 0,
                participantsRoot,
                participantsLeaves,
                acceptances: 1,
                expiration,
            },
        );
    }

    #[avm_sdk::method]
    pub fn accept(
        &self,
        mbrPayment: PaymentTxn,
        id: u64,
        proof: Array<FixedBytes<32>>,
        terms: FixedBytes<32>,
    ) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        avm_sdk::logged_assert!(terms == self.terms(id), "errTmis");
        let offer = self.offers.get(id);
        let state = offer.state;
        let expiration = offer.expiration;
        let acceptances = offer.acceptances;
        let participantsLeaves = offer.participantsLeaves;

        avm_sdk::logged_assert!(state == STATE_OFFERED, "errIste");
        avm_sdk::logged_assert!(expiration > global::latest_timestamp(), "errOfex");
        avm_sdk::logged_assert!(
            self.verify_leaf(
                id,
                true,
                FixedBytes::<32>::from_bytes_unchecked(crypto::sha256(crypto::sha256(
                    tx::sender().as_bytes()
                ))),
                proof,
            ),
            "errNprt"
        );

        let senderParticipantKey = ParticipantKey {
            id,
            address: tx::sender(),
        };
        avm_sdk::logged_assert!(
            !self.participants.exists(senderParticipantKey),
            "errEacc"
        );
        let newAcceptances = acceptances + 1;
        self.offers.modify(id, move |mut v| {
            v.acceptances = newAcceptances;
            if participantsLeaves == newAcceptances {
                v.state = STATE_ESCROWING;
            }
            v
        });

        let costs = self.mbr_data();
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            mbrPayment.amount() == costs.participants,
            "errIpay"
        );

        self.participants.set(
            senderParticipantKey,
            RefundValue {
                amount: costs.participants,
                payor: mbrPayment.sender(),
            },
        );
    }

    #[avm_sdk::method]
    pub fn escrow(
        &self,
        payment: PaymentTxn,
        id: u64,
        receiver: Address,
        amount: u64,
        proof: Array<FixedBytes<32>>,
    ) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        let state = offer.state;
        let escrowed = offer.escrowed;
        let leaves = offer.leaves;
        let expiration = offer.expiration;

        avm_sdk::logged_assert!(state == STATE_ESCROWING, "errIste");
        avm_sdk::logged_assert!(expiration > global::latest_timestamp(), "errOfex");
        let senderParticipantKey = ParticipantKey {
            id,
            address: tx::sender(),
        };
        avm_sdk::logged_assert!(
            self.participants.exists(senderParticipantKey),
            "errNprt"
        );

        let hash = crypto::sha256(crypto::sha256(
            tx::sender()
                .as_bytes()
                .concat(receiver.as_bytes())
                .concat(Bytes::from_u64(0))
                .concat(Bytes::from_u64(amount)),
        ));
        let hashKey = HashKey {
            id,
            hash: FixedBytes::<32>::from_bytes_unchecked(hash),
        };
        avm_sdk::logged_assert!(!self.hashes.exists(hashKey), "errLaes");
        avm_sdk::logged_assert!(
            self.verify_leaf(id, false, hashKey.hash, proof),
            "errCvlf"
        );

        let costs = self.mbr_data();
        assert_plain_payment(payment);
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(
            payment.amount() == amount + costs.hashes,
            "errIpay"
        );

        self.hashes.set(
            hashKey,
            RefundValue {
                amount: costs.hashes,
                payor: payment.sender(),
            },
        );

        let newEscrowed = escrowed + 1;
        self.offers.modify(id, move |mut v| {
            v.escrowed = newEscrowed;
            if leaves == newEscrowed {
                v.state = STATE_DISBURSING;
            }
            v
        });
    }

    #[avm_sdk::method]
    pub fn escrowAsa(
        &self,
        mbrPayment: PaymentTxn,
        assetXfer: AssetTransferTxn,
        id: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
        proof: Array<FixedBytes<32>>,
    ) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        let state = offer.state;
        let escrowed = offer.escrowed;
        let leaves = offer.leaves;
        let expiration = offer.expiration;

        avm_sdk::logged_assert!(state == STATE_ESCROWING, "errIste");
        avm_sdk::logged_assert!(expiration > global::latest_timestamp(), "errOfex");
        let senderParticipantKey = ParticipantKey {
            id,
            address: tx::sender(),
        };
        avm_sdk::logged_assert!(
            self.participants.exists(senderParticipantKey),
            "errNprt"
        );

        let hash = crypto::sha256(crypto::sha256(
            tx::sender()
                .as_bytes()
                .concat(receiver.as_bytes())
                .concat(Bytes::from_u64(asset))
                .concat(Bytes::from_u64(amount)),
        ));
        let hashKey = HashKey {
            id,
            hash: FixedBytes::<32>::from_bytes_unchecked(hash),
        };
        avm_sdk::logged_assert!(!self.hashes.exists(hashKey), "errLaes");
        avm_sdk::logged_assert!(
            self.verify_leaf(id, false, hashKey.hash, proof),
            "errCvlf"
        );

        let costs = self.mbr_data();
        let mut mbrAmount = costs.hashes;
        if !receiver.is_opted_in_asset(AssetId(asset)) {
            mbrAmount += global::asset_opt_in_min_balance();
        }

        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        avm_sdk::logged_assert!(mbrPayment.amount() == mbrAmount, "errIpay");

        assert_safe_asset_transfer(assetXfer, tx::sender());
        avm_sdk::logged_assert!(
            assetXfer.asset_receiver() == global::current_application_address(),
            "errIxfr"
        );
        avm_sdk::logged_assert!(assetXfer.xfer_asset().0 == asset, "errIxfr");
        avm_sdk::logged_assert!(assetXfer.asset_amount() == amount, "errIxfr");

        self.hashes.set(
            hashKey,
            RefundValue {
                amount: mbrAmount,
                payor: mbrPayment.sender(),
            },
        );

        let newEscrowed = escrowed + 1;
        self.offers.modify(id, move |mut v| {
            v.escrowed = newEscrowed;
            if leaves == newEscrowed {
                v.state = STATE_DISBURSING;
            }
            v
        });
    }

    #[avm_sdk::method]
    pub fn disburse(
        &self,
        id: u64,
        receiverWallet: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        self.release(id, tx::sender(), receiverWallet, receiver, asset, amount);
    }

    #[avm_sdk::method]
    pub fn disburseFrom(
        &self,
        id: u64,
        from: Address,
        receiverWallet: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        self.release(id, from, receiverWallet, receiver, asset, amount);
    }

    #[avm_sdk::method]
    pub fn cancel(&self, id: u64, proof: Array<FixedBytes<32>>) {
        let _ = proof;
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        let state = offer.state;
        let escrowed = offer.escrowed;
        let leaves = offer.leaves;
        let expiration = offer.expiration;
        avm_sdk::logged_assert!(
            state == STATE_OFFERED
                || state == STATE_ESCROWING
                || (state == STATE_DISBURSING
                    && escrowed == leaves
                    && expiration <= global::latest_timestamp()),
            "errIste"
        );

        let senderParticipantKey = ParticipantKey {
            id,
            address: tx::sender(),
        };
        avm_sdk::logged_assert!(
            self.participants.exists(senderParticipantKey),
            "errNacp"
        );

        if escrowed == 0 {
            self.offers.modify(id, |mut v| {
                v.state = STATE_CANCEL_COMPLETED;
                v
            });
        } else {
            self.offers.modify(id, |mut v| {
                v.state = STATE_CANCELLED;
                v
            });
        }
    }

    #[avm_sdk::method]
    pub fn withdraw(
        &self,
        id: u64,
        receiver: Address,
        asset: u64,
        amount: u64,
        proof: Array<FixedBytes<32>>,
    ) {
        let _ = proof;
        self.return_leaf(id, tx::sender(), receiver, asset, amount);
    }

    #[avm_sdk::method]
    pub fn withdrawFor(
        &self,
        id: u64,
        from: Address,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        self.return_leaf(id, from, receiver, asset, amount);
    }

    fn return_leaf(
        &self,
        id: u64,
        from: Address,
        receiver: Address,
        asset: u64,
        amount: u64,
    ) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        let state = offer.state;
        let escrowed = offer.escrowed;
        avm_sdk::logged_assert!(state == STATE_CANCELLED, "errIste");
        avm_sdk::logged_assert!(escrowed > 0, "errNtwd");

        let hash = crypto::sha256(crypto::sha256(
            from.as_bytes()
                .concat(receiver.as_bytes())
                .concat(Bytes::from_u64(asset))
                .concat(Bytes::from_u64(amount)),
        ));
        let hashKey = HashKey {
            id,
            hash: FixedBytes::<32>::from_bytes_unchecked(hash),
        };
        avm_sdk::logged_assert!(self.hashes.exists(hashKey), "errLnes");

        let hash_value = self.hashes.get(hashKey);
        let payor = hash_value.payor;
        let refundAmount = hash_value.amount;
        self.hashes.delete(hashKey);

        if asset == 0 {
            AbiPayment::new(from, amount).submit();
        } else {
            AbiAssetTransfer::new(AssetId(asset), from, amount).submit();
        }

        self.refund_storage(payor, from, refundAmount);

        let newEscrowed = escrowed - 1;
        self.offers.modify(id, move |mut v| {
            v.escrowed = newEscrowed;
            if newEscrowed == 0 {
                v.state = STATE_CANCEL_COMPLETED;
            }
            v
        });
    }

    #[avm_sdk::method]
    pub fn cleanupParticipant(&self, id: u64, participant: Address) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        let state = offer.state;
        let expiration = offer.expiration;
        let acceptances = offer.acceptances;
        let escrowed = offer.escrowed;

        let is_completed = state == STATE_COMPLETED
            || state == STATE_CANCEL_COMPLETED
            || state == STATE_CANCELLED;
        let is_expired = (state == STATE_OFFERED || state == STATE_ESCROWING)
            && expiration <= global::latest_timestamp()
            && escrowed == 0;
        avm_sdk::logged_assert!(is_completed || is_expired, "errIste");

        let participantKey = ParticipantKey {
            id,
            address: participant,
        };
        avm_sdk::logged_assert!(
            self.participants.exists(participantKey),
            "errNpfd"
        );
        let refund = self.participants.get(participantKey);
        self.participants.delete(participantKey);

        self.offers.modify(id, move |mut v| {
            v.acceptances = acceptances - 1;
            v
        });

        self.refund_storage(refund.payor, participant, refund.amount);
    }

    #[avm_sdk::method]
    pub fn cleanupOffer(&self, id: u64) {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        let offer = self.offers.get(id);
        let state = offer.state;
        let expiration = offer.expiration;
        let acceptances = offer.acceptances;
        let escrowed = offer.escrowed;

        let is_completed =
            state == STATE_COMPLETED || state == STATE_CANCEL_COMPLETED;
        let is_expired = (state == STATE_OFFERED || state == STATE_ESCROWING)
            && expiration <= global::latest_timestamp()
            && escrowed == 0;
        avm_sdk::logged_assert!(is_completed || is_expired, "errIste");
        avm_sdk::logged_assert!(acceptances == 0, "errPncl");

        let refund = self.offerRefunds.get(id);
        let registry = self.offerRegistry.get(id);
        AbiCall::new(AppId(registry), SEL_META_DELETE_ROOT)
            .args((self.root_name(id, false),))
            .submit();
        AbiCall::new(AppId(registry), SEL_META_DELETE_ROOT)
            .args((self.root_name(id, true),))
            .submit();
        self.offers.delete(id);
        self.offerRefunds.delete(id);
        self.offerRegistry.delete(id);
        AbiPayment::new(refund.payor, refund.amount).submit();
    }

    #[avm_sdk::method(readonly)]
    pub fn offerTerms(&self, id: u64) -> FixedBytes<32> {
        avm_sdk::logged_assert!(self.offers.exists(id), "errNofr");
        self.terms(id)
    }

    #[avm_sdk::method]
    pub fn optIn(&self, payment: PaymentTxn, asset: u64) {
        avm_sdk::logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpmr"
        );
        avm_sdk::logged_assert!(
            payment.amount() == global::asset_opt_in_min_balance(),
            "errIpma"
        );
        AbiAssetTransfer::new(
            AssetId(asset),
            global::current_application_address(),
            0,
        )
        .submit();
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

    #[avm_sdk::method(readonly)]
    pub fn mbr(&self) -> HyperSwapMBRData {
        self.mbr_data()
    }
}
