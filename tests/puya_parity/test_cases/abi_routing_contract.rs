#![no_std]

use avm_sdk::arc4::{Address, Byte, UInt8, UInt64};
use avm_sdk::gtxn::PaymentTxn;
use avm_sdk::{
    AppId, AssetId, Bytes, GlobalState, LocalState, StaticArray, String, bare, contract, global,
    init, itxn, method, tx,
};

#[contract]
pub struct Reference {
    pub asa: GlobalState<AssetId>,
    pub an_int: GlobalState<u64>,
    pub some_bytes: GlobalState<StaticArray<Byte, 3>>,
    pub creator: GlobalState<Address>,
    pub app: GlobalState<AppId>,
    pub local_bytes: LocalState<Bytes>,
    pub local_uint: LocalState<u64>,
}

#[contract]
impl Reference {
    #[init]
    pub fn init(&mut self) {
        self.asa.set(AssetId(123));
        self.an_int.set(2);
        self.some_bytes.set(StaticArray::from((
            Byte::from_u64(7),
            Byte::from_u64(8),
            Byte::from_u64(9),
        )));
        self.creator.set(tx::sender());
        self.app.set(AppId(123));
        let sig1 = Bytes::from_slice(avm_sdk::selector!("get(uint64,byte[])byte[]"));
        avm_sdk::assert(!sig1.is_empty());
        avm_sdk::assert(
            Bytes::from_slice(avm_sdk::selector!("opt_in(uint64,byte[])void"))
                == Bytes::from_slice(avm_sdk::selector!("opt_in(uint64,byte[])void")),
        );
    }

    #[method]
    pub fn noop_with_uint64(&self, a: UInt64) -> UInt8 {
        UInt8::from_u64(a.as_u64())
    }

    #[method(allow_actions = ["OptIn"])]
    pub fn opt_in(&self, uint: u64, bites: Bytes) {
        self.local_uint.set(tx::sender(), uint);
        self.local_bytes.set(tx::sender(), bites);
    }

    #[method(
        name = "all_the_things",
        allow_actions = ["NoOp", "OptIn", "CloseOut", "UpdateApplication", "DeleteApplication"],
        create = "allow",
        readonly = true
    )]
    pub fn full_abi_config(&self, a: UInt64) -> UInt8 {
        UInt8::from_u64(a.as_u64())
    }

    #[method(
        allow_actions = ["NoOp", "CloseOut", "DeleteApplication"],
        create = "disallow",
        readonly = true
    )]
    pub fn mixed_oca(&self, a: UInt64) -> UInt8 {
        UInt8::from_u64(a.as_u64())
    }

    #[bare(
        allow_actions = ["NoOp", "OptIn", "CloseOut", "UpdateApplication", "DeleteApplication"],
        create = "require"
    )]
    pub fn bare_abi_config(&self) {
        avm_sdk::log(Bytes::from_str("Hello World"));
    }

    #[method]
    pub fn opt_into_asset(&self, asset: AssetId) {
        avm_sdk::assert(tx::sender() == self.creator.get());
        avm_sdk::assert(self.asa.get().0 == 0);
        self.asa.set(asset);
        itxn::asset_transfer(asset, global::current_application_address(), 0);
    }

    #[method]
    pub fn with_transactions(
        &self,
        asset: AssetId,
        an_int: UInt64,
        pay: PaymentTxn,
        another_int: UInt64,
    ) {
        avm_sdk::assert(self.asa.get() == asset);
        avm_sdk::assert(an_int.as_u64() == 1);
        avm_sdk::assert(pay.receiver() == global::current_application_address());
        avm_sdk::assert(another_int.as_u64() == 2);
    }

    #[method]
    pub fn compare_assets(&self, asset_a: AssetId, asset_b: AssetId) {
        avm_sdk::assert(asset_a == asset_b);
    }

    #[method(readonly = true)]
    pub fn get_address(&self) -> Address {
        self.creator.get()
    }

    #[method(readonly = true)]
    pub fn get_asset(&self) -> UInt64 {
        UInt64::from_u64(self.asa.get().0)
    }

    #[method(name = "get_application", readonly = true)]
    pub fn get_app(&self) -> AppId {
        self.app.get()
    }

    #[method(name = "get_an_int", readonly = true)]
    pub fn get_a_int(&self) -> u64 {
        self.an_int.get()
    }

    #[method(default_args(
        a = "global:an_int",
        b = "global:some_bytes",
        c = "local:local_uint",
        d = "local:local_bytes",
        e = "method:get_address",
        f = "method:get_asset",
        g = "method:get_application",
        h = "method:get_an_int",
        i = "literal:123",
        j = "literal:abc"
    ))]
    #[allow(clippy::too_many_arguments)]
    pub fn method_with_default_args(
        &self,
        a: u64,
        b: StaticArray<Byte, 3>,
        c: u64,
        d: Bytes,
        e: Address,
        f: UInt64,
        g: AppId,
        h: u64,
        i: u32,
        j: String,
    ) {
        avm_sdk::assert(a == self.an_int.get());
        avm_sdk::assert(b == self.some_bytes.get());
        avm_sdk::assert(c == self.local_uint.get(tx::sender()));
        avm_sdk::assert(d == self.local_bytes.get(tx::sender()));
        avm_sdk::assert(e == self.creator.get());
        avm_sdk::assert(f.as_u64() == self.asa.get().0);
        avm_sdk::assert(g == self.app.get());
        avm_sdk::assert(h == self.an_int.get());
        avm_sdk::assert(i == 123);
        avm_sdk::assert(j == String::from_str("abc"));
    }

    #[method]
    #[allow(clippy::too_many_arguments)]
    pub fn method_with_15_args(
        &self,
        a1: u64,
        a2: u64,
        a3: u64,
        a4: u64,
        a5: u64,
        a6: u64,
        a7: u64,
        a8: u64,
        a9: u64,
        a10: u64,
        a11: u64,
        a12: u64,
        a13: u64,
        a14: u64,
        fifteen: Bytes,
    ) -> Bytes {
        avm_sdk::assert(
            a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + a10 + a11 + a12 + a13 + a14 > 0,
        );
        fifteen
    }

    #[method]
    #[allow(clippy::too_many_arguments)]
    pub fn method_with_more_than_15_args(
        &self,
        a1: u64,
        a2: u64,
        a3: u64,
        a4: u64,
        a5: u64,
        a6: u64,
        a7: u64,
        a8: u64,
        a9: u64,
        a10: u64,
        a11: u64,
        a12: u64,
        a13: u64,
        a14: u64,
        pay1: PaymentTxn,
        a15: Bytes,
        a16: u64,
        a17: u64,
        a18: u64,
        a19: u64,
        a20: u64,
        a21: AssetId,
        pay2: PaymentTxn,
        a22: u64,
        a23: u64,
        a24: Bytes,
    ) -> Bytes {
        avm_sdk::assert(pay1.amount() > 0 && pay2.amount() > 0);
        avm_sdk::assert(a21 == self.asa.get());
        avm_sdk::assert(
            a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + a10 + a11 + a12 + a13 + a14
                + a16 + a17 + a18 + a19 + a20 + a22 + a23
                > 0,
        );
        a15.concat(a24)
    }

    #[method]
    pub fn hello_with_algopy_string(&self, name: String) -> String {
        String::from_str("Hello ") + name + String::from_str("!")
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}
