#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4::AbiPayment;
use avm_sdk::gtxn::{PaymentTransaction, TransactionBase};
use avm_sdk::{
    Address, AppId, Arc4Codec, Array, BigUInt, BoxMap, Bytes, FixedBytes, GlobalState, String,
    global, intrinsics, tx,
};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(name = "Meta", avm_version = "13", autosalt = "false")]
pub struct Meta {
    #[state(key = "types_id")]
    typesID: GlobalState<u64>,
    #[state(key = "type_fees")]
    typeFees: GlobalState<u64>,
    #[state(key = "policy_writer")]
    policyWriter: GlobalState<u64>,
    #[state(key = "akita_escrow")]
    akitaDAOEscrow: GlobalState<EscrowConfig>,
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,
    #[state(key_prefix = "t")]
    types: BoxMap<u64, TypesValue>,
    #[state(key_prefix = "r")]
    roots: BoxMap<Bytes, RootValue>,
    #[state(key_prefix = "m")]
    records: BoxMap<Bytes, MetaRecordValue>,
}


#[avm_sdk::contract(name = "Meta")]
impl Meta {
    fn newTypesID(&self) -> u64 {
        let id = self.typesID.value();
        self.typesID.set(id + 1);
        id
    }

    fn hash(&self, a: Bytes, b: Bytes) -> Bytes {
        if BigUInt::from_bytes_unchecked(a).gt(BigUInt::from_bytes_unchecked(b)) {
            avm_sdk::crypto::sha256(b.concat(a))
        } else {
            avm_sdk::crypto::sha256(a.concat(b))
        }
    }

    fn recordKey(&self, account: Address, k: Bytes) -> Bytes {
        if !(k.len() > 0 && k.len() <= META_MAX_RECORD_KEY_BYTES) {
            avm_sdk::logged_err!("errMkey");
        }
        account.as_bytes().concat(k)
    }

    fn dataKey(&self, name: String, k: String) -> Bytes {
        let name_b = name.as_bytes();
        let key_b = k.as_bytes();
        if !(name_b.len() + key_b.len() < META_MAX_RECORD_KEY_BYTES) {
            avm_sdk::logged_err!("errKtl");
        }
        let len_byte = Bytes::from_slice(&[name_b.len() as u8]);
        len_byte.concat(name_b).concat(key_b)
    }

    fn recordStorageCost(&self, k: Bytes, size: u64) -> u64 {
        2_500 + 400 * (33 + k.len() + META_RECORD_HEADER_BYTES + size)
    }

    fn refundRecord(&self, box_key: Bytes, amount: u64) {
        if amount == 0 {
            return;
        }
        let payer = payer_of(box_key, tx::sender());
        let receiver = if can_receive_algo(payer, amount) {
            payer
        } else {
            tx::sender()
        };
        AbiPayment::new(receiver, amount).submit();
    }

    fn releaseRecord(&self, box_key: Bytes, amount: u64) {
        let (receiver, total) = release_deposit(box_key, tx::sender(), amount);
        if total > 0 {
            AbiPayment::new(receiver, total).submit();
        }
    }

    fn requireRecordPayment(&self, payment: PaymentTransaction, amount: u64) {
        if !(payment.group_index() + 1 == tx::group_index()
            && payment.receiver() == global::current_application_address()
            && payment.amount() == amount
            && payment.close_remainder_to() == global::zero_address()
            && payment.rekey_to() == global::zero_address())
        {
            avm_sdk::logged_err!("errMpmt");
        }
    }

    fn currentRecordRevision(&self, id: Bytes) -> u64 {
        if self.records.exists(id) {
            self.records.get(id).revision
        } else {
            0
        }
    }

    fn writeRecord(&self, k: Bytes, data: Bytes) -> u64 {
        let id = self.recordKey(tx::sender(), k);
        let revision = self.currentRecordRevision(id) + 1;
        self.records.set(id, MetaRecordValue { revision, data });
        revision
    }

    fn isPolicyKey(&self, k: Bytes) -> bool {
        k.len() > 0 && k.len() <= META_MAX_RECORD_KEY_BYTES && k.get_byte(0) == 0
    }

