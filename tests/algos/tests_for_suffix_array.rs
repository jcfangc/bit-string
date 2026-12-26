use super::{check_index, naive_suffix_array, pack};
use bit_string::{BitString, algos};

fn sample_codes(len: usize, mask: u8) -> Vec<u8> {
    let mut state = 0x1234_5678u32;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8 & mask
        })
        .collect()
}

fn check_suffix_order<const BITS: u8>(text: &[u8]) {
    // Place both ends of the view inside the backing allocation.
    let mut source = vec![1, 0, 1];
    source.extend_from_slice(text);
    source.push(1);
    let owner = pack::<BITS>(&source);
    let view = owner.as_packed_str().slice_from(3).slice_until(text.len());
    assert_eq!(
        algos::suffix_array(view).as_ref(),
        naive_suffix_array(text),
        "{BITS} bits, len {}",
        text.len()
    );
}

fn varied<const BITS: u8>() {
    let mask = ((1u16 << BITS) - 1) as u8;
    let mut state = 0x1234_5678u32;
    for len in (0..=85).chain([95, 96, 97, 127, 128, 129, 255, 256, 257, 1100]) {
        let random: Vec<_> = (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8 & mask
            })
            .collect();
        check_suffix_order::<BITS>(&random);
        let periodic: Vec<_> = [0, mask, 0, mask / 2, mask]
            .into_iter()
            .cycle()
            .take(len)
            .collect();
        check_suffix_order::<BITS>(&periodic);
    }
    let mut long = vec![mask; 1200];
    long[0] = 0;
    long[400] = 0;
    long[800] = 0;
    check_suffix_order::<BITS>(&long);
    check_suffix_order::<BITS>(&[0; 512]);
}

#[test]
fn suffix_order_matches_exhaustive_short_binary_inputs() {
    for len in 0..=9 {
        for value in 0..1 << len {
            let codes: Vec<_> = (0..len).map(|shift| ((value >> shift) & 1) as u8).collect();
            check_suffix_order::<1>(&codes);
            let bits: BitString = codes.iter().map(|&code| code != 0).collect();
            assert_eq!(
                algos::bit_suffix_array(bits.as_bit_str()).as_ref(),
                naive_suffix_array(&codes)
            );
        }
    }
}

#[test]
fn periodic_suffixes_with_partial_copies() {
    for period in [1, 2, 7, 63, 64, 83] {
        let mut block = vec![0; period];
        block[0] = 3;
        let len = (period * 32).max(128) + period / 2;
        let mut text: Vec<_> = block.into_iter().cycle().take(len).collect();
        check_index::<2>(&text, &[&[0, 3], &[3, 0]]);
        // Change the final symbol while keeping the repeated prefix.
        text[len - 1] = 1;
        check_index::<2>(&text, &[&[1], &[3, 0]]);
    }
}

#[test]
fn suffixes_handle_split_codes_sparse_alphabets_and_zero_tails() {
    fn check_width<const BITS: u8>() {
        let mask = ((1u16 << BITS) - 1) as u8;
        let mut text = sample_codes(2051, mask);
        text.copy_within(0..80, 100);
        // Short all-zero suffixes must precede extensions of those suffixes.
        text[2019..].fill(0);
        check_index::<BITS>(&text, &[&text[100..125], &[0, 0, 0]]);
        if BITS == 1 {
            let bits: BitString = text.iter().map(|&c| c != 0).collect();
            let shifted = bits.as_bit_str().slice_from(5);
            assert_eq!(
                algos::bit_suffix_array(shifted).as_ref(),
                naive_suffix_array(&text[5..])
            );
        }
    }
    check_width::<1>();
    check_width::<2>();
    check_width::<3>();
    check_width::<4>();
    check_width::<5>();
    check_width::<6>();
    check_width::<7>();
    check_width::<8>();

    let mut sparse = sample_codes(4096, 3);
    for code in &mut sparse {
        *code = [0, 5, 200, 255][*code as usize];
    }
    check_index::<8>(&sparse, &[&[255, 0], &[5, 200]]);
}

#[test]
fn large_inputs_and_repeated_interior_match_reference_order() {
    // Exercise packed suffix ordering on a large, non-word-aligned view.
    let mut text = sample_codes(150_001, 3);
    let packed = pack::<2>(&text);
    let view = packed.as_packed_str().slice_from(3);
    assert_eq!(
        algos::suffix_array(view).as_ref(),
        naive_suffix_array(&text[3..])
    );

    // The two copies have long equal prefixes without a global period.
    text.truncate(8192);
    text.copy_within(1..4096, 4096);
    check_index::<2>(&text, &[&text[1..9]]);
}

