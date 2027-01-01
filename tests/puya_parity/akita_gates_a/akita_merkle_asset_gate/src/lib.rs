//! Port of Akita `MerkleAssetGate` (`gates/sub-gates/merkle-asset/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, AssetId, BoxMap, Bytes, FixedBytes, String, arc4, crypto, global,
    intrinsics, logged_assert,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const MinRegisterArgsLength: u64 = 35;
const MinCheckArgsLength: u64 = 12;

#[puya_sdk::contract(
    name = "MerkleAssetGate",
)]
#[allow(non_snake_case)]
pub struct MerkleAssetGate {
    #[state(key_prefix = "")]
    registry: BoxMap<u64, MerkleAssetGateRegistryInfo>,
}

impl AkitaBaseState for MerkleAssetGate {}
impl GateBaseState for MerkleAssetGate {}

#[puya_sdk::contract(
    name = "MerkleAssetGate",
)]
#[allow(non_snake_case)]
impl MerkleAssetGate {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.registry_cursor().set(1);
        self.registration_shape().set(String::from_str("(address,string)"));
        self.check_shape().set(String::from_str("(uint64,byte[32][])"));
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
    }

    #[puya_sdk::method(name = "cost")]
    pub fn cost(&self, args: Bytes) -> u64 {
        logged_assert!(args.len() >= MinRegisterArgsLength, "errIarg");
        MinMetaMerkleRegistryMBR + (BoxCostPerBox * (args.len() - 32))
    }

    #[puya_sdk::method(name = "register")]
    pub fn register(&self, mbrPayment: PaymentTransaction, args: Bytes) -> u64 {
        logged_assert!(args.len() >= MinRegisterArgsLength, "errIarg");
        logged_assert!(
            mbrPayment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(mbrPayment.amount() == self.cost(args), "errIpay");

        let id = self.new_registry_id();
        puya_sdk::assert(args.len() >= 34);
        puya_sdk::assert(args.extract_u16(32) as u64 == 34);
        let tail_len = args.len() - 34;
        puya_sdk::assert(args.extract_u16(34) as u64 + 2 == tail_len);
        let key = self.registry.box_key(id);
        let _ = intrinsics::box_del(key);
        intrinsics::box_put(key, args);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, registryID: u64, args: Bytes) -> bool {
        logged_assert!(args.len() >= MinCheckArgsLength, "errIarg");
        let params = arc4::decode::<MerkleAssetGateCheckParams>(args);

        let (holdings, opted_in) =
            intrinsics::asset_holding_balance(caller, AssetId(params.asset));
        if !opted_in || holdings == 0 {
            return false;
        }

        let info = self.registry.get(registryID);
        let leaf = FixedBytes::<32>::from_bytes_unchecked(crypto::sha256(crypto::sha256(
            Bytes::from_u64(params.asset),
        )));
        let meta = akita_app_list_meta_merkles_id(self.akita_dao().value());
        AbiCall::new(AppId(meta), META_VERIFY_SELECTOR())
            .args((
                info.creator,
                info.name,
                leaf,
                params.proof,
                MerkleTreeTypeCollection,
            ))
            .submit_ret()
    }

    #[puya_sdk::method(name = "getRegistrationShape")]
    pub fn get_registration_shape(
        &self,
        shape: MerkleAssetGateRegistryInfo,
    ) -> MerkleAssetGateRegistryInfo {
        shape
    }

    #[puya_sdk::method(name = "getCheckShape")]
    pub fn get_check_shape(&self, shape: MerkleAssetGateCheckParams) -> MerkleAssetGateCheckParams {
        shape
    }

    #[puya_sdk::method(name = "getEntry", readonly)]
    pub fn get_entry(&self, registryID: u64) -> Bytes {
        let (raw, exists) = intrinsics::box_get(self.registry.box_key(registryID));
        puya_sdk::assert(exists);
        raw
    }
}

impl GateBase for MerkleAssetGate {}
