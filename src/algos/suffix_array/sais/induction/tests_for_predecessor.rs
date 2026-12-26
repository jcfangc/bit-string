use super::predecessor;

#[test]
fn predecessor_reads_match_word_crossings_and_final_storage_word() {
    fn check<const BITS: u8>() {
        let words = [0x7654_3210_fedc_ba98, 0, u64::MAX, 0x9876_5432_10ab_cdef];
        let owner = crate::BitString::from_words(&words, 256).unwrap();
        let bits = owner.as_bit_str().slice_from(BITS as usize);
        for i in 0..bits.bit_len() / BITS as usize {
            assert_eq!(
                predecessor::<BITS>(bits, i),
                crate::algos::code_at::<BITS>(bits, i),
            );
        }
    }
    check::<3>();
    check::<5>();
    check::<6>();
    check::<7>();
}
