//! Packed SA-IS. A leftmost S-type (LMS) position is an S position with
//! an L predecessor. Sorting just these suffixes gives enough seeds to
//! induce all other rows. A virtual sentinel follows the real symbols.
//!
//! Direct prefix ordering can skip both the first full induction and
//! recursion. In a sweep of 1,048,576 symbols at widths 1–8, no random
//! or period-seven input needed recursion. Of the 48 inputs across six
//! families, 31 still needed it, including every near-periodic input.
//! Exact comparisons decide which path to take, with no input hint.
//!
//! In three single-threaded runs on a Xeon E5-2686 v4 (AVX2 + BMI2),
//! 142 of 144 construction medians beat both libsais index widths.
//! Taking the median across runs for each input gave a geometric mean
//! speedup of 1.70× over the faster peer. Inputs were already packed
//! for this constructor and byte-encoded for libsais. These measurements
//! cover construction through the returned offsets, excluding input setup.

use crate::algos::code_at;
use crate::{BitStr, BitString};
use alloc::{vec, vec::Vec};

mod classify;
mod compact;
mod induction;
mod lms;
mod reduced;
mod wide;

use classify::{Classification, classify, lms_masks};

// Include the sentinel in the row count. Each LMS consumes a disjoint
// L-to-S pair, so fitting the count in u32 also leaves a free high bit
// for predecessor tags in every reduced text.
fn packed_row_count(len: usize) -> Option<u32> {
    assert!(
        len < isize::MAX as usize / size_of::<usize>(),
        "suffix array exceeds the maximum allocation size"
    );
    u32::try_from(len + 1).ok()
}

pub(super) fn build_rows<const BITS: u8>(bits: BitStr<'_>) -> Vec<usize> {
    let len = bits.bit_len() / usize::from(BITS);
    if len == 0 {
        return vec![0];
    }
    let Some(row_count) = packed_row_count(len) else {
        return wide::build::<BITS>(bits);
    };

    // With a wide alphabet, there may be more ordered pairs p < c than
    // rows. Try a bounded prefix sort before setting up induction, then
    // track only occupied pairs if the prefixes did not settle the order.
    let alphabet = 1usize << BITS;
    let sparse = BITS >= 7 && len < alphabet * (alphabet - 1) / 2;
    if sparse && let Some(rows) = compact::short_order::<BITS>(bits) {
        return rows;
    }

    let Classification {
        mut lms, counts, ..
    } = classify::packed::selected::<BITS>(bits);
    let rows = if lms.len() == 1 {
        single_lms(row_count as usize, |i| {
            if i == len {
                0
            } else {
                usize::from(code_at::<BITS>(bits, i)) + 1
            }
        })
    } else {
        let mut rows = vec![0; row_count as usize];
        order_lms::<BITS>(bits, &mut lms, &mut rows);
        let code = |i| induction::predecessor::<BITS>(bits, i);
        if sparse {
            induction::by_bucket::<true>(code, &counts, &lms, &mut rows);
        } else {
            induction::by_bucket::<false>(code, &counts, &lms, &mut rows);
        }
        rows
    };
    rows.into_iter().map(|i| i as usize).collect()
}

/// A packed prefix can settle the order of whole LMS suffixes. On a
/// tie that exceeds the comparison budget, name the LMS substrings
/// instead. Repeated names need the order of the remaining names too.
fn order_lms<const BITS: u8>(bits: BitStr<'_>, lms: &mut Vec<u32>, rows: &mut [u32]) {
    let len = lms.len();
    if !lms::suffixes::try_sort::<BITS>(bits, lms, rows) {
        let (names, count) = lms::representatives::<BITS>(bits, lms, rows);
        if count < len {
            let mut order = reduced::sort(&names, count);
            for i in &mut order {
                *i = lms[*i as usize];
            }
            *lms = order;
            return;
        }
    }
    lms.copy_from_slice(&rows[..len]);
}

/// If the sentinel is the only LMS position, all real S positions
/// precede all real L positions. Their suffixes increase from the left
/// and from the right respectively. L precedes S within a code bucket.
fn single_lms<T: Ord>(len: usize, symbol: impl Fn(usize) -> T) -> Vec<u32> {
    let mut order = Vec::with_capacity(len);
    let mut left = 0;
    let mut right = len - 1;
    while left < right {
        if symbol(left) < symbol(right) {
            order.push(left as u32);
            left += 1;
        } else {
            order.push(right as u32);
            right -= 1;
        }
    }
    order.push(left as u32);
    order
}

