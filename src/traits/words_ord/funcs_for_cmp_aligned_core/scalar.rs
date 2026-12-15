use core::cmp::Ordering;

use crate::traits::WordOrd;

#[inline]
pub(super) fn cmp_aligned(src: &[u64], other: &[u64], count: usize) -> Option<(usize, Ordering)> {
    for i in 0..count {
        if src[i] != other[i] {
            return Some(src[i].first_differing_bit(other[i], i * crate::WORD_BITS));
        }
    }
    None
}
