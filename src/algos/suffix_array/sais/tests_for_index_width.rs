use super::*;

#[cfg(target_pointer_width = "64")]
#[test]
fn sentinel_counts_toward_the_packed_limit() {
    let max = u32::MAX as usize;
    assert_eq!(packed_row_count(max - 1), Some(u32::MAX));
    assert_eq!(packed_row_count(max), None);
    assert_eq!(packed_row_count(max + 1), None);
}

#[test]
#[should_panic(expected = "suffix array exceeds the maximum allocation size")]
fn rejects_unrepresentable_row_storage_before_classification() {
    packed_row_count(isize::MAX as usize / size_of::<usize>());
}

#[test]
fn native_width_fallback_matches_packed_rows() {
    fn check<const BITS: u8>() {
        let words = [0x1234_5678_9abc_def0; 128];
        let owner = BitString::from_words(&words, words.len() * 64).unwrap();
        let bits = owner.as_bit_str().slice_from(BITS as usize);
        for n in [0, 1, 2, 127, 1023] {
            let view = bits.slice_until(n * BITS as usize);
            assert_eq!(build_rows::<BITS>(view), wide::build::<BITS>(view));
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
