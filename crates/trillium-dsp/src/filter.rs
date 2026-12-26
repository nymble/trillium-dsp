// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Real-time audio filters: Direct Form II Transposed biquad, TPT state-variable
//! filter, DC blocker, and one-pole parameter smoother.

use core::f32::consts::PI;

/// Direct Form II Transposed biquad filter.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Second-order low-pass filter (RBJ Audio EQ Cookbook).
    pub fn lowpass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * (cutoff_hz.clamp(1.0, 0.49 * sample_rate) / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Second-order high-pass filter (RBJ Audio EQ Cookbook).
    pub fn highpass(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * (cutoff_hz.clamp(1.0, 0.49 * sample_rate) / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Constant-0-dB-peak band-pass filter.
    pub fn bandpass(sample_rate: f32, center_hz: f32, q: f32) -> Self {
        let w0 = 2.0 * PI * (center_hz.clamp(1.0, 0.49 * sample_rate) / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Peaking EQ filter.
    pub fn peaking_eq(sample_rate: f32, center_hz: f32, q: f32, gain_db: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * (center_hz.clamp(1.0, 0.49 * sample_rate) / sample_rate);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.05));
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn process_block(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.process(*s);
        }
    }
}

/// Topology-Preserving Transform (TPT / Cytomic) State-Variable Filter.
///
/// Produces simultaneous low-pass, band-pass, and high-pass outputs and stays
/// numerically stable under rapid modulation.
#[derive(Debug, Clone, Copy)]
pub struct TptSvf {
    g: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    ic1eq: f32,
    ic2eq: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SvfOutputs {
    pub lp: f32,
    pub bp: f32,
    pub hp: f32,
}

impl TptSvf {
    pub fn new(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let mut s = Self {
            g: 0.0,
            k: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            ic1eq: 0.0,
            ic2eq: 0.0,
        };
        s.set_params(sample_rate, cutoff_hz, q);
        s
    }

    pub fn set_params(&mut self, sample_rate: f32, cutoff_hz: f32, q: f32) {
        let fc = cutoff_hz.clamp(1.0, 0.48 * sample_rate);
        self.g = (PI * fc / sample_rate).tan();
        self.k = 1.0 / q.max(0.1);
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    pub fn process(&mut self, v0: f32) -> SvfOutputs {
        let v3 = v0 - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let bp = v1;
        let hp = v0 - self.k * v1 - v2;
        SvfOutputs { lp, bp, hp }
    }
}

/// First-order DC-blocking high-pass filter.
#[derive(Debug, Clone, Copy)]
pub struct DcBlocker {
    r: f32,
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    pub fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let r = 1.0 - (2.0 * PI * cutoff_hz / sample_rate).clamp(0.0001, 0.25);
        Self {
            r,
            x1: 0.0,
            y1: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// One-pole exponential smoother for control parameters and meters.
#[derive(Debug, Clone, Copy)]
pub struct OnePole {
    alpha: f32,
    state: f32,
}

impl OnePole {
    pub fn from_time_constant(sample_rate: f32, tau_seconds: f32) -> Self {
        let alpha = if tau_seconds <= 0.0 {
            1.0
        } else {
            1.0 - (-1.0 / (sample_rate * tau_seconds)).exp()
        };
        Self { alpha, state: 0.0 }
    }

    #[inline]
    pub fn process(&mut self, target: f32) -> f32 {
        self.state += self.alpha * (target - self.state);
        self.state
    }

    #[inline]
    pub fn value(&self) -> f32 {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowpass_attenuates_high_frequency() {
        let sr = 48_000.0;
        let mut lp = Biquad::lowpass(sr, 500.0, core::f32::consts::FRAC_1_SQRT_2);
        let mut low_energy = 0.0_f32;
        for i in 0..4096 {
            let x = (2.0 * PI * 100.0 * i as f32 / sr).sin();
            let y = lp.process(x);
            if i > 1024 {
                low_energy += y * y;
            }
        }
        lp.reset();
        let mut high_energy = 0.0_f32;
        for i in 0..4096 {
            let x = (2.0 * PI * 10_000.0 * i as f32 / sr).sin();
            let y = lp.process(x);
            if i > 1024 {
                high_energy += y * y;
            }
        }
        assert!(low_energy > high_energy * 100.0);
    }

    #[test]
    fn dc_blocker_removes_offset() {
        let mut dc = DcBlocker::new(48_000.0, 20.0);
        let mut y = 0.0;
        for _ in 0..20_000 {
            y = dc.process(0.5);
        }
        assert!(y.abs() < 1e-3, "y={y}");
    }
}
