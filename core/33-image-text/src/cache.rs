//! The read-once text cache: what an image's text was
//! is kept next to the image, so a chat never reads the
//! same picture twice. The original's layout and rules
//! (data/ImageText.kt `of` and `cacheFile`):
//!
//! - The cache file for image `<name>` is
//!   `<images_dir>/<cache_dir_name>/<name>.txt`.
//! - A name that is not a plain file name (it carries a
//!   path separator) gets NO cache file at all; the
//!   read still runs, it is just never stored.
//! - A cache hit answers without touching the
//!   recognizer. A miss reads, then writes the cache
//!   (a failed write never fails the read).

use std::path::{Path, PathBuf};

use crate::engine::TextRecognizer;

/// True when `name` is a plain file name: non-empty,
/// with no path part, so it names a file directly
/// inside a directory and nothing outside it.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && Path::new(name)
            .file_name()
            .map(|f| f.to_str() == Some(name))
            .unwrap_or(false)
}

/// The cache file for one image name inside an images
/// directory, or None when the name is not a plain file
/// name.
pub fn cache_file(images_dir: &Path, cache_dir_name: &str, name: &str) -> Option<PathBuf> {
    if !is_plain_name(name) {
        return None;
    }
    Some(images_dir.join(cache_dir_name).join(format!("{name}.txt")))
}

/// Where one image's text came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSource {
    /// The cache answered; the recognizer never ran.
    Cache,
    /// The recognizer ran just now.
    Fresh,
}

/// One image's text, with where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageText {
    /// The recognized text (may be blank: the read ran
    /// and found no text).
    pub text: String,
    /// Whether the cache or a fresh read produced it.
    pub source: TextSource,
}

/// The text in one saved image, read once and then
/// kept. `image_bytes` is the caller-resolved image
/// (the original prefers the full-size original over
/// the bounded preview; that choice is the caller's,
/// this function owns the cache rule around it).
///
/// Returns None when the read itself failed; the
/// caller decides what a failed read means for its
/// surface (a refusal for the tool, the omitted note
/// for a substitution).
pub fn text_for_image(
    images_dir: &Path,
    cache_dir_name: &str,
    name: &str,
    image_bytes: &[u8],
    recognizer: &dyn TextRecognizer,
) -> Option<ImageText> {
    let cache = cache_file(images_dir, cache_dir_name, name);
    if let Some(path) = &cache {
        if path.is_file() {
            if let Ok(text) = std::fs::read_to_string(path) {
                return Some(ImageText {
                    text,
                    source: TextSource::Cache,
                });
            }
        }
    }
    let text = recognizer.read(image_bytes).ok()?;
    let text = text.trim().to_owned();
    if let Some(path) = &cache {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, &text);
    }
    Some(ImageText {
        text,
        source: TextSource::Fresh,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::FixedRecognizer;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingRecognizer {
        calls: AtomicUsize,
        text: String,
    }

    impl TextRecognizer for CountingRecognizer {
        fn read(&self, _image_bytes: &[u8]) -> Result<String, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(self.text.clone())
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pa-image-text-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn cache_file_rejects_path_names() {
        let dir = Path::new("/data/images");
        assert_eq!(
            cache_file(dir, "text", "door.jpg"),
            Some(PathBuf::from("/data/images/text/door.jpg.txt"))
        );
        assert_eq!(cache_file(dir, "text", "../secret.jpg"), None);
        assert_eq!(cache_file(dir, "text", "a/b.jpg"), None);
        assert_eq!(cache_file(dir, "text", ""), None);
    }

    #[test]
    fn first_read_runs_the_recognizer_and_second_read_hits_the_cache() {
        let dir = temp_dir("roundtrip");
        let recognizer = CountingRecognizer {
            calls: AtomicUsize::new(0),
            text: "  The door code is 4815.  ".to_owned(),
        };
        let first =
            text_for_image(&dir, "text", "door.jpg", b"img", &recognizer).expect("first read");
        assert_eq!(first.text, "The door code is 4815.");
        assert_eq!(first.source, TextSource::Fresh);
        let second =
            text_for_image(&dir, "text", "door.jpg", b"img", &recognizer).expect("second read");
        assert_eq!(second.text, "The door code is 4815.");
        assert_eq!(second.source, TextSource::Cache);
        assert_eq!(recognizer.calls.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_read_is_none_and_writes_no_cache() {
        let dir = temp_dir("failure");
        let recognizer = FixedRecognizer {
            outcome: Err("models not ready".to_owned()),
        };
        assert_eq!(
            text_for_image(&dir, "text", "door.jpg", b"img", &recognizer),
            None
        );
        assert!(!dir.join("text").join("door.jpg.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_uncacheable_name_still_reads() {
        let dir = temp_dir("uncacheable");
        let recognizer = FixedRecognizer {
            outcome: Ok("hi".to_owned()),
        };
        let got = text_for_image(&dir, "text", "a/b.jpg", b"img", &recognizer).expect("read runs");
        assert_eq!(got.text, "hi");
        assert_eq!(got.source, TextSource::Fresh);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
