extern crate std;

use super::*;
use crate::traits::WordsCodes;
use crate::{WORD_BITS, low_mask};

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
        assert_eq!(scalar::compare::<BITS>(&a, &b), expected);
        assert_eq!(a.compare_code_words::<BITS>(&b), expected);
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
