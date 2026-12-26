use alloc::{vec, vec::Vec};

use crate::{BitStr, PackedStr, traits::PackedChar};

use super::SuffixArray;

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
pub fn common_prefix_len<C, const BITS: u8>(
    left: PackedStr<'_, C, BITS>,
    right: PackedStr<'_, C, BITS>,
) -> usize
where
    C: PackedChar<BITS>,
{
    bit_common_prefix_len(left.bit_view(), right.bit_view()) / usize::from(BITS)
}

/// Computes adjacent longest common prefixes in suffix-array order.
///
/// The first length is zero. Each subsequent length compares that suffix to
/// its lexicographic predecessor. [Kasai's algorithm](https://doi.org/10.1007/3-540-48194-X_17)
/// reuses the previous match's length minus one when stepping one symbol
/// forward in the source.
pub fn lcp_array<C, const BITS: u8>(suffixes: &SuffixArray<'_, C, BITS>) -> Vec<usize>
where
    C: PackedChar<BITS>,
{
    let rows = suffixes.as_ref();
    let mut inverse = vec![0; rows.len()];
    for (row, &offset) in rows.iter().enumerate() {
        inverse[offset] = row;
    }
    let text = suffixes.text;
    let mut result = vec![0; rows.len()];
    let mut shared = 0;
    for (offset, &row) in inverse.iter().enumerate() {
        if row == 0 {
            shared = 0;
            continue;
        }
        let previous = rows[row - 1];
        shared += common_prefix_len(
            text.slice_from(offset + shared),
            text.slice_from(previous + shared),
        );
        result[row] = shared;
        shared = shared.saturating_sub(1);
    }
    result
}
