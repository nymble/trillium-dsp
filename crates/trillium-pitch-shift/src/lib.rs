// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Planned real-time pitch shifting and pitch correction crate.
//!
//! Defines the public configuration types and processing trait for upcoming
//! phase-vocoder (Laroche & Dolson, 1999) and TD-PSOLA implementations.

/// Target quantization strategy for real-time pitch correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorrectionTarget {
    /// Nearest 12-TET chromatic semitone.
    Chromatic,
    /// Diatonic scale derived from the detected key (tonic 0..11, major/minor).
    KeyScale { tonic: u8, is_minor: bool },
    /// Custom 12-bit pitch-class mask (bit 0 = C .. bit 11 = B).
    CustomMask(u16),
}

/// Configuration for a real-time pitch shifter / corrector.
#[derive(Debug, Clone, Copy)]
pub struct PitchShiftConfig {
    pub sample_rate: f32,
    pub fft_size: usize,
    pub hop_size: usize,
    pub preserve_formants: bool,
    pub correction_strength: f32,
    pub target: CorrectionTarget,
}

impl Default for PitchShiftConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            fft_size: 1024,
            hop_size: 256,
            preserve_formants: true,
            correction_strength: 0.75,
            target: CorrectionTarget::Chromatic,
        }
    }
}

/// Processing interface for real-time pitch-shifting engines.
pub trait PitchShifter {
    /// Algorithm latency in samples.
    fn latency_samples(&self) -> usize;

    /// Set instantaneous pitch ratio (`1.0` = unity, `2.0` = +1 octave).
    fn set_pitch_ratio(&mut self, ratio: f32);

    /// Process an audio block from `input` into `output` without heap allocation.
    fn process_block(&mut self, input: &[f32], output: &mut [f32]);

    /// Reset internal overlap-add state.
    fn reset(&mut self);
}
