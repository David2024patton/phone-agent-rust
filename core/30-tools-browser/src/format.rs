//! Renders a BrowserState into the clear, structured text
//! the model reads, ported from the original's
//! formatBrowserState in BrowserTools.kt. The excerpt cap
//! is a named setting (browser_state_text_excerpt_chars),
//! not a literal here.

use crate::config::BrowserConfig;
use crate::state::BrowserState;

/// Formats the state into the model's page report: URL,
/// title, scroll, surface, any warning and notices, the
/// indexed interactive elements, and a text excerpt.
pub fn format_browser_state(config: &BrowserConfig, state: &BrowserState) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "URL: {}\n",
        if state.url.is_empty() {
            "(blank)"
        } else {
            &state.url
        }
    ));
    out.push_str(&format!(
        "Title: {}\n",
        if state.title.is_empty() {
            "(no title)"
        } else {
            &state.title
        }
    ));
    out.push_str(&format!("Scroll: y={}\n", state.scroll_y));
    out.push_str(&format!(
        "Surface: {}; focused: {}\n",
        state.visibility, state.has_focus
    ));
    if state.visibility == "hidden" {
        out.push_str("Hidden surface: tool scrolling uses instant behavior. Screenshots require opening the visible browser preview.\n");
    }
    if let Some(error) = state.error.as_deref().filter(|error| !error.is_empty()) {
        out.push_str(&format!("Warning: {error}\n"));
    }
    for notice in &state.notices {
        out.push_str(&format!("Browser notice: {notice}\n"));
    }

    if !state.interactive_elements.is_empty() {
        out.push_str(
            "\nInteractive Elements (use numeric id with browser_click or browser_type):\n",
        );
        for element in &state.interactive_elements {
            out.push_str(&format!("  [{}] <{}>", element.id, element.tag));
            if let Some(value) = element.element_type.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" type=\"{value}\""));
            }
            if let Some(value) = element.name.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" name=\"{value}\""));
            }
            if let Some(value) = element.placeholder.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" placeholder=\"{value}\""));
            }
            if let Some(value) = element.aria_label.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" aria-label=\"{value}\""));
            }
            if let Some(value) = element.role.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" role=\"{value}\""));
            }
            if let Some(value) = element.text.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" text=\"{}\"", value.replace('\n', " ")));
            }
            if let Some(value) = element.href.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!(" href=\"{value}\""));
            }
            if element.disabled {
                out.push_str(" [DISABLED]");
            }
            if !element.in_viewport {
                out.push_str(" [offscreen]");
            }
            out.push('\n');
        }
    } else {
        out.push_str("\nInteractive Elements: (none found)\n");
    }

    if !state.text_summary.is_empty() {
        let cap = config.state_text_excerpt_chars as usize;
        out.push_str("\nPage Text Excerpt:\n");
        if state.text_summary.chars().count() > cap {
            out.push_str(&state.text_summary.chars().take(cap).collect::<String>());
            out.push_str("\n... [truncated]");
        } else {
            out.push_str(&state.text_summary);
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BrowserElement;

    #[test]
    fn formats_the_originals_shape() {
        let config = BrowserConfig::default();
        let mut state = BrowserState {
            url: "https://example.com/".to_owned(),
            title: "Example".to_owned(),
            scroll_y: 40,
            visibility: "visible".to_owned(),
            has_focus: true,
            text_summary: "Hello page".to_owned(),
            ..BrowserState::default()
        };
        state.interactive_elements.push(BrowserElement {
            id: 2,
            tag: "button".to_owned(),
            text: Some("Go".to_owned()),
            disabled: true,
            in_viewport: false,
            ..BrowserElement::default()
        });
        let text = format_browser_state(&config, &state);
        assert!(text.starts_with("URL: https://example.com/\nTitle: Example\nScroll: y=40\n"));
        assert!(text.contains("[2] <button> text=\"Go\" [DISABLED] [offscreen]"));
        assert!(text.contains("Page Text Excerpt:\nHello page"));
    }

    #[test]
    fn a_blank_page_reports_blank_and_no_elements() {
        let config = BrowserConfig::default();
        let text = format_browser_state(&config, &BrowserState::default());
        assert!(text.contains("URL: (blank)"));
        assert!(text.contains("Title: (no title)"));
        assert!(text.contains("Interactive Elements: (none found)"));
    }
}
