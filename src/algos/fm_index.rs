use alloc::vec::Vec;
use core::ops::Range;

use crate::{PackedStr, traits::PackedChar};

use super::bwt::symbol_starts;
use super::{Bwt, SuffixArray, bwt};

mod rank;

use rank::Rank;

/// A packed FM-index for counting and locating exact substring matches.
///
/// The BWT and rank checkpoints support backward search. The full suffix
/// array is retained to return positions directly in suffix-array order.
pub struct FmIndex<C, const BITS: u8>
where
    C: PackedChar<BITS>,
{
    transform: Bwt<C, BITS>,
    rows: Vec<usize>,
    starts: Vec<usize>,
    rank: Rank,
}

/// Builds a searchable index, taking ownership of the existing suffix offsets.
pub fn build_fm_index<C, const BITS: u8>(suffixes: SuffixArray<'_, C, BITS>) -> FmIndex<C, BITS>
where
    C: PackedChar<BITS>,
{
    let transform = bwt(&suffixes);
    let text = transform.symbols().as_packed_str();
    let counts = text.code_counts();
    let rank = Rank::new(text, &counts);
    FmIndex {
        transform,
        rows: suffixes.rows,
        starts: symbol_starts(&counts),
        rank,
    }
}

/// Finds the matching half-open row range in the index's suffix array.
///
/// Row zero denotes the empty suffix, so non-empty suffixes start at row one
/// here and at index zero in [`SuffixArray::as_ref`]. An empty pattern matches
/// every boundary, including the boundary after the last symbol.
pub fn search<C, const BITS: u8>(
    index: &FmIndex<C, BITS>,
    pattern: PackedStr<'_, C, BITS>,
) -> Range<usize>
where
    C: PackedChar<BITS>,
{
    let text = index.transform.symbols().as_packed_str();
    let mut rows = 0..index.rows.len();

    // If rows represent suffixes starting with P, LF maps occurrences of
    // code c in those rows to the contiguous interval for cP.
    for offset in (0..pattern.char_len()).rev() {
        let code = pattern.code_at(offset);
        let lo = index.transform.packed_boundary(rows.start);
        let hi = index.transform.packed_boundary(rows.end);
        let Some((lower, upper)) = index.rank.range(text, code, lo..hi) else {
            return 0..0;
        };
        let start = index.starts[usize::from(code)];
        rows = start + lower..start + upper;
        if rows.is_empty() {
            break;
        }
    }
    rows
}

/// Counts matching positions without allocating.
pub fn count<C, const BITS: u8>(index: &FmIndex<C, BITS>, pattern: PackedStr<'_, C, BITS>) -> usize
where
    C: PackedChar<BITS>,
{
    search(index, pattern).len()
}

/// Borrows matching offsets in suffix-array order, without allocating.
pub fn locate<'a, C, const BITS: u8>(
    index: &'a FmIndex<C, BITS>,
    pattern: PackedStr<'_, C, BITS>,
) -> &'a [usize]
where
    C: PackedChar<BITS>,
{
    &index.rows[search(index, pattern)]
}
