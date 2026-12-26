extern crate std;

use super::*;
use alloc::vec::Vec;

fn mix(mut x: u64) -> u64 {
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    x.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

fn check_masks<const BITS: u8>() {
    let width = BITS as usize;
    let lanes = WORD_BITS / width;
    let mask = low_mask(width);
    for seed in 0..256 {
        let a = core::array::from_fn::<_, 4, _>(|i| mix(seed * 4 + i as u64));
        let b = core::array::from_fn::<_, 4, _>(|i| {
            if seed % 4 == 0 {
                a[i]
            } else {
                mix(seed * 7 + i as u64 + 0x1234)
            }
        });
        let expected = core::array::from_fn::<_, 4, _>(|i| {
            let mut lt = 0;
            let mut eq = 0;
            for j in 0..lanes {
                let av = (a[i] >> (j * width)) & mask;
                let bv = (b[i] >> (j * width)) & mask;
                lt |= u64::from(av < bv) << j;
                eq |= u64::from(av == bv) << j;
            }
            (lt, eq)
        });
        let expected = (expected.map(|x| x.0), expected.map(|x| x.1));
        assert_eq!(scalar::<BITS>(&a, &b), expected);
        assert_eq!(compare::<BITS>(&a, &b), expected);
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            if std::is_x86_feature_detected!("avx2") {
                assert_eq!(unsafe { avx2::compare::<BITS>(&a, &b) }, expected);
            }
            if std::is_x86_feature_detected!("sse4.1") {
                assert_eq!(unsafe { sse41::compare::<BITS>(&a, &b) }, expected);
            }
        }
        #[cfg(target_arch = "aarch64")]
        if std::arch::is_aarch64_feature_detected!("neon") {
            assert_eq!(unsafe { neon::compare::<BITS>(&a, &b) }, expected);
        }
    }
}

#[test]
fn comparison_masks_match_every_backend() {
    check_masks::<1>();
    check_masks::<2>();
    check_masks::<3>();
    check_masks::<4>();
    check_masks::<5>();
    check_masks::<6>();
    check_masks::<7>();
    check_masks::<8>();
}

fn check_classification<const BITS: u8>() {
    let width = BITS as usize;
    let mask = low_mask(width) as u8;
    for pattern in 0..5 {
        // Arbitrary views and runs spanning group and output-word
        // boundaries, including a trailing all-zero run.
        let symbols: Vec<_> = (0..512)
            .map(|i| match pattern {
                0 => mix(i as u64 + 1) as u8 & mask,
                1 => 0,
                2 => (i / 65) as u8 & mask,
                3 => {
                    if i < 256 {
                        mask
                    } else {
                        0
                    }
                }
                _ => [0, mask, 0, mask / 2, mask][i % 5],
            })
            .collect();
        let owner = BitString::from_bool_iter(
            symbols
                .iter()
                .flat_map(|code| (0..BITS).map(move |shift| code & (1 << shift) != 0)),
        );
        for offset in [0, 1, 7, 31, 63] {
            for len in [
                0, 1, 2, 7, 8, 9, 15, 16, 17, 20, 21, 22, 31, 32, 33, 62, 63, 64, 65, 127, 128,
                129, 255, 256, 257, 400,
            ] {
                let bits = owner
                    .as_bit_str()
                    .slice_from(offset * width)
                    .slice_until(len * width);
                let expected = super::super::classify::<u32>(len + 1, (1 << BITS) + 1, &|i| {
                    if i == len {
                        0
                    } else {
                        usize::from(symbols[offset + i]) + 1
                    }
                });
                let check = |actual: Classification<u32>| {
                    assert_eq!(
                        actual.s_type, expected.s_type,
                        "{BITS} {pattern} {len} {offset}"
                    );
                    assert_eq!(actual.counts, expected.counts);
                    assert_eq!(actual.lms, expected.lms);
                };
                check(baseline::<BITS>(bits));
                check(selected::<BITS>(bits));
                if BITS == 1 {
                    check(binary(bits));
                } else {
                    check(blocked::<BITS, false>(bits));
                    if BITS == 4 {
                        check(blocked::<BITS, true>(bits));
                    }
                    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
                    if BITS <= 4 {
                        check(planes::classify::<BITS>(bits));
                    }
                }
            }
        }
    }
}

