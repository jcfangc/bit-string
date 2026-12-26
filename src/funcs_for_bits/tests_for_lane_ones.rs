use super::*;

#[test]
fn marks_only_complete_fields() {
    for width in 1..=WORD_BITS {
        let lanes = WORD_BITS / width;
        let expected = low_mask(lanes * width) / low_mask(width);
        assert_eq!(lane_ones(width), expected);
    }
}
