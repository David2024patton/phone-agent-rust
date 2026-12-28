//! The settle decision logic, ported from the original's
//! PageLoadTracker companion: separating "a navigation
//! began" from "its document committed and finished
//! loading".
//!
//! Every mutating action used to answer "is the new page
//! there yet?" from WebView.url plus fixed delays.
//! WebView.url goes provisional the moment a navigation
//! STARTS, so a slow endpoint looked like a finished load:
//! the original's on-device QA pointed browser_navigate
//! at a 6s endpoint, got the previous document's URL and
//! DOM back in 0.9s, and only the server log showed the
//! navigation had really happened. The generation counter
//! separates the two facts an action needs. The shell
//! host keeps the live counter fed by its WebView client
//! callbacks; this module is the decision half, tested
//! without a WebView.

/// The page's own view of its document, read from inside
/// the page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DocumentProbe {
    /// The document's own location.href.
    pub url: Option<String>,
    /// True when readyState reports complete.
    pub ready: bool,
}

/// Everything the settle decision needs, so it can be
/// tested as pure logic.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadSnapshot {
    /// How many main-frame navigations have started.
    pub generation: i64,
    /// The newest generation known finished.
    pub finished_generation: i64,
    /// True while a load is in flight.
    pub loading: bool,
    /// The URL of the last committed document.
    pub committed_url: Option<String>,
    /// The in-page document URL, when a probe was read.
    pub document_url: Option<String>,
    /// True when the probed document reports complete.
    pub document_ready: bool,
    /// The last main-frame load error, when one happened.
    pub error: Option<String>,
}

/// True when the action's navigation actually began. The
/// client callback is the fast signal; a committed
/// document that differs from the one the action started
/// on covers a WebView whose client is not ours.
pub fn did_start(
    snapshot: &LoadSnapshot,
    generation_before: i64,
    url_before: Option<&str>,
) -> bool {
    snapshot.generation > generation_before || document_changed(snapshot, url_before)
}

/// True when the document the action triggered is on
/// screen and done loading. A committed-then-finished
/// callback is authoritative. The in-page fallback
/// requires a DIFFERENT document that reports readyState
/// complete: while a page is still loading the previous
/// document keeps reporting its own href, which is
/// exactly the stale state that used to be published as
/// a successful navigation.
pub fn is_settled(
    snapshot: &LoadSnapshot,
    generation_before: i64,
    url_before: Option<&str>,
) -> bool {
    if snapshot.finished_generation > generation_before {
        return true;
    }
    if snapshot.document_url.is_none() || !snapshot.document_ready {
        return false;
    }
    url_before.is_none() || document_changed(snapshot, url_before)
}

fn document_changed(snapshot: &LoadSnapshot, url_before: Option<&str>) -> bool {
    match (url_before, &snapshot.document_url) {
        (Some(before), Some(document)) => document != before,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(generation: i64, finished: i64, doc: Option<&str>, ready: bool) -> LoadSnapshot {
        LoadSnapshot {
            generation,
            finished_generation: finished,
            loading: generation > finished,
            committed_url: doc.map(str::to_owned),
            document_url: doc.map(str::to_owned),
            document_ready: ready,
            error: None,
        }
    }

    #[test]
    fn a_generation_bump_means_the_navigation_started() {
        let snap = snapshot(2, 1, Some("https://x/a"), true);
        assert!(did_start(&snap, 1, Some("https://x/a")));
        assert!(!did_start(&snap, 2, Some("https://x/a")));
    }

    #[test]
    fn a_finished_generation_settles() {
        let snap = snapshot(2, 2, Some("https://x/b"), false);
        assert!(is_settled(&snap, 1, Some("https://x/a")));
    }

    #[test]
    fn the_previous_document_reporting_ready_does_not_settle() {
        // The slow-endpoint trap: the old document is
        // complete and still on screen while the new one
        // loads. That must not read as settled.
        let snap = snapshot(1, 1, Some("https://x/a"), true);
        assert!(!is_settled(&snap, 1, Some("https://x/a")));
    }

    #[test]
    fn a_new_ready_document_settles_without_the_callback() {
        let snap = snapshot(1, 1, Some("https://x/b"), true);
        assert!(is_settled(&snap, 1, Some("https://x/a")));
    }
}
