//! OIDC ID token validation, copied from the
//! original's ChatGptProtocol.validateIdToken: a
//! three-part JWT, header alg RS256, a matching JWKS
//! key (kty RSA, use sig or absent, alg RS256 or
//! absent), an RS256 signature verified with the key's
//! n and e, then the claims: iss, aud/azp, exp, nbf
//! with the named leeway, nonce when one was supplied,
//! and a non-blank sub.
//!
//! The signature check is textbook RSASSA-PKCS1-v1_5
//! with SHA-256: raise the signature to e modulo n and
//! compare the encoded message against the expected
//! DigestInfo form. No token value is ever printed or
//! carried in an error.

use num_bigint::BigUint;
use sha2::{Digest, Sha256};

use crate::protocol::{decode, Config};

/// Where JWKS JSON comes from. The production source
/// fetches the discovery document's jwks_uri through
/// the trusted URL check; tests hand in a fixture.
pub trait JwksSource {
    /// The JWKS document as JSON.
    fn jwks(&self) -> Result<serde_json::Value, String>;
}

/// A verified identity: issuer, subject, and the email
/// claim when present.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedIdentity {
    /// Always the configured issuer.
    pub issuer: String,
    /// The sub claim.
    pub subject: String,
    /// The email claim, when present.
    pub email: Option<String>,
}

/// Verify an ID token against a JWKS document value.
/// Split out from [`validate_id_token`] so the claim
/// and signature rules are testable without a source.
pub fn validate_id_token_with_jwks(
    config: &Config,
    token: &str,
    jwks: &serde_json::Value,
    client_id: &str,
    nonce: Option<&str>,
    now_secs: u64,
) -> Result<VerifiedIdentity, String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err("Invalid ChatGPT identity token.".to_owned());
    }
    let header_bytes =
        decode(parts[0]).map_err(|_| "Invalid ChatGPT identity token.".to_owned())?;
    let header: serde_json::Value = serde_json::from_slice(&header_bytes)
        .map_err(|_| "Invalid ChatGPT identity token.".to_owned())?;
    if header.get("alg").and_then(|v| v.as_str()) != Some("RS256") {
        return Err("Unsupported identity signature.".to_owned());
    }
    let kid = header
        .get("kid")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing identity signing key.".to_owned())?;
    let keys = jwks
        .get("keys")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let key = keys
        .iter()
        .filter(|k| {
            k.get("kid").and_then(|v| v.as_str()) == Some(kid)
                && k.get("kty").and_then(|v| v.as_str()) == Some("RSA")
                && k.get("use").map_or(true, |v| v.as_str() == Some("sig"))
                && k.get("alg").map_or(true, |v| v.as_str() == Some("RS256"))
        })
        .collect::<Vec<_>>();
    if key.len() != 1 {
        return Err("ChatGPT identity signing key was not found.".to_owned());
    }
    let key = key[0];
    let n_bytes = decode(
        key.get("n")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "ChatGPT identity signing key was not found.".to_owned())?,
    )
    .map_err(|_| "ChatGPT identity signing key was not found.".to_owned())?;
    let e_bytes = decode(
        key.get("e")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "ChatGPT identity signing key was not found.".to_owned())?,
    )
    .map_err(|_| "ChatGPT identity signing key was not found.".to_owned())?;
    let signature =
        decode(parts[2]).map_err(|_| "ChatGPT identity signature did not match.".to_owned())?;
    let signed = format!("{}.{}", parts[0], parts[1]);
    if !rs256_verify(&n_bytes, &e_bytes, &signature, signed.as_bytes()) {
        return Err("ChatGPT identity signature did not match.".to_owned());
    }
    let claims_bytes =
        decode(parts[1]).map_err(|_| "Invalid ChatGPT identity token.".to_owned())?;
    let claims: serde_json::Value = serde_json::from_slice(&claims_bytes)
        .map_err(|_| "Invalid ChatGPT identity token.".to_owned())?;
    if claims.get("iss").and_then(|v| v.as_str()) != Some(config.issuer.as_str()) {
        return Err("Unexpected ChatGPT identity issuer.".to_owned());
    }
    let audiences: Vec<String> = match claims.get("aud") {
        Some(serde_json::Value::String(s)) => vec![s.clone()],
        Some(serde_json::Value::Array(list)) => list
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let azp_ok = claims.get("azp").and_then(|v| v.as_str()) == Some(client_id);
    if !audiences.iter().any(|a| a == client_id) || (audiences.len() != 1 && !azp_ok) {
        return Err("ChatGPT identity belongs to a different app.".to_owned());
    }
    let exp = claims.get("exp").and_then(|v| v.as_u64()).unwrap_or(0);
    if exp <= now_secs {
        return Err("ChatGPT identity has expired. Please sign in again.".to_owned());
    }
    let nbf = claims.get("nbf").and_then(|v| v.as_u64()).unwrap_or(0);
    if nbf > now_secs + config.id_token_nbf_leeway_secs {
        return Err("ChatGPT identity is not valid yet.".to_owned());
    }
    if let Some(expected) = nonce {
        if claims.get("nonce").and_then(|v| v.as_str()) != Some(expected) {
            return Err("ChatGPT sign-in did not match this attempt.".to_owned());
        }
    }
    let subject = claims
        .get("sub")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "ChatGPT identity is missing.".to_owned())?;
    Ok(VerifiedIdentity {
        issuer: config.issuer.clone(),
        subject: subject.to_owned(),
        email: claims
            .get("email")
            .and_then(|v| v.as_str())
            .map(str::to_owned),
    })
}

/// Verify an ID token, fetching the JWKS through the
/// given source first.
pub fn validate_id_token(
    config: &Config,
    token: &str,
    source: &dyn JwksSource,
    client_id: &str,
    nonce: Option<&str>,
    now_secs: u64,
) -> Result<VerifiedIdentity, String> {
    let jwks = source.jwks()?;
    validate_id_token_with_jwks(config, token, &jwks, client_id, nonce, now_secs)
}

/// RSASSA-PKCS1-v1_5 verification with SHA-256.
fn rs256_verify(n_bytes: &[u8], e_bytes: &[u8], signature: &[u8], message: &[u8]) -> bool {
    let n = BigUint::from_bytes_be(n_bytes);
    let e = BigUint::from_bytes_be(e_bytes);
    let s = BigUint::from_bytes_be(signature);
    if s >= n {
        return false;
    }
    let k = n_bytes.len();
    let m = s.modpow(&e, &n);
    let mut em = m.to_bytes_be();
    while em.len() < k {
        em.insert(0, 0);
    }
    // Expected: 0x00 0x01 PS(0xff) 0x00 DigestInfo || H
    let digest = Sha256::digest(message);
    const DIGEST_INFO_PREFIX: [u8; 19] = [
        0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01,
        0x05, 0x00, 0x04, 0x20,
    ];
    let t_len = DIGEST_INFO_PREFIX.len() + digest.len();
    if k < t_len + 11 {
        return false;
    }
    let mut expected = Vec::with_capacity(k);
    expected.push(0x00);
    expected.push(0x01);
    expected.extend(std::iter::repeat(0xff).take(k - t_len - 3));
    expected.push(0x00);
    expected.extend_from_slice(&DIGEST_INFO_PREFIX);
    expected.extend_from_slice(&digest);
    em == expected
}
