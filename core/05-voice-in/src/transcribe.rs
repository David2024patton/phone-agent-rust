//! The transcription door client: talks to a whisper.cpp
//! server (David's own door) over HTTP with ureq.
//!
//! The door's shape: `GET {base}/health` answers 200 when it
//! is up, and `POST {base}/inference` takes a
//! multipart/form-data body with the WAV in a field named
//! `file` and a `response_format` field of `verbose_json`,
//! and answers with the transcript JSON. The multipart body
//! is built by hand here; no multipart dependency is pulled
//! in for one fixed shape.
//!
//! Every failure is a [`DoorError`] whose Display speaks in
//! plain words, so a refusal on screen says what happened.

use std::fmt;
use std::time::Duration;

use crate::base64::encode_base64;

/// The multipart boundary. Fixed on purpose: the body shape
/// is fixed too, and a fixed boundary keeps the body testable
/// byte for byte. It never appears in WAV audio in practice;
/// the door parses on it the same either way.
const BOUNDARY: &str = "----pa-voice-in-boundary-7d1a9c";

/// One transcript back from the door.
#[derive(Debug, Clone, PartialEq)]
pub struct Transcript {
    /// The transcribed text, trimmed of the padding the
    /// door puts around it.
    pub text: String,
    /// How many entries the reply's `segments` array
    /// carried; 0 when the reply had no segments array
    /// (a plain reply is still a good transcript).
    pub door_segments: u32,
}

/// A door failure, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub enum DoorError {
    /// The door could not be reached at all (no answer,
    /// a refused connection, a timeout). The string is
    /// the transport's own words for what went wrong.
    Unreachable(String),
    /// The door answered with a refusal status.
    Refused(u16),
    /// The door answered, but its reply could not be
    /// read as a transcript.
    BadReply(String),
}

impl fmt::Display for DoorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DoorError::Unreachable(why) => {
                write!(f, "the transcription door could not be reached: {why}")
            }
            DoorError::Refused(status) => {
                write!(f, "the transcription door refused with status {status}")
            }
            DoorError::BadReply(why) => {
                write!(f, "the transcription door's reply could not be read: {why}")
            }
        }
    }
}

impl std::error::Error for DoorError {}

/// Client for one whisper.cpp door, at one base URL.
pub struct Transcriber {
    base_url: String,
    agent: ureq::Agent,
}

impl Transcriber {
    /// A client for the door at `base_url` (a trailing
    /// slash is dropped, so settings values read the same
    /// either way). The two bounds come from the named
    /// settings `transcription_connect_timeout_ms` and
    /// `transcription_read_timeout_ms` in 01-config,
    /// handed in by the shell. They bound connecting to
    /// the door and one stalled read. There is no global
    /// timeout: a transcription that keeps making
    /// progress is never killed by a clock (David's
    /// ruling, 2026-12-22). A zero value leaves that
    /// bound unset, matching ureq's own default.
    pub fn new(base_url: &str, connect_timeout_ms: u64, read_timeout_ms: u64) -> Self {
        let mut builder = ureq::AgentBuilder::new();
        if connect_timeout_ms > 0 {
            builder = builder.timeout_connect(Duration::from_millis(connect_timeout_ms));
        }
        if read_timeout_ms > 0 {
            builder = builder.timeout_read(Duration::from_millis(read_timeout_ms));
        }
        Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            agent: builder.build(),
        }
    }

    /// Ask the door whether it is up: `GET {base}/health`,
    /// ok when it answers 200. The Ok string is the door's
    /// own health reply body.
    ///
    /// # Errors
    ///
    /// [`DoorError::Unreachable`] when no answer arrives,
    /// [`DoorError::Refused`] when the door answers with a
    /// status other than 200.
    pub fn health(&self) -> Result<String, DoorError> {
        let url = format!("{}/health", self.base_url);
        match self.agent.get(&url).call() {
            Ok(resp) => {
                let status = resp.status();
                if status != 200 {
                    return Err(DoorError::Refused(status));
                }
                resp.into_string()
                    .map_err(|e| DoorError::BadReply(e.to_string()))
            }
            Err(ureq::Error::Status(status, _)) => Err(DoorError::Refused(status)),
            Err(ureq::Error::Transport(e)) => Err(DoorError::Unreachable(e.to_string())),
        }
    }

    /// Send one WAV file to `POST {base}/inference` and
    /// read the transcript back. When `basic_auth` is
    /// `Some("user:pass")`, an `Authorization: Basic`
    /// header rides along (the public twin of the door
    /// sits behind basic auth; the tailnet door takes
    /// none).
    ///
    /// # Errors
    ///
    /// [`DoorError::Unreachable`] when no answer arrives,
    /// [`DoorError::Refused`] when the door answers with
    /// an error status, [`DoorError::BadReply`] when the
    /// answer is not a transcript.
    pub fn transcribe_wav(
        &self,
        wav: &[u8],
        file_name: &str,
        basic_auth: Option<&str>,
    ) -> Result<Transcript, DoorError> {
        let url = format!("{}/inference", self.base_url);
        let body = build_multipart_body(BOUNDARY, file_name, wav);
        let mut request = self.agent.post(&url).set(
            "Content-Type",
            &format!("multipart/form-data; boundary={BOUNDARY}"),
        );
        if let Some(credentials) = basic_auth {
            request = request.set(
                "Authorization",
                &format!("Basic {}", encode_base64(credentials.as_bytes())),
            );
        }
        match request.send_bytes(&body) {
            Ok(resp) => {
                let status = resp.status();
                if status != 200 {
                    return Err(DoorError::Refused(status));
                }
                let text = resp
                    .into_string()
                    .map_err(|e| DoorError::BadReply(e.to_string()))?;
                parse_transcript(&text)
            }
            Err(ureq::Error::Status(status, _)) => Err(DoorError::Refused(status)),
            Err(ureq::Error::Transport(e)) => Err(DoorError::Unreachable(e.to_string())),
        }
    }
}