#[test]
fn blocked_classification_matches_scalar_at_every_width() {
    check_classification::<1>();
    check_classification::<2>();
    check_classification::<3>();
    check_classification::<4>();
    check_classification::<5>();
    check_classification::<6>();
    check_classification::<7>();
    check_classification::<8>();
}

#[test]
fn arithmetic_run_propagation_matches_scalar_recurrence() {
    for take in 1..=64 {
        let valid = low_mask(take);
        let random = (0u64..1024).map(|seed| {
            let eq = mix(seed) & valid;
            let lt = mix(seed.wrapping_mul(17).wrapping_add(1)) & valid & !eq;
            (eq, lt)
        });
        let single_anchor = (0..take).flat_map(|i| {
            let anchor = 1 << i;
            [(valid ^ anchor, anchor), (valid ^ anchor, 0)]
        });
        for (eq, lt) in random
            .chain(single_anchor)
            .chain([(valid, 0), (0, valid), (0, 0)])
        {
            for incoming in [false, true] {
                let mut expected = 0;
                let mut carry = incoming;
                for i in (0..take).rev() {
                    carry = lt & (1 << i) != 0 || (eq & (1 << i) != 0 && carry);
                    expected |= u64::from(carry) << i;
                }
                if take == WORD_BITS {
                    assert_eq!(propagate_by_doubling(lt, eq, incoming), expected);
                }
                assert_eq!(propagate(lt, eq, take, incoming), expected);
            }
        }
    }
}

#[test]
fn batch_lms_offset_extraction_agrees_across_backends() {
    // Include the final eight-position block of a full u32 workspace.
    for base in [100, u32::MAX - 7] {
        for mask in 0..=255u8 {
            let expected: Vec<_> = (0..8)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| i + base)
                .collect();
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            {
                if std::is_x86_feature_detected!("avx2") {
                    let mut out = [0u32; 8];
                    unsafe { avx2::append_positions(out.as_mut_ptr(), base, mask) };
                    assert_eq!(&out[..expected.len()], expected.as_slice());
                }
                if std::is_x86_feature_detected!("sse4.1") {
                    let mut out = [0u32; 8];
                    unsafe { sse41::append_positions(out.as_mut_ptr(), base, mask) };
                    assert_eq!(&out[..expected.len()], expected.as_slice());
                }
            }
            #[cfg(target_arch = "aarch64")]
            if std::arch::is_aarch64_feature_detected!("neon") {
                let mut out = [0u32; 8];
                unsafe { neon::append_positions(out.as_mut_ptr(), base, mask) };
                assert_eq!(&out[..expected.len()], expected.as_slice());
            }
        }
    }
}

#[test]
fn selected_dispatch_matches_baseline_around_every_cutoff() {
    fn check<const BITS: u8>() {
        let minimum = limits::CHOICES[BITS as usize - 1].1;
        let mask = low_mask(BITS as usize) as u8;
        for len in (minimum.saturating_sub(2)..=minimum + 2).chain([1000, 4097]) {
            let symbols: Vec<_> = (0..len + 2)
                .map(|i| mix(i as u64 + 1) as u8 & mask)
                .collect();
            let owner = BitString::from_bool_iter(
                symbols
                    .iter()
                    .flat_map(|code| (0..BITS).map(move |shift| code & (1 << shift) != 0)),
            );
            let bits = owner
                .as_bit_str()
                .slice_from(BITS as usize)
                .slice_until(len * BITS as usize);
            let expected = baseline::<BITS>(bits);
            let actual = selected::<BITS>(bits);
            assert_eq!(actual.s_type, expected.s_type);
            assert_eq!(actual.lms, expected.lms);
            assert_eq!(actual.counts, expected.counts);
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
