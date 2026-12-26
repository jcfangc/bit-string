use crate::traits::WordsCodes;
use crate::{WORD_BITS, code_mask};

const WORDS: [u64; 12] = [
    0,
    u64::MAX,
    0x5555_5555_5555_5555,
    0xaaaa_aaaa_aaaa_aaaa,
    0x0123_4567_89ab_cdef,
    0xfedc_ba98_7654_3210,
    u64::MAX,
    0,
    0x0000_ffff_0000_ffff,
    0x3333_3333_3333_3333,
    0xcccc_cccc_cccc_cccc,
    0x8000_0000_0000_0001,
];

#[test]
fn count_matches_individual_codes_at_word_and_vector_boundaries() {
    fn check<const BITS: u8>() {
        let width = usize::from(BITS);
        let lanes = WORD_BITS / width;
        let mask = code_mask::<BITS>();
        for bit_start in [0, 1, width, WORD_BITS - 1, WORD_BITS, WORD_BITS + 1] {
            for count in [
                0,
                1,
                lanes - 1,
                lanes,
                lanes + 1,
                4 * lanes - 1,
                4 * lanes,
                4 * lanes + 1,
                (WORDS.len() * WORD_BITS - bit_start) / width,
            ] {
                let read = |i: usize| {
                    let start = bit_start + i * width;
                    let mut value = 0u8;
                    for shift in 0..width {
                        let bit = start + shift;
                        let word = WORDS[bit / WORD_BITS];
                        value |= ((word >> (bit % WORD_BITS)) as u8 & 1) << shift;
                    }
                    value
                };
                for code in [0, 1, mask >> 1, mask] {
                    let expected = (0..count).filter(|&i| read(i) == code).count();
                    assert_eq!(
                        WORDS.count_code::<BITS>(bit_start, count, code),
                        expected,
                        "BITS={BITS}, bit_start={bit_start}, count={count}, code={code}"
                    );
                }
            }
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

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[test]
fn avx2_matches_scalar_for_every_code() {
    extern crate std;

    use super::{avx2, scalar};
    use crate::lane_ones;

    fn check<const BITS: u8>() {
        let groups = WORDS.as_chunks::<4>().0;
        for n in 0..=groups.len() {
            let count = n * 4 * WORD_BITS / usize::from(BITS);
            for code in 0..=code_mask::<BITS>() {
                let repeated = u64::from(code) * const { lane_ones(BITS as usize) };
                let expected = scalar::count::<BITS>(&WORDS, 0, count, repeated);
                // SAFETY: AVX2 support was detected before calling this helper.
                let actual = unsafe { avx2::count::<BITS>(&groups[..n], repeated) };
                assert_eq!(actual, expected, "BITS={BITS}, groups={n}, code={code}");
            }
        }
    }
    if std::is_x86_feature_detected!("avx2") {
        check::<1>();
        check::<2>();
        check::<4>();
        check::<8>();
    }
}
