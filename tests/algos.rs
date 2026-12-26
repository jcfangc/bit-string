//! Sequence algorithm tests grouped by API surface.

use bit_string::{PackedString, algos, traits::PackedChar};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Code(u8);

impl<const BITS: u8> PackedChar<BITS> for Code {
    fn code(self) -> u8 {
        self.0
    }

    fn from_code(code: u8) -> Option<Self> {
        (u16::from(code) < (1 << BITS)).then_some(Self(code))
    }
}

fn pack<const BITS: u8>(codes: &[u8]) -> PackedString<Code, BITS> {
    PackedString::from_chars(codes.iter().copied().map(Code))
}

fn naive_suffix_array(text: &[u8]) -> Vec<usize> {
    let mut offsets: Vec<_> = (0..text.len()).collect();
    offsets.sort_unstable_by(|&a, &b| text[a..].cmp(&text[b..]));
    offsets
}

fn check_index<const BITS: u8>(text: &[u8], patterns: &[&[u8]]) {
    let mut source = vec![0];
    source.extend_from_slice(text);
    source.push(0);
    let owner = pack::<BITS>(&source);
    let view = owner.as_packed_str().slice_from(1).slice_until(text.len());
    let suffixes = algos::suffix_array(view);
    let expected = naive_suffix_array(text);
    assert_eq!(suffixes.as_ref(), expected);

    let expected_lcp: Vec<_> = expected
        .iter()
        .enumerate()
        .map(|(row, &current)| {
            if row == 0 {
                0
            } else {
                text[expected[row - 1]..]
                    .iter()
                    .zip(&text[current..])
                    .take_while(|(a, b)| a == b)
                    .count()
            }
        })
        .collect();
    assert_eq!(algos::lcp_array(&suffixes), expected_lcp);

    let transform = algos::bwt(&suffixes);
    let full_rows: Vec<_> = core::iter::once(text.len()).chain(expected).collect();
    let expected_bwt: Vec<_> = full_rows
        .iter()
        .filter_map(|&offset| offset.checked_sub(1).map(|index| Code(text[index])))
        .collect();
    assert_eq!(transform.symbols().to_vec(), expected_bwt);
    assert_eq!(full_rows[transform.primary_row()], 0);
    assert!(algos::inverse_bwt(&transform).as_packed_str() == view);

    let index = algos::build_fm_index(suffixes);
    for &pattern in patterns {
        let expected: Vec<_> = full_rows
            .iter()
            .copied()
            .filter(|&offset| text[offset..].starts_with(pattern))
            .collect();
        let owner = pack::<BITS>(pattern);
        let pattern = owner.as_packed_str();
        assert_eq!(algos::locate(&index, pattern), expected);
        assert_eq!(algos::count(&index, pattern), expected.len());
        assert_eq!(full_rows[algos::search(&index, pattern)], expected);
    }
}

#[path = "algos/tests_for_index.rs"]
mod tests_for_index;
#[path = "algos/tests_for_prefix.rs"]
mod tests_for_prefix;
#[path = "algos/tests_for_suffix_array.rs"]
mod tests_for_suffix_array;
