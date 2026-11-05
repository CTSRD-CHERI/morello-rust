// ignore-debug: the debug assertions get in the way
// no-system-llvm
// compile-flags: -O
#![crate_type="lib"]

#[no_mangle]
pub fn get_len() -> usize {
    // CHECK-LABEL: @get_len
    // CHECK-NEXT: start:
    // CHECK-NEXT: tail call void @__rust_no_alloc_shim_is_unstable_v2()
    // CHECK-NEXT: ret i{{[0-9]+}} 3
    [1, 2, 3].iter().collect::<Vec<_>>().len()
}
