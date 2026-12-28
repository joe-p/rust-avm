#![no_std]

use avm_sdk::{
    Address, Arc4Codec, Array, Bytes, DynamicBytes, FixedArray, String, UInt512, arc4, global,
    lsig,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct SimpleStruct {
    pub x: arc4::UInt64,
    pub y: arc4::UInt64,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct NestedStruct {
    pub header: arc4::UInt8,
    pub data: SimpleStruct,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct SimpleNamedTuple {
    pub a: arc4::UInt8,
    pub b: arc4::UInt64,
}

#[avm_macros::arc4_struct]
#[derive(Copy, Clone)]
pub struct OverwriteStruct {
    pub value: arc4::UInt8,
    pub dont_overwrite_me: arc4::Bool,
}

#[avm_macros::logicsig]
#[allow(clippy::too_many_arguments)]
pub fn args_complex(
    mut arg0: u64,
    mut arg1: Bytes,
    mut arg2: UInt512,
    mut arg3: String,
    mut arg4: bool,
    mut arg5: arc4::UInt8,
    mut arg6: arc4::UInt64,
    mut arg7: arc4::UInt128,
    mut arg8: Address,
    mut arg9: arc4::Bool,
    mut arg10: arc4::String,
    mut arg11: DynamicBytes,
    mut arg12: FixedArray<u8, 4>,
    mut arg13: SimpleStruct,
    mut arg14: NestedStruct,
    mut arg15: (arc4::UInt8, arc4::UInt64),
    mut arg16: SimpleNamedTuple,
    mut arg17: (u64, Bytes),
    mut arg18: (u64, (Bytes, u64)),
    mut arg19: OverwriteStruct,
    mut arg20: Array<arc4::UInt8>,
) -> bool {
    avm_sdk::assert(arg0 == lsig::arg(0).as_u64());
    avm_sdk::assert(arg1 == DynamicBytes::from_bytes(lsig::arg(1)).native());
    avm_sdk::assert(arg2.as_bytes() == lsig::arg(2));
    avm_sdk::assert(arg3 == arc4::String::from_bytes(lsig::arg(3)).native());
    avm_sdk::assert(arg4 == (lsig::arg(4).as_u64() != 0));
    avm_sdk::assert(arg5.as_bytes() == lsig::arg(5));
    avm_sdk::assert(arg6.as_bytes() == lsig::arg(6));
    avm_sdk::assert(arg7.as_bytes() == lsig::arg(7));
    avm_sdk::assert(arg8.as_bytes() == lsig::arg(8));
    avm_sdk::assert(arg9.as_bytes() == lsig::arg(9));
    avm_sdk::assert(arg10.as_bytes() == lsig::arg(10));
    avm_sdk::assert(arg11.as_bytes() == lsig::arg(11));
    avm_sdk::assert(arg12.arc4_encode() == lsig::arg(12));
    avm_sdk::assert(arg13.arc4_encode() == lsig::arg(13));
    avm_sdk::assert(arg14.arc4_encode() == lsig::arg(14));
    avm_sdk::assert(arg15.arc4_encode() == lsig::arg(15));
    let raw16 = <(arc4::UInt8, arc4::UInt64)>::arc4_decode(lsig::arg(16));
    avm_sdk::assert(arg16.a == raw16.0);
    avm_sdk::assert(arg16.b == raw16.1);
    let raw17 = <(u64, Bytes)>::arc4_decode(lsig::arg(17));
    avm_sdk::assert(arg17.0 == raw17.0);
    avm_sdk::assert(arg17.1 == raw17.1);
    let raw18 = <(u64, (Bytes, u64))>::arc4_decode(lsig::arg(18));
    avm_sdk::assert(arg18.0 == raw18.0);
    avm_sdk::assert(arg18.1.0 == raw18.1.0);
    avm_sdk::assert(arg18.1.1 == raw18.1.1);
    avm_sdk::assert(arg19.arc4_encode() == lsig::arg(19));
    avm_sdk::assert(arg20.arc4_encode() == lsig::arg(20));

    arg0 += 1;
    arg1 = arg1.concat(Bytes::from_str("!"));
    arg2 = arg2 + UInt512::from_u64(1);
    arg3 = String::from_str("hello_").concat(arg3);
    arg4 = !arg4;
    arg5 = arc4::UInt8::from_u64(arg5.as_u64() + 1);
    arg6 = arc4::UInt64::from_u64(arg6.as_u64() + 1);
    arg7 = arc4::UInt128::from_biguint(arg7.as_biguint() + UInt512::from_u64(1));
    arg8 = global::zero_address();
    arg9 = arc4::Bool::new(!arg9.native());
    arg10 = arc4::String::from_native(arg10.native().concat(String::from_str(" world")));
    arg11 = DynamicBytes::new(arg11.native().concat(Bytes::from_slice(&[0x00])));
    arg12.set(0, 0xFF);
    arg13 = SimpleStruct {
        x: arc4::UInt64::from_u64(arg13.x.as_u64() + 1),
        y: arg13.y,
    };
    arg14 = NestedStruct {
        header: arc4::UInt8::from_u64(arg14.header.as_u64() + 1),
        data: arg14.data,
    };
    arg15 = (
        arc4::UInt8::from_u64(arg15.0.as_u64() + 1),
        arc4::UInt64::from_u64(arg15.1.as_u64() + 1),
    );
    arg16 = SimpleNamedTuple {
        a: arc4::UInt8::from_u64(arg16.a.as_u64() + 1),
        b: arc4::UInt64::from_u64(arg16.b.as_u64() + 1),
    };
    arg17 = (arg17.0 + 1, arg17.1.concat(Bytes::from_str("!")));
    arg18 = (
        arg18.0 + 1,
        (arg18.1.0.concat(Bytes::from_str("!")), arg18.1.1 + 1),
    );
    arg19 = OverwriteStruct {
        value: arc4::UInt8::from_u64(arg19.value.as_u64() + 1),
        dont_overwrite_me: arc4::Bool::new(!arg19.dont_overwrite_me.native()),
    };
    arg20.push(arc4::UInt8::from_u64(0xFF));

    avm_sdk::assert(arg0 > 0);
    avm_sdk::assert(arg1.len() > 0);
    avm_sdk::assert(arg2 > UInt512::from_u64(0));
    avm_sdk::assert(arg3.as_bytes().len() > 0);
    avm_sdk::assert(arg5.as_u64() > 0);
    avm_sdk::assert(arg6.as_u64() > 0);
    avm_sdk::assert(arg7.as_biguint() > UInt512::from_u64(0));
    avm_sdk::assert(arg8 == global::zero_address());
    avm_sdk::assert(arg10.native().as_bytes().len() > 0);
    avm_sdk::assert(arg11.len() > 0);
    avm_sdk::assert(arg12.get(0) == 0xFF);
    avm_sdk::assert(arg13.x.as_u64() > 0);
    avm_sdk::assert(arg14.header.as_u64() > 0);
    avm_sdk::assert(arg15.0.as_u64() > 0);
    avm_sdk::assert(arg16.a.as_u64() > 0);
    avm_sdk::assert(arg17.0 > 0);
    avm_sdk::assert(arg17.1.len() > 0);
    avm_sdk::assert(arg18.0 > 0);
    avm_sdk::assert(arg18.1.0.len() > 0);
    avm_sdk::assert(arg18.1.1 > 0);
    avm_sdk::assert(arg19.value.as_u64() > 0);
    avm_sdk::assert(arg20.len() > 0);

    let mut total = arg0 + arg5.as_u64() + arg6.as_u64() + arg15.1.as_u64();
    total += arg16.b.as_u64() + arg17.0 + arg18.0 + arg18.1.1;
    if arg4 {
        total += arg1.len();
    }
    avm_sdk::assert(total > 0);
    arg9.native()
}
