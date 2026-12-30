#![no_std]

use puya_sdk::arc4::{self, AbiCall, AbiPayment, InnerTxnFee};
use puya_sdk::{Address, AppId, String, assert, assert_msg, global};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const ERR_WRONG_PROPOSAL_STATUS: &str = "Wrong Proposal Status or finalized";
const ERR_VOTER_NOT_FOUND: &str = "Voter not found";

#[puya_sdk::contract]
pub struct AbiCallErgonomics;

#[puya_sdk::contract]
impl AbiCallErgonomics {
    /// Calls a callee with >3 ARC-4 arguments using the tuple-based variadic API.
    #[puya_sdk::method]
    pub fn call_many_args(
        &self,
        app: AppId,
        a: u64,
        b: u64,
        c: u64,
        d: u64,
    ) -> u64 {
        assert_msg!(a > 0, "a must be positive");
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::sum5);
        AbiCall::new(app, sel)
            .args((a, b, c, d, arc4::String::from_str("ok")))
            .submit_ret::<u64>()
    }

    /// Emits two accompanying payment arguments followed by the app call in one inner group.
    #[puya_sdk::method]
    pub fn call_with_payments(
        &self,
        app: AppId,
        voting_address: Address,
        receiver: Address,
        amount: u64,
    ) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::subscribe);
        AbiCall::new(app, sel)
            .args((voting_address,))
            .txns((
                AbiPayment::new(receiver, amount),
                AbiPayment::new(receiver, amount + 1),
            ))
            .submit();
    }

    /// Emits a call with an explicit custom fee.
    #[puya_sdk::method]
    pub fn call_with_custom_fee(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::unsubscribe);
        AbiCall::new(app, sel)
            .fee(InnerTxnFee::Exact(global::min_txn_fee() * 2))
            .submit();
    }

    /// Decodes the return value, receipt metadata, and checks the result with an assertion message.
    #[puya_sdk::method]
    pub fn call_with_return_and_assertion(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::echo);
        let (result, receipt) = AbiCall::new(app, sel)
            .args((7u64,))
            .fee(InnerTxnFee::Pooled)
            .submit_ret_receipt::<u64>();
        assert(receipt.group_size == 1);
        assert(receipt.app_call_group_index == 0);
        assert_msg!(result == 8, "unexpected echo result");
    }

    /// Calls a callee returning an ARC-65 error string and handles it with the match macro.
    #[puya_sdk::method]
    pub fn call_with_arc65_error(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::vote_proposal);
        let error = AbiCall::new(app, sel)
            .args((1u64,))
            .submit_ret::<String>();
        puya_sdk::match_arc65_error!(
            error,
            ERR_WRONG_PROPOSAL_STATUS => puya_sdk::abort(),
            ERR_VOTER_NOT_FOUND => puya_sdk::abort(),
            _ => puya_sdk::abort(),
            ok => assert(error == String::empty()),
        );
    }

    /// Uses the receipt metadata helpers for a created app/asset and `gitxn` return read.
    #[puya_sdk::method]
    pub fn call_return_at_group_index(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::create_and_echo);
        let receipt = AbiCall::new(app, sel)
            .txns((AbiPayment::new(global::current_application_address(), 0),))
            .submit_receipt();
        let echoed = receipt.return_value::<u64>();
        assert_msg!(echoed == receipt.app_call_group_index, "group index mismatch");
    }

    /// Exercises tuple-based calls and explicit fee modes.
    #[puya_sdk::method]
    pub fn call_free_functions(&self, app: AppId, receiver: Address, amount: u64) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::noop);
        AbiCall::new(app, sel).args((1u64, 2u64)).submit();
        AbiCall::new(app, sel)
            .args((3u64, 4u64))
            .fee(InnerTxnFee::min_fee())
            .submit();
        AbiCall::new(app, sel)
            .args((5u64, 6u64))
            .exact_fee(0)
            .txns((
                AbiPayment::new(receiver, amount)
                    .fee(InnerTxnFee::Pooled)
                    .exact_fee(0),
            ))
            .submit();
    }

    /// Exercises ARC-65 error constructors and predicates.
    #[puya_sdk::method]
    pub fn arc65_helper_predicates(&self, error: String) -> bool {
        assert(
            error == arc4::arc65_error(ERR_WRONG_PROPOSAL_STATUS)
                || arc4::is_arc65_error_msg(error, ERR_VOTER_NOT_FOUND)
                || arc4::is_arc65_error(error),
        );
        arc4::is_arc65_error_msg(error, ERR_WRONG_PROPOSAL_STATUS)
    }

    /// Reads created-app/asset metadata from a call receipt.
    #[puya_sdk::method]
    pub fn call_and_read_created_ids(&self, app: AppId) {
        let sel = puya_sdk::arc4::method_selector(<TestCasesAbiCallErgonomicsAbiMarker as TestCasesAbiCallErgonomicsAbi>::create);
        let receipt = AbiCall::new(app, sel).submit_receipt();
        let created_app = receipt.created_application_id();
        let created_asset = receipt.created_asset_id();
        assert_msg!(created_app.0 == 0, "expected no created app");
        assert_msg!(created_asset.0 == 0, "expected no created asset");
    }
}

// ============================================================================
// ABI traits inferred from method signatures (`arc4::method_selector`)
// ============================================================================
#[allow(dead_code, non_snake_case)]
#[puya_sdk::contract]
pub trait TestCasesAbiCallErgonomicsAbi {
    #[puya_sdk::method(name = "sum5")]
    fn sum5(&self, arg0: u64, arg1: u64, arg2: u64, arg3: u64, arg4: puya_sdk::String) -> u64;
    #[puya_sdk::method(name = "subscribe")]
    fn subscribe(&self, arg0: puya_sdk::Address, arg1: puya_sdk::gtxn::PaymentTxn, arg2: puya_sdk::gtxn::PaymentTxn);
    #[puya_sdk::method(name = "unsubscribe")]
    fn unsubscribe(&self);
    #[puya_sdk::method(name = "echo")]
    fn echo(&self, arg0: u64) -> u64;
    #[puya_sdk::method(name = "vote_proposal")]
    fn vote_proposal(&self, arg0: u64) -> puya_sdk::String;
    #[puya_sdk::method(name = "create_and_echo")]
    fn create_and_echo(&self) -> u64;
    #[puya_sdk::method(name = "noop")]
    fn noop(&self, arg0: u64, arg1: u64);
    #[puya_sdk::method(name = "create")]
    fn create(&self) -> u64;
}

#[allow(dead_code, non_camel_case_types)]
struct TestCasesAbiCallErgonomicsAbiMarker;
impl TestCasesAbiCallErgonomicsAbi for TestCasesAbiCallErgonomicsAbiMarker {}

