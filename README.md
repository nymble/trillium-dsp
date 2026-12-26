# trillium-dsp

Portable, real-time-centric signal processing libraries for audio, music analysis, pitch shifting, and software-defined radio (SDR).

Licensed under the **MIT License** — compatible with open-source (GPL-3.0-or-later, Apache-2.0, MIT) and commercial applications across Apple platforms (iOS, iPadOS, macOS), Linux (including Raspberry Pi / Trillium Base), and embedded targets.

## Crates

| Crate | Status | Purpose |
| --- | --- | --- |
| `trillium-dsp` | Implemented | Real-time core: windows, radix-2 FFT, biquad & TPT-SVF filters, level metering, resampling |
| `trillium-music-analysis` | Implemented | Real-time YIN pitch tracking, HPCP chroma extraction, chord template matching, dual-profile key detection |
| `trillium-dsp-ffi` | Implemented | C ABI (`trillium_dsp.h`) and Apple XCFramework build (`iOS`, `iOS Simulator`, `macOS`) |
| `trillium-pitch-shift` | Planned (API stub) | Real-time phase-vocoder / PSOLA pitch shifting and scale-targeted pitch correction |
| `trillium-sdr` | Planned (API stub) | Complex I/Q front end, DDC/decimation, AM/FM/SSB/CW demodulation, spectrum waterfall |

## Design Principles

- **Zero heap allocation in the audio path**: buffers and twiddle tables are allocated once at initialization; per-block `push_samples` / `process` calls perform no dynamic allocation.
- **Zero external runtime dependencies**: pure Rust core using only `core`/`std` math, keeping binary size small and cross-compilation trivial.
- **C ABI + XCFramework**: `trillium-dsp-ffi` exposes a plain C99 header (`trillium_dsp.h`) so Swift, C, C++, and Python callers can link the same tested DSP core.

## Quick Start

```bash
cargo test --workspace
```

Build the Apple XCFramework (on macOS with Xcode and iOS/macOS Rust targets):

```bash
./scripts/build-xcframework.sh
```

## Documentation

The full static documentation site lives in [`docs/`](docs/index.html) (and is published to GitHub Pages when enabled), covering:

- Overview, current and planned features
- Library structure and ecosystem migration guide
- Algorithm designs, tradeoffs, and signal-processing block diagrams
- Research and product bibliography
- Technical evaluation reports and engineering build notes

## License

MIT License. Copyright (c) 2026 Paul Lambert. See [LICENSE](LICENSE).
