#![no_std]

use avm_sdk::{Address, AssetId, Bytes, GlobalState, TxnType, global, gtxn, itxn, ops, tx};
use avm_sdk::gtxn::TransactionBase;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const TOTAL_SUPPLY: u64 = 10_000_000_000;
const SCALE: u64 = 1000;
const FEE: u64 = 5;
const FACTOR: u64 = SCALE - FEE;

#[avm_sdk::contract]
pub struct ConstantProductAMM {
    asset_a: GlobalState<AssetId>,
    asset_b: GlobalState<AssetId>,
    governor: GlobalState<Address>,
    pool_token: GlobalState<AssetId>,
    ratio: GlobalState<u64>,
}

#[avm_sdk::contract]
impl ConstantProductAMM {
    #[avm_sdk::init]
    pub fn init(&mut self) {
        self.asset_a.set(AssetId(0));
        self.asset_b.set(AssetId(0));
        self.governor.set(tx::sender());
        self.pool_token.set(AssetId(0));
        self.ratio.set(0);
    }

    #[avm_sdk::method]
    pub fn set_governor(&mut self, new_governor: Address) {
        self.check_is_governor();
        self.governor.set(new_governor);
    }

    #[avm_sdk::method(resource_encoding = "index")]
    pub fn bootstrap(
        &mut self,
        seed: gtxn::PaymentTransaction,
        a_asset: AssetId,
        b_asset: AssetId,
    ) -> u64 {
        avm_sdk::assert(self.pool_token.value().0 == 0);
        self.check_is_governor();
        avm_sdk::assert(global::group_size() == 2);
        avm_sdk::assert(seed.receiver() == global::current_application_address());
        avm_sdk::assert(seed.amount() >= 300_000);
        avm_sdk::assert(a_asset.0 < b_asset.0);

        self.asset_a.set(a_asset);
        self.asset_b.set(b_asset);
        let pool_tok = self.create_pool_token();
        self.pool_token.set(pool_tok);

        self.do_opt_in(self.asset_a.value());
        self.do_opt_in(self.asset_b.value());
        self.pool_token.value().0
    }

