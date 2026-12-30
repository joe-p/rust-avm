//! Port of Akita `MetaPlugin`
//! (`tests/references/akita-sc/projects/akita-sc/smart_contracts/arc58/plugins/meta/contract.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::{self, Arc4Codec};
use avm_sdk::{
    Address, AppId, BigUInt, Bytes, DynamicArray, GlobalState, String, ensure_budget, global,
    intrinsics,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

const MAX_SCOPE_NAME_BYTES: u64 = 31;

#[avm_sdk::contract(
    name = "MetaPlugin",
    avm_version = "13",
    state_totals(global_bytes = 0, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct MetaPlugin {
    #[state(key = "registry")]
    registry: GlobalState<AppId>,
}

#[avm_sdk::contract(name = "MetaPlugin")]
impl MetaPlugin {
    pub fn approval_program(&mut self) -> bool {
        if avm_sdk::tx::application_id() != 0 {
            let selector = if avm_sdk::tx::num_app_args() > 0 {
                avm_sdk::tx::application_args(0)
            } else {
                Bytes::empty()
            };
            let body = if selector == Bytes::from_slice(SEL_META_VALIDATE_POLICY)
                && avm_sdk::tx::num_app_args() == 2
            {
                avm_sdk::tx::application_args(1)
            } else if selector == Bytes::from_slice(SEL_META_CONFIGURE_POLICY)
                && avm_sdk::tx::num_app_args() == 8
            {
                avm_sdk::tx::application_args(6)
            } else {
                Bytes::empty()
            };
            if body.len() > 48 {
                ensure_budget(1800);
            }
        }
        self.__avm_abi_router()
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, registry: AppId) {
        avm_sdk::logged_assert!(registry.0 > 0, "errMreg");
        self.registry.set(registry);
    }

    fn grant(&self, wallet: AppId) -> GrantContext {
        grant_context(wallet)
    }

    fn scope(&self, wallet: AppId) -> (String, DynamicArray<String>) {
        let grant = self.grant(wallet);
        if is_admin_grant(wallet, &grant) {
            return (String::empty(), DynamicArray::<String>::new());
        }
        let body = policy_body(wallet, &grant, self.registry.get());
        arc4::decode::<(String, DynamicArray<String>)>(body)
    }

    fn validate_scope(&self, namespace: String, keys: DynamicArray<String>) {
        avm_sdk::logged_assert!(namespace.len() <= MAX_SCOPE_NAME_BYTES, "errMnsp");
        avm_sdk::logged_assert!(
            keys.len() == 0 || namespace.len() != 0,
            "errMkns"
        );
        avm_sdk::logged_assert!(keys.arc4_encode().len() <= 124, "errMsiz");
        let mut previous = Bytes::empty();
        let len = keys.len();
        let mut i = 0u64;
        while i < len {
            ensure_budget(300);
            let current = keys.get(i).as_bytes();
            avm_sdk::logged_assert!(
                current.len() > 0 && current.len() <= MAX_SCOPE_NAME_BYTES,
                "errMkey"
            );
            avm_sdk::logged_assert!(
                current.len() > previous.len()
                    || (current.len() == previous.len()
                        && BigUInt::from_bytes(current) > BigUInt::from_bytes(previous)),
                "errMdky"
            );
            previous = current;
            i += 1;
        }
        ensure_budget(1400);
    }

    #[avm_sdk::method(readonly)]
    pub fn validatePolicy(&self, body: Bytes) {
        let scope = arc4::decode::<(String, DynamicArray<String>)>(body);
        avm_sdk::logged_assert!(scope.arc4_encode() == body, "errMsen");
        self.validate_scope(scope.0, scope.1);
    }

    fn require_admin(&self, wallet: AppId) {
        let grant = self.grant(wallet);
        avm_sdk::logged_assert!(is_admin_window(wallet, &grant), "errGpad");
    }

    #[avm_sdk::method]
    pub fn configurePolicy(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        plugin: u64,
        caller: Address,
        escrow: String,
        body: Bytes,
        expectedRevision: u64,
    ) -> u64 {
        self.require_admin(wallet);
        let start = grant_start(wallet, plugin, caller, escrow);
        avm_sdk::logged_assert!(start != 0, "errGnog");
        if plugin == global::current_application_id().0 {
            self.validatePolicy(body);
        } else {
            emit_app_call(
                true,
                AppId(plugin),
                SEL_META_VALIDATE_POLICY,
                false,
                Address::zero(),
                false,
                Address::zero(),
                0,
            );
            push_arg(body);
            submit_inner();
        }

        let key = policy_record_key(plugin, caller, escrow);
        let data = intrinsics::itob(start).concat(body);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_RECORD_COST,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        push_arg(sender);
        push_arg(key);
        push_arg(data.len());
        submit_inner();
        let cost = abi_return::<u64>();

        emit_payment(
            true,
            true,
            sender,
            self.registry.get().address(),
            cost,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            self.registry.get(),
            SEL_META_SET_POLICY,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(wallet.0);
        push_arg(key);
        push_arg(data);
        push_arg(expectedRevision);
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn clearPolicy(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        plugin: u64,
        caller: Address,
        escrow: String,
        expectedRevision: u64,
    ) {
        self.require_admin(wallet);
        let key = policy_record_key(plugin, caller, escrow);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_REMOVE_POLICY,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(wallet.0);
        push_arg(key);
        push_arg(expectedRevision);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn setPolicyWriter(&self, wallet: AppId, rekeyBack: bool, writer: AppId) {
        self.require_admin(wallet);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_SET_POLICY_WRITER,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(writer.0);
        submit_inner();
    }

    fn require_scope(&self, wallet: AppId, namespace: String, key: String) {
        let scope = self.scope(wallet);
        avm_sdk::logged_assert!(
            scope.0.len() == 0 || namespace == scope.0,
            "errMnss"
        );
        if scope.1.len() == 0 {
            return;
        }
        let field = key.as_bytes();
        let mut lower: u64 = 0;
        let mut upper: u64 = scope.1.len();
        while lower < upper {
            ensure_budget(300);
            let middle = lower + (upper - lower) / 2;
            let candidate = scope.1.get(middle).as_bytes();
            if candidate == field {
                return;
            }
            if candidate.len() < field.len()
                || (candidate.len() == field.len()
                    && BigUInt::from_bytes(candidate) < BigUInt::from_bytes(field))
            {
                lower = middle + 1;
            } else {
                upper = middle;
            }
        }
        avm_sdk::logged_assert!(false, "errMksc");
    }

    fn record_key(&self, namespace: String, key: String) -> Bytes {
        avm_sdk::logged_assert!(
            namespace.len() != 0 && namespace.len() <= MAX_SCOPE_NAME_BYTES,
            "errMnsp"
        );
        avm_sdk::logged_assert!(key.len() != 0 && key.len() <= MAX_SCOPE_NAME_BYTES, "errMkey");
        avm_sdk::logged_assert!(
            namespace.len() + key.len() < MAX_RECORD_KEY_BYTES,
            "errMnms"
        );
        arc4::UInt8::from_u64(namespace.len())
            .as_bytes()
            .concat(namespace.as_bytes())
            .concat(key.as_bytes())
    }

    #[avm_sdk::method]
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        namespace: String,
        key: String,
        data0: Bytes,
        data1: Bytes,
        data2: Bytes,
        data3: Bytes,
        expectedRevision: u64,
    ) -> u64 {
        let size: u64 = data0.len() + data1.len() + data2.len() + data3.len();
        avm_sdk::logged_assert!(
            size + PLUGIN_RECORD_ARGUMENT_BYTES
                + namespace.len()
                + key.len()
                <= MAX_APP_CALL_ARGUMENT_BYTES,
            "errMvsz"
        );
        self.require_scope(wallet, namespace, key);
        let sender = get_spending_account(wallet);
        let record_key = self.record_key(namespace, key);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_RECORD_COST,
            true,
            sender,
            false,
            Address::zero(),
            0,
        );
        push_arg(sender);
        push_arg(record_key);
        push_arg(size);
        submit_inner();
        let cost = abi_return::<u64>();

        emit_payment(
            true,
            true,
            sender,
            self.registry.get().address(),
            cost,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            self.registry.get(),
            SEL_META_SET_RECORD,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(record_key);
        push_arg(data0);
        push_arg(data1);
        push_arg(data2);
        push_arg(data3);
        push_arg(expectedRevision);
        submit_inner();
        abi_return::<u64>()
    }

    #[avm_sdk::method]
    pub fn remove(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        namespace: String,
        key: String,
        expectedRevision: u64,
    ) -> u64 {
        self.require_scope(wallet, namespace, key);
        let sender = get_spending_account(wallet);
        let record_key = self.record_key(namespace, key);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_REMOVE_RECORD,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(record_key);
        push_arg(expectedRevision);
        submit_inner();
        abi_return::<u64>()
    }

    fn require_root_scope(&self, wallet: AppId, namespace: String) {
        avm_sdk::logged_assert!(namespace.len() != 0, "errMnsp");
        let scope = self.scope(wallet);
        avm_sdk::logged_assert!(
            scope.0.len() == 0 || scope.0 == namespace,
            "errMnss"
        );
        avm_sdk::logged_assert!(scope.1.len() == 0, "errMrsc");
    }

    #[avm_sdk::method]
    pub fn addRoot(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        namespace: String,
        root: avm_sdk::FixedBytes<32>,
        r#type: u64,
    ) {
        self.require_root_scope(wallet, namespace);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_ROOT_COSTS,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        push_arg(namespace);
        submit_inner();
        let cost = abi_return::<u64>();

        emit_payment(
            true,
            true,
            sender,
            self.registry.get().address(),
            cost,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            self.registry.get(),
            SEL_META_ADD_ROOT,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(namespace);
        push_arg(root);
        push_arg(r#type);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn updateRoot(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        namespace: String,
        root: avm_sdk::FixedBytes<32>,
    ) {
        self.require_root_scope(wallet, namespace);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_UPDATE_ROOT,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(namespace);
        push_arg(root);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn deleteRoot(&self, wallet: AppId, rekeyBack: bool, namespace: String) {
        self.require_root_scope(wallet, namespace);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_DELETE_ROOT,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(namespace);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn addData(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        namespace: String,
        key: String,
        value: String,
    ) {
        self.require_scope(wallet, namespace, key);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_DATA_COSTS,
            false,
            Address::zero(),
            false,
            Address::zero(),
            0,
        );
        push_arg(namespace);
        push_arg(key);
        push_arg(value);
        submit_inner();
        let cost = abi_return::<u64>();

        emit_payment(
            true,
            true,
            sender,
            self.registry.get().address(),
            cost,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            self.registry.get(),
            SEL_META_ADD_DATA,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(namespace);
        push_arg(key);
        push_arg(value);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn deleteData(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        namespace: String,
        key: String,
    ) {
        self.require_scope(wallet, namespace, key);
        let sender = get_spending_account(wallet);
        emit_app_call(
            true,
            self.registry.get(),
            SEL_META_DELETE_DATA,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(namespace);
        push_arg(key);
        submit_inner();
    }

    #[avm_sdk::method]
    pub fn addType(
        &self,
        wallet: AppId,
        rekeyBack: bool,
        description: String,
        schemaList: DynamicArray<u8>,
    ) {
        let scope = self.scope(wallet);
        avm_sdk::logged_assert!(scope.0.len() == 0 && scope.1.len() == 0, "errMtsc");
        let sender = get_spending_account(wallet);
        emit_payment(
            true,
            true,
            sender,
            self.registry.get().address(),
            META_FEE,
            false,
            Address::zero(),
        );
        emit_app_call(
            false,
            self.registry.get(),
            SEL_META_ADD_TYPE,
            true,
            sender,
            true,
            rekey_address(rekeyBack, wallet),
            0,
        );
        push_arg(description);
        push_arg(schemaList);
        submit_inner();
    }
}
