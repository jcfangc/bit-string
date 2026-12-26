use super::bit_suffix_array;

#[test]
fn bit_offsets_borrow_the_rows_after_the_sentinel() {
    let bits = crate::BitString::try_from("11010").unwrap();
    let view = bits.as_bit_str().slice_from(1).slice_until(3);
    for text in [view, view.slice_until(0)] {
        let suffixes = bit_suffix_array(text);
        assert_eq!(suffixes.rows.len(), text.bit_len() + 1);
        assert_eq!(suffixes.rows[0], text.bit_len());
        assert!(core::ptr::eq(suffixes.as_ref(), &suffixes.rows[1..]));
    }
}
