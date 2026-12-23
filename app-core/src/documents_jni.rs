//! The documents `Core` JNI exports: thin wires over
//! pa-documents (core/27-documents), in the style of
//! `crate::output_rules_jni`. No document logic lives
//! here: settings come from the live pa-config
//! settings, the engines run in pa-documents, and
//! every answer is a small JSON object whose `reason`
//! is a plain string the shell can show verbatim.

use std::path::{Path, PathBuf};

use jni::objects::{JByteArray, JClass, JString};
use jni::JNIEnv;
use pa_documents::{OcrModels, PdfSpec, WriteDefaults};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// Read a nullable Java string: null becomes `None`.
fn jstring_opt(env: &mut JNIEnv, value: &JString) -> Option<String> {
    if value.as_raw().is_null() {
        return None;
    }
    let text = jstring_to_string(env, value);
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// The failure JSON shape both exports answer with.
fn failure_json(reason: &str) -> String {
    serde_json::json!({ "ok": false, "reason": reason }).to_string()
}

/// The file name one OCR model URL downloads to: the
/// last path segment of the URL, which is how the
/// settings name the two pinned files
/// (craft_mlt_25k.onnx and english_g2.onnx).
fn model_file_name(url: &str) -> String {
    let tail = url.rsplit('/').next().unwrap_or("");
    if tail.is_empty() {
        "model.onnx".to_owned()
    } else {
        tail.to_owned()
    }
}

/// The OCR models in one directory, when both files
/// the settings name are present there. `None` when
/// either file is missing; the caller decides what
/// that means for its answer.
fn models_in_dir(dir: &std::path::Path, settings: &pa_config::Settings) -> Option<OcrModels> {
    let detector = dir.join(model_file_name(&settings.documents_ocr_detector_url));
    let recognizer = dir.join(model_file_name(&settings.documents_ocr_recognizer_url));
    if detector.is_file() && recognizer.is_file() {
        Some(OcrModels {
            detector_path: detector,
            recognizer_path: recognizer,
            canvas_size: settings.documents_ocr_canvas_size,
        })
    } else {
        None
    }
}

/// The staging directory for OCR temp images: a
/// `stage` folder inside the models directory, which
/// the shell owns and the app can write. The process
/// temp dir is NOT usable for this on Android (it
/// resolves outside the app sandbox and the write is
/// refused), which the 0.36.10 emulator proof drive
/// caught on its first scanned import.
fn stage_dir(models_dir: &Path) -> PathBuf {
    let dir = models_dir.join("stage");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// `nativeDocumentsConfigJson()`: the documents
/// settings the shell needs, as one JSON object: the
/// master switch, the import byte cap, and the two
/// OCR models (download URL, on-disk file name, and
/// the sha256 pin the download is verified against).
/// The shell downloads the models in the background
/// after install and passes the models directory
/// back to the extract and OCR wires.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeDocumentsConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    let answer = serde_json::json!({
        "enabled": settings.documents_enabled,
        "importMaxBytes": settings.documents_import_max_bytes,
        "detectorUrl": settings.documents_ocr_detector_url,
        "recognizerUrl": settings.documents_ocr_recognizer_url,
        "detectorFile": model_file_name(&settings.documents_ocr_detector_url),
        "recognizerFile": model_file_name(&settings.documents_ocr_recognizer_url),
        "detectorSha256": settings.documents_ocr_detector_sha256,
        "recognizerSha256": settings.documents_ocr_recognizer_sha256,
    });
    string_to_jstring(&mut env, &answer.to_string())
}

/// `nativeExtractDocumentText(byte[] bytes, String
/// passwordOrNull, String ocrModelsDirOrNull)`: run
/// classify_and_extract over the bytes; when pages
/// need OCR and a models dir is given and both model
/// files (named by the settings URLs' file names,
/// craft_mlt_25k.onnx and english_g2.onnx) exist
/// there, run OCR for those pages and fold the text
/// in. Answers {ok, class, text, pages, ocrPages} or
/// {ok:false, reason}.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeExtractDocumentText<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    bytes: JByteArray<'local>,
    password: JString<'local>,
    ocr_models_dir: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.documents_enabled {
        let reason = "Documents are turned off in settings (documents_enabled).";
        state::diag_log(&format!("documents: import refused: {reason}"));
        return string_to_jstring(&mut env, &failure_json(reason));
    }
    let Ok(raw) = env.convert_byte_array(&bytes) else {
        return string_to_jstring(
            &mut env,
            &failure_json("The document bytes could not be read."),
        );
    };
    if raw.len() as u64 > settings.documents_import_max_bytes {
        let reason = format!(
            "This file is {} bytes, over the import cap of {} bytes (documents_import_max_bytes).",
            raw.len(),
            settings.documents_import_max_bytes
        );
        state::diag_log(&format!("documents: import refused: {reason}"));
        return string_to_jstring(&mut env, &failure_json(&reason));
    }
    let password = jstring_opt(&mut env, &password);
    let mut doc =
        match pa_documents::classify_and_extract_with_log(&raw, password.as_deref(), &|line| {
            state::diag_log(line)
        }) {
            Ok(doc) => doc,
            Err(e) => return string_to_jstring(&mut env, &failure_json(&e.to_string())),
        };

    let mut ocr_pages = 0usize;
    if doc.ocr_page_count() > 0 {
        if let Some(dir) = jstring_opt(&mut env, &ocr_models_dir) {
            let dir = PathBuf::from(dir);
            if let Some(models) = models_in_dir(&dir, &settings) {
                let temp_dir = stage_dir(&dir);
                match pa_documents::ocr_pdf_pages_with_log(&mut doc, &models, &temp_dir, &|line| {
                    state::diag_log(line)
                }) {
                    Ok(done) => ocr_pages = done,
                    Err(e) => return string_to_jstring(&mut env, &failure_json(&e.to_string())),
                }
            } else {
                state::diag_log(
                    "documents: pages need OCR but the models dir does not hold both model files; returning the extracted text without OCR",
                );
            }
        }
    }

    let answer = serde_json::json!({
        "ok": true,
        "class": doc.class.as_str(),
        "text": doc.full_text,
        "pages": doc.pages.len(),
        "ocrPages": ocr_pages,
    });
    string_to_jstring(&mut env, &answer.to_string())
}

