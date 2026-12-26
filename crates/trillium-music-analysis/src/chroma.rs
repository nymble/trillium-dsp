// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Harmonic Pitch Class Profile (HPCP) chroma extractor (Gómez, 2006).
//!
//! Uses a pre-allocated radix-2 FFT, Hann window, parabolic spectral peak
//! refinement, and cosine-squared pitch-class weighting. Performs zero heap
//! allocations in `extract`.

use core::f32::consts::PI;
use trillium_dsp::fft::{parabolic_peak, Complex32, Radix2Fft};
use trillium_dsp::window::{apply_window, fill_window, WindowType};

/// Real-time 12-bin HPCP chroma extractor (C = 0 .. B = 11).
#[derive(Debug, Clone)]
pub struct HpcpExtractor {
    sample_rate: f32,
    fft_size: usize,
    a4_hz: f32,
    min_freq_hz: f32,
    max_freq_hz: f32,
    fft: Radix2Fft,
    window: Vec<f32>,
    windowed: Vec<f32>,
    fft_scratch: Vec<Complex32>,
    mags: Vec<f32>,
}

impl HpcpExtractor {
    /// Construct an HPCP extractor (recommended `fft_size = 4096` at 44.1/48 kHz).
    pub fn new(sample_rate: f32, fft_size: usize) -> Self {
        let mut window = vec![0.0_f32; fft_size];
        fill_window(WindowType::Hann, &mut window);
        Self {
            sample_rate,
            fft_size,
            a4_hz: 440.0,
            min_freq_hz: 55.0,
            max_freq_hz: 3500.0,
            fft: Radix2Fft::new(fft_size),
            window,
            windowed: vec![0.0_f32; fft_size],
            fft_scratch: vec![Complex32::default(); fft_size],
            mags: vec![0.0_f32; fft_size / 2 + 1],
        }
    }

    pub fn set_a4_hz(&mut self, a4_hz: f32) {
        self.a4_hz = a4_hz.clamp(410.0, 480.0);
    }

    pub fn fft_size(&self) -> usize {
        self.fft_size
    }

    /// Extract a normalized 12-bin chroma vector from `frame` (length `>= fft_size`).
    ///
    /// Returns `(chroma, active)` where `active` is false for silence.
    pub fn extract(&mut self, frame: &[f32]) -> ([f32; 12], bool) {
        let mut chroma = [0.0_f32; 12];
        if frame.len() < self.fft_size {
            return (chroma, false);
        }

        apply_window(&frame[..self.fft_size], &self.window, &mut self.windowed);
        self.fft
            .real_magnitude_spectrum(&self.windowed, &mut self.fft_scratch, &mut self.mags);

        let bin_hz = self.sample_rate / (self.fft_size as f32);
        let k_min = ((self.min_freq_hz / bin_hz).floor() as usize).clamp(2, self.mags.len() - 2);
        let k_max = ((self.max_freq_hz / bin_hz).ceil() as usize).clamp(k_min + 1, self.mags.len() - 2);

        let mut max_mag = 0.0_f32;
        for &m in &self.mags[k_min..=k_max] {
            if m > max_mag {
                max_mag = m;
            }
        }
        // Noise floor relative to FFT length.
        if max_mag < (self.fft_size as f32) * 5e-4 {
            return (chroma, false);
        }

        let peak_floor = max_mag * 0.02; // ~ -34 dB below strongest peak

        for k in k_min..=k_max {
            let m = self.mags[k];
            if m >= peak_floor && m >= self.mags[k - 1] && m > self.mags[k + 1] {
                let (refined_k, refined_mag) =
                    parabolic_peak(self.mags[k - 1], m, self.mags[k + 1], k);
                let freq = refined_k * bin_hz;
                if freq < self.min_freq_hz || freq > self.max_freq_hz {
                    continue;
                }
                // Continuous semitone relative to C (C = 0, A = 9).
                let midi = 69.0 + 12.0 * (freq / self.a4_hz).log2();
                let pc_float = midi.rem_euclid(12.0);
                let weight_energy = refined_mag * refined_mag;

                // Cosine-squared weighting across bins within +/- 0.65 semitone.
                for (pc, bin) in chroma.iter_mut().enumerate() {
                    let mut dist = (pc_float - pc as f32).abs();
                    if dist > 6.0 {
                        dist = 12.0 - dist;
                    }
                    if dist < 0.65 {
                        let w = (0.5 * PI * (dist / 0.65)).cos();
                        *bin += weight_energy * (w * w);
                    }
                }
            }
        }

        let mut max_bin = 0.0_f32;
        for &v in &chroma {
            if v > max_bin {
                max_bin = v;
            }
        }
        if max_bin <= 1e-12 {
            return ([0.0; 12], false);
        }
        for v in &mut chroma {
            *v /= max_bin;
        }
        (chroma, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hpcp_identifies_a_minor_triad_pitch_classes() {
        let sr = 48_000.0;
        let n = 4096;
        let freqs = [220.0_f32, 261.6256, 329.6276]; // A3, C4, E4
        let frame: Vec<f32> = (0..n)
            .map(|i| {
                freqs
                    .iter()
                    .map(|&f| 0.25 * (2.0 * PI * f * i as f32 / sr).sin())
                    .sum()
            })
            .collect();

        let mut hpcp = HpcpExtractor::new(sr, n);
        let (chroma, active) = hpcp.extract(&frame);
        assert!(active);
        // C=0, E=4, A=9 should dominate.
        assert!(chroma[0] > 0.7, "C={}", chroma[0]);
        assert!(chroma[4] > 0.7, "E={}", chroma[4]);
        assert!(chroma[9] > 0.7, "A={}", chroma[9]);
        assert!(chroma[1] < 0.1, "C#={}", chroma[1]);
        assert!(chroma[6] < 0.1, "F#={}", chroma[6]);
    }
}
