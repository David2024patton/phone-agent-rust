//! Parsing the self-update feed for `Core.nativeFetchUpdateInfo`.
//!
//! The feed is the `version.json` served from David's own
//! server door: `versionName`, `versionCode`, `apkUrl`, `bytes`,
//! `notes`, `releaseUrl` (the release page the update pop-up
//! links to, added in 0.36.38 for NG36), and `sha256` (the APK's
//! SHA-256 fingerprint, which
//! the shell checks the downloaded file against before installing).
//! The Java shell gets back a normalized object: `available` (the
//! feed's version code is newer than the caller's), `versionName`,
//! `versionCode`, `apkUrl`, `bytes`, `notes` (the release
//! notes the launch pop-up shows), `releaseUrl`, and `sha256`.
//! Missing or
//! mistyped fields fall back to empty or zero, matching the Java
//! `optString` / `optLong` behavior in `Updater`.

use serde_json::{json, Value};

/// Normalize one feed body into the update-info JSON string.
pub fn update_info_json(feed_body: &str, current_version_code: i32) -> String {
    let feed: Value = serde_json::from_str(feed_body).unwrap_or(Value::Null);
    let version_name = feed
        .get("versionName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let version_code = feed.get("versionCode").and_then(Value::as_i64).unwrap_or(0);
    let apk_url = feed
        .get("apkUrl")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let bytes = feed.get("bytes").and_then(Value::as_u64).unwrap_or(0);
    let notes = feed
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let release_url = feed
        .get("releaseUrl")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let sha256 = feed
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    json!({
        "available": version_code > i64::from(current_version_code),
        "versionName": version_name,
        "versionCode": version_code,
        "apkUrl": apk_url,
        "bytes": bytes,
        "notes": notes,
        "releaseUrl": release_url,
        "sha256": sha256,
    })
    .to_string()
}

/// The error shape the Java shell checks first: `{"error": ..}`.
pub fn error_json(message: &str) -> String {
    json!({ "error": message }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"{"versionName":"0.7.0","versionCode":12,"apkUrl":"https://example.test/app.apk","bytes":123456,"notes":"What changed in this one."}"#;

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).expect("update info output is valid JSON")
    }

    #[test]
    fn newer_feed_is_available() {
        let out = parse(&update_info_json(FEED, 11));
        assert_eq!(out["available"], true);
        assert_eq!(out["versionName"], "0.7.0");
        assert_eq!(out["versionCode"], 12);
        assert_eq!(out["apkUrl"], "https://example.test/app.apk");
        assert_eq!(out["bytes"], 123456);
        assert_eq!(out["notes"], "What changed in this one.");
    }

    #[test]
    fn same_or_older_feed_is_not_available() {
        assert_eq!(parse(&update_info_json(FEED, 12))["available"], false);
        assert_eq!(parse(&update_info_json(FEED, 13))["available"], false);
    }

    #[test]
    fn bad_feed_json_gives_defaults_not_available() {
        let out = parse(&update_info_json("not json", 1));
        assert_eq!(out["available"], false);
        assert_eq!(out["versionName"], "");
        assert_eq!(out["versionCode"], 0);
        assert_eq!(out["apkUrl"], "");
        assert_eq!(out["bytes"], 0);
        assert_eq!(out["notes"], "");
    }

    #[test]
    fn feed_sha256_carries_through() {
        let feed = r#"{"versionName":"0.36.5","versionCode":49,"apkUrl":"https://example.test/app.apk","bytes":999,"notes":"n","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}"#;
        let out = parse(&update_info_json(feed, 48));
        assert_eq!(
            out["sha256"],
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
    }

    #[test]
    fn feed_release_url_carries_through() {
        let feed = r#"{"versionName":"0.36.38","versionCode":82,"apkUrl":"https://example.test/app.apk","bytes":999,"notes":"n","releaseUrl":"https://example.test/releases/0.36.38"}"#;
        let out = parse(&update_info_json(feed, 81));
        assert_eq!(out["releaseUrl"], "https://example.test/releases/0.36.38");
    }

    #[test]
    fn feed_without_release_url_yields_empty_string() {
        let out = parse(&update_info_json(FEED, 11));
        assert_eq!(out["releaseUrl"], "");
    }

    #[test]
    fn feed_without_sha256_yields_empty_string() {
        let out = parse(&update_info_json(FEED, 11));
        assert_eq!(out["sha256"], "");
    }

    #[test]
    fn error_json_carries_the_message() {
        let out = parse(&error_json("HTTP 404"));
        assert_eq!(out["error"], "HTTP 404");
    }
}