    #[avm_sdk::method(
        resource_encoding = "index",
        default_args(pool_asset = "pool_token", a_asset = "asset_a", b_asset = "asset_b")
    )]
    pub fn mint(
        &mut self,
        a_xfer: gtxn::AssetTransferTransaction,
        b_xfer: gtxn::AssetTransferTransaction,
        pool_asset: AssetId,
        a_asset: AssetId,
        b_asset: AssetId,
    ) {
        self.check_bootstrapped();

        avm_sdk::assert(pool_asset == self.pool_token.value());
        avm_sdk::assert(a_asset == self.asset_a.value());
        avm_sdk::assert(b_asset == self.asset_b.value());
        avm_sdk::assert(a_xfer.sender() == tx::sender());
        avm_sdk::assert(b_xfer.sender() == tx::sender());

        avm_sdk::assert(a_xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(a_xfer.xfer_asset() == self.asset_a.value());
        avm_sdk::assert(a_xfer.asset_amount() > 0);

        avm_sdk::assert(b_xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(b_xfer.xfer_asset() == self.asset_b.value());
        avm_sdk::assert(b_xfer.asset_amount() > 0);

        let to_mint = tokens_to_mint(
            self.current_pool_balance(),
            self.current_a_balance(),
            self.current_b_balance(),
            a_xfer.asset_amount(),
            b_xfer.asset_amount(),
        );
        avm_sdk::assert(to_mint > 0);

        do_asset_transfer(tx::sender(), self.pool_token.value(), to_mint);
        self.update_ratio();
    }

    #[avm_sdk::method(
        resource_encoding = "index",
        default_args(pool_asset = "pool_token", a_asset = "asset_a", b_asset = "asset_b")
    )]
    pub fn burn(
        &mut self,
        pool_xfer: gtxn::AssetTransferTransaction,
        pool_asset: AssetId,
        a_asset: AssetId,
        b_asset: AssetId,
    ) {
        self.check_bootstrapped();

        avm_sdk::assert(pool_asset == self.pool_token.value());
        avm_sdk::assert(a_asset == self.asset_a.value());
        avm_sdk::assert(b_asset == self.asset_b.value());

        avm_sdk::assert(pool_xfer.asset_receiver() == global::current_application_address());
        avm_sdk::assert(pool_xfer.asset_amount() > 0);
        avm_sdk::assert(pool_xfer.xfer_asset() == self.pool_token.value());
        avm_sdk::assert(pool_xfer.sender() == tx::sender());

        let pool_balance = self.current_pool_balance();
        let a_amt = tokens_to_burn(pool_balance, self.current_a_balance(), pool_xfer.asset_amount());
        let b_amt = tokens_to_burn(pool_balance, self.current_b_balance(), pool_xfer.asset_amount());

        do_asset_transfer(tx::sender(), self.asset_a.value(), a_amt);
        do_asset_transfer(tx::sender(), self.asset_b.value(), b_amt);
        self.update_ratio();
    }

    #[avm_sdk::method(
        resource_encoding = "index",
        default_args(a_asset = "asset_a", b_asset = "asset_b")
    )]
    pub fn swap(
        &mut self,
        swap_xfer: gtxn::AssetTransferTransaction,
        a_asset: AssetId,
        b_asset: AssetId,
    ) {
        self.check_bootstrapped();

        avm_sdk::assert(a_asset == self.asset_a.value());
        avm_sdk::assert(b_asset == self.asset_b.value());
        avm_sdk::assert(swap_xfer.asset_amount() > 0);
        avm_sdk::assert(swap_xfer.sender() == tx::sender());

        let xfer_asset = swap_xfer.xfer_asset();
        let (in_supply, out_supply, out_asset) = if xfer_asset == self.asset_a.value() {
            (
                self.current_b_balance(),
                self.current_a_balance(),
                self.asset_a.value(),
            )
        } else if xfer_asset == self.asset_b.value() {
            (
                self.current_a_balance(),
                self.current_b_balance(),
                self.asset_b.value(),
            )
        } else {
            avm_sdk::abort()
        };

        let to_swap = tokens_to_swap(swap_xfer.asset_amount(), in_supply, out_supply);
        avm_sdk::assert(to_swap > 0);

        do_asset_transfer(tx::sender(), out_asset, to_swap);
        self.update_ratio();
    }

    fn check_bootstrapped(&self) {
        avm_sdk::assert(self.pool_token.value().0 != 0);
    }

    fn update_ratio(&mut self) {
        let a_balance = self.current_a_balance();
        let b_balance = self.current_b_balance();
        self.ratio.set(a_balance * SCALE / b_balance);
    }

    fn check_is_governor(&self) {
        avm_sdk::assert(tx::sender() == self.governor.value());
    }

    fn create_pool_token(&self) -> AssetId {
        let name = Bytes::from_slice(b"DPT-")
            .concat(self.asset_a.value().unit_name())
            .concat(Bytes::from_slice(b"-"))
            .concat(self.asset_b.value().unit_name());
        itxn::begin();
        itxn::field_type_enum(TxnType::AssetConfig);
        itxn::field_config_asset_name(name);
        itxn::field_config_asset_unit_name(Bytes::from_slice(b"dbt"));
        itxn::field_config_asset_total(TOTAL_SUPPLY);
        itxn::field_config_asset_decimals(3);
        itxn::field_config_asset_manager(global::current_application_address());
        itxn::field_config_asset_reserve(global::current_application_address());
        itxn::field_fee(0);
        itxn::submit();
        itxn::created_asset_id()
    }

    fn do_opt_in(&self, asset: AssetId) {
        do_asset_transfer(global::current_application_address(), asset, 0);
    }

    fn current_pool_balance(&self) -> u64 {
        self.pool_token
            .value()
            .balance(global::current_application_address())
    }

    fn current_a_balance(&self) -> u64 {
        self.asset_a
            .value()
            .balance(global::current_application_address())
    }

    fn current_b_balance(&self) -> u64 {
        self.asset_b
            .value()
            .balance(global::current_application_address())
    }
}

fn tokens_to_mint(
    pool_balance: u64,
    a_balance: u64,
    b_balance: u64,
    a_amount: u64,
    b_amount: u64,
) -> u64 {
    let is_initial_mint = a_balance == a_amount && b_balance == b_amount;
    if is_initial_mint {
        return ops::sqrt(a_amount * b_amount) - SCALE;
    }
    let issued = TOTAL_SUPPLY - pool_balance;
    let a_ratio = SCALE * a_amount / (a_balance - a_amount);
    let b_ratio = SCALE * b_amount / (b_balance - b_amount);
    if a_ratio < b_ratio {
        a_ratio * issued / SCALE
    } else {
        b_ratio * issued / SCALE
    }
}

fn tokens_to_burn(pool_balance: u64, supply: u64, amount: u64) -> u64 {
    let issued = TOTAL_SUPPLY - pool_balance - amount;
    supply * amount / issued
}

fn tokens_to_swap(in_amount: u64, in_supply: u64, out_supply: u64) -> u64 {
    let in_total = SCALE * (in_supply - in_amount) + (in_amount * FACTOR);
    let out_total = in_amount * FACTOR * out_supply;
    out_total / in_total
}

fn do_asset_transfer(receiver: Address, asset: AssetId, amount: u64) {
    itxn::begin();
    itxn::field_type_enum(TxnType::AssetTransfer);
    itxn::field_xfer_asset(asset);
    itxn::field_asset_amount(amount);
    itxn::field_asset_receiver(receiver);
    itxn::field_fee(0);
    itxn::submit();
}
