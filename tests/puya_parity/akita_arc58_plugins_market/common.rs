//! Shared constants, ARC-4 structs, selectors and helpers for the Akita ARC-58 market plugins
//! (`auction`, `marketplace`, `raffle`, `poll`, `dao`).

#![allow(dead_code, non_snake_case)]

use puya_sdk::arc4::{self, AbiCallArgs, Arc4Codec};
use puya_sdk::{
    Address, AppId, AssetId, Bytes, DynamicArray, FixedBytes, GlobalState, OnCompletion, String,
    TxnType, global, intrinsics, itxn, tx,
};

// ============================================================================
// Global-state / box keys
// ============================================================================

pub const KEY_VERSION: &[u8] = b"version";
pub const KEY_AKITA_DAO: &[u8] = b"akita_dao";
pub const KEY_FACTORY: &[u8] = b"factory";
pub const KEY_AUCTION_FACTORY: &[u8] = b"auction_factory";
pub const KEY_RAFFLE_FACTORY: &[u8] = b"raffle_factory";
pub const KEY_POLL_FACTORY: &[u8] = b"poll_factory";
pub const KEY_DAO_APP_ID: &[u8] = b"dao_id";

pub const KEY_SPENDING_ADDRESS: &[u8] = b"spending_address";
pub const KEY_CONTROLLED_ADDRESS: &[u8] = b"controlled_address";
pub const KEY_REFERRER: &[u8] = b"referrer";

pub const KEY_DAO_WALLET: &[u8] = b"wallet";
pub const KEY_DAO_APP_LIST: &[u8] = b"aal";
pub const KEY_DAO_OTHER_APP_LIST: &[u8] = b"oal";

pub const KEY_PRIZE_BOX_OWNER: &[u8] = b"owner";

pub const KEY_AUCTION_BID_ASSET: &[u8] = b"bid_asset";
pub const KEY_AUCTION_BID_FEE: &[u8] = b"bid_fee";
pub const KEY_AUCTION_GATE_ID: &[u8] = b"gate_id";
pub const KEY_AUCTION_SELLER_REFERRER: &[u8] = b"seller_referrer";

pub const KEY_LISTING_PRICE: &[u8] = b"price";
pub const KEY_LISTING_PAYMENT_ASSET: &[u8] = b"payment_asset";
pub const KEY_LISTING_GATE_ID: &[u8] = b"gate_id";

pub const KEY_RAFFLE_TICKET_ASSET: &[u8] = b"ticket_asset";
pub const KEY_RAFFLE_GATE_ID: &[u8] = b"gate_id";
pub const KEY_RAFFLE_SELLER_REFERRER: &[u8] = b"seller_referrer";

pub const KEY_POLL_GATE_ID: &[u8] = b"gate_id";

// ============================================================================
// Numeric constants
// ============================================================================

pub const AUCTION_MBR_BIDS: u64 = 35_300;
pub const AUCTION_MBR_BIDS_BY_ADDRESS: u64 = 18_900;
pub const AUCTION_MBR_LOCATIONS: u64 = 31_400;
pub const AUCTION_MBR_WEIGHTS: u64 = 2_900;

pub const RAFFLE_MBR_ENTRIES: u64 = 44_200;
pub const RAFFLE_MBR_WEIGHTS: u64 = 2_900;
pub const RAFFLE_MBR_ENTRIES_BY_ADDRESS: u64 = 18_900;

pub const POLL_VOTES_MBR: u64 = 15_300;

pub const DAO_PROPOSAL_VOTES_MBR: u64 = 2_500 + 400 * (41 + 17);
pub const DAO_PARTICIPATION_MBR: u64 = 2_500 + 400 * (33 + 24);
pub const PROPOSAL_STATUS_DRAFT: u8 = 0;

// ============================================================================
// ARC-4 structs / aliases
// ============================================================================

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct AuctionMBRData {
    pub bids: u64,
    pub weights: u64,
    pub bidsByAddress: u64,
    pub locations: u64,
}

#[puya_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct RaffleMBRData {
    pub entries: u64,
    pub weights: u64,
    pub entriesByAddress: u64,
}

pub type ProposalAction = (u8, Bytes);
pub type ProposalActions = DynamicArray<ProposalAction>;
pub type ProposalDetails = (
    u8,
    FixedBytes<36>,
    (u64, u64, u64),
    Address,
    u64,
    u64,
    u64,
    ProposalActions,
);
pub type ProposalCostInfo = (u64, u64, u64, u64, u64, u64, u64);
pub type GovernanceParticipation = (u64, u64, u64);

