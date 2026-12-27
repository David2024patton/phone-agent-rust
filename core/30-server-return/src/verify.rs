//! Verification: whether a return package may settle.
//!
//! Every rule here reads its limits from the
//! `server_return_*` named settings in core/01-config,
//! carried in as a [`ReturnConfig`], so the rules can be
//! tested without a settings file (the house habit).
//! A package that fails any rule is refused whole, with
//! a machine reason name for diagnostics and a plain
//! words sentence for the user. Nothing is truncated,
//! repaired, or partially applied: a cut reply or a
//! half-checked artifact set settling as if whole would
//! be a lie in the thread.

use pa_config::Settings;

use crate::package::{sha256_hex, ReturnPackage, PACKAGE_VERSION, PLACEMENT_SERVER};

/// The return path's tunables, read from the
/// `server_return_*` settings.
#[derive(Debug, Clone, PartialEq)]
pub struct ReturnConfig {
    /// The master switch (`server_return_enabled`).
    pub enabled: bool,
    /// Largest accepted package, in wire bytes.
    pub max_package_bytes: u64,
    /// Largest artifact whose bytes may ride inline.
    pub max_inline_artifact_bytes: u64,
    /// Most artifacts one package may carry.
    pub max_artifacts: u32,
    /// Longest reply text, in chars.
    pub max_reply_chars: u32,
    /// Whether the appended message shows its placement.
    pub show_placement: bool,
}

impl ReturnConfig {
    /// Build the config from the app settings, the one
    /// place the `server_return_*` names are read.
    pub fn from_settings(s: &Settings) -> ReturnConfig {
        ReturnConfig {
            enabled: s.server_return_enabled,
            max_package_bytes: s.server_return_max_package_bytes,
            max_inline_artifact_bytes: s.server_return_max_inline_artifact_bytes,
            max_artifacts: s.server_return_max_artifacts,
            max_reply_chars: s.server_return_max_reply_chars,
            show_placement: s.server_return_show_placement,
        }
    }
}

/// Why a package was refused: a stable reason name for
/// diagnostics (names only, never content) and a plain
/// words sentence for the user.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// Machine reason name, for diag lines and pulses.
    pub reason_name: &'static str,
    /// Plain words sentence naming what went wrong.
    pub plain: String,
}

impl Refusal {
    fn new(reason_name: &'static str, plain: impl Into<String>) -> Refusal {
        Refusal {
            reason_name,
            plain: plain.into(),
        }
    }
}

/// A package that passed verification, with the counts
/// settlement and diagnostics need. The package itself
/// rides along untouched.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedPackage {
    /// The verified package.
    pub package: ReturnPackage,
    /// Artifact count.
    pub artifact_count: u32,
    /// Total artifact bytes, inline and referenced.
    pub artifact_bytes: u64,
    /// Reply length in chars.
    pub reply_chars: u32,
}

