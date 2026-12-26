use super::*;
use crate::traits::{WordCodes, WordsEdit};
use crate::{WORD_BITS, zero_words};

impl<C, const BITS: u8> PackedString<C, BITS>
where
    C: PackedChar<BITS>,
{
    pub fn reverse(&self) -> Self {
        let width = usize::from(BITS);
        let per_word = WORD_BITS / width;
        let words = self.bits.words();
        let mut reversed = if WORD_BITS.is_multiple_of(width) {
            alloc::vec::Vec::with_capacity(words.len())
        } else {
            zero_words(words.len())
        };

        // Read whole codes from the end, even when a window spans two words.
        let len = self.char_len();
        for start in (0..len).step_by(per_word) {
            let count = per_word.min(len - start);
            let source = (len - start - count) * width;
            let window = words.read_word_at::<false>(source);
            // Shift the last partial window up to the last complete lane.
            // The low zeros become high padding after a full-window reversal.
            let padded = window << ((per_word - count) * width);
            let value = padded.reverse_codes::<BITS>(per_word);
            if WORD_BITS.is_multiple_of(width) {
                reversed.push(value);
            } else {
                // Consecutive windows can share a destination word.
                reversed.write_word_at::<false>(start * width, value, count * width);
            }
        }
        let bits = BitString::from_owned_words(reversed, self.bits.bit_len())
            .expect("reversing complete codes preserves the packed bit length");
        Self::from_valid_bits(bits)
    }

    pub fn reverse_assign(&mut self) {
        *self = self.reverse();
    }
}
