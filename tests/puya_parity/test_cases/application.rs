#![no_std]

use puya_sdk::{
    AppId, Bytes, GlobalState, LocalState, assert, contract, global, init, tx,
};

#[contract]
pub struct Reference {
    int_1: GlobalState<u64>,
    bytes_1: GlobalState<Bytes>,
    bytes_2: GlobalState<Bytes>,
    int_l1: LocalState<u64>,
    int_l2: LocalState<u64>,
    int_l3: LocalState<u64>,
    bytes_l1: LocalState<Bytes>,
    bytes_l2: LocalState<Bytes>,
    bytes_l3: LocalState<Bytes>,
    bytes_l4: LocalState<Bytes>,
}

#[contract]
impl Reference {
    #[init]
    pub fn init(&mut self) {
        self.int_1.set(0);
        self.bytes_1.set(Bytes::empty());
        self.bytes_2.set(Bytes::empty());
    }

    pub fn approval_program(&mut self) -> bool {
        assert(AppId(1).to_bool() == AppId(2).to_bool());
        if tx::num_app_args() == 1 {
            if tx::app_arg(0) == Bytes::from_str("validate") {
                self.validate_app(global::current_application_id());
            } else {
                assert(false);
            }
        }
        true
    }

    fn validate_app(&self, app: AppId) {
        assert(!tx::sender().is_opted_in_app(app));
        assert(app.creator() == global::creator_address());
        assert(app.global_num_uint() == 1);
        assert(app.global_num_byte_slice() == 2);
        assert(app.local_num_uint() == 3);
        assert(app.local_num_byte_slice() == 4);
        assert(app.approval_program().to_bool());
        assert(app.clear_state_program().to_bool());
        assert(app == global::current_application_id());
        assert(app.address() == global::current_application_address());
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}
