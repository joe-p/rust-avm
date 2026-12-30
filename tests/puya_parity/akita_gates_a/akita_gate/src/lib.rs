//! Port of Akita `Gate` (`tests/references/akita-sc/projects/akita-sc/smart_contracts/gates/contract.algo.ts`).

#![no_std]
#![allow(unused_variables)]

use puya_sdk::arc4::AbiCall;
use puya_sdk::gtxn::PaymentTransaction;
use puya_sdk::{
    Address, AppId, Array, BoxMap, Bytes, GlobalState, String, arc4, assert, global, intrinsics,
    logged_assert, tx,
};


#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

#[puya_sdk::contract(
    name = "Gate",
)]
#[allow(non_snake_case)]
pub struct Gate {
    /// the id cursor for gates
    #[state(name = "gateCursor")]
    gate_cursor: GlobalState<u64>,
    /// v1 gate ids `< legacyCutoff` may be imported until imports are sealed
    #[state(name = "legacyCutoff")]
    legacy_cutoff: GlobalState<u64>,
    /// 1 once the creator sealed legacy imports and handed allowlist control to the DAO
    #[state(name = "importsSealed")]
    imports_sealed: GlobalState<u64>,
    #[state(key_prefix = "g", name = "gateRegistry")]
    gate_registry: BoxMap<u64, Array<GateFilterEntry>>,
    #[state(key_prefix = "s", name = "subGates")]
    sub_gates: BoxMap<u64, Bytes>,
}

impl AkitaBaseState for Gate {}

#[puya_sdk::contract(
    name = "Gate",
)]
#[allow(non_snake_case)]
impl Gate {
    // PRIVATE METHODS --------------------------------------------------------------------------

    fn new_gate_id(&self) -> u64 {
        let id = self.gate_cursor.value();
        self.gate_cursor.set(id + 1);
        id
    }

    fn assert_migrator(&self) {
        logged_assert!(
            tx::sender() == global::creator_address() && self.imports_sealed.value() == 0,
            "errIcls"
        );
    }

    fn is_allowlist_admin(&self) -> bool {
        if self.imports_sealed.value() == 0 {
            return tx::sender() == global::creator_address();
        }
        tx::sender() == dao_wallet_address(self.akita_dao().value())
    }

    fn validate_structure(
        &self,
        layers: Array<u64>,
        apps: Array<u64>,
        operators: Array<Bytes>,
        args_length: u64,
    ) {
        let count = layers.len();
        logged_assert!(count > 0 && count <= MaxGateFilters, "errIlyr");
        logged_assert!(args_length == count, "errIarg");
        logged_assert!(layers.get(0) == 0, "errIlyr");

        let mut i: u64 = 0;
        while i < count {
            if i > 0 {
                let layer = layers.get(i);
                let prev = layers.get(i - 1);
                logged_assert!(layer >= prev && layer <= prev + 1, "errIlyr");
            }
            if i + 1 < count {
                let op = operators.get(i);
                logged_assert!(
                    op == Bytes::from_slice(&[AND]) || op == Bytes::from_slice(&[OR]),
                    "errBopr"
                );
            }
            logged_assert!(self.sub_gates.exists(apps.get(i)), "errIsgt");
            i += 1;
        }
    }

    fn validate_filters(&self, filters: Array<GateFilter>, args_length: u64) {
        let mut layers = Array::<u64>::new();
        let mut apps = Array::<u64>::new();
        let mut operators = Array::<Bytes>::new();
        let mut i = 0u64;
        while i < filters.len() {
            let f = filters.get(i);
            layers.push(f.0);
            apps.push(f.1);
            operators.push(f.2.as_bytes());
            i += 1;
        }
        self.validate_structure(layers, apps, operators, args_length);
    }

    fn validate_entries(&self, entries: Array<GateFilterEntry>) {
        let mut layers = Array::<u64>::new();
        let mut apps = Array::<u64>::new();
        let mut operators = Array::<Bytes>::new();
        let mut i = 0u64;
        while i < entries.len() {
            let e = entries.get(i);
            layers.push(e.0);
            apps.push(e.1);
            operators.push(e.3.as_bytes());
            i += 1;
        }
        self.validate_structure(layers, apps, operators, entries.len());
    }

    fn is_ctx_aware(&self, app: u64) -> bool {
        let (flag, exists) = self.sub_gates.maybe(app);
        exists && flag.as_u64() != 0
    }

