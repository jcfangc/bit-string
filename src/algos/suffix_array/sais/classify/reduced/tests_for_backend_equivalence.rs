extern crate std;

use super::*;
use alloc::vec::Vec;

#[test]
fn masks_and_classification_agree_with_scalar() {
    for len in 0..=64 {
        for pattern in 0..4 {
            let a: Vec<_> = (0..len)
                .map(|i| match pattern {
                    0 => (i as u32).wrapping_mul(0xabcd_1234),
                    1 => i as u32,
                    2 => 0x8000_0000,
                    _ => u32::MAX - i as u32,
                })
                .collect();
            let b: Vec<_> = a
                .iter()
                .enumerate()
                .map(|(i, &v)| match i % 3 {
                    0 => v,
                    1 => v.wrapping_add(1),
                    _ => v.wrapping_sub(1),
                })
                .collect();
            let expected = scalar::compare(&a, &b);
            assert_eq!(compare(&a, &b), expected);
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            {
                if std::is_x86_feature_detected!("avx2") {
                    assert_eq!(unsafe { avx2::compare(&a, &b) }, expected);
                }
                if std::is_x86_feature_detected!("sse4.1") {
                    assert_eq!(unsafe { sse41::compare(&a, &b) }, expected);
                }
            }
            #[cfg(target_arch = "aarch64")]
            if std::arch::is_aarch64_feature_detected!("neon") {
                assert_eq!(unsafe { neon::compare(&a, &b) }, expected);
            }
        }
    }

    for len in 1..=260 {
        for pattern in [1, 2, 7, 63, 64, 65, 129] {
            let mut symbols: Vec<u32> = (0..len - 1)
                .map(|i| 1 + ((i / pattern) % 17) as u32)
                .collect();
            symbols.push(0);
            let expected = super::super::classify::<u32>(len, 18, &|i| symbols[i] as usize);
            let actual = classify(&symbols, 18);
            assert_eq!(actual.s_type, expected.s_type);
            assert_eq!(actual.lms, expected.lms);
            assert_eq!(actual.counts, expected.counts);
        }
    }
}
