// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Dual-profile musical key detection with EMA chroma accumulation and hysteresis.
//!
//! Combines the Albrecht & Shanahan (2013) corpus-trained profile with the
//! Sha'ath (2011) EDM/pop profile (plus optional Krumhansl-Kessler 1990 and
//! Temperley 1999 profiles) and reports Camelot wheel notation alongside
//! standard key names.

use crate::pitch_class_name;

/// Selectable key-profile family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum KeyProfileKind {
    /// Balanced blend of Albrecht & Shanahan (2013) and Sha'ath (2011).
    #[default]
    Blended = 0,
    /// Albrecht & Shanahan (2013) corpus-trained profile.
    AlbrechtShanahan = 1,
    /// Sha'ath (2011) profile tuned for pop/electronic recordings.
    Shaath = 2,
    /// Krumhansl-Kessler (1990) probe-tone profile.
    KrumhanslKessler = 3,
}

// Krumhansl & Kessler (1990)
const KK_MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const KK_MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

// Albrecht & Shanahan (2013)
const AS_MAJOR: [f32; 12] = [
    0.238, 0.006, 0.111, 0.006, 0.137, 0.094, 0.016, 0.214, 0.009, 0.080, 0.008, 0.081,
];
const AS_MINOR: [f32; 12] = [
    0.220, 0.006, 0.104, 0.123, 0.019, 0.103, 0.012, 0.214, 0.062, 0.022, 0.061, 0.052,
];

// Sha'ath (2011)
const SHAATH_MAJOR: [f32; 12] = [
    6.6, 2.0, 3.5, 2.3, 4.6, 4.0, 2.5, 5.2, 2.4, 3.7, 2.3, 3.4,
];
const SHAATH_MINOR: [f32; 12] = [
    6.5, 2.7, 3.5, 5.4, 2.6, 3.5, 2.5, 5.2, 4.0, 2.7, 4.3, 3.2,
];

