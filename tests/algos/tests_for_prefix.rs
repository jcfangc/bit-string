use super::{naive_suffix_array, pack};
use bit_string::{BitString, algos};

#[test]
fn prefix_and_suffix_offsets_are_relative_to_bit_view() {
    let bits = BitString::try_from("00101101001").unwrap();
    let offset = bits.as_bit_str().slice_from(2).slice_until(7);
    assert_eq!(
        algos::bit_common_prefix_len(offset, offset.slice_from(3)),
        3
    );
    let codes = [1, 0, 1, 1, 0, 1, 0];
    let suffixes: algos::BitSuffixArray<'_> = algos::bit_suffix_array(offset);
    assert_eq!(suffixes.as_ref(), naive_suffix_array(&codes));

    // The first differing bit is in the second word of the 22nd code.
    let left = pack::<3>(&[1; 30]);
    let mut codes = [1; 30];
    codes[21] = 5;
    let right = pack::<3>(&codes);
    assert_eq!(
        algos::common_prefix_len(
            left.as_packed_str().slice_from(1),
            right.as_packed_str().slice_from(1),
        ),
        20,
    );
}
