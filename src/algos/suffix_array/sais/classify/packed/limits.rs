//! Minimum symbol counts for each width, indexed by BITS - 1.
//! The cutoffs were measured on a Xeon E5-2686 v4 across seven input
//! distributions at offsets zero and one. Smaller inputs use the simpler
//! word or scalar classifier. CPU features are fixed at compile time.

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(super) enum Method {
    Baseline,
    Binary,
    ScalarBlock,
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    Planes,
    Blocked,
}

use Method::*;

// At 64 symbols the dense BMI2 planes won all 14 cases per width
// for BITS 2–4. Each plane feeds both the comparisons and histogram.
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx2",
    target_feature = "bmi2"
))]
pub(super) const CHOICES: [(Method, usize); 8] = [
    (Binary, 4096),
    (Planes, 64),
    (Planes, 64),
    (Planes, 64),
    (Blocked, 32),
    (Blocked, 64),
    (Blocked, 128),
    (Blocked, 128),
];

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "avx2",
    not(target_feature = "bmi2")
))]
pub(super) const CHOICES: [(Method, usize); 8] = [
    (Binary, 128),
    (Baseline, 0),
    (Baseline, 0),
    (Blocked, 64),
    (Blocked, 64),
    (Blocked, 128),
    (Blocked, 128),
    (Blocked, 128),
];

#[cfg(all(
    target_arch = "x86_64",
    target_feature = "sse4.1",
    not(target_feature = "avx2")
))]
pub(super) const CHOICES: [(Method, usize); 8] = [
    (Binary, 512),
    (Blocked, 256),
    (Baseline, 0),
    (Blocked, 64),
    (Blocked, 64),
    (Blocked, 128),
    (Blocked, 128),
    (Blocked, 128),
];

#[cfg(all(
    target_arch = "x86_64",
    not(any(target_feature = "avx2", target_feature = "sse4.1"))
))]
pub(super) const CHOICES: [(Method, usize); 8] = [
    (Binary, 128),
    (Baseline, 0),
    (Baseline, 0),
    (ScalarBlock, 1024),
    (Blocked, 64),
    (Blocked, 64),
    (Blocked, 128),
    (Blocked, 128),
];

// No native crossover measurements yet for other targets.
#[cfg(not(target_arch = "x86_64"))]
pub(super) const CHOICES: [(Method, usize); 8] = [(Baseline, 0); 8];