// Camelot wheel codes indexed by pitch class (C=0 .. B=11).
const CAMELOT_MAJOR: [&str; 12] = [
    "8B", "3B", "10B", "5B", "12B", "7B", "2B", "9B", "4B", "11B", "6B", "1B",
];
const CAMELOT_MINOR: [&str; 12] = [
    "5A", "12A", "7A", "2A", "9A", "4A", "11A", "6A", "1A", "8A", "3A", "10A",
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KeyCandidate {
    pub tonic: u8,
    pub is_minor: bool,
    pub score: f32,
}

impl KeyCandidate {
    pub fn label(&self) -> String {
        let mode = if self.is_minor { "minor" } else { "major" };
        format!("{} {}", pitch_class_name(self.tonic), mode)
    }

    pub fn camelot(&self) -> &'static str {
        let idx = (self.tonic % 12) as usize;
        if self.is_minor {
            CAMELOT_MINOR[idx]
        } else {
            CAMELOT_MAJOR[idx]
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct KeyEstimate {
    pub detected: bool,
    pub tonic: u8,
    pub is_minor: bool,
    pub confidence: f32,
    pub alternates: [KeyCandidate; 2],
}

impl KeyEstimate {
    pub fn label(&self) -> String {
        if !self.detected {
            "--".to_string()
        } else {
            let mode = if self.is_minor { "minor" } else { "major" };
            format!("{} {}", pitch_class_name(self.tonic), mode)
        }
    }

    pub fn camelot(&self) -> &'static str {
        if !self.detected {
            "--"
        } else {
            let idx = (self.tonic % 12) as usize;
            if self.is_minor {
                CAMELOT_MINOR[idx]
            } else {
                CAMELOT_MAJOR[idx]
            }
        }
    }
}

fn z_normalize(v: &[f32; 12]) -> [f32; 12] {
    let mean = v.iter().copied().sum::<f32>() / 12.0;
    let var = v.iter().map(|&x| (x - mean) * (x - mean)).sum::<f32>();
    let denom = var.sqrt().max(1e-9);
    let mut out = [0.0_f32; 12];
    for i in 0..12 {
        out[i] = (v[i] - mean) / denom;
    }
    out
}

fn build_profile(kind: KeyProfileKind) -> ([f32; 12], [f32; 12]) {
    match kind {
        KeyProfileKind::AlbrechtShanahan => (z_normalize(&AS_MAJOR), z_normalize(&AS_MINOR)),
        KeyProfileKind::Shaath => (z_normalize(&SHAATH_MAJOR), z_normalize(&SHAATH_MINOR)),
        KeyProfileKind::KrumhanslKessler => (z_normalize(&KK_MAJOR), z_normalize(&KK_MINOR)),
        KeyProfileKind::Blended => {
            let a_maj = z_normalize(&AS_MAJOR);
            let s_maj = z_normalize(&SHAATH_MAJOR);
            let a_min = z_normalize(&AS_MINOR);
            let s_min = z_normalize(&SHAATH_MINOR);
            let mut maj = [0.0_f32; 12];
            let mut min = [0.0_f32; 12];
            for i in 0..12 {
                maj[i] = 0.55 * a_maj[i] + 0.45 * s_maj[i];
                min[i] = 0.55 * a_min[i] + 0.45 * s_min[i];
            }
            (z_normalize(&maj), z_normalize(&min))
        }
    }
}

/// Real-time streaming key detector with long-window EMA and hysteresis.
pub struct KeyDetector {
    major_profile: [f32; 12],
    minor_profile: [f32; 12],
    ema_chroma: [f32; 12],
    ema_alpha: f32,
    active_frames: u32,
    current: KeyCandidate,
    pending: KeyCandidate,
    pending_frames: u32,
    hysteresis_frames: u32,
    hysteresis_margin: f32,
    alternates: [KeyCandidate; 2],
    detected: bool,
}

impl KeyDetector {
    pub fn new(frame_period_ms: f32, profile: KeyProfileKind) -> Self {
        let (major_profile, minor_profile) = build_profile(profile);
        let tau_ms = 3200.0_f32;
        let ema_alpha = (1.0 - (-frame_period_ms / tau_ms).exp()).clamp(0.005, 0.25);
        let hysteresis_frames = ((1200.0 / frame_period_ms).round() as u32).max(6);

        Self {
            major_profile,
            minor_profile,
            ema_chroma: [0.0; 12],
            ema_alpha,
            active_frames: 0,
            current: KeyCandidate::default(),
            pending: KeyCandidate::default(),
            pending_frames: 0,
            hysteresis_frames,
            hysteresis_margin: 0.04,
            alternates: [KeyCandidate::default(); 2],
            detected: false,
        }
    }

    pub fn reset(&mut self) {
        self.ema_chroma = [0.0; 12];
        self.active_frames = 0;
        self.current = KeyCandidate::default();
        self.pending = KeyCandidate::default();
        self.pending_frames = 0;
        self.alternates = [KeyCandidate::default(); 2];
        self.detected = false;
    }

    /// Update key estimate with a new normalized 12-bin chroma frame (zero allocations).
    pub fn update(&mut self, chroma: &[f32; 12], active: bool) -> KeyEstimate {
        if !active {
            return self.snapshot();
        }
        self.active_frames = self.active_frames.saturating_add(1);
        let alpha = if self.active_frames < 12 {
            (1.0 / (self.active_frames as f32)).max(self.ema_alpha)
        } else {
            self.ema_alpha
        };
        for i in 0..12 {
            self.ema_chroma[i] += alpha * (chroma[i] - self.ema_chroma[i]);
        }

        let norm_chroma = z_normalize(&self.ema_chroma);
        let mut top = [KeyCandidate {
            tonic: 0,
            is_minor: false,
            score: -2.0,
        }; 3];

        for tonic in 0..12u8 {
            for is_minor in [false, true] {
                let profile = if is_minor {
                    &self.minor_profile
                } else {
                    &self.major_profile
                };
                let mut corr = 0.0_f32;
                for i in 0..12 {
                    corr += norm_chroma[((tonic as usize) + i) % 12] * profile[i];
                }
                let cand = KeyCandidate {
                    tonic,
                    is_minor,
                    score: corr,
                };
                if cand.score > top[0].score {
                    top[2] = top[1];
                    top[1] = top[0];
                    top[0] = cand;
                } else if cand.score > top[1].score {
                    top[2] = top[1];
                    top[1] = cand;
                } else if cand.score > top[2].score {
                    top[2] = cand;
                }
            }
        }

        self.alternates = [top[1], top[2]];

        if self.active_frames < 4 || top[0].score < 0.25 {
            return self.snapshot();
        }

        // Convert correlation [-1, 1] + margin over runner-up into a [0, 1] confidence.
        let conf = (top[0].score * 0.7 + (top[0].score - top[1].score).max(0.0) * 1.5).clamp(0.0, 1.0);

        if !self.detected {
            self.current = KeyCandidate {
                score: conf,
                ..top[0]
            };
            self.detected = true;
            self.pending_frames = 0;
        } else if top[0].tonic == self.current.tonic && top[0].is_minor == self.current.is_minor {
            self.current.score = conf;
            self.pending_frames = 0;
        } else {
            // Find current key's correlation to enforce hysteresis margin.
            let cur_profile = if self.current.is_minor {
                &self.minor_profile
            } else {
                &self.major_profile
            };
            let mut cur_corr = 0.0_f32;
            for i in 0..12 {
                cur_corr += norm_chroma[((self.current.tonic as usize) + i) % 12] * cur_profile[i];
            }

            if top[0].score > cur_corr + self.hysteresis_margin {
                if top[0].tonic == self.pending.tonic && top[0].is_minor == self.pending.is_minor {
                    self.pending_frames += 1;
                } else {
                    self.pending = top[0];
                    self.pending_frames = 1;
                }
                if self.pending_frames >= self.hysteresis_frames {
                    self.current = KeyCandidate {
                        score: conf,
                        ..top[0]
                    };
                    self.pending_frames = 0;
                }
            } else {
                self.pending_frames = 0;
            }
        }

        self.snapshot()
    }

    pub fn snapshot(&self) -> KeyEstimate {
        KeyEstimate {
            detected: self.detected,
            tonic: self.current.tonic,
            is_minor: self.current.is_minor,
            confidence: self.current.score,
            alternates: self.alternates,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_a_minor_from_progression() {
        let mut kd = KeyDetector::new(42.0, KeyProfileKind::Blended);
        // Am -> Dm -> E7 -> Am progression chroma frames
        let chords: [[f32; 12]; 4] = [
            // Am: A(9), C(0), E(4)
            [0.8, 0.0, 0.0, 0.0, 0.9, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            // Dm: D(2), F(5), A(9)
            [0.0, 0.0, 1.0, 0.0, 0.0, 0.85, 0.0, 0.0, 0.0, 0.9, 0.0, 0.0],
            // E7: E(4), G#(8), B(11), D(2)
            [0.0, 0.0, 0.7, 0.0, 1.0, 0.0, 0.0, 0.0, 0.85, 0.0, 0.0, 0.8],
            // Am: A(9), C(0), E(4)
            [0.8, 0.0, 0.0, 0.0, 0.9, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        ];
        let mut est = KeyEstimate::default();
        for _ in 0..4 {
            for c in &chords {
                for _ in 0..6 {
                    est = kd.update(c, true);
                }
            }
        }
        assert!(est.detected);
        assert_eq!(est.label(), "A minor");
        assert_eq!(est.camelot(), "8A");
    }
}
