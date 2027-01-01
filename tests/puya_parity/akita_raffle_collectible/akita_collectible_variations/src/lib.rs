//! Port of Akita's `CollectibleVariations`
//! (`tests/references/akita-sc/.../collectible-variations/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use puya_sdk::arc4::{self, AbiCall, AbiPayment, InnerTxnFee};
use puya_sdk::gtxn::{PaymentTxn, Transaction, TransactionBase};
use puya_sdk::{
    Address, AppId, Arc4Codec, AssetId, Bytes, FixedBytes, Array, GlobalState, String, TxnType,
    assert, global, intrinsics, itxn, log, logged_assert, logged_err, ops, selector, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const ARC4_RETURN_PREFIX_BYTES: [u8; 4] = [0x15, 0x1f, 0x7c, 0x75];
const DEPOSIT_LOG_PREFIX: &[u8] = b"cv:deposit:";

#[derive(Copy, Clone)]
struct AssetFacts {
    exists: bool,
    creator: Address,
    manager: Address,
    clawback: Address,
    total: u64,
    decimals: u64,
}

#[derive(Copy, Clone)]
struct Policy {
    value: Bytes,
    name: Bytes,
}

#[derive(Copy, Clone)]
struct MetaFlow {
    paid: u64,
    refunded: u64,
}

#[puya_sdk::contract(
    name = "CollectibleVariations",
    avm_version = "13",
)]
pub struct CollectibleVariations {
    #[state(key = "r")]
    revision: GlobalState<u64>,
    #[state(key = "a", name = "metaApp")]
    meta_app: GlobalState<u64>,
    #[state(key = "t", name = "metaTreeType")]
    meta_tree_type: GlobalState<u64>,
}

