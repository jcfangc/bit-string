use crate::{BitStr, PackedStr, traits::PackedChar};

/// Returns the number of initial bits shared by the two views.
#[inline]
pub fn bit_common_prefix_len(left: BitStr<'_>, right: BitStr<'_>) -> usize {
    match left.first_differing_bit(&right) {
        Some((index, _)) => index,
        None => left.bit_len().min(right.bit_len()),
    }
}

/// Returns the number of initial packed symbols shared by the two views.
#[inline]
pub fn common_prefix_len<C: PackedChar<BITS>, const BITS: u8>(
    left: PackedStr<'_, C, BITS>,
    right: PackedStr<'_, C, BITS>,
) -> usize {
    bit_common_prefix_len(left.bit_view(), right.bit_view()) / usize::from(BITS)
}