#[test]
fn near_periodic_suffixes_handle_both_directions_and_tied_gaps() {
    // The same rotation can repeat for different distances before a
    // symbol smaller or larger than expected breaks the pattern.
    let mut text: Vec<_> = [3, 1, 2, 6].into_iter().cycle().take(8197).collect();
    for (j, i) in (17..text.len()).step_by(44).enumerate() {
        text[i] = if j % 3 == 0 { 0 } else { 7 };
    }
    text[0] = 6;
    text[8196] = 0;
    check_index::<3>(&text, &[&[6, 3], &[7, 2], &[0]]);

    let runs: Vec<_> = sample_codes(300, 3)
        .into_iter()
        .flat_map(|symbol| core::iter::repeat_n(symbol, 32))
        .collect();
    check_index::<2>(&runs, &[&[3; 32], &[1, 0]]);

    // Very few nonzero symbols with a long common zero run.
    let mut sparse = vec![0; 4097];
    sparse[0] = 1;
    sparse[4096] = 255;
    let owner = pack::<8>(&sparse);
    assert_eq!(
        algos::suffix_array(owner.as_packed_str()).as_ref(),
        naive_suffix_array(&sparse)
    );
}

#[test]
fn sparse_zero_runs_order_nonzero_and_all_zero_suffixes() {
    let mut text = vec![0; 4103];
    for (i, code) in sample_codes(450, 3).into_iter().enumerate() {
        text[i * 9] = code + 1;
    }
    // A nonzero first symbol has no predecessor. Include adjacent marks
    // and a long final zero run, then try an initial run and a nonzero end.
    text[1] = 6;
    check_index::<3>(&text, &[&[6, 0], &[0; 30]]);
    text[0] = 0;
    text[1] = 0;
    text[4102] = 2;
    check_index::<3>(&text, &[&[0, 2], &[0; 30]]);
}

#[test]
fn suffix_order_matches_reference_at_all_widths() {
    varied::<1>();
    varied::<2>();
    varied::<3>();
    varied::<4>();
    varied::<5>();
    varied::<6>();
    varied::<7>();
    varied::<8>();
}

#[test]
fn induced_lms_order_survives_long_ties_and_partial_periods() {
    // Prefix ties can reach the end of the view or break deep in a
    // repetition. Exercise both orders of unequal continuations.
    for period in [2, 3, 7, 16, 17, 31, 32, 33, 65, 127, 256] {
        let mut motif = sample_codes(period, 3);
        motif[0] = 0;
        motif[1] = 3;
        let mut text: Vec<_> = motif.into_iter().cycle().take(8191).collect();
        check_suffix_order::<2>(&text);
        text[3999] ^= 3;
        check_suffix_order::<2>(&text);
    }
    // A 13-symbol gap exceeds the 10-symbol key but fits in one
    // 3-bit word read. Change only the part outside the key.
    let mut motif = [0; 13];
    motif[12] = 7;
    let mut text = motif.repeat(64);
    text.extend([0; 11]);
    check_suffix_order::<3>(&text);
    text[30 * 13 + 12] = 6;
    check_suffix_order::<3>(&text);
    let mut text = vec![0; 16_383];
    for (i, x) in sample_codes(1200, 254).into_iter().enumerate() {
        text[13 * i] = x + 1;
    }
    check_suffix_order::<8>(&text);
    check_suffix_order::<3>(&sample_codes(16385, 7));
    check_suffix_order::<5>(&sample_codes(32771, 31));
}

#[test]
fn packed_short_order_handles_bucket_limits_and_zero_padding() {
    // The direct sort must defer unresolved full keys to induction.
    // A short suffix ending in real zero codes still sorts first.
    for n in [4096, 8127, 8128] {
        let mut text = sample_codes(n, 127);
        text[n - 5..].fill(0);
        check_suffix_order::<7>(&text);
        text.copy_within(11..24, 201);
        check_suffix_order::<7>(&text);
    }
    for n in [32639, 32640] {
        let mut text = sample_codes(n, 255);
        text[n - 6..].fill(0);
        check_suffix_order::<8>(&text);
    }
}
