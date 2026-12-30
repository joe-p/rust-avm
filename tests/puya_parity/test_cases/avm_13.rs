#![no_std]

use puya_sdk::{app_box, app_params, assert, block, contract, crypto, global, method, Bytes};

#[contract(avm_version = 13)]
pub struct Contract;

#[contract]
impl Contract {
    #[method]
    pub fn test_new_ops(&self) {
        assert(crypto::sha512(Bytes::empty()) != crypto::sha512(Bytes::from_str("a")));
    }

    #[method]
    pub fn test_poseidon2(&self) {
        let scalar = Bytes::bzero(32);
        let bn = crypto::poseidon2_bn254t2(scalar);
        let bls = crypto::poseidon2_bls12_381t2(scalar);
        assert(bn.len() == 32);
        assert(bls.len() == 32);
        assert(bn != bls);
    }

    #[method]
    pub fn test_app_params(&self) {
        let app = global::current_application_id();
        let (sponsor, exists) = app.size_sponsor_maybe();
        assert(exists);
        assert(sponsor == global::zero_address());
        let (fbr, exists) = app.foreign_box_reads_maybe();
        assert(exists);
        assert(!fbr);
        let (fba, exists) = app.family_box_access_maybe();
        assert(exists);
        assert(!fba);

        app_params::set_foreign_box_reads(true);
        app_params::set_family_box_access(true);

        let (fbr, exists) = app.foreign_box_reads_maybe();
        assert(exists);
        assert(fbr);
        let (fba, exists) = app.family_box_access_maybe();
        assert(exists);
        assert(fba);
    }

    #[method]
    pub fn test_app_box_ops(&self) {
        let app = global::current_application_id();
        let name = Bytes::from_str("bx");
        assert(app_box::create(app, name, 8));
        app_box::put(app, name, Bytes::bzero(8));
        let (value, exists) = app_box::get(app, name);
        assert(exists);
        assert(value == Bytes::bzero(8));
        app_box::replace(app, name, 0, Bytes::from_slice(&[0xff]));
        assert(app_box::extract(app, name, 0, 1) == Bytes::from_slice(&[0xff]));
        app_box::splice(app, name, 1, 3, Bytes::from_str("abc"));
        app_box::resize(app, name, 4);
        let (length, exists) = app_box::len(app, name);
        assert(exists);
        assert(length == 4);
        assert(app_box::delete(app, name));
    }

    #[method]
    pub fn test_block(&self) {
        let branch512 = block::branch512(0);
        let sha512_256_commitment = block::sha512_256_txn_commitment(0);
        let sha256_commitment = block::sha256_txn_commitment(0);
        let sha512_commitment = block::sha512_txn_commitment(0);
        assert(branch512 != sha512_commitment);
        assert(sha512_256_commitment != sha256_commitment);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
