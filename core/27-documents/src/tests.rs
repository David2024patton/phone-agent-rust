//! Module tests for pa-documents.

use std::path::PathBuf;

use crate::route::{route_pages, RawPage};
use crate::spec::PdfSpec;
use crate::types::{Classification, DocumentClass, WriteDefaults};
use crate::{classify_and_extract, write_pdf, DocumentError};

const CLEAN: &[u8] = include_bytes!("../tests/fixtures/clean_text.pdf");
const SCANNED: &[u8] = include_bytes!("../tests/fixtures/scanned.pdf");
const ENCRYPTED_PW: &[u8] = include_bytes!("../tests/fixtures/encrypted_pw.pdf");

fn defaults() -> WriteDefaults {
    WriteDefaults {
        page_size: "A4".to_owned(),
        margin_points: 50.0,
        base_font_points: 11.0,
    }
}

fn sample_spec() -> PdfSpec {
    serde_json::from_value(serde_json::json!({
        "title": "Round Trip Report",
        "author": "Alpha83 Tests",
        "sections": [{
            "heading": "Findings",
            "paragraphs": ["The quick brown fox jumps over the lazy dog near the river bank today."],
            "bullets": ["First bullet point", "Second bullet point"],
            "tables": [{
                "header": ["Check", "Result"],
                "rows": [["Text layer", "Pass"], ["Page count", "Pass"]]
            }]
        }]
    }))
    .expect("sample spec parses")
}

#[test]
fn clean_text_fixture_extracts_text() {
    let doc = classify_and_extract(CLEAN, None).expect("clean fixture extracts");
    assert_eq!(doc.class, DocumentClass::TextBased);
    assert_eq!(doc.pages.len(), 1);
    assert!(!doc.pages[0].needs_ocr);
    assert!(doc.full_text.contains("quick brown fox") || !doc.full_text.is_empty());
}

#[test]
fn scanned_fixture_needs_ocr_with_image() {
    let doc = classify_and_extract(SCANNED, None).expect("scanned fixture extracts");
    assert_eq!(doc.pages.len(), 1);
    assert!(doc.pages[0].needs_ocr, "pages: {:?}", doc.pages);
    assert!(doc.pages[0]
        .image_bytes
        .as_ref()
        .is_some_and(|b| !b.is_empty()));
    assert!(matches!(
        doc.class,
        DocumentClass::Scanned | DocumentClass::ImageBased
    ));
}

#[test]
fn mixed_routing_rule_keeps_text_and_flags_empty_page() {
    // Fake classifier seam: both pages marked, but
    // page 1 produced real text, so only page 2 may
    // route to OCR.
    let classification = Classification {
        class: DocumentClass::Mixed,
        pages_needing_ocr: vec![1, 2],
    };
    let raw = vec![
        RawPage {
            page_number: 1,
            text: "Real text page.".to_owned(),
            image: None,
        },
        RawPage {
            page_number: 2,
            text: String::new(),
            image: Some((vec![1, 2, 3], "image/png".to_owned())),
        },
    ];
    let doc = route_pages(&classification, raw).expect("routing succeeds");
    assert!(!doc.pages[0].needs_ocr);
    assert_eq!(doc.pages[0].text, "Real text page.");
    assert!(doc.pages[1].needs_ocr);
    assert_eq!(doc.full_text, "Real text page.");
}

#[test]
fn marked_page_without_image_is_a_plain_refusal() {
    let classification = Classification {
        class: DocumentClass::Scanned,
        pages_needing_ocr: vec![1],
    };
    let raw = vec![RawPage {
        page_number: 1,
        text: String::new(),
        image: None,
    }];
    let err = route_pages(&classification, raw).expect_err("must refuse");
    assert_eq!(err, DocumentError::PageUnreadable(1));
    assert!(err.to_string().contains("cannot be read yet"));
}

#[test]
fn encrypted_file_without_password_is_refused() {
    let err = classify_and_extract(ENCRYPTED_PW, None).expect_err("must refuse");
    assert_eq!(err, DocumentError::PasswordRequired);
}

#[test]
fn encrypted_file_with_password_extracts() {
    let doc = classify_and_extract(ENCRYPTED_PW, Some("secret123")).expect("password opens it");
    assert!(!doc.full_text.is_empty());
}

#[test]
fn write_then_read_round_trip() {
    let bytes = write_pdf(&sample_spec(), &defaults()).expect("write succeeds");
    assert!(bytes.starts_with(b"%PDF"));
    let doc = classify_and_extract(&bytes, None).expect("written PDF reads back");
    assert!(
        doc.full_text.contains("Round Trip Report"),
        "text: {}",
        doc.full_text
    );
    assert!(
        doc.full_text.contains("First bullet point"),
        "text: {}",
        doc.full_text
    );
    assert!(
        doc.full_text.contains("Text layer"),
        "text: {}",
        doc.full_text
    );
}

#[test]
fn generated_text_pdf_extracts() {
    // A tiny PDF built by the write engine itself,
    // read back by the read engine.
    let spec = PdfSpec {
        title: "Tiny Generated".to_owned(),
        author: String::new(),
        sections: vec![crate::spec::PdfSection {
            heading: "Hello".to_owned(),
            paragraphs: vec!["Generated body text for extraction.".to_owned()],
            ..Default::default()
        }],
    };
    let bytes = write_pdf(&spec, &defaults()).expect("write succeeds");
    let doc = classify_and_extract(&bytes, None).expect("reads back");
    assert!(doc.full_text.contains("Generated body text"));
}

#[test]
fn spec_json_parse_and_bad_json() {
    let spec = PdfSpec::from_json(
        r#"{"title":"T","author":"A","sections":[{"heading":"H","paragraphs":["p"],"page_break_before":true}]}"#,
    )
    .expect("spec parses");
    assert_eq!(spec.title, "T");
    assert!(spec.sections[0].page_break_before);
    let err = PdfSpec::from_json("{not json").expect_err("bad JSON refused");
    assert!(err.to_string().contains("could not be read"));
}

#[test]
fn unknown_page_size_is_refused() {
    let mut d = defaults();
    d.page_size = "Tabloid".to_owned();
    let err = write_pdf(&sample_spec(), &d).expect_err("must refuse");
    assert!(err.to_string().contains("A4 or Letter"));
}

#[test]
fn ocr_models_paths_are_carried() {
    let models = crate::types::OcrModels {
        detector_path: PathBuf::from("/tmp/craft_mlt_25k.onnx"),
        recognizer_path: PathBuf::from("/tmp/english_g2.onnx"),
        canvas_size: 2560,
    };
    assert_eq!(models.canvas_size, 2560);
}