// ============================================================================
// Selectors
// ============================================================================

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_MUST_CHECK() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_GATE_MUST_CHECK_FOR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<GateAbiMarker as GateAbi>::must_check_for)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_PRIZE_BOX_TRANSFER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PrizeBoxAbiMarker as PrizeBoxAbi>::transfer)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_ESCROW_GET() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<EscrowAbiMarker as EscrowAbi>::get)
}

// Poll / PollFactory / PollPlugin
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_POLL_FACTORY_NEW_POLL_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollFactoryAbiMarker as PollFactoryAbi>::new_poll_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_POLL_FACTORY_NEW() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollFactoryAbiMarker as PollFactoryAbi>::new)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_POLL_DELETE_BOXES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollAbiMarker as PollAbi>::delete_boxes)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_POLL_GATED_VOTE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollAbiMarker as PollAbi>::gated_vote)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_POLL_VOTE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<PollAbiMarker as PollAbi>::vote)
}

// Auction / AuctionFactory / AuctionPlugin
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_OPT_IN_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::opt_in_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_NEW_AUCTION_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionFactoryAbiMarker as AuctionFactoryAbi>::new_auction_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_NEW_AUCTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionFactoryAbiMarker as AuctionFactoryAbi>::new_auction)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_NEW_PRIZE_BOX_AUCTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionFactoryAbiMarker as AuctionFactoryAbi>::new_prize_box_auction)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_DELETE_AUCTION_APP() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionFactoryAbiMarker as AuctionFactoryAbi>::delete_auction_app)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FACTORY_CANCEL_AUCTION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionFactoryAbiMarker as AuctionFactoryAbi>::cancel_auction)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_MBR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::mbr)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_HAS_BID() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::has_bid)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_BID() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::bid)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_GATED_BID_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::gated_bid)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_GATED_BID_PRINCIPAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::gated_bid_2)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_BID_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::bid_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_GATED_BID_ASA_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::gated_bid_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_GATED_BID_ASA_PRINCIPAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::gated_bid_asa_2)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_CLEAR_WEIGHTS_BOXES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::clear_weights_boxes)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_REFUND_BID() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::refund_bid)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_REFUND_MBR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::refund_mbr)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_CLAIM_PRIZE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<AuctionAbiMarker as AuctionAbi>::claim_prize)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_CLAIM_RAFFLE_PRIZE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::claim_raffle_prize)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_RAFFLE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::raffle)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_AUCTION_FIND_WINNER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::find_winner)
}

// Marketplace / Listing / MarketplacePlugin
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_OPT_IN_PRIZE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::opt_in_prize)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_OPT_IN_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::opt_in_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_LIST_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::list_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_LIST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::list)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_LIST_PRIZE_BOX() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::list_prize_box)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_GATED_PURCHASE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::gated_purchase)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_GATED_PURCHASE_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::gated_purchase_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_PURCHASE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::purchase)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_PURCHASE_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::purchase_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_MARKETPLACE_DELIST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<MarketplaceAbiMarker as MarketplaceAbi>::delist)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_LISTING_CHANGE_PRICE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<ListingAbiMarker as ListingAbi>::change_price)
}

// Raffle / RaffleFactory / RafflePlugin
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FACTORY_OPT_IN_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::opt_in_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FACTORY_OPT_IN() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::opt_in)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FACTORY_NEW_RAFFLE_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::new_raffle_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FACTORY_NEW_RAFFLE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::new_raffle)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FACTORY_NEW_PRIZE_BOX_RAFFLE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::new_prize_box_raffle)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FACTORY_DELETE_RAFFLE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleFactoryAbiMarker as RaffleFactoryAbi>::delete_raffle)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_MBR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::mbr)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_ENTER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::enter)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ENTER_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_enter)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ENTER_PRINCIPAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_enter_2)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_ENTER_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::enter_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ENTER_ASA_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_enter_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ENTER_ASA_PRINCIPAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_enter_asa_2)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_ADD() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::add)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ADD_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_add)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ADD_PRINCIPAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_add_2)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_ADD_ASA() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::add_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ADD_ASA_LEGACY() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_add_asa)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_GATED_ADD_ASA_PRINCIPAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::gated_add_asa_2)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_SET_MIN_ENTRIES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::set_min_entries)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_RAFFLE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::raffle)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_FIND_WINNER() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::find_winner)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_CLAIM_RAFFLE_PRIZE() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::claim_raffle_prize)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_REFUND_MBR() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::refund_mbr)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_RAFFLE_CLEAR_WEIGHTS_BOXES() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<RaffleAbiMarker as RaffleAbi>::clear_weights_boxes)
}