/// Verify one parsed package against the config.
/// `wire_bytes` is the length of the wire form the
/// package arrived in, measured by the caller before
/// parsing, so the size cap judges what actually
/// crossed the line.
pub fn verify(
    config: &ReturnConfig,
    package: &ReturnPackage,
    wire_bytes: u64,
) -> Result<VerifiedPackage, Refusal> {
    if !config.enabled {
        return Err(Refusal::new(
            "return_disabled",
            "The return path is switched off in Settings, so the result was not brought back.",
        ));
    }
    if package.version != PACKAGE_VERSION {
        return Err(Refusal::new(
            "package_version_unknown",
            format!(
                "The result came back in a package shape this app does not know (version {}), so it was not applied.",
                package.version
            ),
        ));
    }
    if wire_bytes > config.max_package_bytes {
        return Err(Refusal::new(
            "package_too_big",
            "The result package was too big to bring back whole, so none of it was applied.",
        ));
    }
    if package.run_id.trim().is_empty() {
        return Err(Refusal::new(
            "missing_run_id",
            "The result did not name the run it belongs to, so it was not applied.",
        ));
    }
    if package.thread_id.trim().is_empty() {
        return Err(Refusal::new(
            "missing_thread_id",
            "The result did not name the chat it belongs to, so it was not applied.",
        ));
    }
    if package.placement != PLACEMENT_SERVER {
        return Err(Refusal::new(
            "wrong_placement",
            "The result did not come from your computer's return door, so it was not applied.",
        ));
    }
    let reply_chars = package.reply_text.chars().count() as u32;
    if reply_chars > config.max_reply_chars {
        return Err(Refusal::new(
            "reply_too_long",
            "The reply was too long to bring back whole, so it was not applied rather than cut short.",
        ));
    }
    if package.artifacts.len() as u32 > config.max_artifacts {
        return Err(Refusal::new(
            "too_many_artifacts",
            "The run produced more files than one return can carry, so the result was not applied.",
        ));
    }
    let mut artifact_bytes: u64 = 0;
    for artifact in &package.artifacts {
        artifact_bytes = artifact_bytes.saturating_add(artifact.size_bytes);
        if let Some(encoded) = &artifact.bytes_b64 {
            // Inline bytes must decode, must match the
            // declared size, must fit the inline cap, and
            // must hash to the declared digest. Any miss
            // refuses the whole package: a checked-wrong
            // file settling quietly is the failure this
            // module exists to prevent.
            let bytes = crate::package::base64_decode(encoded).ok_or_else(|| {
                Refusal::new(
                    "artifact_encoding_bad",
                    format!(
                        "The file {} came back in a form that could not be read, so the result was not applied.",
                        artifact.name
                    ),
                )
            })?;
            if bytes.len() as u64 != artifact.size_bytes {
                return Err(Refusal::new(
                    "artifact_size_mismatch",
                    format!(
                        "The file {} did not match the size its return claimed, so the result was not applied.",
                        artifact.name
                    ),
                ));
            }
            if artifact.size_bytes > config.max_inline_artifact_bytes {
                return Err(Refusal::new(
                    "artifact_inline_too_big",
                    format!(
                        "The file {} is too big to travel inside a return package, so the result was not applied.",
                        artifact.name
                    ),
                ));
            }
            if sha256_hex(&bytes) != artifact.sha256_hex {
                return Err(Refusal::new(
                    "artifact_hash_mismatch",
                    format!(
                        "The file {} did not match the fingerprint its return claimed, so the result was not applied.",
                        artifact.name
                    ),
                ));
            }
        }
    }
    Ok(VerifiedPackage {
        artifact_count: package.artifacts.len() as u32,
        artifact_bytes,
        reply_chars,
        package: package.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::ArtifactRef;

    fn config() -> ReturnConfig {
        ReturnConfig {
            enabled: true,
            max_package_bytes: 8_388_608,
            max_inline_artifact_bytes: 1_048_576,
            max_artifacts: 64,
            max_reply_chars: 200_000,
            show_placement: true,
        }
    }

    fn package() -> ReturnPackage {
        let mut pkg = ReturnPackage::new("run-1", "thread-1", "AlphaSi", "done", 1);
        pkg.artifacts.push(ArtifactRef::from_bytes("a.txt", b"abc"));
        pkg
    }

    #[test]
    fn good_package_verifies_with_counts() {
        let pkg = package();
        let wire = pkg.to_wire();
        let verified = verify(&config(), &pkg, wire.len() as u64).expect("verifies");
        assert_eq!(verified.artifact_count, 1);
        assert_eq!(verified.artifact_bytes, 3);
        assert_eq!(verified.reply_chars, 4);
    }

    #[test]
    fn disabled_switch_refuses_by_name() {
        let mut c = config();
        c.enabled = false;
        let pkg = package();
        let err = verify(&c, &pkg, 10).unwrap_err();
        assert_eq!(err.reason_name, "return_disabled");
    }

    #[test]
    fn unknown_version_and_wrong_placement_refuse() {
        let mut pkg = package();
        pkg.version = 99;
        assert_eq!(
            verify(&config(), &pkg, 10).unwrap_err().reason_name,
            "package_version_unknown"
        );
        let mut pkg = package();
        pkg.placement = "cloud".to_owned();
        assert_eq!(
            verify(&config(), &pkg, 10).unwrap_err().reason_name,
            "wrong_placement"
        );
    }

    #[test]
    fn tampered_artifact_bytes_fail_the_hash_check() {
        let mut pkg = package();
        // Same size, different bytes: the hash is the tell.
        pkg.artifacts[0].bytes_b64 = Some(crate::package::base64_encode(b"xyz"));
        let err = verify(&config(), &pkg, 10).unwrap_err();
        assert_eq!(err.reason_name, "artifact_hash_mismatch");
        assert!(err.plain.contains("a.txt"));
    }

    #[test]
    fn oversize_inline_artifact_refuses() {
        let mut c = config();
        c.max_inline_artifact_bytes = 2;
        let err = verify(&c, &package(), 10).unwrap_err();
        assert_eq!(err.reason_name, "artifact_inline_too_big");
    }

    #[test]
    fn caps_refuse_by_name() {
        let pkg = package();
        let mut c = config();
        c.max_package_bytes = 1;
        assert_eq!(
            verify(&c, &pkg, 2).unwrap_err().reason_name,
            "package_too_big"
        );
        let mut c = config();
        c.max_reply_chars = 3;
        assert_eq!(
            verify(&c, &pkg, 10).unwrap_err().reason_name,
            "reply_too_long"
        );
        let mut c = config();
        c.max_artifacts = 0;
        assert_eq!(
            verify(&c, &pkg, 10).unwrap_err().reason_name,
            "too_many_artifacts"
        );
    }

    #[test]
    fn config_reads_the_named_settings() {
        let s = Settings {
            server_return_max_artifacts: 7,
            server_return_show_placement: false,
            ..Settings::default()
        };
        let c = ReturnConfig::from_settings(&s);
        assert_eq!(c.max_artifacts, 7);
        assert!(!c.show_placement);
        assert!(c.enabled);
    }
}
