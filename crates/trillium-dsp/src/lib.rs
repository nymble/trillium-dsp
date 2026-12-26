// Copyright (c) 2026 Paul Lambert
// SPDX-License-Identifier: MIT

//! Core real-time DSP primitives for the Trillium signal processing suite.
//!
//! All processing structs allocate any required scratch buffers or lookup tables
//! once during construction. Per-sample and per-frame processing methods do not
//! allocate on the heap.

pub mod fft;
pub mod filter;
pub mod meter;
pub mod resample;
pub mod window;
