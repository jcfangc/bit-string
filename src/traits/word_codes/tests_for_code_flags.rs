use super::WordCodes;
use crate::{WORD_BITS, low_mask};

#[test]
fn compact_flags_ignores_low_bits_and_partial_codes() {
    fn check<const BITS: u8>() {
        let width = usize::from(BITS);
        for bit in 0..WORD_BITS {
            let expected = if (bit + 1).is_multiple_of(width) {
                1u64 << (bit / width)
            } else {
                0
            };
            assert_eq!((1u64 << bit).compact_code_flags::<BITS>(), expected);
        }
        assert_eq!(
            u64::MAX.compact_code_flags::<BITS>(),
            low_mask(WORD_BITS / width)
        );
    }
    check::<1>();
    check::<2>();
    check::<3>();
    check::<4>();
    check::<5>();
    check::<6>();
    check::<7>();
    check::<8>();
}