/// `nativeOcrImage(byte[] bytes, String
/// ocrModelsDir)`: run OCR over one image (a document
/// photo) with the models in the given directory.
/// Answers {ok, text} or {ok:false, reason}; a models
/// directory that does not hold both files is a plain
/// refusal, since an image has no text layer to fall
/// back on the way a PDF does.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeOcrImage<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    bytes: JByteArray<'local>,
    ocr_models_dir: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.documents_enabled {
        let reason = "Documents are turned off in settings (documents_enabled).";
        state::diag_log(&format!("documents: image OCR refused: {reason}"));
        return string_to_jstring(&mut env, &failure_json(reason));
    }
    let Ok(raw) = env.convert_byte_array(&bytes) else {
        return string_to_jstring(
            &mut env,
            &failure_json("The image bytes could not be read."),
        );
    };
    let Some(dir_text) = jstring_opt(&mut env, &ocr_models_dir) else {
        return string_to_jstring(
            &mut env,
            &failure_json("No OCR models directory was given."),
        );
    };
    let dir = PathBuf::from(dir_text);
    let Some(models) = models_in_dir(&dir, &settings) else {
        return string_to_jstring(
            &mut env,
            &failure_json(
                "The OCR models are not on this phone yet, so a photo cannot be read yet.",
            ),
        );
    };
    let temp_path = stage_dir(&dir).join("documents-photo-ocr.img");
    let text = match pa_documents::ocr_image_with_log(&raw, &models, &temp_path, &|line| {
        state::diag_log(line)
    }) {
        Ok(text) => text,
        Err(e) => return string_to_jstring(&mut env, &failure_json(&e.to_string())),
    };
    let answer = serde_json::json!({ "ok": true, "text": text });
    string_to_jstring(&mut env, &answer.to_string())
}

/// `nativeWritePdf(String specJson, String outPath)`:
/// parse the structured spec, call write_pdf with
/// the live settings defaults, and write the bytes
/// to outPath. Answers {ok, bytes} or
/// {ok:false, reason}.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeWritePdf<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    spec_json: JString<'local>,
    out_path: JString<'local>,
) -> JString<'local> {
    let settings = state::settings_or_default();
    if !settings.documents_enabled {
        let reason = "Documents are turned off in settings (documents_enabled).";
        state::diag_log(&format!("documents: write refused: {reason}"));
        return string_to_jstring(&mut env, &failure_json(reason));
    }
    let spec_text = jstring_to_string(&mut env, &spec_json);
    let spec = match PdfSpec::from_json(&spec_text) {
        Ok(spec) => spec,
        Err(e) => return string_to_jstring(&mut env, &failure_json(&e.to_string())),
    };
    let defaults = WriteDefaults {
        page_size: settings.documents_write_page_size.clone(),
        margin_points: settings.documents_write_margin_points,
        base_font_points: settings.documents_write_base_font_points,
    };
    let bytes =
        match pa_documents::write_pdf_with_log(&spec, &defaults, &|line| state::diag_log(line)) {
            Ok(bytes) => bytes,
            Err(e) => return string_to_jstring(&mut env, &failure_json(&e.to_string())),
        };
    let out_path = jstring_to_string(&mut env, &out_path);
    if let Err(e) = std::fs::write(&out_path, &bytes) {
        let reason = format!("The PDF could not be saved to {out_path}: {e}");
        state::diag_log(&format!("documents: write failed: {reason}"));
        return string_to_jstring(&mut env, &failure_json(&reason));
    }
    let answer = serde_json::json!({ "ok": true, "bytes": bytes.len() });
    string_to_jstring(&mut env, &answer.to_string())
}
