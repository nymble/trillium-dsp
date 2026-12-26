// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Planned software-defined radio (SDR) signal processing crate.
//!
//! Shares `trillium_dsp::fft::Complex32`, `Radix2Fft`, window functions, and
//! filter primitives with the audio and music crates.

pub use trillium_dsp::fft::Complex32;

/// Planned demodulation modes for baseband I/Q streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemodMode {
    Am,
    FmWide,
    FmNarrow,
    Usb,
    Lsb,
    Cw,
}

/// Configuration for a real-time SDR channelizer and demodulator.
#[derive(Debug, Clone, Copy)]
pub struct SdrChannelConfig {
    pub iq_sample_rate: f64,
    pub audio_sample_rate: f32,
    pub center_offset_hz: f64,
    pub channel_bandwidth_hz: f32,
    pub mode: DemodMode,
}

/// Trait for real-time baseband I/Q demodulators.
pub trait IqDemodulator {
    /// Demodulate complex I/Q input into real audio samples, returning samples written.
    fn demodulate(&mut self, iq_in: &[Complex32], audio_out: &mut [f32]) -> usize;

    /// Reset internal oscillator, decimation, and AGC state.
    fn reset(&mut self);
}
