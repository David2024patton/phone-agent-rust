//! The documents module's public data types.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// How a document's pages carry their content, as the
/// classifier sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentClass {
    /// Every page carries extractable text.
    TextBased,
    /// Pages are scanned images with no text layer.
    Scanned,
    /// Pages are mostly images with minimal text.
    ImageBased,
    /// A mix of text pages and image pages.
    Mixed,
}

impl DocumentClass {
    /// The plain word the JNI JSON answers with.
    pub fn as_str(&self) -> &'static str {
        match self {
            DocumentClass::TextBased => "text_based",
            DocumentClass::Scanned => "scanned",
            DocumentClass::ImageBased => "image_based",
            DocumentClass::Mixed => "mixed",
        }
    }
}

/// One page of an extracted document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRecord {
    /// Page number, 1-indexed.
    pub page_number: u32,
    /// Text extracted from this page (empty until OCR
    /// fills it in for a page that needs OCR).
    pub text: String,
    /// True when the classifier marked this page and
    /// its extracted text is empty, so only OCR can
    /// read it.
    pub needs_ocr: bool,
    /// The page's embedded image bytes, present only
    /// when the page needs OCR and an image could be
    /// extracted for it.
    pub image_bytes: Option<Vec<u8>>,
    /// MIME type of `image_bytes`, when present.
    pub image_mime: Option<String>,
}

/// The result of classifying and extracting one PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedDocument {
    /// The document class from the classifier.
    pub class: DocumentClass,
    /// One record per page, in page order.
    pub pages: Vec<PageRecord>,
    /// Every page's text joined in page order.
    pub full_text: String,
}

impl ExtractedDocument {
    /// Rebuild `full_text` from the page records. OCR
    /// glue calls this after filling page text in.
    pub fn refresh_full_text(&mut self) {
        self.full_text = self
            .pages
            .iter()
            .map(|p| p.text.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
    }

    /// How many pages still need OCR.
    pub fn ocr_page_count(&self) -> usize {
        self.pages.iter().filter(|p| p.needs_ocr).count()
    }
}

/// The classifier's verdict, kept separate from the
/// engines so the routing rule can be tested with a
/// fake verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// The document class.
    pub class: DocumentClass,
    /// 1-indexed pages the classifier marked for OCR.
    pub pages_needing_ocr: Vec<u32>,
}

/// The OCR model files on disk. Models are never
/// embedded in the app; the shell downloads them and
/// hands this crate their paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrModels {
    /// Path of the CRAFT detector file
    /// (craft_mlt_25k.onnx).
    pub detector_path: PathBuf,
    /// Path of the recognizer file (english_g2.onnx).
    pub recognizer_path: PathBuf,
    /// Cap on the CRAFT detection canvas size, from
    /// the named setting `documents_ocr_canvas_size`
    /// in core/01-config.
    pub canvas_size: u32,
}

/// The write defaults, read from the named settings
/// in core/01-config by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct WriteDefaults {
    /// Page size word: "A4" or "Letter".
    pub page_size: String,
    /// Margin on every side, in points.
    pub margin_points: f64,
    /// Base font size for body text, in points.
    pub base_font_points: f64,
}
