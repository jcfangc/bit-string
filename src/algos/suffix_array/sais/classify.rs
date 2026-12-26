//! S/L types, LMS offsets and bucket sizes for packed symbols and reduced names.

use alloc::{vec, vec::Vec};

use crate::traits::{WordCodes, WordsEdit};
use crate::{BitStr, BitString, WORD_BITS, lane_ones, low_mask, word_len};

use super::Index;

mod funcs_for_lms_core;
pub(super) mod packed;
pub(super) mod reduced;

pub(super) struct Classification<I> {
    pub(super) s_type: BitString,
    pub(super) lms: Vec<I>,
    pub(super) counts: Vec<usize>,
}

// Scalar classification for large alphabets and the reduced sequence.
pub(super) fn classify<I: Index>(
    len: usize,
    alphabet_len: usize,
    symbol: &impl Fn(usize) -> usize,
) -> Classification<I> {
    let mut s_type = BitString::zeros(len);
    s_type.set(len - 1, true);
    let mut lms = Vec::new();
    let mut next = 0;
    let mut next_is_s = true;
    let mut counts = vec![0; alphabet_len];
    counts[0] = 1;
    for index in (0..len - 1).rev() {
        let current = symbol(index);
        counts[current] += 1;
        let is_s = current < next || (current == next && next_is_s);
        if !is_s && next_is_s {
            lms.push(I::from_usize(index + 1));
        }
        next_is_s = is_s;
        s_type.set(index, is_s);
        next = current;
    }
    lms.reverse();
    Classification {
        s_type,
        lms,
        counts,
    }
}

// A packed word contains several adjacent symbols. One high-bit flag per
// symbol suffices to record < and == comparisons against the next symbol.
pub(super) fn classify_packed<const BITS: u8, I: Index>(bits: BitStr<'_>) -> Classification<I> {
    let width = usize::from(BITS);
    let len = bits.bit_len() / width;
    let lanes = WORD_BITS / width;
    let low = const { lane_ones(BITS as usize) };
    let high = low << (width - 1);
    let mut words = vec![0; word_len(len + 1)];
    words[len / WORD_BITS] |= 1 << (len % WORD_BITS);
    let mut counts = vec![0; (1 << BITS) + 1];
    counts[0] = 1;
    let mut next_is_s = true;
    let mut end = len;

    while end > 0 {
        let start = end.saturating_sub(lanes);
        let take = end - start;
        let current = bits.get_chunk(start * width);
        let next = bits.get_chunk((start + 1) * width);
        let valid = high & low_mask(take * width);
        let mut same = current.equal_code_flags::<BITS>(next) & valid;
        let mut s = current.less_than_code_flags::<BITS>(next) & valid;

        // The final real symbol is larger than the virtual sentinel.
        // Otherwise inherit the S flag from the next word on equality.
        let last = 1u64 << (take * width - 1);
        if end == len {
            same &= !last;
            s &= !last;
        } else if next_is_s {
            s |= same & last;
        }

        // Parallel prefix propagation through equal adjacent symbols.
        // After each round, runs twice as long inherit their right end.
        let mut shift = width;
        while shift < take * width {
            s |= same & (s >> shift);
            same &= same >> shift;
            shift *= 2;
        }
        next_is_s = s & (1 << (width - 1)) != 0;

        // Small fixed alphabets allow one popcount per symbol value.
        for code in 0..1usize << BITS {
            counts[code + 1] +=
                (current.equal_code_flags::<BITS>(code as u64 * low) & valid).count_ones() as usize;
        }
        words.write_word_at::<false>(start, s.compact_code_flags::<BITS>(), take);
        end = start;
    }

    finish_scalar(words, len + 1, counts)
}

/// Each row has one type bit, including the virtual sentinel.
fn finish_scalar<I: Index>(words: Vec<u64>, rows: usize, counts: Vec<usize>) -> Classification<I> {
    let s_type = BitString::from_owned_words(words, rows).unwrap();
    let mut lms = Vec::new();
    for (i, mut transitions) in lms_masks(&s_type).enumerate() {
        while transitions != 0 {
            lms.push(I::from_usize(
                i * WORD_BITS + transitions.trailing_zeros() as usize,
            ));
            transitions &= transitions - 1;
        }
    }
    Classification {
        s_type,
        lms,
        counts,
    }
}

/// The packed and reduced classifiers both produce one S bit per row.
/// The row count includes the virtual sentinel.
fn finish_batched(words: Vec<u64>, rows: usize, counts: Vec<usize>) -> Classification<u32> {
    let s_type = BitString::from_owned_words(words, rows).unwrap();
    let lms = funcs_for_lms_core::collect(&s_type);
    Classification {
        s_type,
        lms,
        counts,
    }
}

pub(super) fn lms_masks(s_type: &BitString) -> impl Iterator<Item = u64> + '_ {
    s_type.words().iter().scan(1u64, |previous, &word| {
        // S-type preceded by L-type, including transitions between words.
        let transitions = word & !((word << 1) | *previous);
        *previous = word >> 63;
        Some(transitions)
    })
}

/// A less-than flag is an S-type anchor. An equal run inherits its
/// right-hand anchor or the type passed from the following block.
#[inline]
fn propagate(s: u64, equal: u64, take: usize, next_is_s: bool) -> u64 {
    if equal == 0 {
        return s;
    }
    let carry = u64::from(next_is_s) << (take - 1);
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    {
        // LT and EQ are disjoint. An EQ bit immediately before
        // an LT flag is necessarily the end of an equal run.
        let selected_ends = equal & ((s >> 1) | carry);
        if selected_ends == 0 {
            return s;
        }
        let ends = equal & !(equal >> 1);
        let starts = equal & !(equal << 1);
        if ends == starts {
            return s | selected_ends;
        }
        // PEXT and PDEP transfer the selected run-end flags to
        // the corresponding run starts. Subtraction fills all
        // those disjoint intervals in one word.
        // SAFETY: this branch is compiled only with BMI2 enabled.
        let selected_starts = unsafe {
            core::arch::x86_64::_pdep_u64(
                core::arch::x86_64::_pext_u64(selected_ends, ends),
                starts,
            )
        };
        s | (selected_ends << 1).wrapping_sub(selected_starts)
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        // In reverse bit order, carries propagate toward the
        // preceding symbols. There is at most one seed per run.
        let e = equal.reverse_bits();
        let seeds = ((s.reverse_bits() << 1) | carry.reverse_bits()) & e;
        let fill = ((e.wrapping_add(seeds)) ^ e) & e;
        s | fill.reverse_bits()
    }
}

#[cfg(test)]
mod tests_for_classification;
