//! The browser tools contract table: one entry per tool,
//! naming the tool, its plain title for the toggle sheet,
//! its class, its model facing description, and its one
//! line plain description for the toggle sheet. This table
//! is the single place the family is listed; every other
//! file reads it. The fifteen names and descriptions are
//! the original's (MAPPING-LEDGER Part 3, Browser), with
//! this app's own names where the original named itself.

/// The tool family name the registry loads this crate under.
pub const TOOL_FAMILY: &str = "browser";

/// One tool in the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ToolSpec {
    /// The tool name the model calls.
    pub name: &'static str,
    /// Plain title shown on the toggle sheet.
    pub title: &'static str,
    /// The tool class word: read_only or world_acting.
    pub class: &'static str,
    /// The description the model schema carries.
    pub description: &'static str,
    /// One line plain description for the toggle sheet.
    pub line: &'static str,
}

/// Every tool in the family, in toggle sheet order: the
/// original's order in BrowserTools.kt, with
/// browser_open_external last as in its own file.
pub const TOOL_SPECS: &[ToolSpec] = &[
    ToolSpec {
        name: "browser_navigate",
        title: "Browser navigate",
        class: "world_acting",
        description: "Navigate the in-app browser/WebView to a target URL, a localhost dev server (e.g. http://localhost:3000), or a workspace-relative local file (e.g. 'index.html', 'docs/about.html'). Local files are served under https://alpha83.workspace/ws/... via request interception, so relative links, form submits, assets, and back/forward history behave like a real site. Returns page title, URL, scroll position, text excerpt, and an indexed catalog of interactive elements ([id]) for clicking and typing. The call fails, rather than reporting the previous page, when the target produces no page at all (a download or attachment response, or a scheme the WebView refuses to render), and says so when a slow page has not finished loading yet.",
        line: "Open a page, dev server, or workspace file in the browser.",
    },
    ToolSpec {
        name: "browser_click",
        title: "Browser click",
        class: "world_acting",
        description: "Click an interactive element on the current browser page by its numeric id (from browser_navigate or browser_get_dom) or a CSS selector. Supply only one: when both are given the selector is used and the result says so, because an id is only valid for the page state it was indexed from. Automatically scrolls the element into view and returns the updated page state. Clicking a disabled element still dispatches the click (as a real user click would) but the result warns that nothing happened.",
        line: "Click an element on the browser page.",
    },
    ToolSpec {
        name: "browser_type",
        title: "Browser type",
        class: "world_acting",
        description: "Type text into an input, textarea, or contenteditable element by its numeric id or CSS selector. Supply only one: when both are given the selector is used and the result says so. Dispatches standard input and change events so JavaScript reactive forms update properly. Typing into a disabled field still dispatches the events but the result warns that nothing happened.",
        line: "Type text into a field on the browser page.",
    },
    ToolSpec {
        name: "browser_scroll",
        title: "Browser scroll",
        class: "world_acting",
        description: "Scroll the current page viewport in a specified direction (up, down, left, right) by a pixel amount. Returns the updated DOM state.",
        line: "Scroll the browser page.",
    },
    ToolSpec {
        name: "browser_get_dom",
        title: "Browser get DOM",
        class: "read_only",
        description: "Extract the current DOM state, visible text, and interactive elements ([id]) from the active page without re-navigating.",
        line: "Read the current page's elements and text.",
    },
    ToolSpec {
        name: "browser_read",
        title: "Browser read",
        class: "read_only",
        description: "Render a URL in the in-app browser, let JavaScript run, and return the visible text with the final URL and title. Use it when a plain fetch reports that a page requires JavaScript or returns almost no readable text. max_chars caps the returned text. Set images=true to collect the image URLs the rendered page actually shows, including lazy-loaded gallery images. These are assets, not screenshots of HTML/CSS mockups. Set screenshot=viewport or full_page to inspect the rendered page itself; the screenshot result explicitly reports whether an image was attached.",
        line: "Render a page and read its visible text.",
    },
    ToolSpec {
        name: "browser_eval",
        title: "Browser eval",
        class: "world_acting",
        description: "Evaluate JavaScript in the page context inside a sandboxed async function: `await` is allowed, the completion value (or an explicit `return`) is the result, and thrown errors are reported as tool failures. Each call is isolated; persist state via localStorage/sessionStorage, not globals.",
        line: "Run JavaScript in the browser page.",
    },
    ToolSpec {
        name: "browser_screenshot",
        title: "Browser screenshot",
        class: "read_only",
        description: "Capture a screenshot image of the current page/WebView viewport. The image is saved in the workspace and its path is reported. Works without any preview open, including while the app is in the background, because the WebView renders in its offscreen window. Waits for loaded fonts, images and finite animations first.",
        line: "Take a picture of the browser page.",
    },
    ToolSpec {
        name: "browser_get_logs",
        title: "Browser get logs",
        class: "read_only",
        description: "Retrieve recent browser console logs, warnings, and JavaScript runtime errors, each tagged with the page URL that produced it. Set clear=true to empty the buffer after reading.",
        line: "Read the browser console logs.",
    },
    ToolSpec {
        name: "browser_wait_for",
        title: "Browser wait for",
        class: "read_only",
        description: "Block until a condition holds on the current page: 'selector' (CSS selector exists and is visible), 'text' (string appears in body text), or 'url_contains' (URL substring). Use after clicks that trigger async re-renders or navigations instead of guessing.",
        line: "Wait for something to appear on the page.",
    },
    ToolSpec {
        name: "browser_back",
        title: "Browser back",
        class: "world_acting",
        description: "Go back one page in browser history. Preserves console logs and, for workspace pages, restores app state better than re-navigating.",
        line: "Go back one page in browser history.",
    },
    ToolSpec {
        name: "browser_forward",
        title: "Browser forward",
        class: "world_acting",
        description: "Go forward one page in browser history (after a browser_back).",
        line: "Go forward one page in browser history.",
    },
    ToolSpec {
        name: "browser_refresh",
        title: "Browser refresh",
        class: "world_acting",
        description: "Reload the current page in place. Unlike re-navigating, in-page state that the browser owns (history entry, scroll anchor) behaves like a normal reload, and console logs are preserved.",
        line: "Reload the current browser page.",
    },
    ToolSpec {
        name: "browser_get_url",
        title: "Browser get URL",
        class: "read_only",
        description: "Return just the current page URL and title, without re-reading the DOM. Cheap way to confirm where the browser ended up after a click or navigation.",
        line: "Read the current page URL and title.",
    },
    ToolSpec {
        name: "browser_open_external",
        title: "Browser open external",
        class: "world_acting",
        description: "Ask Android to open an http/https URL in the user's default browser (or its browser chooser). Works without shell, Shizuku or root. The result confirms the request was dispatched; browser loading is not verified.",
        line: "Open a URL in the phone's default browser.",
    },
];

