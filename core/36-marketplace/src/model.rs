//! One marketplace listing and one install record, the
//! shapes the surfaces show, ported from the original's
//! PluginListing and InstalledPlugin and cut to what
//! our one skill store can land honestly.

use serde::{Deserialize, Serialize};

/// What a listing installs. `skill` listings land
/// through the skill store today. `plugin` listings
/// land only when their bundle is one skill (the
/// install check decides); multi-component bundles are
/// listed with their contents named and refused in
/// plain words, because ours has no plugin runtime
/// store to land hooks, servers, or agents in yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingKind {
    Skill,
    Plugin,
}

impl ListingKind {
    pub fn parse(word: &str) -> ListingKind {
        match word.trim().to_ascii_lowercase().as_str() {
            "plugin" => ListingKind::Plugin,
            _ => ListingKind::Skill,
        }
    }
    pub fn word(&self) -> &'static str {
        match self {
            ListingKind::Skill => "skill",
            ListingKind::Plugin => "plugin",
        }
    }
}

/// One installable listing, the original's PluginListing
/// shape: name, description, version, where it comes
/// from, who published it, and what it contains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    /// The catalog that listed it, shown as its source.
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub category: String,
    /// Where the bundle lives: a path relative to the
    /// catalog door, or an absolute URL.
    #[serde(default)]
    pub bundle: String,
    /// The component names the bundle carries, as the
    /// catalog declares them: shown on the detail view
    /// so the owner sees what an install contains.
    #[serde(default)]
    pub contains: Vec<String>,
}

fn default_kind() -> String {
    "skill".to_owned()
}

impl Listing {
    pub fn kind(&self) -> ListingKind {
        ListingKind::parse(&self.kind)
    }

    /// The origin identity a listing and an install
    /// record are matched by, the original's
    /// PluginCatalog.identity shape: source plus name,
    /// both lowered, so the same listing from the same
    /// catalog always matches its own install record.
    pub fn identity(&self) -> String {
        format!(
            "{}:{}",
            self.source.trim().to_ascii_lowercase(),
            self.name.trim().to_ascii_lowercase()
        )
    }
}

/// One installed listing's record, kept in the
/// marketplace installs file beside the pins file: the
/// original's InstalledPlugin cut to our store. The
/// skill itself lives in the one skill store under its
/// name, pinned by name plus source; this record is
/// what makes a listing read as installed and what
/// removal uses to find its way back out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRecord {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub source: String,
    /// The listing identity at install time.
    pub identity: String,
    /// The catalog door the listing came from.
    #[serde(default)]
    pub catalog_url: String,
    /// Epoch milliseconds when the install landed.
    pub installed_at: i64,
}

impl InstallRecord {
    pub fn for_listing(listing: &Listing, catalog_url: &str, installed_at: i64) -> InstallRecord {
        InstallRecord {
            name: listing.name.clone(),
            version: listing.version.clone(),
            source: listing.source.clone(),
            identity: listing.identity(),
            catalog_url: catalog_url.to_owned(),
            installed_at,
        }
    }
}

/// The plain words the surface shows when the catalog
/// door is not configured.
pub const NO_CATALOG_LINE: &str =
    "No marketplace catalog is configured yet. Set the catalog address in the app settings file, then reopen this screen.";
/// The plain words for a catalog that cannot be read.
pub const CATALOG_UNREACHABLE_LINE: &str =
    "The marketplace catalog could not be reached. Check the connection and the catalog address, then try again.";
/// The plain words for a catalog document that is not
/// a listings document.
pub const CATALOG_MALFORMED_LINE: &str =
    "That catalog did not list anything readable. Nothing was installed.";
/// The plain words for an install that could not land.
pub const INSTALL_REFUSED_LINE: &str = "That install could not be completed. Nothing was changed.";
