use rustc_abi::{Abi, Primitive};

use crate::abi::call::{ArgAbi, CastTarget, FnAbi, Reg, RegKind, Uniform};
use crate::abi::{HasDataLayout, TyAbiInterface, TyAndLayout};

/// Indicates the variant of the AArch64 ABI we are compiling for.
/// Used to accommodate Apple and Microsoft's deviations from the usual AAPCS ABI.
///
/// Corresponds to Clang's `AArch64ABIInfo::ABIKind`.
#[derive(Copy, Clone, PartialEq)]
pub enum AbiKind {
    AAPCS,
    AAPCSMorello,
    DarwinPCS,
    Win64,
}

/// Recursively checks if a type is a capability or a structural composite containing one.
fn is_or_contains_capabilities<'a, Ty, C>(cx: &C, layout: TyAndLayout<'a, Ty>) -> bool
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    if matches!(layout.abi, Abi::Scalar(scalar) if matches!(scalar.primitive(), Primitive::Pointer(_)))
        || matches!(layout.abi, Abi::ScalarPair(a, b) if matches!(a.primitive(), Primitive::Pointer(_)) || matches!(b.primitive(), Primitive::Pointer(_)))
    {
        return true;
    }
    // Check if the layout of the arg is a Composite Type containing capabilities
    if layout.is_aggregate() {
        for i in 0..layout.fields.count() {
            if is_or_contains_capabilities(cx, layout.field(cx, i)) {
                return true;
            }
        }
    }
    false
}

// Clang's Morello ABI passes a capability-containing composite in up to two
// capability register slots. An integer may occupy only the low eight bytes of
// a slot: the upper eight bytes hold the capability's permissions. Check every
// field, including alternate fields of a union, before using this coercion.
fn fits_morello_capability_slots<'a, Ty, C>(
    cx: &C,
    layout: TyAndLayout<'a, Ty>,
    offset: u64,
    slots: &mut [bool; 2],
) -> bool
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    if layout.memory_size.bytes() == 0 {
        return true;
    }
    let check_scalar = |scalar: rustc_abi::Scalar, offset: u64, slots: &mut [bool; 2]| {
        let size = scalar.memory_size(cx).bytes();
        if matches!(scalar.primitive(), Primitive::Pointer(_)) {
            if offset % 16 != 0 || offset / 16 >= 2 {
                return false;
            }
            slots[(offset / 16) as usize] = true;
            true
        } else {
            offset % 16 + size <= 8
        }
    };

    if layout.fields.count() == 0 {
        return match layout.abi {
            Abi::Scalar(scalar) => check_scalar(scalar, offset, slots),
            Abi::ScalarPair(a, b) => {
                let b_offset = a.memory_size(cx).align_to(b.align(cx).abi).bytes();
                check_scalar(a, offset, slots) && check_scalar(b, offset + b_offset, slots)
            }
            _ => false,
        };
    }

    (0..layout.fields.count()).all(|i| {
        fits_morello_capability_slots(
            cx,
            layout.field(cx, i),
            offset + layout.fields.offset(i).bytes(),
            slots,
        )
    })
}

fn morello_capability_cast<'a, Ty, C>(cx: &C, layout: TyAndLayout<'a, Ty>) -> Option<CastTarget>
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    let size = layout.memory_size.bytes();
    if size == 0 || size > 32 {
        return None;
    }
    let mut slots = [false; 2];
    if !fits_morello_capability_slots(cx, layout, 0, &mut slots) || !slots.contains(&true) {
        return None;
    }
    let first = if slots[0] { Reg::capability() } else { Reg::i64() };
    if size <= 16 {
        Some(first.into())
    } else {
        let second = if slots[1] { Reg::capability() } else { Reg::i64() };
        Some(CastTarget::pair(first, second))
    }
}

