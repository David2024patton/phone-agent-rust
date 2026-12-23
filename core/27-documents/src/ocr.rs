//! The OCR path: sceptre with the tract backend
//! only, one backend per the engine roster. Models
//! are files on disk, never embedded.

use std::path::Path;

use crate::error::DocumentError;
use crate::types::{ExtractedDocument, OcrModels};

/// Run OCR on one image, with a diagnostics sink.
///
/// The image bytes are written to `temp_path`, a
/// caller provided temp file, because sceptre's
/// reader takes a path. The reader is built with
/// Backend::Tract and both model paths set, per the
/// sceptre spike's integration notes.
#[cfg(feature = "ocr")]
pub fn ocr_image_with_log(
    image_bytes: &[u8],
    models: &OcrModels,
    temp_path: &Path,
    log: &dyn Fn(&str),
) -> Result<String, DocumentError> {
    std::fs::write(temp_path, image_bytes).map_err(|e| {
        let err = DocumentError::failed(format!("The page image could not be staged for OCR: {e}"));
        log(&format!("documents: OCR failed: {err}"));
        err
    })?;

    let mut config = sceptre::OcrConfig::default();
    config.model.backend = sceptre::Backend::Tract;
    config.model.languages = vec![sceptre::Language::English];
    config.model.detector_path = Some(models.detector_path.clone());
    config.model.recognizer_path = Some(models.recognizer_path.clone());
    // Canvas size choice: the sceptre default (2560)
    // is kept unless the named setting
    // documents_ocr_canvas_size says otherwise. The
    // spike showed peak OCR memory is dominated by
    // the CRAFT detector and scales with this canvas,
    // so the cap lives in config, never as a literal
    // buried here beyond the settings default itself.
    config.detection.canvas_size = models.canvas_size;

    let reader = sceptre::Reader::builder()
        .config(config)
        .build_warmed()
        .map_err(|e| {
            let err = DocumentError::failed(format!("The OCR models could not be loaded: {e}"));
            log(&format!("documents: OCR failed: {err}"));
            err
        })?;
    let result = reader
        .readtext(temp_path, &sceptre::ReadOptions::default())
        .map_err(|e| {
            let err = DocumentError::failed(format!("OCR could not read this page image: {e}"));
            log(&format!("documents: OCR failed: {err}"));
            err
        })?;
    Ok(result
        .lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Run OCR on one image. See [`ocr_image_with_log`].
#[cfg(feature = "ocr")]
pub fn ocr_image(
    image_bytes: &[u8],
    models: &OcrModels,
    temp_path: &Path,
) -> Result<String, DocumentError> {
    ocr_image_with_log(image_bytes, models, temp_path, &|_| {})
}

/// OCR every page of an extracted document that
/// needs it, folding the recognized text into the
/// page records and the full text. Temp images land
/// in `temp_dir`, which the caller owns.
pub fn ocr_pdf_pages_with_log(
    doc: &mut ExtractedDocument,
    models: &OcrModels,
    temp_dir: &Path,
    log: &dyn Fn(&str),
) -> Result<usize, DocumentError> {
    let mut done = 0usize;
    for idx in 0..doc.pages.len() {
        if !doc.pages[idx].needs_ocr {
            continue;
        }
        let page_number = doc.pages[idx].page_number;
        let image = doc.pages[idx].image_bytes.clone().ok_or_else(|| {
            let e = DocumentError::PageUnreadable(page_number);
            log(&format!("documents: import refused: {e}"));
            e
        })?;
        let ext = match doc.pages[idx].image_mime.as_deref() {
            Some("image/jpeg") => "jpg",
            Some("image/png") => "png",
            _ => "bin",
        };
        let temp_path = temp_dir.join(format!("documents-page-{page_number}.{ext}"));
        let text = ocr_image_with_log(&image, models, &temp_path, log)?;
        doc.pages[idx].text = text;
        done += 1;
    }
    doc.refresh_full_text();
    Ok(done)
}

/// OCR every page that needs it. See
/// [`ocr_pdf_pages_with_log`].
pub fn ocr_pdf_pages(
    doc: &mut ExtractedDocument,
    models: &OcrModels,
    temp_dir: &Path,
) -> Result<usize, DocumentError> {
    ocr_pdf_pages_with_log(doc, models, temp_dir, &|_| {})
}

/// Stub for builds without the OCR feature.
#[cfg(not(feature = "ocr"))]
pub fn ocr_image_with_log(
    _image_bytes: &[u8],
    _models: &OcrModels,
    _temp_path: &Path,
    log: &dyn Fn(&str),
) -> Result<String, DocumentError> {
    let e = DocumentError::NotBuilt("OCR");
    log(&format!("documents: OCR refused: {e}"));
    Err(e)
}

/// Stub for builds without the OCR feature.
#[cfg(not(feature = "ocr"))]
pub fn ocr_image(
    image_bytes: &[u8],
    models: &OcrModels,
    temp_path: &Path,
) -> Result<String, DocumentError> {
    ocr_image_with_log(image_bytes, models, temp_path, &|_| {})
}
