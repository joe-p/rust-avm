#![no_std]

use avm_sdk::{
    Address, BoxMap, BoxRef, Bytes, DynamicArray, GlobalState, OpUpFeeSource, String, TxnType,
    arc4, crypto, ensure_budget, ensure_budget_with_fee_source, global, gtxn, itxn, log, tx,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

pub type VoteIndexArray = DynamicArray<arc4::UInt8>;

const VOTE_INDEX_BYTES: u64 = 1;
const VOTE_COUNT_BYTES: u64 = 8;
const BOX_FLAT_MIN_BALANCE: u64 = 2500;
const BOX_BYTE_MIN_BALANCE: u64 = 400;
const ASSET_MIN_BALANCE: u64 = 100_000;

#[avm_sdk::arc4_struct]
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct VotingPreconditions {
    pub is_voting_open: arc4::UInt64,
    pub is_allowed_to_vote: arc4::UInt64,
    pub has_already_voted: arc4::UInt64,
    pub current_time: arc4::UInt64,
}

#[avm_sdk::contract]
pub struct VotingRoundApp {
    is_bootstrapped: GlobalState<bool>,
    voter_count: GlobalState<u64>,
    close_time: GlobalState<u64>,
    #[state(key = "V")]
    tally_box: BoxRef,
    #[state(key_prefix = "")]
    votes_by_account: BoxMap<Address, VoteIndexArray>,
    vote_id: GlobalState<String>,
    snapshot_public_key: GlobalState<Bytes>,
    metadata_ipfs_cid: GlobalState<String>,
    start_time: GlobalState<u64>,
    end_time: GlobalState<u64>,
    quorum: GlobalState<u64>,
    nft_image_url: GlobalState<String>,
    option_counts: GlobalState<VoteIndexArray>,
    total_options: GlobalState<u64>,
    nft_asset_id: GlobalState<u64>,
}

fn itoa(i: u64) -> String {
    let digits = Bytes::from_slice(b"0123456789");
    let radix = digits.len();
    if i < radix {
        return String::from_bytes_unchecked(digits.extract(i, 1));
    }
    itoa(i / radix).concat(String::from_bytes_unchecked(digits.extract(i % radix, 1)))
}

#[avm_sdk::contract]
impl VotingRoundApp {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.is_bootstrapped.set(false);
        self.voter_count.set(0);
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(
        &mut self,
        vote_id: String,
        snapshot_public_key: Bytes,
        metadata_ipfs_cid: String,
        start_time: u64,
        end_time: u64,
        option_counts: VoteIndexArray,
        quorum: u64,
        nft_image_url: String,
    ) {
        avm_sdk::assert(start_time < end_time);
        avm_sdk::assert(end_time >= global::latest_timestamp());

        self.vote_id.set(vote_id);
        self.snapshot_public_key.set(snapshot_public_key);
        self.metadata_ipfs_cid.set(metadata_ipfs_cid);
        self.start_time.set(start_time);
        self.end_time.set(end_time);
        self.quorum.set(quorum);
        self.nft_image_url.set(nft_image_url);
        self.store_option_counts(option_counts);
    }

    #[avm_sdk::method]
    pub fn bootstrap(&mut self, fund_min_bal_req: gtxn::PaymentTransaction) {
        avm_sdk::assert(!self.is_bootstrapped.value());
        self.is_bootstrapped.set(true);

        avm_sdk::assert(fund_min_bal_req.receiver() == global::current_application_address());

        let tally_box_size = self.total_options.value() * VOTE_COUNT_BYTES;
        let min_balance_req = ASSET_MIN_BALANCE * 2
            + 1000
            + BOX_FLAT_MIN_BALANCE
            + BOX_BYTE_MIN_BALANCE
            + tally_box_size * BOX_BYTE_MIN_BALANCE;
        log(Bytes::from_u64(min_balance_req));
        avm_sdk::assert(fund_min_bal_req.amount() == min_balance_req);
        avm_sdk::assert(self.tally_box.create(tally_box_size));
    }

    #[avm_sdk::method]
    pub fn close(&mut self) {
        ensure_budget_with_fee_source(20_000, OpUpFeeSource::GroupCredit);
        avm_sdk::assert(!self.close_time.exists());
        self.close_time.set(global::latest_timestamp());

        let vote_id = self.vote_id.value();
        let mut note = String::from_str(
            "{\"standard\":\"arc69\",\"description\":\"This is a voting result NFT for voting round with ID ",
        )
        .concat(vote_id)
        .concat(String::from_str(".\"\x2c\"properties\":{\"metadata\":\"ipfs://"))
        .concat(self.metadata_ipfs_cid.value())
        .concat(String::from_str("\",\"id\":\""))
        .concat(vote_id)
        .concat(String::from_str("\",\"quorum\":"))
        .concat(itoa(self.quorum.value()))
        .concat(String::from_str(",\"voterCount\":"))
        .concat(itoa(self.voter_count.value()))
        .concat(String::from_str(",\"tallies\":["));

        let mut current_index = 0u64;
        let option_counts = self.option_counts.value();
        let mut question_index = 0u64;
        let q_len = option_counts.len();
        while question_index < q_len {
            let question_options = option_counts.get(question_index).as_u64();
            if question_index > 0 {
                note = note.concat(String::from_str(","));
            }
            if question_options > 0 {
                note = note.concat(String::from_str("["));
                let mut option_index = 0u64;
                while option_index < question_options {
                    if option_index > 0 {
                        note = note.concat(String::from_str(","));
                    }
                    let votes_for_option = self.get_vote_from_box(current_index);
                    note = note.concat(itoa(votes_for_option));
                    current_index += 1;
                    option_index += 1;
                }
                note = note.concat(String::from_str("]"));
            }
            question_index += 1;
        }
        note = note.concat(String::from_str("]}}"));

        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_total(1);
        itxn::field_config_asset_decimals(0);
        itxn::field_config_asset_default_frozen(false);
        itxn::field_config_asset_name(
            String::from_str("[VOTE RESULT] ")
                .concat(self.vote_id.value())
                .as_bytes(),
        );
        itxn::field_config_asset_unit_name(Bytes::from_slice(b"VOTERSLT"));
        itxn::field_config_asset_url(self.nft_image_url.value().as_bytes());
        itxn::field_note(note.as_bytes());
        itxn::field_fee(global::min_txn_fee());
        itxn::submit();
        self.nft_asset_id.set(itxn::created_asset_id().0);
    }

    #[avm_sdk::method(readonly = true)]
    pub fn get_preconditions(&self, signature: Bytes) -> VotingPreconditions {
        VotingPreconditions {
            is_voting_open: arc4::UInt64::from_u64(if self.voting_open() { 1 } else { 0 }),
            is_allowed_to_vote: arc4::UInt64::from_u64(if self.allowed_to_vote(signature) {
                1
            } else {
                0
            }),
            has_already_voted: arc4::UInt64::from_u64(if self.already_voted() { 1 } else { 0 }),
            current_time: arc4::UInt64::from_u64(global::latest_timestamp()),
        }
    }

    #[avm_sdk::method]
    pub fn vote(
        &mut self,
        fund_min_bal_req: gtxn::PaymentTransaction,
        signature: Bytes,
        answer_ids: VoteIndexArray,
    ) {
        ensure_budget_with_fee_source(7700, OpUpFeeSource::GroupCredit);
        avm_sdk::assert(self.allowed_to_vote(signature));
        avm_sdk::assert(self.voting_open());
        avm_sdk::assert(!self.already_voted());
        let option_counts = self.option_counts.value();
        let questions_count = option_counts.len();
        avm_sdk::assert(answer_ids.len() == questions_count);

        let min_bal_req =
            BOX_FLAT_MIN_BALANCE + (32 + 2 + VOTE_INDEX_BYTES * answer_ids.len()) * BOX_BYTE_MIN_BALANCE;
        avm_sdk::assert(fund_min_bal_req.receiver() == global::current_application_address());
        log(Bytes::from_u64(min_bal_req));
        avm_sdk::assert(fund_min_bal_req.amount() == min_bal_req);

        let mut cumulative_offset = 0u64;
        let mut question_index = 0u64;
        while question_index < questions_count {
            let answer_option_index = answer_ids.get(question_index).as_u64();
            let options_count = option_counts.get(question_index).as_u64();
            avm_sdk::assert(answer_option_index < options_count);
            self.increment_vote_in_box(cumulative_offset + answer_option_index);
            cumulative_offset += options_count;
            self.votes_by_account.set(tx::sender(), answer_ids);
            self.voter_count.set(self.voter_count.value() + 1);
            question_index += 1;
        }
    }

    fn voting_open(&self) -> bool {
        let now = global::latest_timestamp();
        self.is_bootstrapped.value()
            && !self.close_time.exists()
            && self.start_time.value() <= now
            && now <= self.end_time.value()
    }

    fn already_voted(&self) -> bool {
        self.votes_by_account.contains(tx::sender())
    }

    fn store_option_counts(&mut self, option_counts: VoteIndexArray) {
        let count = option_counts.len();
        avm_sdk::assert(count != 0);
        avm_sdk::assert(count <= 112);

        let mut total_options = 0u64;
        let mut i = 0u64;
        while i < count {
            total_options += option_counts.get(i).as_u64();
            i += 1;
        }
        avm_sdk::assert(total_options <= 128);

        self.option_counts.set(option_counts);
        self.total_options.set(total_options);
    }

    fn allowed_to_vote(&self, signature: Bytes) -> bool {
        ensure_budget(2000);
        crypto::ed25519_verify_bare(
            tx::sender().as_bytes(),
            signature,
            self.snapshot_public_key.value(),
        )
    }

    fn get_vote_from_box(&self, index: u64) -> u64 {
        self.tally_box.extract(index, VOTE_COUNT_BYTES).as_u64()
    }

    fn increment_vote_in_box(&self, index: u64) {
        let current_vote = self.get_vote_from_box(index);
        self.tally_box.replace(index, Bytes::from_u64(current_vote + 1));
    }
}
