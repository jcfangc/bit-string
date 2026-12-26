use crate::{WORD_BITS, assert_valid_width, lane_ones};

/// Fixed-width codes within one word, starting at its least significant bit.
pub(crate) trait WordCodes {
    /// Reverse the first `count` complete codes, preserving the bits within
    /// each code. The result occupies the low `count * BITS` bits.
    fn reverse_codes<const BITS: u8>(self, count: usize) -> u64;

    /// Set the high bit of each complete lane whose codes are equal.
    fn equal_code_flags<const BITS: u8>(self, other: u64) -> u64;

    /// Set the high bit of each complete lane whose left code is smaller.
    fn less_than_code_flags<const BITS: u8>(self, other: u64) -> u64;

    /// Gather the high bits of complete codes into consecutive low bits.
    fn compact_code_flags<const BITS: u8>(self) -> u64;
}

impl WordCodes for u64 {
    #[inline]
    fn reverse_codes<const BITS: u8>(self, count: usize) -> u64 {
        assert_valid_width::<BITS>();
        let width = BITS as usize;
        debug_assert!(count <= WORD_BITS / width);
        if count == 0 {
            return 0;
        }
        let reversed = match BITS {
            1 => self.reverse_bits(),
            2 => {
                let reversed = self.reverse_bits();
                ((reversed & 0x5555_5555_5555_5555) << 1)
                    | ((reversed & 0xaaaa_aaaa_aaaa_aaaa) >> 1)
            }
            4 => {
                let reversed = self.swap_bytes();
                ((reversed & 0x0f0f_0f0f_0f0f_0f0f) << 4)
                    | ((reversed & 0xf0f0_f0f0_f0f0_f0f0) >> 4)
            }
            8 => self.swap_bytes(),
            // For a partial word, shift just the requested codes. This
            // also lets the compiler unroll a constant-length prefix.
            _ if count < WORD_BITS / width => {
                let mask = u64::from(crate::code_mask::<BITS>());
                let mut word = self;
                let mut result = 0;
                for _ in 0..count {
                    result = (result << width) | (word & mask);
                    word >>= width;
                }
                return result;
            }
            _ => {
                // Mirror the bits within every code in parallel. Reversing
                // the whole word then restores the bit order in each code.
                let ones = const { lane_ones(BITS as usize) };
                let mut mirrored = 0;
                for bit in 0..width {
                    mirrored |= ((self >> bit) & ones) << (width - 1 - bit);
                }
                mirrored.reverse_bits()
            }
        };
        reversed >> (WORD_BITS - count * width)
    }

    #[inline]
    fn equal_code_flags<const BITS: u8>(self, other: u64) -> u64 {
        assert_valid_width::<BITS>();
        let ones = const { lane_ones(BITS as usize) };
        let high = ones << (BITS - 1);
        let diff = self ^ other;
        // The guard bit prevents subtraction from borrowing across lanes.
        !(diff | (diff | high).wrapping_sub(ones)) & high
    }

    #[inline]
    fn less_than_code_flags<const BITS: u8>(self, other: u64) -> u64 {
        assert_valid_width::<BITS>();
        let high = const { lane_ones(BITS as usize) << (BITS - 1) };
        // The guard bit survives when the low bits of self are at least
        // those of other. Only equal high bits need that comparison.
        let lower_ge = (self | high).wrapping_sub(other & !high);
        ((!self & other) | (!(self ^ other) & !lower_ge)) & high
    }

    #[inline]
    fn compact_code_flags<const BITS: u8>(self) -> u64 {
        funcs_for_compact_code_flags::compact::<BITS>(self)
    }
}

mod funcs_for_compact_code_flags;

#[cfg(test)]
mod tests_for_code_flags;
#[cfg(test)]
mod tests_for_reverse_codes;
