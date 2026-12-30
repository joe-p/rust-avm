//! Port of Akita's `PayPlugin` (`arc58/plugins/pay/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4;
use puya_sdk::crypto;
use puya_sdk::gtxn::{ApplicationCallTransaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Array, Arc4Codec, BigUInt, Bytes, FixedBytes, GlobalState, String, TxnType,
    assert, ensure_budget, global, intrinsics, itxn, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const PAY_POLICY_FORMAT_MERKLE: u64 = 1;
const MAX_LIST_POLICY_BYTES: u64 = 1016;
const PAY_POLICY_BYTES: u64 = 65;
const MAX_LIST_URI_BYTES: u64 = 256;
const LIST_ENTRY_BUDGET: u64 = 16;
const PROOF_STEP_BUDGET: u64 = 50;
const GRANT_POLICY_HEADER_BYTES: u64 = 8;

pub type PayParams = (Address, u64, u64);
pub type Proof = Array<FixedBytes<32>>;
pub type PayProof = (Proof, Proof);

struct GrantContext {
    key: PluginKey,
    start: u64,
    #[allow(dead_code)]
    ty: u64,
}

struct Limits {
    limited: bool,
    merkle: bool,
    body: Bytes,
}

#[puya_sdk::contract(name = "PayPlugin", avm_version = "13", autosalt = "false")]
pub struct PayPlugin {
    registry: GlobalState<AppId>,
    #[state(name = "policyFormat")]
    policy_format: GlobalState<u64>,
}

#[puya_sdk::contract(name = "PayPlugin")]
impl PayPlugin {
    #[puya_sdk::method(create = "require")]
    pub fn create(&self, registry: AppId) {
        puya_sdk::logged_assert!(registry.0 > 0, "errMreg");
        self.registry.set(registry);
        self.policy_format.set(PAY_POLICY_FORMAT_MERKLE);
    }

    fn opened_as_admin(&self, wallet: AppId, key: PluginKey) -> bool {
        if key.caller != wallet.address() || key.escrow.len() != 0 {
            return false;
        }
        let index = get_rekey_index(wallet);
        if index >= tx::group_index() {
            return false;
        }
        let rekey = ApplicationCallTransaction::from_group_index(index);
        rekey.app_id() == wallet
            && rekey.app_args(0) == Bytes::from_slice(SEL_REKEY_TO_PLUGIN)
            && intrinsics::btoi(rekey.app_args(1)) == global::current_application_id().0
            && intrinsics::btoi(rekey.app_args(2)) == CALLER_TYPE_ADMIN
    }

    fn grant(&self, wallet: AppId) -> GrantContext {
        let index = get_rekey_index(wallet);
        puya_sdk::logged_assert!(index < tx::group_index(), "errGctx");
        let rekey = ApplicationCallTransaction::from_group_index(index);
        puya_sdk::logged_assert!(
            rekey.app_id() == wallet
                && rekey.app_args(0) == Bytes::from_slice(SEL_REKEY_TO_PLUGIN)
                && intrinsics::btoi(rekey.app_args(1)) == global::current_application_id().0,
            "errGctx"
        );
        let (value, exists) = intrinsics::app_global_get_ex_bytes(
            wallet.0,
            Bytes::from_slice(CURRENT_PLUGIN_KEY),
        );
        puya_sdk::logged_assert!(exists, "errGctx");
        let key = arc4::decode::<PluginKey>(value);
        puya_sdk::logged_assert!(
            key.plugin == global::current_application_id().0,
            "errGctx"
        );
        let sender = get_spending_account(wallet);
        puya_sdk::logged_assert!(
            sender.auth_address() == global::current_application_address(),
            "errGctx"
        );
        let start = grant_start(wallet, key.plugin, key.caller, key.escrow);
        puya_sdk::logged_assert!(start != 0, "errGctx");
        GrantContext {
            key,
            start,
            ty: intrinsics::btoi(rekey.app_args(2)),
        }
    }

    fn limits(&self, wallet: AppId) -> Limits {
        let none = Limits {
            limited: false,
            merkle: false,
            body: Bytes::empty(),
        };
        let (current, open) = intrinsics::app_global_get_ex_bytes(
            wallet.0,
            Bytes::from_slice(CURRENT_PLUGIN_KEY),
        );
        if !open {
            return none;
        }
        let key = arc4::decode::<PluginKey>(current);
        if key.plugin != global::current_application_id().0 {
            return none;
        }
        if self.opened_as_admin(wallet, key) {
            return none;
        }

        let record = read_meta_record(
            self.registry.value(),
            policy_owner(wallet),
            policy_record_key(key.plugin, key.caller, key.escrow),
        );
        if !record.exists {
            let mut ok = key.caller != Address::zero();
            if !ok {
                ok = grant_info(wallet, key.plugin, key.caller, key.escrow).useExecutionKey;
            }
            puya_sdk::logged_assert!(ok, "errGpms");
            return none;
        }
        let grant = self.grant(wallet);
        puya_sdk::logged_assert!(record.data.len() >= GRANT_POLICY_HEADER_BYTES, "errGpms");
        puya_sdk::logged_assert!(
            record.data.extract_u64(0) == grant.start,
            "errGpst"
        );
        let body = record
            .data
            .slice_clamped(GRANT_POLICY_HEADER_BYTES, record.data.len());
        let merkle = body.get_byte(0) as u64 == PAY_POLICY_FORMAT_MERKLE;
        Limits {
            limited: true,
            merkle,
            body,
        }
    }

    fn lists_receiver(&self, body: Bytes, receiver: Bytes) -> bool {
        let count = body.extract_u16(4) as u64;
        let mut i: u64 = 0;
        while i < count {
            if body.extract(6 + i * 32, 32) == receiver {
                return true;
            }
            i += 1;
        }
        false
    }

    fn lists_asset(&self, body: Bytes, asset: u64) -> bool {
        let assets_at = body.extract_u16(2) as u64;
        let count = body.extract_u16(assets_at) as u64;
        let mut i: u64 = 0;
        while i < count {
            if body.extract_u64(assets_at + 2 + i * 8) == asset {
                return true;
            }
            i += 1;
        }
        false
    }

    fn hash_pair(&self, a: Bytes, b: Bytes) -> Bytes {
        if BigUInt::from_bytes(a) > BigUInt::from_bytes(b) {
            crypto::sha256(b.concat(a))
        } else {
            crypto::sha256(a.concat(b))
        }
    }

    fn included(&self, value: Bytes, proof: Proof, root: FixedBytes<32>) -> bool {
        let mut hash = crypto::sha256(crypto::sha256(value));
        let mut i: u64 = 0;
        while i < proof.len() {
            hash = self.hash_pair(proof.get(i).as_bytes(), hash);
            i += 1;
        }
        hash == root.as_bytes()
    }

    #[puya_sdk::method]
    pub fn pay(&self, wallet: AppId, rekeyBack: bool, payments: Array<PayParams>) {
        self.send(wallet, rekeyBack, payments, Array::<PayProof>::new());
    }

    #[puya_sdk::method]
    pub fn payWithProofs(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        payments: Array<PayParams>,
        proofs: Array<PayProof>,
    ) {
        self.send(wallet, rekeyBack, payments, proofs);
    }

    fn send(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        payments: Array<PayParams>,
        proofs: Array<PayProof>,
    ) {
        let lim = self.limits(wallet);
        let sender = get_controlled_spending_account(wallet);
        let mut i: u64 = 0;
        while i < payments.len() {
            let (receiver, asset, amount) = payments.get(i);

            if lim.limited && !lim.merkle {
                ensure_budget((lim.body.len() / 8) * LIST_ENTRY_BUDGET);
                puya_sdk::logged_assert!(
                    self.lists_receiver(lim.body, receiver.as_bytes()),
                    "errPpnr"
                );
                puya_sdk::logged_assert!(self.lists_asset(lim.body, asset), "errPpna");
            } else if lim.limited {
                let policy_recipients =
                    FixedBytes::<32>::from_bytes(lim.body.slice_clamped(1, 33));
                let policy_assets = FixedBytes::<32>::from_bytes(lim.body.slice_clamped(33, 65));
                let mut recipient_proof = Array::<FixedBytes<32>>::new();
                let mut asset_proof = Array::<FixedBytes<32>>::new();
                if proofs.len() > 0 {
                    puya_sdk::logged_assert!(proofs.len() == payments.len(), "errPppc");
                    let proof = proofs.get(i);
                    recipient_proof = proof.0;
                    asset_proof = proof.1;
                }
                ensure_budget((recipient_proof.len() + asset_proof.len() + 4) * PROOF_STEP_BUDGET);
                puya_sdk::logged_assert!(
                    self.included(receiver.as_bytes(), recipient_proof, policy_recipients),
                    "errPpnr"
                );
                puya_sdk::logged_assert!(
                    self.included(intrinsics::itob(asset), asset_proof, policy_assets),
                    "errPpna"
                );
            }

            let rekey_to = if i < payments.len() - 1 {
                Address::zero()
            } else {
                rekey_address(rekeyBack, wallet)
            };
            if asset == 0 {
                itxn::begin();
                itxn::field_type_enum(TxnType::Payment);
                itxn::field_sender(sender);
                itxn::field_receiver(receiver);
                itxn::field_amount(amount);
                itxn::field_rekey_to(rekey_to);
                itxn::field_fee(0);
                itxn::submit();
            } else {
                itxn::begin();
                itxn::field_type_enum(TxnType::AssetTransfer);
                itxn::field_sender(sender);
                itxn::field_asset_receiver(receiver);
                itxn::field_asset_amount(amount);
                itxn::field_xfer_asset(puya_sdk::AssetId(asset));
                itxn::field_rekey_to(rekey_to);
                itxn::field_fee(0);
                itxn::submit();
            }
            i += 1;
        }
    }

    #[puya_sdk::method(readonly)]
    pub fn validatePolicy(&self, body: Bytes) {
        puya_sdk::logged_assert!(body.len() > 0, "errPpen");
        if body.get_byte(0) as u64 != PAY_POLICY_FORMAT_MERKLE {
            self.validate_list_policy(body);
            return;
        }
        puya_sdk::logged_assert!(
            body.len() >= PAY_POLICY_BYTES
                && body.len() <= PAY_POLICY_BYTES + MAX_LIST_URI_BYTES
                && body.get_byte(0) as u64 == PAY_POLICY_FORMAT_MERKLE,
            "errPpen"
        );
        puya_sdk::logged_assert!(
            body.slice_clamped(1, 33) != Bytes::bzero(32),
            "errPprc"
        );
        puya_sdk::logged_assert!(
            body.slice_clamped(33, 65) != Bytes::bzero(32),
            "errPpas"
        );
    }

    fn validate_list_policy(&self, body: Bytes) {
        puya_sdk::logged_assert!(
            body.len() >= 8 && body.len() <= MAX_LIST_POLICY_BYTES,
            "errPpen"
        );
        let recipient_count = body.extract_u16(4) as u64;
        let assets_at: u64 = 6 + recipient_count * 32;
        puya_sdk::logged_assert!(
            body.extract_u16(0) as u64 == 4 && body.extract_u16(2) as u64 == assets_at,
            "errPpen"
        );
        puya_sdk::logged_assert!(body.len() >= assets_at + 2, "errPpen");
        let asset_count = body.extract_u16(assets_at) as u64;
        puya_sdk::logged_assert!(
            body.len() == assets_at + 2 + asset_count * 8,
            "errPpen"
        );
        puya_sdk::logged_assert!(recipient_count > 0, "errPprc");
        puya_sdk::logged_assert!(asset_count > 0, "errPpas");
        let mut i: u64 = 1;
        while i < recipient_count {
            puya_sdk::logged_assert!(
                BigUInt::from_bytes(body.extract(6 + i * 32, 32))
                    > BigUInt::from_bytes(body.extract(6 + (i - 1) * 32, 32)),
                "errPprc"
            );
            i += 1;
        }
        let mut i: u64 = 1;
        while i < asset_count {
            puya_sdk::logged_assert!(
                body.extract_u64(assets_at + 2 + i * 8)
                    > body.extract_u64(assets_at + 2 + (i - 1) * 8),
                "errPpas"
            );
            i += 1;
        }
    }
}
