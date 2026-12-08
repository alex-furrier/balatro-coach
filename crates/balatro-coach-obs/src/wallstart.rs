//! Minimal `wall_starts` config type retained for `EnvCfg`.

/// Parsed `wall_starts` key.
#[derive(Clone, Debug, PartialEq)]
pub struct WallCfg {
    /// Probability that an auto-reset restores a snapshot (when the ring is not empty).
    pub prob: f64,
    /// Stakes whose lanes feed the ring (1..=8).
    pub stakes: Vec<u8>,
    /// Inclusive ante range of the snapshots.
    pub ante_lo: i32,
    pub ante_hi: i32,
    /// Probability that an eligible arrival is snapshotted.
    pub take: f64,
    /// Ring capacity (>= 1).
    pub cap: usize,
    /// Redraw the hidden state at restore (fair world); false = exact continuation.
    pub resample: bool,
    /// Seed of the module's own random stream.
    pub seed: u64,
}

impl Default for WallCfg {
    fn default() -> Self {
        WallCfg {
            prob: 0.3,
            stakes: vec![6, 7, 8],
            ante_lo: 4,
            ante_hi: 7,
            take: 0.25,
            cap: 4096,
            resample: true,
            seed: 0,
        }
    }
}

impl WallCfg {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.prob) {
            return Err("wall_starts.prob must be in [0, 1]".into());
        }
        if !(0.0..=1.0).contains(&self.take) {
            return Err("wall_starts.take must be in [0, 1]".into());
        }
        if self.cap == 0 {
            return Err("wall_starts.cap must be >= 1".into());
        }
        if self.stakes.is_empty() || self.stakes.iter().any(|s| !(1..=8).contains(s)) {
            return Err("wall_starts.stakes must be a non-empty list of stakes in 1..=8".into());
        }
        if self.ante_lo < 1 || self.ante_hi < self.ante_lo {
            return Err("wall_starts.antes must be [lo, hi] with 1 <= lo <= hi".into());
        }
        Ok(())
    }
}
