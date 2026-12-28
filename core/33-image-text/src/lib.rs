//! Module 33-image-text: read text in images, offline
//! (parity KG28).
//!
//! The original (data/ImageText.kt) reads the text in
//! pictures and screenshots on the phone with a bundled
//! recognizer, so a model that cannot see images still
//! gets what the image says: the image is replaced, on
//! its way to the model, by a plain block carrying the
//! read text. The setting is Read text in images,
//! default on, and the whole path works offline with
//! nothing leaving the device.
//!
//! What already existed before this module, and is NOT
//! rebuilt here: the OCR engine itself. core/27-documents
//! ships sceptre for scanned PDFs and document photos.
//! This module is the images-as-text remainder around
//! that engine: the block wording, the read-once cache
//! beside the image, the substitution rule for messages
//! headed to a model that cannot see images, and the
//! view_image_ocr tool. The recognizer arrives through
//! the `TextRecognizer` seam; app-core wires the
//! documents engine in, so there is still exactly one
//! OCR engine in the app and no cloud OCR road.
//!
//! File map, one job per file:
//!
//! - `config` holds the plain values the shell passes
//!   in (switch, decode edge cap, cache folder name) and
//!   the omitted note wording.
//! - `diag` holds the Beacon event names and the
//!   count-only diag lines. Recognized text never rides
//!   either, by design.
//! - `block` holds the one model-facing block wording,
//!   the original's word for word.
//! - `engine` holds the recognizer seam.
//! - `cache` holds the read-once cache rule beside the
//!   image.
//! - `substitute` holds the message rewrite rule.
//! - `tools` holds the view_image_ocr contract and
//!   runner.

pub mod block;
pub mod cache;
pub mod config;
pub mod diag;
pub mod engine;
pub mod substitute;
pub mod tools;

pub use block::{block, label_for};
pub use cache::{cache_file, is_plain_name, text_for_image, ImageText, TextSource};
pub use config::{ImageTextConfig, OMITTED_NOTE};
pub use engine::{FixedRecognizer, TextRecognizer};
pub use substitute::{replacement_for, should_substitute, substitute_text, MessageImage};
pub use tools::{
    is_image_text_tool, run_view_image_ocr, tool_definitions, ImageHost, Outcome, ToolSpec,
    TOOL_FAMILY, TOOL_NAME, TOOL_SPECS,
};
