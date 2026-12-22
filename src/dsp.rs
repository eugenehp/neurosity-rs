//! Digital signal processing for Neurosity Crown/Notion EEG data.
//!
//! The Neurosity cloud API delivers pre-processed data (band powers, focus,
//! calm) computed on-device. This module provides:
//!
//! - [`BandPowers`] — normalised δ/θ/α/β/γ band powers derived from the
//!   API's [`PowerByBand`](crate::types::PowerByBand) response by averaging
//!   across all EEG channels, matching the display model used in
//!   [neuromore/studio](https://github.com/neuromore/studio).
//! - [`Ema`] — exponential moving average smoother for reducing jitter in
//!   streaming focus / calm scores.
//! - [`alpha_asymmetry`] — frontal alpha asymmetry index (indicator of
//!   approach / withdrawal motivation).

use crate::types::PowerByBand;

// ── Band powers ───────────────────────────────────────────────────────────────

/// EEG frequency band powers (δ/θ/α/β/γ), derived from the cloud API response.
#[derive(Debug, Clone, Copy, Default)]
pub struct BandPowers {
    pub delta: f64,   //  0.5 –  4 Hz
    pub theta: f64,   //  4   –  8 Hz
    pub alpha: f64,   //  8   – 13 Hz
    pub beta:  f64,   // 13   – 30 Hz
    pub gamma: f64,   // 30   – 44 Hz
}

impl BandPowers {
    /// Compute band powers from a [`PowerByBand`] API response by averaging
    /// across all EEG channels.
    pub fn from_power_by_band(pbp: &PowerByBand) -> Self {
        BandPowers {
            delta: avg(&pbp.delta),
            theta: avg(&pbp.theta),
            alpha: avg(&pbp.alpha),
            beta:  avg(&pbp.beta),
            gamma: avg(&pbp.gamma),
        }
    }

    /// Normalise each band as its fraction of total power (sum = 1.0).
    pub fn normalised(&self) -> Self {
        let total = self.delta + self.theta + self.alpha + self.beta + self.gamma;
        if total == 0.0 { return *self; }
        BandPowers {
            delta: self.delta / total,
            theta: self.theta / total,
            alpha: self.alpha / total,
            beta:  self.beta  / total,
            gamma: self.gamma / total,
        }
    }

    /// As array `[delta, theta, alpha, beta, gamma]`.
    pub fn as_array(&self) -> [f64; 5] {
        [self.delta, self.theta, self.alpha, self.beta, self.gamma]
    }

    /// Maximum band power value.
    pub fn max(&self) -> f64 {
        self.as_array().iter().cloned().fold(0.0_f64, f64::max)
    }
}

fn avg(v: &[f64]) -> f64 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
}

// ── EMA smoother ──────────────────────────────────────────────────────────────

/// Exponential moving average smoother.
///
/// Reduces sample-to-sample jitter in streaming API metrics (focus, calm).
///
/// `alpha` controls smoothing: 1.0 = no smoothing, 0.0 = completely frozen.
/// A value of 0.2 works well for 2 Hz polling.
#[derive(Debug, Clone)]
pub struct Ema {
    value: Option<f64>,
    alpha: f64,
}

impl Ema {
    /// Create a new EMA with smoothing factor `alpha` (0 < alpha ≤ 1).
    pub fn new(alpha: f64) -> Self {
        assert!(alpha > 0.0 && alpha <= 1.0, "alpha must be in (0, 1]");
        Ema { value: None, alpha }
    }

    /// Update with a new observation; returns the smoothed value.
    pub fn update(&mut self, x: f64) -> f64 {
        let v = match self.value {
            None    => x,
            Some(p) => self.alpha * x + (1.0 - self.alpha) * p,
        };
        self.value = Some(v);
        v
    }

    /// Current smoothed value, or `0.0` if no observations yet.
    pub fn get(&self) -> f64 { self.value.unwrap_or(0.0) }

    /// Reset to uninitialised state.
    pub fn reset(&mut self) { self.value = None; }
}

