/* Copyright (c) 2026 Paul Lambert
 * SPDX-License-Identifier: MIT
 */

#ifndef TRILLIUM_DSP_H
#define TRILLIUM_DSP_H

#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct TrilliumAnalyzer TrilliumAnalyzer;

typedef struct TrilliumChordCandidateC {
    uint8_t root;     /* 0 = C .. 11 = B */
    uint8_t quality;  /* 0=None, 1=Maj, 2=Min, 3=7, 4=Maj7, 5=Min7, 6=Dim, 7=Aug, 8=Sus4 */
    float score;
} TrilliumChordCandidateC;

typedef struct TrilliumKeyCandidateC {
    uint8_t tonic;    /* 0 = C .. 11 = B */
    uint8_t is_minor; /* 0 = major, 1 = minor */
    float score;
} TrilliumKeyCandidateC;

typedef struct TrilliumAnalysisSnapshotC {
    /* Pitch */
    uint8_t pitch_detected;
    uint8_t midi_note;
    uint8_t pitch_class;
    int8_t octave;
    float frequency_hz;
    float cents;
    float pitch_confidence;

    /* Chord */
    uint8_t chord_detected;
    uint8_t chord_root;
    uint8_t chord_quality;
    uint16_t chord_tone_mask;
    float chord_confidence;
    uint32_t chord_hold_ms;
    TrilliumChordCandidateC chord_alt[2];

    /* Key */
    uint8_t key_detected;
    uint8_t key_tonic;
    uint8_t key_is_minor;
    float key_confidence;
    TrilliumKeyCandidateC key_alt[2];

    /* Chroma & Level */
    uint8_t chroma_active;
    float chroma[12];
    float rms_dbfs;
    float peak_dbfs;
    float a4_hz;
} TrilliumAnalysisSnapshotC;

/* Create a new real-time music analyzer for mono float32 PCM at sample_rate Hz. */
TrilliumAnalyzer *trillium_analyzer_new(float sample_rate);

/* Destroy an analyzer previously returned by trillium_analyzer_new. */
void trillium_analyzer_free(TrilliumAnalyzer *analyzer);

/* Reset all internal buffers, smoothers, and hysteresis state. */
void trillium_analyzer_reset(TrilliumAnalyzer *analyzer);

/* Set A4 tuning reference in Hz (clamped to 410..480 Hz; default 440 Hz). */
void trillium_analyzer_set_a4(TrilliumAnalyzer *analyzer, float a4_hz);

/* Push mono float32 samples into the analyzer (zero heap allocation).
 * Returns true if at least one analysis hop completed.
 */
bool trillium_analyzer_push_samples(
    TrilliumAnalyzer *analyzer,
    const float *samples,
    size_t count
);

/* Copy the latest analysis snapshot into out_snapshot. */
void trillium_analyzer_snapshot(
    const TrilliumAnalyzer *analyzer,
    TrilliumAnalysisSnapshotC *out_snapshot
);

#ifdef __cplusplus
}
#endif

#endif /* TRILLIUM_DSP_H */
