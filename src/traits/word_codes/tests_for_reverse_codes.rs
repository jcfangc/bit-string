use super::WordCodes;
use crate::{WORD_BITS, low_mask};

fn check<const BITS: u8>() {
    let width = BITS as usize;
    let mask = low_mask(width);
    let patterns = [0, u64::MAX, 0x0123_4567_89ab_cdef, 0xa5a5_a5a5_5a5a_5a5a];
    for word in patterns
        .into_iter()
        .chain((0..WORD_BITS).map(|bit| 1 << bit))
    {
        let mut expected = 0;
        for count in 0..=WORD_BITS / width {
            if count > 0 {
                expected = (expected << width) | ((word >> ((count - 1) * width)) & mask);
            }
            let reversed = word.reverse_codes::<BITS>(count);
            assert_eq!(
                reversed, expected,
                "BITS={BITS}, count={count}, word={word:x}"
            );
            assert_eq!(
                reversed.reverse_codes::<BITS>(count),
                word & low_mask(count * width)
            );
        }
    }
}

#[test]
fn reverse_preserves_each_code_and_discards_outside_bits() {
    check::<1>();
    check::<2>();
    check::<3>();
    check::<4>();
    check::<5>();
    check::<6>();
    check::<7>();
    check::<8>();
}