// ── Derived metrics ───────────────────────────────────────────────────────────

/// Frontal alpha asymmetry index: `(right_alpha − left_alpha) / (right_alpha + left_alpha)`.
///
/// Positive values indicate left-frontal dominance (approach motivation);
/// negative values indicate right-frontal dominance (withdrawal).
///
/// Returns `0.0` if both inputs are zero.
pub fn alpha_asymmetry(left_alpha: f64, right_alpha: f64) -> f64 {
    let sum = left_alpha + right_alpha;
    if sum == 0.0 { 0.0 } else { (right_alpha - left_alpha) / sum }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn pbp(delta: f64, theta: f64, alpha: f64, beta: f64, gamma: f64) -> PowerByBand {
        PowerByBand {
            delta: vec![delta],
            theta: vec![theta],
            alpha: vec![alpha],
            beta:  vec![beta],
            gamma: vec![gamma],
            info: Default::default(),
        }
    }

    #[test]
    fn test_from_power_by_band_single_channel() {
        let bp = BandPowers::from_power_by_band(&pbp(1.0, 2.0, 3.0, 4.0, 5.0));
        assert!((bp.delta - 1.0).abs() < 1e-9);
        assert!((bp.alpha - 3.0).abs() < 1e-9);
        assert!((bp.gamma - 5.0).abs() < 1e-9);
    }

    #[test]
    fn test_from_power_by_band_multi_channel() {
        let pbp = PowerByBand {
            delta: vec![2.0, 4.0],
            theta: vec![1.0, 3.0],
            alpha: vec![0.0, 0.0],
            beta:  vec![5.0, 5.0],
            gamma: vec![1.0, 1.0],
            info: Default::default(),
        };
        let bp = BandPowers::from_power_by_band(&pbp);
        assert!((bp.delta - 3.0).abs() < 1e-9);
        assert!((bp.theta - 2.0).abs() < 1e-9);
        assert!((bp.beta  - 5.0).abs() < 1e-9);
    }

    #[test]
    fn test_from_power_by_band_empty() {
        let bp = BandPowers::from_power_by_band(&pbp(0.0, 0.0, 0.0, 0.0, 0.0));
        for v in bp.as_array() { assert_eq!(v, 0.0); }
    }

    #[test]
    fn test_normalised_equal_bands() {
        let bp = BandPowers { delta: 1.0, theta: 1.0, alpha: 1.0, beta: 1.0, gamma: 1.0 };
        let n  = bp.normalised();
        for v in n.as_array() { assert!((v - 0.2).abs() < 1e-9); }
    }

    #[test]
    fn test_normalised_zero() {
        let bp = BandPowers::default();
        let n  = bp.normalised();
        for v in n.as_array() { assert_eq!(v, 0.0); }
    }

    #[test]
    fn test_max() {
        let bp = BandPowers { delta: 1.0, theta: 2.0, alpha: 5.0, beta: 3.0, gamma: 4.0 };
        assert!((bp.max() - 5.0).abs() < 1e-9);
    }

    #[test]
    fn test_ema_initial() {
        let mut ema = Ema::new(0.5);
        assert_eq!(ema.update(1.0), 1.0);
    }

    #[test]
    fn test_ema_smoothing() {
        let mut ema = Ema::new(0.5);
        ema.update(0.0);
        let v = ema.update(1.0);
        assert!((v - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_ema_convergence() {
        let mut ema = Ema::new(0.3);
        for _ in 0..100 { ema.update(1.0); }
        assert!((ema.get() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_ema_reset() {
        let mut ema = Ema::new(0.5);
        ema.update(100.0);
        ema.reset();
        assert_eq!(ema.get(), 0.0);
    }

    #[test]
    fn test_alpha_asymmetry_equal() {
        assert!((alpha_asymmetry(1.0, 1.0) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_alpha_asymmetry_positive() {
        let v = alpha_asymmetry(0.0, 1.0);
        assert!((v - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_alpha_asymmetry_zero_inputs() {
        assert_eq!(alpha_asymmetry(0.0, 0.0), 0.0);
    }
}