// AkitaDAO / DAO plugin
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_SETUP() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::setup)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_PROPOSAL_COST() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::proposal_cost)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_NEW_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::new_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_GET_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::get_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_EDIT_PROPOSAL_WITH_PAYMENT() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::edit_proposal_with_payment)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_EDIT_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::edit_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_SUBMIT_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::submit_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_GET_GOVERNANCE_PARTICIPATION() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::get_governance_participation)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_VOTE_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::vote_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_FINALIZE_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::finalize_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_EXECUTE_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::execute_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_DELETE_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::delete_proposal)
}
#[inline(always)]
#[allow(non_snake_case)]
pub fn SEL_DAO_CANCEL_PROPOSAL() -> puya_sdk::Bytes {
    puya_sdk::arc4::method_selector(<DaoAbiMarker as DaoAbi>::cancel_proposal)
}

// ============================================================================
// Global-state / app-list helpers
// ============================================================================

#[inline(always)]
pub fn app_global_bytes_ignoring_existence(app_id: AppId, key: &[u8]) -> Bytes {
    let (value, _) = intrinsics::app_global_get_ex_bytes(app_id.0, Bytes::from_slice(key));
    value
}

#[inline(always)]
pub fn app_global_u64_ignoring_existence(app_id: AppId, key: &[u8]) -> u64 {
    let (value, _) = intrinsics::app_global_get_ex_u64(app_id.0, Bytes::from_slice(key));
    value
}

#[inline(always)]
pub fn app_global_bytes_ex(app_id: AppId, key: &[u8]) -> (Bytes, bool) {
    intrinsics::app_global_get_ex_bytes(app_id.0, Bytes::from_slice(key))
}

#[inline(always)]
pub fn akita_app_list_field(akita_dao: AppId, byte_offset: u64) -> u64 {
    let bytes = app_global_bytes_ignoring_existence(akita_dao, KEY_DAO_APP_LIST);
    bytes.extract_u64(byte_offset)
}

#[inline(always)]
pub fn akita_app_gate(akita_dao: AppId) -> u64 {
    akita_app_list_field(akita_dao, 40)
}

#[inline(always)]
pub fn akita_app_prize_box(akita_dao: AppId) -> u64 {
    akita_app_list_field(akita_dao, 24)
}

#[inline(always)]
pub fn akita_app_wallet_factory(akita_dao: AppId) -> u64 {
    akita_app_list_field(akita_dao, 88)
}

#[inline(always)]
pub fn akita_other_app_escrow(akita_dao: AppId) -> u64 {
    let bytes = app_global_bytes_ignoring_existence(akita_dao, KEY_DAO_OTHER_APP_LIST);
    bytes.extract_u64(24)
}

#[inline(always)]
pub fn get_akita_dao_wallet(akita_dao: AppId) -> AppId {
    AppId(app_global_u64_ignoring_existence(akita_dao, KEY_DAO_WALLET))
}

#[inline(always)]
pub fn get_prize_box_owner(akita_dao: AppId, prize_box: AppId) -> Address {
    let prize_box_creator = prize_box.creator();
    let expected_creator = AppId(akita_app_prize_box(akita_dao)).address();
    puya_sdk::assert_msg(prize_box_creator == expected_creator, "errNapb");
    let owner = app_global_bytes_ignoring_existence(prize_box, KEY_PRIZE_BOX_OWNER);
    Address::from_bytes_unchecked(owner)
}

#[inline(always)]
pub fn has_seller_referrer(app_id: u64) -> bool {
    intrinsics::app_global_get_ex_bytes(app_id, Bytes::from_slice(KEY_AUCTION_SELLER_REFERRER)).1
}

// ============================================================================
// Wallet / plugin helpers
// ============================================================================

#[inline(always)]
pub fn get_spending_account(wallet: AppId) -> Address {
    Address::from_bytes_unchecked(app_global_bytes_ignoring_existence(
        wallet,
        KEY_SPENDING_ADDRESS,
    ))
}

#[inline(always)]
pub fn get_controlled_spending_account(wallet: AppId) -> Address {
    let sender = get_spending_account(wallet);
    puya_sdk::logged_assert!(
        sender.auth_address() == global::current_application_address(),
        "errNath"
    );
    sender
}

#[inline(always)]
pub fn rekey_address(rekey_back: bool, wallet: AppId) -> Address {
    if rekey_back {
        wallet.address()
    } else {
        Address::zero()
    }
}

// ============================================================================
// Principal resolution (`utils/principal.ts`) + legacy helpers (`utils/functions.ts`)
// ============================================================================

pub struct Principal {
    pub wallet: u64,
    pub principal: Address,
    pub origin: Address,
    pub spender: Address,
    pub referrer: Address,
    pub via_plugin: bool,
}

fn plain_principal(sender: Address) -> Principal {
    Principal {
        wallet: 0,
        principal: sender,
        origin: Address::zero(),
        spender: sender,
        referrer: Address::zero(),
        via_plugin: false,
    }
}

