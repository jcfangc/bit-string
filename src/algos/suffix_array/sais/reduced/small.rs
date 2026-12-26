//! Bounded direct sorting for short reduced texts. Lengths include the
//! unique trailing sentinel. The other names are positive and dense.

use crate::{WORD_BITS, low_mask};
use alloc::{vec, vec::Vec};

// Maximum input length for each bit width of a name. On a Xeon E5-2686 v4,
// these ranges beat recursive SA-IS by at least 15% in the cutoff sweep
// over random, periodic, run and skewed inputs. Pairwise SIMD ranking
// crossed over earlier. Unmeasured architectures keep ordinary dispatch.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
const KEY_LIMIT: [usize; 8] = [0, 96, 63, 41, 34, 51, 47, 74];
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "sse4.1",
    not(target_feature = "avx2")
))]
const KEY_LIMIT: [usize; 8] = [0, 96, 62, 41, 32, 32, 0, 66];
#[cfg(all(
    target_arch = "x86_64",
    not(any(target_feature = "avx2", target_feature = "sse4.1"))
))]
const KEY_LIMIT: [usize; 8] = [0, 96, 62, 41, 32, 33, 40, 78];
#[cfg(not(target_arch = "x86_64"))]
const KEY_LIMIT: [usize; 8] = [0; 8];

pub(super) fn try_sort(symbols: &[u32], alphabet: usize) -> Option<Vec<u32>> {
    let len = symbols.len();
    if len == 1 {
        return Some(vec![0]);
    }
    // Limit direct comparisons to the measured range and skip width
    // calculation on large subproblems. At most 96 names need seven bits.
    if len > 96 {
        return None;
    }
    let width = (alphabet - 1).ilog2() as usize + 1;
    if len <= KEY_LIMIT.get(width).copied().unwrap_or(0) {
        return Some(key(symbols, width));
    }
    // Comparing slices directly extends the six-bit range through 42
    // names on the portable x86-64 and SSE4.1 builds.
    #[cfg(all(target_arch = "x86_64", not(target_feature = "avx2")))]
    if width == 6 && len <= 42 {
        let mut rows: Vec<u32> = (0..len as u32).collect();
        rows.sort_unstable_by(|&a, &b| symbols[a as usize..].cmp(&symbols[b as usize..]));
        return Some(rows);
    }
    None
}

fn key(symbols: &[u32], width: usize) -> Vec<u32> {
    let len = symbols.len() - 1;
    let index_bits = len.ilog2() as usize + 1;
    let required = len * width + index_bits;
    if required <= WORD_BITS {
        sort::<1>(symbols, width, index_bits)
    } else if required <= 2 * WORD_BITS {
        sort::<2>(symbols, width, index_bits)
    } else if required <= 4 * WORD_BITS {
        sort::<4>(symbols, width, index_bits)
    } else {
        // A bounded small problem can use one-word prefix keys and
        // compare only the unrepresented tail when the keys tie.
        sort_prefix(symbols, width, index_bits)
    }
}

// Every name except the sentinel is positive, so omit the sentinel.
// Appending the reverse offset preserves distinct rows and makes the
// packed keys exactly equivalent to lexicographic suffix comparison.
fn sort<const WORDS: usize>(symbols: &[u32], width: usize, index_bits: usize) -> Vec<u32> {
    let len = symbols.len() - 1;
    let mut keys = Vec::with_capacity(symbols.len());
    keys.push([0u64; WORDS]);
    let mut prefix = [0u64; WORDS];
    for (offset, &symbol) in symbols[..len].iter().enumerate().rev() {
        push(&mut prefix, u64::from(symbol), width);
        let mut key = prefix;
        key[WORDS - 1] |= (len - offset) as u64;
        keys.push(key);
    }
    let mask = low_mask(index_bits);
    keys.sort_unstable();
    keys.into_iter()
        .map(|key| (len - (key[WORDS - 1] & mask) as usize) as u32)
        .collect()
}

fn sort_prefix(symbols: &[u32], width: usize, index_bits: usize) -> Vec<u32> {
    let len = symbols.len() - 1;
    let span = (WORD_BITS - index_bits) / width;
    debug_assert!(span > 0);
    let mask = low_mask(index_bits);
    let prefix_mask = u64::MAX << (WORD_BITS - span * width);
    let mut keys = Vec::with_capacity(symbols.len());
    keys.push(0);
    let mut prefix = 0;
    for (offset, &symbol) in symbols[..len].iter().enumerate().rev() {
        prefix = (prefix >> width) | (u64::from(symbol) << (WORD_BITS - width));
        keys.push((prefix & prefix_mask) | (len - offset) as u64);
    }
    keys.sort_unstable_by(|&a, &b| {
        (a & prefix_mask).cmp(&(b & prefix_mask)).then_with(|| {
            let a = (a & mask) as usize;
            let b = (b & mask) as usize;
            if a < span || b < span {
                a.cmp(&b)
            } else {
                symbols[len - a + span..].cmp(&symbols[len - b + span..])
            }
        })
    });
    keys.into_iter()
        .map(|key| (len - (key & mask) as usize) as u32)
        .collect()
}

#[inline]
fn push<const WORDS: usize>(prefix: &mut [u64; WORDS], symbol: u64, width: usize) {
    for j in (1..WORDS).rev() {
        prefix[j] = (prefix[j] >> width) | (prefix[j - 1] << (WORD_BITS - width));
    }
    prefix[0] = (prefix[0] >> width) | (symbol << (WORD_BITS - width));
}
