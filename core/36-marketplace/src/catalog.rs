//! Parsing, searching, and installed matching for a
//! catalog document, ported from the original's
//! PluginCatalog: entries are built from the sections
//! a source serves, a listing is installed when an
//! install record carries its identity, and search
//! matches name, description, category, and publisher.

use serde::Serialize;

use crate::model::{InstallRecord, Listing};
use crate::MarketplaceConfig;

/// One listing as the surface shows it, with its
/// installed state resolved against the records.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CatalogEntry {
    pub listing: Listing,
    pub installed: bool,
    /// The installed version, when installed.
    pub installed_version: String,
}

/// Parse a catalog document: a JSON array of listings,
/// or an object holding a `listings` array (the shape a
/// marketplace.json style document uses). Entries with
/// no usable name are skipped, the count is capped by
/// the named setting, and descriptions are cut to the
/// named cap. Err carries the plain malformed words.
pub fn parse_catalog(text: &str, config: &MarketplaceConfig) -> Result<Vec<Listing>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| crate::model::CATALOG_MALFORMED_LINE.to_owned())?;
    let array = match &value {
        serde_json::Value::Array(items) => items.clone(),
        serde_json::Value::Object(map) => map
            .get("listings")
            .or_else(|| map.get("plugins"))
            .and_then(|v| v.as_array().cloned())
            .ok_or_else(|| crate::model::CATALOG_MALFORMED_LINE.to_owned())?,
        _ => return Err(crate::model::CATALOG_MALFORMED_LINE.to_owned()),
    };
    let mut out: Vec<Listing> = Vec::new();
    for item in array {
        let Ok(mut listing) = serde_json::from_value::<Listing>(item) else {
            continue;
        };
        listing.name = listing.name.trim().to_owned();
        if listing.name.is_empty() {
            continue;
        }
        if listing.description.chars().count() > config.description_max_chars {
            listing.description = listing
                .description
                .chars()
                .take(config.description_max_chars)
                .collect();
        }
        out.push(listing);
        if out.len() >= config.listing_cap {
            break;
        }
    }
    Ok(out)
}

/// The listings matching a search query: an empty query
/// keeps every listing; otherwise the query must appear
/// in the name, description, category, or publisher,
/// case-insensitive, the original's Discover search.
pub fn search(listings: &[Listing], query: &str) -> Vec<Listing> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return listings.to_vec();
    }
    listings
        .iter()
        .filter(|l| {
            l.name.to_ascii_lowercase().contains(&q)
                || l.description.to_ascii_lowercase().contains(&q)
                || l.category.to_ascii_lowercase().contains(&q)
                || l.publisher.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

/// Pair listings with the install records: a listing
/// reads as installed when a record carries its
/// identity, the original's installedFor rule.
pub fn entries_with_state(listings: &[Listing], records: &[InstallRecord]) -> Vec<CatalogEntry> {
    listings
        .iter()
        .map(|listing| {
            let record = records.iter().find(|r| r.identity == listing.identity());
            CatalogEntry {
                listing: listing.clone(),
                installed: record.is_some(),
                installed_version: record.map(|r| r.version.clone()).unwrap_or_default(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> MarketplaceConfig {
        MarketplaceConfig::default()
    }

    const DOC: &str = r#"[
      {"name":"echo-helper","description":"Echoes text back.","version":"1.0.0","source":"Stub","publisher":"Tester","kind":"skill","category":"tools","bundle":"skills/echo/SKILL.md","contains":["echo-helper"]},
      {"name":"note-taker","description":"Takes notes.","version":"0.2.0","source":"Stub","publisher":"Tester","kind":"skill","category":"notes","bundle":"skills/notes/SKILL.md","contains":["note-taker"]},
      {"name":"","description":"skipped"}
    ]"#;

    #[test]
    fn parses_and_skips_nameless() {
        let listings = parse_catalog(DOC, &cfg()).expect("parse");
        assert_eq!(listings.len(), 2);
        assert_eq!(listings[0].name, "echo-helper");
    }

    #[test]
    fn malformed_document_refused_in_plain_words() {
        assert_eq!(
            parse_catalog("not json", &cfg()).unwrap_err(),
            crate::model::CATALOG_MALFORMED_LINE
        );
        assert_eq!(
            parse_catalog("{\"other\":[]}", &cfg()).unwrap_err(),
            crate::model::CATALOG_MALFORMED_LINE
        );
    }

    #[test]
    fn object_shape_with_listings_key_parses() {
        let listings = parse_catalog("{\"listings\":[{\"name\":\"a\"}]}", &cfg()).expect("parse");
        assert_eq!(listings.len(), 1);
    }

    #[test]
    fn search_matches_name_and_publisher() {
        let listings = parse_catalog(DOC, &cfg()).expect("parse");
        assert_eq!(search(&listings, "echo").len(), 1);
        assert_eq!(search(&listings, "tester").len(), 2);
        assert_eq!(search(&listings, "").len(), 2);
        assert_eq!(search(&listings, "zzz").len(), 0);
    }

    #[test]
    fn installed_state_follows_identity() {
        let listings = parse_catalog(DOC, &cfg()).expect("parse");
        let records = vec![InstallRecord::for_listing(
            &listings[0],
            "http://x/c.json",
            7,
        )];
        let entries = entries_with_state(&listings, &records);
        assert!(entries[0].installed);
        assert_eq!(entries[0].installed_version, "1.0.0");
        assert!(!entries[1].installed);
    }
}
