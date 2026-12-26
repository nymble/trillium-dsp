// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! C99 FFI bridge for `trillium-music-analysis` and `trillium-dsp`.

use core::slice;
use trillium_music_analysis::analyzer::{AnalysisSnapshot, MusicAnalyzer};

/// Opaque C handle wrapping `MusicAnalyzer`.
pub struct TrilliumAnalyzer {
    inner: MusicAnalyzer,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TrilliumChordCandidateC {
    pub root: u8,
    pub quality: u8,
    pub score: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TrilliumKeyCandidateC {
    pub tonic: u8,
    pub is_minor: u8,
    pub score: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TrilliumAnalysisSnapshotC {
    pub pitch_detected: u8,
    pub midi_note: u8,
    pub pitch_class: u8,
    pub octave: i8,
    pub frequency_hz: f32,
    pub cents: f32,
    pub pitch_confidence: f32,

    pub chord_detected: u8,
    pub chord_root: u8,
    pub chord_quality: u8,
    pub chord_tone_mask: u16,
    pub chord_confidence: f32,
    pub chord_hold_ms: u32,
    pub chord_alt: [TrilliumChordCandidateC; 2],

    pub key_detected: u8,
    pub key_tonic: u8,
    pub key_is_minor: u8,
    pub key_confidence: f32,
    pub key_alt: [TrilliumKeyCandidateC; 2],

    pub chroma_active: u8,
    pub chroma: [f32; 12],
    pub rms_dbfs: f32,
    pub peak_dbfs: f32,
    pub a4_hz: f32,
}

impl From<AnalysisSnapshot> for TrilliumAnalysisSnapshotC {
    fn from(s: AnalysisSnapshot) -> Self {
        Self {
            pitch_detected: u8::from(s.pitch.detected),
            midi_note: s.pitch.midi_note,
            pitch_class: s.pitch.pitch_class,
            octave: s.pitch.octave,
            frequency_hz: s.pitch.frequency_hz,
            cents: s.pitch.cents,
            pitch_confidence: s.pitch.confidence,

            chord_detected: u8::from(s.chord.detected),
            chord_root: s.chord.root,
            chord_quality: s.chord.quality as u8,
            chord_tone_mask: s.chord.tone_mask,
            chord_confidence: s.chord.confidence,
            chord_hold_ms: s.chord.hold_ms,
            chord_alt: [
                TrilliumChordCandidateC {
                    root: s.chord.alternates[0].root,
                    quality: s.chord.alternates[0].quality as u8,
                    score: s.chord.alternates[0].score,
                },
                TrilliumChordCandidateC {
                    root: s.chord.alternates[1].root,
                    quality: s.chord.alternates[1].quality as u8,
                    score: s.chord.alternates[1].score,
                },
            ],

            key_detected: u8::from(s.key.detected),
            key_tonic: s.key.tonic,
            key_is_minor: u8::from(s.key.is_minor),
            key_confidence: s.key.confidence,
            key_alt: [
                TrilliumKeyCandidateC {
                    tonic: s.key.alternates[0].tonic,
                    is_minor: u8::from(s.key.alternates[0].is_minor),
                    score: s.key.alternates[0].score,
                },
                TrilliumKeyCandidateC {
                    tonic: s.key.alternates[1].tonic,
                    is_minor: u8::from(s.key.alternates[1].is_minor),
                    score: s.key.alternates[1].score,
                },
            ],

            chroma_active: u8::from(s.chroma_active),
            chroma: s.chroma,
            rms_dbfs: s.level.rms_dbfs,
            peak_dbfs: s.level.peak_dbfs,
            a4_hz: s.a4_hz,
        }
    }
}

#[no_mangle]
pub extern "C" fn trillium_analyzer_new(sample_rate: f32) -> *mut TrilliumAnalyzer {
    Box::into_raw(Box::new(TrilliumAnalyzer {
        inner: MusicAnalyzer::new(sample_rate),
    }))
}

/// # Safety
/// `analyzer` must be a pointer returned by `trillium_analyzer_new` or null.
#[no_mangle]
pub unsafe extern "C" fn trillium_analyzer_free(analyzer: *mut TrilliumAnalyzer) {
    if !analyzer.is_null() {
        drop(unsafe { Box::from_raw(analyzer) });
    }
}

/// # Safety
/// `analyzer` must be a valid pointer returned by `trillium_analyzer_new` or null.
#[no_mangle]
pub unsafe extern "C" fn trillium_analyzer_reset(analyzer: *mut TrilliumAnalyzer) {
    if let Some(a) = unsafe { analyzer.as_mut() } {
        a.inner.reset();
    }
}

/// # Safety
/// `analyzer` must be a valid pointer returned by `trillium_analyzer_new` or null.
#[no_mangle]
pub unsafe extern "C" fn trillium_analyzer_set_a4(analyzer: *mut TrilliumAnalyzer, a4_hz: f32) {
    if let Some(a) = unsafe { analyzer.as_mut() } {
        a.inner.set_a4_hz(a4_hz);
    }
}

/// # Safety
/// `analyzer` must be a valid pointer, and `samples` must point to `count` readable `f32` values.
#[no_mangle]
pub unsafe extern "C" fn trillium_analyzer_push_samples(
    analyzer: *mut TrilliumAnalyzer,
    samples: *const f32,
    count: usize,
) -> bool {
    if analyzer.is_null() || samples.is_null() || count == 0 {
        return false;
    }
    let a = unsafe { &mut *analyzer };
    let slice = unsafe { slice::from_raw_parts(samples, count) };
    a.inner.push_samples(slice)
}

/// # Safety
/// `analyzer` and `out_snapshot` must be valid non-null pointers.
#[no_mangle]
pub unsafe extern "C" fn trillium_analyzer_snapshot(
    analyzer: *const TrilliumAnalyzer,
    out_snapshot: *mut TrilliumAnalysisSnapshotC,
) {
    if analyzer.is_null() || out_snapshot.is_null() {
        return;
    }
    let a = unsafe { &*analyzer };
    let snap = TrilliumAnalysisSnapshotC::from(a.inner.snapshot());
    unsafe {
        *out_snapshot = snap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    #[test]
    fn ffi_roundtrip_detects_a4() {
        let sr = 48_000.0;
        let ptr = trillium_analyzer_new(sr);
        let samples: Vec<f32> = (0..8192)
            .map(|i| 0.5 * (2.0 * PI * 440.0 * i as f32 / sr).sin())
            .collect();
        let mut snap = TrilliumAnalysisSnapshotC::default();
        unsafe {
            let updated = trillium_analyzer_push_samples(ptr, samples.as_ptr(), samples.len());
            assert!(updated);
            trillium_analyzer_snapshot(ptr, &mut snap);
            trillium_analyzer_free(ptr);
        }
        assert_eq!(snap.pitch_detected, 1);
        assert_eq!(snap.midi_note, 69);
        assert!(snap.cents.abs() < 2.0);
    }
}
