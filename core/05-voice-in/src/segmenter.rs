//! The segmenter: turns a pushed stream of PCM samples into
//! speech segments, using the frame verdicts from `vad`.
//!
//! A segment opens after `min_speech_ms` of speech, and its
//! audio includes a fixed 200 ms pre-roll from just before the
//! trigger, so the first syllable is not clipped. A segment
//! closes after `silence_ms` with no speech (the closing
//! silence itself is trimmed off the segment), or at
//! `max_segment_ms` as a forced cut; after a forced cut a new
//! segment may open on the very next speech frame, because the
//! speaker is plainly mid-sentence. A segment still open when
//! the stream ends comes out of [`Segmenter::finish`].
//!
//! Time is counted in whole 20 ms frames: a trailing partial
//! frame at `finish` is dropped, never padded.

use std::collections::VecDeque;

use pa_config::Settings;

use crate::vad::{frame_len_samples, frame_rms, is_speech, FRAME_MS};

/// Pre-roll kept before a segment trigger, in milliseconds.
const PRE_ROLL_MS: u32 = 200;
/// Level smoothing: how fast the level rises toward a louder
/// instant value (fast attack).
const LEVEL_ATTACK: f32 = 0.5;
/// Level smoothing: how fast the level falls toward a quieter
/// instant value (slow release).
const LEVEL_RELEASE: f32 = 0.1;

/// Every knob the segmenter runs on, copied out of
/// [`Settings`] by [`VadConfig::from_settings`] so the
/// segmenter itself never reaches into the settings struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VadConfig {
    /// RMS at or above which a frame counts as speech.
    pub energy_threshold: u32,
    /// Silence that closes a segment, in milliseconds.
    pub silence_ms: u32,
    /// Speech that must be heard before a segment opens,
    /// in milliseconds.
    pub min_speech_ms: u32,
    /// Longest single segment, in milliseconds.
    pub max_segment_ms: u32,
    /// Sample rate of the pushed audio, in hertz.
    pub sample_rate_hz: u32,
    /// RMS that maps to level 1.0 on the level meter.
    pub full_scale_rms: u32,
}

impl VadConfig {
    /// Copy the voice VAD values out of the app settings.
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            energy_threshold: s.voice_vad_energy_threshold,
            silence_ms: s.voice_vad_silence_ms,
            min_speech_ms: s.voice_vad_min_speech_ms,
            max_segment_ms: s.voice_vad_max_segment_ms,
            sample_rate_hz: s.voice_sample_rate_hz,
            full_scale_rms: s.voice_vad_full_scale_rms,
        }
    }
}

/// One finished run of speech, with its place in the stream.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// Zero-based order of this segment in the stream.
    pub index: u32,
    /// Stream position where the segment audio starts
    /// (including its pre-roll), in milliseconds.
    pub start_ms: u64,
    /// Stream position where the segment audio ends,
    /// in milliseconds.
    pub end_ms: u64,
    /// The segment audio: mono i16 samples at the
    /// configured sample rate.
    pub pcm: Vec<i16>,
}

/// What one [`Segmenter::push`] did, reported every push so a
/// recording surface can draw a level meter and a speech
/// indicator without reaching into the segmenter.
#[derive(Debug, Clone, PartialEq)]
pub struct PushOutcome {
    /// Smoothed level, 0.0 to 1.0: fast attack, slow
    /// release, instant value is frame RMS over the
    /// configured full-scale RMS.
    pub level: f32,
    /// True while a segment is open after this push.
    pub speech_active: bool,
    /// Segments this push completed (usually none).
    pub completed: Vec<Segment>,
    /// Total milliseconds of speech heard since the
    /// segmenter was built.
    pub speech_ms: u64,
    /// Total milliseconds of audio processed since the
    /// segmenter was built.
    pub total_ms: u64,
}

