#[divan::bench(name = "drain_suffix/len_65536/small/ours_string")]
fn drain_small_suffix_bit_string(bencher: Bencher) {
    drain_suffix_bench(bencher, 65_536 - 65);
}

#[divan::bench(name = "drain_suffix/len_65536/large/ours_string")]
fn drain_large_suffix_bit_string(bencher: Bencher) {
    drain_suffix_bench(bencher, 16_385);
}

fn drain_suffix_bench(bencher: Bencher, start: usize) {
    const LEN: usize = 65_536;
    let input: BitString = (0..LEN).map(|index| index % 3 == 0).collect();
    let interval = UsizeCO::try_new(start, LEN).unwrap();

    bencher.with_inputs(|| input.clone()).bench_refs(|bits| {
        bits.drain_interval_assign(black_box(interval));
        black_box(&*bits);
    });
}