    fn requirePolicyWindow(&self, wallet: u64, k: Bytes) {
        if !self.isPolicyKey(k) {
            avm_sdk::logged_err!("errMnpk");
        }
        let writer = self.policyWriter.value();
        if !(writer != 0 && global::caller_application_id().0 == writer) {
            avm_sdk::logged_err!("errMpwr");
        }
        let (controlled, _) = intrinsics::app_global_get_ex_bytes(
            wallet,
            Bytes::from_slice(ACCOUNT_KEY_CONTROLLED_ADDRESS),
        );
        let (spending, _) = intrinsics::app_global_get_ex_bytes(
            wallet,
            Bytes::from_slice(ACCOUNT_KEY_SPENDING_ADDRESS),
        );
        let (current, exists) = intrinsics::app_global_get_ex_bytes(
            wallet,
            Bytes::from_slice(ACCOUNT_KEY_CURRENT_PLUGIN),
        );
        if !(exists
            && tx::sender().as_bytes() == controlled
            && tx::sender().as_bytes() == spending)
        {
            avm_sdk::logged_err!("errMpwn");
        }
        let grant = PluginKey::arc4_decode_unchecked(current);
        if !(grant.plugin == writer && is_admin_approved(wallet, grant)) {
            avm_sdk::logged_err!("errMpwn");
        }
    }

    fn readRecordInfoInternal(&self, account: Address, k: Bytes) -> MetaRecordInfo {
        let id = self.recordKey(account, k);
        if !self.records.exists(id) {
            return MetaRecordInfo {
                exists: false,
                revision: 0,
                size: 0,
            };
        }
        MetaRecordInfo {
            exists: true,
            revision: self.currentRecordRevision(id),
            size: self.records.length(id) - META_RECORD_HEADER_BYTES,
        }
    }

    fn readRecordInternal(&self, account: Address, k: Bytes) -> MetaRecordRead {
        let info = self.readRecordInfoInternal(account, k);
        if !info.exists {
            return MetaRecordRead {
                exists: false,
                revision: 0,
                data: Bytes::empty(),
            };
        }
        if info.size > META_MAX_INLINE_RECORD_BYTES {
            avm_sdk::logged_err!("errMrsl");
        }
        let record = self.records.get(self.recordKey(account, k));
        MetaRecordRead {
            exists: true,
            revision: record.revision,
            data: record.data,
        }
    }

    fn storeRecord(
        &self,
        payment: PaymentTransaction,
        k: Bytes,
        data0: Bytes,
        data1: Bytes,
        data2: Bytes,
        data3: Bytes,
        expectedRevision: u64,
    ) -> u64 {
        let id = self.recordKey(tx::sender(), k);
        if !(data0.len() <= META_MAX_RECORD_PART_BYTES
            && data1.len() <= META_MAX_RECORD_PART_BYTES
            && data2.len() <= META_MAX_RECORD_PART_BYTES
            && data3.len() <= META_MAX_FINAL_RECORD_PART_BYTES)
        {
            avm_sdk::logged_err!("errMprt");
        }
        let size = data0.len() + data1.len() + data2.len() + data3.len();
        if size + META_RECORD_ARGUMENT_BYTES + k.len() > META_MAX_APP_CALL_ARGUMENT_BYTES {
            avm_sdk::logged_err!("errMvsz");
        }
        if expectedRevision != self.currentRecordRevision(id) {
            avm_sdk::logged_err!("errMrev");
        }
        let exists = self.records.exists(id);
        let mut previousCost = 0u64;
        if exists {
            previousCost = self.recordStorageCost(
                k,
                self.records.length(id) - META_RECORD_HEADER_BYTES,
            );
        }
        let nextCost = self.recordStorageCost(k, size);
        let due = if nextCost > previousCost {
            nextCost - previousCost
        } else {
            0
        };
        let mut sponsor = 0u64;
        if !exists {
            sponsor = sponsor_cost(payment.sender(), tx::sender());
        } else if due > 0 {
            if payment.sender() != payer_of(self.records.box_key(id), tx::sender()) {
                avm_sdk::logged_err!("errIpyr");
            }
        }
        self.requireRecordPayment(payment, due + sponsor);
        let revision = self.writeRecord(k, data3);
        if sponsor > 0 {
            record_payer(self.records.box_key(id), payment.sender(), tx::sender());
        }
        if size > data3.len() {
            let full = self.records.box_key(id);
            intrinsics::box_resize(full, META_RECORD_HEADER_BYTES + size);
            intrinsics::box_replace(
                full,
                META_RECORD_HEADER_BYTES - 2,
                Bytes::from_u64(size).extract(6, 2),
            );
            if data2.len() > 0 {
                intrinsics::box_splice(full, META_RECORD_HEADER_BYTES, 0, data2);
            }
            if data1.len() > 0 {
                intrinsics::box_splice(full, META_RECORD_HEADER_BYTES, 0, data1);
            }
            if data0.len() > 0 {
                intrinsics::box_splice(full, META_RECORD_HEADER_BYTES, 0, data0);
            }
        }
        self.refundRecord(
            self.records.box_key(id),
            if previousCost > nextCost {
                previousCost - nextCost
            } else {
                0
            },
        );
        revision
    }

