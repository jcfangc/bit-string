//! S/L classification over compressed source words.

use alloc::vec;

use crate::traits::{WordsCodes, WordsEdit};
use crate::{BitStr, WORD_BITS, low_mask, word_len};

use super::{Classification, finish_batched, finish_scalar, propagate};

mod funcs_for_histogram;
mod limits;
#[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
mod planes;

use funcs_for_histogram::count;

/// For a binary alphabet every one is L-type, and every zero before
/// the final one is S-type. Zeros after the final one are L-type.
fn binary(bits: BitStr<'_>) -> Classification<u32> {
    let len = bits.bit_len();
    let mut words = vec![0; word_len(len + 1)];
    words[len / WORD_BITS] = 1 << (len % WORD_BITS);
    let mut seen_one = false;
    let mut ones = 0;
    let mut end = len;
    while end != 0 {
        let start = (end - 1) / WORD_BITS * WORD_BITS;
        let take = end - start;
        let valid = low_mask(take);
        let value = bits.get_chunk(start) & valid;
        ones += value.count_ones() as usize;
        let s = if seen_one {
            !value & valid
        } else if value != 0 {
            seen_one = true;
            !value & low_mask(WORD_BITS - value.leading_zeros() as usize)
        } else {
            0
        };
        words[start / WORD_BITS] |= s;
        end = start;
    }
    finish_scalar(words, len + 1, vec![1, len - ones, ones])
}

/// Compare packed words and join their masks into 64 S/L flags at a
/// time. Adjacent source groups share a boundary symbol. On x86-64
/// without SSE4.1 the four-bit classifier uses simple shift propagation
/// and scalar LMS extraction.
fn blocked<const BITS: u8, const SCALAR: bool>(bits: BitStr<'_>) -> Classification<u32> {
    debug_assert!((2..=8).contains(&BITS));
    let width = BITS as usize;
    let len = bits.bit_len() / width;
    let lanes = WORD_BITS / width;
    let mask = low_mask(width);
    let mut words = vec![0; word_len(len + 1)];
    words[len / WORD_BITS] = 1 << (len % WORD_BITS);
    let alphabet = (1usize << BITS) + 1;
    let mut counts = vec![0; if BITS >= 5 { alphabet * 4 } else { alphabet }];
    counts[0] = 1;
    let mut following = 0;
    let mut next_is_s = true;
    let mut end = len;
    while end != 0 {
        let start = (end - 1) / WORD_BITS * WORD_BITS;
        let take = end - start;
        let groups = take.div_ceil(lanes);
        let mut current = [0u64; 8];
        let mut add_count = |word: u64, group: usize| {
            let valid = (take - group * lanes).min(lanes);
            count::<BITS, SCALAR>(word, valid, &mut counts);
        };
        if !SCALAR && WORD_BITS.is_multiple_of(width) && take == WORD_BITS {
            // Reuse the aligned/shifted word-copy backend for complete
            // layouts. It already dispatches short copies to scalar.
            bits.source()
                .words()
                .copy_bits(bits.start() + start * width, take * width)
                .paste_to(&mut current, 0);
            for (g, &value) in current[..groups].iter().enumerate() {
                add_count(value, g);
            }
        } else {
            for (g, value) in current[..groups].iter_mut().enumerate() {
                *value = bits.get_chunk((start + g * lanes) * width);
                add_count(*value, g);
            }
        }
        let mut s = 0u64;
        let mut same = 0u64;
        for batch in (0..groups).step_by(4) {
            let n = (groups - batch).min(4);
            let left = &current[batch..batch + 4];
            let mut right = [0u64; 4];
            for (i, value) in right[..n].iter_mut().enumerate() {
                let g = batch + i;
                let next = if g + 1 < groups {
                    current[g + 1] & mask
                } else {
                    following
                };
                *value = current[g] >> width | (next << ((lanes - 1) * width));
            }
            let (lt, eq) = left.compare_code_words::<BITS>(&right);
            for i in 0..n {
                let offset = (batch + i) * lanes;
                let valid = low_mask((take - offset).min(lanes));
                s |= (lt[i] & valid) << offset;
                same |= (eq[i] & valid) << offset;
            }
        }
        // The virtual sentinel is strictly smaller than every real code.
        let last = 1u64 << (take - 1);
        if end == len {
            s &= !last;
            same &= !last;
        }
        // Only the rightmost block can be partial, and its final
        // comparison against the sentinel is strictly greater.
        s = if SCALAR {
            propagate_by_doubling(s, same, next_is_s)
        } else {
            propagate(s, same, WORD_BITS, next_is_s)
        };
        words[start / WORD_BITS] |= s;
        next_is_s = s & 1 != 0;
        following = current[0] & mask;
        end = start;
    }
    if BITS >= 5 {
        counts = counts
            .as_chunks::<4>()
            .0
            .iter()
            .map(|group| group.iter().sum())
            .collect();
    }
    if SCALAR {
        return finish_scalar(words, len + 1, counts);
    }
    finish_batched(words, len + 1, counts)
}

fn propagate_by_doubling(mut s: u64, mut equal: u64, next_is_s: bool) -> u64 {
    if next_is_s {
        s |= equal & (1 << (WORD_BITS - 1));
    }
    let mut shift = 1;
    while shift < WORD_BITS && equal != 0 {
        s |= equal & (s >> shift);
        equal &= equal >> shift;
        shift *= 2;
    }
    s
}

fn baseline<const BITS: u8>(bits: BitStr<'_>) -> Classification<u32> {
    let len = bits.bit_len() / BITS as usize;
    if BITS <= 4 {
        super::classify_packed::<BITS, u32>(bits)
    } else {
        super::classify::<u32>(
            len + 1,
            (1 << BITS) + 1,
            &super::super::packed_symbols::<BITS>(bits),
        )
    }
}

/// Select only by symbol width, length and the compile-time backend.
pub(in crate::algos::suffix_array::sais) fn selected<const BITS: u8>(
    bits: BitStr<'_>,
) -> Classification<u32> {
    use limits::Method;
    let (method, minimum) = limits::CHOICES[BITS as usize - 1];
    if bits.bit_len() / (BITS as usize) < minimum {
        return baseline::<BITS>(bits);
    }
    match method {
        Method::Baseline => baseline::<BITS>(bits),
        Method::Binary => binary(bits),
        Method::ScalarBlock => blocked::<BITS, true>(bits),
        Method::Blocked => blocked::<BITS, false>(bits),
        #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
        Method::Planes => planes::classify::<BITS>(bits),
    }
}

#[cfg(test)]
mod tests_for_backend_equivalence;
