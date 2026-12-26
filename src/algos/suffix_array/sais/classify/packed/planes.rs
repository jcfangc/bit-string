//! Dense bit planes for small packed alphabets using BMI2.

use alloc::vec;
use core::arch::x86_64::_pext_u64;

use crate::{BitStr, BitString, WORD_BITS, low_mask, word_len};

use super::{Classification, count_planes, extract, lane_mask, propagate};

/// Extract each bit of the alphabet into its own 64-symbol mask. Reuse
/// these masks for both the lexicographic comparison and the histogram.
pub(super) fn classify<const BITS: u8>(bits: BitStr<'_>) -> Classification<u32> {
    debug_assert!((2..=4).contains(&BITS));
    let width = usize::from(BITS);
    let len = bits.bit_len() / width;
    let lanes = WORD_BITS / width;
    let lane = lane_mask::<BITS>();
    let mut words = vec![0; word_len(len + 1)];
    words[len / WORD_BITS] = 1 << (len % WORD_BITS);
    let mut counts = vec![0; (1 << BITS) + 1];
    counts[0] = 1;
    let mut following = [0; 4];
    let mut carry = false;
    let mut end = len;
    while end != 0 {
        let start = (end - 1) / WORD_BITS * WORD_BITS;
        let take = end - start;
        let valid = low_mask(take);
        let mut planes = [0; 4];
        for group in 0..take.div_ceil(lanes) {
            let offset = group * lanes;
            let value = bits.get_chunk((start + offset) * width);
            for (index, plane) in planes[..width].iter_mut().enumerate() {
                // SAFETY: this module is compiled only with BMI2 enabled.
                *plane |= unsafe { _pext_u64(value, lane << index) } << offset;
            }
        }
        for plane in &mut planes[..width] {
            *plane &= valid;
        }
        count_planes::<BITS>(planes, valid, take, &mut counts);

        // Start with the least significant plane. A difference at a
        // higher bit replaces the comparison of all lower bits.
        let mut lt = 0;
        let mut different = 0;
        for (plane, next) in planes[..width].iter().zip(&mut following[..width]) {
            let current = *plane;
            let right = (current >> 1) | (*next << 63);
            let diff = current ^ right;
            lt = (lt & !diff) | (!current & right);
            different |= diff;
            *next = current & 1;
        }
        let mut eq = !different & valid;
        lt &= valid;
        if end == len {
            // A partial rightmost block has no real following symbol.
            // Its last real symbol is greater than the virtual sentinel.
            let last = 1 << (take - 1);
            lt &= !last;
            eq &= !last;
        }
        let s = propagate(lt, eq, WORD_BITS, carry);
        words[start / WORD_BITS] |= s;
        carry = s & 1 != 0;
        end = start;
    }
    let s_type = BitString::from_owned_words(words, len + 1).unwrap();
    let lms = extract::collect(&s_type);
    Classification {
        s_type,
        lms,
        counts,
    }
}
