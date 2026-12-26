use super::{check_index, pack};
use bit_string::algos;
use proptest::prelude::*;

#[test]
fn banana_bwt_and_backward_search() {
    let owner = pack::<8>(b"banana");
    let suffixes = algos::suffix_array(owner.as_packed_str());
    let transform = algos::bwt(&suffixes);
    assert_eq!(suffixes.as_ref(), [5, 3, 1, 0, 4, 2]);
    assert_eq!(algos::lcp_array(&suffixes), [0, 1, 3, 0, 0, 2]);
    assert_eq!(transform.symbols().to_vec(), pack::<8>(b"annbaa").to_vec());
    assert_eq!(transform.primary_row(), 4);
    let index = algos::build_fm_index(suffixes);
    let pattern = pack::<8>(b"ana");
    assert_eq!(algos::search(&index, pattern.as_packed_str()), 2..4);
    assert_eq!(algos::locate(&index, pattern.as_packed_str()), [3, 1]);
}

#[test]
fn empty_periodic_and_full_alphabet_inputs() {
    check_index::<1>(&[], &[&[], &[1]]);
    check_index::<1>(&[1; 1025], &[&[], &[0], &[1], &[1; 256]]);
    let periodic: Vec<_> = (0..1800).map(|index| (index % 7) as u8).collect();
    check_index::<3>(&periodic, &[&[0], &[0, 1, 2], &[6, 0, 1], &[7]]);

    let alphabet: Vec<_> = (0..=255).rev().cycle().take(2300).collect();
    check_index::<8>(&alphabet, &[&[0, 255], &[255, 254], &[255, 0]]);
}

proptest! {
    #[test]
    fn packed_indexes_match_naive_slices(
        codes in proptest::collection::vec(0u8..8, 0..260),
        pattern in proptest::collection::vec(0u8..8, 0..12),
        start in 0usize..260,
    ) {
        let start = start.min(codes.len());
        let sample = &codes[start..(start + 5).min(codes.len())];
        check_index::<3>(&codes, &[&pattern, sample]);
    }
}

#[test]
fn rank_crosses_checkpoints_at_every_code_width() {
    fn check_width<const BITS: u8>() {
        let mask = ((1u16 << BITS) - 1) as u8;
        let text: Vec<_> = (0..2300)
            .map(|index| ((index ^ (index >> 3)) as u8) & mask)
            .collect();
        check_index::<BITS>(&text, &[&[0], &[mask], &text[255..259], &text[2046..2052]]);
    }

    check_width::<1>();
    check_width::<2>();
    check_width::<3>();
    check_width::<4>();
    check_width::<5>();
    check_width::<6>();
    check_width::<7>();
    check_width::<8>();
}
