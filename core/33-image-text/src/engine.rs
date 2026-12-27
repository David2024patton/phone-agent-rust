//! The recognizer seam: what a text recognizer owes
//! this crate.
//!
//! The original reads with ML Kit's bundled Latin
//! recognizer. Ours deliberately reuses the one OCR
//! engine the roster already ships, sceptre in
//! core/27-documents, wired in at the app-core seam:
//! one engine per job, no second engine, no cloud road.
//! This crate stays engine free so the substitution and
//! cache logic can be proven with a fake.

/// A text recognizer over image bytes.
///
/// `Ok` carries the recognized text, trimmed by the
/// caller; an image with no text in it is `Ok` with an
/// empty or blank string, NOT an error. `Err` carries a
/// plain sentence when the read itself failed (models
/// not on the phone yet, an unreadable image), which
/// callers surface or degrade from, never a panic.
pub trait TextRecognizer {
    /// Read the text in one image's bytes.
    fn read(&self, image_bytes: &[u8]) -> Result<String, String>;
}

/// A recognizer that always answers with the same
/// outcome. Test support and the honest stand-in for a
/// build whose models are not on the phone yet.
pub struct FixedRecognizer {
    /// The outcome every read returns.
    pub outcome: Result<String, String>,
}

impl TextRecognizer for FixedRecognizer {
    fn read(&self, _image_bytes: &[u8]) -> Result<String, String> {
        self.outcome.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_recognizer_returns_its_outcome() {
        let ok = FixedRecognizer {
            outcome: Ok("hello".to_owned()),
        };
        assert_eq!(ok.read(b"x"), Ok("hello".to_owned()));
        let err = FixedRecognizer {
            outcome: Err("no models".to_owned()),
        };
        assert_eq!(err.read(b"x"), Err("no models".to_owned()));
    }
}
