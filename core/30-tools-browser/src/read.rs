//! browser_read: render a URL in the browser, let
//! JavaScript run, and return the visible text with the
//! final URL and title. The composition is the original's
//! BrowserReadTool minus its research budget and page
//! cache, which belong to the research family, not this
//! one: navigate through the host (which fails honestly
//! when no page comes), then evaluate the readable-text
//! script in the rendered page.
//!
//! The screenshot modes ride the host's browser
//! screenshot operation after the text is read: the
//! result says plainly whether an image was attached, as
//! the original's does. A full_page request is served by
//! the viewport capture with a note, because the host
//! captures the offscreen viewport; see DRIFT-0.36.80.

use serde_json::Value;

use crate::config::BrowserConfig;
use crate::host::BrowserHost;
use crate::scripts::{image_scan_script, READ_TEXT_SCRIPT};
use crate::tools::{arg_bool, arg_i64, arg_str, BrowserToolOutcome};

/// One image the rendered page shows, from the scan.
struct PageImage {
    url: String,
    alt: String,
}

/// Runs browser_read.
pub fn run(
    config: &BrowserConfig,
    host: &dyn BrowserHost,
    arguments: &Value,
) -> BrowserToolOutcome {
    let Some(url) = arg_str(arguments, "url") else {
        return BrowserToolOutcome::refused("Missing required argument: url");
    };
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return BrowserToolOutcome::refused("Only http(s) URLs are supported.");
    }
    let max_chars = config.clamp_read_chars(
        arg_i64(arguments, "max_chars").and_then(|value| u32::try_from(value).ok()),
    ) as usize;
    let include_images = arg_bool(arguments, "images");
    let screenshot = arg_str(arguments, "screenshot").unwrap_or("none");
    if !matches!(screenshot, "none" | "viewport" | "full_page") {
        return BrowserToolOutcome::error("Use screenshot=none, viewport, or full_page.");
    }

    let state = match host.navigate(url, config) {
        Ok(state) => state,
        Err(error) => {
            return BrowserToolOutcome::error(format!("Browser read failed: {error}"));
        }
    };
    if let Some(error) = state.error.as_deref().filter(|error| !error.is_empty()) {
        return BrowserToolOutcome::error(format!(
            "Browser could not read {url}: {error}. This page was not counted as read."
        ));
    }

    let outcome = match host.eval_user(READ_TEXT_SCRIPT, config) {
        Ok(outcome) => outcome,
        Err(error) => {
            return BrowserToolOutcome::error(format!("Browser read failed: {error}"));
        }
    };
    let text = if outcome.ok {
        outcome
            .value
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| state.text_summary.clone())
    } else {
        state.text_summary.clone()
    };
    let text = text.trim();

    let images = if include_images {
        scan_images(config, host)
    } else {
        Vec::new()
    };
    let image_note = if !include_images {
        String::new()
    } else if images.is_empty() {
        "\n[no image urls found]".to_owned()
    } else {
        let mut note = String::new();
        for image in &images {
            note.push_str(&format!("\n- {} ({})", image.url, image.alt));
        }
        note
    };

    let capture_note = if screenshot == "none" {
        String::new()
    } else {
        match host.screenshot(config) {
            Ok(result) => format!(
                "\n[screenshot result; page text read successfully]\nScreenshot captured: {} ({} bytes). Saved to workspace.{}",
                result.rel_path,
                result.size_bytes,
                if screenshot == "full_page" {
                    " The capture is the rendered viewport; a full-page capture is not available from the offscreen host in this build."
                } else {
                    ""
                }
            ),
            Err(error) => format!(
                "\n[screenshot result; page text read successfully]\nThe page text was read but no screenshot was attached: {error}"
            ),
        }
    };

    let body: String = text.chars().take(max_chars).collect();
    let mut out = format!("URL: {}\nTitle: {}\n\n{}", state.url, state.title, body);
    if body.chars().count() < text.chars().count() {
        out.push_str(&format!("\n[truncated at {max_chars} chars]"));
    }
    out.push_str(&image_note);
    out.push_str(&capture_note);
    BrowserToolOutcome::ok(out)
}

/// Runs the image scan script and parses its JSON array
/// of {url, alt} objects, the original's scanImages rules:
/// http(s) only, deduplicated, capped by the setting.
fn scan_images(config: &BrowserConfig, host: &dyn BrowserHost) -> Vec<PageImage> {
    let Ok(outcome) = host.eval_user(&image_scan_script(config), config) else {
        return Vec::new();
    };
    let Some(raw) = outcome.value else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let Some(rows) = parsed.as_array() else {
        return Vec::new();
    };
    let mut images: Vec<PageImage> = Vec::new();
    for row in rows {
        let Some(image_url) = row.get("url").and_then(|value| value.as_str()) else {
            continue;
        };
        if !image_url.starts_with("http://") && !image_url.starts_with("https://") {
            continue;
        }
        if images.iter().any(|image| image.url == image_url) {
            continue;
        }
        images.push(PageImage {
            url: image_url.to_owned(),
            alt: row
                .get("alt")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .trim()
                .to_owned(),
        });
        if images.len() >= config.read_max_images as usize {
            break;
        }
    }
    images
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BrowserEvalOutcome;
    use crate::test_support::FakeHost;
    use serde_json::json;

    fn host_with_text(text: &str) -> FakeHost {
        let mut host = FakeHost::default();
        host.state.url = "https://example.com/".to_owned();
        host.state.title = "Example".to_owned();
        host.eval_outcome = Some(BrowserEvalOutcome {
            ok: true,
            value: Some(text.to_owned()),
            error: None,
            notices: Vec::new(),
        });
        host
    }

    #[test]
    fn a_non_http_url_is_refused() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "file:///etc/passwd"}),
        );
        assert_eq!(out.proof, "refused");
    }

    #[test]
    fn a_read_returns_the_rendered_text_with_url_and_title() {
        let host = host_with_text("Rendered body text");
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "https://example.com/"}),
        );
        assert!(!out.is_error);
        assert!(out
            .text
            .starts_with("URL: https://example.com/\nTitle: Example\n\nRendered body text"));
    }

    #[test]
    fn a_read_truncates_at_the_clamped_cap() {
        let host = host_with_text(&"x".repeat(5000));
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "https://example.com/", "max_chars": 1000}),
        );
        assert!(out.text.contains("[truncated at 1000 chars]"));
    }

    #[test]
    fn a_bad_screenshot_mode_is_an_error_before_any_host_call() {
        let host = FakeHost::default();
        let out = run(
            &BrowserConfig::default(),
            &host,
            &json!({"url": "https://example.com/", "screenshot": "whole"}),
        );
        assert!(out.is_error);
        assert!(host.calls.borrow().is_empty());
    }
}
