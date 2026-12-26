use alloc::{vec, vec::Vec};

use crate::{
    BitStr, BitString, PackedString,
    traits::{PackedChar, WordsEdit},
    word_len,
};

use super::{SuffixArray, code_at};

/// A Burrows–Wheeler transform with the virtual sentinel stored separately.
pub struct Bwt<C: PackedChar<BITS>, const BITS: u8> {
    pub(super) symbols: PackedString<C, BITS>,
    pub(super) primary: usize,
}

impl<C: PackedChar<BITS>, const BITS: u8> Bwt<C, BITS> {
    /// Returns the transformed symbols in row order, with the sentinel omitted.
    pub fn symbols(&self) -> &PackedString<C, BITS> {
        &self.symbols
    }

    /// Returns the row containing the omitted sentinel in the last column.
    pub fn primary_row(&self) -> usize {
        self.primary
    }

    // Number of stored symbols before a boundary in the full row space.
    pub(super) fn packed_boundary(&self, row: usize) -> usize {
        row - usize::from(row > self.primary)
    }
}

/// Constructs the BWT by taking the predecessor of each sorted suffix.
///
/// The suffix at offset zero has the virtual sentinel as its predecessor.
/// All other predecessors are real symbols, including the predecessor of
/// the empty suffix at row zero.
pub fn bwt<C: PackedChar<BITS>, const BITS: u8>(
    suffixes: &SuffixArray<'_, C, BITS>,
) -> Bwt<C, BITS> {
    let source = suffixes.text.bit_view();
    let width = usize::from(BITS);
    let mut symbols = vec![0; word_len(source.bit_len())];
    let mut primary = 0;
    let mut output = 0;
    for (row, &offset) in suffixes.rows.iter().enumerate() {
        if offset == 0 {
            primary = row;
        } else {
            let code = code_at::<BITS>(source, offset - 1);
            symbols.write_word_at::<false>(output, u64::from(code), width);
            output += width;
        }
    }
    Bwt {
        symbols: PackedString::from_valid_bits(
            BitString::from_owned_words(symbols, source.bit_len()).unwrap(),
        ),
        primary,
    }
}

/// Reconstructs the original packed sequence by following last-to-first links.
pub fn inverse_bwt<C: PackedChar<BITS>, const BITS: u8>(
    transform: &Bwt<C, BITS>,
) -> PackedString<C, BITS> {
    let source = transform.symbols.bits().as_bit_str();
    let len = transform.symbols.char_len();
    let width = usize::from(BITS);
    let mut starts = symbol_starts(&symbol_counts::<BITS>(source));

    // Occurrences of the same code are ordered the same way in the first
    // and last columns. Its start plus its occurrence rank gives the LF row.
    let mut lf = vec![0; len + 1];
    for (row, next) in lf.iter_mut().enumerate() {
        if row != transform.primary {
            let code = usize::from(code_at::<BITS>(source, transform.packed_boundary(row)));
            *next = starts[code];
            starts[code] += 1;
        }
    }
    let mut row = transform.primary;
    let mut output = vec![0; word_len(source.bit_len())];
    for index in (0..len).rev() {
        row = lf[row];
        let code = code_at::<BITS>(source, transform.packed_boundary(row));
        output.write_word_at::<false>(index * width, u64::from(code), width);
    }
    PackedString::from_valid_bits(BitString::from_owned_words(output, source.bit_len()).unwrap())
}

pub(super) fn symbol_counts<const BITS: u8>(bits: BitStr<'_>) -> Vec<usize> {
    let mut counts = vec![0; 1 << BITS];
    for index in 0..bits.bit_len() / usize::from(BITS) {
        counts[usize::from(code_at::<BITS>(bits, index))] += 1;
    }
    counts
}

pub(super) fn symbol_starts(counts: &[usize]) -> Vec<usize> {
    // The virtual sentinel occupies the first row of the first column.
    let mut start = 1;
    counts
        .iter()
        .map(|&count| {
            let first_row = start;
            start += count;
            first_row
        })
        .collect()
}