#[inline(always)]
pub fn app_address_of(app_id: u64) -> Address {
    Address::from_bytes_unchecked(intrinsics::sha512_256(
        Bytes::from_slice(b"appID").concat(intrinsics::itob(app_id)),
    ))
}

#[inline(always)]
pub fn is_genuine_wallet(wallet: u64, wallet_factory: u64) -> bool {
    if wallet == 0 || wallet_factory == 0 {
        return false;
    }
    let (creator, exists) = intrinsics::app_params_creator(AppId(wallet));
    exists && creator == app_address_of(wallet_factory)
}

#[inline(always)]
fn auth_addr_unchecked(account: Address) -> Address {
    intrinsics::acct_params_auth_addr(account).0
}

fn wallet_controls_live(wallet: u64, controlled: Address, spender: Address) -> bool {
    if controlled == spender {
        return true;
    }
    let (wallet_address, wallet_exists) = intrinsics::app_params_address(AppId(wallet));
    if !wallet_exists {
        return false;
    }
    if controlled == wallet_address {
        return auth_addr_unchecked(wallet_address) == Address::zero();
    }
    auth_addr_unchecked(controlled) == wallet_address
}

pub fn plugin_principal(wallet: AppId, wallet_factory: u64) -> Principal {
    puya_sdk::logged_assert!(is_genuine_wallet(wallet.0, wallet_factory), "errHnwl");

    let (spending_bytes, spending_exists) = app_global_bytes_ex(wallet, KEY_SPENDING_ADDRESS);
    puya_sdk::logged_assert!(
        spending_exists && spending_bytes.len() == 32,
        "errHnbd"
    );
    let spender = Address::from_bytes_unchecked(spending_bytes);
    puya_sdk::logged_assert!(
        spender.auth_address() == global::current_application_address(),
        "errNath"
    );

    // resolvePrincipalCtx(wallet_factory, wallet.id, spender, currentAppId, currentAppAddress, true)
    let hint = wallet.0;
    let caller_app = global::current_application_id().0;
    let caller_addr = global::current_application_address();

    if hint == 0 {
        return plain_principal(spender);
    }
    puya_sdk::logged_assert!(is_genuine_wallet(hint, wallet_factory), "errHnwl");
    puya_sdk::logged_assert!(caller_app != 0, "errHtop");

    let mut via_plugin = false;
    if caller_app != hint {
        let (spending, exists) = app_global_bytes_ex(AppId(hint), KEY_SPENDING_ADDRESS);
        puya_sdk::logged_assert!(
            exists
                && spending.len() == 32
                && spending == spender.as_bytes()
                && spender != caller_addr,
            "errHnbd"
        );
        via_plugin = true;
    }

    let (controlled_bytes, controlled_exists) =
        app_global_bytes_ex(AppId(hint), KEY_CONTROLLED_ADDRESS);
    puya_sdk::logged_assert!(
        controlled_exists && controlled_bytes.len() == 32,
        "errIwlt"
    );
    let controlled = Address::from_bytes_unchecked(controlled_bytes);
    let live = wallet_controls_live(hint, controlled, spender);

    let (referrer_bytes, referrer_exists) = app_global_bytes_ex(AppId(hint), KEY_REFERRER);
    let referrer = if referrer_exists && referrer_bytes.len() == 32 {
        Address::from_bytes_unchecked(referrer_bytes)
    } else {
        Address::zero()
    };

    Principal {
        wallet: hint,
        principal: if live { controlled } else { spender },
        origin: if live {
            controlled
        } else {
            Address::zero()
        },
        spender,
        referrer,
        via_plugin,
    }
}

#[inline(always)]
pub fn plugin_principal_of(akita_dao: AppId, wallet: AppId) -> Principal {
    plugin_principal(wallet, akita_app_wallet_factory(akita_dao))
}

#[inline(always)]
pub fn gate_ctx_bytes(akita_dao: AppId, wallet: AppId) -> Bytes {
    let p = plugin_principal_of(akita_dao, wallet);
    let ctx: (Address, u64, Address) = (p.principal, p.wallet, p.spender);
    ctx.arc4_encode()
}

fn legacy_wallet_id(escrow_factory: u64, wallet_factory: u64, address: Address) -> u64 {
    let data: Bytes = app_call_ret::<_, Bytes>(
        false,
        Address::zero(),
        AppId(escrow_factory),
        false,
        Address::zero(),
        SEL_ESCROW_GET(),
        (address,),
    );
    if data.len() != 8 {
        return 0;
    }
    let wallet = intrinsics::btoi(data);
    if is_genuine_wallet(wallet, wallet_factory) {
        wallet
    } else {
        0
    }
}