    fn dropRecord(&self, k: Bytes, expectedRevision: u64) {
        let id = self.recordKey(tx::sender(), k);
        if !self.records.exists(id) {
            avm_sdk::logged_err!("errMrnf");
        }
        if expectedRevision != self.currentRecordRevision(id) {
            avm_sdk::logged_err!("errMrev");
        }
        let refund = self.recordStorageCost(
            k,
            self.records.length(id) - META_RECORD_HEADER_BYTES,
        );
        let full = self.records.box_key(id);
        self.records.delete(id);
        self.releaseRecord(full, refund);
    }

    #[avm_sdk::method(name = "create", create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.typesID.set(0);
        self.typeFees.set(0);
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
        self.policyWriter.set(0);
        avm_sdk::app_params::set_foreign_box_reads(true);
    }

    #[avm_sdk::method(name = "opUp", readonly)]
    pub fn opUp(&self) {}

    #[avm_sdk::method(name = "addRoot")]
    pub fn addRoot(
        &self,
        payment: PaymentTransaction,
        name: String,
        root: FixedBytes<32>,
        r#type: u64,
    ) {
        if name.len() == 0 {
            avm_sdk::logged_err!("errMnam");
        }
        if name.as_bytes().len() > META_MAX_RECORD_KEY_BYTES {
            avm_sdk::logged_err!("errNtl");
        }
        if !self.types.exists(r#type) {
            avm_sdk::logged_err!("errNtrt");
        }
        let rootKey = self.recordKey(tx::sender(), name.as_bytes());
        if self.roots.exists(rootKey) {
            avm_sdk::logged_err!("errNtkn");
        }
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpmr");
        }
        if payment.amount()
            != self.rootCosts(name) + sponsor_cost(payment.sender(), tx::sender())
        {
            avm_sdk::logged_err!("errIpma");
        }
        self.roots.set(
            rootKey,
            RootValue {
                root,
                r#type,
            },
        );
        record_payer(
            self.roots.box_key(rootKey),
            payment.sender(),
            tx::sender(),
        );
    }

    #[avm_sdk::method(name = "deleteRoot")]
    pub fn deleteRoot(&self, name: String) {
        let rootKey = self.recordKey(tx::sender(), name.as_bytes());
        if !self.roots.exists(rootKey) {
            avm_sdk::logged_err!("errNnam");
        }
        let full = self.roots.box_key(rootKey);
        self.roots.delete(rootKey);
        let cost = self.rootCosts(name);
        self.releaseRecord(full, cost);
    }

    #[avm_sdk::method(name = "updateRoot")]
    pub fn updateRoot(&self, name: String, newRoot: FixedBytes<32>) {
        let k = self.recordKey(tx::sender(), name.as_bytes());
        if !self.roots.exists(k) {
            avm_sdk::logged_err!("errNnam");
        }
        let old = self.roots.get(k);
        self.roots.set(
            k,
            RootValue {
                root: newRoot,
                r#type: old.r#type,
            },
        );
    }

    #[avm_sdk::method(name = "addData")]
    pub fn addData(
        &self,
        payment: PaymentTransaction,
        name: String,
        key: String,
        value: String,
    ) {
        if name.len() == 0 {
            avm_sdk::logged_err!("errMnam");
        }
        if key.len() == 0 {
            avm_sdk::logged_err!("errMkey");
        }
        let rootKey = self.recordKey(tx::sender(), name.as_bytes());
        let keyBytes = key.as_bytes();
        if keyBytes.len() > META_MAX_DATA_KEY_LENGTH {
            avm_sdk::logged_err!("errKtl");
        }
        if !(name.as_bytes().len() + keyBytes.len() < META_MAX_RECORD_KEY_BYTES) {
            avm_sdk::logged_err!("errKtl");
        }
        let valueBytes = value.as_bytes();
        if valueBytes.len() > META_MAX_DATA_LENGTH {
            avm_sdk::logged_err!("errDtl");
        }
        if keyBytes.len() >= 2 && keyBytes.extract(0, 2) == Bytes::from_str("l.") {
            avm_sdk::logged_err!("errRkp");
        }
        if !self.roots.exists(rootKey) {
            avm_sdk::logged_err!("errNrfd");
        }
        let recordKey = self.dataKey(name, key);
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpmr");
        }
        if payment.amount()
            != self.recordStorageCost(recordKey, valueBytes.len())
                + sponsor_cost(payment.sender(), tx::sender())
        {
            avm_sdk::logged_err!("errIpma");
        }
        let id = self.recordKey(tx::sender(), recordKey);
        let mut previousPayer = tx::sender();
        let mut previousCost = 0u64;
        if self.records.exists(id) {
            let (receiver, total) = release_deposit(
                self.records.box_key(id),
                tx::sender(),
                self.recordStorageCost(
                    recordKey,
                    self.records.length(id) - META_RECORD_HEADER_BYTES,
                ),
            );
            previousPayer = receiver;
            previousCost = total;
        }
        self.writeRecord(recordKey, valueBytes);
        let new_id = self.recordKey(tx::sender(), recordKey);
        record_payer(
            self.records.box_key(new_id),
            payment.sender(),
            tx::sender(),
        );
        if previousCost > 0 {
            AbiPayment::new(previousPayer, previousCost).submit();
        }
    }

    #[avm_sdk::method(name = "deleteData")]
    pub fn deleteData(&self, name: String, key: String) {
        let keyBytes = key.as_bytes();
        if keyBytes.len() >= 2 && keyBytes.extract(0, 2) == Bytes::from_str("l.") {
            avm_sdk::logged_err!("errRkp");
        }
        let recordKey = self.dataKey(name, key);
        if self.isPolicyKey(recordKey) {
            avm_sdk::logged_err!("errMpky");
        }
        let id = self.recordKey(tx::sender(), recordKey);
        if !self.records.exists(id) {
            avm_sdk::logged_err!("errNdta");
        }
        let rev = self.currentRecordRevision(id);
        self.dropRecord(recordKey, rev);
    }

    #[avm_sdk::method(name = "verify")]
    pub fn verify(
        &self,
        address: Address,
        name: String,
        leaf: FixedBytes<32>,
        proof: Array<FixedBytes<32>>,
        r#type: u64,
    ) -> bool {
        let rootKey = self.recordKey(address, name.as_bytes());
        if !self.roots.exists(rootKey) {
            return false;
        }
        let treeType = self.roots.get(rootKey).r#type;
        if r#type != 0 && treeType != r#type {
            return false;
        }
        avm_sdk::ensure_budget(proof.len() * 50);
        let mut hash = leaf.as_bytes();
        let mut i = 0u64;
        while i < proof.len() {
            hash = self.hash(proof.get(i).as_bytes(), hash);
            i += 1;
        }
        hash == self.roots.get(rootKey).root.as_bytes()
    }

    #[avm_sdk::method(name = "read", readonly)]
    pub fn read(&self, address: Address, name: String, key: String) -> String {
        let rootKey = self.recordKey(address, name.as_bytes());
        if key == String::from_str("l.type") {
            let t = self.roots.get(rootKey).r#type;
            return String::from_bytes_unchecked(Bytes::from_u64(t));
        }
        let record = self.readRecordInternal(address, self.dataKey(name, key));
        if !record.exists {
            avm_sdk::logged_err!("errNdta");
        }
        String::from_bytes_unchecked(record.data)
    }

    #[avm_sdk::method(name = "verifiedRead")]
    pub fn verifiedRead(
        &self,
        address: Address,
        name: String,
        leaf: FixedBytes<32>,
        proof: Array<FixedBytes<32>>,
        r#type: u64,
        key: String,
    ) -> String {
        if !self.verify(address, name, leaf, proof, r#type) {
            return String::empty();
        }
        self.read(address, name, key)
    }

    #[avm_sdk::method(name = "verifiedMustRead")]
    pub fn verifiedMustRead(
        &self,
        address: Address,
        name: String,
        leaf: FixedBytes<32>,
        proof: Array<FixedBytes<32>>,
        r#type: u64,
        key: String,
    ) -> String {
        if !self.verify(address, name, leaf, proof, r#type) {
            avm_sdk::logged_err!("errFvri");
        }
        self.read(address, name, key)
    }

    #[avm_sdk::method(name = "addType")]
    pub fn addType(
        &self,
        payment: PaymentTransaction,
        description: String,
        schemaList: Array<u8>,
    ) {
        if payment.receiver() != global::current_application_address() {
            avm_sdk::logged_err!("errIpmr");
        }
        if payment.amount() != META_TYPE_FEE {
            avm_sdk::logged_err!("errIpma");
        }
        if description.len() > 800 {
            avm_sdk::logged_err!("errDtl");
        }
        let mut schema = Bytes::from_str("(");
        let len = schemaList.len();
        let mut i = 0u64;
        while i < len {
            let code = schemaList.get(i);
            let part: &[u8] = match code {
                10 => b"uint8",
                11 => b"uint16",
                12 => b"uint32",
                13 => b"uint64",
                14 => b"uint128",
                15 => b"uint256",
                16 => b"uint512",
                20 => b"byte[4]",
                21 => b"byte[8]",
                22 => b"byte[16]",
                23 => b"byte[32]",
                24 => b"byte[64]",
                25 => b"byte[128]",
                26 => b"byte[256]",
                27 => b"byte[512]",
                30 => b"string",
                40 => b"address",
                _ => {
                    avm_sdk::logged_err!("errMsch");
                    unreachable!()
                }
            };
            schema = schema.concat(Bytes::from_slice(part));
            if len > 0 && i != len - 1 {
                schema = schema.concat(Bytes::from_str(","));
            }
            i += 1;
        }
        schema = schema.concat(Bytes::from_str(")"));
        let id = self.newTypesID();
        let minBefore = global::current_application_address().min_balance();
        self.types.set(
            id,
            TypesValue {
                schema: String::from_bytes_unchecked(schema),
                description,
            },
        );
        let storage = global::current_application_address().min_balance() - minBefore;
        self.typeFees
            .set(self.typeFees.value() + META_TYPE_FEE - storage);
    }

    #[avm_sdk::method(name = "collectTypeFees")]
    pub fn collectTypeFees(&self) -> u64 {
        let has = self.akitaDAOEscrow.exists();
        let escrowApp = if has { self.akitaDAOEscrow.value().app } else { 0 };
        if !(has && escrowApp != 0) {
            avm_sdk::logged_err!("errNesc");
        }
        let app = global::current_application_address();
        let balance = app.balance();
        let min = app.min_balance();
        let spare = if balance > min { balance - min } else { 0 };
        let fees = self.typeFees.value();
        let amount = if fees < spare { fees } else { spare };
        if amount == 0 {
            return 0;
        }
        self.typeFees.set(fees - amount);
        AbiPayment::new(AppId(escrowApp).address(), amount).submit();
        amount
    }

    #[avm_sdk::method(name = "rootCosts", readonly)]
    pub fn rootCosts(&self, name: String) -> u64 {
        31_700 + 400 * name.as_bytes().len()
    }

    #[avm_sdk::method(name = "dataCosts", readonly)]
    pub fn dataCosts(&self, name: String, key: String, value: String) -> u64 {
        self.recordStorageCost(self.dataKey(name, key), value.as_bytes().len())
    }

    #[avm_sdk::method(name = "recordInfo", readonly)]
    pub fn recordInfo(&self, account: Address, key: Bytes) -> MetaRecordInfo {
        self.readRecordInfoInternal(account, key)
    }

    #[avm_sdk::method(name = "readRecord", readonly)]
    pub fn readRecord(&self, account: Address, key: Bytes) -> MetaRecordRead {
        self.readRecordInternal(account, key)
    }

    #[avm_sdk::method(name = "readRecordSlice", readonly)]
    pub fn readRecordSlice(
        &self,
        account: Address,
        key: Bytes,
        offset: u64,
        length: u64,
        expectedRevision: u64,
    ) -> Bytes {
        let info = self.readRecordInfoInternal(account, key);
        if !info.exists {
            avm_sdk::logged_err!("errMrnf");
        }
        if info.revision != expectedRevision {
            avm_sdk::logged_err!("errMrev");
        }
        if !(length <= META_MAX_RECORD_CHUNK_BYTES
            && offset <= info.size
            && length <= info.size - offset)
        {
            avm_sdk::logged_err!("errMrng");
        }
        let id = self.recordKey(account, key);
        intrinsics::box_extract(
            self.records.box_key(id),
            META_RECORD_HEADER_BYTES + offset,
            length,
        )
    }

    #[avm_sdk::method(name = "recordCost", readonly)]
    pub fn recordCost(&self, account: Address, key: Bytes, size: u64) -> u64 {
        if !(size + META_RECORD_ARGUMENT_BYTES + key.len() <= META_MAX_APP_CALL_ARGUMENT_BYTES) {
            avm_sdk::logged_err!("errMvsz");
        }
        let id = self.recordKey(account, key);
        let next = self.recordStorageCost(key, size);
        let mut previous = 0u64;
        if self.records.exists(id) {
            previous = self.recordStorageCost(
                key,
                self.records.length(id) - META_RECORD_HEADER_BYTES,
            );
        }
        if next > previous { next - previous } else { 0 }
    }

    #[avm_sdk::method(name = "setRecord")]
    pub fn setRecord(
        &self,
        payment: PaymentTransaction,
        key: Bytes,
        data0: Bytes,
        data1: Bytes,
        data2: Bytes,
        data3: Bytes,
        expectedRevision: u64,
    ) -> u64 {
        if self.isPolicyKey(key) {
            avm_sdk::logged_err!("errMpky");
        }
        self.storeRecord(payment, key, data0, data1, data2, data3, expectedRevision)
    }

    #[avm_sdk::method(name = "removeRecord")]
    pub fn removeRecord(&self, key: Bytes, expectedRevision: u64) -> u64 {
        if self.isPolicyKey(key) {
            avm_sdk::logged_err!("errMpky");
        }
        self.dropRecord(key, expectedRevision);
        0
    }

    #[avm_sdk::method(name = "setPolicyWriter")]
    pub fn setPolicyWriter(&self, writer: u64) {
        let dao = get_dao_wallet_id(self.akitaDAO.value());
        let authorized = (self.policyWriter.value() == 0
            && tx::sender() == global::creator_address())
            || (dao != 0 && tx::sender() == AppId(dao).address());
        if !authorized {
            avm_sdk::logged_err!("errNdao");
        }
        if writer == 0 {
            avm_sdk::logged_err!("errMpwr");
        }
        self.policyWriter.set(writer);
    }

    #[avm_sdk::method(name = "setPolicy")]
    pub fn setPolicy(
        &self,
        payment: PaymentTransaction,
        wallet: u64,
        key: Bytes,
        data: Bytes,
        expectedRevision: u64,
    ) -> u64 {
        self.requirePolicyWindow(wallet, key);
        self.storeRecord(
            payment,
            key,
            Bytes::empty(),
            Bytes::empty(),
            Bytes::empty(),
            data,
            expectedRevision,
        )
    }

    #[avm_sdk::method(name = "removePolicy")]
    pub fn removePolicy(&self, wallet: u64, key: Bytes, expectedRevision: u64) -> u64 {
        self.requirePolicyWindow(wallet, key);
        self.dropRecord(key, expectedRevision);
        0
    }

    #[avm_sdk::method(name = "updateAkitaDAOEscrow")]
    pub fn updateAkitaDAOEscrow(&self, config: EscrowConfig) {
        if tx::sender() != dao_wallet_address(self.akitaDAO.value()) {
            avm_sdk::logged_err!("errNdao");
        }
        self.akitaDAOEscrow.set(config);
    }

    #[avm_sdk::method(name = "update", allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.value();
        if tx::sender() != dao_wallet_address(dao) {
            avm_sdk::logged_err!("errNdao");
        }
        let updatePlugin = get_plugin_app_list(dao).update;
        if global::caller_application_id().0 != updatePlugin {
            avm_sdk::logged_err!("errIupg");
        }
        self.version.set(newVersion);
    }

    #[avm_sdk::method(name = "updateAkitaDAO")]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        if tx::sender() != dao_wallet_address(self.akitaDAO.value()) {
            avm_sdk::logged_err!("errNdao");
        }
        self.akitaDAO.set(akitaDAO);
    }
}
