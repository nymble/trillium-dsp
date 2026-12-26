// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Real-time RMS and peak audio level metering in dBFS.

/// Floor returned for silence.
pub const DBFS_FLOOR: f32 = -96.0;

/// Convert linear amplitude to dBFS, clamped at `DBFS_FLOOR`.
#[inline]
pub fn linear_to_dbfs(linear: f32) -> f32 {
    if linear <= 1e-5 {
        DBFS_FLOOR
    } else {
        (20.0 * linear.log10()).max(DBFS_FLOOR)
    }
}

/// Real-time block level meter with smoothed RMS and peak-hold ballistics.
#[derive(Debug, Clone, Copy)]
pub struct LevelMeter {
    rms_smooth: f32,
    peak_smooth: f32,
    rms_alpha: f32,
    peak_release: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LevelReading {
    pub rms_linear: f32,
    pub peak_linear: f32,
    pub rms_dbfs: f32,
    pub peak_dbfs: f32,
}

impl LevelMeter {
    pub fn new(sample_rate: f32) -> Self {
        // ~120 ms RMS integration, ~300 ms peak release per 256-sample block.
        let blocks_per_sec = (sample_rate / 256.0).max(1.0);
        let rms_alpha = 1.0 - (-1.0 / (0.12 * blocks_per_sec)).exp();
        let peak_release = (-1.0 / (0.30 * blocks_per_sec)).exp();
        Self {
            rms_smooth: 0.0,
            peak_smooth: 0.0,
            rms_alpha: rms_alpha.clamp(0.05, 1.0),
            peak_release: peak_release.clamp(0.5, 0.999),
        }
    }

    pub fn reset(&mut self) {
        self.rms_smooth = 0.0;
        self.peak_smooth = 0.0;
    }

    /// Update the meter with a slice of mono samples (no heap allocation).
    pub fn process_block(&mut self, samples: &[f32]) -> LevelReading {
        if samples.is_empty() {
            return self.reading();
        }
        let mut sum_sq = 0.0_f32;
        let mut peak = 0.0_f32;
        for &s in samples {
            let a = s.abs();
            sum_sq += s * s;
            if a > peak {
                peak = a;
            }
        }
        let rms = (sum_sq / (samples.len() as f32)).sqrt();
        self.rms_smooth += self.rms_alpha * (rms - self.rms_smooth);
        if peak >= self.peak_smooth {
            self.peak_smooth = peak;
        } else {
            self.peak_smooth *= self.peak_release;
        }
        self.reading()
    }

    #[inline]
    pub fn reading(&self) -> LevelReading {
        LevelReading {
            rms_linear: self.rms_smooth,
            peak_linear: self.peak_smooth,
            rms_dbfs: linear_to_dbfs(self.rms_smooth),
            peak_dbfs: linear_to_dbfs(self.peak_smooth),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    #[test]
    fn full_scale_sine_reads_minus_3_dbfs_rms() {
        let mut meter = LevelMeter::new(48_000.0);
        let block: Vec<f32> = (0..256)
            .map(|i| (2.0 * PI * 1000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut r = LevelReading::default();
        for _ in 0..80 {
            r = meter.process_block(&block);
        }
        assert!((r.rms_dbfs - (-3.01)).abs() < 0.25, "rms={}", r.rms_dbfs);
        assert!(r.peak_dbfs > -0.2, "peak={}", r.peak_dbfs);
    }
}
