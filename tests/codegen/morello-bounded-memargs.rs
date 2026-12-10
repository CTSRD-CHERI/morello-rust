// Check the C ABI coercions that must agree with Morello Clang.
// compile-flags: --target aarch64-unknown-freebsd-purecap -C no-prepopulate-passes
// needs-llvm-components: aarch64

#![crate_type = "lib"]
#![feature(no_core, lang_items)]
#![no_core]

#[lang = "sized"]
trait Sized {}
#[lang = "copy"]
trait Copy {}
impl<T> Copy for *const T {}
impl Copy for u64 {}

#[repr(C)]
pub struct OneCap {
    cap: *const u8,
}

#[repr(C)]
pub struct CapAndInt {
    cap: *const u8,
    value: u64,
}

#[repr(C)]
pub struct IntAndCap {
    value: u64,
    cap: *const u8,
}

#[repr(C)]
pub struct CapAndTwoInts {
    cap: *const u8,
    first: u64,
    second: u64,
}

#[repr(C)]
pub union CapOrInt {
    cap: *const u8,
    value: u64,
}

// CHECK-LABEL: define ptr addrspace(200) @return_one_cap(ptr addrspace(200)
#[no_mangle]
pub extern "C" fn return_one_cap(value: OneCap) -> OneCap {
    value
}

// CHECK-LABEL: define { ptr addrspace(200), i64 } @return_cap_and_int({ ptr addrspace(200), i64 }
#[no_mangle]
pub extern "C" fn return_cap_and_int(value: CapAndInt) -> CapAndInt {
    value
}

// CHECK-LABEL: define { i64, ptr addrspace(200) } @return_int_and_cap({ i64, ptr addrspace(200) }
#[no_mangle]
pub extern "C" fn return_int_and_cap(value: IntAndCap) -> IntAndCap {
    value
}

// CHECK-LABEL: define void @take_cap_and_two_ints(ptr addrspace(200) align 16
#[no_mangle]
pub extern "C" fn take_cap_and_two_ints(_: CapAndTwoInts) {}

// CHECK-LABEL: define ptr addrspace(200) @return_cap_or_int(ptr addrspace(200)
#[no_mangle]
pub extern "C" fn return_cap_or_int(value: CapOrInt) -> CapOrInt {
    value
}

// CHECK: "target-features"="{{.*}}+bounded-morello-memargs-callee
