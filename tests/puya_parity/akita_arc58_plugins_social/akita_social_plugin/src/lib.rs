//! Port of Akita `AkitaSocialPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/social/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::Arc4Codec;
use avm_sdk::crypto;
use avm_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, GlobalState, String, intrinsics,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

type GateArgs = DynamicArray<Bytes>;

struct CreatorDetails {
    postExists: bool,
    creator: Address,
    gateID: u64,
}

#[avm_sdk::contract(
    name = "AkitaSocialPlugin",
    state_totals(global_bytes = 1, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaSocialPlugin {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "AkitaSocialPlugin")]
impl AkitaSocialPlugin {
    fn social_app(&self) -> AppId {
        AppId(social_app_list_u64(self.akitaDAO.get().0, 0))
    }

    fn graph_app(&self) -> AppId {
        AppId(social_app_list_u64(self.akitaDAO.get().0, 1))
    }

    fn impact_app(&self) -> AppId {
        AppId(social_app_list_u64(self.akitaDAO.get().0, 2))
    }

    fn moderation_app(&self) -> AppId {
        AppId(social_app_list_u64(self.akitaDAO.get().0, 3))
    }

    fn akta(&self) -> AssetId {
        AssetId(akita_assets_u64(self.akitaDAO.get().0, 0))
    }

    fn post_fee(&self) -> u64 {
        social_fees_u64(self.akitaDAO.get().0, 0)
    }

    fn react_fee(&self) -> u64 {
        social_fees_u64(self.akitaDAO.get().0, 1)
    }

