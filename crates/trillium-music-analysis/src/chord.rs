// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Real-time chord template matching with temporal smoothing and hysteresis
//! (Fujishima, 1999; Harte et al., 2005).

use crate::pitch_class_name;

/// Supported chord qualities (96 templates across 12 roots).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ChordQuality {
    #[default]
    None = 0,
    Major = 1,
    Minor = 2,
    Dominant7 = 3,
    Major7 = 4,
    Minor7 = 5,
    Diminished = 6,
    Augmented = 7,
    Sus4 = 8,
}

impl ChordQuality {
    pub const ALL: [ChordQuality; 8] = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Dominant7,
        ChordQuality::Major7,
        ChordQuality::Minor7,
        ChordQuality::Diminished,
        ChordQuality::Augmented,
        ChordQuality::Sus4,
    ];

    pub fn suffix(self) -> &'static str {
        match self {
            ChordQuality::None => "",
            ChordQuality::Major => "",
            ChordQuality::Minor => "m",
            ChordQuality::Dominant7 => "7",
            ChordQuality::Major7 => "maj7",
            ChordQuality::Minor7 => "m7",
            ChordQuality::Diminished => "dim",
            ChordQuality::Augmented => "aug",
            ChordQuality::Sus4 => "sus4",
        }
    }

    /// Semitone intervals from root.
    pub fn intervals(self) -> &'static [u8] {
        match self {
            ChordQuality::None => &[],
            ChordQuality::Major => &[0, 4, 7],
            ChordQuality::Minor => &[0, 3, 7],
            ChordQuality::Dominant7 => &[0, 4, 7, 10],
            ChordQuality::Major7 => &[0, 4, 7, 11],
            ChordQuality::Minor7 => &[0, 3, 7, 10],
            ChordQuality::Diminished => &[0, 3, 6],
            ChordQuality::Augmented => &[0, 4, 8],
            ChordQuality::Sus4 => &[0, 5, 7],
        }
    }

    /// MIDI note numbers for a close-position voicing centered around C4 (MIDI 60).
    pub fn midi_voicing(self, root: u8) -> ([u8; 4], usize) {
        let base = 48 + (root % 12); // C3..B3 root
        let intervals = self.intervals();
        let mut out = [0u8; 4];
        for (i, &iv) in intervals.iter().enumerate().take(4) {
            out[i] = base + iv;
        }
        (out, intervals.len().min(4))
    }
}

/// A single chord candidate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChordCandidate {
    pub root: u8,
    pub quality: ChordQuality,
    pub score: f32,
}

impl ChordCandidate {
    pub fn label(&self) -> String {
        if self.quality == ChordQuality::None {
            "--".to_string()
        } else {
            format!("{}{}", pitch_class_name(self.root), self.quality.suffix())
        }
    }
}

/// Real-time chord detector output including alternates and hold duration.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChordEstimate {
    pub detected: bool,
    pub root: u8,
    pub quality: ChordQuality,
    pub confidence: f32,
    pub hold_ms: u32,
    pub alternates: [ChordCandidate; 2],
    /// Bitmask of chord pitch classes (bit `pc` set if part of current chord).
    pub tone_mask: u16,
}

impl ChordEstimate {
    pub fn label(&self) -> String {
        if !self.detected || self.quality == ChordQuality::None {
            "--".to_string()
        } else {
            format!("{}{}", pitch_class_name(self.root), self.quality.suffix())
        }
    }
}

struct ChordTemplate {
    root: u8,
    quality: ChordQuality,
    weights: [f32; 12],
    norm: f32,
}

/// Real-time chord detector with EMA chroma smoothing and hysteresis.
pub struct ChordDetector {
    templates: Vec<ChordTemplate>,
    smooth_chroma: [f32; 12],
    ema_alpha: f32,
    current: ChordCandidate,
    pending: ChordCandidate,
    pending_frames: u32,
    hysteresis_frames: u32,
    hold_ms: f32,
    alternates: [ChordCandidate; 2],
    detected: bool,
    min_score: f32,
}

impl ChordDetector {
    pub fn new(frame_period_ms: f32) -> Self {
        let mut templates = Vec::with_capacity(96);
        for root in 0..12u8 {
            for &quality in &ChordQuality::ALL {
                let mut weights = [0.0_f32; 12];
                for (idx, &iv) in quality.intervals().iter().enumerate() {
                    let w = match idx {
                        0 => 1.0,  // root
                        1 => 0.95, // third / fourth
                        2 => 0.90, // fifth
                        _ => 0.85, // seventh
                    };
                    weights[((root + iv) % 12) as usize] = w;
                }
                let norm = weights.iter().map(|w| w * w).sum::<f32>().sqrt();
                templates.push(ChordTemplate {
                    root,
                    quality,
                    weights,
                    norm,
                });
            }
        }

        let tau_ms = 260.0_f32;
        let ema_alpha = (1.0 - (-frame_period_ms / tau_ms).exp()).clamp(0.05, 0.95);
        let hysteresis_frames = ((160.0 / frame_period_ms).round() as u32).max(2);

        Self {
            templates,
            smooth_chroma: [0.0; 12],
            ema_alpha,
            current: ChordCandidate::default(),
            pending: ChordCandidate::default(),
            pending_frames: 0,
            hysteresis_frames,
            hold_ms: 0.0,
            alternates: [ChordCandidate::default(); 2],
            detected: false,
            min_score: 0.62,
        }
    }

