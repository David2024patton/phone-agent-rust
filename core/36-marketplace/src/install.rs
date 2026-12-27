//! The install check that runs before any bundle is
//! fetched or landed, ported from the original's
//! PluginManifest.inspect gate: a listing must name a
//! bundle, the bundle path must stay a plain relative
//! path or an http(s) URL, and a bundle whose declared
//! contents are not skills ours can land is refused in
//! plain words before anything is downloaded.
//!
//! Landing itself is the caller's job through the one
//! skill store (pa-skills manage::save_user, then the
//! pin, then the install record). This file only
//! decides, so the decision is testable without a
//! device, and every refusal carries the same plain
//! reason the surface shows and the diag channel gets.

use crate::model::{Listing, ListingKind};

/// Why an install was refused, in the plain words the
/// surface shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallRefusal {
    pub reason: String,
}

/// Components a bundle may declare and still land
/// through the skill store: the skill itself. Anything
/// else (an MCP server, a hook, an agent) has no store
/// to land in yet, so the whole install is refused
/// rather than half landed.
fn is_skill_component(listing: &Listing, component: &str) -> bool {
    let c = component.trim().to_ascii_lowercase();
    c == listing.name.trim().to_ascii_lowercase() || c.starts_with("skill")
}

/// Decide whether a listing may be installed through
/// the one skill store road.
pub fn check_installable(listing: &Listing) -> Result<(), InstallRefusal> {
    let refuse = |reason: String| Err(InstallRefusal { reason });
    if listing.name.trim().is_empty() {
        return refuse("That listing has no name. Nothing was installed.".to_owned());
    }
    let bundle = listing.bundle.trim();
    if bundle.is_empty() {
        return refuse(format!(
            "The listing for {} names no bundle to install. Nothing was installed.",
            listing.name
        ));
    }
    let path_like = !bundle.starts_with("http://") && !bundle.starts_with("https://");
    if path_like
        && (bundle.starts_with('/')
            || bundle.contains('\\')
            || bundle.split('/').any(|part| part == ".."))
    {
        return refuse(format!(
            "The bundle path for {} leaves the catalog. Nothing was installed.",
            listing.name
        ));
    }
    if listing.kind() == ListingKind::Plugin {
        let foreign: Vec<&String> = listing
            .contains
            .iter()
            .filter(|c| !is_skill_component(listing, c))
            .collect();
        if !foreign.is_empty() {
            return refuse(format!(
                "{} also carries {}, which this build cannot install yet. Nothing was installed.",
                listing.name,
                foreign
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Listing;

    fn listing() -> Listing {
        Listing {
            name: "echo-helper".to_owned(),
            description: String::new(),
            version: "1.0.0".to_owned(),
            source: "Stub".to_owned(),
            publisher: String::new(),
            kind: "skill".to_owned(),
            category: String::new(),
            bundle: "skills/echo/SKILL.md".to_owned(),
            contains: vec!["echo-helper".to_owned()],
        }
    }

    #[test]
    fn plain_skill_listing_installs() {
        assert!(check_installable(&listing()).is_ok());
    }

    #[test]
    fn missing_bundle_refused() {
        let mut l = listing();
        l.bundle = String::new();
        assert!(check_installable(&l)
            .unwrap_err()
            .reason
            .contains("no bundle"));
    }

    #[test]
    fn escaping_bundle_refused() {
        let mut l = listing();
        l.bundle = "../outside/SKILL.md".to_owned();
        assert!(check_installable(&l)
            .unwrap_err()
            .reason
            .contains("leaves the catalog"));
    }

    #[test]
    fn plugin_with_foreign_contents_refused() {
        let mut l = listing();
        l.kind = "plugin".to_owned();
        l.contains = vec!["echo-helper".to_owned(), "mcp: files".to_owned()];
        let err = check_installable(&l).unwrap_err();
        assert!(err.reason.contains("cannot install yet"));
    }
}
