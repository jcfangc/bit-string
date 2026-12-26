use super::WordsCodes;
use crate::{BitString, WORD_BITS, low_mask};

#[test]
fn predecessor_reads_match_word_crossings_and_final_storage_word() {
    fn check<const BITS: u8>() {
        let words = [0x7654_3210_fedc_ba98, 0, u64::MAX, 0x9876_5432_10ab_cdef];
        let owner = BitString::from_words(&words, words.len() * WORD_BITS).unwrap();
        let width = BITS as usize;
        for start in (0..=WORD_BITS * 2).step_by(width) {
            let bits = owner.as_bit_str().slice_from(start);
            for i in 0..bits.bit_len() / width {
                let expected = (bits.get_chunk(i * width) & low_mask(width)) as u8;
                assert_eq!(words.read_code_at::<BITS>(start, i), expected);
                assert_eq!(words.read_code_branchless::<BITS>(start, i), expected);
                // SAFETY: The start is code-aligned and the loop only visits
                // full codes in the original four words.
                let code = unsafe { words.read_code_at_unchecked::<BITS>(start, i) };
                assert_eq!(code, expected);
            }
        }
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
