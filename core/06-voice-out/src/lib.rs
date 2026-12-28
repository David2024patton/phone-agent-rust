//! Module 06-voice-out: voice out. Prepares reply text
//! for the speech engine: think content stripped through
//! the inference crate's think filter, whitespace
//! normalized, and the clean text cut into speech chunks
//! (small first chunk, sentence-packed rest).
//!
//! The split: this crate owns the text side only. The
//! speech engine itself (Android text to speech in the
//! shell) speaks the chunks this crate hands it, at the
//! rate and voice named by the `voice_tts_rate` and
//! `voice_tts_voice` settings in 01-config, and only when
//! the `speech_out_enabled` switch is on.

pub mod chunk;
pub mod speech_text;

pub use chunk::chunk_for_speech;
pub use speech_text::{prepare_speech, SpeechText};
