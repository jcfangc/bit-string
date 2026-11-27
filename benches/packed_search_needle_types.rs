#[path = "packed_support/mod.rs"]
mod support;

use bit_string::PackedString;
use divan::{Bencher, black_box};
use support::{Code, packed};

fn main() {
    divan::main();
}

#[derive(Clone, Copy)]
enum MatchCase {
    NearStartHit,
    NearEndHit,
    Absent,
    LateMismatch,
}

struct Fixture<const BITS: u8> {
    haystack: PackedString<Code, BITS>,
    needle: PackedString<Code, BITS>,
    offset_needle: PackedString<Code, BITS>,
    expected_find: Option<usize>,
    expected_rfind: Option<usize>,
    expected_contains: bool,
}

fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn fixture<const BITS: u8>(
    haystack_len: usize,
    needle_len: usize,
    case: MatchCase,
) -> Fixture<BITS> {
    assert!(haystack_len >= needle_len);
    let max_code = if BITS == 8 {
        u8::MAX
    } else {
        ((1u16 << BITS) - 1) as u8
    };
    let haystack_codes: Vec<u8> = match case {
        MatchCase::LateMismatch => vec![0; haystack_len],
        _ => (0..haystack_len)
            .map(|index| (mix64(index as u64 ^ 0x9e37_79b9_7f4a_7c15) % u64::from(max_code)) as u8)
            .collect(),
    };
    let match_start = match case {
        MatchCase::NearStartHit => 1,
        MatchCase::NearEndHit => haystack_len - needle_len - 1,
        MatchCase::Absent | MatchCase::LateMismatch => 0,
    };
    let needle_codes = match case {
        MatchCase::NearStartHit | MatchCase::NearEndHit => {
            haystack_codes[match_start..match_start + needle_len].to_vec()
        }
        MatchCase::Absent => vec![max_code; needle_len],
        MatchCase::LateMismatch => {
            let mut codes = vec![0; needle_len];
            codes[needle_len - 1] = max_code;
            codes
        }
    };
    let mut offset_codes = Vec::with_capacity(needle_len + 1);
    offset_codes.push(0);
    offset_codes.extend_from_slice(&needle_codes);

    let expected_find = match case {
        MatchCase::NearStartHit | MatchCase::NearEndHit => Some(match_start),
        MatchCase::Absent | MatchCase::LateMismatch => None,
    };
    let expected_rfind = expected_find;
    let expected_contains = expected_find.is_some();
    Fixture {
        haystack: packed::<BITS>(&haystack_codes),
        needle: packed::<BITS>(&needle_codes),
        offset_needle: packed::<BITS>(&offset_codes),
        expected_find,
        expected_rfind,
        expected_contains,
    }
}

