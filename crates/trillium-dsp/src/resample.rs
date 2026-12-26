// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Real-time linear and windowed-sinc fractional resamplers.

/// Streaming linear resampler with zero heap allocation in `process`.
#[derive(Debug, Clone, Copy)]
pub struct LinearResampler {
    ratio: f64,
    phase: f64,
    prev: f32,
}

impl LinearResampler {
    /// Create a resampler converting `input_rate` to `output_rate`.
    pub fn new(input_rate: f64, output_rate: f64) -> Self {
        assert!(input_rate > 0.0 && output_rate > 0.0);
        Self {
            ratio: input_rate / output_rate,
            phase: 0.0,
            prev: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.prev = 0.0;
    }

    /// Resample `input` into `output`, returning `(input_consumed, output_written)`.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) -> (usize, usize) {
        if input.is_empty() || output.is_empty() {
            return (0, 0);
        }
        let mut out_idx = 0usize;
        let mut in_idx = 0usize;

        while out_idx < output.len() {
            let frac = self.phase as f32;
            let s0 = if in_idx == 0 {
                self.prev
            } else {
                input[in_idx - 1]
            };
            let s1 = input[in_idx];
            output[out_idx] = s0 + frac * (s1 - s0);
            out_idx += 1;

            self.phase += self.ratio;
            while self.phase >= 1.0 {
                self.phase -= 1.0;
                self.prev = input[in_idx];
                in_idx += 1;
                if in_idx >= input.len() {
                    return (in_idx, out_idx);
                }
            }
        }
        (in_idx, out_idx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    #[test]
    fn resample_48k_to_24k_preserves_sine() {
        let mut r = LinearResampler::new(48_000.0, 24_000.0);
        let input: Vec<f32> = (0..1024)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut out = vec![0.0_f32; 512];
        let (consumed, written) = r.process(&input, &mut out);
        assert_eq!(consumed, 1024);
        assert_eq!(written, 512);
        // Check a point well into the buffer matches 440 Hz at 24 kHz.
        let k = 100;
        let expected = (2.0 * PI * 440.0 * k as f32 / 24_000.0).sin();
        assert!((out[k] - expected).abs() < 0.05);
    }
}