/// Build the fixed multipart body: the WAV in a `file`
/// field, then `response_format` as `verbose_json`.
fn build_multipart_body(boundary: &str, file_name: &str, wav: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(b"Content-Type: audio/wav\r\n\r\n");
    body.extend_from_slice(wav);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"response_format\"\r\n\r\n");
    body.extend_from_slice(b"verbose_json\r\n");
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

/// Read a transcript out of the door's JSON reply. The
/// verbose shape carries a `segments` array; a plain
/// `{"text": ...}` reply is accepted too, with a segment
/// count of 0.
fn parse_transcript(body: &str) -> Result<Transcript, DoorError> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| DoorError::BadReply(e.to_string()))?;
    let text = value
        .get("text")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| DoorError::BadReply("the reply has no text field".to_owned()))?;
    let door_segments = value
        .get("segments")
        .and_then(serde_json::Value::as_array)
        .map_or(0, |segments| segments.len() as u32);
    Ok(Transcript {
        text: text.trim().to_owned(),
        door_segments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbose_json_fixture_parses_with_segment_count() {
        let body = r#"{
            "task": "transcribe",
            "language": "english",
            "duration": 1.92,
            "text": " Hello there, this is a test.",
            "segments": [
                {"id": 0, "start": 0.0, "end": 1.0, "text": " Hello there,"},
                {"id": 1, "start": 1.0, "end": 1.92, "text": " this is a test."}
            ]
        }"#;
        let t = parse_transcript(body).expect("fixture parses");
        assert_eq!(t.text, "Hello there, this is a test.");
        assert_eq!(t.door_segments, 2);
    }

    #[test]
    fn plain_text_only_fixture_parses_with_zero_segments() {
        let t = parse_transcript(r#"{"text": "just the words"}"#).expect("fixture parses");
        assert_eq!(t.text, "just the words");
        assert_eq!(t.door_segments, 0);
    }

    #[test]
    fn reply_without_text_is_a_bad_reply() {
        let err = parse_transcript(r#"{"segments": []}"#).expect_err("no text field");
        assert!(matches!(err, DoorError::BadReply(_)));
        assert!(err.to_string().contains("could not be read"));
    }

    #[test]
    fn reply_that_is_not_json_is_a_bad_reply() {
        let err = parse_transcript("not json at all").expect_err("not json");
        assert!(matches!(err, DoorError::BadReply(_)));
    }

    #[test]
    fn multipart_body_has_the_fixed_shape() {
        let wav = crate::wav::encode_wav(&[7, -7, 42], 16_000);
        let body = build_multipart_body(BOUNDARY, "clip.wav", &wav);
        let text = String::from_utf8_lossy(&body);
        // Boundary opens, closes, and terminates the body.
        assert!(text.starts_with(&format!("--{BOUNDARY}\r\n")));
        assert!(text.ends_with(&format!("--{BOUNDARY}--\r\n")));
        // The file field is present with its filename.
        assert!(text.contains("name=\"file\"; filename=\"clip.wav\""));
        // The response format field asks for verbose JSON.
        assert!(text.contains("name=\"response_format\"\r\n\r\nverbose_json"));
        // The WAV bytes ride in the body verbatim.
        let at = body
            .windows(wav.len())
            .position(|window| window == wav.as_slice())
            .expect("wav bytes present verbatim");
        assert!(at > 0);
    }

    #[test]
    fn door_error_words_are_plain() {
        assert!(DoorError::Unreachable("timed out".to_owned())
            .to_string()
            .contains("could not be reached"));
        assert!(DoorError::Refused(503)
            .to_string()
            .contains("refused with status 503"));
        assert!(DoorError::BadReply("no text".to_owned())
            .to_string()
            .contains("could not be read"));
    }

    #[test]
    fn base_url_trailing_slash_is_dropped() {
        let t = Transcriber::new("http://100.69.46.95:19417/", 30_000, 30_000);
        assert_eq!(t.base_url, "http://100.69.46.95:19417");
    }
}
