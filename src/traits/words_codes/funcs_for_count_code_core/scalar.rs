use crate::traits::{WordCodes, WordsEdit};
use crate::{WORD_BITS, low_mask};

#[inline]
pub(super) fn count<const BITS: u8>(
    words: &[u64],
    mut bit_start: usize,
    mut count: usize,
    repeated: u64,
) -> usize {
    let width = usize::from(BITS);
    let lanes = WORD_BITS / width;
    let mut matches = 0;
    while count != 0 {
        let take = lanes.min(count);
        let word = words.read_word_at::<false>(bit_start);
        // Ignore complete codes past the requested range in the final word.
        let flags = word.equal_code_flags::<BITS>(repeated) & low_mask(take * width);
        matches += flags.count_ones() as usize;
        bit_start += take * width;
        count -= take;
    }
    matches
}