    fn evaluate(
        &self,
        ctx: GateCtx,
        use_ctx: bool,
        filters: Array<GateFilterEntry>,
        args: GateArgs,
        start: u64,
    ) -> bool {
        let mut result = self.evaluate_filter(ctx, use_ctx, filters.get(start), args.get(start));

        let mut i = start;
        while i + 1 < filters.len() {
            let cur = filters.get(i);
            let is_and = cur.3.as_u64() == AND as u64;
            let next_filter = filters.get(i + 1);

            if next_filter.0 > cur.0 {
                let nested = self.evaluate(ctx, use_ctx, filters, args, i + 1);
                return if is_and { result && nested } else { result || nested };
            }

            let next = self.evaluate_filter(ctx, use_ctx, next_filter, args.get(i + 1));
            result = if is_and { result && next } else { result || next };
            i += 1;
        }

        result
    }

    fn evaluate_filter(
        &self,
        ctx: GateCtx,
        use_ctx: bool,
        filter: GateFilterEntry,
        args: Bytes,
    ) -> bool {
        if use_ctx && self.is_ctx_aware(filter.1) {
            return AbiCall::new(AppId(filter.1), CHECK_FOR_SELECTOR())
                .args((ctx, filter.2, args))
                .submit_ret();
        }
        AbiCall::new(AppId(filter.1), CHECK_SELECTOR())
            .args((ctx.principal, filter.2, args))
            .submit_ret()
    }

    fn run(&self, ctx: GateCtx, use_ctx: bool, gateID: u64, args: GateArgs) -> bool {
        logged_assert!(self.gate_registry.exists(gateID), "errNgat");
        let filters = self.gate_registry.get(gateID);
        logged_assert!(args.len() == filters.len(), "errIarg");
        puya_sdk::ensure_budget(100 * filters.len());
        self.evaluate(ctx, use_ctx, filters, args, 0)
    }

    fn mbr(length: u64) -> (u64, u64) {
        (6_100, 6_100 + (400 * (32 * length)))
    }

    // LIFE CYCLE METHODS -----------------------------------------------------------------------

