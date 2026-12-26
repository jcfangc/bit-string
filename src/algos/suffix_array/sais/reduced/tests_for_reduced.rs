use super::super::wide::sais_reduced;
use super::*;

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[test]
fn link_budget_requires_at_least_three_quarters_distinct_names() {
    for (len, min_alphabet) in [(4, 3), (8, 6), (9, 7), (10, 8), (11, 9)] {
        assert!(buckets::fits_link_budget(len, min_alphabet));
        assert!(!buckets::fits_link_budget(len, min_alphabet - 1));
    }
    assert!(!buckets::fits_link_budget(usize::MAX, 2));
}

#[test]
fn dense_names_match_independently_sorted_suffixes() {
    // Cover every short-sort crossover plus wider alphabets and larger
    // recursive calls. Every name must occur at least once.
    assert_eq!(sort(&[0], 1), [0]);
    for len in (2..=100).chain([127, 128, 129, 255, 256, 257, 513, 1025, 4097]) {
        for alphabet in [2, 3, 5, 9, 17, 33, 65, 129, 257, 513, 4097] {
            if alphabet > len {
                continue;
            }
            for pattern in 0..3 {
                let mut symbols: Vec<u32> = (1..alphabet as u32).collect();
                symbols.extend((alphabet - 1..len - 1).map(|i| {
                    1 + (match pattern {
                        0 => mix(i as u64 + 1) as usize,
                        1 => i,
                        _ => i / 31,
                    } % (alphabet - 1)) as u32
                }));
                symbols.push(0);
                let mut expected: Vec<u32> = (0..len as u32).collect();
                expected.sort_unstable_by_key(|&i| &symbols[i as usize..]);
                assert_eq!(sort(&symbols, alphabet), expected);
            }
        }
    }
}

#[test]
fn linked_buckets_fall_back_when_one_name_dominates() {
    // The total collision budget fits, but a single group is oversized.
    let mut symbols = vec![1u32; 97];
    symbols.extend(2..=300);
    symbols.push(0);
    assert!(buckets::fits_link_budget(symbols.len(), 301));
    assert!(buckets::dense_links(&symbols, 301).is_none());
    assert_eq!(sort(&symbols, 301), sais_reduced(&symbols, 301));
}

#[test]
fn direct_names_order_proper_lms_prefixes_after_extensions() {
    // Equal first three or four names, followed by either a new LMS
    // position or further symbols. Include duplicate longer substrings.
    let mut symbols = vec![7];
    for tail in [[1, 5, 1, 6, 4, 2], [1, 5, 1, 6, 4, 3], [1, 5, 1, 6, 4, 2]] {
        symbols.extend(tail);
    }
    symbols.extend([1, 5, 3, 1, 5, 3, 1, 1, 6, 1, 5, 1, 5, 3]);
    let mut symbols = symbols.repeat(128);
    symbols.push(0);
    let classification = classify(&symbols, 8);
    let (names, count) = prefix_names::<15>(&symbols, &classification.lms, 8).unwrap();
    let narrow = prefix_names::<13>(&symbols, &classification.lms, 8).unwrap();
    assert_eq!(narrow, (names.clone(), count));
    let order = sais_reduced(&names, count);
    let sorted: Vec<_> = order
        .iter()
        .map(|&i| classification.lms[i as usize])
        .collect();
    let expected = sais_reduced(&symbols, 8);
    let expected_lms: Vec<_> = expected
        .iter()
        .copied()
        .filter(|p| classification.lms.binary_search(p).is_ok())
        .collect();
    assert_eq!(sorted, expected_lms);
    assert_eq!(sort(&symbols, 8), expected);
}

#[test]
fn dense_buckets_leave_long_ties_for_induction() {
    let mut symbols: Vec<u32> = (1..=500).collect();
    symbols.extend(1..=100);
    symbols.push(0);
    assert!(buckets::dense_links(&symbols, 501).is_none());
    assert!(sort_dense(&symbols, 501).is_none());
    assert_eq!(sort(&symbols, 501), sais_reduced(&symbols, 501));
}

#[test]
fn short_table_and_its_length_limit_agree_with_induction() {
    let mut symbols = [4, 1, 3, 1, 4, 2].repeat(256);
    symbols.push(0);
    for extended in [false, true] {
        if extended {
            symbols.splice(1..1, [1, 1, 1, 1]);
        }
        let classified = classify(&symbols, 5);
        assert_eq!(table_names(&symbols, &classified.lms).is_none(), extended);
        assert_eq!(sort(&symbols, 5), sais_reduced(&symbols, 5));
    }
}

#[test]
fn reduced_induction_handles_last_byte_bucket_and_first_wider_name() {
    for alphabet in [257, 258] {
        let mut symbols = Vec::new();
        // A descending pair creates a dense set of LMS positions.
        // The maximum real name maps to byte 255 only for alphabet 257.
        for i in 0..20_000 {
            symbols.push((alphabet - 1) as u32);
            symbols.push(1 + (i % (alphabet - 2)) as u32);
        }
        symbols.push(0);
        assert_eq!(
            alphabet_fits_buckets(symbols.len(), alphabet),
            alphabet == 257
        );
        assert_eq!(sort(&symbols, alphabet), sais_reduced(&symbols, alphabet));
    }
}
