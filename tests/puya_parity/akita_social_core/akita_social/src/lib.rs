//! Port of Akita Social's `AkitaSocial`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/social/contract.algo.ts`,
//! `base.ts`, `types.ts`, `constants.ts`, `errors.ts`, and shared utils).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::AbiPayment;
use avm_sdk::gtxn::{AssetTransferTransaction, ApplicationCallTransaction, PaymentTransaction};
use avm_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, DynamicArray, FixedBytes, GlobalState, String,
    arc4_struct, assert, global, intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaSocial",
    state_totals(global_bytes = 56, global_uints = 8, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaSocial {
    // GLOBAL STATE
    #[state(key = "paywall_id")]
    payWallId: GlobalState<u64>,
    #[state(key = "ref_type_counter")]
    refTypeCounter: GlobalState<u64>,
    #[state(key = "legacy_list_cutoff")]
    legacyListCutoff: GlobalState<u64>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,

    // BOXES
    #[state(key_prefix = "p")]
    posts: BoxMap<Bytes32, PostValue>,
    #[state(key_prefix = "w")]
    paywall: BoxMap<u64, ViewPayWallValue>,
    #[state(key_prefix = "v")]
    votes: BoxMap<Bytes32, VotesValue>,
    #[state(key_prefix = "o")]
    votelist: BoxMap<VoteListKey, VoteListValue>,
    #[state(key_prefix = "x")]
    voteRecords: BoxMap<Bytes32, VoteListValue>,
    #[state(key_prefix = "r")]
    reactions: BoxMap<ReactionsKey, u64>,
    #[state(key_prefix = "e")]
    reactionlist: BoxMap<ReactionListKey, Empty>,
    #[state(key_prefix = "y")]
    reactionRecords: BoxMap<Bytes32, Empty>,
    #[state(key_prefix = "m")]
    meta: BoxMap<Address, MetaValue>,
    #[state(key_prefix = "t")]
    refTypes: BoxMap<u64, RefTypeValue>,
}

impl AkitaSocial {
    #[inline(always)]
    fn dao(&self) -> u64 {
        self.akitaDAO.value()
    }

    #[inline(always)]
    fn escrow_address(&self) -> Address {
        AppId(self.akitaDAOEscrow.value().app).address()
    }

    #[inline(always)]
    fn get_akita_dao_wallet(&self) -> AppId {
        AppId(get_dao_wallet(self.dao()))
    }

    #[inline(always)]
    fn vote_key(&self, user: Address, ref_: Bytes32) -> Bytes32 {
        FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
            user.as_bytes().concat(ref_.as_bytes()),
        ))
    }

    #[inline(always)]
    fn reaction_key(&self, user: Address, ref_: Bytes32, nft: u64) -> Bytes32 {
        FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
            user.as_bytes()
                .concat(ref_.as_bytes())
                .concat(intrinsics::itob(nft)),
        ))
    }

    #[inline(always)]
    fn legacy_vote_key(&self, user: Address, ref_: Bytes32) -> VoteListKey {
        let ub = user.as_bytes();
        let rb = ref_.as_bytes();
        VoteListKey {
            user: FixedBytes::<16>::from_bytes_unchecked(ub.extract(0, 16)),
            r#ref: FixedBytes::<16>::from_bytes_unchecked(rb.extract(0, 16)),
        }
    }

    #[inline(always)]
    fn legacy_reaction_key(&self, user: Address, ref_: Bytes32, nft: u64) -> ReactionListKey {
        let ub = user.as_bytes();
        let rb = ref_.as_bytes();
        ReactionListKey {
            user: FixedBytes::<16>::from_bytes_unchecked(ub.extract(0, 16)),
            r#ref: FixedBytes::<16>::from_bytes_unchecked(rb.extract(0, 16)),
            NFT: nft,
        }
    }

    #[inline(always)]
    fn stamp_legacy_cutoff(&self) {
        if !self.legacyListCutoff.exists() {
            self.legacyListCutoff.set(global::latest_timestamp());
        }
    }

    #[inline(always)]
    fn assert_legacy_ref(&self, ref_: Bytes32) {
        if self.posts.exists(ref_) {
            let ok = if self.legacyListCutoff.exists() {
                self.posts.get(ref_).timestamp < self.legacyListCutoff.value()
            } else {
                true
            };
            avm_sdk::logged_assert!(ok, "errLref");
        } else {
            avm_sdk::logged_assert!(false, "errLref");
        }
    }

    #[inline(always)]
    fn wall_gate_id(&self, ref_bytes: Bytes32, creator: Address) -> u64 {
        if ref_bytes.as_bytes() == creator.as_bytes() && self.meta.exists(creator) {
            self.meta.get(creator).addressGateID
        } else {
            0
        }
    }

    fn assert_pay_wall(&self, use_pay_wall: bool, pay_wall_id: u64) {
        let ok = if !use_pay_wall {
            pay_wall_id == 0
        } else if pay_wall_id != 0 {
            self.paywall.exists(pay_wall_id)
        } else {
            let default_id = self.meta.get(tx::sender()).defaultPayWallID;
            self.paywall.exists(default_id)
        };
        avm_sdk::logged_assert!(ok, "errIpwl");
    }

    #[inline(always)]
    fn is_reply(post_type: u8) -> bool {
        post_type == POST_TYPE_REPLY || post_type == POST_TYPE_EDIT_REPLY
    }

    #[inline(always)]
    fn get_base_ref_length(post_type: u8) -> u64 {
        match post_type {
            POST_TYPE_POST => 36,
            POST_TYPE_REPLY => 68,
            POST_TYPE_EDIT_POST => 68,
            POST_TYPE_EDIT_REPLY => 100,
            _ => 36,
        }
    }

    #[inline(always)]
    fn is_amended(ref_: Bytes, post_type: u8) -> bool {
        ref_.len() > Self::get_base_ref_length(post_type)
    }

    fn to_bytes32(&self, ty: u64, ref_: Bytes) -> (Bytes32, Address) {
        let mut creator = global::zero_address();
        let ref_bytes: Bytes32;
        match ty {
            REF_TYPE_POST => {
                avm_sdk::logged_assert!(ref_.len() == 32, "errIrfl");
                ref_bytes = FixedBytes::<32>::from_bytes(ref_);
            }
            REF_TYPE_ASSET => {
                avm_sdk::logged_assert!(ref_.len() == 8, "errIrfl");
                let asset = AssetId(intrinsics::btoi(ref_));
                avm_sdk::logged_assert!(asset.total() > 0, "errIast");
                ref_bytes = FixedBytes::<32>::from_bytes(ref_.concat(Bytes::bzero(24)));
                creator = asset.creator();
            }
            REF_TYPE_ADDRESS => {
                avm_sdk::logged_assert!(ref_.len() == 32, "errIrfl");
                ref_bytes = FixedBytes::<32>::from_bytes(ref_);
                creator = Address::from_bytes(ref_bytes.as_bytes());
                avm_sdk::logged_assert!(
                    ref_.extract_from(8) != Bytes::bzero(24)
                        || ref_.extract(0, 8) == Bytes::bzero(8),
                    "errRsrf"
                );
            }
            REF_TYPE_APP => {
                avm_sdk::logged_assert!(ref_.len() == 8, "errIrfl");
                let app = AppId(intrinsics::btoi(ref_));
                avm_sdk::logged_assert!(app.approval_program().len() > 0, "errIapp");
                ref_bytes = FixedBytes::<32>::from_bytes(ref_.concat(Bytes::bzero(24)));
                creator = app.creator();
            }
            _ => {
                avm_sdk::logged_assert!(self.refTypes.exists(ty), "errNrtp");
                ref_bytes = FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
                    intrinsics::itob(ty).concat(ref_),
                ));
            }
        }
        (ref_bytes, creator)
    }

    fn load_post_with_access_check(&self, ref_: Bytes32) -> Address {
        avm_sdk::logged_assert!(!is_banned(self.dao(), tx::sender()), "errBand");
        avm_sdk::logged_assert!(self.posts.exists(ref_), "errNpst");
        let creator = self.posts.get(ref_).creator;
        avm_sdk::logged_assert!(!is_blocked(self.dao(), creator, tx::sender()), "errBlkd");
        creator
    }

    fn compute_post_key(&self, timestamp: u64, nonce: FixedBytes<24>) -> Bytes32 {
        avm_sdk::logged_assert!(
            global::latest_timestamp() - timestamp <= MAX_TIMESTAMP_DRIFT,
            "errTsol"
        );
        FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
            tx::sender()
                .as_bytes()
                .concat(intrinsics::itob(timestamp))
                .concat(nonce.as_bytes()),
        ))
    }

    fn resolve_parent_context(&self, ty: u64, ref_: Bytes) -> (Bytes32, u64, u64) {
        let (ref_bytes, fallback) = self.to_bytes32(ty, ref_);
        if ty == REF_TYPE_POST {
            avm_sdk::logged_assert!(self.posts.exists(ref_bytes), "errNpst");
        }
        let added_mbr = self.create_empty_post_if_necessary(ref_bytes, fallback);
        let post = self.posts.get(ref_bytes);
        let wall_gate = self.wall_gate_id(ref_bytes, post.creator);
        let post_gate_id = if wall_gate != 0 { wall_gate } else { post.gateID };
        (ref_bytes, added_mbr, post_gate_id)
    }

    #[inline(always)]
    fn materialized_mbr(added_mbr: u64, legacy: bool) -> u64 {
        if legacy && added_mbr > 0 {
            added_mbr - (MIN_POSTS_MBR - LEGACY_MIN_POSTS_MBR)
        } else {
            added_mbr
        }
    }

    fn verify_edit_amendment(
        &self,
        amendment: Bytes32,
        cid: CID,
    ) -> (Bytes, u64, bool, u64, u8, Bytes32) {
        let post = self.posts.get(amendment);
        avm_sdk::logged_assert!(post.creator == tx::sender(), "errNedt");
        avm_sdk::logged_assert!(!Self::is_amended(post.r#ref, post.postType), "errEamd");
        let edit_key = FixedBytes::<32>::from_bytes_unchecked(intrinsics::sha256(
            tx::sender()
                .as_bytes()
                .concat(amendment.as_bytes())
                .concat(cid.as_bytes()),
        ));
        let new_ref = post
            .r#ref
            .concat(Bytes::from_slice(b"a").concat(edit_key.as_bytes()));
        let mut updated = post;
        updated.r#ref = new_ref;
        self.posts.set(amendment, updated);
        (
            post.r#ref,
            post.gateID,
            post.usePayWall,
            post.payWallID,
            post.postType,
            edit_key,
        )
    }

    fn prepare_reply_edit(
        &self,
        amendment: Bytes32,
        cid: CID,
    ) -> (Bytes32, u64, u64, bool, u64, Bytes32) {
        avm_sdk::logged_assert!(self.posts.exists(amendment), "errNrpl");
        let (ref_, gate_id, use_pay_wall, pay_wall_id, post_type, edit_key) =
            self.verify_edit_amendment(amendment, cid);
        avm_sdk::logged_assert!(Self::is_reply(post_type), "errNarp");
        let parent_post_ref =
            FixedBytes::<32>::from_bytes_unchecked(ref_.extract(36, 32));
        let parent = self.posts.get(parent_post_ref);
        let wall_gate = self.wall_gate_id(parent_post_ref, parent.creator);
        let og_post_gate_id = if wall_gate != 0 { wall_gate } else { parent.gateID };
        (
            parent_post_ref,
            og_post_gate_id,
            gate_id,
            use_pay_wall,
            pay_wall_id,
            edit_key,
        )
    }

    fn read_social_impact_inputs(&self, account: Address) -> SocialImpactInputs {
        let mut has_meta = false;
        let mut streak = 0u64;
        let mut start_date = 0u64;
        if self.meta.exists(account) {
            let m = self.meta.get(account);
            has_meta = true;
            streak = m.streak;
            start_date = m.startDate;
        }
        let mut vote_count = 0u64;
        let mut is_negative = false;
        let account_key = FixedBytes::<32>::from_bytes_unchecked(account.as_bytes());
        if self.votes.exists(account_key) {
            let v = self.votes.get(account_key);
            vote_count = v.voteCount;
            is_negative = v.isNegative;
        }
        SocialImpactInputs {
            hasMeta: has_meta,
            streak,
            startDate: start_date,
            voteCount: vote_count,
            isNegative: is_negative,
        }
    }

    fn get_user_impact(&self, account: Address) -> u64 {
        let inputs = self.read_social_impact_inputs(account);
        get_user_impact(self.dao(), account, inputs)
    }

    fn fee_referrer(&self, referrer: Address, legacy: bool) -> Address {
        if legacy {
            referrer_or_zero_address(legacy_wallet_of(self.dao(), tx::sender()))
        } else {
            referrer
        }
    }

    fn legacy_terms(&self, legacy: bool) -> bool {
        legacy_terms(self.dao(), legacy)
    }

    fn send_post_payment(&self, referrer: Address, legacy: bool) -> u64 {
        let akta = get_akita_assets(self.dao()).0;
        let post_fee = get_social_fees(self.dao()).0;
        let escrow = self.escrow_address();
        let (leftover, referral_mbr) = send_referral_payment_to(
            self.dao(),
            self.fee_referrer(referrer, legacy),
            akta,
            post_fee,
            escrow,
        );
        abi_asset_transfer(akta, escrow, leftover);
        referral_mbr
    }

    fn tip_creator(&self, creator: Address, referrer: Address, legacy: bool) -> (u64, u64) {
        let (_, react_fee, impact_tax_min, impact_tax_max) = get_social_fees(self.dao());
        let dao = self.dao();
        if creator == global::zero_address() {
            let akta = get_akita_assets(dao).0;
            let escrow = self.escrow_address();
            abi_asset_transfer(akta, escrow, react_fee);
            return (0, 0);
        }

        let creator_impact = self.get_user_impact(creator);
        let tax = calc_percent(
            react_fee,
            impact_range(creator_impact, impact_tax_min, impact_tax_max),
        );

        let mut wallet = 0u64;
        if self.meta.exists(creator) {
            wallet = self.meta.get(creator).wallet;
        }

        let mut send_type = TIP_SEND_TYPE_DIRECT;
        let mut arc58 = 0u64;
        let mut receiver = creator;
        if legacy {
            let info = check_tip_mbr_requirements(dao, creator, wallet);
            send_type = info.r#type;
            arc58 = info.arc58;
        } else {
            wallet = tip_wallet(dao, creator, wallet);
            let (t, a, r) = tip_route(dao, creator, wallet);
            send_type = t;
            arc58 = a;
            receiver = r;
        }

        let akta = get_akita_assets(dao).0;
        let escrow = self.escrow_address();
        let (leftover, referral_mbr) = send_referral_payment_to(
            dao,
            referrer,
            akta,
            tax,
            escrow,
        );

        if send_type == TIP_SEND_TYPE_ARC58 {
            arc58_send_reaction_payments(
                dao,
                wallet,
                akta,
                leftover,
                react_fee - tax,
                escrow,
            );
            return (arc58, referral_mbr);
        }

        send_direct_reaction_payments(
            receiver,
            akta,
            leftover,
            react_fee - tax,
            escrow,
        );
        (0, referral_mbr)
    }

    fn create_empty_post_if_necessary(&self, key: Bytes32, creator: Address) -> u64 {
        if !self.posts.exists(key) {
            self.stamp_legacy_cutoff();
            self.posts.set(
                key,
                PostValue {
                    r#ref: Bytes::empty(),
                    creator,
                    timestamp: global::latest_timestamp(),
                    gateID: 0,
                    usePayWall: false,
                    payWallID: 0,
                    againstContentPolicy: false,
                    postType: POST_TYPE_POST,
                    creatorFlags: 0,
                    moderatorFlags: 0,
                },
            );
            return mbr_data(0, 0, 0).posts;
        }
        0
    }

    fn update_streak(&self, account: Address) {
        avm_sdk::logged_assert!(self.meta.exists(account), "errNmta");
        let mut m = self.meta.get(account);
        let old_last_active = m.lastActive;
        let this_window_start = global::latest_timestamp()
            - ((global::latest_timestamp() - m.startDate) % ONE_DAY);
        let last_window_start = this_window_start - ONE_DAY;
        m.lastActive = global::latest_timestamp();
        if last_window_start > old_last_active {
            m.streak = 1;
            self.meta.set(account, m);
            return;
        }
        if old_last_active < this_window_start {
            m.streak += 1;
        }
        self.meta.set(account, m);
    }

    fn calc_votes(&self, ref_: Bytes32, is_up: bool, impact: u64) -> (u64, bool) {
        if !self.votes.exists(ref_) {
            return (impact, !is_up);
        }
        let v = self.votes.get(ref_);
        let is_negative = v.isNegative;
        let vote_count = v.voteCount;
        let differing_directions =
            (is_up && is_negative) || (!is_up && !is_negative);
        if vote_count == 0 {
            return (impact, !is_up);
        }
        if impact == vote_count && differing_directions {
            return (0, false);
        }
        let flip = impact > vote_count && differing_directions;
        if flip {
            return (impact - vote_count, !is_negative);
        }
        let new_count = if differing_directions {
            vote_count - impact
        } else {
            vote_count + impact
        };
        (new_count, is_negative)
    }

    fn update_votes(&self, ref_: Bytes32, is_up: bool, impact: u64) {
        let (vote_count, is_negative) = self.calc_votes(ref_, is_up, impact);
        self.votes.set(
            ref_,
            VotesValue {
                voteCount: vote_count,
                isNegative: is_negative,
            },
        );
    }

    fn create_vote_list(&self, ref_: Bytes32, is_up: bool, account: Address, impact: u64) {
        let key = self.vote_key(account, ref_);
        self.voteRecords.set(
            key,
            VoteListValue {
                impact,
                isUp: is_up,
            },
        );
    }

    fn record_vote_payer(&self, mbr_payment: PaymentTransaction, ref_: Bytes32) {
        let key = self.vote_key(tx::sender(), ref_);
        record_payer(
            self.voteRecords.box_key(key),
            mbr_payment.sender(),
            tx::sender(),
        );
    }

    fn create_post(
        &self,
        post_key: Bytes32,
        mbr_payment: PaymentTransaction,
        cid: CID,
        gate_id: u64,
        use_pay_wall: bool,
        pay_wall_id: u64,
        post_type: u8,
        amendment_of: Bytes,
        creator_flags: u64,
        referrer: Address,
        legacy: bool,
    ) {
        avm_sdk::logged_assert!(!is_banned(self.dao(), tx::sender()), "errBand");
        self.assert_pay_wall(use_pay_wall, pay_wall_id);

        let is_edit_post = post_type == POST_TYPE_EDIT_POST;
        let edit_extra_mbr = if is_edit_post { EDIT_BACK_REF_MBR } else { 0 };
        let referral_mbr = self.send_post_payment(referrer, legacy);
        self.validate_post_payment(
            mbr_payment,
            cid,
            is_edit_post,
            edit_extra_mbr + referral_mbr,
            self.legacy_terms(legacy),
        );

        self.update_streak(tx::sender());
        let impact = self.get_user_impact(tx::sender());
        avm_sdk::logged_assert!(!self.posts.exists(post_key), "errEpst");

        let post_ref = if is_edit_post {
            cid.as_bytes().concat(amendment_of)
        } else {
            cid.as_bytes()
        };

        self.stamp_legacy_cutoff();
        self.posts.set(
            post_key,
            PostValue {
                r#ref: post_ref,
                creator: tx::sender(),
                timestamp: global::latest_timestamp(),
                gateID: gate_id,
                usePayWall: use_pay_wall,
                payWallID: pay_wall_id,
                againstContentPolicy: false,
                postType: post_type,
                creatorFlags: creator_flags,
                moderatorFlags: 0,
            },
        );
        self.update_votes(post_key, true, impact);
        self.create_vote_list(post_key, true, tx::sender(), impact);
        self.record_vote_payer(mbr_payment, post_key);
    }

    fn create_reply(
        &self,
        reply_key: Bytes32,
        mbr_payment: PaymentTransaction,
        added_mbr: u64,
        cid: CID,
        parent_ref: Bytes32,
        gate_id: u64,
        use_pay_wall: bool,
        pay_wall_id: u64,
        post_type: u8,
        amendment_of: Bytes,
        creator_flags: u64,
        referrer: Address,
        legacy: bool,
    ) {
        avm_sdk::logged_assert!(!is_banned(self.dao(), tx::sender()), "errBand");
        self.assert_pay_wall(use_pay_wall, pay_wall_id);
        let creator = self.posts.get(parent_ref).creator;
        avm_sdk::logged_assert!(!is_blocked(self.dao(), creator, tx::sender()), "errBlkd");

        self.update_streak(tx::sender());

        let is_edit_reply = post_type == POST_TYPE_EDIT_REPLY;
        let (tip_arc58, tip_referral_mbr) =
            self.tip_creator(creator, self.fee_referrer(referrer, legacy), legacy);
        let mut extra = tip_arc58 + tip_referral_mbr;
        let legacy_terms_ = self.legacy_terms(legacy);
        if !legacy_terms_ {
            extra += REPLY_PARENT_REF_MBR;
        }
        extra += Self::materialized_mbr(added_mbr, legacy_terms_);
        if is_edit_reply {
            extra += EDIT_BACK_REF_MBR;
        }
        self.validate_post_payment(mbr_payment, cid, is_edit_reply, extra, legacy_terms_);

        avm_sdk::logged_assert!(!self.posts.exists(reply_key), "errEpst");

        let reply_ref = if is_edit_reply {
            cid.as_bytes()
                .concat(parent_ref.as_bytes())
                .concat(amendment_of)
        } else {
            cid.as_bytes().concat(parent_ref.as_bytes())
        };

        self.stamp_legacy_cutoff();
        self.posts.set(
            reply_key,
            PostValue {
                r#ref: reply_ref,
                creator: tx::sender(),
                timestamp: global::latest_timestamp(),
                gateID: gate_id,
                usePayWall: use_pay_wall,
                payWallID: pay_wall_id,
                againstContentPolicy: false,
                postType: post_type,
                creatorFlags: creator_flags,
                moderatorFlags: 0,
            },
        );
        let sender_impact = self.get_user_impact(tx::sender());
        self.update_votes(reply_key, true, sender_impact);
        self.create_vote_list(reply_key, true, tx::sender(), sender_impact);
        self.record_vote_payer(mbr_payment, reply_key);
    }

    fn create_vote(
        &self,
        mbr_payment: PaymentTransaction,
        mbr_needed: u64,
        ref_: Bytes32,
        is_up: bool,
        referrer: Address,
        legacy: bool,
    ) {
        let creator = self.load_post_with_access_check(ref_);
        avm_sdk::logged_assert!(
            !self.voteRecords.exists(self.vote_key(tx::sender(), ref_))
                && !self.votelist.exists(self.legacy_vote_key(tx::sender(), ref_)),
            "errAvot"
        );
        avm_sdk::logged_assert!(tx::sender() != creator, "errSvot");
        avm_sdk::logged_assert!(!is_up || self.wall_gate_id(ref_, creator) == 0, "errHgte");

        let sender_is_automated = self.meta.get(tx::sender()).automated;
        avm_sdk::logged_assert!(!sender_is_automated, "errAuto");

        self.update_streak(tx::sender());
        let mut extra = 0u64;
        if is_up {
            let tip_referrer = if self.legacy_terms(legacy) {
                global::zero_address()
            } else {
                self.fee_referrer(referrer, legacy)
            };
            let (arc58, referral_mbr) = self.tip_creator(creator, tip_referrer, legacy);
            extra = arc58 + referral_mbr;
        } else {
            let react_fee = get_social_fees(self.dao()).1;
            let akta = get_akita_assets(self.dao()).0;
            let escrow = self.escrow_address();
            abi_asset_transfer(akta, escrow, react_fee);
        }

        let sponsor = if mbr_needed > 0 {
            sponsor_cost(mbr_payment.sender(), tx::sender())
        } else {
            0
        };

        avm_sdk::logged_assert!(
            mbr_payment.receiver() == global::current_application_address()
                && mbr_payment.amount() == mbr_needed + extra + sponsor,
            "errIpay"
        );

        let sender_impact = self.get_user_impact(tx::sender());
        self.update_votes(ref_, is_up, sender_impact);
        self.create_vote_list(ref_, is_up, tx::sender(), sender_impact);
        if sponsor > 0 {
            self.record_vote_payer(mbr_payment, ref_);
        }
    }

    fn create_reaction(
        &self,
        mbr_payment: PaymentTransaction,
        added_mbr: u64,
        ref_: Bytes32,
        nft: u64,
        referrer: Address,
        legacy: bool,
    ) {
        let creator = self.load_post_with_access_check(ref_);
        let (bal, _) = intrinsics::asset_holding_balance(tx::sender(), AssetId(nft));
        avm_sdk::logged_assert!(bal > 0, "errNont");

        let record_key = self.reaction_key(tx::sender(), ref_, nft);
        avm_sdk::logged_assert!(
            !self.reactionRecords.exists(record_key)
                && !self
                    .reactionlist
                    .exists(self.legacy_reaction_key(tx::sender(), ref_, nft)),
            "errArct"
        );

        self.update_streak(tx::sender());

        let reaction_key = ReactionsKey {
            r#ref: ref_,
            NFT: nft,
        };
        let reaction_exists = self.reactions.exists(reaction_key);

        let legacy_terms_ = self.legacy_terms(legacy);
        let tip_referrer = if legacy_terms_ {
            global::zero_address()
        } else {
            self.fee_referrer(referrer, legacy)
        };
        let (tip_arc58, tip_referral_mbr) = self.tip_creator(creator, tip_referrer, legacy);
        let extra = tip_arc58
            + tip_referral_mbr
            + Self::materialized_mbr(added_mbr, legacy_terms_);

        self.validate_react_payment(mbr_payment, reaction_exists, extra, legacy_terms_);

        if reaction_exists {
            let cur = self.reactions.get(reaction_key);
            self.reactions.set(reaction_key, cur + 1);
        } else {
            self.reactions.set(reaction_key, 1);
        }

        let _ = intrinsics::box_create(self.reactionRecords.box_key(record_key), 0);
        record_payer(
            self.reactionRecords.box_key(record_key),
            mbr_payment.sender(),
            tx::sender(),
        );
    }

    fn validate_tip(&self, tip: AssetTransferTransaction, action: u8) {
        let akta = get_akita_assets(self.dao()).0;
        let (post_fee, react_fee, _, _) = get_social_fees(self.dao());
        let amount = if action == TIP_ACTION_POST {
            post_fee
        } else {
            react_fee
        };
        avm_sdk::logged_assert!(
            tip.asset_sender() == global::zero_address()
                && tip.asset_receiver() == global::current_application_address()
                && tip.xfer_asset() == AssetId(akta)
                && tip.asset_amount() == amount,
            "errIxfr"
        );
    }

    fn validate_post_payment(
        &self,
        mbr_payment: PaymentTransaction,
        cid: CID,
        is_amendment: bool,
        extra_amount: u64,
        legacy_terms_: bool,
    ) {
        let m = mbr_data(cid.as_bytes().len(), 0, 0);
        let mut amount = m.posts
            + m.votes
            + m.votelist
            + extra_amount
            + sponsor_cost(mbr_payment.sender(), tx::sender());
        if is_amendment {
            amount += AMENDMENT_MBR;
        }
        if legacy_terms_ {
            amount -= MIN_POSTS_MBR - LEGACY_MIN_POSTS_MBR;
        }
        avm_sdk::logged_assert!(
            mbr_payment.receiver() == global::current_application_address()
                && mbr_payment.amount() == amount,
            "errIpay"
        );
    }

    fn validate_react_payment(
        &self,
        mbr_payment: PaymentTransaction,
        reaction_exists: bool,
        extra: u64,
        legacy_terms_: bool,
    ) {
        let m = mbr_data(0, 0, 0);
        let reactionlist = if legacy_terms_ {
            REACTIONLIST_MBR
        } else {
            REACTION_RECORD_MBR
        };
        let mbr_amount = if reaction_exists {
            reactionlist
        } else {
            m.reactions + reactionlist
        };
        avm_sdk::logged_assert!(
            mbr_payment.receiver() == global::current_application_address()
                && mbr_payment.amount()
                    == mbr_amount + extra + sponsor_cost(mbr_payment.sender(), tx::sender()),
            "errIpay"
        );
    }

    fn create_default_meta(&self, origin: Address, initialized: bool, wallet: u64, automated: bool) {
        self.meta.set(
            origin,
            MetaValue {
                initialized,
                wallet,
                streak: 1,
                startDate: global::latest_timestamp(),
                lastActive: global::latest_timestamp(),
                followerIndex: 0,
                followerCount: 0,
                automated,
                followGateID: 0,
                addressGateID: 0,
                defaultPayWallID: 0,
            },
        );
    }

    fn assert_principal_not_banned(&self, principal: Address) {
        if principal != tx::sender() {
            avm_sdk::logged_assert!(!is_banned(self.dao(), principal), "errBand");
        }
    }

    fn edit_post_impl(
        &self,
        mbr_payment: PaymentTransaction,
        tip: AssetTransferTransaction,
        cid: CID,
        amendment: Bytes32,
        creator_flags: u64,
        referrer: Address,
        legacy: bool,
    ) {
        avm_sdk::logged_assert!(self.posts.exists(amendment), "errNpst");
        let (_, gate_id, use_pay_wall, pay_wall_id, post_type, edit_key) =
            self.verify_edit_amendment(amendment, cid);
        avm_sdk::logged_assert!(!Self::is_reply(post_type), "errIsrp");
        self.validate_tip(tip, TIP_ACTION_POST);
        self.create_post(
            edit_key,
            mbr_payment,
            cid,
            gate_id,
            use_pay_wall,
            pay_wall_id,
            POST_TYPE_EDIT_POST,
            amendment.as_bytes(),
            creator_flags,
            referrer,
            legacy,
        );
    }

    fn reply_impl(
        &self,
        mbr_payment: PaymentTransaction,
        tip: AssetTransferTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        ref_: Bytes,
        ty: u64,
        gate_id: u64,
        use_pay_wall: bool,
        pay_wall_id: u64,
        creator_flags: u64,
        referrer: Address,
        legacy: bool,
    ) {
        let reply_key = self.compute_post_key(timestamp, nonce);
        let (ref_bytes, added_mbr, post_gate_id) = self.resolve_parent_context(ty, ref_);
        avm_sdk::logged_assert!(post_gate_id == 0, "errHgte");
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reply(
            reply_key,
            mbr_payment,
            added_mbr,
            cid,
            ref_bytes,
            gate_id,
            use_pay_wall,
            pay_wall_id,
            POST_TYPE_REPLY,
            Bytes::empty(),
            creator_flags,
            referrer,
            legacy,
        );
    }

    fn edit_reply_impl(
        &self,
        mbr_payment: PaymentTransaction,
        tip: AssetTransferTransaction,
        cid: CID,
        amendment: Bytes32,
        creator_flags: u64,
        referrer: Address,
        legacy: bool,
    ) {
        let (parent_post_ref, og_post_gate_id, gate_id, use_pay_wall, pay_wall_id, edit_key) =
            self.prepare_reply_edit(amendment, cid);
        avm_sdk::logged_assert!(og_post_gate_id == 0, "errHgte");
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reply(
            edit_key,
            mbr_payment,
            0,
            cid,
            parent_post_ref,
            gate_id,
            use_pay_wall,
            pay_wall_id,
            POST_TYPE_EDIT_REPLY,
            amendment.as_bytes(),
            creator_flags,
            referrer,
            legacy,
        );
    }

    fn vote_impl(
        &self,
        mbr_payment: PaymentTransaction,
        tip: AssetTransferTransaction,
        ref_: Bytes,
        ty: u64,
        is_up: bool,
        referrer: Address,
        legacy: bool,
    ) {
        let (ref_bytes, mut creator) = self.to_bytes32(ty, ref_);
        if ty == REF_TYPE_POST {
            avm_sdk::logged_assert!(self.posts.exists(ref_bytes), "errNpst");
            creator = self.posts.get(ref_bytes).creator;
        }
        let legacy_terms_ = self.legacy_terms(legacy);
        let votes_mbr = if legacy_terms_ || self.votes.exists(ref_bytes) {
            0
        } else {
            VOTES_MBR
        };
        let mut added_mbr = self.create_empty_post_if_necessary(ref_bytes, creator);
        if legacy_terms_ && added_mbr > 0 {
            added_mbr -= MIN_POSTS_MBR - LEGACY_MIN_POSTS_MBR;
        }
        self.validate_tip(tip, TIP_ACTION_REACT);
        let mbr_needed = mbr_data(0, 0, 0).votelist + added_mbr + votes_mbr;
        self.create_vote(mbr_payment, mbr_needed, ref_bytes, is_up, referrer, legacy);
    }

    fn edit_vote_impl(
        &self,
        mbr_payment: PaymentTransaction,
        tip: AssetTransferTransaction,
        ref_: Bytes32,
        flip: bool,
        referrer: Address,
        legacy: bool,
    ) {
        let key = self.vote_key(tx::sender(), ref_);
        let mut impact = 0u64;
        let mut is_up = false;
        if self.voteRecords.exists(key) {
            let record = self.voteRecords.get(key);
            impact = record.impact;
            is_up = record.isUp;
            let _ = self.voteRecords.delete(key);
        } else {
            let legacy_key = self.legacy_vote_key(tx::sender(), ref_);
            avm_sdk::logged_assert!(self.votelist.exists(legacy_key), "errNvot");
            self.assert_legacy_ref(ref_);
            let record = self.votelist.get(legacy_key);
            impact = record.impact;
            is_up = record.isUp;
            let _ = self.votelist.delete(legacy_key);
        }

        self.update_votes(ref_, !is_up, impact);

        if !flip {
            let (receiver, amount) = release_deposit(
                self.voteRecords.box_key(key),
                tx::sender(),
                VOTELIST_MBR,
            );
            AbiPayment::new(receiver, amount).submit();
            return;
        }

        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_vote(mbr_payment, 0, ref_, !is_up, referrer, legacy);
    }

    fn react_impl(
        &self,
        mbr_payment: PaymentTransaction,
        tip: AssetTransferTransaction,
        ref_: Bytes,
        ty: u64,
        nft: u64,
        referrer: Address,
        legacy: bool,
    ) {
        let (ref_bytes, added_mbr, post_gate_id) = self.resolve_parent_context(ty, ref_);
        avm_sdk::logged_assert!(post_gate_id == 0, "errHgte");
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reaction(mbr_payment, added_mbr, ref_bytes, nft, referrer, legacy);
    }

    fn init_meta_impl(
        &self,
        mbr_payment: PaymentTransaction,
        automated: bool,
        subscription_index: u64,
        nfd: u64,
        akita_nft: u64,
        wallet: u64,
    ) -> u64 {
        avm_sdk::logged_assert!(!self.meta.exists(tx::sender()), "errEmta");
        let m = mbr_data(0, 0, 0);
        avm_sdk::logged_assert!(
            mbr_payment.receiver() == global::current_application_address()
                && mbr_payment.amount() == m.meta + IMPACT_META_MBR,
            "errIpay"
        );

        let impact = get_social_app_list(self.dao()).2;
        AbiPayment::new(AppId(impact).address(), IMPACT_META_MBR).submit();

        if automated {
            self.create_default_meta(tx::sender(), true, wallet, true);
            call_cache_meta_void(self.dao(), tx::sender(), 0, 0, 0);
            return 0;
        }

        self.create_default_meta(tx::sender(), true, wallet, false);
        let impact_score = cache_meta(
            self.dao(),
            tx::sender(),
            subscription_index,
            nfd,
            akita_nft,
        );
        impact_score + 1
    }

    fn update_meta_impl(
        &self,
        follow_gate_id: u64,
        address_gate_id: u64,
        subscription_index: u64,
        nfd: u64,
        akita_nft: u64,
        default_pay_wall_id: u64,
    ) {
        avm_sdk::logged_assert!(self.meta.exists(tx::sender()), "errNmta");
        avm_sdk::logged_assert!(
            default_pay_wall_id == 0 || self.paywall.exists(default_pay_wall_id),
            "errNpwl"
        );
        let mut m = self.meta.get(tx::sender());
        m.followGateID = follow_gate_id;
        m.addressGateID = address_gate_id;
        m.defaultPayWallID = default_pay_wall_id;
        self.meta.set(tx::sender(), m);

        call_cache_meta_void(
            self.dao(),
            tx::sender(),
            subscription_index,
            nfd,
            akita_nft,
        );
    }
}

#[avm_sdk::contract(name = "AkitaSocial")]
impl AkitaSocial {
    #[avm_sdk::init]
    pub fn init_state(&mut self) {
        self.payWallId.set(1);
        self.refTypeCounter.set(BUILT_IN_REF_TYPE_COUNT);
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64, akitaDAOEscrow: EscrowConfig) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.akitaDAOEscrow.set(akitaDAOEscrow);
    }

    #[avm_sdk::method]
    pub fn init(&self) {
        let akta = get_akita_assets(self.dao()).0;
        avm_sdk::logged_assert!(
            !global::current_application_address().is_opted_in_asset(AssetId(akta)),
            "errAopt"
        );
        abi_asset_transfer(
            akta,
            global::current_application_address(),
            0,
        );
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn post(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        let post_key = self.compute_post_key(timestamp, nonce);
        self.validate_tip(tip, TIP_ACTION_POST);
        self.create_post(
            post_key,
            mbrPayment,
            cid,
            gateID,
            usePayWall,
            payWallID,
            POST_TYPE_POST,
            Bytes::empty(),
            creatorFlags,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "post")]
    #[allow(clippy::too_many_arguments)]
    pub fn legacy_post(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
    ) {
        let post_key = self.compute_post_key(timestamp, nonce);
        self.validate_tip(tip, TIP_ACTION_POST);
        self.create_post(
            post_key,
            mbrPayment,
            cid,
            gateID,
            usePayWall,
            payWallID,
            POST_TYPE_POST,
            Bytes::empty(),
            creatorFlags,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn editPost(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        cid: CID,
        amendment: Bytes32,
        creatorFlags: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        self.edit_post_impl(
            mbrPayment,
            tip,
            cid,
            amendment,
            creatorFlags,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "editPost")]
    pub fn legacy_edit_post(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        cid: CID,
        amendment: Bytes32,
        creatorFlags: u64,
    ) {
        self.edit_post_impl(
            mbrPayment,
            tip,
            cid,
            amendment,
            creatorFlags,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn gatedReply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        r#ref: Bytes,
        r#type: u64,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        let reply_key = self.compute_post_key(timestamp, nonce);
        let (ref_bytes, added_mbr, post_gate_id) = self.resolve_parent_context(r#type, r#ref);
        avm_sdk::logged_assert!(
            gate_check_ctx(gateTxn, self.dao(), p.gate_ctx(), post_gate_id),
            "errFgte"
        );
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reply(
            reply_key,
            mbrPayment,
            added_mbr,
            cid,
            ref_bytes,
            gateID,
            usePayWall,
            payWallID,
            POST_TYPE_REPLY,
            Bytes::empty(),
            creatorFlags,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "gatedReply")]
    #[allow(clippy::too_many_arguments)]
    pub fn legacy_gated_reply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        r#ref: Bytes,
        r#type: u64,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
    ) {
        let reply_key = self.compute_post_key(timestamp, nonce);
        let (ref_bytes, added_mbr, post_gate_id) = self.resolve_parent_context(r#type, r#ref);
        avm_sdk::logged_assert!(
            gate_check(gateTxn, self.dao(), tx::sender(), post_gate_id),
            "errFgte"
        );
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reply(
            reply_key,
            mbrPayment,
            added_mbr,
            cid,
            ref_bytes,
            gateID,
            usePayWall,
            payWallID,
            POST_TYPE_REPLY,
            Bytes::empty(),
            creatorFlags,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn reply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        r#ref: Bytes,
        r#type: u64,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        self.reply_impl(
            mbrPayment,
            tip,
            timestamp,
            nonce,
            cid,
            r#ref,
            r#type,
            gateID,
            usePayWall,
            payWallID,
            creatorFlags,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "reply")]
    #[allow(clippy::too_many_arguments)]
    pub fn legacy_reply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: CID,
        r#ref: Bytes,
        r#type: u64,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
    ) {
        self.reply_impl(
            mbrPayment,
            tip,
            timestamp,
            nonce,
            cid,
            r#ref,
            r#type,
            gateID,
            usePayWall,
            payWallID,
            creatorFlags,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn gatedEditReply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        cid: CID,
        amendment: Bytes32,
        creatorFlags: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        let (parent_post_ref, og_post_gate_id, gate_id, use_pay_wall, pay_wall_id, edit_key) =
            self.prepare_reply_edit(amendment, cid);
        avm_sdk::logged_assert!(
            gate_check_ctx(gateTxn, self.dao(), p.gate_ctx(), og_post_gate_id),
            "errFgte"
        );
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reply(
            edit_key,
            mbrPayment,
            0,
            cid,
            parent_post_ref,
            gate_id,
            use_pay_wall,
            pay_wall_id,
            POST_TYPE_EDIT_REPLY,
            amendment.as_bytes(),
            creatorFlags,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "gatedEditReply")]
    pub fn legacy_gated_edit_reply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        cid: CID,
        amendment: Bytes32,
        creatorFlags: u64,
    ) {
        let (parent_post_ref, og_post_gate_id, gate_id, use_pay_wall, pay_wall_id, edit_key) =
            self.prepare_reply_edit(amendment, cid);
        avm_sdk::logged_assert!(
            gate_check(gateTxn, self.dao(), tx::sender(), og_post_gate_id),
            "errFgte"
        );
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reply(
            edit_key,
            mbrPayment,
            0,
            cid,
            parent_post_ref,
            gate_id,
            use_pay_wall,
            pay_wall_id,
            POST_TYPE_EDIT_REPLY,
            amendment.as_bytes(),
            creatorFlags,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn editReply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        cid: CID,
        amendment: Bytes32,
        creatorFlags: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        self.edit_reply_impl(
            mbrPayment,
            tip,
            cid,
            amendment,
            creatorFlags,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "editReply")]
    pub fn legacy_edit_reply(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        cid: CID,
        amendment: Bytes32,
        creatorFlags: u64,
    ) {
        self.edit_reply_impl(
            mbrPayment,
            tip,
            cid,
            amendment,
            creatorFlags,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn vote(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        r#ref: Bytes,
        r#type: u64,
        isUp: bool,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        self.vote_impl(
            mbrPayment,
            tip,
            r#ref,
            r#type,
            isUp,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "vote")]
    pub fn legacy_vote(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        r#ref: Bytes,
        r#type: u64,
        isUp: bool,
    ) {
        self.vote_impl(
            mbrPayment,
            tip,
            r#ref,
            r#type,
            isUp,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn editVote(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        r#ref: Bytes32,
        flip: bool,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.edit_vote_impl(mbrPayment, tip, r#ref, flip, p.referrer, false);
    }

    #[avm_sdk::method(name = "editVote")]
    pub fn legacy_edit_vote(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        r#ref: Bytes32,
        flip: bool,
    ) {
        self.edit_vote_impl(
            mbrPayment,
            tip,
            r#ref,
            flip,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn gatedReact(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        r#ref: Bytes,
        r#type: u64,
        NFT: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        let (ref_bytes, added_mbr, post_gate_id) = self.resolve_parent_context(r#type, r#ref);
        avm_sdk::logged_assert!(
            gate_check_ctx(gateTxn, self.dao(), p.gate_ctx(), post_gate_id),
            "errFgte"
        );
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reaction(
            mbrPayment,
            added_mbr,
            ref_bytes,
            NFT,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "gatedReact")]
    pub fn legacy_gated_react(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        gateTxn: ApplicationCallTransaction,
        r#ref: Bytes,
        r#type: u64,
        NFT: u64,
    ) {
        let (ref_bytes, added_mbr, post_gate_id) = self.resolve_parent_context(r#type, r#ref);
        avm_sdk::logged_assert!(
            gate_check(gateTxn, self.dao(), tx::sender(), post_gate_id),
            "errFgte"
        );
        self.validate_tip(tip, TIP_ACTION_REACT);
        self.create_reaction(
            mbrPayment,
            added_mbr,
            ref_bytes,
            NFT,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn react(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        r#ref: Bytes,
        r#type: u64,
        NFT: u64,
        wallet: u64,
    ) {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        self.react_impl(
            mbrPayment,
            tip,
            r#ref,
            r#type,
            NFT,
            p.referrer,
            false,
        );
    }

    #[avm_sdk::method(name = "react")]
    pub fn legacy_react(
        &self,
        mbrPayment: PaymentTransaction,
        tip: AssetTransferTransaction,
        r#ref: Bytes,
        r#type: u64,
        NFT: u64,
    ) {
        self.react_impl(
            mbrPayment,
            tip,
            r#ref,
            r#type,
            NFT,
            global::zero_address(),
            true,
        );
    }

    #[avm_sdk::method]
    pub fn deleteReaction(&self, r#ref: Bytes32, NFT: u64) {
        let record_key = self.reaction_key(tx::sender(), r#ref, NFT);
        let mut refund = REACTION_RECORD_MBR;
        if self.reactionRecords.exists(record_key) {
            let _ = self.reactionRecords.delete(record_key);
        } else {
            let legacy_key = self.legacy_reaction_key(tx::sender(), r#ref, NFT);
            avm_sdk::logged_assert!(self.reactionlist.exists(legacy_key), "errArct");
            self.assert_legacy_ref(r#ref);
            let _ = self.reactionlist.delete(legacy_key);
            refund = REACTIONLIST_MBR;
        }

        let reaction_key = ReactionsKey {
            r#ref: r#ref,
            NFT,
        };
        let cur = self.reactions.get(reaction_key);
        self.reactions.set(reaction_key, cur - 1);

        let (receiver, amount) = release_deposit(
            self.reactionRecords.box_key(record_key),
            tx::sender(),
            refund,
        );
        AbiPayment::new(receiver, amount).submit();
    }

    #[avm_sdk::method]
    pub fn setPostModeration(
        &self,
        r#ref: Bytes32,
        againstContentPolicy: bool,
        moderatorFlags: u64,
    ) {
        let moderation = get_social_app_list(self.dao()).3;
        avm_sdk::logged_assert!(
            tx::sender() == AppId(moderation).address(),
            "errNmdx"
        );
        avm_sdk::logged_assert!(self.posts.exists(r#ref), "errNpst");
        let mut p = self.posts.get(r#ref);
        p.againstContentPolicy = againstContentPolicy;
        p.moderatorFlags = moderatorFlags;
        self.posts.set(r#ref, p);
    }

    #[avm_sdk::method]
    pub fn initMeta(
        &self,
        mbrPayment: PaymentTransaction,
        user: Address,
        automated: bool,
        subscriptionIndex: u64,
        NFD: u64,
        akitaNFT: u64,
        wallet: u64,
    ) -> u64 {
        let p = principal_of(self.dao(), wallet);
        self.assert_principal_not_banned(p.principal);
        avm_sdk::logged_assert!(user == tx::sender(), "errNsme");
        self.init_meta_impl(
            mbrPayment,
            automated,
            subscriptionIndex,
            NFD,
            akitaNFT,
            p.wallet,
        )
    }

    #[avm_sdk::method(name = "initMeta")]
    pub fn legacy_init_meta(
        &self,
        mbrPayment: PaymentTransaction,
        user: Address,
        automated: bool,
        subscriptionIndex: u64,
        NFD: u64,
        akitaNFT: u64,
    ) -> u64 {
        avm_sdk::logged_assert!(user == tx::sender(), "errNsme");
        let wallet = legacy_wallet_of(self.dao(), tx::sender());
        self.init_meta_impl(
            mbrPayment,
            automated,
            subscriptionIndex,
            NFD,
            akitaNFT,
            wallet,
        )
    }

    #[avm_sdk::method]
    pub fn setMetaWallet(&self, wallet: u64) {
        let p = principal_of(self.dao(), wallet);
        avm_sdk::logged_assert!(self.meta.exists(tx::sender()), "errNmta");
        let mut m = self.meta.get(tx::sender());
        m.wallet = p.wallet;
        self.meta.set(tx::sender(), m);
    }

    #[avm_sdk::method]
    pub fn createPayWall(&self, mbrPayment: PaymentTransaction, payWall: ViewPayWallValue) -> u64 {
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == pay_wall_mbr_value(payWall),
            "errIpay"
        );
        let id = self.payWallId.value();
        self.payWallId.set(id + 1);
        self.paywall.set(id, payWall);
        id
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn updateMeta(
        &self,
        mbrPayment: PaymentTransaction,
        followGateID: u64,
        addressGateID: u64,
        subscriptionIndex: u64,
        NFD: u64,
        akitaNFT: u64,
        defaultPayWallID: u64,
    ) {
        let wall_mbr = if addressGateID != 0 {
            let sender_key = FixedBytes::<32>::from_bytes_unchecked(tx::sender().as_bytes());
            self.create_empty_post_if_necessary(sender_key, tx::sender())
        } else {
            0
        };
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == wall_mbr,
            "errIpay"
        );
        self.update_meta_impl(
            followGateID,
            addressGateID,
            subscriptionIndex,
            NFD,
            akitaNFT,
            defaultPayWallID,
        );
    }

    #[avm_sdk::method(name = "updateMeta")]
    pub fn legacy_update_meta(
        &self,
        followGateID: u64,
        addressGateID: u64,
        subscriptionIndex: u64,
        NFD: u64,
        akitaNFT: u64,
        defaultPayWallID: u64,
    ) {
        self.update_meta_impl(
            followGateID,
            addressGateID,
            subscriptionIndex,
            NFD,
            akitaNFT,
            defaultPayWallID,
        );
    }

    #[avm_sdk::method]
    pub fn updateFollowerMeta(
        &self,
        address: Address,
        newFollowerIndex: u64,
        newFollowerCount: u64,
    ) {
        let graph = get_social_app_list(self.dao()).1;
        avm_sdk::logged_assert!(tx::sender() == AppId(graph).address(), "errNgrf");
        let mut m = self.meta.get(address);
        m.followerIndex = newFollowerIndex;
        m.followerCount = newFollowerCount;
        self.meta.set(address, m);
    }

    #[avm_sdk::method]
    pub fn registerRefType(
        &self,
        mbrPayment: PaymentTransaction,
        name: String,
        schema: Bytes,
    ) -> u64 {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        avm_sdk::logged_assert!(
            mbrPayment.receiver() == global::current_application_address()
                && mbrPayment.amount() == mbr_data(0, name.len(), schema.len()).refTypes,
            "errIpay"
        );
        let id = self.refTypeCounter.value() + 1;
        self.refTypeCounter.set(id);
        self.refTypes.set(id, RefTypeValue { name, schema });
        id
    }

    #[avm_sdk::method(readonly)]
    pub fn getSocialImpactInputs(&self, user: Address) -> SocialImpactInputs {
        self.read_social_impact_inputs(user)
    }

    #[avm_sdk::method(readonly)]
    pub fn getMetaExists(&self, user: Address) -> bool {
        self.meta.exists(user)
    }

    #[avm_sdk::method(readonly)]
    pub fn getMeta(&self, user: Address) -> MetaValue {
        self.meta.get(user)
    }

    #[avm_sdk::method(readonly)]
    pub fn getPostExists(&self, r#ref: Bytes32) -> bool {
        self.posts.exists(r#ref)
    }

    #[avm_sdk::method(readonly)]
    pub fn getVotesExist(&self, r#ref: Bytes32) -> bool {
        self.votes.exists(r#ref)
    }

    #[avm_sdk::method(readonly)]
    pub fn getPost(&self, r#ref: Bytes32) -> PostValue {
        avm_sdk::logged_assert!(self.posts.exists(r#ref), "errNpst");
        self.posts.get(r#ref)
    }

    #[avm_sdk::method(readonly)]
    pub fn getVote(&self, account: Address, r#ref: Bytes32) -> VoteListValue {
        let key = self.vote_key(account, r#ref);
        if self.voteRecords.exists(key) {
            return self.voteRecords.get(key);
        }
        let legacy_key = self.legacy_vote_key(account, r#ref);
        avm_sdk::logged_assert!(self.votelist.exists(legacy_key), "errNvot");
        self.votelist.get(legacy_key)
    }

    #[avm_sdk::method(readonly)]
    pub fn getVotes(
        &self,
        keys: DynamicArray<(Address, Bytes32)>,
    ) -> DynamicArray<(u64, bool)> {
        let mut out = DynamicArray::<(u64, bool)>::new();
        let len = keys.len();
        let mut i = 0u64;
        while i < len {
            let (user, ref_) = keys.get(i);
            let key = self.vote_key(user, ref_);
            let legacy_key = self.legacy_vote_key(user, ref_);
            if self.voteRecords.exists(key) {
                let v = self.voteRecords.get(key);
                out.push((v.impact, v.isUp));
            } else if self.votelist.exists(legacy_key) {
                let v = self.votelist.get(legacy_key);
                out.push((v.impact, v.isUp));
            } else {
                out.push((0, false));
            }
            i += 1;
        }
        out
    }

    #[avm_sdk::method(readonly)]
    pub fn getReactionExists(&self, r#ref: Bytes32, NFT: u64) -> bool {
        self.reactions.exists(ReactionsKey {
            r#ref: r#ref,
            NFT,
        })
    }

    #[avm_sdk::method]
    pub fn mbr(&self, r#ref: Bytes, refTypeName: String, refTypeSchema: Bytes) -> AkitaSocialMBRData {
        mbr_data(r#ref.len(), refTypeName.len(), refTypeSchema.len())
    }

    #[avm_sdk::method]
    pub fn payWallMbr(&self, paywall: ViewPayWallValue) -> u64 {
        pay_wall_mbr_value(paywall)
    }

    #[avm_sdk::method]
    pub fn checkTipMbrRequirements(
        &self,
        akitaDAO: u64,
        creator: Address,
        wallet: u64,
    ) -> tipMBRInfo {
        check_tip_mbr_requirements(akitaDAO, creator, wallet)
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(self.dao()).2;
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == self.get_akita_dao_wallet().address(),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
