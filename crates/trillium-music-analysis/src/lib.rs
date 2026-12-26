// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Real-time musical audio analysis: pitch tracking (YIN), HPCP chroma,
//! chord template matching with hysteresis, and dual-profile key detection.

pub mod analyzer;
pub mod chroma;
pub mod chord;
pub mod key;
pub mod pitch;

/// Standard pitch class names (C = 0 .. B = 11).
pub const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// Return the pitch class name for index `pc % 12`.
#[inline]
pub fn pitch_class_name(pc: u8) -> &'static str {
    PITCH_CLASS_NAMES[(pc % 12) as usize]
}