#[inline(always)]
pub fn legacy_wallet_of(akita_dao: AppId, address: Address) -> u64 {
    let escrow_factory = akita_other_app_escrow(akita_dao);
    let wallet_factory = akita_app_wallet_factory(akita_dao);
    legacy_wallet_id(escrow_factory, wallet_factory, address)
}

pub fn legacy_origin_or(wallet_id: u64, or: Address) -> Address {
    if wallet_id == 0 {
        return or;
    }
    let (controlled_bytes, exists) = app_global_bytes_ex(AppId(wallet_id), KEY_CONTROLLED_ADDRESS);
    puya_sdk::logged_assert!(exists && controlled_bytes.len() == 32, "errIwlt");
    let origin = Address::from_bytes_unchecked(controlled_bytes);
    let wallet_address = AppId(wallet_id).address();
    if origin != wallet_address
        && origin != tx::sender()
        && origin.auth_address() != wallet_address
    {
        return or;
    }
    origin
}

// ============================================================================
// Inner transaction group helpers
// ============================================================================

#[inline(always)]
pub fn emit_payment(first: bool, sender: Address, receiver: Address, amount: u64) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::Payment);
    itxn::field_sender(sender);
    itxn::field_receiver(receiver);
    itxn::field_amount(amount);
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_asset_transfer(
    first: bool,
    sender: Address,
    receiver: Address,
    asset: u64,
    amount: u64,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_sender(sender);
    itxn::field_xfer_asset(AssetId(asset));
    itxn::field_asset_receiver(receiver);
    itxn::field_asset_amount(amount);
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_prize_box_transfer(
    first: bool,
    sender: Address,
    prize_box: u64,
    receiver: Address,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_sender(sender);
    itxn::field_on_completion(OnCompletion::NoOp);
    itxn::field_application_id(AppId(prize_box));
    itxn::field_application_args(SEL_PRIZE_BOX_TRANSFER());
    itxn::field_application_args(receiver.as_bytes());
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_gate_call(
    first: bool,
    with_sender: bool,
    sender: Address,
    gate_id: u64,
    selector: puya_sdk::Bytes,
    subject: Bytes,
    gate_id_arg: u64,
    args_encoded: Bytes,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(AppId(gate_id));
    if with_sender {
        itxn::field_sender(sender);
    }
    itxn::field_application_args(selector);
    itxn::field_application_args(subject);
    itxn::field_application_args(intrinsics::itob(gate_id_arg));
    itxn::field_application_args(args_encoded);
    itxn::field_fee(0);
}

#[inline(always)]
pub fn emit_app_call<A: AbiCallArgs>(
    first: bool,
    with_sender: bool,
    sender: Address,
    app_id: AppId,
    with_rekey: bool,
    rekey_to: Address,
    selector: puya_sdk::Bytes,
    args: A,
) {
    if first {
        intrinsics::itxn_begin();
    } else {
        intrinsics::itxn_next();
    }
    itxn::field_type_enum(TxnType::ApplicationCall);
    itxn::field_application_id(app_id);
    if with_sender {
        itxn::field_sender(sender);
    }
    if with_rekey {
        itxn::field_rekey_to(rekey_to);
    }
    itxn::field_application_args(selector);
    args.append_arc4_args();
    itxn::field_fee(0);
}

#[inline(always)]
pub fn submit_inner() {
    intrinsics::itxn_submit();
}

#[inline(always)]
pub fn abi_return<T: Arc4Codec>() -> T {
    arc4::abi_return::<T>()
}

#[inline(always)]
pub fn app_call_void<A: AbiCallArgs>(
    with_sender: bool,
    sender: Address,
    app_id: AppId,
    with_rekey: bool,
    rekey_to: Address,
    selector: puya_sdk::Bytes,
    args: A,
) {
    emit_app_call(
        true,
        with_sender,
        sender,
        app_id,
        with_rekey,
        rekey_to,
        selector,
        args,
    );
    submit_inner();
}

#[inline(always)]
pub fn app_call_ret<A: AbiCallArgs, R: Arc4Codec>(
    with_sender: bool,
    sender: Address,
    app_id: AppId,
    with_rekey: bool,
    rekey_to: Address,
    selector: puya_sdk::Bytes,
    args: A,
) -> R {
    emit_app_call(
        true,
        with_sender,
        sender,
        app_id,
        with_rekey,
        rekey_to,
        selector,
        args,
    );
    submit_inner();
    abi_return::<R>()
}

// ============================================================================
// Contract-specific shared helpers
// ============================================================================

/// `ensureFactoryOptedIn` for the auction and raffle plugins.
pub fn ensure_factory_opted_in(
    factory: AppId,
    opt_in_cost_selector: puya_sdk::Bytes,
    opt_in_selector: puya_sdk::Bytes,
    sender: Address,
    asset: u64,
) {
    if asset == 0 || factory.address().is_opted_in_asset(AssetId(asset)) {
        return;
    }
    let cost: u64 = app_call_ret::<_, u64>(
        false,
        Address::zero(),
        factory,
        false,
        Address::zero(),
        opt_in_cost_selector,
        (asset,),
    );
    let receiver = factory.address();
    emit_payment(true, sender, receiver, cost);
    emit_app_call(false, true, sender, factory, false, Address::zero(), opt_in_selector, (asset,));
    submit_inner();
}

pub fn auction_gate_subject(
    akita_dao: AppId,
    wallet: AppId,
    sender: Address,
    principal_abi: bool,
) -> Bytes {
    if principal_abi {
        gate_ctx_bytes(akita_dao, wallet)
    } else {
        let wallet_id = legacy_wallet_of(akita_dao, sender);
        legacy_origin_or(wallet_id, sender).as_bytes()
    }
}

pub fn raffle_gate_subject(
    akita_dao: AppId,
    wallet: AppId,
    sender: Address,
    principal_abi: bool,
) -> Bytes {
    if principal_abi {
        gate_ctx_bytes(akita_dao, wallet)
    } else {
        sender.as_bytes()
    }
}

#[inline(always)]
pub fn gate_selector(principal_abi: bool) -> puya_sdk::Bytes {
    if principal_abi {
        SEL_GATE_MUST_CHECK_FOR()
    } else {
        SEL_GATE_MUST_CHECK()
    }
}

// ============================================================================
// Shared Akita base contract traits
// ============================================================================

/// `AkitaBaseContract` storage (`utils/base-contracts/upgradeable.ts`): shared by the
/// auction, marketplace, poll and raffle plugins in this group. Each plugin keeps its own
/// `factory` field directly because the storage key differs (`auction_factory`,
/// `factory`, `poll_factory`, `raffle_factory`).
#[puya_sdk::contract]
pub trait AkitaBaseState {
    /// the current version of the contract
    fn version(&self) -> GlobalState<String>;

    /// the app ID of the Akita DAO
    #[state(name = "akitaDAO")]
    fn akita_dao(&self) -> GlobalState<AppId>;
}

/// `AkitaBaseContract` methods; default bodies reach the shared `AkitaBaseState` getters.
#[puya_sdk::contract]
pub trait AkitaBase: AkitaBaseState {
    #[puya_sdk::method]
    fn updateAkitaDAO(&self, akitaDAO: u64) {
        puya_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet(self.akita_dao().value()).address(),
            "errNdao"
        );
        self.akita_dao().set(AppId(akitaDAO));
    }

    #[puya_sdk::method]
    fn opUp(&self) {}
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AuctionAbi {
    #[puya_sdk::method(name = "mbr")]
    fn mbr(&self) -> (u64, u64, u64, u64);
    #[puya_sdk::method(name = "hasBid")]
    fn has_bid(&self, arg0: puya_sdk::Address) -> bool;
    #[puya_sdk::method(name = "bid")]
    fn bid(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedBid")]
    fn gated_bid(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedBid")]
    fn gated_bid_2(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: puya_sdk::Address, arg3: u64);
    #[puya_sdk::method(name = "bidAsa")]
    fn bid_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedBidAsa")]
    fn gated_bid_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::gtxn::AppCallTxn, arg3: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedBidAsa")]
    fn gated_bid_asa_2(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::gtxn::AppCallTxn, arg3: puya_sdk::Address, arg4: u64);
    #[puya_sdk::method(name = "clearWeightsBoxes")]
    fn clear_weights_boxes(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "refundBid")]
    fn refund_bid(&self, arg0: u64);
    #[puya_sdk::method(name = "claimPrize")]
    fn claim_prize(&self);
}

#[allow(dead_code, non_camel_case_types)]
struct AuctionAbiMarker;
impl AuctionAbi for AuctionAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AuctionFactoryAbi {
    #[puya_sdk::method(name = "newAuctionCost")]
    fn new_auction_cost(&self, arg0: bool, arg1: u64, arg2: u64, arg3: u64) -> u64;
    #[puya_sdk::method(name = "newAuction")]
    fn new_auction(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::String, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64, arg5: u64, arg6: u64, arg7: u64, arg8: u64, arg9: u64, arg10: u64, arg11: puya_sdk::Address, arg12: u64, arg13: u64) -> u64;
    #[puya_sdk::method(name = "newPrizeBoxAuction")]
    fn new_prize_box_auction(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: u64, arg7: u64, arg8: u64, arg9: puya_sdk::Address, arg10: u64, arg11: u64) -> u64;
    #[puya_sdk::method(name = "deleteAuctionApp")]
    fn delete_auction_app(&self, arg0: u64);
    #[puya_sdk::method(name = "cancelAuction")]
    fn cancel_auction(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct AuctionFactoryAbiMarker;
impl AuctionFactoryAbi for AuctionFactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait DaoAbi {
    #[puya_sdk::method(name = "setup")]
    fn setup(&self, arg0: puya_sdk::String, arg1: puya_sdk::FixedBytes<32>) -> u64;
    #[puya_sdk::method(name = "proposalCost")]
    fn proposal_cost(&self, arg0: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>) -> (u64, u64, u64, u64, u64, u64, u64);
    #[puya_sdk::method(name = "newProposal")]
    fn new_proposal(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::FixedBytes<36>, arg2: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>) -> u64;
    #[puya_sdk::method(name = "getProposal")]
    fn get_proposal(&self, arg0: u64) -> (u8, puya_sdk::FixedBytes<36>, (u64, u64, u64), puya_sdk::Address, u64, u64, u64, puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>);
    #[puya_sdk::method(name = "editProposalWithPayment")]
    fn edit_proposal_with_payment(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::FixedBytes<36>, arg3: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>);
    #[puya_sdk::method(name = "editProposal")]
    fn edit_proposal(&self, arg0: u64, arg1: puya_sdk::FixedBytes<36>, arg2: puya_sdk::DynamicArray<(u8, puya_sdk::Bytes)>);
    #[puya_sdk::method(name = "submitProposal")]
    fn submit_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "getGovernanceParticipation")]
    fn get_governance_participation(&self, arg0: puya_sdk::Address) -> (u64, u64, u64);
    #[puya_sdk::method(name = "voteProposal")]
    fn vote_proposal(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: u8);
    #[puya_sdk::method(name = "finalizeProposal")]
    fn finalize_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "executeProposal")]
    fn execute_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "deleteProposal")]
    fn delete_proposal(&self, arg0: u64);
    #[puya_sdk::method(name = "cancelProposal")]
    fn cancel_proposal(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct DaoAbiMarker;
impl DaoAbi for DaoAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait EscrowAbi {
    #[puya_sdk::method(name = "get")]
    fn get(&self, arg0: puya_sdk::Address) -> puya_sdk::Bytes;
}

#[allow(dead_code, non_camel_case_types)]
struct EscrowAbiMarker;
impl EscrowAbi for EscrowAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait GateAbi {
    #[puya_sdk::method(name = "mustCheck")]
    fn must_check(&self, arg0: puya_sdk::Address, arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
    #[puya_sdk::method(name = "mustCheckFor")]
    fn must_check_for(&self, arg0: (puya_sdk::Address, u64, puya_sdk::Address), arg1: u64, arg2: puya_sdk::DynamicArray<puya_sdk::Bytes>);
}

#[allow(dead_code, non_camel_case_types)]
struct GateAbiMarker;
impl GateAbi for GateAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait ListingAbi {
    #[puya_sdk::method(name = "changePrice")]
    fn change_price(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct ListingAbiMarker;
impl ListingAbi for ListingAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait MarketplaceAbi {
    #[puya_sdk::method(name = "optInPrize")]
    fn opt_in_prize(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "listCost")]
    fn list_cost(&self, arg0: u64, arg1: u64, arg2: bool) -> u64;
    #[puya_sdk::method(name = "list")]
    fn list(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: u64, arg5: puya_sdk::Address, arg6: u64, arg7: puya_sdk::Address, arg8: puya_sdk::String, arg9: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg10: u64, arg11: u64) -> u64;
    #[puya_sdk::method(name = "listPrizeBox")]
    fn list_prize_box(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: u64, arg3: u64, arg4: u64, arg5: puya_sdk::Address, arg6: u64, arg7: puya_sdk::Address, arg8: u64) -> u64;
    #[puya_sdk::method(name = "gatedPurchase")]
    fn gated_purchase(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: u64, arg3: puya_sdk::Address, arg4: u64);
    #[puya_sdk::method(name = "gatedPurchaseAsa")]
    fn gated_purchase_asa(&self, arg0: puya_sdk::gtxn::AssetTransferTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: u64, arg3: puya_sdk::Address, arg4: u64);
    #[puya_sdk::method(name = "purchase")]
    fn purchase(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "purchaseAsa")]
    fn purchase_asa(&self, arg0: puya_sdk::gtxn::AssetTransferTxn, arg1: u64, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "delist")]
    fn delist(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct MarketplaceAbiMarker;
impl MarketplaceAbi for MarketplaceAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PollAbi {
    #[puya_sdk::method(name = "deleteBoxes")]
    fn delete_boxes(&self, arg0: puya_sdk::DynamicArray<puya_sdk::Address>);
    #[puya_sdk::method(name = "gatedVote")]
    fn gated_vote(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AppCallTxn, arg2: puya_sdk::DynamicArray<u64>);
    #[puya_sdk::method(name = "vote")]
    fn vote(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::DynamicArray<u64>);
}

#[allow(dead_code, non_camel_case_types)]
struct PollAbiMarker;
impl PollAbi for PollAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PollFactoryAbi {
    #[puya_sdk::method(name = "newPollCost")]
    fn new_poll_cost(&self) -> u64;
    #[puya_sdk::method(name = "new")]
    fn new(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u8, arg2: u64, arg3: u64, arg4: puya_sdk::String, arg5: puya_sdk::DynamicArray<puya_sdk::String>, arg6: u64) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct PollFactoryAbiMarker;
impl PollFactoryAbi for PollFactoryAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait PrizeBoxAbi {
    #[puya_sdk::method(name = "transfer")]
    fn transfer(&self, arg0: puya_sdk::Address);
}

#[allow(dead_code, non_camel_case_types)]
struct PrizeBoxAbiMarker;
impl PrizeBoxAbi for PrizeBoxAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RaffleAbi {
    #[puya_sdk::method(name = "refundMBR")]
    fn refund_mbr(&self, arg0: u64);
    #[puya_sdk::method(name = "claimRafflePrize")]
    fn claim_raffle_prize(&self);
    #[puya_sdk::method(name = "raffle")]
    fn raffle(&self);
    #[puya_sdk::method(name = "findWinner")]
    fn find_winner(&self, arg0: u64);
    #[puya_sdk::method(name = "mbr")]
    fn mbr(&self) -> (u64, u64, u64);
    #[puya_sdk::method(name = "enter")]
    fn enter(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedEnter")]
    fn gated_enter(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedEnter")]
    fn gated_enter_2(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: puya_sdk::Address, arg3: u64);
    #[puya_sdk::method(name = "enterAsa")]
    fn enter_asa(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedEnterAsa")]
    fn gated_enter_asa(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: puya_sdk::gtxn::AssetTransferTxn, arg3: puya_sdk::Address);
    #[puya_sdk::method(name = "gatedEnterAsa")]
    fn gated_enter_asa_2(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: puya_sdk::gtxn::AssetTransferTxn, arg3: puya_sdk::Address, arg4: u64);
    #[puya_sdk::method(name = "add")]
    fn add(&self, arg0: puya_sdk::gtxn::PaymentTxn);
    #[puya_sdk::method(name = "gatedAdd")]
    fn gated_add(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn);
    #[puya_sdk::method(name = "gatedAdd")]
    fn gated_add_2(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: u64);
    #[puya_sdk::method(name = "addAsa")]
    fn add_asa(&self, arg0: puya_sdk::gtxn::AssetTransferTxn);
    #[puya_sdk::method(name = "gatedAddAsa")]
    fn gated_add_asa(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::AssetTransferTxn);
    #[puya_sdk::method(name = "gatedAddAsa")]
    fn gated_add_asa_2(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64);
    #[puya_sdk::method(name = "setMinEntries")]
    fn set_min_entries(&self, arg0: u64);
    #[puya_sdk::method(name = "clearWeightsBoxes")]
    fn clear_weights_boxes(&self) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct RaffleAbiMarker;
impl RaffleAbi for RaffleAbiMarker {}

#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait RaffleFactoryAbi {
    #[puya_sdk::method(name = "optInCost")]
    fn opt_in_cost(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "optIn")]
    fn opt_in(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: u64);
    #[puya_sdk::method(name = "newRaffleCost")]
    fn new_raffle_cost(&self, arg0: bool, arg1: u64, arg2: u64, arg3: u64) -> u64;
    #[puya_sdk::method(name = "newRaffle")]
    fn new_raffle(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::gtxn::AssetTransferTxn, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: u64, arg7: u64, arg8: u64, arg9: puya_sdk::Address, arg10: puya_sdk::String, arg11: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg12: u64, arg13: u64) -> u64;
    #[puya_sdk::method(name = "newPrizeBoxRaffle")]
    fn new_prize_box_raffle(&self, arg0: puya_sdk::gtxn::AppCallTxn, arg1: puya_sdk::gtxn::PaymentTxn, arg2: u64, arg3: u64, arg4: u64, arg5: u64, arg6: u64, arg7: u64, arg8: u64, arg9: puya_sdk::Address, arg10: u64, arg11: u64) -> u64;
    #[puya_sdk::method(name = "deleteRaffle")]
    fn delete_raffle(&self, arg0: u64);
}

#[allow(dead_code, non_camel_case_types)]
struct RaffleFactoryAbiMarker;
impl RaffleFactoryAbi for RaffleFactoryAbiMarker {}

