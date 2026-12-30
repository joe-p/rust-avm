//! Port of Akita's `AkitaSocialGraph` (`social/graph.algo.ts`, `social/base.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, AbiCall, AbiPayment};
use avm_sdk::gtxn::{AppCallTxn, PaymentTxn};
use avm_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, FixedBytes, GlobalState, String, global,
    intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaSocialGraph",
    state_totals(global_bytes = 1, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaSocialGraph {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key_prefix = "f")]
    follows: BoxMap<FollowsKey, u64>,
    #[state(key_prefix = "b")]
    blocks: BoxMap<BlockListKey, Bytes>,
}

#[avm_sdk::contract(name = "AkitaSocialGraph")]
impl AkitaSocialGraph {
    fn mbr_data(&self, r#ref: Bytes, refTypeName: String, refTypeSchema: Bytes) -> AkitaSocialMBRData {
        AkitaSocialMBRData {
            follows: FOLLOWS_MBR,
            blocks: BLOCKS_MBR,
            posts: MIN_POSTS_MBR + (BOX_COST_PER_BYTE * r#ref.len()),
            votes: VOTES_MBR,
            votelist: VOTELIST_MBR,
            reactions: REACTIONS_MBR,
            reactionlist: REACTION_RECORD_MBR,
            meta: META_MBR,
            moderators: MODERATORS_MBR,
            banned: BANNED_MBR,
            actions: ACTIONS_MBR,
            refTypes: REF_TYPES_BASE_MBR
                + (BOX_COST_PER_BYTE * (refTypeName.as_bytes().len() + refTypeSchema.len())),
        }
    }

    fn is_banned(&self, account: Address) -> bool {
        let moderation = get_akita_social_app_list(self.akitaDAO.value()).moderation;
        AbiCall::new(AppId(moderation), SEL_MODERATION_IS_BANNED)
            .args((account,))
            .submit_ret::<bool>()
    }

    fn blk(&self, userAddress: Address, blockedAddress: Address) -> BlockListKey {
        BlockListKey {
            user: FixedBytes::<16>::from_bytes_unchecked(userAddress.as_bytes().extract(0, 16)),
            blocked: FixedBytes::<16>::from_bytes_unchecked(
                blockedAddress.as_bytes().extract(0, 16),
            ),
        }
    }

    fn flw(&self, user: Address, follower: Address) -> FollowsKey {
        FollowsKey {
            user: FixedBytes::<16>::from_bytes_unchecked(user.as_bytes().extract(0, 16)),
            follower: FixedBytes::<16>::from_bytes_unchecked(follower.as_bytes().extract(0, 16)),
        }
    }

    fn get_meta(&self, address: Address) -> MetaValue {
        let social = get_akita_social_app_list(self.akitaDAO.value()).social;
        AbiCall::new(AppId(social), SEL_SOCIAL_GET_META)
            .args((address,))
            .submit_ret::<MetaValue>()
    }

    fn update_follower_meta(
        &self,
        account: Address,
        newFollowerIndex: u64,
        newFollowerCount: u64,
    ) {
        let social = get_akita_social_app_list(self.akitaDAO.value()).social;
        AbiCall::new(AppId(social), SEL_SOCIAL_UPDATE_FOLLOWER_META)
            .args((account, newFollowerIndex, newFollowerCount))
            .submit();
    }

    fn create_follow(&self, sender: Address, address: Address) {
        avm_sdk::logged_assert!(!self.is_banned(sender), "errBand");
        avm_sdk::logged_assert!(!self.isBlocked(address, sender), "errBlkd");
        avm_sdk::logged_assert!(sender != address, "errSflw");

        let sender_meta = self.get_meta(sender);
        avm_sdk::logged_assert!(!sender_meta.automated, "errAuto");

        let followsKey = self.flw(address, sender);
        avm_sdk::logged_assert!(!self.follows.exists(followsKey), "errAflw");

        let address_meta = self.get_meta(address);
        let followerCount = address_meta.followerCount;
        let followerIndex = address_meta.followerIndex;

        self.follows.set(followsKey, followerIndex + 1);
        self.update_follower_meta(address, followerIndex + 1, followerCount + 1);
    }

    fn follow_impl(&self, mbrPayment: PaymentTxn, address: Address) {
        let follows = self
            .mbr_data(Bytes::empty(), String::empty(), Bytes::empty())
            .follows;
        assert_exact_payment(
            mbrPayment,
            global::current_application_address(),
            follows + sponsor_cost(mbrPayment.sender(), tx::sender()),
        );

        self.create_follow(tx::sender(), address);
        record_payer(
            self.follows.box_key(self.flw(address, tx::sender())),
            mbrPayment.sender(),
            tx::sender(),
        );
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, akitaDao: u64, version: String) {
        self.akitaDAO.set(akitaDao);
        self.version.set(version);
    }

    #[avm_sdk::method]
    pub fn block(&self, mbrPayment: PaymentTxn, address: Address) {
        avm_sdk::logged_assert!(!self.is_banned(tx::sender()), "errBand");
        avm_sdk::logged_assert!(tx::sender() != address, "errSblk");

        assert_exact_payment(
            mbrPayment,
            global::current_application_address(),
            self.mbr_data(Bytes::empty(), String::empty(), Bytes::empty())
                .blocks
                + sponsor_cost(mbrPayment.sender(), tx::sender()),
        );

        let blocksKey = self.blk(tx::sender(), address);
        avm_sdk::logged_assert!(!self.blocks.exists(blocksKey), "errEblk");
        let _ = intrinsics::box_create(self.blocks.box_key(blocksKey), 0);
        record_payer(
            self.blocks.box_key(blocksKey),
            mbrPayment.sender(),
            tx::sender(),
        );
    }

    #[avm_sdk::method]
    pub fn unblock(&self, address: Address) {
        let blocksKey = self.blk(tx::sender(), address);
        avm_sdk::logged_assert!(self.blocks.exists(blocksKey), "errUnbk");
        self.blocks.delete(blocksKey);

        let (receiver, amount) = release_deposit(
            self.blocks.box_key(blocksKey),
            tx::sender(),
            self.mbr_data(Bytes::empty(), String::empty(), Bytes::empty())
                .blocks,
        );
        AbiPayment::new(receiver, amount).submit();
    }

    #[avm_sdk::method]
    pub fn gatedFollow(
        &self,
        mbrPayment: PaymentTxn,
        gateTxn: AppCallTxn,
        address: Address,
        wallet: u64,
    ) {
        let p = principal_of(self.akitaDAO.value(), wallet);
        let followGateID = self.get_meta(address).followGateID;
        avm_sdk::logged_assert!(
            gate_check_ctx(
                gateTxn,
                self.akitaDAO.value(),
                (p.principal, p.wallet, p.spender),
                followGateID
            ),
            "errFgte"
        );
        self.follow_impl(mbrPayment, address);
    }

    #[avm_sdk::method(name = "gatedFollow")]
    pub fn legacy_gated_follow(
        &self,
        mbrPayment: PaymentTxn,
        gateTxn: AppCallTxn,
        address: Address,
    ) {
        let followGateID = self.get_meta(address).followGateID;
        avm_sdk::logged_assert!(
            gate_check(gateTxn, self.akitaDAO.value(), tx::sender(), followGateID),
            "errFgte"
        );
        self.follow_impl(mbrPayment, address);
    }

    #[avm_sdk::method]
    pub fn follow(&self, mbrPayment: PaymentTxn, address: Address) {
        let followGateID = self.get_meta(address).followGateID;
        avm_sdk::logged_assert!(followGateID == 0, "errHgte");
        self.follow_impl(mbrPayment, address);
    }

    #[avm_sdk::method]
    pub fn unfollow(&self, address: Address) {
        let followsKey = self.flw(address, tx::sender());
        avm_sdk::logged_assert!(self.follows.exists(followsKey), "errNflw");

        let meta = self.get_meta(address);
        let followerCount = meta.followerCount;
        let followerIndex = meta.followerIndex;

        self.update_follower_meta(address, followerIndex, followerCount - 1);
        self.follows.delete(followsKey);

        let (receiver, amount) = release_deposit(
            self.follows.box_key(followsKey),
            tx::sender(),
            self.mbr_data(Bytes::empty(), String::empty(), Bytes::empty())
                .follows,
        );
        AbiPayment::new(receiver, amount).submit();
    }

    #[avm_sdk::method(readonly)]
    pub fn isBlocked(&self, user: Address, blocked: Address) -> bool {
        let blocksKey = self.blk(user, blocked);
        self.blocks.exists(blocksKey)
    }

    #[avm_sdk::method(readonly)]
    pub fn isFollowing(&self, follower: Address, user: Address) -> bool {
        let followsKey = self.flw(user, follower);
        self.follows.exists(followsKey)
    }

    #[avm_sdk::method(readonly)]
    pub fn getFollowIndex(&self, follower: Address, user: Address) -> u64 {
        let followsKey = self.flw(user, follower);
        self.follows.get(followsKey)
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

    #[avm_sdk::method]
    pub fn mbr(
        &self,
        r#ref: Bytes,
        refTypeName: String,
        refTypeSchema: Bytes,
    ) -> AkitaSocialMBRData {
        self.mbr_data(r#ref, refTypeName, refTypeSchema)
    }

    #[avm_sdk::method]
    pub fn payWallMbr(&self, paywall: ViewPayWallValue) -> u64 {
        MIN_PAY_WALL_MBR
            + (BOX_COST_PER_BYTE
                * (PAY_WALL_PAY_OPTION_SIZE
                    * (paywall.agentPayInfo.len() + paywall.userPayInfo.len())))
    }

    #[avm_sdk::method]
    pub fn checkTipMbrRequirements(
        &self,
        akitaDAO: u64,
        creator: Address,
        wallet: u64,
    ) -> tipMBRInfo {
        let akta = get_akita_assets(akitaDAO).akta;
        if wallet != 0 && !creator.is_opted_in_asset(AssetId(akta)) {
            if can_call_arc58_opt_in(akitaDAO, wallet) {
                return tipMBRInfo {
                    r#type: arc4::UInt8::from_u64(20),
                    arc58: global::asset_opt_in_min_balance(),
                };
            }
        }
        tipMBRInfo {
            r#type: arc4::UInt8::from_u64(10),
            arc58: 0,
        }
    }
}
