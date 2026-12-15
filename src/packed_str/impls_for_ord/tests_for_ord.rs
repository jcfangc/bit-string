use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
struct Code(u8);

impl<const BITS: u8> PackedChar<BITS> for Code {
    fn code(self) -> u8 {
        self.0
    }

    fn from_code(code: u8) -> Option<Self> {
        (code <= crate::code_mask::<BITS>()).then_some(Self(code))
    }
}

fn packed<const BITS: u8>(codes: &[u8]) -> PackedString<Code, BITS> {
    PackedString::from_chars(codes.iter().copied().map(Code))
}

fn check_width<const BITS: u8>() {
    const LEN: usize = 257;
    let left_codes = [0; LEN];
    let mut right_codes = left_codes;
    let width = usize::from(BITS);
    let left_code = u8::from(BITS > 1);
    let right_code = if BITS == 1 { 1 } else { 2 };
    for (index, replacement) in [
        (0, right_code),
        (63 / width, right_code),
        // The 3-bit code at index 21 starts at bit 63; 1 and 5 differ at bit 65.
        (63 / width, crate::code_mask::<BITS>() & 5),
        (64 / width + 1, right_code),
        (193, right_code),
        (LEN - 1, right_code),
    ] {
        let mut left_codes = left_codes;
        left_codes[index] = left_code;
        right_codes[index] = replacement;
        let left = packed::<BITS>(&left_codes);
        let right = packed::<BITS>(&right_codes);
        let expected = left_codes.cmp(&right_codes);
        assert_eq!(left.cmp_string(&right), expected);
        assert_eq!(right.cmp(&left), expected.reverse());

        for (left_offset, right_offset) in [(0, 1), (1, 0), (1, 2)] {
            let left_source =
                packed::<BITS>(&[&[1; 2][..left_offset], &left_codes[..], &[1]].concat());
            let right_source =
                packed::<BITS>(&[&[0; 2][..right_offset], &right_codes[..], &[0]].concat());
            let left = left_source
                .as_packed_str()
                .slice_from(left_offset)
                .slice_until(LEN);
            let right = right_source
                .as_packed_str()
                .slice_from(right_offset)
                .slice_until(LEN);
            assert_eq!(left.cmp(&right), expected);
            assert_eq!(
                left.slice_until(index).cmp(&right.slice_until(index)),
                Ordering::Equal
            );
            assert_eq!(left.slice_until(index).cmp(&right), Ordering::Less);
        }
        right_codes[index] = 0;
    }
}

#[test]
fn ordering_matches_code_order_at_all_widths_and_alignments() {
    check_width::<1>();
    check_width::<2>();
    check_width::<3>();
    check_width::<4>();
    check_width::<5>();
    check_width::<6>();
    check_width::<7>();
    check_width::<8>();
}