#[puya_sdk::contract(name = "CollectibleVariations")]
impl CollectibleVariations {
    #[puya_sdk::init]
    pub fn init(&mut self) {
        self.revision.set(0);
    }

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, metaApp: u64, metaTreeType: u64) {
        logged_assert!(metaApp != 0 && metaTreeType != 0, "errCvBa");
        self.meta_app.set(metaApp);
        self.meta_tree_type.set(metaTreeType);
        puya_sdk::app_params::set_foreign_box_reads(true);
    }

    #[puya_sdk::method(events = ["VariationWritten"])]
    pub fn writeVariation(
        &self,
        asset: u64,
        controllingApp: u64,
        slot: Bytes,
        holder: Address,
        kind: u8,
        sub: u8,
        lock: bool,
        flat: Bytes,
        body: Bytes,
        ifRevision: u64,
        proof: Array<FixedBytes<32>>,
    ) -> WriteResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let holderScope = holder != global::zero_address();
        let header: u64 = if holderScope { CV_V_FLAT_HOLDER } else { CV_V_FLAT_COLLECTIBLE };
        let needsFlat = kind as u64 == CV_KIND_IMAGE || kind as u64 == CV_KIND_RENDER_BUNDLE;
        logged_assert!(
            kind != 0
                && slot.len() >= 1
                && slot.len() <= CV_MAX_SLOT_BYTES
                && proof.len() <= CV_MAX_PROOF_LEVELS
                && (!needsFlat || flat.len() > 0),
            "errCvBa"
        );
        logged_assert!(
            flat.len() <= CV_MAX_FLAT_BYTES
                && header + flat.len() + body.len() <= CV_MAX_VALUE_BYTES,
            "errCvTl"
        );

        let mut flags: u64 = if holderScope { CV_FLAG_HOLDER_SCOPE } else { 0 };
        if lock {
            flags |= CV_FLAG_LOCKED;
        }
        let name = self.variation_name(asset, tx::sender(), slot);
        let (stored, exists) = intrinsics::box_get(name);
        let storedRevision: u64 = if exists {
            stored.extract_u64(CV_V_REVISION)
        } else {
            0
        };

        let candidate = self.variation_value(
            flags,
            kind,
            sub,
            storedRevision,
            holder,
            facts.decimals,
            flat,
            body,
        );
        if exists && candidate == stored {
            self.expect_no_payment();
            return WriteResult {
                revision: storedRevision,
                changed: false,
                mbr: self.mbr_none(),
            };
        }

        if exists && (stored.get_byte(CV_V_FLAGS) as u64 & CV_FLAG_LOCKED) != 0 {
            logged_assert!(
                (stored.get_byte(CV_V_FLAGS) as u64 & CV_FLAG_HOLDER_SCOPE) != 0
                    && !self.holds(
                        self.stored_holder(stored),
                        asset,
                        stored.get_byte(CV_V_DECIMALS) as u64,
                    ),
                "errCvLk"
            );
        }

        if holderScope {
            logged_assert!(
                self.is_unit_asset(facts) && self.holds(holder, asset, facts.decimals),
                "errCvNh"
            );
            logged_assert!(
                self.admits_holder(asset, facts, slot, holder, proof),
                "errCvNa"
            );
        } else {
            logged_assert!(
                self.admits_collectible(asset, controllingApp, facts, slot, proof),
                "errCvNa"
            );
        }

        logged_assert!(
            ifRevision == CV_IF_ANY
                || (if ifRevision == 0 {
                    !exists
                } else {
                    exists && storedRevision == ifRevision
                }),
            "errCvPf"
        );

        let revision = self.next_revision();
        let value = self.variation_value(
            flags,
            kind,
            sub,
            revision,
            holder,
            facts.decimals,
            flat,
            body,
        );
        let before = self.app_min_balance();
        self.put_box(name, value);
        let mbr = self.settle(before, MetaFlow { paid: 0, refunded: 0 }, tx::sender());

        arc4::emit(VariationWritten {
            asset,
            writer: tx::sender(),
            slot,
            revision,
            flags: flags as u8,
            kind,
            round: global::round(),
            timestamp: global::latest_timestamp(),
        });
        WriteResult { revision, changed: true, mbr }
    }

    #[puya_sdk::method(events = ["VariationDeleted"])]
    pub fn deleteVariation(
        &self,
        asset: u64,
        controllingApp: u64,
        writer: Address,
        slot: Bytes,
    ) -> RemoveResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let name = self.variation_name(asset, writer, slot);
        let (stored, exists) = intrinsics::box_get(name);
        if !exists {
            self.expect_no_payment();
            return RemoveResult { removed: false, reason: CV_REMOVED_NONE as u8, refund: 0 };
        }

        let flags = stored.get_byte(CV_V_FLAGS) as u64;
        let locked = (flags & CV_FLAG_LOCKED) != 0;
        let holderScope = (flags & CV_FLAG_HOLDER_SCOPE) != 0;
        let mut reason: u64 = CV_REMOVED_NONE;
        if tx::sender() == writer && !locked {
            reason = CV_REMOVED_BY_WRITER;
        } else if holderScope {
            let bound = self.stored_holder(stored);
            if !self.holds(bound, asset, stored.get_byte(CV_V_DECIMALS) as u64) {
                reason = CV_REMOVED_VOID;
            } else if tx::sender() == bound {
                reason = CV_REMOVED_BY_HOLDER;
            }
        } else if (self.effective_policy(asset, facts.manager).value.get_byte(CV_P_FLAGS) as u64
            & CV_POLICY_LOCKED)
            == 0
        {
            let creator = self.resolve_creator(asset, controllingApp, facts);
            if creator != global::zero_address() && tx::sender() == creator {
                reason = CV_REMOVED_BY_CREATOR;
            }
        }
        logged_assert!(reason != CV_REMOVED_NONE, "errCvNa");

        let before = self.app_min_balance();
        let _ = intrinsics::box_del(name);
        let refund: u64 = before - self.app_min_balance();
        self.expect_no_payment();
        self.refund(writer, refund);
        self.emit_deleted(asset, writer, slot, stored, reason);
        RemoveResult { removed: true, reason: reason as u8, refund }
    }

    #[puya_sdk::method(events = ["MainChanged"])]
    pub fn pinMainCreator(
        &self,
        asset: u64,
        controllingApp: u64,
        writer: Address,
        slot: Bytes,
        sourceRevision: u64,
        lock: bool,
    ) -> WriteResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let creator = self.resolve_creator(asset, controllingApp, facts);
        logged_assert!(
            creator != global::zero_address() && tx::sender() == creator,
            "errCvNc"
        );

        let source = self.pin_source(asset, writer, slot, sourceRevision);
        logged_assert!(
            (source.get_byte(CV_V_FLAGS) as u64 & CV_FLAG_HOLDER_SCOPE) == 0,
            "errCvSn"
        );
        let section = self
            .pin_core(writer, slot, source)
            .concat(self.source_flat(source));

        let (main, exists) = intrinsics::box_get(self.main_name(asset));
        let storedFlags: u64 = if exists { main.get_byte(CV_M_FLAGS) as u64 } else { 0 };
        let flags: u64 = if lock { storedFlags | CV_MAIN_CREATOR_LOCKED } else { storedFlags };
        if exists
            && flags == storedFlags
            && self.section(main, CV_ROLE_CREATOR) == section
        {
            self.expect_no_payment();
            return WriteResult {
                revision: main.extract_u64(CV_M_REVISION),
                changed: false,
                mbr: self.mbr_none(),
            };
        }
        logged_assert!((storedFlags & CV_MAIN_CREATOR_LOCKED) == 0, "errCvLk");
        self.write_section(
            asset,
            CV_ROLE_CREATOR,
            section,
            flags,
            facts.decimals,
            tx::sender(),
        )
    }

    #[puya_sdk::method(events = ["MainChanged"])]
    pub fn pinMainHolder(
        &self,
        asset: u64,
        writer: Address,
        slot: Bytes,
        sourceRevision: u64,
    ) -> WriteResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        logged_assert!(
            self.is_unit_asset(facts) && facts.total == self.unit(facts.decimals),
            "errCvSu"
        );
        logged_assert!(
            self.holds(tx::sender(), asset, facts.decimals),
            "errCvNh"
        );

        let source = self.pin_source(asset, writer, slot, sourceRevision);
        if (source.get_byte(CV_V_FLAGS) as u64 & CV_FLAG_HOLDER_SCOPE) != 0 {
            logged_assert!(
                self.stored_holder(source) == tx::sender(),
                "errCvSn"
            );
            let flags = self.effective_policy(asset, facts.manager).value.get_byte(CV_P_FLAGS)
                as u64;
            logged_assert!(
                (flags & CV_POLICY_HOLDER_PINS_COLLECTIBLE_ONLY) == 0,
                "errCvSn"
            );
        }
        let section = tx::sender()
            .as_bytes()
            .concat(self.pin_core(writer, slot, source))
            .concat(self.source_flat(source));

        let (main, exists) = intrinsics::box_get(self.main_name(asset));
        if exists && self.section(main, CV_ROLE_HOLDER) == section {
            self.expect_no_payment();
            return WriteResult {
                revision: main.extract_u64(CV_M_REVISION),
                changed: false,
                mbr: self.mbr_none(),
            };
        }
        let flags: u64 = if exists { main.get_byte(CV_M_FLAGS) as u64 } else { 0 };
        self.write_section(
            asset,
            CV_ROLE_HOLDER,
            section,
            flags,
            facts.decimals,
            tx::sender(),
        )
    }

    #[puya_sdk::method(events = ["MainChanged"])]
    pub fn unpinMainCreator(&self, asset: u64, controllingApp: u64) -> RemoveResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let reason = self.creator_side_remover(asset, controllingApp, facts);
        let (main, exists) = intrinsics::box_get(self.main_name(asset));
        if !exists || main.extract_u16(CV_M_CREATOR_LEN) as u64 == 0 {
            self.expect_no_payment();
            return RemoveResult { removed: false, reason: CV_REMOVED_NONE as u8, refund: 0 };
        }
        logged_assert!(
            (main.get_byte(CV_M_FLAGS) as u64 & CV_MAIN_CREATOR_LOCKED) == 0,
            "errCvLk"
        );
        let refund = self.clear_section(asset, main, CV_ROLE_CREATOR, tx::sender());
        RemoveResult { removed: true, reason: reason as u8, refund }
    }

    #[puya_sdk::method(events = ["MainChanged"])]
    pub fn unpinMainHolder(&self, asset: u64) -> RemoveResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let (main, exists) = intrinsics::box_get(self.main_name(asset));
        if !exists || main.extract_u16(CV_M_HOLDER_LEN) as u64 == 0 {
            self.expect_no_payment();
            return RemoveResult { removed: false, reason: CV_REMOVED_NONE as u8, refund: 0 };
        }
        let pinned = Address::from_bytes(self.section(main, CV_ROLE_HOLDER).extract(0, 32));
        let mut reason: u64 = CV_REMOVED_BY_HOLDER;
        if !self.holds(pinned, asset, main.get_byte(CV_M_DECIMALS) as u64) {
            reason = CV_REMOVED_VOID;
        } else {
            logged_assert!(tx::sender() == pinned, "errCvNa");
        }
        let refund = self.clear_section(asset, main, CV_ROLE_HOLDER, pinned);
        RemoveResult { removed: true, reason: reason as u8, refund }
    }

    #[puya_sdk::method(events = ["PolicyChanged"])]
    pub fn setAssetPolicy(
        &self,
        asset: u64,
        controllingApp: u64,
        collectible: Bytes,
        holder: Bytes,
        managerWrites: bool,
        holderPinsCollectibleOnly: bool,
        lock: bool,
    ) -> WriteResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let creator = self.resolve_creator(asset, controllingApp, facts);
        logged_assert!(
            creator != global::zero_address() && tx::sender() == creator,
            "errCvNc"
        );
        let mut flags = self.policy_flags(managerWrites, holderPinsCollectibleOnly);
        if lock {
            flags |= CV_POLICY_LOCKED;
        }
        let result = self.set_policy(
            Bytes::from_slice(b"p").concat(Bytes::from_u64(asset)),
            collectible,
            holder,
            flags,
        );
        if result.changed {
            self.emit_policy(
                asset,
                global::zero_address(),
                result.revision,
                flags,
                false,
            );
        }
        result
    }

    #[puya_sdk::method(events = ["PolicyChanged"])]
    pub fn setManagerPolicy(
        &self,
        collectible: Bytes,
        holder: Bytes,
        managerWrites: bool,
        holderPinsCollectibleOnly: bool,
    ) -> WriteResult {
        let flags = self.policy_flags(managerWrites, holderPinsCollectibleOnly);
        let result = self.set_policy(
            Bytes::from_slice(b"P").concat(tx::sender().as_bytes()),
            collectible,
            holder,
            flags,
        );
        if result.changed {
            self.emit_policy(0, tx::sender(), result.revision, flags, false);
        }
        result
    }

    #[puya_sdk::method(events = ["PolicyChanged"])]
    pub fn deleteAssetPolicy(&self, asset: u64, controllingApp: u64) -> RemoveResult {
        let facts = self.asset_facts(asset);
        logged_assert!(facts.exists, "errCvAm");
        let reason = self.creator_side_remover(asset, controllingApp, facts);
        let result = self.delete_policy(
            Bytes::from_slice(b"p").concat(Bytes::from_u64(asset)),
            tx::sender(),
            reason,
            true,
        );
        if result.removed {
            self.emit_policy(asset, global::zero_address(), 0, 0, true);
        }
        result
    }

    #[puya_sdk::method(events = ["PolicyChanged"])]
    pub fn deleteManagerPolicy(&self) -> RemoveResult {
        let result = self.delete_policy(
            Bytes::from_slice(b"P").concat(tx::sender().as_bytes()),
            tx::sender(),
            CV_REMOVED_BY_CREATOR,
            true,
        );
        if result.removed {
            self.emit_policy(0, tx::sender(), 0, 0, true);
        }
        result
    }

    #[puya_sdk::method(events = ["GrantChanged"])]
    pub fn setGrant(&self, writers: Bytes) -> WriteResult {
        let name = Bytes::from_slice(b"g").concat(tx::sender().as_bytes());
        let set = self.check_writer_set(writers);
        let (stored, exists) = intrinsics::box_get(name);
        if exists && stored.extract_from(CV_G_SET) == set {
            self.expect_no_payment();
            return WriteResult {
                revision: stored.extract_u64(CV_G_REVISION),
                changed: false,
                mbr: self.mbr_none(),
            };
        }
        let before = self.app_min_balance();
        let flow = self.sync_meta_root(
            b"g",
            name,
            if exists { stored.extract_from(CV_G_SET) } else { Bytes::from_slice(&[0]) },
            set,
        );
        let revision = self.next_revision();
        self.put_box(
            name,
            Bytes::from_slice(&[1])
                .concat(Bytes::from_u64(revision))
                .concat(set),
        );
        let mbr = self.settle(before, flow, tx::sender());
        arc4::emit(GrantChanged {
            holder: tx::sender(),
            revision,
            deleted: false,
            round: global::round(),
            timestamp: global::latest_timestamp(),
        });
        WriteResult { revision, changed: true, mbr }
    }

    #[puya_sdk::method(events = ["GrantChanged"])]
    pub fn deleteGrant(&self) -> RemoveResult {
        let name = Bytes::from_slice(b"g").concat(tx::sender().as_bytes());
        let (stored, exists) = intrinsics::box_get(name);
        if !exists {
            self.expect_no_payment();
            return RemoveResult { removed: false, reason: CV_REMOVED_NONE as u8, refund: 0 };
        }
        let before = self.app_min_balance();
        let flow = self.sync_meta_root(
            b"g",
            name,
            stored.extract_from(CV_G_SET),
            Bytes::from_slice(&[0]),
        );
        let _ = intrinsics::box_del(name);
        let mbr = self.settle(before, flow, tx::sender());
        arc4::emit(GrantChanged {
            holder: tx::sender(),
            revision: 0,
            deleted: true,
            round: global::round(),
            timestamp: global::latest_timestamp(),
        });
        RemoveResult { removed: true, reason: CV_REMOVED_BY_HOLDER as u8, refund: mbr.amount }
    }

    #[puya_sdk::method(events = ["VariationDeleted", "MainChanged", "PolicyChanged"])]
    pub fn purge(&self, name: Bytes) -> RemoveResult {
        logged_assert!(name.len() >= 9, "errCvBp");
        let family = name.extract(0, 1);
        let asset = name.extract(1, 8).as_u64();
        if family == Bytes::from_slice(b"v") {
            logged_assert!(
                name.len() > 41 && name.len() <= 41 + CV_MAX_SLOT_BYTES,
                "errCvBp"
            );
        } else {
            logged_assert!(
                (family == Bytes::from_slice(b"m") || family == Bytes::from_slice(b"p"))
                    && name.len() == 9,
                "errCvBp"
            );
        }
        logged_assert!(!self.asset_facts(asset).exists, "errCvAe");
        self.expect_no_payment();

        let (stored, exists) = intrinsics::box_get(name);
        if !exists {
            return RemoveResult { removed: false, reason: CV_REMOVED_NONE as u8, refund: 0 };
        }

        let before = self.app_min_balance();
        let mut total: u64 = 0;
        if family == Bytes::from_slice(b"v") {
            let _ = intrinsics::box_del(name);
            total = before - self.app_min_balance();
            let writer = Address::from_bytes(name.extract(9, 32));
            self.refund(writer, total);
            self.emit_deleted(asset, writer, name.extract_from(41), stored, CV_REMOVED_PURGED);
        } else if family == Bytes::from_slice(b"m") {
            let holderDeposit = stored.extract_u64(CV_M_HOLDER_DEPOSIT);
            let _ = intrinsics::box_del(name);
            total = before - self.app_min_balance();
            if stored.extract_u16(CV_M_HOLDER_LEN) as u64 > 0 {
                let holder = Address::from_bytes(
                    self.section(stored, CV_ROLE_HOLDER).extract(0, 32),
                );
                self.refund(holder, holderDeposit);
                self.refund(tx::sender(), total - holderDeposit);
            } else {
                self.refund(tx::sender(), total);
            }
            self.emit_main(asset, 0, CV_ROLE_NONE, true);
        } else {
            let flow = self.drop_policy_roots(name, stored);
            let _ = intrinsics::box_del(name);
            total = before - self.app_min_balance() + flow.refunded;
            self.refund(tx::sender(), total);
            self.emit_policy(asset, global::zero_address(), 0, 0, true);
        }
        RemoveResult { removed: true, reason: CV_REMOVED_PURGED as u8, refund: total }
    }

    #[puya_sdk::method(readonly = true)]
    pub fn getMain(&self, asset: u64) -> MainView {
        let (main, exists) = intrinsics::box_get(self.main_name(asset));
        if exists {
            if main.extract_u16(CV_M_HOLDER_LEN) as u64 > 0 {
                let holderSection = self.section(main, CV_ROLE_HOLDER);
                if self.holds(
                    Address::from_bytes(holderSection.extract(0, 32)),
                    asset,
                    main.get_byte(CV_M_DECIMALS) as u64,
                ) {
                    return MainView {
                        role: CV_ROLE_HOLDER as u8,
                        pin: holderSection.extract_from(CV_HOLDER_SECTION_PREFIX),
                    };
                }
            }
            if main.extract_u16(CV_M_CREATOR_LEN) as u64 > 0 {
                return MainView {
                    role: CV_ROLE_CREATOR as u8,
                    pin: self.section(main, CV_ROLE_CREATOR),
                };
            }
        }
        MainView { role: CV_ROLE_NONE as u8, pin: Bytes::empty() }
    }

    // ---- PRIVATE: ASSETS AND CREATORS ----

    fn asset_facts(&self, asset: u64) -> AssetFacts {
        let a = AssetId(asset);
        let (total, exists) = intrinsics::asset_params_total(a);
        if !exists {
            return AssetFacts {
                exists: false,
                creator: global::zero_address(),
                manager: global::zero_address(),
                clawback: global::zero_address(),
                total: 0,
                decimals: 0,
            };
        }
        let (decimals, _) = intrinsics::asset_params_decimals(a);
        let (manager, _) = intrinsics::asset_params_manager(a);
        let (clawback, _) = intrinsics::asset_params_clawback(a);
        let (creator, _) = intrinsics::asset_params_creator(a);
        AssetFacts { exists: true, creator, manager, clawback, total, decimals }
    }

    fn unit(&self, decimals: u64) -> u64 {
        ops::exp(10, decimals)
    }

    fn is_unit_asset(&self, facts: AssetFacts) -> bool {
        facts.decimals <= 19 && facts.total >= self.unit(facts.decimals)
    }

    fn holds(&self, account: Address, asset: u64, decimals: u64) -> bool {
        if account == global::zero_address() || decimals > 19 {
            return false;
        }
        let (amount, optedIn) = intrinsics::asset_holding_balance(account, AssetId(asset));
        optedIn && amount >= self.unit(decimals)
    }

    fn resolve_creator(&self, asset: u64, controllingApp: u64, facts: AssetFacts) -> Address {
        if controllingApp == CV_PLAIN_ASA {
            return facts.manager;
        }
        let appAddress = app_address_of(controllingApp);
        logged_assert!(facts.clawback == appAddress, "errCvBs");
        logged_assert!(facts.manager == appAddress, "errCvBs");
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(controllingApp));
        itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaCollectibleVariationsAbiMarker as AkitaCollectibleVariationsAbi>::get_asset_config));
        itxn::field_application_args(Bytes::from_slice(&[0]));
        itxn::field_assets(AssetId(asset));
        itxn::field_fee(0);
        itxn::submit();
        let result = itxn::last_log();
        logged_assert!(
            result.len() >= 25 + 32
                && result.extract(0, 4) == Bytes::from_slice(&ARC4_RETURN_PREFIX_BYTES),
            "errCvBs"
        );
        Address::from_bytes(result.extract(25, 32))
    }

    fn creator_side_remover(&self, asset: u64, controllingApp: u64, facts: AssetFacts) -> u64 {
        let creator = self.resolve_creator(asset, controllingApp, facts);
        if creator != global::zero_address() {
            logged_assert!(tx::sender() == creator, "errCvNc");
            return CV_REMOVED_BY_CREATOR;
        }
        logged_assert!(tx::sender() == facts.creator, "errCvNc");
        CV_REMOVED_BY_ASSET_CREATOR
    }

    // ---- PRIVATE: POLICY AND ADMISSION ----

    fn effective_policy(&self, asset: u64, manager: Address) -> Policy {
        let assetName = Bytes::from_slice(b"p").concat(Bytes::from_u64(asset));
        let (assetValue, assetExists) = intrinsics::box_get(assetName);
        if assetExists {
            return Policy { value: assetValue, name: assetName };
        }
        if manager != global::zero_address() {
            let managerName = Bytes::from_slice(b"P").concat(manager.as_bytes());
            let (managerValue, managerExists) = intrinsics::box_get(managerName);
            if managerExists {
                return Policy { value: managerValue, name: managerName };
            }
        }
        Policy {
            value: Bytes::from_slice(&[1, 1])
                .concat(Bytes::from_u64(0))
                .concat(Bytes::from_slice(&[0, 0])),
            name: Bytes::empty(),
        }
    }

    fn policy_sets(&self, value: Bytes) -> (Bytes, Bytes) {
        let rest = value.extract_from(CV_P_SETS);
        let firstLen = self.writer_set_length(rest);
        let first = rest.extract(0, firstLen);
        (first, rest.extract_from(first.len()))
    }

    fn writer_set_length(&self, set: Bytes) -> u64 {
        let mode = set.get_byte(0) as u64;
        if mode == CV_WRITER_SET_ALLOW {
            return 2 + 32 * set.get_byte(1) as u64;
        }
        if mode == CV_WRITER_SET_DELEGATE {
            return 9;
        }
        if mode == CV_WRITER_SET_META {
            return 33;
        }
        1
    }

    fn admits_locally(&self, set: Bytes, writer: Address) -> bool {
        let mode = set.get_byte(0) as u64;
        if mode == CV_WRITER_SET_OPEN {
            return true;
        }
        if mode == CV_WRITER_SET_ALLOW {
            let n = set.get_byte(1) as u64;
            let mut i: u64 = 0;
            while i < n {
                if set.extract(2 + 32 * i, 32) == writer.as_bytes() {
                    return true;
                }
                i += 1;
            }
        }
        false
    }

    fn admits_by_meta(
        &self,
        set: Bytes,
        tag: &[u8],
        boxName: Bytes,
        writer: Address,
        proof: Array<FixedBytes<32>>,
    ) -> bool {
        if set.get_byte(0) as u64 != CV_WRITER_SET_META || boxName.len() == 0 {
            return false;
        }
        let leaf = intrinsics::sha256(intrinsics::sha256(writer.as_bytes()));
        AbiCall::new(AppId(self.meta_app.get()), puya_sdk::arc4::method_selector(<AkitaCollectibleVariationsAbiMarker as AkitaCollectibleVariationsAbi>::verify)).args(( global::current_application_address(), cv_meta_root_name(tag, boxName), FixedBytes::<32>::from_bytes(leaf), proof, self.meta_tree_type.get(), )).submit_ret::<bool>()
    }

    fn admits_by_delegate(
        &self,
        set: Bytes,
        asset: u64,
        writer: Address,
        slot: Bytes,
        holder: Address,
    ) -> bool {
        if set.get_byte(0) as u64 != CV_WRITER_SET_DELEGATE {
            return false;
        }
        let delegate_app = set.extract(1, 8).as_u64();
        itxn::begin();
        itxn::field_type_enum(TxnType::ApplicationCall);
        itxn::field_application_id(AppId(delegate_app));
        itxn::field_application_args(puya_sdk::arc4::method_selector(<AkitaCollectibleVariationsAbiMarker as AkitaCollectibleVariationsAbi>::admit));
        itxn::field_application_args(Bytes::from_u64(asset));
        itxn::field_application_args(writer.as_bytes());
        itxn::field_application_args(Bytes::from_u64(slot.len()).extract(6, 2).concat(slot));
        itxn::field_application_args(holder.as_bytes());
        itxn::field_fee(0);
        itxn::submit();
        let result = itxn::last_log();
        result.len() == 5
            && result.extract(0, 4) == Bytes::from_slice(&ARC4_RETURN_PREFIX_BYTES)
            && result.get_byte(4) == 0x80
    }

    fn admits_collectible(
        &self,
        asset: u64,
        controllingApp: u64,
        facts: AssetFacts,
        slot: Bytes,
        proof: Array<FixedBytes<32>>,
    ) -> bool {
        let policy = self.effective_policy(asset, facts.manager);
        let (collectible, _) = self.policy_sets(policy.value);
        if self.admits_locally(collectible, tx::sender()) {
            return true;
        }
        if (policy.value.get_byte(CV_P_FLAGS) as u64 & CV_POLICY_MANAGER_WRITES) != 0 {
            let creator = self.resolve_creator(asset, controllingApp, facts);
            if creator != global::zero_address() && creator == tx::sender() {
                return true;
            }
        }
        if self.admits_by_meta(
            collectible,
            b"c",
            policy.name,
            tx::sender(),
            proof,
        ) {
            return true;
        }
        self.admits_by_delegate(
            collectible,
            asset,
            tx::sender(),
            slot,
            global::zero_address(),
        )
    }

    fn admits_holder(
        &self,
        asset: u64,
        facts: AssetFacts,
        slot: Bytes,
        holder: Address,
        proof: Array<FixedBytes<32>>,
    ) -> bool {
        if tx::sender() == holder {
            return true;
        }
        let grantName = Bytes::from_slice(b"g").concat(holder.as_bytes());
        let (grantValue, grantExists) = intrinsics::box_get(grantName);
        let grant = if grantExists {
            grantValue.extract_from(CV_G_SET)
        } else {
            Bytes::from_slice(&[0])
        };
        let policy = self.effective_policy(asset, facts.manager);
        let (_, holderSet) = self.policy_sets(policy.value);
        if self.admits_locally(grant, tx::sender()) {
            return true;
        }
        if self.admits_locally(holderSet, tx::sender()) {
            return true;
        }
        if grantExists
            && self.admits_by_meta(grant, b"g", grantName, tx::sender(), proof)
        {
            return true;
        }
        if self.admits_by_meta(holderSet, b"h", policy.name, tx::sender(), proof) {
            return true;
        }
        if self.admits_by_delegate(grant, asset, tx::sender(), slot, holder) {
            return true;
        }
        self.admits_by_delegate(holderSet, asset, tx::sender(), slot, holder)
    }

    fn policy_flags(&self, managerWrites: bool, holderPinsCollectibleOnly: bool) -> u64 {
        let mut flags: u64 = 0;
        if managerWrites {
            flags |= CV_POLICY_MANAGER_WRITES;
        }
        if holderPinsCollectibleOnly {
            flags |= CV_POLICY_HOLDER_PINS_COLLECTIBLE_ONLY;
        }
        flags
    }

    fn set_policy(
        &self,
        name: Bytes,
        collectible: Bytes,
        holder: Bytes,
        flags: u64,
    ) -> WriteResult {
        let sets = self
            .check_writer_set(collectible)
            .concat(self.check_writer_set(holder));
        let (stored, exists) = intrinsics::box_get(name);
        if exists
            && stored.get_byte(CV_P_FLAGS) as u64 == flags
            && stored.extract_from(CV_P_SETS) == sets
        {
            self.expect_no_payment();
            return WriteResult {
                revision: stored.extract_u64(CV_P_REVISION),
                changed: false,
                mbr: self.mbr_none(),
            };
        }
        logged_assert!(
            !exists || (stored.get_byte(CV_P_FLAGS) as u64 & CV_POLICY_LOCKED) == 0,
            "errCvLk"
        );

        let before = self.app_min_balance();
        let old = if exists {
            self.policy_sets(stored)
        } else {
            (Bytes::from_slice(&[0]), Bytes::from_slice(&[0]))
        };
        let next = self.policy_sets(
            Bytes::from_slice(&[1, 0])
                .concat(Bytes::from_u64(0))
                .concat(sets),
        );
        let first = self.sync_meta_root(b"c", name, old.0, next.0);
        let second = self.sync_meta_root(b"h", name, old.1, next.1);
        let revision = self.next_revision();
        let value = Bytes::from_slice(&[1])
            .concat(Bytes::from_u64(flags).extract(7, 1))
            .concat(Bytes::from_u64(revision))
            .concat(sets);
        self.put_box(name, value);
        let mbr = self.settle(
            before,
            MetaFlow {
                paid: first.paid + second.paid,
                refunded: first.refunded + second.refunded,
            },
            tx::sender(),
        );
        WriteResult { revision, changed: true, mbr }
    }

    fn delete_policy(
        &self,
        name: Bytes,
        owner: Address,
        reason: u64,
        requireUnlocked: bool,
    ) -> RemoveResult {
        let (stored, exists) = intrinsics::box_get(name);
        if !exists {
            self.expect_no_payment();
            return RemoveResult { removed: false, reason: CV_REMOVED_NONE as u8, refund: 0 };
        }
        if requireUnlocked {
            logged_assert!(
                (stored.get_byte(CV_P_FLAGS) as u64 & CV_POLICY_LOCKED) == 0,
                "errCvLk"
            );
        }
        let before = self.app_min_balance();
        let flow = self.drop_policy_roots(name, stored);
        let _ = intrinsics::box_del(name);
        let mbr = self.settle(before, flow, owner);
        RemoveResult { removed: true, reason: reason as u8, refund: mbr.amount }
    }

    fn drop_policy_roots(&self, name: Bytes, stored: Bytes) -> MetaFlow {
        let (collectible, holder) = self.policy_sets(stored);
        let first = self.sync_meta_root(b"c", name, collectible, Bytes::from_slice(&[0]));
        let second = self.sync_meta_root(b"h", name, holder, Bytes::from_slice(&[0]));
        MetaFlow {
            paid: first.paid + second.paid,
            refunded: first.refunded + second.refunded,
        }
    }

    fn check_writer_set(&self, set: Bytes) -> Bytes {
        logged_assert!(set.len() >= 1, "errCvBa");
        let mode = set.get_byte(0) as u64;
        logged_assert!(mode <= CV_WRITER_SET_META, "errCvBa");
        if mode == CV_WRITER_SET_ALLOW {
            logged_assert!(
                set.len() >= 2
                    && set.get_byte(1) >= 1
                    && set.get_byte(1) as u64 <= CV_MAX_ALLOW_WRITERS,
                "errCvBa"
            );
        }
        logged_assert!(set.len() == self.writer_set_length(set), "errCvBa");
        if mode == CV_WRITER_SET_DELEGATE {
            logged_assert!(set.extract(1, 8).as_u64() != 0, "errCvBa");
        }
        if mode == CV_WRITER_SET_META {
            logged_assert!(
                set.extract(1, 32) != Bytes::bzero(32),
                "errCvBa"
            );
        }
        set
    }

    // ---- PRIVATE: META ROOTS ----

    fn sync_meta_root(
        &self,
        tag: &[u8],
        boxName: Bytes,
        before: Bytes,
        after: Bytes,
    ) -> MetaFlow {
        let wasMeta = before.get_byte(0) as u64 == CV_WRITER_SET_META;
        let isMeta = after.get_byte(0) as u64 == CV_WRITER_SET_META;
        if !wasMeta && !isMeta {
            return MetaFlow { paid: 0, refunded: 0 };
        }
        let name = cv_meta_root_name(tag, boxName);
        let meta = AppId(self.meta_app.get());
        let metaAddr = app_address_of(meta.0);

        if wasMeta && isMeta {
            if before != after {
                __puya_client_AkitaCollectibleVariationsAbi::update_root(meta, name, FixedBytes::<32>::from_bytes(after.extract(1, 32)))
                    .fee(InnerTxnFee::Pooled)
                    .submit();
            }
            return MetaFlow { paid: 0, refunded: 0 };
        }
        if isMeta {
            let cost = __puya_client_AkitaCollectibleVariationsAbi::root_costs(meta, name).submit_ret();
            AbiCall::new(meta, puya_sdk::arc4::method_selector(<AkitaCollectibleVariationsAbiMarker as AkitaCollectibleVariationsAbi>::add_root))
                .args((
                    name,
                    FixedBytes::<32>::from_bytes(after.extract(1, 32)),
                    self.meta_tree_type.get(),
                ))
                .txns((AbiPayment::new(metaAddr, cost),))
                .fee(InnerTxnFee::Pooled)
                .submit();
            return MetaFlow { paid: cost, refunded: 0 };
        }
        let balanceBefore = global::current_application_address().balance();
        __puya_client_AkitaCollectibleVariationsAbi::delete_root(meta, name)
            .fee(InnerTxnFee::Pooled)
            .submit();
        let refunded = global::current_application_address().balance() - balanceBefore;
        MetaFlow { paid: 0, refunded }
    }

    // ---- PRIVATE: MAIN BOX ----

    fn pin_source(&self, asset: u64, writer: Address, slot: Bytes, sourceRevision: u64) -> Bytes {
        let (source, exists) = intrinsics::box_get(self.variation_name(asset, writer, slot));
        logged_assert!(exists, "errCvSm");
        logged_assert!(
            source.extract_u64(CV_V_REVISION) == sourceRevision,
            "errCvSc"
        );
        logged_assert!(
            source.extract_u16(CV_V_FLAT_LEN) as u64 > 0,
            "errCvSn"
        );
        source
    }

    fn source_flat(&self, source: Bytes) -> Bytes {
        let start: u64 = if (source.get_byte(CV_V_FLAGS) as u64 & CV_FLAG_HOLDER_SCOPE) != 0 {
            CV_V_FLAT_HOLDER
        } else {
            CV_V_FLAT_COLLECTIBLE
        };
        source.extract(start, source.extract_u16(CV_V_FLAT_LEN) as u64)
    }

    fn pin_core(&self, writer: Address, slot: Bytes, source: Bytes) -> Bytes {
        writer
            .as_bytes()
            .concat(Bytes::from_u64(slot.len()).extract(7, 1))
            .concat(slot.concat(Bytes::bzero(CV_MAX_SLOT_BYTES - slot.len())))
            .concat(source.extract(CV_V_REVISION, 8))
            .concat(source.extract(CV_V_KIND, 1))
            .concat(source.extract(CV_V_SUB, 1))
    }

    fn section(&self, main: Bytes, role: u64) -> Bytes {
        let creatorLen = main.extract_u16(CV_M_CREATOR_LEN) as u64;
        if role == CV_ROLE_CREATOR {
            return main.extract(CV_M_SECTIONS, creatorLen);
        }
        main.extract(
            CV_M_SECTIONS + creatorLen,
            main.extract_u16(CV_M_HOLDER_LEN) as u64,
        )
    }

    fn main_value(
        &self,
        flags: u64,
        decimals: u64,
        revision: u64,
        creator: Bytes,
        holder: Bytes,
        creatorDeposit: u64,
        holderDeposit: u64,
    ) -> Bytes {
        Bytes::from_slice(&[1])
            .concat(Bytes::from_u64(flags).extract(7, 1))
            .concat(Bytes::from_u64(decimals).extract(7, 1))
            .concat(Bytes::from_u64(revision))
            .concat(Bytes::from_u64(creator.len()).extract(6, 2))
            .concat(Bytes::from_u64(holder.len()).extract(6, 2))
            .concat(Bytes::from_u64(creatorDeposit))
            .concat(Bytes::from_u64(holderDeposit))
            .concat(creator)
            .concat(holder)
    }

    fn write_section(
        &self,
        asset: u64,
        role: u64,
        section: Bytes,
        flags: u64,
        decimals: u64,
        owner: Address,
    ) -> WriteResult {
        let name = self.main_name(asset);
        let (main, exists) = intrinsics::box_get(name);
        let mut creatorSection = Bytes::empty();
        let mut holderSection = Bytes::empty();
        let mut creatorDeposit: u64 = 0;
        let mut holderDeposit: u64 = 0;
        if exists {
            creatorSection = self.section(main, CV_ROLE_CREATOR);
            holderSection = self.section(main, CV_ROLE_HOLDER);
            creatorDeposit = main.extract_u64(CV_M_CREATOR_DEPOSIT);
            holderDeposit = main.extract_u64(CV_M_HOLDER_DEPOSIT);
        }
        let stored: u64 = if role == CV_ROLE_CREATOR { creatorDeposit } else { holderDeposit };
        let mut previousOwner = owner;
        if role == CV_ROLE_HOLDER && holderSection.len() > 0 {
            previousOwner = Address::from_bytes(holderSection.extract(0, 32));
        }
        if role == CV_ROLE_CREATOR {
            creatorSection = section;
        } else {
            holderSection = section;
        }

        let revision = self.next_revision();
        let before = self.app_min_balance();
        self.put_box(
            name,
            self.main_value(
                flags,
                decimals,
                revision,
                creatorSection,
                holderSection,
                creatorDeposit,
                holderDeposit,
            ),
        );
        let after = self.app_min_balance();
        let deposit: u64 = stored + after - before;
        intrinsics::box_replace(
            name,
            if role == CV_ROLE_CREATOR { CV_M_CREATOR_DEPOSIT } else { CV_M_HOLDER_DEPOSIT },
            Bytes::from_u64(deposit),
        );

        let mut mbr = self.mbr_none();
        if previousOwner != owner {
            self.refund(previousOwner, stored);
            self.expect_payment(deposit);
            mbr = MbrDelta { sign: CV_MBR_POSITIVE as u8, amount: deposit };
        } else if after > before {
            self.expect_payment(after - before);
            mbr = MbrDelta { sign: CV_MBR_POSITIVE as u8, amount: after - before };
        } else {
            self.expect_no_payment();
            if before > after {
                self.refund(owner, before - after);
                mbr = MbrDelta { sign: CV_MBR_NEGATIVE as u8, amount: before - after };
            }
        }
        self.emit_main(asset, revision, role, false);
        WriteResult { revision, changed: true, mbr }
    }

    fn clear_section(&self, asset: u64, main: Bytes, role: u64, owner: Address) -> u64 {
        let name = self.main_name(asset);
        let otherRole: u64 = if role == CV_ROLE_CREATOR {
            CV_ROLE_HOLDER
        } else {
            CV_ROLE_CREATOR
        };
        let other = self.section(main, otherRole);
        self.expect_no_payment();
        let before = self.app_min_balance();
        if other.len() == 0 {
            let _ = intrinsics::box_del(name);
            let refund: u64 = before - self.app_min_balance();
            self.refund(owner, refund);
            self.emit_main(asset, 0, CV_ROLE_NONE, true);
            return refund;
        }
        let total: u64 = main.extract_u64(CV_M_CREATOR_DEPOSIT)
            + main.extract_u64(CV_M_HOLDER_DEPOSIT);
        let revision = self.next_revision();
        let flags: u64 = if role == CV_ROLE_CREATOR { 0 } else { main.get_byte(CV_M_FLAGS) as u64 };
        let decimals = main.get_byte(CV_M_DECIMALS) as u64;
        let value = if role == CV_ROLE_CREATOR {
            self.main_value(flags, decimals, revision, Bytes::empty(), other, 0, 0)
        } else {
            self.main_value(flags, decimals, revision, other, Bytes::empty(), 0, 0)
        };
        self.put_box(name, value);
        let refund: u64 = before - self.app_min_balance();
        intrinsics::box_replace(
            name,
            if otherRole == CV_ROLE_CREATOR { CV_M_CREATOR_DEPOSIT } else { CV_M_HOLDER_DEPOSIT },
            Bytes::from_u64(total - refund),
        );
        self.refund(owner, refund);
        self.emit_main(asset, revision, role, true);
        refund
    }

    // ---- PRIVATE: BYTES ----

    fn variation_name(&self, asset: u64, writer: Address, slot: Bytes) -> Bytes {
        Bytes::from_slice(b"v")
            .concat(Bytes::from_u64(asset))
            .concat(writer.as_bytes())
            .concat(slot)
    }

    fn main_name(&self, asset: u64) -> Bytes {
        Bytes::from_slice(b"m").concat(Bytes::from_u64(asset))
    }

    fn variation_value(
        &self,
        flags: u64,
        kind: u8,
        sub: u8,
        revision: u64,
        holder: Address,
        decimals: u64,
        flat: Bytes,
        body: Bytes,
    ) -> Bytes {
        let mut value = Bytes::from_slice(&[1])
            .concat(Bytes::from_u64(flags).extract(7, 1))
            .concat(Bytes::from_u64(kind as u64).extract(7, 1))
            .concat(Bytes::from_u64(sub as u64).extract(7, 1))
            .concat(Bytes::from_u64(revision))
            .concat(Bytes::from_u64(flat.len()).extract(6, 2));
        if (flags & CV_FLAG_HOLDER_SCOPE) != 0 {
            value = value
                .concat(holder.as_bytes())
                .concat(Bytes::from_u64(decimals).extract(7, 1));
        }
        value.concat(flat).concat(body)
    }

    fn stored_holder(&self, value: Bytes) -> Address {
        Address::from_bytes(value.extract(CV_V_HOLDER, 32))
    }

    fn put_box(&self, name: Bytes, value: Bytes) {
        let (length, exists) = intrinsics::box_len(name);
        if exists && length != value.len() {
            let _ = intrinsics::box_del(name);
        }
        intrinsics::box_put(name, value);
    }

    // ---- PRIVATE: REVISIONS, DEPOSITS AND REFUNDS ----

    fn next_revision(&self) -> u64 {
        let revision = self.revision.get() + 1;
        self.revision.set(revision);
        revision
    }

    fn app_min_balance(&self) -> u64 {
        global::current_application_address().min_balance()
    }

    fn mbr_none(&self) -> MbrDelta {
        MbrDelta { sign: CV_MBR_NULL as u8, amount: 0 }
    }

    fn settle(&self, before: u64, flow: MetaFlow, owner: Address) -> MbrDelta {
        let after = self.app_min_balance();
        let inflow: u64 = after + flow.paid;
        let outflow: u64 = before + flow.refunded;
        if inflow > outflow {
            self.expect_payment(inflow - outflow);
            return MbrDelta { sign: CV_MBR_POSITIVE as u8, amount: inflow - outflow };
        }
        self.expect_no_payment();
        if outflow > inflow {
            self.refund(owner, outflow - inflow);
            return MbrDelta { sign: CV_MBR_NEGATIVE as u8, amount: outflow - inflow };
        }
        self.mbr_none()
    }

    fn expect_payment(&self, amount: u64) {
        let mut ok = tx::group_index() > 0;
        if ok {
            let index = tx::group_index() - 1;
            let txn = Transaction::from_group_index(index);
            ok = txn.type_enum() == TxnType::Payment as u64;
            if ok {
                let payment = PaymentTxn(index);
                ok = payment.receiver() == global::current_application_address()
                    && payment.amount() == amount
                    && payment.close_remainder_to() == global::zero_address()
                    && payment.rekey_to() == global::zero_address();
            }
        }
        if !ok {
            log(Bytes::from_slice(DEPOSIT_LOG_PREFIX).concat(Bytes::from_u64(amount)));
            logged_err!("errCvDm");
        }
    }

    fn expect_no_payment(&self) {
        if tx::group_index() == 0 {
            return;
        }
        let index = tx::group_index() - 1;
        if Transaction::from_group_index(index).type_enum() != TxnType::Payment as u64 {
            return;
        }
        logged_assert!(
            PaymentTxn(index).receiver() != global::current_application_address(),
            "errCvDm"
        );
    }

    fn refund(&self, to: Address, amount: u64) {
        if amount == 0 {
            return;
        }
        let mut receiver = to;
        let (balance, _) = intrinsics::acct_params_balance(to);
        if balance == 0 && amount < global::min_balance() {
            receiver = tx::sender();
        }
        AbiPayment::new(receiver, amount).submit();
    }

    // ---- PRIVATE: EVENTS ----

    fn emit_deleted(&self, asset: u64, writer: Address, slot: Bytes, stored: Bytes, reason: u64) {
        arc4::emit(VariationDeleted {
            asset,
            writer,
            slot,
            lastRevision: stored.extract_u64(CV_V_REVISION),
            reason: reason as u8,
            round: global::round(),
            timestamp: global::latest_timestamp(),
        });
    }

    fn emit_main(&self, asset: u64, revision: u64, role: u64, cleared: bool) {
        arc4::emit(MainChanged {
            asset,
            revision,
            role: role as u8,
            cleared,
            round: global::round(),
            timestamp: global::latest_timestamp(),
        });
    }

    fn emit_policy(
        &self,
        asset: u64,
        manager: Address,
        revision: u64,
        flags: u64,
        deleted: bool,
    ) {
        arc4::emit(PolicyChanged {
            asset,
            manager,
            revision,
            flags: flags as u8,
            deleted,
            round: global::round(),
            timestamp: global::latest_timestamp(),
        });
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait AkitaCollectibleVariationsAbi {
    #[puya_sdk::method(name = "get_asset_config", resource_encoding = "index")]
    fn get_asset_config(&self, asset: puya_sdk::AssetId) -> (u64, u32, bool, puya_sdk::String, puya_sdk::String, puya_sdk::String, puya_sdk::Bytes, puya_sdk::Address, puya_sdk::Address, puya_sdk::Address, puya_sdk::Address);
    #[puya_sdk::method(name = "verify")]
    fn verify(&self, arg0: puya_sdk::Address, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: puya_sdk::DynamicArray<puya_sdk::FixedBytes<32>>, arg4: u64) -> bool;
    #[puya_sdk::method(name = "admit")]
    fn admit(&self, arg0: u64, arg1: puya_sdk::Address, arg2: puya_sdk::Bytes, arg3: puya_sdk::Address) -> bool;
    #[puya_sdk::method(name = "updateRoot")]
    fn update_root(&self, arg0: puya_sdk::String, arg1: puya_sdk::FixedBytes<32>);
    #[puya_sdk::method(name = "rootCosts")]
    fn root_costs(&self, arg0: puya_sdk::String) -> u64;
    #[puya_sdk::method(name = "addRoot")]
    fn add_root(&self, arg0: puya_sdk::gtxn::PaymentTxn, arg1: puya_sdk::String, arg2: puya_sdk::FixedBytes<32>, arg3: u64);
    #[puya_sdk::method(name = "deleteRoot")]
    fn delete_root(&self, arg0: puya_sdk::String);
}

#[allow(dead_code, non_camel_case_types)]
struct AkitaCollectibleVariationsAbiMarker;
impl AkitaCollectibleVariationsAbi for AkitaCollectibleVariationsAbiMarker {}

