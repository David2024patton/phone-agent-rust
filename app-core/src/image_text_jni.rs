//! The image text `Core` JNI exports (KG28): thin
//! wires over pa-image-text (core/33-image-text).
//!
//! The recognizer seam is wired here, and only here:
//! the documents module's sceptre engine
//! (core/27-documents) is the one OCR engine in the
//! app, so the image text reads run through
//! `pa_documents::ocr_image` with the same models dir
//! and staging rule the documents wires use. No second
//! engine, no cloud OCR road.
//!
//! Privacy shape, stated once for the whole file:
//! recognized text is returned to the shell caller that
//! asked for it and to nobody else. Diag lines carry
//! pa-image-text's count-only notes; telemetry pulses
//! for this family are event names only, emitted by the
//! shell. No recognized text is logged here.

use std::path::{Path, PathBuf};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use pa_documents::OcrModels;
use pa_image_text::{ImageHost, ImageTextConfig, TextRecognizer};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// The image text slice of the live settings.
fn image_text_config() -> ImageTextConfig {
    let settings = state::settings_or_default();
    ImageTextConfig {
        enabled: settings.image_text_enabled,
        max_edge: settings.image_text_max_edge,
        cache_dir_name: settings.image_text_cache_dir_name.clone(),
    }
}

/// The file name one OCR model URL downloads to: the
/// last path segment of the URL. Mirrors the documents
/// wire's rule, since the settings name the same two
/// pinned files.
fn model_file_name(url: &str) -> String {
    let tail = url.rsplit('/').next().unwrap_or("");
    if tail.is_empty() {
        "model.onnx".to_owned()
    } else {
        tail.to_owned()
    }
}

/// The OCR models in one directory, when both files
/// the settings name are present there.
fn models_in_dir(dir: &Path, settings: &pa_config::Settings) -> Option<OcrModels> {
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
/// the shell owns. The process temp dir is not usable
/// on Android; the 0.36.10 proof drive settled this.
fn stage_dir(models_dir: &Path) -> PathBuf {
    let dir = models_dir.join("stage");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// The documents engine behind the recognizer seam,
/// resolved lazily: a cache hit never needs the
/// models, so the models are only looked for when a
/// read actually runs.
struct DocumentsRecognizer {
    models_dir: PathBuf,
}

impl TextRecognizer for DocumentsRecognizer {
    fn read(&self, image_bytes: &[u8]) -> Result<String, String> {
        let settings = state::settings_or_default();
        let Some(models) = models_in_dir(&self.models_dir, &settings) else {
            return Err(
                "The OCR models are not on this phone yet, so a picture cannot be read yet."
                    .to_owned(),
            );
        };
        let temp_path = stage_dir(&self.models_dir).join("image-text-ocr.img");
        pa_documents::ocr_image_with_log(image_bytes, &models, &temp_path, &|line| {
            state::diag_log(line)
        })
        .map_err(|e| e.to_string())
    }
}

/// The image host for the tool wire: images are plain
/// files inside one images directory, loaded by name.
struct DirImageHost {
    dir: PathBuf,
}

impl ImageHost for DirImageHost {
    fn images_dir(&self) -> PathBuf {
        self.dir.clone()
    }

    fn image_bytes(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.dir.join(name))
            .map_err(|_| "That image is not on this phone.".to_owned())
    }
}

/// One string field of an input document, or empty.
fn field_str(doc: &Value, name: &str) -> String {
    doc.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `nativeImageTextSettingsJson()`: the image text
/// settings the shell needs, as one JSON object: the
/// switch, the decode edge cap, and the cache folder
/// name.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeImageTextSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let config = image_text_config();
    let answer = json!({
        "enabled": config.enabled,
        "maxEdge": config.max_edge,
        "cacheDirName": config.cache_dir_name,
    });
    string_to_jstring(&mut env, &answer.to_string())
}

/// `nativeImageTextSaveSettingsJson(String json)`:
/// save the image text switch from one document:
/// {enabled}. Nothing else is accepted from this wire.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeImageTextSaveSettingsJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> jboolean {
    let text = jstring_to_string(&mut env, &doc_json);
    let doc: Value = match serde_json::from_str(&text) {
        Ok(doc) => doc,
        Err(_) => return JNI_FALSE,
    };
    let Some(enabled) = doc.get("enabled").and_then(Value::as_bool) else {
        return JNI_FALSE;
    };
    let saved = state::with_state(|state| {
        state.settings.image_text_enabled = enabled;
        state
            .settings
            .save(&state.files_dir.join("settings.json"))
            .is_ok()
    });
    match saved {
        Some(true) => {
            state::diag_log("image text: settings saved");
            JNI_TRUE
        }
        _ => {
            state::diag_log("image text: settings save failed");
            JNI_FALSE
        }
    }
}

