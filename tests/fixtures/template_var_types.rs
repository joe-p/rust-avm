//! Phase 3 fixture: typed template-variable capture for concrete Rust source types
//! (`Address`, `String`, `u64`, `bool`, `AppId`, `AssetId`, `FixedBytes<N>`, `Bytes`,
//! `BigUInt`, ARC-4 structs/tuples) while preserving raw legacy intrinsic compatibility.
#![no_std]

use puya_sdk::{
    Address, AppId, AssetId, BigUInt, Bytes, FixedBytes, String, arc4_struct, template_var,
    template_var_arc4, template_var_raw,
};

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[arc4_struct]
#[derive(Copy, Clone)]
pub struct Pair {
    pub a: u64,
    pub b: u64,
}

#[puya_macros::contract]
pub struct TemplateVarTypes;

#[puya_macros::contract]
impl TemplateVarTypes {
    #[puya_macros::method]
    pub fn combine(&self) -> u64 {
        let addr: Address = template_var::<Address>("CALLER");
        let text: String = template_var::<String>("GREETING");
        let raw_text: String = template_var_raw::<String>("PRFX_GREETING");
        let count = template_var::<u64>("COUNT");
        let flag = template_var::<bool>("FLAG");
        let app = template_var::<AppId>("APP");
        let asset = template_var::<AssetId>("ASSET");
        let fixed: FixedBytes<32> = template_var::<FixedBytes<32>>("DIGEST");
        let raw: Bytes = template_var::<Bytes>("RAW");
        let big: BigUInt = template_var::<BigUInt>("BIG");
        let pair = template_var_arc4::<Pair>("PAIR");
        let tup = template_var_arc4::<(u64, u64)>("TUPLE");
        // Legacy untyped intrinsics remain supported and fall back to AVM slot labels.
        let legacy_int = puya_sdk::intrinsics::template_var_u64("LEGACY_INT");
        let legacy_bytes = puya_sdk::intrinsics::template_var_bytes("LEGACY_BYTES");

        addr.as_bytes().len()
            + text.len()
            + raw_text.len()
            + count
            + flag as u64
            + app.id()
            + asset.id()
            + fixed.as_bytes().len()
            + raw.len()
            + big.as_bytes().len()
            + pair.a
            + pair.b
            + tup.0
            + tup.1
            + legacy_int
            + legacy_bytes.len()
    }
}
