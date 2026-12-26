use alloc::{vec, vec::Vec};
use core::ops::Range;

use super::*;
use crate::traits::WordsCodes;

impl<C, const BITS: u8> PackedStr<'_, C, BITS>
where
    C: PackedChar<BITS>,
{
    /// Count occurrences of a numeric code within a range of this view.
    #[inline]
    pub(crate) fn count_code(&self, code: u8, range: Range<usize>) -> usize {
        debug_assert!(code <= crate::code_mask::<BITS>());
        debug_assert!(range.start <= range.end && range.end <= self.char_len());
        if BITS == 1 {
            let window = self.bits.slice_from(range.start).slice_until(range.len());
            return if code == 0 {
                window.count_zeros()
            } else {
                window.count_ones()
            };
        }
        let start = self.bits.start() + range.start * usize::from(BITS);
        self.bits
            .source()
            .words()
            .count_code::<BITS>(start, range.len(), code)
    }

    /// Frequencies indexed by numeric code, including unused codes.
    pub(crate) fn code_counts(&self) -> Vec<usize> {
        let mut counts = vec![0; 1 << BITS];
        for index in 0..self.char_len() {
            counts[usize::from(self.code_at(index))] += 1;
        }
        counts
    }
}

#[cfg(test)]
mod tests_for_counting;