fn is_homogeneous_aggregate<'a, Ty, C>(cx: &C, arg: &mut ArgAbi<'a, Ty>) -> Option<Uniform>
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    arg.layout.homogeneous_aggregate(cx).ok().and_then(|ha| ha.unit()).and_then(|unit| {
        let size = arg.layout.memory_size;

        // Ensure we have at most four uniquely addressable members.
        if size > unit.size.checked_mul(4, cx).unwrap() {
            return None;
        }

        let valid_unit = match unit.kind {
            RegKind::Integer => false,
            RegKind::Float => true,
            RegKind::Vector => size.bits() == 64 || size.bits() == 128,
            RegKind::Capability => false,
        };

        valid_unit.then_some(Uniform { unit, total: size })
    })
}

fn classify_ret<'a, Ty, C>(cx: &C, ret: &mut ArgAbi<'a, Ty>, kind: AbiKind)
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    if !ret.layout.is_aggregate() {
        if kind == AbiKind::DarwinPCS {
            // On Darwin, when returning an i8/i16, it must be sign-extended to 32 bits,
            // and likewise a u8/u16 must be zero-extended to 32-bits.
            // See also: <https://developer.apple.com/documentation/xcode/writing-arm64-code-for-apple-platforms#Pass-Arguments-to-Functions-Correctly>
            ret.extend_integer_width_to(32)
        }
        return;
    }
    if let Some(uniform) = is_homogeneous_aggregate(cx, ret) {
        ret.cast_to(uniform);
        return;
    }
    if kind == AbiKind::AAPCSMorello && is_or_contains_capabilities(cx, ret.layout) {
        if let Some(cast) = morello_capability_cast(cx, ret.layout) {
            ret.cast_to(cast);
        } else {
            ret.make_indirect();
        }
        return;
    }
    let size = ret.layout.memory_size;
    let bits = size.bits();
    if bits <= 128 {
        ret.cast_to(Uniform { unit: Reg::i64(), total: size });
        return;
    }
    ret.make_indirect();
}

fn classify_arg<'a, Ty, C>(cx: &C, arg: &mut ArgAbi<'a, Ty>, kind: AbiKind)
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    if !arg.layout.is_aggregate() {
        if kind == AbiKind::DarwinPCS {
            // On Darwin, when passing an i8/i16, it must be sign-extended to 32 bits,
            // and likewise a u8/u16 must be zero-extended to 32-bits.
            // See also: <https://developer.apple.com/documentation/xcode/writing-arm64-code-for-apple-platforms#Pass-Arguments-to-Functions-Correctly>
            arg.extend_integer_width_to(32);
        }
        return;
    }
    if let Some(uniform) = is_homogeneous_aggregate(cx, arg) {
        arg.cast_to(uniform);
        return;
    }
    if kind == AbiKind::AAPCSMorello && is_or_contains_capabilities(cx, arg.layout) {
        if let Some(cast) = morello_capability_cast(cx, arg.layout) {
            arg.cast_to(cast);
        } else {
            arg.make_indirect();
        }
        return;
    }
    let size = arg.layout.memory_size;
    let align = if kind == AbiKind::AAPCS {
        // When passing small aggregates by value, the AAPCS ABI mandates using the unadjusted
        // alignment of the type (not including `repr(align)`).
        // This matches behavior of `AArch64ABIInfo::classifyArgumentType` in Clang.
        // See: <https://github.com/llvm/llvm-project/blob/5e691a1c9b0ad22689d4a434ddf4fed940e58dec/clang/lib/CodeGen/TargetInfo.cpp#L5816-L5823>
        arg.layout.unadjusted_abi_align
    } else {
        arg.layout.align.abi
    };
    if size.bits() <= 128 {
        if align.bits() == 128 {
            arg.cast_to(Uniform { unit: Reg::i128(), total: size });
        } else {
            arg.cast_to(Uniform { unit: Reg::i64(), total: size });
        }
        return;
    }
    arg.make_indirect();
}

pub fn compute_abi_info<'a, Ty, C>(cx: &C, fn_abi: &mut FnAbi<'a, Ty>, kind: AbiKind)
where
    Ty: TyAbiInterface<'a, C> + Copy,
    C: HasDataLayout,
{
    if !fn_abi.ret.is_ignore() {
        classify_ret(cx, &mut fn_abi.ret, kind);
    }

    for arg in fn_abi.args.iter_mut() {
        if arg.is_ignore() {
            continue;
        }
        classify_arg(cx, arg, kind);
    }
}