    pub fn reset(&mut self) {
        self.smooth_chroma = [0.0; 12];
        self.current = ChordCandidate::default();
        self.pending = ChordCandidate::default();
        self.pending_frames = 0;
        self.hold_ms = 0.0;
        self.alternates = [ChordCandidate::default(); 2];
        self.detected = false;
    }

    /// Update chord estimate with a new normalized chroma frame (zero allocations).
    pub fn update(&mut self, chroma: &[f32; 12], active: bool, dt_ms: f32) -> ChordEstimate {
        if !active {
            for c in &mut self.smooth_chroma {
                *c *= 0.85;
            }
            self.pending_frames = 0;
            if self.smooth_chroma.iter().copied().fold(0.0_f32, f32::max) < 0.08 {
                self.detected = false;
                self.hold_ms = 0.0;
                self.current = ChordCandidate::default();
            }
            return self.snapshot();
        }

        for i in 0..12 {
            self.smooth_chroma[i] += self.ema_alpha * (chroma[i] - self.smooth_chroma[i]);
        }

        let chroma_norm = self
            .smooth_chroma
            .iter()
            .map(|c| c * c)
            .sum::<f32>()
            .sqrt();
        if chroma_norm < 1e-6 {
            self.detected = false;
            return self.snapshot();
        }

        let mut top = [ChordCandidate::default(); 3];
        for tmpl in &self.templates {
            let mut dot = 0.0_f32;
            for i in 0..12 {
                dot += self.smooth_chroma[i] * tmpl.weights[i];
            }
            let score = (dot / (chroma_norm * tmpl.norm)).clamp(0.0, 1.0);
            if score > top[0].score {
                top[2] = top[1];
                top[1] = top[0];
                top[0] = ChordCandidate {
                    root: tmpl.root,
                    quality: tmpl.quality,
                    score,
                };
            } else if score > top[1].score {
                top[2] = top[1];
                top[1] = ChordCandidate {
                    root: tmpl.root,
                    quality: tmpl.quality,
                    score,
                };
            } else if score > top[2].score {
                top[2] = ChordCandidate {
                    root: tmpl.root,
                    quality: tmpl.quality,
                    score,
                };
            }
        }

        self.alternates = [top[1], top[2]];

        if top[0].score < self.min_score {
            self.pending_frames = 0;
            return self.snapshot();
        }

        if !self.detected {
            self.current = top[0];
            self.detected = true;
            self.hold_ms = dt_ms;
            self.pending_frames = 0;
        } else if top[0].root == self.current.root && top[0].quality == self.current.quality {
            self.current.score = top[0].score;
            self.hold_ms += dt_ms;
            self.pending_frames = 0;
        } else {
            if top[0].root == self.pending.root && top[0].quality == self.pending.quality {
                self.pending_frames += 1;
                self.pending.score = top[0].score;
            } else {
                self.pending = top[0];
                self.pending_frames = 1;
            }
            if self.pending_frames >= self.hysteresis_frames {
                self.current = self.pending;
                self.hold_ms = dt_ms * (self.pending_frames as f32);
                self.pending_frames = 0;
            } else {
                self.hold_ms += dt_ms;
            }
        }

        self.snapshot()
    }

    pub fn snapshot(&self) -> ChordEstimate {
        let mut tone_mask = 0u16;
        if self.detected {
            for &iv in self.current.quality.intervals() {
                tone_mask |= 1u16 << ((self.current.root + iv) % 12);
            }
        }
        ChordEstimate {
            detected: self.detected,
            root: self.current.root,
            quality: self.current.quality,
            confidence: self.current.score,
            hold_ms: self.hold_ms as u32,
            alternates: self.alternates,
            tone_mask,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_a_minor_and_g7_chords() {
        let mut det = ChordDetector::new(42.0);
        let mut am_chroma = [0.0_f32; 12];
        am_chroma[9] = 1.0; // A
        am_chroma[0] = 0.9; // C
        am_chroma[4] = 0.95; // E

        let mut est = ChordEstimate::default();
        for _ in 0..8 {
            est = det.update(&am_chroma, true, 42.0);
        }
        assert!(est.detected);
        assert_eq!(est.label(), "Am");

        // Switch to G7 (G=7, B=11, D=2, F=5).
        let mut g7_chroma = [0.0_f32; 12];
        g7_chroma[7] = 1.0;
        g7_chroma[11] = 0.9;
        g7_chroma[2] = 0.9;
        g7_chroma[5] = 0.85;
        for _ in 0..12 {
            est = det.update(&g7_chroma, true, 42.0);
        }
        assert_eq!(est.label(), "G7");
    }
}
