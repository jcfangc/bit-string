use crate::{PackedString, code_mask, traits::PackedChar};

#[derive(Clone, Copy, Eq, PartialEq)]
struct Code(u8);

impl<const BITS: u8> PackedChar<BITS> for Code {
    fn code(self) -> u8 {
        self.0
    }

    fn from_code(code: u8) -> Option<Self> {
        (code <= code_mask::<BITS>()).then_some(Self(code))
    }
}

fn check<const BITS: u8>() {
    let mask = code_mask::<BITS>();
    let codes: [u8; 400] = core::array::from_fn(|i| ((i * 37 + i / 7) as u8) & mask);
    let owner = PackedString::<Code, BITS>::from_chars(codes.map(Code));
    for offset in [0, 1, 7, 63] {
        let view = owner.as_packed_str().slice_from(offset).slice_until(320);
        let expected = &codes[offset..offset + view.char_len()];
        let counts = view.code_counts();
        assert_eq!(counts.len(), 1 << BITS);
        for code in 0..=mask {
            let count = |slice: &[u8]| slice.iter().filter(|&&c| c == code).count();
            assert_eq!(counts[usize::from(code)], count(expected));
            for range in [0..0, 0..320, 1..319, 63..129, 64..320, 320..320] {
                assert_eq!(
                    view.count_code(code, range.clone()),
                    count(&expected[range])
                );
            }
        }
    }
}

#[test]
fn counts_are_relative_to_the_view() {
    check::<1>();
    check::<2>();
    check::<3>();
    check::<4>();
    check::<5>();
    check::<6>();
    check::<7>();
    check::<8>();
}