/// `nativeImageTextReadJson(String docJson)`: read one
/// image's text on the device. Input:
/// {name, caption, imagePath, imagesDir, modelsDir}.
/// The cache beside the image answers first; on a miss
/// the documents OCR engine reads the file at
/// imagePath and the result is cached. Answers
/// {ok, text, block, cached, chars} or
/// {ok:false, reason}. The block is the model-facing
/// wording the substitution also uses, labeled by the
/// caption when one is given, else the file name.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeImageTextReadJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> JString<'local> {
    macro_rules! failure {
        ($reason:expr) => {
            string_to_jstring(
                &mut env,
                &json!({ "ok": false, "reason": $reason }).to_string(),
            )
        };
    }
    let text = jstring_to_string(&mut env, &doc_json);
    let doc: Value = match serde_json::from_str(&text) {
        Ok(doc) => doc,
        Err(_) => return failure!("The image read request could not be read."),
    };
    let config = image_text_config();
    if !config.enabled {
        state::diag_log(&pa_image_text::diag::refused_note(
            "the Read text in images switch is off",
        ));
        return failure!("Reading text in images is turned off in settings (image_text_enabled).");
    }
    let name = field_str(&doc, "name");
    let caption = field_str(&doc, "caption");
    let image_path = field_str(&doc, "imagePath");
    let images_dir = field_str(&doc, "imagesDir");
    let models_dir = field_str(&doc, "modelsDir");
    if name.is_empty() || image_path.is_empty() || images_dir.is_empty() {
        return failure!("The image read request is missing its image.");
    }
    let bytes = match std::fs::read(&image_path) {
        Ok(bytes) => bytes,
        Err(_) => return failure!("That image is not on this phone."),
    };
    let recognizer = DocumentsRecognizer {
        models_dir: PathBuf::from(models_dir),
    };
    let found = pa_image_text::text_for_image(
        Path::new(&images_dir),
        &config.cache_dir_name,
        &name,
        &bytes,
        &recognizer,
    );
    match found {
        Some(found) => {
            state::diag_log(&pa_image_text::diag::read_note(
                found.text.chars().count(),
                found.source == pa_image_text::TextSource::Cache,
            ));
            let label = pa_image_text::label_for(
                if caption.is_empty() {
                    None
                } else {
                    Some(caption.as_str())
                },
                &name,
            );
            let answer = json!({
                "ok": true,
                "text": found.text,
                "block": pa_image_text::block(label, &found.text),
                "cached": found.source == pa_image_text::TextSource::Cache,
                "chars": found.text.chars().count(),
            });
            string_to_jstring(&mut env, &answer.to_string())
        }
        None => failure!("The text in that image could not be read on this phone yet."),
    }
}

/// `nativeViewImageOcrJson(String docJson)`: the
/// view_image_ocr tool wire. Input:
/// {image, imagesDir, modelsDir}. Answers the tool
/// outcome as {ok, text, proof}: on success the text
/// is the image's block; refusals and errors carry
/// their plain sentence.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeViewImageOcrJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    doc_json: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &doc_json);
    let doc: Value = match serde_json::from_str(&text) {
        Ok(doc) => doc,
        Err(_) => {
            return string_to_jstring(
                &mut env,
                &json!({ "ok": false, "text": "The tool request could not be read.", "proof": "error" })
                    .to_string(),
            )
        }
    };
    let config = image_text_config();
    let host = DirImageHost {
        dir: PathBuf::from(field_str(&doc, "imagesDir")),
    };
    let recognizer = DocumentsRecognizer {
        models_dir: PathBuf::from(field_str(&doc, "modelsDir")),
    };
    let outcome = pa_image_text::run_view_image_ocr(
        &host,
        &recognizer,
        &config,
        &field_str(&doc, "image"),
        &|line| state::diag_log(line),
    );
    let answer = json!({
        "ok": !outcome.is_error,
        "text": outcome.text,
        "proof": outcome.proof,
    });
    string_to_jstring(&mut env, &answer.to_string())
}