macro_rules! define_case {
    ($name:ident, $bits:literal, $hay_len:literal, $needle_len:literal, $case:ident) => {
        mod $name {
            use super::*;

            fn inputs() -> Fixture<$bits> {
                let fixture = fixture::<$bits>(
                    $hay_len,
                    $needle_len,
                    MatchCase::$case,
                );
                let aligned_view = fixture.needle.as_packed_str();
                let offset_view = fixture.offset_needle.as_packed_str().slice_from(1);
                assert_eq!(fixture.haystack.find_string(&fixture.needle), fixture.expected_find);
                assert_eq!(fixture.haystack.find_str(aligned_view), fixture.expected_find);
                assert_eq!(fixture.haystack.find_str(offset_view), fixture.expected_find);
                assert_eq!(fixture.haystack.rfind_string(&fixture.needle), fixture.expected_rfind);
                assert_eq!(fixture.haystack.rfind_str(aligned_view), fixture.expected_rfind);
                assert_eq!(fixture.haystack.rfind_str(offset_view), fixture.expected_rfind);
                assert_eq!(fixture.haystack.contains_string(&fixture.needle), fixture.expected_contains);
                assert_eq!(fixture.haystack.contains_str(aligned_view), fixture.expected_contains);
                assert_eq!(fixture.haystack.contains_str(offset_view), fixture.expected_contains);
                fixture
            }

            #[divan::bench(name = concat!("find/", stringify!($name), "/ours_needle_string"))]
            fn find_string(bencher: Bencher) {
                let fixture = inputs();
                bencher.bench(|| {
                    black_box(black_box(&fixture.haystack).find_string(black_box(&fixture.needle)))
                });
            }

            #[divan::bench(name = concat!("find/", stringify!($name), "/ours_aligned_needle_str"))]
            fn find_aligned_str(bencher: Bencher) {
                let fixture = inputs();
                let needle = fixture.needle.as_packed_str();
                bencher.bench(|| black_box(black_box(&fixture.haystack).find_str(black_box(needle))));
            }

            #[divan::bench(name = concat!("find/", stringify!($name), "/ours_offset_needle_str"))]
            fn find_offset_str(bencher: Bencher) {
                let fixture = inputs();
                let needle = fixture.offset_needle.as_packed_str().slice_from(1);
                bencher.bench(|| black_box(black_box(&fixture.haystack).find_str(black_box(needle))));
            }

            #[divan::bench(name = concat!("rfind/", stringify!($name), "/ours_needle_string"))]
            fn rfind_string(bencher: Bencher) {
                let fixture = inputs();
                bencher.bench(|| {
                    black_box(black_box(&fixture.haystack).rfind_string(black_box(&fixture.needle)))
                });
            }

            #[divan::bench(name = concat!("rfind/", stringify!($name), "/ours_aligned_needle_str"))]
            fn rfind_aligned_str(bencher: Bencher) {
                let fixture = inputs();
                let needle = fixture.needle.as_packed_str();
                bencher.bench(|| black_box(black_box(&fixture.haystack).rfind_str(black_box(needle))));
            }

            #[divan::bench(name = concat!("rfind/", stringify!($name), "/ours_offset_needle_str"))]
            fn rfind_offset_str(bencher: Bencher) {
                let fixture = inputs();
                let needle = fixture.offset_needle.as_packed_str().slice_from(1);
                bencher.bench(|| black_box(black_box(&fixture.haystack).rfind_str(black_box(needle))));
            }

            #[divan::bench(name = concat!("contains/", stringify!($name), "/ours_needle_string"))]
            fn contains_string(bencher: Bencher) {
                let fixture = inputs();
                bencher.bench(|| {
                    black_box(black_box(&fixture.haystack).contains_string(black_box(&fixture.needle)))
                });
            }

            #[divan::bench(name = concat!("contains/", stringify!($name), "/ours_aligned_needle_str"))]
            fn contains_aligned_str(bencher: Bencher) {
                let fixture = inputs();
                let needle = fixture.needle.as_packed_str();
                bencher.bench(|| black_box(black_box(&fixture.haystack).contains_str(black_box(needle))));
            }

            #[divan::bench(name = concat!("contains/", stringify!($name), "/ours_offset_needle_str"))]
            fn contains_offset_str(bencher: Bencher) {
                let fixture = inputs();
                let needle = fixture.offset_needle.as_packed_str().slice_from(1);
                bencher.bench(|| black_box(black_box(&fixture.haystack).contains_str(black_box(needle))));
            }
        }
    };
}

define_case!(bits_3_short_near_start, 3, 64, 8, NearStartHit);
define_case!(bits_3_short_near_end, 3, 64, 8, NearEndHit);
define_case!(bits_3_short_absent, 3, 64, 8, Absent);
define_case!(bits_3_short_late_mismatch, 3, 64, 32, LateMismatch);
define_case!(bits_3_long_near_start, 3, 65_536, 32, NearStartHit);
define_case!(bits_3_long_near_end, 3, 65_536, 32, NearEndHit);
define_case!(bits_3_long_absent, 3, 65_536, 32, Absent);
define_case!(bits_3_long_late_mismatch, 3, 65_536, 32, LateMismatch);
define_case!(bits_8_short_near_start, 8, 64, 8, NearStartHit);
define_case!(bits_8_short_near_end, 8, 64, 8, NearEndHit);
define_case!(bits_8_short_absent, 8, 64, 8, Absent);
define_case!(bits_8_short_late_mismatch, 8, 64, 32, LateMismatch);
define_case!(bits_8_long_near_start, 8, 65_536, 32, NearStartHit);
define_case!(bits_8_long_near_end, 8, 65_536, 32, NearEndHit);
define_case!(bits_8_long_absent, 8, 65_536, 32, Absent);
define_case!(bits_8_long_late_mismatch, 8, 65_536, 32, LateMismatch);
