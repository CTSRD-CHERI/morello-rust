// Check that memory arguments use the bounded C9 capability at both ends of a call.
// compile-flags: --target aarch64-unknown-freebsd-purecap -C opt-level=0
// needs-llvm-components: aarch64

#![crate_type = "lib"]
#![feature(no_core, lang_items)]
#![no_core]

#[lang = "sized"]
trait Sized {}
#[lang = "copy"]
trait Copy {}
impl Copy for u64 {}

// CHECK-LABEL: ninth:
// CHECK: ldr x0, [c9]
#[no_mangle]
pub extern "C" fn ninth(
    _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, value: u64,
) -> u64 {
    value
}

extern "C" {
    fn foreign_ninth(
        _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64,
    ) -> u64;
}

// CHECK-LABEL: call_ninth:
// CHECK: scbnds c9,
// CHECK: bl foreign_ninth
#[no_mangle]
pub unsafe extern "C" fn call_ninth(
    a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64,
) -> u64 {
    foreign_ninth(a, b, c, d, e, f, g, h, i)
}
