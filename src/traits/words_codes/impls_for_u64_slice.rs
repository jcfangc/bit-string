use crate::{WORD_BITS, code_mask};

use super::{WordsCodes, funcs_for_compare_codes_core, funcs_for_count_code_core};

impl WordsCodes for [u64] {
    #[inline]
    fn read_code_at<const BITS: u8>(&self, bit_start: usize, index: usize) -> u8 {
        read_code::<BITS>(bit_start, index, |i| self[i])
    }

    #[inline]
    unsafe fn read_code_at_unchecked<const BITS: u8>(&self, bit_start: usize, index: usize) -> u8 {
        // SAFETY: read_code only accesses words containing the requested
        // code. The caller guarantees that the entire code is present.
        read_code::<BITS>(bit_start, index, |i| unsafe { *self.get_unchecked(i) })
    }

    #[inline]
    fn read_code_branchless<const BITS: u8>(&self, bit_start: usize, index: usize) -> u8 {
        let width = BITS as usize;
        debug_assert!(bit_start.is_multiple_of(width));
        if WORD_BITS.is_multiple_of(width) {
            return self.read_code_at::<BITS>(bit_start, index);
        }
        let offset = bit_start + index * width;
        let lo = self[offset / WORD_BITS];
        let hi = self[(offset + (width - 1)) / WORD_BITS];
        let shift = offset % WORD_BITS;
        // Both endpoint words exist. If they coincide, the upper part
        // lies outside the code mask. Split the shift to avoid a shift by 64.
        let value = (lo >> shift) | ((hi << 1) << (WORD_BITS - 1 - shift));
        value as u8 & code_mask::<BITS>()
    }

    #[inline]
    fn count_code<const BITS: u8>(&self, bit_start: usize, count: usize, code: u8) -> usize {
        funcs_for_count_code_core::count_code::<BITS>(self, bit_start, count, code)
    }

    #[inline]
    fn compare_code_words<const BITS: u8>(&self, other: &[u64; 4]) -> ([u64; 4], [u64; 4]) {
        let words = self.try_into().expect("comparison requires four words");
        funcs_for_compare_codes_core::compare_code_words::<BITS>(words, other)
    }
}

// The checked and unchecked paths differ only in how they load a word.
#[inline]
fn read_code<const BITS: u8>(bit_start: usize, index: usize, read: impl Fn(usize) -> u64) -> u8 {
    let width = BITS as usize;
    debug_assert!(bit_start.is_multiple_of(width));
    let offset = bit_start + index * width;
    let word = offset / WORD_BITS;
    let shift = offset % WORD_BITS;
    let mut code = read(word) >> shift;
    if !WORD_BITS.is_multiple_of(width) && shift + width > WORD_BITS {
        code |= read(word + 1) << (WORD_BITS - shift);
    }
    code as u8 & code_mask::<BITS>()
}