    #[puya_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64, legacyCutoff: u64) {
        logged_assert!(legacyCutoff <= FirstGateV2ID, "errIgid");
        self.version().set(version);
        self.akita_dao().set(akitaDAO);
        self.gate_cursor.set(FirstGateV2ID);
        self.legacy_cutoff.set(legacyCutoff);
        self.imports_sealed.set(0);
    }

    // ADMIN METHODS ----------------------------------------------------------------------------

    #[puya_sdk::method(name = "setSubGate")]
    pub fn set_sub_gate(&self, app: u64, allowed: bool, ctxAware: bool) {
        logged_assert!(self.is_allowlist_admin(), "errNdao");
        let _ = self.sub_gates.delete(app);
        if allowed {
            logged_assert!(
                app != 0 && app != global::current_application_id().0,
                "errIsgt"
            );
            if ctxAware {
                self.sub_gates.set(app, Bytes::from_slice(&[0x01]));
            } else {
                let _ = self.sub_gates.box_at(app).create_with_size(0);
            }
        }
    }

    #[puya_sdk::method(name = "importGate")]
    pub fn import_gate(&self, id: u64, entries: Array<GateFilterEntry>) {
        self.assert_migrator();
        logged_assert!(id > 0 && id < self.legacy_cutoff.value(), "errIgid");
        logged_assert!(!self.gate_registry.exists(id), "errIgid");
        self.validate_entries(entries);
        self.gate_registry.set(id, entries);
    }

    #[puya_sdk::method(name = "sealImports")]
    pub fn seal_imports(&self) {
        self.assert_migrator();
        self.imports_sealed.set(1);
    }

    // GATE METHODS -----------------------------------------------------------------------------

    #[puya_sdk::method(name = "register")]
    pub fn register(
        &self,
        payment: PaymentTransaction,
        filters: Array<GateFilter>,
        args: GateArgs,
    ) -> u64 {
        self.validate_filters(filters, args.len());

        let (_, mbr_costs) = Self::mbr(filters.len());
        let mut required_costs: u64 = mbr_costs;
        let mut entries = Array::<GateFilterEntry>::new();

        let mut i = 0u64;
        while i < filters.len() {
            let filter = filters.get(i);
            let cost: u64 = AbiCall::new(AppId(filter.1), COST_SELECTOR())
                .args((args.get(i),))
                .submit_ret();
            logged_assert!(cost <= MaxSubGateCost, "errScst");
            required_costs += cost;

            let receiver = AppId(filter.1).address();
            let registry_entry: u64 = arc4::AbiCall::new(AppId(filter.1), REGISTER_SELECTOR())
                .txns((arc4::AbiPayment::new(receiver, cost),))
                .args((args.get(i),))
                .submit_ret::<u64>();

            entries.push((filter.0, filter.1, registry_entry, filter.2));
            i += 1;
        }

        logged_assert!(
            payment.receiver() == global::current_application_address(),
            "errIpay"
        );
        logged_assert!(payment.amount() == required_costs, "errIpay");

        let id = self.new_gate_id();
        self.gate_registry.set(id, entries);
        id
    }

    #[puya_sdk::method(name = "check")]
    pub fn check(&self, caller: Address, gateID: u64, args: GateArgs) -> bool {
        self.run(
            GateCtx {
                principal: caller,
                wallet: 0,
                spender: caller,
            },
            false,
            gateID,
            args,
        )
    }

    #[puya_sdk::method(name = "mustCheck")]
    pub fn must_check(&self, caller: Address, gateID: u64, args: GateArgs) {
        logged_assert!(self.check(caller, gateID, args), "errFgte");
    }

    #[puya_sdk::method(name = "checkFor", readonly)]
    pub fn check_for(&self, ctx: GateCtx, gateID: u64, args: GateArgs) -> bool {
        self.run(ctx, true, gateID, args)
    }

    #[puya_sdk::method(name = "mustCheckFor")]
    pub fn must_check_for(&self, ctx: GateCtx, gateID: u64, args: GateArgs) {
        logged_assert!(self.run(ctx, true, gateID, args), "errFgte");
    }

    // READ ONLY METHODS ------------------------------------------------------------------------

    #[puya_sdk::method(name = "cost", readonly)]
    pub fn cost(&self, filters: Array<GateFilter>, args: GateArgs) -> u64 {
        self.validate_filters(filters, args.len());
        let (_, mbr_costs) = Self::mbr(filters.len());
        let mut required_costs: u64 = mbr_costs;
        let mut i = 0u64;
        while i < filters.len() {
            let filter = filters.get(i);
            let cost: u64 = AbiCall::new(AppId(filter.1), COST_SELECTOR())
                .args((args.get(i),))
                .submit_ret();
            logged_assert!(cost <= MaxSubGateCost, "errScst");
            required_costs += cost;
            i += 1;
        }
        required_costs
    }

    #[puya_sdk::method(name = "isSubGate", readonly)]
    pub fn is_sub_gate(&self, app: u64) -> bool {
        self.sub_gates.exists(app)
    }

    #[puya_sdk::method(name = "isCtxSubGate", readonly)]
    pub fn is_ctx_sub_gate(&self, app: u64) -> bool {
        self.is_ctx_aware(app)
    }

    #[puya_sdk::method(name = "size", readonly)]
    pub fn size(&self, gateID: u64) -> u64 {
        logged_assert!(self.gate_registry.exists(gateID), "errNgat");
        self.gate_registry.get(gateID).len()
    }

    #[puya_sdk::method(name = "getGate", readonly)]
    pub fn get_gate(&self, gateID: u64) -> Array<GateFilterEntryWithArgs> {
        logged_assert!(self.gate_registry.exists(gateID), "errNgat");
        let entries = self.gate_registry.get(gateID);
        let mut entries_with_args = Array::<GateFilterEntryWithArgs>::new();
        let mut i = 0u64;
        while i < entries.len() {
            let entry = entries.get(i);
            let entry_args: Bytes =
                AbiCall::new(AppId(entry.1), GET_ENTRY_SELECTOR())
                    .args((entry.2,))
                    .submit_ret();
            entries_with_args.push(GateFilterEntryWithArgs {
                layer: entry.0,
                app: entry.1,
                registryEntry: entry.2,
                logicalOperator: entry.3,
                args: entry_args,
            });
            i += 1;
        }
        entries_with_args
    }

    #[puya_sdk::method(name = "gateFilterEntryWithArgsShape", readonly)]
    pub fn gate_filter_entry_with_args_shape(
        &self,
        shape: GateFilterEntryWithArgs,
    ) -> GateFilterEntryWithArgs {
        shape
    }

    #[puya_sdk::method(name = "opUp", readonly)]
    pub fn op_up(&self) {}
}

impl AkitaBase for Gate {}
