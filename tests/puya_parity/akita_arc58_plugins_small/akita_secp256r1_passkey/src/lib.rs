//! Port of Akita's `Secp256r1Passkey` logic sig (`arc58/keys/secp256r1_passkey.algo.ts`).

#![no_std]

use puya_sdk::{Bytes, assert, crypto, global, lsig, template_var, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const PASSKEY_RPID_HASH_LENGTH: u64 = 32;
const PASSKEY_FLAGS_OFFSET: u64 = 32;
const PASSKEY_REQUIRED_FLAGS: u64 = 5;

#[puya_sdk::logicsig]
pub fn secp256r1_passkey() -> bool {
    let x = template_var::<Bytes>("X");
    let y = template_var::<Bytes>("Y");
    let rpid_hash = template_var::<Bytes>("RPID_HASH");

    let auth_data = lsig::arg(0);
    let cd_one = lsig::arg(1);
    let cd_two = lsig::arg(2);
    let cd_three = lsig::arg(3);
    let sig_r = lsig::arg(4);
    let sig_s = lsig::arg(5);
    assert(sig_r.len() == 32);
    assert(sig_s.len() == 32);

    assert(auth_data.slice_clamped(0, PASSKEY_RPID_HASH_LENGTH) == rpid_hash);
    assert(
        (auth_data.get_byte(PASSKEY_FLAGS_OFFSET) as u64 & PASSKEY_REQUIRED_FLAGS)
            == PASSKEY_REQUIRED_FLAGS,
    );

    let h = crypto::sha256(
        auth_data.concat(crypto::sha256(
            cd_one.concat(cd_two).concat(cd_three),
        )),
    );

    let expected_challenge = cd_two.base64_decode_url();
    if global::group_size() > 1 {
        assert(group_id() == expected_challenge);
    } else {
        assert(tx::tx_id() == expected_challenge);
    }

    crypto::ecdsa_verify_secp256r1(h, sig_r, sig_s, x, y)
}
