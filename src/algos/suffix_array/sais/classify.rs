use alloc::{vec, vec::Vec};

use crate::{BitStr, BitString, WORD_BITS, low_mask, traits::WordsEdit, word_len};

use super::Index;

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
    let low = lane_mask::<BITS>();
    let high = low << (width - 1);
    let equal = |a: u64, b: u64| {
        let diff = a ^ b;
        // The high guard bit prevents subtraction borrowing across lanes.
        !(diff | ((diff | high).wrapping_sub(low))) & high
    };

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
        let mut same = equal(current, next) & valid;
        let lower_ge = ((current | high).wrapping_sub(next & !high)) & high;
        let mut s = ((!current & next) | (!(current ^ next) & !lower_ge)) & valid;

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
            counts[code + 1] += (equal(current, code as u64 * low) & valid).count_ones() as usize;
        }
        words.write_word_at::<false>(start, compact::<BITS>(s, high), take);
        end = start;
    }

    finish(words, len, counts)
}

fn finish<I: Index>(words: Vec<u64>, len: usize, counts: Vec<usize>) -> Classification<I> {
    let s_type = BitString::from_owned_words(words, len + 1).unwrap();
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

pub(super) fn lms_masks(s_type: &BitString) -> impl Iterator<Item = u64> + '_ {
    s_type.words().iter().scan(1u64, |previous, &word| {
        // S-type preceded by L-type, including transitions between words.
        let transitions = word & !((word << 1) | *previous);
        *previous = word >> 63;
        Some(transitions)
    })
}

const fn lane_mask<const BITS: u8>() -> u64 {
    let width = BITS as usize;
    let mut mask = 0;
    let mut shift = 0;
    while shift + width <= WORD_BITS {
        mask |= 1 << shift;
        shift += width;
    }
    mask
}

#[inline]
fn compact<const BITS: u8>(flags: u64, mask: u64) -> u64 {
    if BITS == 1 {
        return flags;
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    {
        // SAFETY: BMI2 is enabled at compile time.
        unsafe { core::arch::x86_64::_pext_u64(flags, mask) }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        // Compile-time specializations for evenly spaced lanes.
        let mut x = flags >> (BITS - 1);
        if BITS == 2 {
            x = (x | x >> 1) & 0x3333_3333_3333_3333;
            x = (x | x >> 2) & 0x0f0f_0f0f_0f0f_0f0f;
            x = (x | x >> 4) & 0x00ff_00ff_00ff_00ff;
            x = (x | x >> 8) & 0x0000_ffff_0000_ffff;
            return (x | x >> 16) & 0xffff_ffff;
        }
        if BITS == 3 {
            x = (x | x >> 2) & 0x10c3_0c30_c30c_30c3;
            x = (x | x >> 4) & 0x100f_00f0_0f00_f00f;
            x = (x | x >> 8) & 0x001f_0000_ff00_00ff;
            x = (x | x >> 16) & 0x001f_0000_0000_ffff;
            return (x | x >> 32) & 0x1f_ffff;
        }
        if BITS == 4 {
            x = (x | x >> 3) & 0x0303_0303_0303_0303;
            x = (x | x >> 6) & 0x000f_000f_000f_000f;
            x = (x | x >> 12) & 0x0000_00ff_0000_00ff;
            return (x | x >> 24) & 0xffff;
        }
        let masks = const { compress_masks::<BITS>() };
        let mut packed = flags & mask;
        for (stage, &mask) in masks.iter().enumerate() {
            let moving = packed & mask;
            packed = (packed ^ moving) | (moving >> (1 << stage));
        }
        packed
    }
}

/// At each stage move the selected flag down by a power of two.
/// The required shift of lane i is (i + 1)*(BITS-1).
#[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
const fn compress_masks<const BITS: u8>() -> [u64; 6] {
    let width = BITS as usize;
    let mut masks = [0; 6];
    let mut lane = 0;
    while lane < WORD_BITS / width {
        let mut position = lane * width + width - 1;
        let displacement = position - lane;
        let mut stage = 0;
        while stage < 6 {
            let shift = 1usize << stage;
            if displacement & shift != 0 {
                masks[stage] |= 1u64 << position;
                position -= shift;
            }
            stage += 1;
        }
        lane += 1;
    }
    masks
}

#[cfg(test)]
mod tests_for_classification;