/// True when `name` is one of this family's tools.
pub fn is_browser_tool(name: &str) -> bool {
    spec_for(name).is_some()
}

/// The spec for `name`, or None when it is not a browser
/// tool.
pub fn spec_for(name: &str) -> Option<&'static ToolSpec> {
    TOOL_SPECS.iter().find(|spec| spec.name == name)
}

/// The class default for a toggle: the safe read class
/// starts on, the world acting class starts off.
pub fn class_default_on(class: &str) -> bool {
    matches!(class, "read_only")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_family_is_the_originals_fifteen() {
        let names: Vec<&str> = TOOL_SPECS.iter().map(|spec| spec.name).collect();
        assert_eq!(
            names,
            [
                "browser_navigate",
                "browser_click",
                "browser_type",
                "browser_scroll",
                "browser_get_dom",
                "browser_read",
                "browser_eval",
                "browser_screenshot",
                "browser_get_logs",
                "browser_wait_for",
                "browser_back",
                "browser_forward",
                "browser_refresh",
                "browser_get_url",
                "browser_open_external",
            ]
        );
    }

    #[test]
    fn classes_match_the_originals_read_only_flags() {
        // The original marks navigate, click, type, scroll,
        // eval, back, forward, refresh, and open_external
        // as not read-only; the other six are read-only.
        for spec in TOOL_SPECS {
            let expect_read_only = matches!(
                spec.name,
                "browser_get_dom"
                    | "browser_read"
                    | "browser_screenshot"
                    | "browser_get_logs"
                    | "browser_wait_for"
                    | "browser_get_url"
            );
            assert_eq!(spec.class == "read_only", expect_read_only, "{}", spec.name);
            assert_eq!(
                class_default_on(spec.class),
                expect_read_only,
                "{}",
                spec.name
            );
        }
    }
}
