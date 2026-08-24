//! AD8232 signal chain: low-pass -> baseline wander removal -> R-wave
//! detection -> BPM. All in f32, no_std friendly.

/// Minimum ms between two accepted beats (caps detection at ~240 BPM).
pub const REFRACTORY_MS: u32 = 250;
/// |ECG| above this (in mV) counts as an R-wave candidate.
/// AD8232 output is ~2.4 Vpp with a gain of ~100, so real signals are
/// well above this; raise it if you see false triggers.
pub const R_THRESHOLD_MV: f32 = 60.0;
/// 1st-order low-pass: v = a*x + (1-a)*v_prev  (smaller = smoother)
const LPF_ALPHA: f32 = 0.30;
/// Slow baseline (DC) follower that we subtract, so the trace looks
/// like a classic ECG instead of a wandering blob.
const BASELINE_FOLLOW: f32 = 0.02;

#[derive(Copy, Clone, Debug)]
pub struct Beat {
    pub bpm: u16,
    pub interval_ms: u32,
}

pub struct Pipeline {
    lpf: f32,
    baseline: f32,
    last_beat_ms: u32,
    has_beat: bool,
    last_beat: Option<Beat>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self {
            lpf: f32::NAN,
            baseline: 0.0,
            last_beat_ms: 0,
            has_beat: false,
            last_beat: None,
        }
    }

    fn mark_beat(&mut self, now_ms: u32) -> Option<Beat> {
        let iv = if self.has_beat { now_ms.saturating_sub(self.last_beat_ms) } else { 0 };
        self.last_beat_ms = now_ms;
        self.has_beat = true;
        if iv > 0 {
            let bpm = ((60_000u32 + iv / 2) / iv).min(300) as u16;
            let beat = Beat { bpm, interval_ms: iv };
            self.last_beat = Some(beat);
            Some(beat)
        } else {
            // first beat: no interval yet, nothing to report
            None
        }
    }

    /// Register an externally detected beat (AD8232 HLIP pin pulse).
    pub fn external_beat(&mut self, now_ms: u32) -> Option<Beat> {
        self.mark_beat(now_ms)
    }

    /// Feed one raw ADC sample (mV). Returns (filtered_ecg_mV, beat_or_none).
    pub fn process(&mut self, raw_mv: f32, now_ms: u32) -> (f32, Option<Beat>) {
        let v = if self.lpf.is_nan() {
            raw_mv
        } else {
            LPF_ALPHA * raw_mv + (1.0 - LPF_ALPHA) * self.lpf
        };
        self.lpf = v;

        self.baseline += BASELINE_FOLLOW * (v - self.baseline);
        let ecg = v - self.baseline;

        let mut beat = None;
        // refectory also covers HLIP beats (they set last_beat_ms too)
        if now_ms.saturating_sub(self.last_beat_ms) >= REFRACTORY_MS
            && ecg.abs() >= R_THRESHOLD_MV
        {
            beat = self.mark_beat(now_ms);
        }
        (ecg, beat)
    }

    pub fn last_beat(&self) -> Option<Beat> {
        self.last_beat
    }
}
