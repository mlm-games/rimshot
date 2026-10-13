use std::fmt;

/// xorshift64*. The engine pulled in `rand` for this one call, and with it three
/// incompatible `getrandom` lines the wasm build had to carry shims for. A
/// level's layout only ever comes from a fixed seed, so the generator has to be
/// reproducible and nothing else.
#[derive(Clone)]
pub struct Rng(u64);

const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

impl fmt::Debug for Rng {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Rng(..)")
    }
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // xor folds the all-zero state, which xorshift can never leave.
        Self(seed ^ GAMMA)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(GAMMA)
    }

    /// The top 24 bits, so the result is exactly representable in f32.
    pub fn randf(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.randf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_replays_the_same_stream() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..64 {
            assert_eq!(a.randf(), b.randf());
        }
    }

    #[test]
    fn a_zero_seed_still_moves() {
        let mut rng = Rng::new(0);
        let first = rng.next_u64();
        assert_ne!(first, 0, "xorshift is stuck at zero");
        assert_ne!(rng.next_u64(), 0);
    }

    #[test]
    fn randf_stays_inside_the_unit_interval_and_spreads_out() {
        let mut rng = Rng::new(0xB1A9);
        let mut buckets = [0usize; 4];
        for _ in 0..4096 {
            let v = rng.randf();
            assert!((0.0..1.0).contains(&v), "out of range: {v}");
            buckets[(v * 4.0) as usize] += 1;
        }
        for (index, count) in buckets.iter().enumerate() {
            assert!(*count > 700, "quarter {index} only saw {count} of 4096");
        }
    }
}
