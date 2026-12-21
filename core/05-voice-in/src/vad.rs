//! Frame energy voice activity detection: the one job of
//! deciding, for one fixed-size frame of samples, whether the
//! frame sounds like speech.
//!
//! The frame is fixed at 20 ms inside this module. A frame is
//! speech when the RMS (root mean square) of its i16 samples is
//! at or above the caller's energy threshold. The segmenter in
//! `segmenter` builds open and close decisions on top of these
//! per-frame verdicts; nothing else in the crate re-derives them.

/// The fixed frame length every voice decision is made on,
/// in milliseconds.
pub const FRAME_MS: u32 = 20;

/// How many samples make one frame at `sample_rate_hz`.
/// A rate too small to hold a frame still yields one sample,
/// so callers never divide by or slice on zero.
pub fn frame_len_samples(sample_rate_hz: u32) -> usize {
    ((u64::from(sample_rate_hz) * u64::from(FRAME_MS)) / 1000).max(1) as usize
}

/// RMS (root mean square) of one frame of i16 samples.
/// An empty frame has RMS 0.
pub fn frame_rms(samples: &[i16]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_squares: f64 = samples
        .iter()
        .map(|s| {
            let v = f64::from(*s);
            v * v
        })
        .sum();
    (sum_squares / samples.len() as f64).sqrt()
}

/// True when a frame with this RMS counts as speech under
/// `energy_threshold` (an RMS at or above the threshold is
/// speech).
pub fn is_speech(rms: f64, energy_threshold: u32) -> bool {
    rms >= f64::from(energy_threshold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_len_at_the_default_rate() {
        assert_eq!(frame_len_samples(16_000), 320);
        assert_eq!(frame_len_samples(8_000), 160);
        assert_eq!(frame_len_samples(0), 1);
    }

    #[test]
    fn silence_has_zero_rms_and_is_not_speech() {
        let frame = vec![0i16; 320];
        assert_eq!(frame_rms(&frame), 0.0);
        assert!(!is_speech(frame_rms(&frame), 350));
    }

    #[test]
    fn constant_loud_frame_rms_is_its_amplitude() {
        let frame = vec![5_000i16; 320];
        assert!((frame_rms(&frame) - 5_000.0).abs() < 0.001);
        assert!(is_speech(frame_rms(&frame), 350));
    }

    #[test]
    fn threshold_boundary_is_speech() {
        assert!(is_speech(350.0, 350));
        assert!(!is_speech(349.9, 350));
    }

    #[test]
    fn empty_frame_is_silence() {
        assert_eq!(frame_rms(&[]), 0.0);
    }
}
