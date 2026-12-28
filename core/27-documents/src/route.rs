//! The routing rule that joins the classifier's
//! verdict to the extractor's per page output.
//!
//! A page goes to OCR only when the classifier marks
//! it AND its extracted text is empty. A marked page
//! that still produced text keeps its text: the
//! classifier's mixed file verdict is known to flag
//! real text pages, and a flag must never suppress
//! text the extractor actually returned.

use crate::error::DocumentError;
use crate::types::{Classification, DocumentClass, ExtractedDocument, PageRecord};

/// One page as the extractor produced it, before
/// routing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPage {
    /// Page number, 1-indexed.
    pub page_number: u32,
    /// Extracted text for this page.
    pub text: String,
    /// The page's first embedded image, if any.
    pub image: Option<(Vec<u8>, String)>,
}

/// Apply the routing rule to raw extracted pages.
///
/// A page marked for OCR whose text is empty and
/// which has no extractable image is a plain refusal:
/// the whole import fails naming that page, rather
/// than silently importing a document with a hole in
/// it.
pub fn route_pages(
    classification: &Classification,
    raw_pages: Vec<RawPage>,
) -> Result<ExtractedDocument, DocumentError> {
    let mut pages = Vec::with_capacity(raw_pages.len());
    for raw in raw_pages {
        let marked = classification.pages_needing_ocr.contains(&raw.page_number);
        let needs_ocr = marked && raw.text.trim().is_empty();
        let (image_bytes, image_mime) = if needs_ocr {
            match raw.image {
                Some((bytes, mime)) => (Some(bytes), Some(mime)),
                None => return Err(DocumentError::PageUnreadable(raw.page_number)),
            }
        } else {
            (None, None)
        };
        pages.push(PageRecord {
            page_number: raw.page_number,
            text: raw.text,
            needs_ocr,
            image_bytes,
            image_mime,
        });
    }
    let mut doc = ExtractedDocument {
        class: classification.class,
        pages,
        full_text: String::new(),
    };
    doc.refresh_full_text();
    Ok(doc)
}

/// Derive a document class from routed pages alone.
/// Used only when the classifier itself failed on a
/// file the extractor could still read.
pub fn derive_class(pages: &[PageRecord]) -> DocumentClass {
    if pages.is_empty() {
        return DocumentClass::TextBased;
    }
    let ocr = pages.iter().filter(|p| p.needs_ocr).count();
    if ocr == pages.len() {
        DocumentClass::Scanned
    } else if ocr > 0 {
        DocumentClass::Mixed
    } else if pages.iter().all(|p| p.text.trim().is_empty()) {
        DocumentClass::ImageBased
    } else {
        DocumentClass::TextBased
    }
}