    fn ref_key(&self, ty: u64, r#ref: Bytes) -> FixedBytes<32> {
        match ty {
            REF_TYPE_POST => {
                avm_sdk::logged_assert!(r#ref.len() == 32, "errIrfl");
                FixedBytes::<32>::from_bytes_unchecked(r#ref)
            }
            REF_TYPE_ASSET => {
                avm_sdk::logged_assert!(r#ref.len() == 8, "errIrfl");
                let asset = AssetId(intrinsics::btoi(r#ref));
                avm_sdk::logged_assert!(asset.total() > 0, "errIast");
                FixedBytes::<32>::from_bytes_unchecked(r#ref.concat(Bytes::bzero(24)))
            }
            REF_TYPE_ADDRESS => {
                avm_sdk::logged_assert!(r#ref.len() == 32, "errIrfl");
                FixedBytes::<32>::from_bytes_unchecked(r#ref)
            }
            REF_TYPE_APP => {
                avm_sdk::logged_assert!(r#ref.len() == 8, "errIrfl");
                let app = AppId(intrinsics::btoi(r#ref));
                avm_sdk::logged_assert!(app.approval_program().len() > 0, "errIapp");
                FixedBytes::<32>::from_bytes_unchecked(r#ref.concat(Bytes::bzero(24)))
            }
            _ => FixedBytes::<32>::from_bytes_unchecked(crypto::sha256(
                intrinsics::itob(ty).concat(r#ref),
            )),
        }
    }

    fn get_creator_details(&self, ty: u64, sender: Address, r#ref: FixedBytes<32>) -> CreatorDetails {
        let social = self.social_app();
        let mut creator = Address::zero();
        let mut gate_id = 0u64;
        let post_must_exist = ty == REF_TYPE_POST;
        let mut post_exists = post_must_exist;
        if !post_must_exist {
            emit_app_call(
                true,
                social,
                SEL_SOCIAL_GET_POST_EXISTS,
                true,
                sender,
                false,
                Address::zero(),
                0,
            );
            push_arg(r#ref);
            submit_inner();
            post_exists = abi_return::<bool>();
        }
        if post_exists {
            emit_app_call(
                true,
                social,
                SEL_SOCIAL_GET_POST,
                true,
                sender,
                false,
                Address::zero(),
                0,
            );
            push_arg(r#ref);
            submit_inner();
            let post: (Address, u64, u64, bool, u64, bool, u8, u64, u64, Bytes) = abi_return();
            creator = post.0;
            gate_id = post.2;
        } else if ty == REF_TYPE_ADDRESS {
            creator = Address::from_bytes_unchecked(r#ref.as_bytes());
        } else if ty == REF_TYPE_ASSET {
            let asset = AssetId(intrinsics::btoi(r#ref.as_bytes().extract(0, 8)));
            creator = asset.creator();
        } else if ty == REF_TYPE_APP {
            let app = AppId(intrinsics::btoi(r#ref.as_bytes().extract(0, 8)));
            creator = app.creator();
        }

        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_META_EXISTS,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(creator);
        submit_inner();
        let meta_exists = abi_return::<bool>();
        if !meta_exists {
            return CreatorDetails {
                postExists: post_exists,
                creator,
                gateID: gate_id,
            };
        }
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_META,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(creator);
        submit_inner();
        let meta: (bool, u64, u64, u64, u64, u64, u64, bool, u64, u64, u64) = abi_return();
        let address_gate_id = meta.9;
        if post_exists && r#ref.as_bytes() == creator.as_bytes() && address_gate_id != 0 {
            gate_id = address_gate_id;
        }
        CreatorDetails {
            postExists: post_exists,
            creator,
            gateID: gate_id,
        }
    }

    fn gate_ctx_arg_for(&self, wallet: AppId) -> Bytes {
        gate_ctx_arg(self.akitaDAO.get().0, wallet)
    }

    fn mbr_base(&self, ref_len: u64) -> AkitaSocialMBRData {
        mbr_data(ref_len, 0, 0)
    }

    fn referral_quote_for(&self, wallet: AppId) -> u64 {
        referral_quote(self.akitaDAO.get().0, wallet)
    }

    fn tip_referral_quote_for(&self, wallet: AppId, creator: Address) -> u64 {
        tip_referral_quote(self.akitaDAO.get().0, wallet, creator)
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn post(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: FixedBytes<36>,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(cid.as_bytes().len());
        let mbr_amount = m.posts + m.votes + m.votelist + self.referral_quote_for(wallet);
        let akta = self.akta();
        let post_fee = self.post_fee();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, post_fee, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_POST, true, sender, true, rekey, 0);
        push_arg(timestamp);
        push_arg(nonce);
        push_arg(cid);
        push_arg(gateID);
        push_arg(usePayWall);
        push_arg(payWallID);
        push_arg(creatorFlags);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn editPost(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        cid: FixedBytes<36>,
        amendment: FixedBytes<32>,
        creatorFlags: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(cid.as_bytes().len());
        let mbr_amount = m.posts
            + m.votes
            + m.votelist
            + AMENDMENT_MBR
            + EDIT_BACK_REF_MBR
            + self.referral_quote_for(wallet);
        let akta = self.akta();
        let post_fee = self.post_fee();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, post_fee, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_EDIT_POST, true, sender, true, rekey, 0);
        push_arg(cid);
        push_arg(amendment);
        push_arg(creatorFlags);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn gatedReply(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: FixedBytes<36>,
        r#ref: Bytes,
        r#type: u64,
        gateID: u64,
        args: GateArgs,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(cid.as_bytes().len());
        let ref_bytes = self.ref_key(r#type, r#ref);
        let details = self.get_creator_details(r#type, sender, ref_bytes);
        let mut mbr_amount = m.posts
            + m.votes
            + m.votelist
            + REPLY_PARENT_REF_MBR
            + self.tip_referral_quote_for(wallet, details.creator);
        if !details.postExists {
            mbr_amount += self.mbr_base(0).posts;
        }
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);
        let ctx_arg = self.gate_ctx_arg_for(wallet);
        let gate_app = akita_app_list_u64(self.akitaDAO.get().0, 5);
        let args_encoded = args.arc4_encode();

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_gate_must_check_for(false, sender, gate_app, ctx_arg, details.gateID, args_encoded);
        emit_app_call(false, social, SEL_SOCIAL_GATED_REPLY, true, sender, true, rekey, 0);
        push_arg(timestamp);
        push_arg(nonce);
        push_arg(cid);
        push_arg(r#ref);
        push_arg(r#type);
        push_arg(gateID);
        push_arg(usePayWall);
        push_arg(payWallID);
        push_arg(creatorFlags);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn reply(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        timestamp: u64,
        nonce: FixedBytes<24>,
        cid: FixedBytes<36>,
        r#ref: Bytes,
        r#type: u64,
        gateID: u64,
        usePayWall: bool,
        payWallID: u64,
        creatorFlags: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(cid.as_bytes().len());
        let ref_bytes = self.ref_key(r#type, r#ref);
        let details = self.get_creator_details(r#type, sender, ref_bytes);
        let mut mbr_amount = m.posts
            + m.votes
            + m.votelist
            + REPLY_PARENT_REF_MBR
            + self.tip_referral_quote_for(wallet, details.creator);
        if !details.postExists {
            mbr_amount += self.mbr_base(0).posts;
        }
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_REPLY, true, sender, true, rekey, 0);
        push_arg(timestamp);
        push_arg(nonce);
        push_arg(cid);
        push_arg(r#ref);
        push_arg(r#type);
        push_arg(gateID);
        push_arg(usePayWall);
        push_arg(payWallID);
        push_arg(creatorFlags);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn gatedEditReply(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        cid: FixedBytes<36>,
        amendment: FixedBytes<32>,
        args: GateArgs,
        creatorFlags: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(cid.as_bytes().len());
        let mut mbr_amount = m.posts
            + m.votes
            + m.votelist
            + AMENDMENT_MBR
            + EDIT_BACK_REF_MBR
            + REPLY_PARENT_REF_MBR;
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_POST,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(amendment);
        submit_inner();
        let post: (Address, u64, u64, bool, u64, bool, u8, u64, u64, Bytes) = abi_return();
        let original_post_ref =
            FixedBytes::<32>::from_bytes_unchecked(post.9.extract(36, 32));
        let details = self.get_creator_details(REF_TYPE_POST, sender, original_post_ref);
        mbr_amount += self.tip_referral_quote_for(wallet, details.creator);
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);
        let ctx_arg = self.gate_ctx_arg_for(wallet);
        let gate_app = akita_app_list_u64(self.akitaDAO.get().0, 5);
        let args_encoded = args.arc4_encode();

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_gate_must_check_for(false, sender, gate_app, ctx_arg, details.gateID, args_encoded);
        emit_app_call(false, social, SEL_SOCIAL_GATED_EDIT_REPLY, true, sender, true, rekey, 0);
        push_arg(cid);
        push_arg(amendment);
        push_arg(creatorFlags);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn editReply(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        cid: FixedBytes<36>,
        amendment: FixedBytes<32>,
        creatorFlags: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(cid.as_bytes().len());
        let mut mbr_amount = m.posts
            + m.votes
            + m.votelist
            + AMENDMENT_MBR
            + EDIT_BACK_REF_MBR
            + REPLY_PARENT_REF_MBR;
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_POST,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(amendment);
        submit_inner();
        let post: (Address, u64, u64, bool, u64, bool, u8, u64, u64, Bytes) = abi_return();
        let original_post_ref =
            FixedBytes::<32>::from_bytes_unchecked(post.9.extract(36, 32));
        let details = self.get_creator_details(REF_TYPE_POST, sender, original_post_ref);
        mbr_amount += self.tip_referral_quote_for(wallet, details.creator);
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_EDIT_REPLY, true, sender, true, rekey, 0);
        push_arg(cid);
        push_arg(amendment);
        push_arg(creatorFlags);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn vote(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        r#ref: Bytes,
        r#type: u64,
        isUp: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let m = self.mbr_base(0);
        let mut mbr_amount = m.votelist;
        let ref_bytes = self.ref_key(r#type, r#ref);
        let details = self.get_creator_details(r#type, sender, ref_bytes);
        if !details.postExists {
            mbr_amount += m.posts;
        }
        if r#type != REF_TYPE_POST {
            emit_app_call(
                true,
                social,
                SEL_SOCIAL_GET_VOTES_EXIST,
                true,
                sender,
                false,
                Address::zero(),
                0,
            );
            push_arg(ref_bytes);
            submit_inner();
            let votes_exist = abi_return::<bool>();
            if !votes_exist {
                mbr_amount += m.votes;
            }
        }
        if isUp {
            mbr_amount += self.tip_referral_quote_for(wallet, details.creator);
        }
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_VOTE, true, sender, true, rekey, 0);
        push_arg(r#ref);
        push_arg(r#type);
        push_arg(isUp);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn editVote(&self, wallet: AppId, rekeyBack: bool, r#ref: FixedBytes<32>, flip: bool) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_VOTE,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(sender);
        push_arg(r#ref);
        submit_inner();
        let vote_result: (u64, bool) = abi_return();
        let was_up = vote_result.1;
        let mut mbr_amount = 0u64;
        let mut tip_amount = 0u64;
        if flip {
            tip_amount = self.react_fee();
            if !was_up {
                let details = self.get_creator_details(REF_TYPE_POST, sender, r#ref);
                mbr_amount = self.tip_referral_quote_for(wallet, details.creator);
            }
        }
        let akta = self.akta();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, tip_amount, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_EDIT_VOTE, true, sender, true, rekey, 0);
        push_arg(r#ref);
        push_arg(flip);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn gatedReact(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        r#ref: Bytes,
        r#type: u64,
        NFT: u64,
        args: GateArgs,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let ref_bytes = self.ref_key(r#type, r#ref);
        let social = self.social_app();
        let social_addr = social.address();
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_REACTION_EXISTS,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(ref_bytes);
        push_arg(NFT);
        submit_inner();
        let reaction_exists = abi_return::<bool>();
        let m = self.mbr_base(0);
        let mut mbr_amount = if reaction_exists {
            m.reactionlist
        } else {
            m.reactions + m.reactionlist
        };
        let details = self.get_creator_details(r#type, sender, ref_bytes);
        if !details.postExists {
            mbr_amount += m.posts;
        }
        mbr_amount += self.tip_referral_quote_for(wallet, details.creator);
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);
        let ctx_arg = self.gate_ctx_arg_for(wallet);
        let gate_app = akita_app_list_u64(self.akitaDAO.get().0, 5);
        let args_encoded = args.arc4_encode();

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_gate_must_check_for(false, sender, gate_app, ctx_arg, details.gateID, args_encoded);
        emit_app_call(false, social, SEL_SOCIAL_GATED_REACT, true, sender, true, rekey, 0);
        push_arg(r#ref);
        push_arg(r#type);
        push_arg(NFT);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn react(&self, wallet: AppId, rekeyBack: bool, r#ref: Bytes, r#type: u64, NFT: u64) {
        let sender = get_controlled_spending_account(wallet);
        let ref_bytes = self.ref_key(r#type, r#ref);
        let social = self.social_app();
        let social_addr = social.address();
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_REACTION_EXISTS,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(ref_bytes);
        push_arg(NFT);
        submit_inner();
        let reaction_exists = abi_return::<bool>();
        let m = self.mbr_base(0);
        let mut mbr_amount = if reaction_exists {
            m.reactionlist
        } else {
            m.reactions + m.reactionlist
        };
        let details = self.get_creator_details(r#type, sender, ref_bytes);
        if !details.postExists {
            mbr_amount += m.posts;
        }
        mbr_amount += self.tip_referral_quote_for(wallet, details.creator);
        let akta = self.akta();
        let react_fee = self.react_fee();
        let rekey = rekey_address(rekeyBack, wallet);

        emit_payment(true, true, sender, social_addr, mbr_amount, false, Address::zero());
        emit_asset_transfer(false, true, sender, akta, social_addr, react_fee, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_REACT, true, sender, true, rekey, 0);
        push_arg(r#ref);
        push_arg(r#type);
        push_arg(NFT);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn deleteReaction(&self, wallet: AppId, rekeyBack: bool, r#ref: FixedBytes<32>, NFT: u64) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_app_call(true, social, SEL_SOCIAL_DELETE_REACTION, true, sender, true, rekey, 0);
        push_arg(r#ref);
        push_arg(NFT);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn gatedFollow(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        address: Address,
        args: GateArgs,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let graph = self.graph_app();
        let graph_addr = graph.address();
        emit_app_call(
            true,
            social,
            SEL_SOCIAL_GET_META,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(address);
        submit_inner();
        let meta: (bool, u64, u64, u64, u64, u64, u64, bool, u64, u64, u64) = abi_return();
        let follow_gate_id = meta.8;
        let mbr_payment = self.mbr_base(0).follows;
        let rekey = rekey_address(rekeyBack, wallet);
        let ctx_arg = self.gate_ctx_arg_for(wallet);
        let gate_app = akita_app_list_u64(self.akitaDAO.get().0, 5);
        let args_encoded = args.arc4_encode();

        emit_payment(true, true, sender, graph_addr, mbr_payment, false, Address::zero());
        emit_gate_must_check_for(false, sender, gate_app, ctx_arg, follow_gate_id, args_encoded);
        emit_app_call(false, graph, SEL_GRAPH_GATED_FOLLOW, true, sender, true, rekey, 0);
        push_arg(address);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn follow(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let graph = self.graph_app();
        let graph_addr = graph.address();
        let mbr_payment = self.mbr_base(0).follows;
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(true, true, sender, graph_addr, mbr_payment, false, Address::zero());
        emit_app_call(false, graph, SEL_GRAPH_FOLLOW, true, sender, true, rekey, 0);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn unfollow(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let graph = self.graph_app();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_app_call(true, graph, SEL_GRAPH_UNFOLLOW, true, sender, true, rekey, 0);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn block(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let graph = self.graph_app();
        let graph_addr = graph.address();
        let mbr_payment = self.mbr_base(0).blocks;
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(true, true, sender, graph_addr, mbr_payment, false, Address::zero());
        emit_app_call(false, graph, SEL_GRAPH_BLOCK, true, sender, true, rekey, 0);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn unblock(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let sender = get_controlled_spending_account(wallet);
        let graph = self.graph_app();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_app_call(true, graph, SEL_GRAPH_UNBLOCK, true, sender, true, rekey, 0);
        push_arg(address);
        submit_inner();
    }

    fn moderation_call(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        selector: &[u8; 4],
    ) -> Address {
        let sender = get_controlled_spending_account(wallet);
        let moderation = self.moderation_app();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_app_call(true, moderation, selector, true, sender, true, rekey, 0);
        sender
    }

    #[avm_sdk::method]
    pub fn addModerator(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_ADD_MODERATOR);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn removeModerator(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_REMOVE_MODERATOR);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn ban(&self, wallet: AppId, rekeyBack: bool, address: Address, expiration: u64) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_BAN);
        push_arg(address);
        push_arg(expiration);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn flagPost(&self, wallet: AppId, rekeyBack: bool, r#ref: FixedBytes<32>) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_FLAG_POST);
        push_arg(r#ref);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn unflagPost(&self, wallet: AppId, rekeyBack: bool, r#ref: FixedBytes<32>) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_UNFLAG_POST);
        push_arg(r#ref);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn setModeratorContentFlags(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        r#ref: FixedBytes<32>,
        flags: u64,
    ) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_SET_CONTENT_FLAGS);
        push_arg(r#ref);
        push_arg(flags);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn unban(&self, wallet: AppId, rekeyBack: bool, address: Address) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_UNBAN);
        push_arg(address);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn addAction(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        actionAppID: u64,
        content: FixedBytes<36>,
    ) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_ADD_ACTION);
        push_arg(actionAppID);
        push_arg(content);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn removeAction(&self, wallet: AppId, rekeyBack: bool, actionAppID: u64) {
        let _ = self.moderation_call(wallet, rekeyBack, SEL_MOD_REMOVE_ACTION);
        push_arg(actionAppID);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn initMeta(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        user: Address,
        automated: bool,
        subscriptionIndex: u64,
        NFD: u64,
        akitaNFT: u64,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let amount = self.mbr_base(0).meta + IMPACT_META_MBR;
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(true, true, sender, social_addr, amount, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_INIT_META, true, sender, true, rekey, 0);
        push_arg(user);
        push_arg(automated);
        push_arg(subscriptionIndex);
        push_arg(NFD);
        push_arg(akitaNFT);
        push_arg(wallet.0);
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn setMetaWallet(&self, wallet: AppId, rekeyBack: bool) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_app_call(true, social, SEL_SOCIAL_SET_META_WALLET, true, sender, true, rekey, 0);
        push_arg(wallet.0);
        submit_inner();
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn updateMeta(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        followGateID: u64,
        addressGateID: u64,
        subscriptionIndex: u64,
        NFD: u64,
        akitaNFT: u64,
        defaultPayWallID: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let mut wall_mbr = 0u64;
        if addressGateID != 0 {
            emit_app_call(
                true,
                social,
                SEL_SOCIAL_GET_POST_EXISTS,
                true,
                sender,
                false,
                Address::zero(),
                0,
            );
            push_arg(sender.as_bytes());
            submit_inner();
            let wall_exists = abi_return::<bool>();
            if !wall_exists {
                wall_mbr = self.mbr_base(0).posts;
            }
        }
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(true, true, sender, social_addr, wall_mbr, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_UPDATE_META, true, sender, true, rekey, 0);
        push_arg(followGateID);
        push_arg(addressGateID);
        push_arg(subscriptionIndex);
        push_arg(NFD);
        push_arg(akitaNFT);
        push_arg(defaultPayWallID);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn updateSubscriptionStateModifier(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        subscriptionIndex: u64,
        newModifier: u64,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let impact = self.impact_app();
        let impact_addr = impact.address();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(
            true,
            true,
            sender,
            impact_addr,
            SUBSCRIPTION_STATE_MODIFIER_MBR,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            impact,
            SEL_IMPACT_UPDATE_SUBSCRIPTION_MODIFIER,
            true,
            sender,
            true,
            rekey,
            0,
        );
        push_arg(subscriptionIndex);
        push_arg(newModifier);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn commitStakingImpact(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        amount: u64,
        inheritRoot: bool,
    ) {
        let sender = get_controlled_spending_account(wallet);
        let impact = self.impact_app();
        let impact_addr = impact.address();
        emit_app_call(
            true,
            impact,
            SEL_IMPACT_STAKING_IMPACT_COST,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(sender);
        submit_inner();
        let cost = abi_return::<u64>();
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(true, true, sender, impact_addr, cost, false, Address::zero());
        emit_app_call(
            false,
            impact,
            SEL_IMPACT_COMMIT_STAKING_IMPACT,
            true,
            sender,
            true,
            rekey,
            0,
        );
        push_arg(amount);
        push_arg(inheritRoot);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn registerRefType(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        name: String,
        schema: Bytes,
    ) -> u64 {
        let sender = get_controlled_spending_account(wallet);
        let social = self.social_app();
        let social_addr = social.address();
        let amount = mbr_data(0, name.len(), schema.len()).refTypes;
        let rekey = rekey_address(rekeyBack, wallet);
        emit_payment(true, true, sender, social_addr, amount, false, Address::zero());
        emit_app_call(false, social, SEL_SOCIAL_REGISTER_REF_TYPE, true, sender, true, rekey, 0);
        push_arg(name);
        push_arg(schema);
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            avm_sdk::tx::sender() == get_akita_dao_wallet(self.akitaDAO.get()).address(),
            "errNdao"
        );
        self.akitaDAO.set(AppId(akitaDAO));
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}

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
}
