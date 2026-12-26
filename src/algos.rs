//! Algorithms over borrowed bit and packed sequences.
//!
//! Packed algorithms order symbols by their numeric codes. Positions are
//! relative to the input view and measured in symbols (bits for `BitStr`).
//! Text and BWT storage stay packed. Index construction uses integer
//! workspaces for suffix positions, ranks, and bucket boundaries.
//!
//! A virtual symbol smaller than every real symbol terminates the sequence.
//! It occupies a row in the index but never consumes a packed code value.
//! Both [`SuffixArray`] and [`BitSuffixArray`] omit the empty suffix from
//! their borrowed `as_ref()` slices.
//!
//! # Example
//!
//! ```
//! use bit_string::{PackedString, algos, packed};
//!
//! #[packed(bits = 2)]
//! #[derive(Clone, Copy, Eq, PartialEq)]
//! enum Symbol { A = 0, B = 1, C = 2 }
//!
//! let text = PackedString::from_chars([Symbol::A, Symbol::B, Symbol::A]);
//! let pattern = PackedString::from_chars([Symbol::A]);
//! let suffixes = algos::suffix_array(text.as_packed_str());
//! assert_eq!(suffixes.as_ref(), &[2, 0, 1]);
//!
//! let index = algos::build_fm_index(suffixes);
//! assert_eq!(algos::count(&index, pattern.as_packed_str()), 2);
//! assert_eq!(algos::locate(&index, pattern.as_packed_str()), &[2, 0]);
//! ```

mod bwt;
mod fm_index;
mod prefix;
mod suffix_array;

pub use bwt::{Bwt, bwt, inverse_bwt};
pub use fm_index::{FmIndex, build_fm_index, count, locate, search};
pub use prefix::{bit_common_prefix_len, common_prefix_len};
pub use suffix_array::{BitSuffixArray, SuffixArray, bit_suffix_array, lcp_array, suffix_array};

use crate::{BitStr, WORD_BITS, code_mask};

#[inline]
fn code_at<const BITS: u8>(bits: BitStr<'_>, index: usize) -> u8 {
    let width = usize::from(BITS);
    debug_assert!(index < bits.bit_len() / width);
    debug_assert!(bits.start().is_multiple_of(width));
    let offset = bits.start() + index * width;
    let words = bits.source().words();
    let word = offset / WORD_BITS;
    let shift = offset % WORD_BITS;
    let mut code = words[word] >> shift;
    // Widths that divide a word never need a second read: both the view
    // start and each code start are aligned to that width.
    if !WORD_BITS.is_multiple_of(width) && shift + width > WORD_BITS {
        code |= words[word + 1] << (WORD_BITS - shift);
    }
    (code as u8) & code_mask::<BITS>()
}
