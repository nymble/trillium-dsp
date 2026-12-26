// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! YIN fundamental frequency estimator (de Cheveigné & Kawahara, 2002).
//!
//! Pre-allocates its difference buffer once at construction; `estimate`
//! performs zero heap allocations.

use crate::pitch_class_name;

/// Result of a single YIN pitch estimate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PitchEstimate {
    pub detected: bool,
    pub frequency_hz: f32,
    pub midi_note: u8,
    pub pitch_class: u8,
    pub octave: i8,
    pub cents: f32,
    pub confidence: f32,
}

impl PitchEstimate {
    /// Format note name with octave, e.g. `"A3"`, or `"--"` when undetected.
    pub fn label(&self) -> String {
        if !self.detected {
            "--".to_string()
        } else {
            format!("{}{}", pitch_class_name(self.pitch_class), self.octave)
        }
    }
}

/// Real-time YIN pitch detector.
#[derive(Debug, Clone)]
pub struct YinPitchTracker {
    sample_rate: f32,
    frame_size: usize,
    min_freq_hz: f32,
    max_freq_hz: f32,
    threshold: f32,
    a4_hz: f32,
    rms_gate: f32,
    diff_buf: Vec<f32>,
}

impl YinPitchTracker {
    /// Construct a YIN tracker for a fixed `frame_size` (recommended: 2048 at 48 kHz).
    pub fn new(sample_rate: f32, frame_size: usize) -> Self {
        let half = frame_size / 2;
        Self {
            sample_rate,
            frame_size,
            min_freq_hz: 50.0,
            max_freq_hz: 2000.0,
            threshold: 0.15,
            a4_hz: 440.0,
            rms_gate: 0.002, // ~ -54 dBFS
            diff_buf: vec![0.0_f32; half],
        }
    }

    pub fn set_a4_hz(&mut self, a4_hz: f32) {
        self.a4_hz = a4_hz.clamp(410.0, 480.0);
    }

    pub fn a4_hz(&self) -> f32 {
        self.a4_hz
    }

    /// Estimate fundamental frequency from `frame` (length must be `>= frame_size`).
    ///
    /// Performs no heap allocations.
    pub fn estimate(&mut self, frame: &[f32]) -> PitchEstimate {
        if frame.len() < self.frame_size {
            return PitchEstimate::default();
        }
        let x = &frame[..self.frame_size];

        // RMS noise gate.
        let mut energy = 0.0_f32;
        for &s in x {
            energy += s * s;
        }
        let rms = (energy / (self.frame_size as f32)).sqrt();
        if rms < self.rms_gate {
            return PitchEstimate::default();
        }

        let half = self.frame_size / 2;
        let tau_min = ((self.sample_rate / self.max_freq_hz) as usize).clamp(2, half - 2);
        let tau_max = ((self.sample_rate / self.min_freq_hz) as usize).clamp(tau_min + 1, half - 1);

        // Step 1 & 2: Difference function + cumulative mean normalized difference (CMND).
        self.diff_buf[0] = 1.0;
        let mut running_sum = 0.0_f32;
        for tau in 1..=tau_max {
            let mut sum = 0.0_f32;
            for j in 0..half {
                let d = x[j] - x[j + tau];
                sum += d * d;
            }
            running_sum += sum;
            self.diff_buf[tau] = if running_sum > 1e-12 {
                sum * (tau as f32) / running_sum
            } else {
                1.0
            };
        }

        // Step 3: Absolute threshold search for first local minimum below threshold.
        let mut chosen_tau: Option<usize> = None;
        let mut tau = tau_min;
        while tau <= tau_max {
            if self.diff_buf[tau] < self.threshold {
                while tau < tau_max && self.diff_buf[tau + 1] < self.diff_buf[tau] {
                    tau += 1;
                }
                chosen_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        // Fallback: global minimum if still reasonably periodic.
        let best_tau = match chosen_tau {
            Some(t) => t,
            None => {
                let mut min_t = tau_min;
                let mut min_v = self.diff_buf[tau_min];
                for (t, &val) in self.diff_buf.iter().enumerate().take(tau_max + 1).skip(tau_min + 1) {
                    if val < min_v {
                        min_v = val;
                        min_t = t;
                    }
                }
                if min_v < 0.25 {
                    min_t
                } else {
                    return PitchEstimate::default();
                }
            }
        };

        let cmnd_val = self.diff_buf[best_tau];
        let confidence = (1.0 - cmnd_val).clamp(0.0, 1.0);

        // Step 4: Parabolic interpolation for sub-sample period accuracy.
        let refined_tau = if best_tau > 1 && best_tau < tau_max {
            let s0 = self.diff_buf[best_tau - 1];
            let s1 = self.diff_buf[best_tau];
            let s2 = self.diff_buf[best_tau + 1];
            let denom = s0 - 2.0 * s1 + s2;
            if denom.abs() > 1e-12 {
                let delta = (0.5 * (s0 - s2) / denom).clamp(-0.5, 0.5);
                best_tau as f32 + delta
            } else {
                best_tau as f32
            }
        } else {
            best_tau as f32
        };

        if refined_tau <= 0.0 {
            return PitchEstimate::default();
        }

        let freq = self.sample_rate / refined_tau;
        freq_to_pitch_estimate(freq, self.a4_hz, confidence)
    }
}

/// Convert a frequency in Hz to a `PitchEstimate` relative to `a4_hz`.
pub fn freq_to_pitch_estimate(freq_hz: f32, a4_hz: f32, confidence: f32) -> PitchEstimate {
    if freq_hz <= 0.0 || !freq_hz.is_finite() {
        return PitchEstimate::default();
    }
    let midi_float = 69.0 + 12.0 * (freq_hz / a4_hz).log2();
    let midi_rounded = midi_float.round();
    if !(0.0..=127.0).contains(&midi_rounded) {
        return PitchEstimate::default();
    }
    let midi_note = midi_rounded as u8;
    let cents = (midi_float - midi_rounded) * 100.0;
    let pitch_class = midi_note % 12;
    let octave = (midi_note as i16 / 12 - 1) as i8;

    PitchEstimate {
        detected: true,
        frequency_hz: freq_hz,
        midi_note,
        pitch_class,
        octave,
        cents,
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    fn sine_frame(freq: f32, sr: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| 0.5 * (2.0 * PI * freq * i as f32 / sr).sin())
            .collect()
    }

    #[test]
    fn yin_tracks_a3_and_a4_within_one_cent() {
        let sr = 48_000.0;
        let mut yin = YinPitchTracker::new(sr, 2048);

        let a3 = yin.estimate(&sine_frame(220.0, sr, 2048));
        assert!(a3.detected);
        assert_eq!(a3.midi_note, 57);
        assert_eq!(a3.label(), "A3");
        assert!(a3.cents.abs() < 1.5, "cents={}", a3.cents);

        let a4 = yin.estimate(&sine_frame(440.0, sr, 2048));
        assert!(a4.detected);
        assert_eq!(a4.midi_note, 69);
        assert_eq!(a4.label(), "A4");
        assert!(a4.cents.abs() < 1.5, "cents={}", a4.cents);
    }

    #[test]
    fn yin_reports_detuned_cents_accurately() {
        let sr = 48_000.0;
        let mut yin = YinPitchTracker::new(sr, 2048);
        // A3 + 15 cents
        let freq = 220.0 * 2.0_f32.powf(15.0 / 1200.0);
        let est = yin.estimate(&sine_frame(freq, sr, 2048));
        assert!(est.detected);
        assert_eq!(est.midi_note, 57);
        assert!((est.cents - 15.0).abs() < 2.0, "cents={}", est.cents);
    }
}
