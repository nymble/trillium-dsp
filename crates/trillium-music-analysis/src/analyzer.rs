// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Unified real-time music analyzer combining metering, YIN pitch tracking,
//! HPCP chroma, chord recognition, and key detection.
//!
//! All internal ring buffers and scratch arrays are pre-allocated on
//! construction; `push_samples` performs zero heap allocations.

use crate::chroma::HpcpExtractor;
use crate::chord::{ChordDetector, ChordEstimate};
use crate::key::{KeyDetector, KeyEstimate, KeyProfileKind};
use crate::pitch::{PitchEstimate, YinPitchTracker};
use trillium_dsp::meter::{LevelMeter, LevelReading};

const PITCH_FRAME_SIZE: usize = 2048;
const CHROMA_FFT_SIZE: usize = 4096;
const DEFAULT_HOP_SIZE: usize = 1024;

/// Complete real-time snapshot produced by `MusicAnalyzer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AnalysisSnapshot {
    pub pitch: PitchEstimate,
    pub chord: ChordEstimate,
    pub key: KeyEstimate,
    pub chroma: [f32; 12],
    pub chroma_active: bool,
    pub level: LevelReading,
    pub a4_hz: f32,
}

/// Real-time streaming audio analyzer.
pub struct MusicAnalyzer {
    sample_rate: f32,
    hop_size: usize,
    ring: Vec<f32>,
    ring_write: usize,
    samples_since_hop: usize,
    frame_scratch: Vec<f32>,
    meter: LevelMeter,
    yin: YinPitchTracker,
    hpcp: HpcpExtractor,
    chord: ChordDetector,
    key: KeyDetector,
    last_snapshot: AnalysisSnapshot,
}

impl MusicAnalyzer {
    /// Create a new real-time analyzer for mono `f32` audio at `sample_rate` Hz.
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate.clamp(8_000.0, 192_000.0);
        let hop_size = DEFAULT_HOP_SIZE;
        let frame_period_ms = (hop_size as f32 / sr) * 1000.0;

        Self {
            sample_rate: sr,
            hop_size,
            ring: vec![0.0_f32; CHROMA_FFT_SIZE],
            ring_write: 0,
            samples_since_hop: 0,
            frame_scratch: vec![0.0_f32; CHROMA_FFT_SIZE],
            meter: LevelMeter::new(sr),
            yin: YinPitchTracker::new(sr, PITCH_FRAME_SIZE),
            hpcp: HpcpExtractor::new(sr, CHROMA_FFT_SIZE),
            chord: ChordDetector::new(frame_period_ms),
            key: KeyDetector::new(frame_period_ms, KeyProfileKind::Blended),
            last_snapshot: AnalysisSnapshot {
                a4_hz: 440.0,
                ..AnalysisSnapshot::default()
            },
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn set_a4_hz(&mut self, a4_hz: f32) {
        let clamped = a4_hz.clamp(410.0, 480.0);
        self.yin.set_a4_hz(clamped);
        self.hpcp.set_a4_hz(clamped);
        self.last_snapshot.a4_hz = clamped;
    }

    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.ring_write = 0;
        self.samples_since_hop = 0;
        self.meter.reset();
        self.chord.reset();
        self.key.reset();
        let a4 = self.last_snapshot.a4_hz;
        self.last_snapshot = AnalysisSnapshot {
            a4_hz: a4,
            ..AnalysisSnapshot::default()
        };
    }

    /// Push a block of mono `f32` samples into the analyzer.
    ///
    /// Returns `true` if one or more analysis hops completed. Performs zero
    /// heap allocations.
    pub fn push_samples(&mut self, samples: &[f32]) -> bool {
        if samples.is_empty() {
            return false;
        }
        let level = self.meter.process_block(samples);
        self.last_snapshot.level = level;

        let mut updated = false;
        let cap = self.ring.len();

        for &s in samples {
            self.ring[self.ring_write] = s;
            self.ring_write += 1;
            if self.ring_write == cap {
                self.ring_write = 0;
            }
            self.samples_since_hop += 1;
            if self.samples_since_hop >= self.hop_size {
                self.samples_since_hop = 0;
                self.run_hop();
                updated = true;
            }
        }
        updated
    }

    fn run_hop(&mut self) {
        let cap = self.ring.len();
        // Copy ring buffer chronologically into frame_scratch without allocating.
        let tail = cap - self.ring_write;
        self.frame_scratch[..tail].copy_from_slice(&self.ring[self.ring_write..]);
        self.frame_scratch[tail..].copy_from_slice(&self.ring[..self.ring_write]);

        let dt_ms = (self.hop_size as f32 / self.sample_rate) * 1000.0;

        // Most recent PITCH_FRAME_SIZE samples for low-latency pitch tracking.
        let pitch_start = cap - PITCH_FRAME_SIZE;
        let pitch = self.yin.estimate(&self.frame_scratch[pitch_start..]);

        // Full 4096-sample window for high-resolution HPCP chroma.
        let (chroma, active) = self.hpcp.extract(&self.frame_scratch);
        let chord = self.chord.update(&chroma, active, dt_ms);
        let key = self.key.update(&chroma, active);

        self.last_snapshot.pitch = pitch;
        self.last_snapshot.chroma = chroma;
        self.last_snapshot.chroma_active = active;
        self.last_snapshot.chord = chord;
        self.last_snapshot.key = key;
    }

    #[inline]
    pub fn snapshot(&self) -> AnalysisSnapshot {
        self.last_snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    fn synth_chord(freqs: &[f32], sr: f32, duration_sec: f32) -> Vec<f32> {
        let n = (sr * duration_sec) as usize;
        let gain = 0.7 / (freqs.len() as f32);
        (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                freqs.iter().map(|&f| gain * (2.0 * PI * f * t).sin()).sum()
            })
            .collect()
    }

    #[test]
    fn analyzer_end_to_end_tone_and_progression() {
        let sr = 48_000.0;
        let mut analyzer = MusicAnalyzer::new(sr);

        // Single A3 tone (220 Hz)
        let tone = synth_chord(&[220.0], sr, 0.25);
        for chunk in tone.chunks(256) {
            analyzer.push_samples(chunk);
        }
        let s1 = analyzer.snapshot();
        assert!(s1.pitch.detected);
        assert_eq!(s1.pitch.label(), "A3");
        assert!(s1.level.rms_dbfs > -20.0);

        // Feed A minor progression: Am -> Dm -> E7 -> Am
        analyzer.reset();
        let prog: [&[f32]; 4] = [
            &[220.0, 261.63, 329.63],       // Am
            &[146.83, 174.61, 220.0],       // Dm
            &[164.81, 207.65, 246.94, 293.66], // E7
            &[220.0, 261.63, 329.63],       // Am
        ];
        for chord_freqs in prog {
            let pcm = synth_chord(chord_freqs, sr, 0.6);
            for chunk in pcm.chunks(256) {
                analyzer.push_samples(chunk);
            }
        }
        let s2 = analyzer.snapshot();
        assert!(s2.chord.detected);
        assert_eq!(s2.chord.label(), "Am");
        assert!(s2.key.detected);
        assert_eq!(s2.key.label(), "A minor");
        assert_eq!(s2.key.camelot(), "8A");
    }
}
