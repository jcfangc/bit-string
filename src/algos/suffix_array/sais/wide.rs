//! SA-IS with native-width text positions for inputs too large for u32 keys.

use super::{Index, bucket_bounds, classify, code_at, sais_with_buckets};
use crate::{BitStr, BitString};
use alloc::vec::Vec;

pub(super) fn build<const BITS: u8>(bits: BitStr<'_>) -> Vec<usize> {
    let width = usize::from(BITS);
    let len = bits.bit_len() / width;
    let symbol = |i| {
        if i == len {
            0
        } else {
            usize::from(code_at::<BITS>(bits, i)) + 1
        }
    };
    let classification = if BITS <= 4 {
        super::classify::classify_packed::<BITS, usize>(bits)
    } else {
        classify(len + 1, (1 << BITS) + 1, &symbol)
    };
    sais_with_buckets(
        classification,
        |a, b, n| {
            // A substring containing the unique sentinel cannot match another.
            n <= len - a
                && n <= len - b
                && bits.matches_at_str(a * width, bits.slice_from(b * width).slice_until(n * width))
        },
        sais_reduced,
        |types, counts, lms, rows, buckets| induce(&symbol, types, counts, lms, rows, buckets),
    )
}

pub(super) fn sais_reduced<I: Index>(symbols: &[I], alphabet: usize) -> Vec<I> {
    let symbol = |i: usize| symbols[i].as_usize();
    sais_with_buckets(
        classify(symbols.len(), alphabet, &symbol),
        |a, b, n| symbols[a..a + n] == symbols[b..b + n],
        sais_reduced,
        |types, counts, lms, rows, buckets| induce(&symbol, types, counts, lms, rows, buckets),
    )
}

fn induce<I: Index>(
    symbol: &impl Fn(usize) -> usize,
    s_type: &BitString,
    counts: &[usize],
    lms: &[I],
    rows: &mut [I],
    buckets: &mut [I],
) {
    rows.fill(I::EMPTY);
    bucket_bounds(counts, buckets, true);
    for &index in lms.iter().rev() {
        let end = &mut buckets[symbol(index.as_usize())];
        let row = end.as_usize() - 1;
        *end = I::from_usize(row);
        rows[row] = index;
    }

    let types = s_type.words();
    // L-type predecessors fill bucket heads left to right. The row we
    // insert can be consumed later in this same pass.
    bucket_bounds(counts, buckets, false);
    for row in 0..rows.len() {
        let index = rows[row];
        if index == I::EMPTY || index == I::ZERO {
            continue;
        }
        let prev = index.as_usize() - 1;
        if types[prev / 64] & (1 << (prev % 64)) == 0 {
            let start = &mut buckets[symbol(prev)];
            let row = start.as_usize();
            rows[row] = I::from_usize(prev);
            *start = I::from_usize(row + 1);
        }
    }

    // S-type predecessors fill bucket tails in the opposite direction.
    bucket_bounds(counts, buckets, true);
    for row in (0..rows.len()).rev() {
        let index = rows[row];
        if index == I::EMPTY || index == I::ZERO {
            continue;
        }
        let prev = index.as_usize() - 1;
        if types[prev / 64] & (1 << (prev % 64)) != 0 {
            let end = &mut buckets[symbol(prev)];
            let row = end.as_usize() - 1;
            *end = I::from_usize(row);
            rows[row] = I::from_usize(prev);
        }
    }
}
