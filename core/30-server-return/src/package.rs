//! The return package: the named, versioned structure a
//! run on the user's computer sends back to the phone.
//!
//! It is the companion to step 2's handoff context
//! package: that package carries the job out, this one
//! carries the result home. The fields are the whole
//! contract between the two machines, and the version
//! field is how the contract grows: a phone that meets a
//! version it does not know refuses the package with its
//! reason rather than guessing at its shape.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The return package version this build writes and
/// accepts. Bump on any field change; older phones refuse
/// a newer version in plain words (see `verify`).
pub const PACKAGE_VERSION: u32 = 1;

/// The placement marker every returned turn carries: the
/// turn was thought on the user's server, not on the
/// phone and not at a vendor. It rides the package, the
/// appended message (when the placement setting shows
/// it), and every diag and pulse line for the return.
pub const PLACEMENT_SERVER: &str = "server";

/// One tool call's outcome as the server run recorded it:
/// the tool's name, whether it did its job, and a short
/// outcome line in the run's own words. Outcomes ride the
/// package so the phone thread can show the same tool
/// cards a local run shows; they never ride diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolOutcome {
    /// The tool's registered name.
    pub name: String,
    /// Whether the call did what it was asked to do.
    pub ok: bool,
    /// Short outcome line (a result summary, an error
    /// line), never a full payload.
    pub detail: String,
}

/// One artifact a server run produced, by reference: its
/// name, its size in bytes, and the SHA-256 of its bytes.
/// The bytes themselves ride inside the package only when
/// they fit the named inline cap (`bytes_b64` present);
/// a larger artifact is a reference only, and the phone
/// fetches it through the server door or reports it
/// missing. The hash is the proof either way: bytes that
/// do not hash to this value are refused at verification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtifactRef {
    /// File name, no folders: the name the artifact is
    /// saved and shown under on the phone.
    pub name: String,
    /// Size of the artifact's bytes.
    pub size_bytes: u64,
    /// Lowercase hex SHA-256 of the artifact's bytes.
    pub sha256_hex: String,
    /// The bytes, base64 encoded, when they ride inside
    /// the package; `None` for a reference-only artifact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_b64: Option<String>,
}

impl ArtifactRef {
    /// Build a reference from the artifact's bytes,
    /// inlining them. The caller drops the inline bytes
    /// (keeping name, size, and hash) when they pass the
    /// named inline cap; `verify` enforces the cap either
    /// way, so a package that inlines too much is refused,
    /// never silently trimmed.
    pub fn from_bytes(name: &str, bytes: &[u8]) -> ArtifactRef {
        ArtifactRef {
            name: name.to_owned(),
            size_bytes: bytes.len() as u64,
            sha256_hex: sha256_hex(bytes),
            bytes_b64: Some(base64_encode(bytes)),
        }
    }

    /// The same reference with the inline bytes dropped:
    /// name, size, and hash stay, so the phone can still
    /// name the artifact and check any later fetch.
    pub fn reference_only(&self) -> ArtifactRef {
        ArtifactRef {
            name: self.name.clone(),
            size_bytes: self.size_bytes,
            sha256_hex: self.sha256_hex.clone(),
            bytes_b64: None,
        }
    }

    /// The inline bytes decoded, when present and well
    /// formed. `None` for a reference-only artifact or a
    /// malformed encoding (verification refuses the
    /// malformed case before settlement reads bytes).
    pub fn inline_bytes(&self) -> Option<Vec<u8>> {
        self.bytes_b64.as_deref().and_then(base64_decode)
    }
}

/// The return package, version [`PACKAGE_VERSION`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReturnPackage {
    /// Package shape version.
    pub version: u32,
    /// The run this package settles. Settlement is
    /// idempotent per run id: a re-delivered package for
    /// an already settled run is recognized and not
    /// appended twice.
    pub run_id: String,
    /// The phone thread that started the job. The return
    /// lands in this thread and no other; a thread that
    /// no longer exists settles as a recorded outcome.
    pub thread_id: String,
    /// Placement marker: [`PLACEMENT_SERVER`] for a run
    /// the user's computer thought. Any other value is
    /// refused at verification, because this door is the
    /// server return door and nothing else.
    pub placement: String,
    /// The model that produced the reply, named exactly
    /// as the server door reported it. The appended
    /// message carries this name: a reply names the brain
    /// that actually produced it, the tree's truthfulness
    /// pattern.
    pub model: String,
    /// The run's reply text, appended as the returned
    /// turn's message text.
    pub reply_text: String,
    /// The run's tool outcomes, in run order.
    #[serde(default)]
    pub tool_outcomes: Vec<ToolOutcome>,
    /// The run's artifacts, by reference.
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
    /// When the server run finished, milliseconds since
    /// the epoch, in the server's clock. Carried for the
    /// record; settlement never trusts it for ordering.
    pub finished_ms: i64,
}

impl ReturnPackage {
    /// A package for a finished server run, at the
    /// current version and placement.
    pub fn new(
        run_id: &str,
        thread_id: &str,
        model: &str,
        reply_text: &str,
        finished_ms: i64,
    ) -> ReturnPackage {
        ReturnPackage {
            version: PACKAGE_VERSION,
            run_id: run_id.to_owned(),
            thread_id: thread_id.to_owned(),
            placement: PLACEMENT_SERVER.to_owned(),
            model: model.to_owned(),
            reply_text: reply_text.to_owned(),
            tool_outcomes: Vec::new(),
            artifacts: Vec::new(),
            finished_ms,
        }
    }