/// The segmenter state machine. Push samples in any chunk
/// sizes; whole frames are processed as they fill.
#[derive(Debug)]
pub struct Segmenter {
    cfg: VadConfig,
    frame_len: usize,
    /// Samples not yet filling a whole frame.
    pending: Vec<i16>,
    /// Whole frames processed so far; the stream clock.
    frames_seen: u64,
    /// Recent non-speech frames, kept as pre-roll.
    pre_roll: VecDeque<Vec<i16>>,
    /// Speech frames heard toward opening a segment, with
    /// the pre-roll already in front of them.
    candidate_pcm: Vec<i16>,
    /// Stream frame where `candidate_pcm` starts.
    candidate_start_frame: u64,
    /// Speech frames in the current candidate.
    candidate_speech_frames: u32,
    /// True when the current candidate is a forced-cut
    /// resume, which opens on its first speech frame.
    candidate_resumed: bool,
    /// True right after a forced cut: the next speech
    /// frame opens a segment at once.
    resume_open: bool,
    /// True while a segment is open.
    in_segment: bool,
    /// Stream frame where the open segment started.
    segment_start_frame: u64,
    /// Audio of the open segment.
    segment_pcm: Vec<i16>,
    /// Consecutive non-speech frames inside the open
    /// segment.
    silence_run_frames: u32,
    /// Index the next finished segment will carry.
    next_index: u32,
    /// Smoothed level meter value.
    level: f32,
    /// Cumulative speech milliseconds.
    speech_ms: u64,
}

impl Segmenter {
    /// A fresh segmenter running on `cfg`.
    pub fn new(cfg: VadConfig) -> Self {
        Self {
            frame_len: frame_len_samples(cfg.sample_rate_hz),
            cfg,
            pending: Vec::new(),
            frames_seen: 0,
            pre_roll: VecDeque::new(),
            candidate_pcm: Vec::new(),
            candidate_start_frame: 0,
            candidate_speech_frames: 0,
            candidate_resumed: false,
            resume_open: false,
            in_segment: false,
            segment_start_frame: 0,
            segment_pcm: Vec::new(),
            silence_run_frames: 0,
            next_index: 0,
            level: 0.0,
            speech_ms: 0,
        }
    }

    /// Push more samples. Completed segments ride out on
    /// the returned outcome.
    pub fn push(&mut self, pcm: &[i16]) -> PushOutcome {
        self.pending.extend_from_slice(pcm);
        let mut completed = Vec::new();
        while self.pending.len() >= self.frame_len {
            let frame: Vec<i16> = self.pending.drain(..self.frame_len).collect();
            self.process_frame(&frame, &mut completed);
        }
        PushOutcome {
            level: self.level,
            speech_active: self.in_segment,
            completed,
            speech_ms: self.speech_ms,
            total_ms: self.frames_seen * u64::from(FRAME_MS),
        }
    }

    /// End of stream: the trailing open segment, if any,
    /// with its trailing silence trimmed. An unconfirmed
    /// candidate (speech shorter than `min_speech_ms`)
    /// never became a segment and is dropped.
    pub fn finish(&mut self) -> Option<Segment> {
        self.pending.clear();
        self.candidate_pcm.clear();
        self.candidate_speech_frames = 0;
        if !self.in_segment {
            return None;
        }
        Some(self.close_segment())
    }

    fn min_speech_frames(&self) -> u32 {
        (self.cfg.min_speech_ms.div_ceil(FRAME_MS)).max(1)
    }

    fn silence_close_frames(&self) -> u32 {
        (self.cfg.silence_ms.div_ceil(FRAME_MS)).max(1)
    }

    fn max_segment_frames(&self) -> u64 {
        (u64::from(self.cfg.max_segment_ms) / u64::from(FRAME_MS)).max(1)
    }

    fn pre_roll_frames(&self) -> usize {
        (PRE_ROLL_MS / FRAME_MS) as usize
    }

