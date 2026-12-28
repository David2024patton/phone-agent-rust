//! The read path: pdf-inspector classifies, unpdf
//! extracts. One engine per job: the classifier's own
//! extraction output is never used, and the extractor
//! never decides the document class on its own when
//! the classifier answered.

use crate::error::DocumentError;
use crate::route::{derive_class, route_pages, RawPage};
use crate::types::{Classification, DocumentClass, ExtractedDocument};

/// Classify and extract one PDF, with a diagnostics
/// sink: `log` receives one plain line per refusal or
/// engine failure, the shape neighbouring crates use.
#[cfg(feature = "read")]
pub fn classify_and_extract_with_log(
    bytes: &[u8],
    password: Option<&str>,
    log: &dyn Fn(&str),
) -> Result<ExtractedDocument, DocumentError> {
    let classification = match classify(bytes, password) {
        Ok(c) => Some(c),
        Err(e @ DocumentError::PasswordRequired) => {
            log(&format!("documents: import refused: {e}"));
            return Err(e);
        }
        Err(e) => {
            // The extractor may still read a file the
            // classifier choked on; the class is then
            // derived from the pages themselves.
            log(&format!(
                "documents: classifier failed ({e}); falling back to a class derived from the extracted pages"
            ));
            None
        }
    };

    let raw_pages = match extract_pages(bytes, password) {
        Ok(p) => p,
        Err(e) => {
            log(&format!("documents: extraction failed: {e}"));
            return Err(e);
        }
    };

    let classification = match classification {
        Some(c) => c,
        None => {
            // Route once with an empty mark set to learn
            // which pages carry images, then derive.
            let probe = route_pages(
                &Classification {
                    class: DocumentClass::TextBased,
                    pages_needing_ocr: raw_pages
                        .iter()
                        .filter(|p| p.text.trim().is_empty() && p.image.is_some())
                        .map(|p| p.page_number)
                        .collect(),
                },
                raw_pages,
            )?;
            let class = derive_class(&probe.pages);
            return Ok(ExtractedDocument {
                class,
                pages: probe.pages,
                full_text: probe.full_text,
            });
        }
    };

    match route_pages(&classification, raw_pages) {
        Ok(doc) => Ok(doc),
        Err(e) => {
            log(&format!("documents: import refused: {e}"));
            Err(e)
        }
    }
}

/// Classify and extract one PDF. See
/// [`classify_and_extract_with_log`].
#[cfg(feature = "read")]
pub fn classify_and_extract(
    bytes: &[u8],
    password: Option<&str>,
) -> Result<ExtractedDocument, DocumentError> {
    classify_and_extract_with_log(bytes, password, &|_| {})
}

/// The classifier step alone: pdf-inspector in
/// detect-only mode, so none of its extraction output
/// exists to be used by accident.
#[cfg(feature = "read")]
fn classify(bytes: &[u8], password: Option<&str>) -> Result<Classification, DocumentError> {
    let mut options = pdf_inspector::PdfOptions::detect_only();
    if let Some(pw) = password {
        options = options.password(pw);
    }
    let result = pdf_inspector::process_pdf_mem_with_options(bytes, options).map_err(|e| {
        let text = format!("{e:?}");
        if text.to_lowercase().contains("encrypt") {
            DocumentError::PasswordRequired
        } else {
            DocumentError::failed(format!("The PDF classifier could not read this file: {e}"))
        }
    })?;
    let class = match result.pdf_type {
        pdf_inspector::PdfType::TextBased => DocumentClass::TextBased,
        pdf_inspector::PdfType::Scanned => DocumentClass::Scanned,
        pdf_inspector::PdfType::ImageBased => DocumentClass::ImageBased,
        pdf_inspector::PdfType::Mixed => DocumentClass::Mixed,
    };
    Ok(Classification {
        class,
        pages_needing_ocr: result.pages_needing_ocr,
    })
}

/// The extractor step alone: unpdf with images on, so
/// a page that needs OCR hands over its embedded
/// image ready to feed the OCR engine. Damaged files
/// ride unpdf's lenient repair; a total failure is
/// the caller's plain error.
#[cfg(feature = "read")]
fn extract_pages(bytes: &[u8], password: Option<&str>) -> Result<Vec<RawPage>, DocumentError> {
    let mut builder = unpdf::Unpdf::new().with_images(true).lenient();
    if let Some(pw) = password {
        builder = builder.with_password(pw);
    }
    let result = builder.parse_bytes(bytes).map_err(|e| {
        if matches!(
            e.kind(),
            unpdf::ErrorKind::Encrypted | unpdf::ErrorKind::InvalidPassword
        ) {
            DocumentError::PasswordRequired
        } else {
            DocumentError::failed(format!(
                "This PDF could not be read, even after repair was tried: {e}"
            ))
        }
    })?;
    let document = result.document();
    let mut pages = Vec::with_capacity(document.pages.len());
    for page in &document.pages {
        let image = page
            .images
            .iter()
            .find(|(_, r)| r.is_image())
            .map(|(_, r)| (r.data.clone(), r.mime_type.clone()));
        pages.push(RawPage {
            page_number: page.number,
            text: page.plain_text(),
            image,
        });
    }
    Ok(pages)
}

/// Stub for builds without the read feature.
#[cfg(not(feature = "read"))]
pub fn classify_and_extract_with_log(
    _bytes: &[u8],
    _password: Option<&str>,
    log: &dyn Fn(&str),
) -> Result<ExtractedDocument, DocumentError> {
    let e = DocumentError::NotBuilt("read");
    log(&format!("documents: import refused: {e}"));
    Err(e)
}

/// Stub for builds without the read feature.
#[cfg(not(feature = "read"))]
pub fn classify_and_extract(
    bytes: &[u8],
    password: Option<&str>,
) -> Result<ExtractedDocument, DocumentError> {
    classify_and_extract_with_log(bytes, password, &|_| {})
}