// The row storage is specialized by the maximum representable offset.
// In each monomorphization these conversions are just integer casts.
trait Index: Copy + Eq {
    const ZERO: Self;
    const EMPTY: Self;
    fn from_usize(index: usize) -> Self;
    fn as_usize(self) -> usize;
}

impl Index for usize {
    const ZERO: Self = 0;
    const EMPTY: Self = usize::MAX;
    #[inline]
    fn from_usize(index: usize) -> Self {
        index
    }
    #[inline]
    fn as_usize(self) -> usize {
        self
    }
}

impl Index for u32 {
    const ZERO: Self = 0;
    const EMPTY: Self = u32::MAX;
    #[inline]
    fn from_usize(index: usize) -> Self {
        debug_assert!(index < u32::MAX as usize);
        index as u32
    }
    #[inline]
    fn as_usize(self) -> usize {
        self as usize
    }
}

/// Ordinary SA-IS is shared by wide input positions and unresolved
/// recursive buckets. The caller supplies the appropriate induction pass.
fn sais_with_buckets<I: Index>(
    classification: Classification<I>,
    equal: impl Fn(usize, usize, usize) -> bool,
    sort_reduced: impl FnOnce(&[I], usize) -> Vec<I>,
    induce_rows: impl Fn(&BitString, &[usize], &[I], &mut [I], &mut [I]),
) -> Vec<I> {
    let Classification {
        s_type,
        mut lms,
        counts,
    } = classification;
    let len = s_type.bit_len();
    if len == 1 {
        return vec![I::ZERO];
    }

    let mut rows = vec![I::EMPTY; len];
    let mut buckets = vec![I::ZERO; counts.len()];
    induce_rows(&s_type, &counts, &lms, &mut rows, &mut buckets);

    // The first induction sorts LMS substrings. Compact those rows in
    // place by consulting a single bit per suffix.
    let lms_words: Vec<_> = lms_masks(&s_type).collect();
    let mut sorted_len = 0;
    for row in 0..len {
        let index = rows[row].as_usize();
        if lms_words[index / 64] & (1 << (index % 64)) != 0 {
            rows[sorted_len] = rows[row];
            sorted_len += 1;
        }
    }

    // LMS positions are never adjacent. Store lengths in unused SA slots
    // indexed by half the source offset, then overwrite them with names.
    let (sorted_lms, names) = rows.split_at_mut(sorted_len);
    for pair in lms.windows(2) {
        let left = pair[0].as_usize();
        names[left / 2] = I::from_usize(pair[1].as_usize() - left + 1);
    }
    names[lms[lms.len() - 1].as_usize() / 2] = I::ZERO;

    // Two equally long LMS substrings match iff their symbols match.
    // Their final positions are both S-type, which uniquely determines
    // all earlier types by scanning backwards through those symbols.
    let mut name = 0;
    let mut previous_len = 0;
    for (rank, &position) in sorted_lms.iter().enumerate() {
        let index = position.as_usize();
        let length = names[index / 2].as_usize();
        if rank != 0
            && (length != previous_len || !equal(sorted_lms[rank - 1].as_usize(), index, length))
        {
            name += 1;
        }
        previous_len = length;
        names[index / 2] = I::from_usize(name);
    }

    if name + 1 == lms.len() {
        // Distinct names already give the full LMS suffix order.
        lms.copy_from_slice(sorted_lms);
    } else {
        let reduced: Vec<I> = lms
            .iter()
            .map(|&index| names[index.as_usize() / 2])
            .collect();
        let mut order = sort_reduced(&reduced, name + 1);
        for index in &mut order {
            *index = lms[index.as_usize()];
        }
        lms = order;
    }

    induce_rows(&s_type, &counts, &lms, &mut rows, &mut buckets);
    rows
}

fn bucket_bounds<B: Index>(counts: &[usize], bounds: &mut [B], ends: bool) {
    let mut offset = 0;
    for (&count, bound) in counts.iter().zip(bounds) {
        *bound = B::from_usize(if ends { offset + count } else { offset });
        offset += count;
    }
}

#[cfg(test)]
mod tests_for_index_width;