    fn process_frame(&mut self, frame: &[i16], completed: &mut Vec<Segment>) {
        let rms = frame_rms(frame);
        let speech = is_speech(rms, self.cfg.energy_threshold);
        self.update_level(rms);
        if speech {
            self.speech_ms += u64::from(FRAME_MS);
        }
        let frame_index = self.frames_seen;
        self.frames_seen += 1;

        if self.in_segment {
            self.segment_pcm.extend_from_slice(frame);
            if speech {
                self.silence_run_frames = 0;
            } else {
                self.silence_run_frames += 1;
            }
            let segment_frames = (self.segment_pcm.len() / self.frame_len) as u64;
            if self.silence_run_frames >= self.silence_close_frames() {
                completed.push(self.close_segment());
            } else if segment_frames >= self.max_segment_frames() {
                completed.push(self.close_segment());
                // The speaker is mid-sentence: the next
                // speech frame reopens a segment at once.
                self.resume_open = true;
            }
            return;
        }

        if speech {
            if self.candidate_speech_frames == 0 {
                // Start the candidate with the pre-roll in
                // front, unless this is a forced-cut resume,
                // where the audio before belongs to the cut
                // segment and there is no pre-roll.
                self.candidate_resumed = self.resume_open;
                if self.resume_open {
                    self.candidate_start_frame = frame_index;
                } else {
                    let kept = self.pre_roll.len() as u64;
                    self.candidate_start_frame = frame_index.saturating_sub(kept);
                    for old in self.pre_roll.drain(..) {
                        self.candidate_pcm.extend_from_slice(&old);
                    }
                }
                self.resume_open = false;
            }
            self.candidate_pcm.extend_from_slice(frame);
            self.candidate_speech_frames += 1;
            let needed = if self.candidate_resumed {
                1
            } else {
                self.min_speech_frames()
            };
            if self.candidate_speech_frames >= needed {
                self.in_segment = true;
                self.segment_start_frame = self.candidate_start_frame;
                self.segment_pcm = std::mem::take(&mut self.candidate_pcm);
                self.candidate_speech_frames = 0;
                self.candidate_resumed = false;
                self.silence_run_frames = 0;
            }
        } else {
            // A candidate that never reached min speech is
            // dropped; this quiet frame joins the pre-roll.
            self.candidate_pcm.clear();
            self.candidate_speech_frames = 0;
            self.candidate_resumed = false;
            self.pre_roll.push_back(frame.to_vec());
            while self.pre_roll.len() > self.pre_roll_frames() {
                self.pre_roll.pop_front();
            }
        }
    }

    /// Close the open segment: trim the closing silence off
    /// its tail, stamp it, and reset for the next one.
    fn close_segment(&mut self) -> Segment {
        let trim_samples = self.silence_run_frames as usize * self.frame_len;
        let keep = self.segment_pcm.len().saturating_sub(trim_samples);
        self.segment_pcm.truncate(keep);
        let frames = (self.segment_pcm.len() / self.frame_len) as u64;
        let start_ms = self.segment_start_frame * u64::from(FRAME_MS);
        let segment = Segment {
            index: self.next_index,
            start_ms,
            end_ms: start_ms + frames * u64::from(FRAME_MS),
            pcm: std::mem::take(&mut self.segment_pcm),
        };
        self.next_index += 1;
        self.in_segment = false;
        self.silence_run_frames = 0;
        self.pre_roll.clear();
        segment
    }

