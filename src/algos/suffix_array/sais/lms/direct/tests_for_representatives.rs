use super::{representatives, sort_and_name};
use alloc::{vec, vec::Vec};

#[test]
fn cached_names_match_exact_sort_across_word_boundary() {
    // The LMS at the start of each run spells 0, a run of ones,
    // and the next 0. Cross the 63-bit cache limit in both directions.
    let mut owner = crate::BitString::new();
    for _ in 0..7 {
        owner.push(true);
    }
    let mut lms = Vec::new();
    for size in (3..=66).chain((3..=66).rev()).cycle().take(384) {
        lms.push((owner.bit_len() - 5) as u32);
        owner.push(false);
        for _ in 0..size - 2 {
            owner.push(true);
        }
    }
    let bits = owner.as_bit_str().slice_from(5);
    lms.push(bits.bit_len() as u32);
    let mut rows = vec![0; bits.bit_len() + 1];
    let expected = sort_and_name::<1>(bits, &lms, &mut rows);
    assert_eq!(representatives::<1>(bits, &lms, &mut rows), expected);
}
