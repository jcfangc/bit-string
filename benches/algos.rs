#[path = "packed_support/mod.rs"]
mod support;

use bit_string::algos;
use divan::{Bencher, black_box};
use support::{codes, packed};

const LEN: usize = 65_536;

fn main() {
    divan::main();
}

#[divan::bench(args = ["random", "periodic", "near_periodic"])]
fn ours_packed_suffix_array(bencher: Bencher, input: &str) {
    let mut source = codes(2, LEN);
    if input != "random" {
        let period = [0, 1, 0, 2, 0, 1, 3];
        for (i, code) in source.iter_mut().enumerate() {
            if input == "periodic" || !support::mix64(i as u64 + 98_765).is_multiple_of(50) {
                *code = period[i % period.len()];
            }
        }
    }
    let text = packed::<2>(&source);
    let text = text.as_packed_str();
    bencher.bench(|| black_box(algos::suffix_array(black_box(text))));
}

#[divan::bench]
fn ours_packed_bwt(bencher: Bencher) {
    let text = packed::<2>(&codes(2, LEN));
    let suffixes = algos::suffix_array(text.as_packed_str());
    bencher.bench(|| black_box(algos::bwt(black_box(&suffixes))));
}

#[divan::bench]
fn ours_packed_fm_count(bencher: Bencher) {
    let text = packed::<2>(&codes(2, LEN));
    let view = text.as_packed_str();
    let pattern = view.slice_from(LEN / 2).slice_until(16);
    let index = algos::build_fm_index(algos::suffix_array(view));
    bencher.bench(|| black_box(algos::count(black_box(&index), black_box(pattern))));
}
