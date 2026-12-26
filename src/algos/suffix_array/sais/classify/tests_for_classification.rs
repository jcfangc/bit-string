use super::*;
use crate::algos::code_at;

fn compare<const BITS: u8>() {
    let width = usize::from(BITS);
    let mut words = [0u64; 20];
    let mut state = 0x1234_5678_9abc_def0u64;
    // Equal runs, repeated transitions, and random packed words.
    for pattern in [0, u64::MAX, 0x5555_5555_5555_5555, 1] {
        for word in &mut words {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *word = if pattern == 1 { state } else { pattern };
        }
        let owner = BitString::from_words(&words, words.len() * WORD_BITS).unwrap();
        for offset in [0, 1, 7, 31, 63] {
            for len in [0, 1, 2, 15, 16, 21, 31, 32, 63, 64, 65, 127, 128, 129] {
                let bits = owner
                    .as_bit_str()
                    .slice_from(offset * width)
                    .slice_until(len * width);
                let scalar = classify::<usize>(len + 1, (1 << BITS) + 1, &|i| {
                    if i == len {
                        0
                    } else {
                        usize::from(code_at::<BITS>(bits, i)) + 1
                    }
                });
                let packed = classify_packed::<BITS, usize>(bits);
                assert_eq!(packed.s_type, scalar.s_type);
                assert_eq!(packed.lms, scalar.lms);
                assert_eq!(packed.counts, scalar.counts);
            }
        }
    }
}

#[test]
fn word_classification_matches_scalar() {
    compare::<1>();
    compare::<2>();
    compare::<3>();
    compare::<4>();
}
