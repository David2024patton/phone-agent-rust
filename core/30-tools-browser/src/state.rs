//! The page state shapes: what the host reports after any
//! action, in the original's BrowserState shape. The Java
//! host produces this JSON from the committed document; the
//! runners render it for the model through `format`.
//!
//! The field names on the wire are the original's, so the
//! shell and this crate agree without a translation layer.

use serde::{Deserialize, Serialize};

/// One interactive element on the page, indexed by the DOM
/// script so browser_click and browser_type can name it by
/// its numeric id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrowserElement {
    /// The numeric id the DOM script assigned this pass.
    pub id: i64,
    /// The element's tag name, lower case.
    pub tag: String,
    /// The element's type attribute, when it carries one.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub element_type: Option<String>,
    /// The element's name attribute, when it carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The element's visible text, capped by the script.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The element's placeholder, when it carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The element's aria-label, when it carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aria_label: Option<String>,
    /// The element's role, when it carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The element's href, when it carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// True when the script judged the element visible.
    pub is_visible: bool,
    /// True when the script judged the element clickable.
    pub is_clickable: bool,
    /// True when the element is inside the viewport.
    pub in_viewport: bool,
    /// True when the element is disabled.
    pub disabled: bool,
}

impl Default for BrowserElement {
    fn default() -> Self {
        Self {
            id: 0,
            tag: String::new(),
            element_type: None,
            name: None,
            text: None,
            placeholder: None,
            aria_label: None,
            role: None,
            href: None,
            is_visible: true,
            is_clickable: true,
            in_viewport: true,
            disabled: false,
        }
    }
}

/// The whole page state after an action: where the browser
/// is, what is on the page, and what the host noticed while
/// getting there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrowserState {
    /// The committed document's URL.
    pub url: String,
    /// The document's title.
    pub title: String,
    /// The indexed interactive elements.
    pub interactive_elements: Vec<BrowserElement>,
    /// A bounded excerpt of the page's visible text.
    pub text_summary: String,
    /// A plain warning riding this state: a load error, a
    /// disabled control, a page still loading. None when
    /// nothing needs saying.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// How many console errors the host has on record.
    pub console_error_count: u32,
    /// The vertical scroll position, in page pixels.
    pub scroll_y: i64,
    /// Browser notices collected since the last state:
    /// dialogs handled, popups blocked.
    pub notices: Vec<String>,
    /// The surface visibility the page reported.
    pub visibility: String,
    /// True when the document reported focus.
    pub has_focus: bool,
    /// The document's own visibilityState.
    pub document_visibility: String,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            url: String::new(),
            title: String::new(),
            interactive_elements: Vec::new(),
            text_summary: String::new(),
            error: None,
            console_error_count: 0,
            scroll_y: 0,
            notices: Vec::new(),
            visibility: "unknown".to_owned(),
            has_focus: false,
            document_visibility: "unknown".to_owned(),
        }
    }
}

/// One console message the host captured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowserConsoleLog {
    /// The level word: ERROR, WARN, LOG, or DEBUG.
    pub level: String,
    /// The message text.
    pub message: String,
    /// The script source the message came from.
    pub source: String,
    /// The line in that source.
    pub line: i64,
    /// The page URL that produced it.
    pub url: String,
    /// When it arrived, in epoch milliseconds.
    pub timestamp: i64,
}

/// The outcome of one sandboxed eval, in the original's
/// BrowserEvalOutcome shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowserEvalOutcome {
    /// True when the code ran without throwing.
    pub ok: bool,
    /// The rendered result value, when it ran.
    pub value: Option<String>,
    /// The error sentence, when it threw.
    pub error: Option<String>,
    /// Browser notices collected during the call.
    #[serde(default)]
    pub notices: Vec<String>,
}

/// What a screenshot call saved, in the original's
/// BrowserScreenshotResult shape (its cache file is a
/// shell side fact and stays out of the wire shape).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserScreenshotResult {
    /// The file name the capture was saved under.
    pub filename: String,
    /// The workspace relative path of the capture.
    pub rel_path: String,
    /// The capture's size in bytes.
    pub size_bytes: u64,
    /// The capture's mime type.
    pub mime: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_parses_the_hosts_dom_script_json() {
        // The exact shape the DOM indexing script returns.
        let raw = r#"{
            "url": "https://example.com/",
            "title": "Example",
            "interactiveElements": [
                {"id": 1, "tag": "a", "type": null, "name": null,
                 "text": "More", "placeholder": null, "ariaLabel": null,
                 "role": null, "href": "/more", "isVisible": true,
                 "isClickable": true, "inViewport": true, "disabled": false}
            ],
            "textSummary": "Example Domain",
            "consoleErrorCount": 0,
            "scrollY": 12,
            "visibility": "visible",
            "documentVisibility": "visible",
            "hasFocus": true
        }"#;
        let state: BrowserState = serde_json::from_str(raw).expect("state parses");
        assert_eq!(state.url, "https://example.com/");
        assert_eq!(state.interactive_elements.len(), 1);
        assert_eq!(state.interactive_elements[0].href.as_deref(), Some("/more"));
        assert_eq!(state.scroll_y, 12);
        assert!(state.has_focus);
    }

    #[test]
    fn a_sparse_state_still_parses() {
        let state: BrowserState =
            serde_json::from_str(r#"{"url": "about:blank", "title": ""}"#).expect("sparse parses");
        assert_eq!(state.visibility, "unknown");
        assert!(state.interactive_elements.is_empty());
    }
}
