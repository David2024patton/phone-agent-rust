//! The view_image_ocr tool: the MAPPING-LEDGER Part 3
//! Chat and assistant family names this capability as
//! a tool beside read_screen (Phase 8). The model
//! names an image the app holds (a chat attachment or
//! a saved capture) and gets back the text read from
//! it on the device, as the one block the substitution
//! also uses.
//!
//! The runner checks the switch first, in the shape of
//! the neighbouring families: off refuses with a plain
//! sentence and the host is never asked. Host failures
//! arrive as plain sentences and pass through as error
//! outcomes unchanged.

use serde_json::{json, Value};

use crate::cache::{text_for_image, TextSource};
use crate::config::ImageTextConfig;
use crate::diag;
use crate::engine::TextRecognizer;

/// The tool name the model calls.
pub const TOOL_NAME: &str = "view_image_ocr";
/// The tool family name the registry loads this crate
/// under.
pub const TOOL_FAMILY: &str = "image_text";

/// One tool in the family: the contract row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word.
    pub class: &'static str,
    /// One line plain description.
    pub description: &'static str,
}

/// Every tool in the family.
pub const TOOL_SPECS: &[ToolSpec] = &[ToolSpec {
    name: TOOL_NAME,
    title: "Read text in an image",
    class: "phone_read",
    description: "Read the text in an image on this phone, offline, and return it as text.",
}];

/// True when `name` is this family's tool.
pub fn is_image_text_tool(name: &str) -> bool {
    name == TOOL_NAME
}

/// What the shell hands the runner: where the images
/// live and how one image's bytes are loaded. The
/// original-file preference (full size over preview)
/// is the host's, exactly as in `crate::cache`.
pub trait ImageHost {
    /// The directory the images live in; the text cache
    /// sits beside them under the config's cache folder.
    fn images_dir(&self) -> std::path::PathBuf;
    /// Load one image's bytes by its plain file name.
    /// Failures are plain sentences.
    fn image_bytes(&self, name: &str) -> Result<Vec<u8>, String>;
}

/// The outcome of running the tool.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Outcome {
    /// Plain text the model can use.
    pub text: String,
    /// True when the call could not run or failed.
    pub is_error: bool,
    /// How the call ended: executed, refused, or error.
    pub proof: &'static str,
}

impl Outcome {
    /// A successful run.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            proof: "executed",
        }
    }

    /// A plain refusal: the call was not run.
    pub fn refused(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "refused",
        }
    }

    /// A failure while running.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            proof: "error",
        }
    }
}

/// Run view_image_ocr for one image name. `log`
/// receives the count-only diag line for the run.
pub fn run_view_image_ocr(
    host: &dyn ImageHost,
    recognizer: &dyn TextRecognizer,
    config: &ImageTextConfig,
    name: &str,
    log: &dyn Fn(&str),
) -> Outcome {
    if !config.enabled {
        log(&diag::refused_note("the Read text in images switch is off"));
        return Outcome::refused("Reading text in images is turned off, so this call was not run.");
    }
    if !crate::cache::is_plain_name(name) {
        return Outcome::error("Name one image file the app holds, by its file name.");
    }
    let bytes = match host.image_bytes(name) {
        Ok(bytes) => bytes,
        Err(text) => return Outcome::error(text),
    };
    match text_for_image(
        &host.images_dir(),
        &config.cache_dir_name,
        name,
        &bytes,
        recognizer,
    ) {
        Some(found) => {
            log(&diag::read_note(
                found.text.chars().count(),
                found.source == TextSource::Cache,
            ));
            Outcome::ok(crate::block::block(name, &found.text))
        }
        None => Outcome::error("The text in that image could not be read on this phone yet."),
    }
}

/// The OpenAI style tools array for this family: the
/// one tool when the switch is on, empty when off.
pub fn tool_definitions(config: &ImageTextConfig) -> Value {
    if !config.enabled {
        return json!([]);
    }
    json!([{
        "type": "function",
        "function": {
            "name": TOOL_NAME,
            "description": TOOL_SPECS[0].description,
            "parameters": {
                "type": "object",
                "properties": {
                    "image": {
                        "type": "string",
                        "description": "The file name of one image the app holds, for example a chat attachment or a saved screenshot."
                    }
                },
                "required": ["image"]
            }
        }
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::FixedRecognizer;
    use std::path::PathBuf;

    struct FakeHost {
        dir: PathBuf,
    }

    impl ImageHost for FakeHost {
        fn images_dir(&self) -> PathBuf {
            self.dir.clone()
        }
        fn image_bytes(&self, name: &str) -> Result<Vec<u8>, String> {
            if name == "door.jpg" {
                Ok(b"img".to_vec())
            } else {
                Err("That image is not on this phone.".to_owned())
            }
        }
    }

    fn temp_host(tag: &str) -> FakeHost {
        let dir =
            std::env::temp_dir().join(format!("pa-image-text-tools-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        FakeHost { dir }
    }

    #[test]
    fn definitions_follow_the_switch() {
        let defs = tool_definitions(&ImageTextConfig::default());
        assert_eq!(defs.as_array().map(|a| a.len()), Some(1));
        assert_eq!(defs[0]["function"]["name"], "view_image_ocr");
        let off = ImageTextConfig {
            enabled: false,
            ..ImageTextConfig::default()
        };
        assert_eq!(tool_definitions(&off), json!([]));
        assert!(is_image_text_tool("view_image_ocr"));
        assert!(!is_image_text_tool("screen_summary"));
    }

    #[test]
    fn the_tool_returns_the_block_and_caches() {
        let host = temp_host("run");
        let recognizer = FixedRecognizer {
            outcome: Ok("The door code is 4815.".to_owned()),
        };
        let lines: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
        let out = run_view_image_ocr(
            &host,
            &recognizer,
            &ImageTextConfig::default(),
            "door.jpg",
            &|line| lines.borrow_mut().push(line.to_owned()),
        );
        assert!(!out.is_error);
        assert_eq!(out.proof, "executed");
        assert!(out.text.contains("The door code is 4815."));
        let lines = lines.borrow();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("22 chars"), "{}", lines[0]);
        assert!(!lines[0].contains("4815"), "diag never carries text");
        let _ = std::fs::remove_dir_all(&host.dir);
    }

    #[test]
    fn switched_off_refuses_without_asking_the_host() {
        let host = temp_host("off");
        let recognizer = FixedRecognizer {
            outcome: Ok("x".to_owned()),
        };
        let off = ImageTextConfig {
            enabled: false,
            ..ImageTextConfig::default()
        };
        let out = run_view_image_ocr(&host, &recognizer, &off, "missing.jpg", &|_| {});
        assert_eq!(out.proof, "refused");
        assert!(out.text.contains("turned off"), "{}", out.text);
        let _ = std::fs::remove_dir_all(&host.dir);
    }

    #[test]
    fn bad_names_and_missing_images_are_plain_errors() {
        let host = temp_host("errors");
        let recognizer = FixedRecognizer {
            outcome: Ok("x".to_owned()),
        };
        let out = run_view_image_ocr(
            &host,
            &recognizer,
            &ImageTextConfig::default(),
            "../secret.jpg",
            &|_| {},
        );
        assert_eq!(out.proof, "error");
        let out = run_view_image_ocr(
            &host,
            &recognizer,
            &ImageTextConfig::default(),
            "missing.jpg",
            &|_| {},
        );
        assert_eq!(out.proof, "error");
        assert!(out.text.contains("not on this phone"), "{}", out.text);
        let _ = std::fs::remove_dir_all(&host.dir);
    }
}
