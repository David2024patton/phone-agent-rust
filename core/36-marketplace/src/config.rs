//! The marketplace configuration, built by the shell
//! from the named settings in core/01-config
//! (marketplace_catalog_url, marketplace_bundle_base_url,
//! marketplace_fetch_timeout_ms, marketplace_listing_cap,
//! marketplace_description_max_chars). This crate holds
//! no endpoint, cap, or timeout as a literal of its own
//! beyond the empty defaults a missing settings read
//! falls back to.

/// Where listings come from and how the surfaces behave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketplaceConfig {
    /// The catalog door: the URL a marketplace source
    /// serves its listings document from. Empty means no
    /// catalog is configured, and the surface says so in
    /// plain words instead of guessing a live catalog.
    pub catalog_url: String,
    /// Base that a listing's relative bundle path
    /// resolves against. Empty means relative bundle
    /// paths resolve beside the catalog URL.
    pub bundle_base_url: String,
    /// Fetch connect and read timeout, in milliseconds.
    pub fetch_timeout_ms: u64,
    /// Most listings one catalog document may carry onto
    /// the surface.
    pub listing_cap: usize,
    /// Longest listing description the surface shows.
    pub description_max_chars: usize,
}

impl Default for MarketplaceConfig {
    fn default() -> Self {
        MarketplaceConfig {
            catalog_url: String::new(),
            bundle_base_url: String::new(),
            fetch_timeout_ms: 20_000,
            listing_cap: 200,
            description_max_chars: 300,
        }
    }
}

impl MarketplaceConfig {
    /// Whether a catalog door is configured at all.
    pub fn configured(&self) -> bool {
        !self.catalog_url.trim().is_empty()
    }

    /// The absolute bundle URL for one listing: an
    /// absolute bundle path stands as it is, a relative
    /// one resolves against the bundle base, or beside
    /// the catalog URL when no base is named.
    pub fn bundle_url(&self, bundle_path: &str) -> String {
        let path = bundle_path.trim();
        if path.starts_with("http://") || path.starts_with("https://") {
            return path.to_owned();
        }
        let base = if !self.bundle_base_url.trim().is_empty() {
            self.bundle_base_url.trim().to_owned()
        } else {
            match self.catalog_url.rfind('/') {
                Some(at) => self.catalog_url[..=at].to_owned(),
                None => String::new(),
            }
        };
        if base.is_empty() {
            return path.to_owned();
        }
        format!("{}{}", base, path.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unconfigured_by_default() {
        assert!(!MarketplaceConfig::default().configured());
    }

    #[test]
    fn relative_bundle_resolves_beside_catalog() {
        let cfg = MarketplaceConfig {
            catalog_url: "http://127.0.0.1:8901/catalog.json".to_owned(),
            ..MarketplaceConfig::default()
        };
        assert_eq!(
            cfg.bundle_url("skills/echo/SKILL.md"),
            "http://127.0.0.1:8901/skills/echo/SKILL.md"
        );
        assert_eq!(
            cfg.bundle_url("https://example.com/x.md"),
            "https://example.com/x.md"
        );
    }
}
