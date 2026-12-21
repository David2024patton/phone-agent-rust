//! Module 05-voice-in: voice in. Frame energy voice
//! activity detection and segmentation of pushed PCM, WAV
//! encoding, and transcription through David's own
//! whisper.cpp server door.
//!
//! The split: the server road is built in Phase 13 part
//! one (this crate: `segmenter` cuts the speech, `wav`
//! wraps it, `transcribe` sends it to the door named by
//! `road`). The on-device Whisper road is Phase 13 part
//! two and is not built in this release; the `gate` refuses
//! it in plain words until it lands. Every value the
//! module runs on is a named setting in 01-config, read
//! through [`VadConfig::from_settings`] and the settings
//! fields themselves.

mod base64;
pub mod gate;
pub mod road;
pub mod segmenter;
pub mod transcribe;
pub mod vad;
pub mod wav;

pub use gate::{device_gate, GateVerdict};
pub use road::{active_url, road_from_setting, Road};
pub use segmenter::{PushOutcome, Segment, Segmenter, VadConfig};
pub use transcribe::{DoorError, Transcriber, Transcript};
pub use wav::encode_wav;
