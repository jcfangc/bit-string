use alloc::{vec, vec::Vec};

use crate::{BitStr, PackedStr, traits::PackedChar};

use super::common_prefix_len;

mod sais;
use sais::build_rows;

/// Sorted non-empty suffixes of a borrowed bit view.
///
/// `as_ref()` borrows the offsets in lexicographic order. Each offset counts
/// bits from the start of the input view, even for an unaligned view.
pub struct BitSuffixArray<'a> {
    text: BitStr<'a>,
    rows: Vec<usize>,
}

impl AsRef<[usize]> for BitSuffixArray<'_> {
    fn as_ref(&self) -> &[usize] {
        debug_assert_eq!(self.rows[0], self.text.bit_len());
        &self.rows[1..]
    }
}

/// Sorted non-empty suffixes of a borrowed packed view.
///
/// Use `as_ref()` to obtain the suffix offsets in lexicographic order. The
/// index retains its source view so BWT and LCP construction use the same text.
pub struct SuffixArray<'a, C: PackedChar<BITS>, const BITS: u8> {
    pub(super) text: PackedStr<'a, C, BITS>,
    // Internal row 0 is the virtual sentinel suffix. Keeping it here lets
    // BWT and FM-index traversal use the same row numbers.
    pub(super) rows: Vec<usize>,
}

impl<C: PackedChar<BITS>, const BITS: u8> AsRef<[usize]> for SuffixArray<'_, C, BITS> {
    fn as_ref(&self) -> &[usize] {
        &self.rows[1..]
    }
}

/// Orders non-empty suffixes by numeric symbol code using packed
/// [SA-IS](https://doi.org/10.1109/DCC.2009.42) induced sorting.
///
/// Prefix comparisons read the packed source directly. Construction uses
/// linear auxiliary space for offsets, temporary keys and recursive names.
/// The returned offsets count symbols from the start of `text`.
pub fn suffix_array<C: PackedChar<BITS>, const BITS: u8>(
    text: PackedStr<'_, C, BITS>,
) -> SuffixArray<'_, C, BITS> {
    SuffixArray {
        text,
        rows: build_rows::<BITS>(text.bit_view()),
    }
}

/// Builds a suffix array using the same constructor as [`suffix_array`]
/// with one bit per symbol. The empty suffix stays in the allocation so
/// borrowing the sorted offsets requires no copying.
///
/// ```
/// use bit_string::{BitString, algos};
///
/// let bits = BitString::try_from("101").unwrap();
/// let suffixes = algos::bit_suffix_array(bits.as_bit_str());
/// assert_eq!(suffixes.as_ref(), &[1, 2, 0]);
/// ```
pub fn bit_suffix_array(text: BitStr<'_>) -> BitSuffixArray<'_> {
    BitSuffixArray {
        text,
        rows: build_rows::<1>(text),
    }
}

/// Computes adjacent longest common prefixes in suffix-array order.
///
/// The first length is zero. Each subsequent length compares that suffix to
/// its lexicographic predecessor. [Kasai's algorithm](https://doi.org/10.1007/3-540-48194-X_17)
/// reuses the previous match's length minus one when stepping one symbol
/// forward in the source.
pub fn lcp_array<C: PackedChar<BITS>, const BITS: u8>(
    suffixes: &SuffixArray<'_, C, BITS>,
) -> Vec<usize> {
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

#[cfg(test)]
mod tests_for_bit_suffix_array;
