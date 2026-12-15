use core::cmp::Ordering;

/// Locates the first differing bit in two unequal words (LSB first).
///
/// This is the word-level primitive used by [`WordsOrd`](super::WordsOrd)
/// to report the logical bit index and its ordering.
pub(crate) trait WordOrd {
    /// Returns the logical bit index by adding the intra-word index to `offset`,
    /// and the ordering of that bit. The words must differ.
    fn first_differing_bit(self, other: Self, offset: usize) -> (usize, Ordering);
}

impl WordOrd for u64 {
    #[inline]
    fn first_differing_bit(self, other: u64, offset: usize) -> (usize, Ordering) {
        debug_assert!(self != other);
        let diff = self ^ other;
        let first = diff.trailing_zeros();
        let a_bit = (self >> first) & 1;
        let b_bit = (other >> first) & 1;
        (offset + first as usize, a_bit.cmp(&b_bit))
    }
}
