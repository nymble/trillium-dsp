// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Standard analysis windows for STFT and spectral estimation.

use core::f32::consts::PI;

/// Supported window shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowType {
    Rectangular,
    Hann,
    Hamming,
    BlackmanHarris,
}

/// Fill `out` with symmetric/periodic analysis window coefficients.
///
/// Periodic form (dividing by `N`) is used so overlap-add windows sum cleanly.
pub fn fill_window(kind: WindowType, out: &mut [f32]) {
    let n = out.len();
    if n == 0 {
        return;
    }
    let inv_n = 1.0 / (n as f32);
    for (i, slot) in out.iter_mut().enumerate() {
        let phase = 2.0 * PI * (i as f32) * inv_n;
        *slot = match kind {
            WindowType::Rectangular => 1.0,
            WindowType::Hann => 0.5 * (1.0 - phase.cos()),
            WindowType::Hamming => 0.54 - 0.46 * phase.cos(),
            WindowType::BlackmanHarris => {
                0.35875 - 0.48829 * phase.cos() + 0.14128 * (2.0 * phase).cos()
                    - 0.01168 * (3.0 * phase).cos()
            }
        };
    }
}

/// Compute the coherent gain (mean value) of a window.
pub fn coherent_gain(window: &[f32]) -> f32 {
    if window.is_empty() {
        return 0.0;
    }
    let sum: f32 = window.iter().copied().sum();
    sum / (window.len() as f32)
}

/// Multiply `signal` by `window` into `out` without allocating.
#[inline]
pub fn apply_window(signal: &[f32], window: &[f32], out: &mut [f32]) {
    let len = signal.len().min(window.len()).min(out.len());
    for i in 0..len {
        out[i] = signal[i] * window[i];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_coherent_gain_is_half() {
        let mut w = vec![0.0_f32; 1024];
        fill_window(WindowType::Hann, &mut w);
        let gain = coherent_gain(&w);
        assert!((gain - 0.5).abs() < 1e-4, "gain={gain}");
        assert!(w[0].abs() < 1e-6);
        assert!((w[512] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn blackman_harris_bounds() {
        let mut w = vec![0.0_f32; 512];
        fill_window(WindowType::BlackmanHarris, &mut w);
        assert!(w[0].abs() < 1e-3);
        assert!((w[256] - 1.0).abs() < 1e-4);
    }
}
