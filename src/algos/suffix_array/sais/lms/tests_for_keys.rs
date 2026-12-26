use super::super::compact::prefix_key;
use super::encoded_codes;

#[test]
fn prefix_and_name_keys_match_scalar_across_word_boundaries() {
    fn check<const BITS: u8>() {
        let words = [0, u64::MAX, 0x127c_afe0_0555_aaaa, u64::MAX];
        let owner = crate::BitString::from_words(&words, 256).unwrap();
        let width = BITS as usize;
        for offset in [0, 1, 3, 9] {
            let len = 255 / width - offset;
            let bits = owner
                .as_bit_str()
                .slice_from(offset * width)
                .slice_until(len * width);
            for start in 0..len {
                let mut prefix = 0;
                let mut name = 0;
                for count in 1..=64 / (width + 1) {
                    let pos = start + count - 1;
                    let code = if pos < len {
                        bits.get_chunk(pos * width) & crate::low_mask(width)
                    } else {
                        0
                    };
                    prefix = (prefix << width) | code;
                    assert_eq!(prefix_key::<BITS>(bits, start, count), prefix);
                    if pos < len {
                        name = (name << (width + 1)) | (code + 1);
                        assert_eq!(encoded_codes::<BITS>(bits, start, count), name);
                    }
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
