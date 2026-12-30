#![no_std]

use puya_sdk::{AssetId, Bytes, GlobalState, LocalState, OnCompletion, assert, global, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    puya_sdk::abort()
}

const SCALE: u64 = 100_000;
const SCALED_PI: u64 = 314_159;

pub trait CallCounter {
    fn counter(&self) -> GlobalState<u64> {
        GlobalState::new(b"counter")
    }

    fn name(&self) -> LocalState<Bytes> {
        LocalState::new(b"name")
    }

    fn base_increment_counter(&self) {
        let c = self.counter();
        c.set(c.value() + 1);
    }

    fn set_sender_nickname(&self, nickname: Bytes) {
        self.name().set(0u64, nickname);
    }
}

pub struct Simplish;
impl CallCounter for Simplish {}

impl Simplish {
    fn increment_counter(&self) {
        puya_sdk::log(Bytes::from_str("Incrementing counter!"));
        self.base_increment_counter();
    }

    fn call(&self, method_name: Bytes, num_app_args: u64) -> (Bytes, bool) {
        assert(num_app_args == 2);
        let radius = tx::app_arg(1).as_u64();

        let mut status = true;
        let result = if method_name == Bytes::from_str("circle_area") {
            itoa(circle_area(radius))
        } else if method_name == Bytes::from_str("circle_circumference") {
            itoa(circle_circumference(radius))
        } else if method_name == Bytes::from_str("circle_report") {
            let area = circle_area(radius);
            let circ = circle_circumference(radius);
            Bytes::from_str("Approximate area and circumference of circle with radius ")
                .concat(itoa(radius))
                .concat(Bytes::from_str(" = "))
                .concat(itoa(area))
                .concat(Bytes::from_str(", "))
                .concat(itoa(circ))
        } else {
            status = false;
            Bytes::from_str("unknown method name")
        };
        (result, status)
    }
}

fn circle_circumference(radius: u64) -> u64 {
    let two_pi = 2 * SCALED_PI;
    (radius * two_pi) / SCALE
}

fn circle_area(radius: u64) -> u64 {
    (radius * radius * SCALED_PI) / SCALE
}

fn itoa(i: u64) -> Bytes {
    let digits = Bytes::from_str("0123456789");
    let radix = digits.len();
    if i < radix {
        return digits.extract(i, 1);
    }
    itoa(i / radix).concat(digits.extract(i % radix, 1))
}

#[puya_macros::approval]
pub extern "C" fn approval() -> u64 {
    let s = Simplish;
    if tx::application_id() == 0 {
        s.counter().set(0);
        return 1;
    }
    let oca = tx::on_completion();
    let sender = tx::sender();
    if oca == OnCompletion::UpdateApplication as u64
        || oca == OnCompletion::DeleteApplication as u64
    {
        if oca == OnCompletion::DeleteApplication as u64 {
            let msg = Bytes::from_str("I was used ")
                .concat(itoa(s.counter().value()))
                .concat(Bytes::from_str(" time(s) before I died"));
            puya_sdk::log(msg);
        }
        return (global::creator_address() == sender) as u64;
    }

    if oca == OnCompletion::OptIn as u64 {
        if tx::num_app_args() > 0 {
            s.set_sender_nickname(tx::app_arg(0));
        }
        return 1;
    }
    if oca != OnCompletion::NoOp as u64 {
        return 0;
    }

    let num_app_args = tx::num_app_args();
    let (msg, result) = if num_app_args > 0 {
        s.call(tx::app_arg(0), num_app_args)
    } else if tx::num_assets() == 1 {
        let (bal, exists) = puya_sdk::intrinsics::asset_holding_balance(sender, AssetId(0));
        let m = if !exists {
            Bytes::from_str("You do not have any of the asset")
        } else {
            Bytes::from_str("You have asset balance: ").concat(itoa(bal))
        };
        (m, true)
    } else {
        (Bytes::from_str("not enough app args or foreign assets"), false)
    };
    puya_sdk::log(msg);
    s.increment_counter();
    result as u64
}

#[puya_macros::clear]
pub extern "C" fn clear() -> u64 {
    1
}
