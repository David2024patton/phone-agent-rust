//! Module 27-documents: PDF reading, OCR, and
//! writing for Alpha83.
//!
//! One engine per job, no duplication:
//!
//! - Classifier: pdf-inspector, default features
//!   only. Classification only; its extraction output
//!   is never used.
//! - Extractor: unpdf with default features off (its
//!   default ai feature drags in a networking stack
//!   and C code). Extraction and embedded page image
//!   extraction only.
//! - OCR: sceptre with the tract backend only.
//! - Writer: oxidize-pdf, generation only. Its parser
//!   and its OCR trait are not used.
//!
//! Cargo features `read`, `ocr`, and `write`, all on
//! by default, gate the three engines so the APK size
//! cost of each can be measured on its own.
//!
//! Diagnostics ride the `log` callback shape the
//! neighbouring crates use: every refusal and engine
//! failure emits one plain line through it. Named
//! values (model URLs and hashes, the import byte
//! cap, the OCR canvas cap, and the write defaults)
//! live in core/01-config; this crate only receives
//! them as typed inputs.

pub mod error;
pub mod ocr;
pub mod read;
pub mod route;
pub mod spec;
pub mod types;
pub mod write;

pub use error::DocumentError;
pub use ocr::{ocr_image, ocr_image_with_log, ocr_pdf_pages, ocr_pdf_pages_with_log};
pub use read::{classify_and_extract, classify_and_extract_with_log};
pub use spec::{PdfSection, PdfSpec, PdfTable};
pub use types::{DocumentClass, ExtractedDocument, OcrModels, PageRecord, WriteDefaults};
pub use write::{write_pdf, write_pdf_with_log};

#[cfg(test)]
mod tests;
