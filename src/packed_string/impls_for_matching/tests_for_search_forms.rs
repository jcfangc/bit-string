use crate::packed_string::tests_for_support::{Letter, LetterString};

fn string(values: &[Letter]) -> LetterString {
    LetterString::from_chars(values.iter().copied())
}

#[test]
fn owned_and_view_needles_use_their_typed_search_forms() {
    let haystack = string(&[
        Letter::A,
        Letter::B,
        Letter::C,
        Letter::A,
        Letter::B,
        Letter::C,
        Letter::A,
    ]);
    let needle = string(&[Letter::A, Letter::B, Letter::C]);
    let absent = string(&[Letter::D, Letter::D]);
    let haystack_view = haystack.as_packed_str();
    let needle_view = needle.as_packed_str();
    let absent_view = absent.as_packed_str();

    assert_eq!(haystack.find_string(&needle), Some(0));
    assert_eq!(haystack.find_str(needle_view), Some(0));
    assert_eq!(haystack.rfind_string(&needle), Some(3));
    assert_eq!(haystack.rfind_str(needle_view), Some(3));
    assert!(haystack.contains_string(&needle));
    assert!(haystack.contains_str(needle_view));

    assert_eq!(haystack_view.find_string(&needle), Some(0));
    assert_eq!(haystack_view.find_str(needle_view), Some(0));
    assert_eq!(haystack_view.rfind_string(&needle), Some(3));
    assert_eq!(haystack_view.rfind_str(needle_view), Some(3));
    assert!(haystack_view.contains_string(&needle));
    assert!(haystack_view.contains_str(needle_view));

    assert_eq!(haystack.find_string(&absent), None);
    assert_eq!(haystack.find_str(absent_view), None);
    assert_eq!(haystack.rfind_string(&absent), None);
    assert_eq!(haystack.rfind_str(absent_view), None);
    assert!(!haystack.contains_string(&absent));
    assert!(!haystack.contains_str(absent_view));

    assert_eq!(haystack_view.find_string(&absent), None);
    assert_eq!(haystack_view.find_str(absent_view), None);
    assert_eq!(haystack_view.rfind_string(&absent), None);
    assert_eq!(haystack_view.rfind_str(absent_view), None);
    assert!(!haystack_view.contains_string(&absent));
    assert!(!haystack_view.contains_str(absent_view));
}

#[test]
fn typed_search_forms_accept_nonzero_offset_views() {
    let padded_haystack = string(&[
        Letter::D,
        Letter::A,
        Letter::B,
        Letter::C,
        Letter::A,
        Letter::B,
        Letter::C,
        Letter::A,
    ]);
    let padded_needle = string(&[Letter::D, Letter::A, Letter::B, Letter::C]);
    let needle = string(&[Letter::A, Letter::B, Letter::C]);
    let haystack = padded_haystack.as_packed_str().slice_from(1);
    let needle_view = padded_needle.as_packed_str().slice_from(1);
    let owned_haystack = string(&[
        Letter::A,
        Letter::B,
        Letter::C,
        Letter::A,
        Letter::B,
        Letter::C,
        Letter::A,
    ]);

    assert_eq!(haystack.find_string(&needle), Some(0));
    assert_eq!(haystack.find_str(needle_view), Some(0));
    assert_eq!(haystack.rfind_string(&needle), Some(3));
    assert_eq!(haystack.rfind_str(needle_view), Some(3));
    assert!(haystack.contains_string(&needle));
    assert!(haystack.contains_str(needle_view));

    assert_eq!(owned_haystack.find_str(needle_view), Some(0));
    assert_eq!(owned_haystack.rfind_str(needle_view), Some(3));
    assert!(owned_haystack.contains_str(needle_view));

    let padded_absent = string(&[Letter::D, Letter::D, Letter::D]);
    let absent_view = padded_absent.as_packed_str().slice_from(1);
    assert_eq!(owned_haystack.find_str(absent_view), None);
    assert_eq!(owned_haystack.rfind_str(absent_view), None);
    assert!(!owned_haystack.contains_str(absent_view));
}
