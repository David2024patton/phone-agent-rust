//! The MakePdf tool: write one real PDF file in the
//! workspace from structured content.
//!
//! The PDF bytes are the documents module's work
//! (core/27-documents, with oxidize-pdf under it);
//! this runner only shapes the tool arguments into
//! the documents module's one spec shape, resolves
//! the path inside the workspace, and puts the
//! finished bytes in place with the same temp file
//! and rename shape Write uses, so a failed run
//! never leaves a half written file behind.

use serde_json::Value;

use crate::config::WorkspaceConfig;
use crate::paths::{file_path_arg, relative_display, resolve_in_workspace};
use crate::tools::WorkspaceToolOutcome;

/// Run the MakePdf tool.
pub fn run(config: &WorkspaceConfig, arguments: &Value) -> WorkspaceToolOutcome {
    let Some(arg) = file_path_arg(arguments) else {
        return WorkspaceToolOutcome::refused("MakePdf needs a file path.");
    };
    // Shape the content arguments into the documents
    // module's spec JSON, so the spec has a single
    // definition across every door that accepts it.
    let mut spec_obj = serde_json::Map::new();
    for key in ["title", "author", "sections"] {
        if let Some(value) = arguments.get(key) {
            spec_obj.insert(key.to_string(), value.clone());
        }
    }
    let spec_text = Value::Object(spec_obj).to_string();
    let spec = match pa_documents::PdfSpec::from_json(&spec_text) {
        Ok(spec) => spec,
        Err(e) => return WorkspaceToolOutcome::refused(e.to_string()),
    };
    let defaults = pa_documents::WriteDefaults {
        page_size: config.pdf_page_size.clone(),
        margin_points: config.pdf_margin_points,
        base_font_points: config.pdf_base_font_points,
    };
    let bytes = match pa_documents::write_pdf(&spec, &defaults) {
        Ok(bytes) => bytes,
        Err(e) => return WorkspaceToolOutcome::error(e.to_string()),
    };
    if bytes.len() > config.write_max_bytes as usize {
        return WorkspaceToolOutcome::refused(format!(
            "The finished PDF is {} bytes, over the {} byte limit for one file, so MakePdf stopped.",
            bytes.len(),
            config.write_max_bytes
        ));
    }
    let path = match resolve_in_workspace(&config.root, arg) {
        Ok(path) => path,
        Err(reason) => return WorkspaceToolOutcome::refused(reason),
    };
    let relative = relative_display(&config.root, &path);
    if path.is_dir() {
        return WorkspaceToolOutcome::refused(format!(
            "{relative} is a folder, not a file, so MakePdf stopped."
        ));
    }
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return WorkspaceToolOutcome::error(format!(
                "The folders for {relative} could not be created: {e}"
            ));
        }
    }
    let Some(file_name) = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return WorkspaceToolOutcome::refused("MakePdf needs a file path.");
    };
    let temp = path.with_file_name(format!(".{file_name}.tmp-{}", std::process::id()));
    if let Err(e) = std::fs::write(&temp, &bytes) {
        return WorkspaceToolOutcome::error(format!(
            "The file at {relative} could not be written: {e}"
        ));
    }
    if let Err(e) = std::fs::rename(&temp, &path) {
        let _ = std::fs::remove_file(&temp);
        return WorkspaceToolOutcome::error(format!(
            "The file at {relative} could not be written: {e}"
        ));
    }
    WorkspaceToolOutcome::ok(format!("Wrote {} bytes to {relative}.", bytes.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_config, TempWorkspace};
    use serde_json::json;

    #[test]
    fn writes_a_real_pdf_and_reads_it_back() {
        let ws = TempWorkspace::new();
        let mut config = test_config(&ws.root);
        // The shared test config caps one file at
        // 4,096 bytes; a real PDF with a table runs
        // larger than that, so this test raises the
        // cap the way a settings change would.
        config.write_max_bytes = 1_048_576;
        let out = run(
            &config,
            &json!({
                "file_path": "report.pdf",
                "title": "Round Trip",
                "sections": [{
                    "heading": "Findings",
                    "paragraphs": ["The harness reads its own writing."],
                    "bullets": ["One engine per job"],
                    "tables": [{"header": ["A", "B"], "rows": [["1", "2"]]}]
                }]
            }),
        );
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.starts_with("Wrote "));
        assert!(out.text.ends_with(" bytes to report.pdf."));
        let bytes = std::fs::read(ws.root.join("report.pdf")).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        // The harness reads the produced PDF back
        // through its own read engine, per the release
        // proof shape.
        let doc = pa_documents::classify_and_extract(&bytes, None).unwrap();
        assert!(doc.full_text.contains("The harness reads its own writing."));
    }

    #[test]
    fn escape_and_missing_path_are_refused() {
        let ws = TempWorkspace::new();
        let mut config = test_config(&ws.root);
        config.write_max_bytes = 1_048_576;
        let out = run(&config, &json!({"title": "No path"}));
        assert_eq!(out.proof, "refused");
        assert_eq!(out.text, "MakePdf needs a file path.");
        let out = run(
            &config,
            &json!({"file_path": "../outside.pdf", "title": "Escape"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("outside the workspace folder"));
    }

    #[test]
    fn bad_spec_shape_is_refused_in_plain_words() {
        let ws = TempWorkspace::new();
        let config = test_config(&ws.root);
        let out = run(
            &config,
            &json!({"file_path": "x.pdf", "sections": "not a list"}),
        );
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("The PDF spec could not be read"));
    }
}