    /// The package in its wire form (JSON). Verification
    /// measures the package cap against these bytes, so
    /// what is measured is what crossed the line.
    pub fn to_wire(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Parse a package from its wire form. A parse
    /// failure is a verification refusal upstream, never a
    /// panic here.
    pub fn from_wire(text: &str) -> Option<ReturnPackage> {
        serde_json::from_str(text).ok()
    }
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 encoding (with padding), the package's
/// inline bytes encoding. Small and local on purpose: the
/// package format names its encoding rather than borrowing
/// whatever a transport happens to do.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0] as u32,
            *chunk.get(1).unwrap_or(&0) as u32,
            *chunk.get(2).unwrap_or(&0) as u32,
        ];
        let n = (b[0] << 16) | (b[1] << 8) | b[2];
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Decode standard base64. `None` on any character or
/// padding shape the encoder would never produce.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if text.is_empty() || text.len() % 4 != 0 {
        return if text.is_empty() {
            Some(Vec::new())
        } else {
            None
        };
    }
    let mut values = Vec::with_capacity(text.len());
    for (i, ch) in text.bytes().enumerate() {
        match ch {
            b'A'..=b'Z' => values.push(ch - b'A'),
            b'a'..=b'z' => values.push(ch - b'a' + 26),
            b'0'..=b'9' => values.push(ch - b'0' + 52),
            b'+' => values.push(62),
            b'/' => values.push(63),
            b'=' => {
                // Padding only as the last one or two chars.
                if i < text.len() - 2 {
                    return None;
                }
                values.push(0);
            }
            _ => return None,
        }
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for chunk in values.chunks(4) {
        let n = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | ((chunk[2] as u32) << 6)
            | chunk[3] as u32;
        out.push((n >> 16) as u8);
        out.push((n >> 8) as u8);
        out.push(n as u8);
    }
    let padding = text.bytes().filter(|b| *b == b'=').count();
    out.truncate(out.len() - padding);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_package() -> ReturnPackage {
        let mut pkg = ReturnPackage::new(
            "run-0001",
            "thread-abc",
            "AlphaSi",
            "The build finished and the checks pass.",
            1_766_000_000_000,
        );
        pkg.tool_outcomes.push(ToolOutcome {
            name: "bash".to_owned(),
            ok: true,
            detail: "exit 0".to_owned(),
        });
        pkg.tool_outcomes.push(ToolOutcome {
            name: "write_file".to_owned(),
            ok: false,
            detail: "path refused".to_owned(),
        });
        pkg.artifacts
            .push(ArtifactRef::from_bytes("report.txt", b"hello return"));
        pkg.artifacts
            .push(ArtifactRef::from_bytes("big.bin", &[7u8; 16]).reference_only());
        pkg
    }

    #[test]
    fn fixture_package_round_trips_byte_for_byte_in_fields() {
        // Round-trip fidelity against the fixture package:
        // every field that goes out comes back identical.
        let pkg = fixture_package();
        let wire = pkg.to_wire();
        let back = ReturnPackage::from_wire(&wire).expect("parses");
        assert_eq!(back, pkg);
        assert_eq!(back.version, PACKAGE_VERSION);
        assert_eq!(back.placement, PLACEMENT_SERVER);
        assert_eq!(back.tool_outcomes.len(), 2);
        assert_eq!(back.artifacts.len(), 2);
        assert_eq!(
            back.artifacts[0].inline_bytes().as_deref(),
            Some(b"hello return".as_slice())
        );
        assert!(back.artifacts[1].bytes_b64.is_none());
        assert_eq!(back.artifacts[1].size_bytes, 16);
    }

    #[test]
    fn literal_fixture_wire_parses_to_the_same_package() {
        // A fixture in its literal wire form, as a server
        // would send it: the parse must land on the same
        // values the builder produces.
        let wire = r#"{"version":1,"run_id":"run-0001","thread_id":"thread-abc","placement":"server","model":"AlphaSi","reply_text":"The build finished and the checks pass.","tool_outcomes":[{"name":"bash","ok":true,"detail":"exit 0"},{"name":"write_file","ok":false,"detail":"path refused"}],"artifacts":[{"name":"report.txt","size_bytes":12,"sha256_hex":"6d8441fb88687d0f773a45e754a0e646cf2337ef44d589d9c9a6bbb75c2ef99b","bytes_b64":"aGVsbG8gcmV0dXJu"},{"name":"big.bin","size_bytes":16,"sha256_hex":"PLACEHOLDER"}],"finished_ms":1766000000000}"#;
        let pkg = ReturnPackage::from_wire(wire).expect("parses");
        assert_eq!(pkg.run_id, "run-0001");
        assert_eq!(pkg.thread_id, "thread-abc");
        assert_eq!(pkg.artifacts[0].sha256_hex, sha256_hex(b"hello return"));
        assert_eq!(
            pkg.artifacts[0].inline_bytes().as_deref(),
            Some(b"hello return".as_slice())
        );
    }

    #[test]
    fn base64_round_trips_and_refuses_garbage() {
        for sample in [
            &b""[..],
            b"a",
            b"ab",
            b"abc",
            b"hello return",
            &[0u8, 255, 17, 99],
        ] {
            let encoded = base64_encode(sample);
            assert_eq!(base64_decode(&encoded).as_deref(), Some(sample));
        }
        assert_eq!(base64_encode(b"hello return"), "aGVsbG8gcmV0dXJu");
        assert!(base64_decode("not base64!").is_none());
        assert!(base64_decode("abc").is_none());
    }

    #[test]
    fn garbage_wire_is_not_a_package() {
        assert!(ReturnPackage::from_wire("").is_none());
        assert!(ReturnPackage::from_wire("{}").is_none());
        assert!(ReturnPackage::from_wire("[]").is_none());
    }
}
