/// Fixed-width codes in little-endian word storage. Offsets count bits
/// from the start of the slice and indices count codes from that offset.
pub(crate) trait WordsCodes {
    /// Read a complete code at a code-aligned offset.
    fn read_code_at<const BITS: u8>(&self, bit_start: usize, index: usize) -> u8;

    /// Read a code at a code-aligned offset without bounds checks.
    ///
    /// # Safety
    ///
    /// `BITS` must be in 1..=8 and `bit_start` must be a multiple of BITS.
    /// The entire code at `bit_start + index * BITS` must be in this slice
    /// and its bit offsets must fit in `usize`.
    unsafe fn read_code_at_unchecked<const BITS: u8>(&self, bit_start: usize, index: usize) -> u8;

    /// Read at a code-aligned offset without branching on word crossings.
    /// Useful when consecutive indices are unrelated.
    fn read_code_branchless<const BITS: u8>(&self, bit_start: usize, index: usize) -> u8;

    /// Count matches in `count` complete codes beginning at any bit offset.
    fn count_code<const BITS: u8>(&self, bit_start: usize, count: usize, code: u8) -> usize;

    /// Both inputs must contain exactly four independent words of codes.
    /// Return dense less-than and equality masks, ignoring partial codes.
    fn compare_code_words<const BITS: u8>(&self, other: &[u64; 4]) -> ([u64; 4], [u64; 4]);
}

mod funcs_for_compare_codes_core;
mod funcs_for_count_code_core;
mod impls_for_u64_slice;

#[cfg(test)]
mod tests_for_read_code;
