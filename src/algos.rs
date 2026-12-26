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
mod funcs_for_prefix;
mod suffix_array;

pub use bwt::{Bwt, bwt, inverse_bwt};
pub use fm_index::{FmIndex, build_fm_index, count, locate, search};
pub use funcs_for_prefix::{bit_common_prefix_len, common_prefix_len, lcp_array};
pub use suffix_array::{BitSuffixArray, SuffixArray, bit_suffix_array, suffix_array};