    fn update_level(&mut self, rms: f64) {
        let full = f64::from(self.cfg.full_scale_rms.max(1));
        let instant = (rms / full).clamp(0.0, 1.0) as f32;
        let coef = if instant > self.level {
            LEVEL_ATTACK
        } else {
            LEVEL_RELEASE
        };
        self.level += (instant - self.level) * coef;
        self.level = self.level.clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small, fast numbers so a test segment is a handful of
    /// frames: 20 ms frames at 16 kHz are 320 samples.
    fn test_cfg() -> VadConfig {
        VadConfig {
            energy_threshold: 350,
            silence_ms: 100,
            min_speech_ms: 40,
            max_segment_ms: 30_000,
            sample_rate_hz: 16_000,
            full_scale_rms: 4000,
        }
    }

    fn samples(ms: u64, amplitude: i16) -> Vec<i16> {
        let n = (ms as usize) * 16; // 16 samples per ms at 16 kHz
        vec![amplitude; n]
    }

    fn loud(ms: u64) -> Vec<i16> {
        samples(ms, 5_000)
    }

    fn quiet(ms: u64) -> Vec<i16> {
        samples(ms, 0)
    }

    fn join(parts: &[Vec<i16>]) -> Vec<i16> {
        parts.concat()
    }

    #[test]
    fn config_comes_from_settings() {
        let cfg = VadConfig::from_settings(&Settings::default());
        assert_eq!(cfg.energy_threshold, 350);
        assert_eq!(cfg.silence_ms, 900);
        assert_eq!(cfg.min_speech_ms, 240);
        assert_eq!(cfg.max_segment_ms, 30_000);
        assert_eq!(cfg.sample_rate_hz, 16_000);
        assert_eq!(cfg.full_scale_rms, 4000);
    }

    #[test]
    fn silence_opens_nothing() {
        let mut seg = Segmenter::new(test_cfg());
        let out = seg.push(&quiet(1000));
        assert!(out.completed.is_empty());
        assert!(!out.speech_active);
        assert_eq!(out.speech_ms, 0);
        assert_eq!(out.total_ms, 1000);
        assert!(seg.finish().is_none());
    }

    #[test]
    fn loud_burst_of_known_length_is_one_segment() {
        let mut seg = Segmenter::new(test_cfg());
        let out = seg.push(&join(&[loud(500), quiet(500)]));
        assert_eq!(out.completed.len(), 1);
        let s = &out.completed[0];
        assert_eq!(s.index, 0);
        // The burst starts the stream, so there is no
        // pre-roll to include, and the closing silence is
        // trimmed: exactly the burst length.
        assert_eq!(s.start_ms, 0);
        assert_eq!(s.end_ms, 500);
        assert_eq!(s.pcm.len(), 500 * 16);
        assert_eq!(out.speech_ms, 500);
        assert_eq!(out.total_ms, 1000);
    }

    #[test]
    fn burst_includes_pre_roll() {
        let mut seg = Segmenter::new(test_cfg());
        let out = seg.push(&join(&[quiet(300), loud(400), quiet(300)]));
        assert_eq!(out.completed.len(), 1);
        let s = &out.completed[0];
        // 200 ms of the 300 ms lead-in rides in front.
        assert_eq!(s.start_ms, 100);
        assert_eq!(s.end_ms, 700);
    }

    #[test]
    fn burst_silence_burst_gives_two_segments() {
        let mut seg = Segmenter::new(test_cfg());
        let out = seg.push(&join(&[loud(300), quiet(400), loud(300), quiet(400)]));
        assert_eq!(out.completed.len(), 2);
        assert_eq!(out.completed[0].index, 0);
        assert_eq!(out.completed[0].start_ms, 0);
        assert_eq!(out.completed[0].end_ms, 300);
        assert_eq!(out.completed[1].index, 1);
        // Second burst starts at 700 ms, minus its 200 ms
        // pre-roll (the gap was 400 ms of silence).
        assert_eq!(out.completed[1].start_ms, 500);
        assert_eq!(out.completed[1].end_ms, 1000);
    }

    #[test]
    fn forced_cut_at_max_segment_ms_and_speech_continues() {
        let mut cfg = test_cfg();
        cfg.max_segment_ms = 200;
        let mut seg = Segmenter::new(cfg);
        let out = seg.push(&join(&[loud(500), quiet(400)]));
        // Every segment obeys the cap, so 500 ms of
        // unbroken speech cuts into 200 + 200 + 100, each
        // reopening at once after the cut before it.
        assert_eq!(out.completed.len(), 3);
        assert_eq!(out.completed[0].start_ms, 0);
        assert_eq!(out.completed[0].end_ms, 200);
        assert_eq!(out.completed[1].start_ms, 200);
        assert_eq!(out.completed[1].end_ms, 400);
        assert_eq!(out.completed[2].start_ms, 400);
        assert_eq!(out.completed[2].end_ms, 500);
    }

    #[test]
    fn finish_flushes_trailing_segment() {
        let mut seg = Segmenter::new(test_cfg());
        let out = seg.push(&loud(300));
        assert!(out.completed.is_empty());
        assert!(out.speech_active);
        let s = seg.finish().expect("trailing segment");
        assert_eq!(s.start_ms, 0);
        assert_eq!(s.end_ms, 300);
        assert_eq!(s.pcm.len(), 300 * 16);
        // A second finish has nothing left.
        assert!(seg.finish().is_none());
    }

    #[test]
    fn blip_shorter_than_min_speech_opens_nothing() {
        let mut seg = Segmenter::new(test_cfg());
        // One 20 ms frame of loud against a 40 ms minimum.
        let out = seg.push(&join(&[loud(20), quiet(500)]));
        assert!(out.completed.is_empty());
        assert!(seg.finish().is_none());
    }

    #[test]
    fn level_rises_on_loud_input_and_sits_near_zero_on_silence() {
        let mut seg = Segmenter::new(test_cfg());
        let quiet_out = seg.push(&quiet(500));
        assert!(quiet_out.level < 0.01, "level {}", quiet_out.level);
        let loud_out = seg.push(&loud(1000));
        assert!(loud_out.level > 0.9, "level {}", loud_out.level);
    }

    #[test]
    fn samples_may_arrive_in_odd_chunks() {
        let mut seg = Segmenter::new(test_cfg());
        let all = join(&[loud(300), quiet(300)]);
        let mut completed = Vec::new();
        for chunk in all.chunks(100) {
            completed.extend(seg.push(chunk).completed);
        }
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].end_ms, 300);
    }
}
