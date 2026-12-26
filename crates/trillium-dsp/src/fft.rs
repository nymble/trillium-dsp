// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Zero-allocation in-place radix-2 Cooley-Tukey FFT with precomputed twiddles.

use core::f32::consts::PI;

/// Single-precision complex sample.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[repr(C)]
pub struct Complex32 {
    pub re: f32,
    pub im: f32,
}

impl Complex32 {
    #[inline]
    pub const fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn norm_sq(self) -> f32 {
        self.re * self.re + self.im * self.im
    }

    #[inline]
    pub fn norm(self) -> f32 {
        self.norm_sq().sqrt()
    }
}

/// Precomputed radix-2 FFT plan.
///
/// Construct once for a given power-of-two `size`; subsequent calls to
/// `forward`, `inverse`, and `real_magnitude_spectrum` do not allocate.
#[derive(Debug, Clone)]
pub struct Radix2Fft {
    size: usize,
    log2_n: u32,
    bit_rev: Vec<usize>,
    twiddles_re: Vec<f32>,
    twiddles_im: Vec<f32>,
}

impl Radix2Fft {
    /// Create a new FFT plan for a power-of-two length `size >= 2`.
    ///
    /// # Panics
    /// Panics if `size < 2` or `size` is not a power of two.
    pub fn new(size: usize) -> Self {
        assert!(
            size >= 2 && size.is_power_of_two(),
            "FFT size must be a power of two >= 2"
        );
        let log2_n = size.trailing_zeros();

        let mut bit_rev = vec![0usize; size];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            *slot = i.reverse_bits() >> (usize::BITS - log2_n);
        }

        let half = size / 2;
        let mut twiddles_re = vec![0.0_f32; half];
        let mut twiddles_im = vec![0.0_f32; half];
        for k in 0..half {
            let angle = -2.0 * PI * (k as f32) / (size as f32);
            twiddles_re[k] = angle.cos();
            twiddles_im[k] = angle.sin();
        }

        Self {
            size,
            log2_n,
            bit_rev,
            twiddles_re,
            twiddles_im,
        }
    }

    #[inline]
    pub fn size(&self) -> usize {
        self.size
    }

    /// In-place forward complex FFT (unnormalized).
    pub fn forward(&self, buf: &mut [Complex32]) {
        self.transform(buf, false);
    }

    /// In-place inverse complex FFT (normalized by `1 / N`).
    pub fn inverse(&self, buf: &mut [Complex32]) {
        self.transform(buf, true);
        let inv_n = 1.0 / (self.size as f32);
        for c in buf.iter_mut() {
            c.re *= inv_n;
            c.im *= inv_n;
        }
    }

    fn transform(&self, buf: &mut [Complex32], inverse: bool) {
        debug_assert_eq!(buf.len(), self.size);
        let n = self.size;

        for (i, &j) in self.bit_rev.iter().enumerate().take(n) {
            if i < j {
                buf.swap(i, j);
            }
        }

        let sign = if inverse { -1.0_f32 } else { 1.0_f32 };
        let mut step = 1usize;
        for _stage in 0..self.log2_n {
            let half_step = step;
            step <<= 1;
            let twiddle_stride = n / step;

            for group_start in (0..n).step_by(step) {
                for pair in 0..half_step {
                    let tw_idx = pair * twiddle_stride;
                    let wr = self.twiddles_re[tw_idx];
                    let wi = sign * self.twiddles_im[tw_idx];

                    let i0 = group_start + pair;
                    let i1 = i0 + half_step;

                    let u = buf[i0];
                    let v = buf[i1];

                    let tr = wr * v.re - wi * v.im;
                    let ti = wr * v.im + wi * v.re;

                    buf[i0] = Complex32::new(u.re + tr, u.im + ti);
                    buf[i1] = Complex32::new(u.re - tr, u.im - ti);
                }
            }
        }
    }

    /// Compute the one-sided magnitude spectrum (bins `0..=size/2`) of a real input frame.
    ///
    /// `scratch` must have length `self.size()`; `mags_out` must have length `self.size() / 2 + 1`.
    pub fn real_magnitude_spectrum(
        &self,
        real_in: &[f32],
        scratch: &mut [Complex32],
        mags_out: &mut [f32],
    ) {
        debug_assert_eq!(real_in.len(), self.size);
        debug_assert_eq!(scratch.len(), self.size);
        debug_assert_eq!(mags_out.len(), self.size / 2 + 1);

        for (i, &x) in real_in.iter().enumerate() {
            scratch[i] = Complex32::new(x, 0.0);
        }
        self.forward(scratch);

        for (k, mag) in mags_out.iter_mut().enumerate() {
            *mag = scratch[k].norm();
        }
    }
}

/// Parabolic interpolation around a local spectral peak at bin `k`.
///
/// Returns `(refined_bin_index, interpolated_peak_value)`.
#[inline]
pub fn parabolic_peak(left: f32, center: f32, right: f32, k: usize) -> (f32, f32) {
    let denom = left - 2.0 * center + right;
    if denom.abs() < 1e-12 {
        return (k as f32, center);
    }
    let delta = (0.5 * (left - right) / denom).clamp(-0.5, 0.5);
    let peak_val = center - 0.25 * (left - right) * delta;
    (k as f32 + delta, peak_val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::{apply_window, fill_window, WindowType};

    #[test]
    fn fft_round_trip() {
        let fft = Radix2Fft::new(256);
        let original: Vec<Complex32> = (0..256)
            .map(|i| Complex32::new((i as f32 * 0.13).sin(), (i as f32 * 0.07).cos()))
            .collect();
        let mut buf = original.clone();
        fft.forward(&mut buf);
        fft.inverse(&mut buf);
        for (a, b) in original.iter().zip(buf.iter()) {
            assert!((a.re - b.re).abs() < 1e-4);
            assert!((a.im - b.im).abs() < 1e-4);
        }
    }

    #[test]
    fn sine_peak_frequency_accuracy() {
        let sr = 48_000.0_f32;
        let n = 4096;
        let freq = 440.0_f32;
        let fft = Radix2Fft::new(n);

        let mut win = vec![0.0_f32; n];
        fill_window(WindowType::Hann, &mut win);
        let signal: Vec<f32> = (0..n)
            .map(|i| (2.0 * PI * freq * (i as f32) / sr).sin())
            .collect();
        let mut windowed = vec![0.0_f32; n];
        apply_window(&signal, &win, &mut windowed);

        let mut scratch = vec![Complex32::default(); n];
        let mut mags = vec![0.0_f32; n / 2 + 1];
        fft.real_magnitude_spectrum(&windowed, &mut scratch, &mut mags);

        let (peak_bin, _) = mags
            .iter()
            .enumerate()
            .skip(1)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let (refined, _) = parabolic_peak(
            mags[peak_bin - 1],
            mags[peak_bin],
            mags[peak_bin + 1],
            peak_bin,
        );
        let est_freq = refined * sr / (n as f32);
        assert!(
            (est_freq - freq).abs() < 0.5,
            "est_freq={est_freq}, expected={freq}"
        );
    }
}
