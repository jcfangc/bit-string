use alloc::{vec, vec::Vec};
use core::ops::Range;

use crate::{BitStr, PackedStr, WORD_BITS, low_mask, traits::PackedChar};

use super::bwt::{symbol_counts, symbol_starts};
use super::{Bwt, SuffixArray, bwt, code_at};

#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    target_feature = "avx2"
))]
mod rank_avx2;

/// A packed FM-index for counting and locating exact substring matches.
///
/// The BWT and rank checkpoints support backward search. The full suffix
/// array is retained to return positions directly in suffix-array order.
pub struct FmIndex<C: PackedChar<BITS>, const BITS: u8> {
    transform: Bwt<C, BITS>,
    rows: Vec<usize>,
    starts: Vec<usize>,
    rank: Rank,
}

/// Builds a searchable index, taking ownership of the existing suffix offsets.
pub fn build_fm_index<C: PackedChar<BITS>, const BITS: u8>(
    suffixes: SuffixArray<'_, C, BITS>,
) -> FmIndex<C, BITS> {
    let transform = bwt(&suffixes);
    let bits = transform.symbols.bits().as_bit_str();
    let counts = symbol_counts::<BITS>(bits);
    let rank = Rank::new::<BITS>(bits, &counts);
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
pub fn search<C: PackedChar<BITS>, const BITS: u8>(
    index: &FmIndex<C, BITS>,
    pattern: PackedStr<'_, C, BITS>,
) -> Range<usize> {
    let text = index.transform.symbols.bits().as_bit_str();
    let pattern_bits = pattern.bit_view();
    let mut rows = 0..index.rows.len();

    // If rows represent suffixes starting with P, LF maps occurrences of
    // code c in those rows to the contiguous interval for cP.
    for offset in (0..pattern.char_len()).rev() {
        let code = usize::from(code_at::<BITS>(pattern_bits, offset));
        let Some(slot) = index.rank.slots[code] else {
            return 0..0;
        };
        let start = index.starts[code];
        let lo = index.transform.packed_boundary(rows.start);
        let hi = index.transform.packed_boundary(rows.end);
        let (lower, upper) = index.rank.range::<BITS>(text, code, slot, lo..hi);
        rows = start + lower..start + upper;
        if rows.is_empty() {
            break;
        }
    }
    rows
}

/// Counts matching positions without allocating.
pub fn count<C: PackedChar<BITS>, const BITS: u8>(
    index: &FmIndex<C, BITS>,
    pattern: PackedStr<'_, C, BITS>,
) -> usize {
    search(index, pattern).len()
}

/// Borrows matching offsets in suffix-array order, without allocating.
pub fn locate<'a, C: PackedChar<BITS>, const BITS: u8>(
    index: &'a FmIndex<C, BITS>,
    pattern: PackedStr<'_, C, BITS>,
) -> &'a [usize] {
    &index.rows[search(index, pattern)]
}

struct Rank {
    slots: Vec<Option<usize>>,
    stride: usize,
    alphabet_len: usize,
    checkpoints: Vec<usize>,
}

impl Rank {
    fn new<const BITS: u8>(bits: BitStr<'_>, totals: &[usize]) -> Self {
        let mut alphabet_len = 0;
        let slots: Vec<_> = totals
            .iter()
            .map(|&total| {
                (total != 0).then(|| {
                    let slot = alphabet_len;
                    alphabet_len += 1;
                    slot
                })
            })
            .collect();
        // A checkpoint stores one counter per used symbol. Increase spacing
        // with the alphabet to bound the space used by the checkpoint table.
        let stride = 256.max(alphabet_len * 8);
        let len = bits.bit_len() / usize::from(BITS);
        let mut counts = vec![0; alphabet_len];
        let mut checkpoints = Vec::with_capacity((len / stride + 1) * alphabet_len);
        checkpoints.extend_from_slice(&counts);
        for index in 0..len {
            let code = usize::from(code_at::<BITS>(bits, index));
            counts[slots[code].expect("symbol must occur in the BWT")] += 1;
            if (index + 1) % stride == 0 {
                checkpoints.extend_from_slice(&counts);
            }
        }
        Self {
            slots,
            stride,
            alphabet_len,
            checkpoints,
        }
    }

    fn range<const BITS: u8>(
        &self,
        bits: BitStr<'_>,
        code: usize,
        slot: usize,
        range: Range<usize>,
    ) -> (usize, usize) {
        let lo = self.at::<BITS>(bits, code, slot, range.start);
        // As the search interval narrows, both boundaries often use the
        // same checkpoint. Count only the difference for the second rank.
        let hi = if range.start / self.stride == range.end / self.stride {
            lo + count_code::<BITS>(bits, code as u64, range.start, range.end)
        } else {
            self.at::<BITS>(bits, code, slot, range.end)
        };
        (lo, hi)
    }

    fn at<const BITS: u8>(&self, bits: BitStr<'_>, code: usize, slot: usize, end: usize) -> usize {
        let block = end / self.stride;
        let start = block * self.stride;
        self.checkpoints[block * self.alphabet_len + slot]
            + count_code::<BITS>(bits, code as u64, start, end)
    }
}

#[inline]
fn count_code<const BITS: u8>(bits: BitStr<'_>, code: u64, mut start: usize, end: usize) -> usize {
    if BITS == 1 {
        let window = bits.slice_from(start).slice_until(end - start);
        return if code == 0 {
            window.count_zeros()
        } else {
            window.count_ones()
        };
    }

    let width = usize::from(BITS);
    let lanes = WORD_BITS / width;
    let ones = low_mask(lanes * width) / low_mask(width);
    let high = ones << (width - 1);
    let low = high - ones;
    let repeated = code * ones;
    let mut count = 0;
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    if WORD_BITS.is_multiple_of(width) && end - start >= lanes * 4 {
        let offset = bits.start() + start * width;
        if offset.is_multiple_of(WORD_BITS) {
            let first_word = offset / WORD_BITS;
            let full_words = (end - start) / lanes;
            let words = &bits.source().words()[first_word..first_word + full_words];
            let (groups, _) = words.as_chunks::<4>();
            // SAFETY: This branch is compiled only with AVX2 enabled.
            count += unsafe { rank_avx2::count(groups, repeated, low, high) };
            start += groups.len() * 4 * lanes;
        }
    }
    while start < end {
        let take = lanes.min(end - start);
        let xor = bits.get_chunk(start * width) ^ repeated;
        // In each lane, adding its low-bit mask sets its high bit iff any
        // low bit was set. Mask the original high bits before adding to
        // prevent carries into adjacent symbols.
        let matches = !(((xor & low) + low) | xor) & high & low_mask(take * width);
        count += matches.count_ones() as usize;
        start += take;
    }
    count
}
